//! Host dei plug-in di Sonora: un'unica interfaccia per VST3, VST2 e CLAP.

pub mod clap;
pub mod vst2;

use std::path::{Path, PathBuf};

use base64_lite::decode;
use engine::{PluginFormat, PluginProcessor, PluginRef};
pub use vst3host::{ParamInfo, PluginInfo};

/// Lato interfaccia di un plug-in caricato (stato, parametri, finestra).
pub trait PluginInstance {
    /// Stato da salvare nel progetto: (componente, controller).
    fn get_state(&self) -> (Option<Vec<u8>>, Option<Vec<u8>>);
    /// Imposta un parametro (0..1) come se l'utente l'avesse mosso.
    fn set_parameter(&self, id: u32, v: f64);
    fn params(&self) -> Vec<ParamInfo>;
    /// Valore normalizzato corrente.
    fn param_value(&self, id: u32) -> f64;
    fn param_text(&self, id: u32, v: f64) -> String;
    /// Mostra un valore letto dall'automazione nell'interfaccia del plug-in.
    fn show_value(&self, id: u32, v: f64);
    /// Modifiche fatte dall'utente nell'interfaccia del plug-in dall'ultima chiamata.
    fn take_edits(&self) -> Vec<(u32, f64)>;
    /// Parametri che l'utente sta muovendo adesso.
    fn touched(&self) -> Vec<u32>;
    /// Coppie stereo di uscita supplementari (strumenti multi-uscita).
    fn output_buses(&self) -> usize;
    fn open_editor(&mut self, title: &str) -> Result<(), String>;
    fn editor_open(&self) -> bool;
    fn close_editor(&mut self);
    /// Da chiamare a ogni fotogramma dal thread dell'interfaccia.
    fn poll(&mut self);
}

impl PluginInstance for vst3host::Vst3Instance {
    fn get_state(&self) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
        vst3host::Vst3Instance::get_state(self)
    }
    fn set_parameter(&self, id: u32, v: f64) {
        vst3host::Vst3Instance::set_parameter(self, id, v)
    }
    fn params(&self) -> Vec<ParamInfo> {
        vst3host::Vst3Instance::params(self)
    }
    fn param_value(&self, id: u32) -> f64 {
        vst3host::Vst3Instance::param_value(self, id)
    }
    fn param_text(&self, id: u32, v: f64) -> String {
        vst3host::Vst3Instance::param_text(self, id, v)
    }
    fn show_value(&self, id: u32, v: f64) {
        vst3host::Vst3Instance::show_value(self, id, v)
    }
    fn take_edits(&self) -> Vec<(u32, f64)> {
        vst3host::Vst3Instance::take_edits(self)
    }
    fn touched(&self) -> Vec<u32> {
        vst3host::Vst3Instance::touched(self)
    }
    fn output_buses(&self) -> usize {
        vst3host::Vst3Instance::output_buses(self)
    }
    fn open_editor(&mut self, title: &str) -> Result<(), String> {
        vst3host::Vst3Instance::open_editor(self, title)
    }
    fn editor_open(&self) -> bool {
        vst3host::Vst3Instance::editor_open(self)
    }
    fn close_editor(&mut self) {
        vst3host::Vst3Instance::close_editor(self)
    }
    fn poll(&mut self) {
        vst3host::Vst3Instance::poll(self)
    }
}

/// Plug-in caricato: lato interfaccia e processore per il motore.
pub type Loaded = (Box<dyn PluginInstance>, Box<dyn PluginProcessor>);

/// Carica un plug-in del progetto nel suo formato.
pub fn load(p: &PluginRef, sample_rate: f64, block: usize, offline: bool) -> Result<Loaded, String> {
    if !Path::new(&p.path).exists() {
        return Err(engine::tf!("plug-in non trovato in {}", "plug-in not found at {}", p.path));
    }
    let state = p.state.as_ref().and_then(|s| decode(s));
    let cstate = p.controller_state.as_ref().and_then(|s| decode(s));
    match p.format {
        PluginFormat::Vst3 => {
            let opts = vst3host::LoadOptions { path: &p.path, class_id: &p.class_id, sample_rate, max_block: block, offline, state: state.as_deref(), controller_state: cstate.as_deref(), multi_out: p.is_instrument };
            let (i, pr) = vst3host::Vst3Instance::load(&opts)?;
            Ok((Box::new(i), Box::new(pr)))
        }
        PluginFormat::Vst2 => {
            let (i, pr) = vst2::load(&p.path, sample_rate, block, state.as_deref(), p.is_instrument)?;
            Ok((Box::new(i), Box::new(pr)))
        }
        PluginFormat::Clap => {
            let (i, pr) = clap::load(&p.path, &p.class_id, sample_rate, block, state.as_deref(), p.is_instrument)?;
            Ok((Box::new(i), Box::new(pr)))
        }
    }
}

