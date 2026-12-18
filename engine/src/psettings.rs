//! Fase 19: impostazioni del progetto aggiunte (Generali, Audio, Ritmo smart, MIDI, Accordatura,
//! Risorse) e preferenze dell'app che servono al motore (Impostazioni ▸ Audio e ▸ MIDI).

use crate::lang::tx;
use serde::{Deserialize, Serialize};

// ------------------------------------------------------------------ legge del pan

/// Impostazioni progetto ▸ Audio ▸ Legge pan.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum PanLaw {
    Zero,
    #[default]
    Minus3,
    Minus3Comp,
    Minus45,
    Minus45Comp,
    Minus6,
    Minus6Comp,
}

impl PanLaw {
    pub const ALL: [PanLaw; 7] = [PanLaw::Zero, PanLaw::Minus3, PanLaw::Minus3Comp, PanLaw::Minus45, PanLaw::Minus45Comp, PanLaw::Minus6, PanLaw::Minus6Comp];
    pub fn label(self) -> &'static str {
        match self {
            PanLaw::Zero => "0 dB",
            PanLaw::Minus3 => "−3 dB",
            PanLaw::Minus3Comp => tx("-3 dB con compensazione", "−3 dB compensated"),
            PanLaw::Minus45 => "−4,5 dB",
            PanLaw::Minus45Comp => tx("-4,5 dB con compensazione", "−4.5 dB compensated"),
            PanLaw::Minus6 => "−6 dB",
            PanLaw::Minus6Comp => tx("-6 dB con compensazione", "−6 dB compensated"),
        }
    }
    /// Attenuazione al centro (dB, valore positivo) e se è compensata.
    fn center(self) -> (f32, bool) {
        match self {
            PanLaw::Zero => (0.0, false),
            PanLaw::Minus3 => (3.0, false),
            PanLaw::Minus3Comp => (3.0, true),
            PanLaw::Minus45 => (4.5, false),
            PanLaw::Minus45Comp => (4.5, true),
            PanLaw::Minus6 => (6.0, false),
            PanLaw::Minus6Comp => (6.0, true),
        }
    }
    /// Guadagni (L, R) di una sorgente mono con pan −1…1. Al centro ogni lato vale −center dB;
    /// tutto a sinistra o a destra 0 dB. Compensata: al centro 0 dB, ai lati +center dB.
    pub fn mono_gains(self, pan: f32) -> (f32, f32) {
        let (c, comp) = self.center();
        let p = (pan.clamp(-1.0, 1.0) + 1.0) * 0.5;
        // Curva: g(x) = sin(x·π/2)^k con g(0,5) = 10^(−c/20); con 0 dB il lato opposto scende linearmente.
        let k = c / 3.0;
        let g = |x: f32| if k == 0.0 { (2.0 * x).min(1.0) } else { (x * std::f32::consts::FRAC_PI_2).sin().max(0.0).powf(k) };
        let (mut l, mut r) = (g(1.0 - p), g(p));
        if comp {
            let up = 1.0 / g(0.5).max(1e-6);
            l *= up;
            r *= up;
        }
        (l, r)
    }
    /// Bilanciamento stereo: senza compensazione è quello classico (1 al centro); con
    /// «Applica la compensazione della legge pan ai bilanciamenti» il lato verso cui si sposta sale.
    pub fn balance_gains(self, pan: f32, apply: bool) -> (f32, f32) {
        let pan = pan.clamp(-1.0, 1.0);
        let (l, r) = ((1.0 - pan).min(1.0), (1.0 + pan).min(1.0));
        let (c, comp) = self.center();
        if !apply || !comp || c == 0.0 {
            return (l, r);
        }
        let up = crate::model::db_to_gain(c);
        // L'aumento cresce verso il lato: 0 dB al centro, +c dB tutto a sinistra/destra.
        let boost = |x: f32| 1.0 + (up - 1.0) * x;
        (l * boost((-pan).max(0.0)), r * boost(pan.max(0.0)))
    }
}

// ------------------------------------------------------------------ ritmo smart

