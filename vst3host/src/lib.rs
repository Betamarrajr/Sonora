//! Host VST3 di Sonora: scansione, caricamento, elaborazione audio/MIDI,
//! stato e finestra dell'interfaccia dei plug-in.

pub mod com;
pub mod editor;
pub mod instance;
pub mod module;
pub mod window;

pub use instance::{LoadOptions, ParamInfo, Vst3Instance, Vst3Processor};
pub use module::{PluginInfo, default_dirs, find_vst3, load_module, module_classes};

/// Carica un modulo ed elenca i suoi strumenti/effetti.
pub fn scan_path(path: &std::path::Path) -> Result<Vec<PluginInfo>, String> {
    let m = load_module(path)?;
    Ok(module_classes(&m))
}