/// Scansione di un file nel formato indicato (eseguita nel sottoprocesso).
pub fn scan(format: PluginFormat, path: &Path) -> Result<Vec<PluginInfo>, String> {
    match format {
        PluginFormat::Vst3 => vst3host::scan_path(path),
        PluginFormat::Vst2 => vst2::scan(path),
        PluginFormat::Clap => clap::scan(path),
    }
}

/// File da scansionare per ogni formato, nelle cartelle standard più quelle aggiunte.
pub fn find_all(extra: &[PathBuf]) -> Vec<(PluginFormat, PathBuf)> {
    let mut out = Vec::new();
    let mut d3 = vst3host::default_dirs();
    d3.extend(extra.iter().cloned());
    out.extend(vst3host::find_vst3(&d3).into_iter().map(|p| (PluginFormat::Vst3, p)));
    let mut d2 = vst2::default_dirs();
    d2.extend(extra.iter().cloned());
    out.extend(vst2::find(&d2).into_iter().map(|p| (PluginFormat::Vst2, p)));
    let mut dc = clap::default_dirs();
    dc.extend(extra.iter().cloned());
    out.extend(clap::find(&dc).into_iter().map(|p| (PluginFormat::Clap, p)));
    out.sort();
    out.dedup();
    out
}

/// Tutte le cartelle standard (per mostrarle all'utente).
pub fn all_default_dirs() -> Vec<(PluginFormat, PathBuf)> {
    let mut v: Vec<(PluginFormat, PathBuf)> = vst3host::default_dirs().into_iter().map(|d| (PluginFormat::Vst3, d)).collect();
    v.extend(vst2::default_dirs().into_iter().map(|d| (PluginFormat::Vst2, d)));
    v.extend(clap::default_dirs().into_iter().map(|d| (PluginFormat::Clap, d)));
    v
}

pub(crate) fn walk(dirs: &[PathBuf], out: &mut Vec<PathBuf>, pick: &dyn Fn(&Path) -> bool) {
    fn go(dir: &Path, out: &mut Vec<PathBuf>, pick: &dyn Fn(&Path) -> bool, depth: usize) {
        if depth > 6 {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            // I bundle .vst3 non contengono plug-in di altri formati.
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("vst3")) {
                continue;
            }
            if pick(&p) {
                out.push(p);
            } else if p.is_dir() {
                go(&p, out, pick, depth + 1);
            }
        }
    }
    for d in dirs {
        go(d, out, pick, 0);
    }
}

#[cfg(windows)]
pub(crate) fn registry_string(key: &str, value: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ, RegGetValueW};
    let w = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let (k, v) = (w(key), w(value));
    let mut buf = vec![0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, k.as_ptr(), v.as_ptr(), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as *mut _, &mut size) };
    if r != 0 {
        return None;
    }
    let n = (size as usize / 2).saturating_sub(1).min(buf.len());
    let s = String::from_utf16_lossy(&buf[..n]).trim_end_matches('\0').to_string();
    (!s.is_empty()).then_some(s)
}

/// Decodifica base64 minimale (lo stato dei plug-in è salvato in base64 nel progetto).
mod base64_lite {
    pub fn decode(s: &str) -> Option<Vec<u8>> {
        let val = |c: u8| -> Option<u32> {
            Some(match c {
                b'A'..=b'Z' => (c - b'A') as u32,
                b'a'..=b'z' => (c - b'a' + 26) as u32,
                b'0'..=b'9' => (c - b'0' + 52) as u32,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
            })
        };
        let bytes: Vec<u8> = s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=').collect();
        let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
        for chunk in bytes.chunks(4) {
            let mut acc = 0u32;
            for (i, &c) in chunk.iter().enumerate() {
                acc |= val(c)? << (18 - 6 * i);
            }
            let n = match chunk.len() {
                4 => 3,
                3 => 2,
                2 => 1,
                _ => return None,
            };
            for k in 0..n {
                out.push((acc >> (16 - 8 * k)) as u8);
            }
        }
        Some(out)
    }
}