/// Impostazioni progetto ▸ Ritmo smart ▸ Imposta nuove registrazioni / file importati su.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum FlexDefault {
    #[default]
    FlexOff,
    FlexOnStOff,
    FlexOnStOn,
    AlignBars,
    AlignBarsBeats,
}

impl FlexDefault {
    pub const ALL: [FlexDefault; 5] = [FlexDefault::FlexOff, FlexDefault::FlexOnStOff, FlexDefault::FlexOnStOn, FlexDefault::AlignBars, FlexDefault::AlignBarsBeats];
    pub fn label(self) -> &'static str {
        match self {
            FlexDefault::FlexOff => tx("Flex disattivato", "Flex Off"),
            FlexDefault::FlexOnStOff => tx("Flex attivo, Ritmo smart non attivo", "Flex On, Smart Tempo Off"),
            FlexDefault::FlexOnStOn => tx("Flex attivo, Ritmo smart attivo", "Flex On, Smart Tempo On"),
            FlexDefault::AlignBars => tx("Flex attivo, RS attivo + Allinea misure", "Flex On, ST On + Align Bars"),
            FlexDefault::AlignBarsBeats => tx("Flex attivo, RS attivo + Allinea misure e battiti", "Flex On, ST On + Align Bars and Beats"),
        }
    }
    pub fn flex(self) -> bool {
        self != FlexDefault::FlexOff
    }
    pub fn smart_tempo(self) -> bool {
        matches!(self, FlexDefault::FlexOnStOn | FlexDefault::AlignBars | FlexDefault::AlignBarsBeats)
    }
}

/// Registrazione a ritmo libero ▸ Comportamento predefinito del ritmo.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum FreeTempoDefault {
    #[default]
    Ask,
    RegionTempo,
    AverageTempo,
    ProjectToRegion,
    DontAnalyze,
}

impl FreeTempoDefault {
    pub const ALL: [FreeTempoDefault; 5] = [FreeTempoDefault::Ask, FreeTempoDefault::RegionTempo, FreeTempoDefault::AverageTempo, FreeTempoDefault::ProjectToRegion, FreeTempoDefault::DontAnalyze];
    pub fn label(self) -> &'static str {
        match self {
            FreeTempoDefault::Ask => tx("Chiedi", "Ask"),
            FreeTempoDefault::RegionTempo => tx("Applica il ritmo della regione al progetto", "Apply region tempo to project"),
            FreeTempoDefault::AverageTempo => tx("Applica il ritmo medio della regione al progetto", "Apply average region tempo to project"),
            FreeTempoDefault::ProjectToRegion => tx("Applica il ritmo del progetto alla regione", "Apply project tempo to region"),
            FreeTempoDefault::DontAnalyze => tx("Non analizzare il ritmo né cambiare quello del progetto", "Don’t analyze region tempo or change project tempo"),
        }
    }
}

// ------------------------------------------------------------------ MIDI

/// Impostazioni progetto ▸ MIDI ▸ Filtro ingresso (true = l'evento viene scartato).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct InputFilter {
    pub notes: bool,
    pub program: bool,
    pub pitch_bend: bool,
    pub control: bool,
    pub aftertouch: bool,
    pub poly_aftertouch: bool,
    pub sysex: bool,
}

impl InputFilter {
    /// L'evento in ingresso va scartato?
    pub fn blocks(&self, m: &crate::plugin::MidiMsg) -> bool {
        use crate::plugin::MidiMsg as M;
        match m {
            M::NoteOn { .. } | M::NoteOff { .. } => self.notes,
            M::Program(_) => self.program,
            M::PitchBend(_) => self.pitch_bend,
            M::Cc { .. } => self.control,
            M::Aftertouch(_) => self.aftertouch,
            M::PolyAftertouch { .. } => self.poly_aftertouch,
            #[allow(unreachable_patterns)]
            _ => false,
        }
    }
}

