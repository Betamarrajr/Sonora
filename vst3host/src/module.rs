//! Caricamento dei moduli VST3 (.vst3) e scansione delle classi.

use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use vst3::ComPtr;
use vst3::Steinberg::*;

use crate::com::c_buf_to_string;

pub struct Module {
    pub path: PathBuf,
    pub factory: ComPtr<IPluginFactory>,
    _lib: libloading::Library,
}

unsafe impl Send for Module {}
unsafe impl Sync for Module {}

/// Moduli già caricati. Non vengono mai scaricati: molti plug-in non lo tollerano.
static MODULES: OnceLock<Mutex<HashMap<PathBuf, Arc<Module>>>> = OnceLock::new();

/// Dato un percorso .vst3 (cartella bundle o file singolo) restituisce il binario da caricare.
pub fn binary_path(path: &Path) -> PathBuf {
    if !path.is_dir() {
        return path.to_path_buf();
    }
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    #[cfg(windows)]
    let candidates = [format!("Contents/x86_64-win/{stem}.vst3")];
    #[cfg(target_os = "linux")]
    let candidates = [format!("Contents/x86_64-linux/{stem}.so")];
    #[cfg(not(any(windows, target_os = "linux")))]
    let candidates = [format!("Contents/MacOS/{stem}")];
    for c in candidates {
        let p = path.join(c);
        if p.exists() {
            return p;
        }
    }
    path.to_path_buf()
}

pub fn load_module(path: &Path) -> Result<Arc<Module>, String> {
    let map = MODULES.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(m) = map.lock().unwrap().get(path) {
        return Ok(m.clone());
    }
    let bin = binary_path(path);
    let lib = unsafe { libloading::Library::new(&bin) }.map_err(|e| engine::tf!("impossibile caricare {}: {e}", "couldn't load {}: {e}", bin.display()))?;
    unsafe {
        #[cfg(windows)]
        if let Ok(init) = lib.get::<unsafe extern "system" fn() -> bool>(b"InitDll\0") {
            init();
        }
        #[cfg(target_os = "linux")]
        if let Ok(entry) = lib.get::<unsafe extern "system" fn(*mut c_void) -> bool>(b"ModuleEntry\0") {
            entry(std::ptr::null_mut());
        }
    }
    let get_factory = unsafe { lib.get::<unsafe extern "system" fn() -> *mut IPluginFactory>(b"GetPluginFactory\0") }
        .map_err(|_| engine::lang::tx("il file non è un plug-in VST3 (manca GetPluginFactory)", "the file is not a VST3 plug-in (GetPluginFactory missing)").to_string())?;
    let raw = unsafe { get_factory() };
    let factory = unsafe { ComPtr::from_raw(raw) }.ok_or(engine::lang::tx("il plug-in non ha restituito una factory", "the plug-in returned no factory"))?;
    let m = Arc::new(Module { path: path.to_path_buf(), factory, _lib: lib });
    map.lock().unwrap().insert(path.to_path_buf(), m.clone());
    let _ = std::ptr::null::<c_void>();
    Ok(m)
}

/// Descrizione di un plug-in trovato durante la scansione.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PluginInfo {
    pub name: String,
    pub vendor: String,
    pub path: String,
    pub class_id: String,
    pub sub_categories: String,
    pub is_instrument: bool,
    #[serde(default)]
    pub format: engine::PluginFormat,
}

pub fn tuid_to_hex(t: &TUID) -> String {
    t.iter().map(|b| format!("{:02X}", *b as u8)).collect()
}

pub fn hex_to_tuid(s: &str) -> Option<TUID> {
    if s.len() != 32 {
        return None;
    }
    let mut t: TUID = [0; 16];
    for i in 0..16 {
        t[i] = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()? as _;
    }
    Some(t)
}

/// Elenca le classi "Audio Module Class" (strumenti ed effetti) di un modulo.
pub fn module_classes(m: &Module) -> Vec<PluginInfo> {
    let mut out = Vec::new();
    unsafe {
        let mut finfo: PFactoryInfo = std::mem::zeroed();
        let factory_vendor = if m.factory.getFactoryInfo(&mut finfo) == kResultOk { c_buf_to_string(&finfo.vendor) } else { String::new() };
        let f2 = m.factory.cast::<IPluginFactory2>();
        for i in 0..m.factory.countClasses() {
            let (cid, category, name, sub, vendor) = if let Some(f2) = &f2 {
                let mut ci: PClassInfo2 = std::mem::zeroed();
                if f2.getClassInfo2(i, &mut ci) != kResultOk {
                    continue;
                }
                (ci.cid, c_buf_to_string(&ci.category), c_buf_to_string(&ci.name), c_buf_to_string(&ci.subCategories), c_buf_to_string(&ci.vendor))
            } else {
                let mut ci: PClassInfo = std::mem::zeroed();
                if m.factory.getClassInfo(i, &mut ci) != kResultOk {
                    continue;
                }
                (ci.cid, c_buf_to_string(&ci.category), c_buf_to_string(&ci.name), String::new(), String::new())
            };
            if category != "Audio Module Class" {
                continue;
            }
            let is_instrument = sub.split('|').any(|s| s.eq_ignore_ascii_case("Instrument")) || (sub.is_empty() && name.to_lowercase().contains("synth"));
            out.push(PluginInfo {
                name,
                vendor: if vendor.is_empty() { factory_vendor.clone() } else { vendor },
                path: m.path.to_string_lossy().into_owned(),
                class_id: tuid_to_hex(&cid),
                sub_categories: sub,
                is_instrument,
                format: engine::PluginFormat::Vst3,
            });
        }
    }
    out
}

/// Cartelle standard dei plug-in VST3.
pub fn default_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    #[cfg(windows)]
    {
        if let Ok(c) = std::env::var("CommonProgramFiles") {
            v.push(PathBuf::from(c).join("VST3"));
        }
        if let Ok(l) = std::env::var("LOCALAPPDATA") {
            v.push(PathBuf::from(l).join("Programs").join("Common").join("VST3"));
        }
    }
    #[cfg(not(windows))]
    {
        if let Ok(h) = std::env::var("HOME") {
            v.push(PathBuf::from(h).join(".vst3"));
        }
        v.push(PathBuf::from("/usr/lib/vst3"));
        v.push(PathBuf::from("/usr/local/lib/vst3"));
    }
    v
}

/// Cerca ricorsivamente i file/cartelle .vst3.
pub fn find_vst3(dirs: &[PathBuf]) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
        if depth > 6 {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            let is_vst3 = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("vst3"));
            if is_vst3 {
                out.push(p);
            } else if p.is_dir() {
                walk(&p, out, depth + 1);
            }
        }
    }
    let mut out = Vec::new();
    for d in dirs {
        walk(d, &mut out, 0);
    }
    out
}
