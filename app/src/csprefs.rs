//! Impostazioni ▸ Superfici di controllo (Generali, Etichette di aiuto, Controller MIDI).
//! Come Logic (file separato per le superfici), le opzioni stanno in `cs.json` nella cartella
//! delle impostazioni; le funzioni che le usano arrivano con la Fase 20.

use serde::{Deserialize, Serialize};

/// Controller USB riconosciuto (colonne Produttore / Modello, casella Auto).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MidiController {
    pub manufacturer: String,
    pub model: String,
    pub auto: bool,
    #[serde(default)]
    pub online: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CsPrefs {
    // ---- Generali
    pub bypass_in_background: bool,
    /// Risoluzione dei controlli relativi (passi; default 128).
    pub relative_resolution: u32,
    /// Banda MIDI massima (%).
    pub max_bandwidth: u8,
    pub touch_selects_track: bool,
    pub follows_track_selection: bool,
    pub plugin_window_follows: bool,
    pub follows_focused_view: bool,
    pub jog_depends_on_zoom: bool,
    pub pickup_mode: bool,
    pub flash_mute_solo: bool,
    /// Più controlli per parametro: 1, 2, 4, 8.
    pub controls_per_param: u8,
    pub only_when_fit: bool,
    /// Mostra le unità dei valori per: strumenti/plug-in, volume e altri parametri.
    pub units_plugins: bool,
    pub units_volume: bool,
    /// Superfici ignorate (menu Superfici di controllo ▸ Ignora tutte).
    pub bypass_all: bool,
    // ---- Etichette di aiuto
    pub long_param_name: bool,
    pub long_param_value: bool,
    /// Durata della visualizzazione (s).
    pub display_duration: f32,
    pub info_multiple: bool,
    pub info_select_track: bool,
    pub info_volume: bool,
    pub tag_units_plugins: bool,
    pub tag_units_volume: bool,
    // ---- Controller MIDI (script)
    pub controllers: Vec<MidiController>,
    // ---- Fase 20: configurazione delle superfici e assegnazioni dei controller
    pub setup: engine::ctlsurf::Setup,
    pub assign: engine::ctlsurf::AssignSet,
    /// Azioni ▸ Ignora le note MIDI durante l'apprendimento.
    pub ignore_notes_learning: bool,
    /// Azioni ▸ Le nuove assegnazioni delle tracce sono fisse alla traccia.
    pub new_pinned: bool,
    /// Le assegnazioni predefinite sono state create (Ricostruisci predefiniti).
    pub defaults_built: bool,
    /// Vista ▸ Barre superfici di controllo (tracce e mixer).
    pub show_bars: bool,
    /// Configurazione ▸ Nuovo ▸ Installazione automatica: cerca le superfici sulle porte MIDI nuove.
    pub auto_install: bool,
}

impl Default for CsPrefs {
    fn default() -> Self {
        CsPrefs {
            bypass_in_background: false,
            relative_resolution: 128,
            max_bandwidth: 50,
            touch_selects_track: false,
            follows_track_selection: true,
            plugin_window_follows: false,
            follows_focused_view: true,
            jog_depends_on_zoom: true,
            pickup_mode: true,
            flash_mute_solo: true,
            controls_per_param: 1,
            only_when_fit: true,
            units_plugins: true,
            units_volume: true,
            bypass_all: false,
            long_param_name: true,
            long_param_value: true,
            display_duration: 1.0,
            info_multiple: false,
            info_select_track: true,
            info_volume: true,
            tag_units_plugins: true,
            tag_units_volume: true,
            controllers: Vec::new(),
            setup: Default::default(),
            assign: Default::default(),
            ignore_notes_learning: true,
            new_pinned: false,
            defaults_built: false,
            show_bars: false,
            auto_install: true,
        }
    }
}

impl CsPrefs {
    pub fn file() -> std::path::PathBuf {
        crate::settings::dir().join("cs.json")
    }
    pub fn load() -> CsPrefs {
        std::fs::read_to_string(Self::file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        let _ = std::fs::create_dir_all(crate::settings::dir());
        let _ = std::fs::write(Self::file(), serde_json::to_string_pretty(self).unwrap_or_default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cs_prefs_roundtrip() {
        let mut p = CsPrefs::default();
        p.controls_per_param = 4;
        p.controllers.push(MidiController { manufacturer: "Acme".into(), model: "Pad 8".into(), auto: true, online: false });
        let s = serde_json::to_string(&p).unwrap();
        let q: CsPrefs = serde_json::from_str(&s).unwrap();
        assert_eq!(p, q);
        // File vecchio o incompleto: valori predefiniti.
        let r: CsPrefs = serde_json::from_str("{\"pickup_mode\":false}").unwrap();
        assert!(!r.pickup_mode && r.relative_resolution == 128);
    }
}