/// Impostazioni progetto ▸ MIDI ▸ Chase (le note sono in `ProjectSettings::chase_notes`).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ChaseEvents {
    pub sustained: bool,
    pub program: bool,
    pub pitch_bend: bool,
    pub cc_0_15: bool,
    pub cc_64_71: bool,
    pub cc_other: bool,
    pub aftertouch: bool,
    pub poly_aftertouch: bool,
    pub sysex: bool,
    pub text_meta: bool,
    pub separate_channels: bool,
    pub on_cycle_jump: bool,
    pub cycle_notes: bool,
    pub full_reset: bool,
}

impl Default for ChaseEvents {
    fn default() -> Self {
        ChaseEvents { sustained: true, program: true, pitch_bend: true, cc_0_15: true, cc_64_71: true, cc_other: true, aftertouch: true, poly_aftertouch: true, sysex: true, text_meta: true, separate_channels: true, on_cycle_jump: true, cycle_notes: true, full_reset: false }
    }
}

impl ChaseEvents {
    /// Il controller `cc` è compreso nelle fasce scelte?
    pub fn cc(&self, cc: u8) -> bool {
        match cc {
            0..=15 => self.cc_0_15,
            64..=71 => self.cc_64_71,
            _ => self.cc_other,
        }
    }
    /// Il tipo di evento va inseguito?
    pub fn wants(&self, k: crate::model::CtrlKind, num: u8) -> bool {
        use crate::model::CtrlKind as K;
        match k {
            K::Control => self.cc(num),
            K::PitchBend => self.pitch_bend,
            K::Aftertouch => self.aftertouch,
            K::PolyAftertouch => self.poly_aftertouch,
            K::Program => self.program,
        }
    }
}

/// Impostazioni progetto ▸ MIDI ▸ Lunghezza clip: valori inviati alla fine della regione.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ClipLength {
    pub aftertouch: bool,
    pub pitch_bend: bool,
    pub cc1: bool,
    pub cc2: bool,
    pub cc4: bool,
    pub cc11: bool,
}

impl Default for ClipLength {
    fn default() -> Self {
        ClipLength { aftertouch: true, pitch_bend: true, cc1: true, cc2: true, cc4: true, cc11: true }
    }
}

impl ClipLength {
    /// Messaggio di ripristino per un evento di questo tipo presente nella regione, se richiesto.
    pub fn reset_for(&self, k: crate::model::CtrlKind, num: u8) -> Option<crate::plugin::MidiMsg> {
        use crate::model::CtrlKind as K;
        use crate::plugin::MidiMsg as M;
        match (k, num) {
            (K::Aftertouch, _) if self.aftertouch => Some(M::Aftertouch(0)),
            (K::PitchBend, _) if self.pitch_bend => Some(M::PitchBend(8192)),
            (K::Control, 1) if self.cc1 => Some(M::Cc { cc: 1, value: 0 }),
            (K::Control, 2) if self.cc2 => Some(M::Cc { cc: 2, value: 0 }),
            (K::Control, 4) if self.cc4 => Some(M::Cc { cc: 4, value: 0 }),
            (K::Control, 11) if self.cc11 => Some(M::Cc { cc: 11, value: 127 }),
            _ => None,
        }
    }
}

// ------------------------------------------------------------------ accordatura

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum TuningMode {
    #[default]
    Equal,
    Fixed,
    User,
    Hermode,
}

/// Scale fisse (cent di scarto dal temperamento equabile per Do…Si, nota base Do).
pub const FIXED_SCALES: [(&str, [f32; 12]); 10] = [
    ("Pure (Just Major)", [0.0, 11.7, 3.9, 15.6, -13.7, -2.0, -9.8, 2.0, 13.7, -15.6, 17.6, -11.7]),
    ("Pure (Just Minor)", [0.0, 11.7, 3.9, 15.6, -13.7, -2.0, -9.8, 2.0, 13.7, -15.6, -3.9, -11.7]),
    ("Pythagorean", [0.0, 13.7, 3.9, -5.9, 7.8, -2.0, 11.7, 2.0, 15.6, 5.9, -3.9, 9.8]),
    ("Meantone 1/4", [0.0, -24.0, -6.8, 10.3, -13.7, 3.4, -20.5, -3.4, -27.4, -10.3, 6.8, -17.1]),
    ("Werckmeister III", [0.0, -9.8, -7.8, -5.9, -9.8, -2.0, -11.7, -3.9, -7.8, -11.7, -3.9, -7.8]),
    ("Kirnberger III", [0.0, -9.8, -6.8, -5.9, -13.7, -2.0, -9.8, -3.4, -7.8, -10.3, -3.9, -11.7]),
    ("Vallotti", [0.0, -5.9, -3.9, -2.0, -7.8, 2.0, -7.8, -2.0, -3.9, -5.9, 0.0, -9.8]),
    ("Young", [0.0, -9.8, -3.9, -5.9, -7.8, -2.0, -11.7, -2.0, -7.8, -5.9, -3.9, -9.8]),
    ("Equal 1/6 Comma", [0.0, -13.0, -3.0, 6.0, -7.0, 2.0, -11.0, -2.0, -15.0, -5.0, 4.0, -9.0]),
    ("Arabic (Rast)", [0.0, 0.0, 3.9, 0.0, -50.0, -2.0, 0.0, 2.0, 0.0, 5.9, -50.0, -11.7]),
];

/// Modi della Hermode Tuning.
pub const HMT_TYPES: [&str; 3] = ["Classic (3/5-all)", "Pop/Jazz (3/5/7-all)", "Baroque (3/5-adaptive)"];

/// Impostazioni progetto ▸ Accordatura (valgono per gli strumenti inclusi in Sonora).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Tuning {
    /// Intonazione degli strumenti software in cent (0 = La 440 Hz).
    pub tune_cents: f32,
    pub mode: TuningMode,
    pub fixed_type: u8,
    pub fixed_root: u8,
    pub user: [f32; 12],
    pub user_root: u8,
    pub stretch_upper: f32,
    pub stretch_lower: f32,
    pub hmt_type: u8,
    /// Profondità HMT 0–100 %.
    pub hmt_depth: f32,
}

impl Default for Tuning {
    fn default() -> Self {
        Tuning { tune_cents: 0.0, mode: TuningMode::Equal, fixed_type: 0, fixed_root: 0, user: [0.0; 12], user_root: 0, stretch_upper: 0.0, stretch_lower: 0.0, hmt_type: 0, hmt_depth: 100.0 }
    }
}

impl Tuning {
    /// Frequenza del La4 risultante dall'intonazione.
    pub fn a4_hz(&self) -> f32 {
        440.0 * 2f32.powf(self.tune_cents / 1200.0)
    }
    /// Scarto statico (cent) della nota MIDI `n` rispetto al temperamento equabile a 440 Hz.
    pub fn cents(&self, n: u8) -> f32 {
        let pc = |root: u8| ((n as i32 - root as i32).rem_euclid(12)) as usize;
        let table = match self.mode {
            TuningMode::Equal | TuningMode::Hermode => 0.0,
            TuningMode::Fixed => FIXED_SCALES.get(self.fixed_type as usize).map(|s| s.1[pc(self.fixed_root)]).unwrap_or(0.0),
            TuningMode::User => self.user[pc(self.user_root)],
        };
        // Stretch: fino a ±stretch cent alle estremità (lineare per ottava dal Do centrale).
        let stretch = if self.mode == TuningMode::User {
            let d = n as f32 - 60.0;
            if d > 0.0 { self.stretch_upper * d / 67.0 } else { -self.stretch_lower * (-d) / 60.0 }
        } else {
            0.0
        };
        self.tune_cents + table + stretch
    }
    /// Hermode Tuning: correzioni dinamiche (cent) per le note suonate insieme. Le terze e le
    /// quinte (e le settime naturali nel modo Pop/Jazz) diventano pure rispetto alla fondamentale
    /// dell'accordo, la somma degli scarti è riportata a zero, il tutto scalato dalla profondità.
    pub fn hermode(&self, held: &[u8]) -> Vec<f32> {
        let mut out = vec![0.0; held.len()];
        if self.mode != TuningMode::Hermode || held.len() < 2 || self.hmt_depth <= 0.0 {
            return out;
        }
        let pcs: Vec<u8> = held.iter().map(|n| n % 12).collect();
        // Fondamentale: la classe di altezza che spiega più note come terza, quinta o settima.
        let score = |r: u8| pcs.iter().filter(|&&p| matches!((p + 12 - r) % 12, 0 | 3 | 4 | 7 | 10)).count();
        let root = (0..12u8).filter(|r| pcs.contains(r)).max_by_key(|&r| (score(r), std::cmp::Reverse(r))).unwrap_or(pcs[0]);
        // Il modo Barocco riduce un po' la purezza (centro armonico non noto).
        let base = self.hmt_depth.clamp(0.0, 100.0) / 100.0 * if self.hmt_type == 2 { 0.8 } else { 1.0 };
        for (i, &p) in pcs.iter().enumerate() {
            out[i] = match (p + 12 - root) % 12 {
                4 => -13.7,
                3 => 15.6,
                7 => 2.0,
                9 => -15.6,
                8 => 13.7,
                10 if self.hmt_type == 1 => -31.2,
                _ => 0.0,
            } * base;
        }
        let mean = out.iter().sum::<f32>() / out.len() as f32;
        for c in &mut out {
            *c -= mean;
        }
        out
    }
}

// ------------------------------------------------------------------ insieme

/// Impostazioni del progetto della Fase 19 (campo `ProjectSettings::ext`).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ProjExt {
    // Generali
    pub reset_rec_enable_inst: bool,
    pub region_auto_priority: bool,
    pub preset_value_without_region_auto: bool,
    // Audio
    pub pan_law: PanLaw,
    pub pan_law_balancers: bool,
    pub loops_hq: bool,
    pub auto_channel_strips: bool,
    pub auto_channel_names: bool,
    // Ritmo smart
    pub new_recordings: FlexDefault,
    pub trim_new_recordings: bool,
    pub imported: FlexDefault,
    pub trim_imported: bool,
    /// Rilevamento dei loop all'importazione (Fase 26): imposta il ritmo del file a un valore
    /// costante e allinea l'inizio della regione a un battere.
    pub loop_detection: bool,
    pub multitrack_edit_group: bool,
    /// Risoluzione del ritmo esportato: false = Smussato, true = Battiti.
    pub export_tempo_beats: bool,
    pub free_tempo: FreeTempoDefault,
    // MIDI ▸ Generali
    pub send_inst_on_load: bool,
    pub send_faders_on_load: bool,
    pub cc7_10_volume_pan: bool,
    pub sysex_thru: bool,
    /// Traccia (strumento) senza MIDI Thru; None = Non assegnato.
    pub no_thru_track: Option<u64>,
    pub input_filter: InputFilter,
    pub chase: ChaseEvents,
    pub clip_length: ClipLength,
    pub tuning: Tuning,
    // Risorse
    pub copy_sampler: bool,
    pub copy_alchemy: bool,
    pub copy_ultrabeat: bool,
    pub copy_ir: bool,
    pub copy_library: bool,
}

impl Default for ProjExt {
    fn default() -> Self {
        ProjExt {
            reset_rec_enable_inst: false,
            region_auto_priority: true,
            preset_value_without_region_auto: true,
            // B-068: default di Logic «−3 dB con compensazione».
            pan_law: PanLaw::Minus3Comp,
            pan_law_balancers: false,
            loops_hq: true,
            auto_channel_strips: true,
            auto_channel_names: true,
            new_recordings: FlexDefault::FlexOff,
            trim_new_recordings: false,
            imported: FlexDefault::FlexOff,
            trim_imported: false,
            loop_detection: true,
            multitrack_edit_group: true,
            export_tempo_beats: false,
            free_tempo: FreeTempoDefault::Ask,
            send_inst_on_load: true,
            send_faders_on_load: false,
            cc7_10_volume_pan: false,
            sysex_thru: false,
            no_thru_track: None,
            input_filter: InputFilter::default(),
            chase: ChaseEvents::default(),
            clip_length: ClipLength::default(),
            tuning: Tuning::default(),
            copy_sampler: true,
            copy_alchemy: true,
            copy_ultrabeat: true,
            copy_ir: true,
            copy_library: false,
        }
    }
}

// ------------------------------------------------------------------ preferenze del motore

/// Impostazioni ▸ Audio ▸ Generali ▸ Compensazione latenza plug-in.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum PdcMode {
    Off,
    AudioInstrument,
    #[default]
    All,
}

impl PdcMode {
    pub const ALL: [PdcMode; 3] = [PdcMode::Off, PdcMode::AudioInstrument, PdcMode::All];
    pub fn label(self) -> &'static str {
        match self {
            PdcMode::Off => tx("Disattivata", "Off"),
            PdcMode::AudioInstrument => tx("Tracce audio e strumenti software", "Audio and Software Instrument Tracks"),
            PdcMode::All => tx("Tutto (consigliato)", "All (recommended)"),
        }
    }
}

/// Impostazioni ▸ MIDI ▸ Messaggi di reset: cosa inviano i comandi di reset.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ResetMsgs {
    // Strumenti software
    pub sw_sustain: bool,
    pub sw_foot: bool,
    pub sw_breath: bool,
    pub sw_mod: bool,
    pub sw_aftertouch: bool,
    pub sw_pitch: bool,
    // MIDI esterno
    pub ext_all_notes_off: bool,
    pub ext_reset_controls: bool,
    pub ext_sustain: bool,
    pub ext_foot: bool,
    pub ext_breath: bool,
    pub ext_mod: bool,
    pub ext_aftertouch: bool,
    pub ext_pitch: bool,
    pub ext_send_inst_settings: bool,
}

impl Default for ResetMsgs {
    fn default() -> Self {
        ResetMsgs {
            sw_sustain: true,
            sw_foot: true,
            sw_breath: true,
            sw_mod: true,
            sw_aftertouch: true,
            sw_pitch: true,
            ext_all_notes_off: false,
            ext_reset_controls: false,
            ext_sustain: true,
            ext_foot: true,
            ext_breath: true,
            ext_mod: true,
            ext_aftertouch: true,
            ext_pitch: true,
            ext_send_inst_settings: false,
        }
    }
}

impl ResetMsgs {
    /// Messaggi per gli strumenti software (`ext = false`) o le porte MIDI esterne.
    pub fn messages(&self, ext: bool) -> Vec<crate::plugin::MidiMsg> {
        use crate::plugin::MidiMsg as M;
        let mut v = Vec::new();
        let f = if ext {
            [self.ext_sustain, self.ext_foot, self.ext_breath, self.ext_mod, self.ext_aftertouch, self.ext_pitch]
        } else {
            [self.sw_sustain, self.sw_foot, self.sw_breath, self.sw_mod, self.sw_aftertouch, self.sw_pitch]
        };
        if ext && self.ext_all_notes_off {
            v.push(M::Cc { cc: 123, value: 0 });
        }
        if ext && self.ext_reset_controls {
            v.push(M::Cc { cc: 121, value: 0 });
        }
        for (on, m) in f.into_iter().zip([M::Cc { cc: 64, value: 0 }, M::Cc { cc: 4, value: 0 }, M::Cc { cc: 2, value: 0 }, M::Cc { cc: 1, value: 0 }, M::Aftertouch(0), M::PitchBend(8192)]) {
            if on {
                v.push(m);
            }
        }
        v
    }
}

/// Preferenze dell'app usate dal thread audio (Command::SetPrefs).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct EnginePrefs {
    /// Livello Dim (0…−30 dB).
    pub dim_db: f32,
    pub pdc: PdcMode,
    /// Pre-roll di riproduzione: si parte un po' prima per non perdere i transienti.
    pub playback_preroll: bool,
    /// Limite della modalità a bassa latenza (ms, fino a 30).
    pub low_latency_ms: f32,
    pub reset: ResetMsgs,
    /// Monitoraggio d'ingresso solo per la traccia in evidenza (come in GarageBand).
    pub monitor_focused_only: bool,
}

impl Default for EnginePrefs {
    fn default() -> Self {
        EnginePrefs { dim_db: crate::engine::DIM_DB, pdc: PdcMode::All, playback_preroll: true, low_latency_ms: 5.0, reset: ResetMsgs::default(), monitor_focused_only: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::db_to_gain;

    #[test]
    fn pan_laws() {
        let near = |a: f32, b: f32| (a - b).abs() < 2e-3;
        for law in PanLaw::ALL {
            let (c, comp) = law.center();
            let (l, r) = law.mono_gains(0.0);
            let want = if comp { 1.0 } else { db_to_gain(-c) };
            assert!(near(l, want) && near(r, want), "{law:?} {l} {r}");
            let (l, r) = law.mono_gains(-1.0);
            let side = if comp { db_to_gain(c) } else { 1.0 };
            assert!((l / side - 1.0).abs() < 4e-3 && r.abs() < 1e-3, "{law:?} sinistra {l} {r}");
        }
        // −3 dB è il pan a potenza costante classico.
        let (l, r) = PanLaw::Minus3.mono_gains(0.3);
        let (a, b) = crate::dsp::pan_gains(0.3);
        assert!(near(l, a) && near(r, b));
        // Bilanciamento: compensazione solo se richiesta.
        assert_eq!(PanLaw::Minus3Comp.balance_gains(-1.0, false), (1.0, 0.0));
        let (l, _) = PanLaw::Minus3Comp.balance_gains(-1.0, true);
        assert!(near(l, db_to_gain(3.0)));
        assert_eq!(PanLaw::Minus3Comp.balance_gains(0.0, true), (1.0, 1.0));
    }

    #[test]
    fn tuning_tables() {
        let mut t = Tuning::default();
        assert_eq!(t.cents(69), 0.0);
        t.tune_cents = -10.0;
        assert!((t.a4_hz() - 440.0 * 2f32.powf(-10.0 / 1200.0)).abs() < 1e-3);
        assert_eq!(t.cents(60), -10.0);
        t.tune_cents = 0.0;
        t.mode = TuningMode::Fixed;
        t.fixed_type = 0;
        assert!((t.cents(64) - -13.7).abs() < 1e-3, "terza pura");
        t.fixed_root = 2; // Re: il Fa# è la terza
        assert!((t.cents(66) - -13.7).abs() < 1e-3);
        t.mode = TuningMode::User;
        t.user[7] = 5.0;
        assert_eq!(t.cents(67), 5.0);
        t.stretch_upper = 20.0;
        assert!(t.cents(127) > t.cents(67));
        t.stretch_lower = 20.0;
        assert!(t.cents(0) < -10.0);
        // Hermode: Do-Mi-Sol → terza abbassata, quinta alzata, somma zero.
        t.mode = TuningMode::Hermode;
        let h = t.hermode(&[60, 64, 67]);
        assert!(h[1] < h[0] && h[2] > h[1]);
        assert!(h.iter().sum::<f32>().abs() < 1e-3);
        t.hmt_depth = 0.0;
        assert!(t.hermode(&[60, 64, 67]).iter().all(|c| *c == 0.0));
    }

    #[test]
    fn filters_and_resets() {
        use crate::plugin::MidiMsg as M;
        let f = InputFilter { control: true, ..Default::default() };
        assert!(f.blocks(&M::Cc { cc: 1, value: 3 }));
        assert!(!f.blocks(&M::NoteOn { pitch: 60, velocity: 9 }));
        let c = ChaseEvents { cc_64_71: false, ..Default::default() };
        assert!(!c.cc(64) && c.cc(7) && c.cc(100));
        let cl = ClipLength { cc11: false, ..Default::default() };
        assert_eq!(cl.reset_for(crate::model::CtrlKind::PitchBend, 0), Some(M::PitchBend(8192)));
        assert_eq!(cl.reset_for(crate::model::CtrlKind::Control, 11), None);
        let r = ResetMsgs::default();
        assert!(r.messages(false).contains(&M::Cc { cc: 64, value: 0 }));
        assert!(!r.messages(true).contains(&M::Cc { cc: 123, value: 0 }));
        let r = ResetMsgs { ext_all_notes_off: true, sw_pitch: false, ..Default::default() };
        assert!(r.messages(true).contains(&M::Cc { cc: 123, value: 0 }));
        assert!(!r.messages(false).contains(&M::PitchBend(8192)));
    }
}
