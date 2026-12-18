//! Surround e Spatial Audio (Fase 17): formati surround del progetto, Surround Panner,
//! Surround Balancer, 3D Object Panner, bus multicanale interno, effetti multicanale del canale
//! surround master, renderer per Spatial Audio (letto, oggetti, formati di monitoraggio,
//! downmix e trim, binaurale semplice) e misuratori multicanale.
//!
//! Il renderer è di Sonora (non quello certificato): stessi parametri e flusso del segnale del
//! manuale, algoritmi propri.

use crate::lang::tx;
use crate::mix::{AutoParam, Output};
use crate::model::{Instrument, Project, Track, db_to_gain};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};

/// Canali (altoparlanti) possibili. L'ordine della dichiarazione è l'ordine canonico interno
/// (quello dei file WAVE multicanale e di SMPTE/ITU).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub enum Spk {
    L,
    R,
    C,
    Lfe,
    Ls,
    Rs,
    Lc,
    Rc,
    S,
    Lm,
    Rm,
    Ltm,
    Rtm,
    Lt,
    Rt,
    Lts,
    Rts,
}

/// Numero di canali interni (uno per altoparlante possibile).
pub const NSPK: usize = 17;

pub const ALL_SPK: [Spk; NSPK] = [Spk::L, Spk::R, Spk::C, Spk::Lfe, Spk::Ls, Spk::Rs, Spk::Lc, Spk::Rc, Spk::S, Spk::Lm, Spk::Rm, Spk::Ltm, Spk::Rtm, Spk::Lt, Spk::Rt, Spk::Lts, Spk::Rts];

impl Spk {
    pub fn idx(self) -> usize {
        self as usize
    }
    /// Sigla del manuale (L, C, R, Ls…).
    pub fn label(self) -> &'static str {
        match self {
            Spk::L => "L",
            Spk::R => "R",
            Spk::C => "C",
            Spk::Lfe => "LFE",
            Spk::Ls => "Ls",
            Spk::Rs => "Rs",
            Spk::Lc => "Lc",
            Spk::Rc => "Rc",
            Spk::S => "S",
            Spk::Lm => "Lm",
            Spk::Rm => "Rm",
            Spk::Ltm => "Ltm",
            Spk::Rtm => "Rtm",
            Spk::Lt => "Lt",
            Spk::Rt => "Rt",
            Spk::Lts => "Lts",
            Spk::Rts => "Rts",
        }
    }
    /// Nome per esteso (assegnazioni I/O, lista del letto surround).
    pub fn name(self) -> &'static str {
        match self {
            Spk::L => tx("Sinistro", "Left"),
            Spk::R => tx("Destro", "Right"),
            Spk::C => tx("Centrale", "Center"),
            Spk::Lfe => "LFE",
            Spk::Ls => tx("Surround sinistro", "L. Surround"),
            Spk::Rs => tx("Surround destro", "R. Surround"),
            Spk::Lc => tx("Centrale sinistro", "L. Center"),
            Spk::Rc => tx("Centrale destro", "R. Center"),
            Spk::S => tx("Surround", "Surround"),
            Spk::Lm => tx("Medio sinistro", "L. Mid"),
            Spk::Rm => tx("Medio destro", "R. Mid"),
            Spk::Ltm => tx("Superiore medio sinistro", "L. Top Mid"),
            Spk::Rtm => tx("Superiore medio destro", "R. Top Mid"),
            Spk::Lt => tx("Superiore sinistro", "L. Top"),
            Spk::Rt => tx("Superiore destro", "R. Top"),
            Spk::Lts => tx("Superiore surround sinistro", "L. Top Surround"),
            Spk::Rts => tx("Superiore surround destro", "R. Top Surround"),
        }
    }
    /// Estensione predefinita del bounce diviso (Bounce Extensions).
    pub fn default_ext(self) -> String {
        format!(".{}", self.label())
    }
    /// Altoparlante superiore (in alto)?
    pub fn is_top(self) -> bool {
        matches!(self, Spk::Ltm | Spk::Rtm | Spk::Lt | Spk::Rt | Spk::Lts | Spk::Rts)
    }
    /// Azimut nello spazio del Surround Panner (gradi, 0 davanti, positivo a destra): la griglia
    /// del panner è divisa in otto settori di 45°.
    pub fn az(self) -> f32 {
        match self {
            Spk::C | Spk::Lfe => 0.0,
            Spk::L | Spk::Lt => -45.0,
            Spk::R | Spk::Rt => 45.0,
            Spk::Lc => -22.5,
            Spk::Rc => 22.5,
            Spk::Lm | Spk::Ltm => -90.0,
            Spk::Rm | Spk::Rtm => 90.0,
            Spk::Ls | Spk::Lts => -135.0,
            Spk::Rs | Spk::Rts => 135.0,
            Spk::S => 180.0,
        }
    }
    /// Angolo fisico reale (raccomandazione ITU) per il renderer binaurale: (azimut, elevazione).
    pub fn real_angle(self) -> (f32, f32) {
        match self {
            Spk::L => (-30.0, 0.0),
            Spk::R => (30.0, 0.0),
            Spk::C | Spk::Lfe => (0.0, 0.0),
            Spk::Lc => (-15.0, 0.0),
            Spk::Rc => (15.0, 0.0),
            Spk::Lm => (-90.0, 0.0),
            Spk::Rm => (90.0, 0.0),
            Spk::Ls => (-135.0, 0.0),
            Spk::Rs => (135.0, 0.0),
            Spk::S => (180.0, 0.0),
            Spk::Ltm => (-90.0, 60.0),
            Spk::Rtm => (90.0, 60.0),
            Spk::Lt => (-45.0, 45.0),
            Spk::Rt => (45.0, 45.0),
            Spk::Lts => (-135.0, 45.0),
            Spk::Rts => (135.0, 45.0),
        }
    }
    /// Posizione nella stanza (cubo −1…1; x sinistra/destra, y dietro/davanti, z 0…1 altezza).
    pub fn cube(self) -> [f32; 3] {
        match self {
            Spk::L => [-1.0, 1.0, 0.0],
            Spk::R => [1.0, 1.0, 0.0],
            Spk::C | Spk::Lfe => [0.0, 1.0, 0.0],
            Spk::Lc => [-0.5, 1.0, 0.0],
            Spk::Rc => [0.5, 1.0, 0.0],
            Spk::Lm => [-1.0, 0.0, 0.0],
            Spk::Rm => [1.0, 0.0, 0.0],
            Spk::Ls => [-1.0, -1.0, 0.0],
            Spk::Rs => [1.0, -1.0, 0.0],
            Spk::S => [0.0, -1.0, 0.0],
            Spk::Ltm => [-1.0, 0.0, 1.0],
            Spk::Rtm => [1.0, 0.0, 1.0],
            Spk::Lt => [-1.0, 0.5, 1.0],
            Spk::Rt => [1.0, 0.5, 1.0],
            Spk::Lts => [-1.0, -0.5, 1.0],
            Spk::Rts => [1.0, -0.5, 1.0],
        }
    }
    /// Nome dell'altoparlante nell'ADM (speakerLabel) e nel letto di un mix Dolby Atmos.
    pub fn adm_label(self) -> &'static str {
        match self {
            Spk::L => "RC_L",
            Spk::R => "RC_R",
            Spk::C => "RC_C",
            Spk::Lfe => "RC_LFE",
            Spk::Ls => "RC_Lrs",
            Spk::Rs => "RC_Rrs",
            Spk::Lc => "RC_Lc",
            Spk::Rc => "RC_Rc",
            Spk::S => "RC_Cs",
            Spk::Lm => "RC_Lss",
            Spk::Rm => "RC_Rss",
            Spk::Ltm => "RC_Lts",
            Spk::Rtm => "RC_Rts",
            Spk::Lt => "RC_Ltf",
            Spk::Rt => "RC_Rtf",
            Spk::Lts => "RC_Ltr",
            Spk::Rts => "RC_Rtr",
        }
    }
    pub fn from_adm_label(s: &str) -> Option<Spk> {
        let s = s.trim().trim_start_matches("RC_").trim_start_matches("urn:itu:bs:2051:0:speaker:");
        Some(match s {
            "L" | "M+030" | "M+SC" => Spk::L,
            "R" | "M-030" | "M-SC" => Spk::R,
            "C" | "M+000" => Spk::C,
            "LFE" | "LFE1" | "LFE+000" => Spk::Lfe,
            "Ls" | "Lrs" | "M+110" | "M+135" => Spk::Ls,
            "Rs" | "Rrs" | "M-110" | "M-135" => Spk::Rs,
            "Lc" | "M+015" => Spk::Lc,
            "Rc" | "M-015" => Spk::Rc,
            "Cs" | "S" | "M+180" => Spk::S,
            "Lss" | "Lm" | "M+090" => Spk::Lm,
            "Rss" | "Rm" | "M-090" => Spk::Rm,
            "Lts" if false => Spk::Ltm,
            "Ltm" | "U+090" => Spk::Ltm,
            "Rtm" | "U-090" => Spk::Rtm,
            "Ltf" | "Lt" | "U+030" | "U+045" => Spk::Lt,
            "Rtf" | "Rt" | "U-030" | "U-045" => Spk::Rt,
            "Ltr" | "Ltb" | "U+110" | "U+135" => Spk::Lts,
            "Rtr" | "Rtb" | "U-110" | "U-135" => Spk::Rts,
            _ => return None,
        })
    }
}

/// Formato surround del progetto (Impostazioni progetto ▸ Audio ▸ Generali).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SurroundFormat {
    Quad,
    Lcrs,
    #[default]
    F51,
    F61,
    F71,
    F71Sdds,
    F512,
    F514,
    F712,
    F714,
}

impl SurroundFormat {
    /// I 10 formati, nell'ordine del menu a comparsa del manuale.
    pub const ALL: [SurroundFormat; 10] = [SurroundFormat::Quad, SurroundFormat::Lcrs, SurroundFormat::F51, SurroundFormat::F61, SurroundFormat::F71, SurroundFormat::F71Sdds, SurroundFormat::F512, SurroundFormat::F514, SurroundFormat::F712, SurroundFormat::F714];
    /// Formati del letto surround in un progetto Spatial Audio con Dolby Atmos.
    pub const ATMOS: [SurroundFormat; 3] = [SurroundFormat::F51, SurroundFormat::F71, SurroundFormat::F712];

    /// Nome nel menu.
    pub fn name(self) -> &'static str {
        match self {
            SurroundFormat::Quad => tx("Quadrifonico", "Quadraphonic"),
            SurroundFormat::Lcrs => "LCRS (Pro Logic)",
            SurroundFormat::F51 => "5.1 (ITU 775)",
            SurroundFormat::F61 => "6.1 (ES/EX)",
            SurroundFormat::F71 => "7.1",
            SurroundFormat::F71Sdds => "7.1 (SDDS)",
            SurroundFormat::F512 => "5.1.2",
            SurroundFormat::F514 => "5.1.4",
            SurroundFormat::F712 => "7.1.2",
            SurroundFormat::F714 => "7.1.4",
        }
    }
    /// Nome breve (indicatore del formato surround).
    pub fn short(self) -> &'static str {
        match self {
            SurroundFormat::Quad => "Quad",
            SurroundFormat::Lcrs => "LCRS",
            SurroundFormat::F51 => "5.1",
            SurroundFormat::F61 => "6.1",
            SurroundFormat::F71 => "7.1",
            SurroundFormat::F71Sdds => "7.1 SDDS",
            SurroundFormat::F512 => "5.1.2",
            SurroundFormat::F514 => "5.1.4",
            SurroundFormat::F712 => "7.1.2",
            SurroundFormat::F714 => "7.1.4",
        }
    }
    /// Altoparlanti del formato, nell'ordine canonico.
    pub fn speakers(self) -> &'static [Spk] {
        use Spk::*;
        match self {
            SurroundFormat::Quad => &[L, R, Ls, Rs],
            SurroundFormat::Lcrs => &[L, R, C, S],
            SurroundFormat::F51 => &[L, R, C, Lfe, Ls, Rs],
            SurroundFormat::F61 => &[L, R, C, Lfe, Ls, Rs, S],
            SurroundFormat::F71 => &[L, R, C, Lfe, Ls, Rs, Lm, Rm],
            SurroundFormat::F71Sdds => &[L, R, C, Lfe, Ls, Rs, Lc, Rc],
            SurroundFormat::F512 => &[L, R, C, Lfe, Ls, Rs, Ltm, Rtm],
            SurroundFormat::F514 => &[L, R, C, Lfe, Ls, Rs, Lt, Rt, Lts, Rts],
            SurroundFormat::F712 => &[L, R, C, Lfe, Ls, Rs, Lm, Rm, Ltm, Rtm],
            SurroundFormat::F714 => &[L, R, C, Lfe, Ls, Rs, Lm, Rm, Lt, Rt, Lts, Rts],
        }
    }
    /// Canali secondo la tabella "Surround format channel distribution" del manuale.
    pub fn table_order(self) -> Vec<Spk> {
        use Spk::*;
        match self {
            SurroundFormat::Quad => vec![L, R, Ls, Rs],
            SurroundFormat::Lcrs => vec![L, C, R, S],
            SurroundFormat::F51 => vec![L, C, R, Ls, Rs, Lfe],
            SurroundFormat::F512 => vec![L, C, R, Ls, Rs, Ltm, Rtm, Lfe],
            SurroundFormat::F514 => vec![L, C, R, Ls, Rs, Lt, Rt, Lts, Rts, Lfe],
            SurroundFormat::F61 => vec![L, C, R, Ls, S, Rs, Lfe],
            SurroundFormat::F71 => vec![L, C, R, Lm, Rm, Ls, Rs, Lfe],
            SurroundFormat::F71Sdds => vec![L, Lc, C, Rc, R, Ls, Rs, Lfe],
            SurroundFormat::F712 => vec![L, C, R, Lm, Rm, Ls, Rs, Ltm, Rtm, Lfe],
            SurroundFormat::F714 => vec![L, C, R, Lm, Rm, Ls, Rs, Lt, Rt, Lts, Rts, Lfe],
        }
    }
    pub fn channels(self) -> usize {
        self.speakers().len()
    }
    pub fn has_height(self) -> bool {
        self.speakers().iter().any(|s| s.is_top())
    }
    pub fn has(self, s: Spk) -> bool {
        self.speakers().contains(&s)
    }
    /// Posizioni a livello delle orecchie (i punti attorno al Surround Panner).
    pub fn ear(self) -> Vec<Spk> {
        self.speakers().iter().copied().filter(|s| !s.is_top() && *s != Spk::Lfe).collect()
    }
    pub fn tops(self) -> Vec<Spk> {
        self.speakers().iter().copied().filter(|s| s.is_top()).collect()
    }
}

/// Spatial Audio del progetto (Impostazioni progetto ▸ Audio ▸ Generali).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpatialAudio {
    #[default]
    Off,
    DolbyAtmos,
}

/// Ordine dei canali nei misuratori multicanale (Impostazioni ▸ Vista ▸ Mixer).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MeterOrder {
    Dts,
    #[default]
    Smpte,
    Clockwise,
    Film,
}

impl MeterOrder {
    pub const ALL: [MeterOrder; 4] = [MeterOrder::Dts, MeterOrder::Smpte, MeterOrder::Clockwise, MeterOrder::Film];
    pub fn name(self) -> &'static str {
        match self {
            MeterOrder::Dts => "DTS",
            MeterOrder::Smpte => "SMPTE/ITU",
            MeterOrder::Clockwise => tx("In senso orario", "Clockwise"),
            MeterOrder::Film => tx("Film", "Film"),
        }
    }
    /// Ordine dei canali di `spks` (le tabelle 5.1 e 7.1.4 del manuale).
    pub fn order(self, spks: &[Spk]) -> Vec<Spk> {
        let ear: Vec<Spk> = spks.iter().copied().filter(|s| !s.is_top() && *s != Spk::Lfe).collect();
        let tops: Vec<Spk> = spks.iter().copied().filter(|s| s.is_top()).collect();
        let lfe = spks.contains(&Spk::Lfe);
        let rank = |s: &Spk, table: &[Spk]| table.iter().position(|x| x == s).unwrap_or(99);
        let top_std = [Spk::Lt, Spk::Rt, Spk::Ltm, Spk::Rtm, Spk::Lts, Spk::Rts];
        let mut out = Vec::new();
        match self {
            MeterOrder::Smpte => return spks.to_vec(),
            MeterOrder::Dts => {
                let t = [Spk::L, Spk::R, Spk::Ls, Spk::Rs, Spk::Lm, Spk::Rm, Spk::Lc, Spk::Rc, Spk::S, Spk::C];
                let mut e = ear.clone();
                e.sort_by_key(|s| rank(s, &t));
                out.extend(e);
                if lfe {
                    out.push(Spk::Lfe);
                }
                let mut tp = tops.clone();
                tp.sort_by_key(|s| rank(s, &top_std));
                out.extend(tp);
            }
            MeterOrder::Clockwise => {
                let key = |s: &Spk| {
                    let a = s.az();
                    // Partenza dal retro sinistro, in senso orario; il surround centrale apre la fila.
                    if a >= 180.0 { -180.0 } else { a }
                };
                let mut e = ear.clone();
                e.sort_by(|a, b| key(a).total_cmp(&key(b)));
                out.extend(e);
                if lfe {
                    out.push(Spk::Lfe);
                }
                let mut tp = tops.clone();
                tp.sort_by(|a, b| key(a).total_cmp(&key(b)));
                out.extend(tp);
            }
            MeterOrder::Film => {
                let t = [Spk::L, Spk::Lc, Spk::C, Spk::Rc, Spk::R, Spk::Lm, Spk::Rm, Spk::Ls, Spk::S, Spk::Rs];
                let mut e = ear.clone();
                e.sort_by_key(|s| rank(s, &t));
                out.extend(e);
                if lfe {
                    out.push(Spk::Lfe);
                }
                let mut tp = tops.clone();
                tp.sort_by_key(|s| rank(s, &top_std));
                out.extend(tp);
            }
        }
        out
    }
}

/// Pulsanti di inizializzazione delle assegnazioni I/O (Default, ITU, WG-4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IoInit {
    Default,
    Itu,
    Wg4,
}

impl IoInit {
    /// Uscita (1…) di ogni altoparlante del formato, nell'ordine canonico.
    pub fn map(self, f: SurroundFormat) -> Vec<u8> {
        let order = match self {
            IoInit::Default => MeterOrder::Dts.order(f.speakers()),
            IoInit::Itu => f.speakers().to_vec(),
            IoInit::Wg4 => MeterOrder::Film.order(f.speakers()),
        };
        f.speakers().iter().map(|s| order.iter().position(|x| x == s).map(|p| p as u8 + 1).unwrap_or(0)).collect()
    }
}

/// Assegnazione di un formato: uscita (o ingresso) 1… per ogni altoparlante; 0 = nessuna.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IoMap {
    pub format: SurroundFormat,
    pub chans: Vec<u8>,
}

/// Impostazioni ▸ Audio ▸ Assegnazioni I/O (Uscita, Estensioni bounce, Ingresso).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IoAssign {
    /// Menu "Mostra come".
    pub show_as: SurroundFormat,
    pub outputs: Vec<IoMap>,
    pub inputs: Vec<IoMap>,
    /// Estensioni dei file del bounce diviso, per altoparlante (ordine di `ALL_SPK`).
    pub ext: Vec<String>,
}

impl Default for IoAssign {
    fn default() -> Self {
        IoAssign { show_as: SurroundFormat::F51, outputs: Vec::new(), inputs: Vec::new(), ext: default_exts() }
    }
}

pub fn default_exts() -> Vec<String> {
    ALL_SPK.iter().map(|s| s.default_ext()).collect()
}

impl IoAssign {
    pub fn output_of(&self, f: SurroundFormat) -> Vec<u8> {
        self.outputs.iter().find(|m| m.format == f && m.chans.len() == f.channels()).map(|m| m.chans.clone()).unwrap_or_else(|| IoInit::Default.map(f))
    }
    pub fn input_of(&self, f: SurroundFormat) -> Vec<u8> {
        self.inputs.iter().find(|m| m.format == f && m.chans.len() == f.channels()).map(|m| m.chans.clone()).unwrap_or_else(|| IoInit::Default.map(f))
    }
    fn set(list: &mut Vec<IoMap>, f: SurroundFormat, chans: Vec<u8>) {
        match list.iter_mut().find(|m| m.format == f) {
            Some(m) => m.chans = chans,
            None => list.push(IoMap { format: f, chans }),
        }
    }
    pub fn set_output(&mut self, f: SurroundFormat, chans: Vec<u8>) {
        Self::set(&mut self.outputs, f, chans);
    }
    pub fn set_input(&mut self, f: SurroundFormat, chans: Vec<u8>) {
        Self::set(&mut self.inputs, f, chans);
    }
    /// Uscita assegnata a un altoparlante di un formato (anche il formato di monitoraggio).
    pub fn out_for(&self, f: SurroundFormat, s: Spk) -> u8 {
        let map = self.output_of(f);
        f.speakers().iter().position(|x| *x == s).and_then(|i| map.get(i).copied()).unwrap_or(0)
    }
    pub fn ext_of(&self, s: Spk) -> String {
        self.ext.get(s.idx()).filter(|e| !e.is_empty()).cloned().unwrap_or_else(|| s.default_ext())
    }
}

// ------------------------------------------------------------------ parametri del panner

/// Modalità di rendering binaurale (renderer binaurale): distanza percepita.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinauralMode {
    Off,
    Near,
    #[default]
    Mid,
    Far,
}

impl BinauralMode {
    pub const ALL: [BinauralMode; 4] = [BinauralMode::Off, BinauralMode::Near, BinauralMode::Mid, BinauralMode::Far];
    pub fn name(self) -> &'static str {
        match self {
            BinauralMode::Off => tx("Off", "Off"),
            BinauralMode::Near => tx("Vicino", "Near"),
            BinauralMode::Mid => tx("Medio", "Mid"),
            BinauralMode::Far => tx("Lontano", "Far"),
        }
    }
}

/// Posizione di un oggetto (3D Object Panner).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ObjPos {
    /// Sinistra/destra: −1 sinistra, 0 centro, +1 destra.
    pub x: f32,
    /// Dietro/davanti: −1 dietro, 0 ascoltatore, +1 davanti.
    pub y: f32,
    /// Elevazione: 0 orecchie, 1 soffitto.
    pub z: f32,
    /// Dimensione (0…1): immagine più diffusa.
    pub size: f32,
    /// Spread degli oggetti stereo (−1…1; negativo: canali invertiti).
    pub spread: f32,
}

impl Default for ObjPos {
    fn default() -> Self {
        ObjPos { x: 0.0, y: 1.0, z: 0.0, size: 0.0, spread: 0.5 }
    }
}

/// Parametri del Surround Panner / Surround Balancer / 3D Object Panner di una traccia.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackSurround {
    /// Angolo (gradi −180…180, 0 davanti).
    pub angle: f32,
    /// Diversity (0…1); nel Surround Balancer è Amount.
    pub diversity: f32,
    /// Elevazione (0…90°).
    pub elevation: f32,
    /// Spread delle sorgenti stereo (gradi −180…180).
    pub spread: f32,
    /// Offset di livello del centrale e dell'LFE (+6…−82 dB; −82 = −∞).
    pub center_db: f32,
    pub lfe_db: f32,
    /// Altoparlanti spenti (bit = `Spk::idx`).
    pub off: u32,
    /// Modalità sferica (formati con canali in alto).
    pub spherical: bool,
    /// Separazione (pulsante On/Off e XF, XR, Y).
    pub separation: bool,
    pub xf: f32,
    pub xr: f32,
    pub sep_y: f32,
    /// 3D Object Panner.
    pub obj: ObjPos,
    /// Modalità di rendering binaurale dell'oggetto.
    pub binaural: BinauralMode,
}

pub const MINUS_INF_DB: f32 = -82.0;

impl Default for TrackSurround {
    fn default() -> Self {
        TrackSurround { angle: 0.0, diversity: 0.0, elevation: 0.0, spread: 90.0, center_db: 0.0, lfe_db: MINUS_INF_DB, off: 0, spherical: false, separation: false, xf: 1.0, xr: 1.0, sep_y: 1.0, obj: ObjPos::default(), binaural: BinauralMode::Mid }
    }
}

/// Descrizione di un parametro del panner (automazione, campi numerici).
#[derive(Clone, Copy, Debug)]
pub struct SpatialParam {
    pub it: &'static str,
    pub en: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub unit: &'static str,
}

impl SpatialParam {
    pub fn name(&self) -> &'static str {
        tx(self.it, self.en)
    }
}

const fn sp(it: &'static str, en: &'static str, min: f32, max: f32, default: f32, unit: &'static str) -> SpatialParam {
    SpatialParam { it, en, min, max, default, unit }
}

/// Parametri automatizzabili (sottomenu Principale del menu dei parametri di automazione).
pub const SPATIAL_PARAMS: [SpatialParam; 14] = [
    sp("Angolo surround", "Surround Angle", -180.0, 180.0, 0.0, "°"),
    sp("Diversity surround", "Surround Diversity", 0.0, 1.0, 0.0, ""),
    sp("Elevazione surround", "Surround Elevation", 0.0, 90.0, 0.0, "°"),
    sp("Spread surround", "Surround Spread", -180.0, 180.0, 90.0, "°"),
    sp("Livello centrale", "Center Level", MINUS_INF_DB, 6.0, 0.0, " dB"),
    sp("Livello LFE", "LFE Level", MINUS_INF_DB, 6.0, MINUS_INF_DB, " dB"),
    sp("Separazione XF", "Separation XF", 0.0, 1.0, 1.0, ""),
    sp("Separazione XR", "Separation XR", 0.0, 1.0, 1.0, ""),
    sp("Separazione Y", "Separation Y", 0.0, 1.0, 1.0, ""),
    sp("Oggetto 3D Sinistra/Destra", "3D Object Left/Right", -1.0, 1.0, 0.0, ""),
    sp("Oggetto 3D Dietro/Davanti", "3D Object Back/Front", -1.0, 1.0, 1.0, ""),
    sp("Oggetto 3D Elevazione", "3D Object Elevation", 0.0, 1.0, 0.0, ""),
    sp("Oggetto 3D Dimensione", "3D Object Size", 0.0, 1.0, 0.0, ""),
    sp("Oggetto 3D Spread", "3D Object Spread", -1.0, 1.0, 0.5, ""),
];

impl TrackSurround {
    pub fn get(&self, i: u8) -> f32 {
        match i {
            0 => self.angle,
            1 => self.diversity,
            2 => self.elevation,
            3 => self.spread,
            4 => self.center_db,
            5 => self.lfe_db,
            6 => self.xf,
            7 => self.xr,
            8 => self.sep_y,
            9 => self.obj.x,
            10 => self.obj.y,
            11 => self.obj.z,
            12 => self.obj.size,
            _ => self.obj.spread,
        }
    }
    pub fn set(&mut self, i: u8, v: f32) {
        let Some(d) = SPATIAL_PARAMS.get(i as usize) else { return };
        let v = v.clamp(d.min, d.max);
        match i {
            0 => self.angle = v,
            1 => self.diversity = v,
            2 => self.elevation = v,
            3 => self.spread = v,
            4 => self.center_db = v,
            5 => self.lfe_db = v,
            6 => self.xf = v,
            7 => self.xr = v,
            8 => self.sep_y = v,
            9 => self.obj.x = v,
            10 => self.obj.y = v,
            11 => self.obj.z = v,
            12 => self.obj.size = v,
            _ => self.obj.spread = v,
        }
    }
    pub fn speaker_on(&self, s: Spk) -> bool {
        self.off & (1 << s.idx()) == 0
    }
    pub fn toggle_speaker(&mut self, s: Spk) {
        self.off ^= 1 << s.idx();
    }
    /// Posizione del puck nel campo (x destra, y avanti; raggio 1 = anello esterno).
    pub fn puck(&self) -> (f32, f32) {
        let r = if self.spherical { 1.0 - self.elevation / 90.0 } else { 1.0 - self.diversity };
        let a = self.angle.to_radians();
        (a.sin() * r, a.cos() * r)
    }
    /// Sposta il puck: angolo e diversity (o elevazione in modalità sferica). `lock_div` (Ctrl)
    /// blocca diversity/amount, `lock_angle` (Ctrl+Maiusc) blocca l'angolo.
    pub fn set_puck(&mut self, x: f32, y: f32, lock_div: bool, lock_angle: bool) {
        let r = (x * x + y * y).sqrt().min(1.0);
        if !lock_angle && r > 1e-4 {
            self.angle = x.atan2(y).to_degrees();
        }
        if !lock_div {
            if self.spherical {
                self.elevation = ((1.0 - r) * 90.0).clamp(0.0, 90.0);
            } else {
                self.diversity = (1.0 - r).clamp(0.0, 1.0);
            }
        }
    }
    /// Alt+clic sul puck: angolo e diversity predefiniti.
    pub fn reset_puck(&mut self) {
        self.angle = 0.0;
        self.diversity = 0.0;
        if self.spherical {
            self.elevation = 0.0;
        }
    }
    pub fn reset_separation(&mut self) {
        self.xf = 1.0;
        self.xr = 1.0;
        self.sep_y = 1.0;
    }
    /// Posizioni degli oggetti 3D: uno (mono) o due (stereo L, R).
    pub fn object_points(&self, stereo: bool) -> Vec<[f32; 3]> {
        let o = &self.obj;
        if stereo {
            vec![[(o.x - o.spread).clamp(-1.0, 1.0), o.y, o.z], [(o.x + o.spread).clamp(-1.0, 1.0), o.y, o.z]]
        } else {
            vec![[o.x, o.y, o.z]]
        }
    }
}

/// Copia dei parametri del panner con l'automazione applicata (valori di `auto` se presenti).
pub fn effective(t: &Track, auto: &dyn Fn(AutoParam) -> Option<f32>) -> TrackSurround {
    let mut s = t.surround.clone();
    if t.automation.iter().any(|l| matches!(l.param, AutoParam::Spatial(_))) {
        for i in 0..SPATIAL_PARAMS.len() as u8 {
            if let Some(v) = auto(AutoParam::Spatial(i)) {
                s.set(i, v);
            }
        }
    }
    s
}

/// Tipo di sorgente del canale (decide il tipo di panner).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SrcKind {
    Mono,
    Stereo,
    Surround,
}

pub fn source_kind(t: &Track) -> SrcKind {
    use crate::mix::InputFormat as F;
    match t.input_format {
        F::Surround => return SrcKind::Surround,
        F::Left | F::Right => return SrcKind::Mono,
        _ => {}
    }
    match &t.instrument {
        Instrument::Audio(p) => {
            if p.stereo || t.input_format == F::Stereo {
                SrcKind::Stereo
            } else {
                SrcKind::Mono
            }
        }
        Instrument::Plugin(_) | Instrument::Aux => SrcKind::Stereo,
        _ => {
            if t.input_format == F::Stereo {
                SrcKind::Stereo
            } else {
                SrcKind::Mono
            }
        }
    }
}

/// L'uscita del canale è surround o un oggetto?
pub fn is_spatial_out(o: Output) -> bool {
    matches!(o, Output::Surround | Output::Object)
}

// ------------------------------------------------------------------ calcolo dei guadagni

/// Panning a potenza costante tra altoparlanti adiacenti di un anello.
fn ring_power(ring: &[(Spk, f32)], az: f32, out: &mut [f32; NSPK], weight: f32) {
    match ring.len() {
        0 => {}
        1 => out[ring[0].0.idx()] += weight,
        n => {
            let a = wrap(az);
            for k in 0..n {
                let (s0, a0) = ring[k];
                let (s1, a1) = ring[(k + 1) % n];
                let mut span = a1 - a0;
                if span <= 0.0 {
                    span += 360.0;
                }
                let mut d = a - a0;
                if d < 0.0 {
                    d += 360.0;
                }
                if d <= span + 1e-4 {
                    let f = (d / span).clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
                    out[s0.idx()] += weight * f.cos().powi(2);
                    out[s1.idx()] += weight * f.sin().powi(2);
                    return;
                }
            }
        }
    }
}

fn wrap(a: f32) -> f32 {
    let mut a = a % 360.0;
    if a < -180.0 {
        a += 360.0;
    }
    if a >= 180.0 {
        a -= 360.0;
    }
    a
}

fn sorted_ring(spks: &[Spk]) -> Vec<(Spk, f32)> {
    let mut r: Vec<(Spk, f32)> = spks.iter().map(|s| (*s, wrap(s.az()))).collect();
    r.sort_by(|a, b| a.1.total_cmp(&b.1));
    r
}

/// Guadagni (ampiezza) di una sorgente mono puntiforme nel Surround Panner.
pub fn point_gains(f: SurroundFormat, ts: &TrackSurround, angle: f32) -> [f32; NSPK] {
    let ear: Vec<Spk> = f.ear().into_iter().filter(|s| ts.speaker_on(*s)).collect();
    let tops: Vec<Spk> = f.tops().into_iter().filter(|s| ts.speaker_on(*s)).collect();
    let er = sorted_ring(&ear);
    let tr = sorted_ring(&tops);
    let mut pe = [0f32; NSPK];
    let mut pt = [0f32; NSPK];
    // Diversity: la sorgente si allarga su un arco (fino all'intero cerchio con 1).
    let w = ts.diversity.clamp(0.0, 1.0) * 360.0;
    let k = if w < 0.5 { 1 } else { 48 };
    for i in 0..k {
        let a = if k == 1 { angle } else { angle - w / 2.0 + w * (i as f32 + 0.5) / k as f32 };
        ring_power(&er, a, &mut pe, 1.0 / k as f32);
        ring_power(&tr, a, &mut pt, 1.0 / k as f32);
    }
    // Quota in alto: elevazione; in modalità planare anche la diversity porta il segnale in alto.
    let mut h = if tr.is_empty() { 0.0 } else { ts.elevation.clamp(0.0, 90.0).to_radians().sin().powi(2) };
    if !tr.is_empty() && !ts.spherical {
        h += (1.0 - h) * ts.diversity.clamp(0.0, 1.0) * tops.len() as f32 / (ear.len() + tops.len()).max(1) as f32;
    }
    if er.is_empty() {
        h = if tr.is_empty() { 0.0 } else { 1.0 };
    }
    let mut p = [0f32; NSPK];
    for i in 0..NSPK {
        p[i] = (1.0 - h) * pe[i] + h * pt[i];
    }
    // Separazione (solo senza canali in alto).
    if ts.separation && !f.has_height() {
        let mix = |p: &mut [f32; NSPK], a: Spk, b: Spk, s: f32| {
            let (x, y) = (p[a.idx()], p[b.idx()]);
            let k1 = (1.0 + s) / 2.0;
            let k2 = (1.0 - s) / 2.0;
            p[a.idx()] = k1 * x + k2 * y;
            p[b.idx()] = k1 * y + k2 * x;
        };
        mix(&mut p, Spk::L, Spk::R, ts.xf.clamp(0.0, 1.0));
        mix(&mut p, Spk::Ls, Spk::Rs, ts.xr.clamp(0.0, 1.0));
        mix(&mut p, Spk::Lm, Spk::Rm, ((ts.xf + ts.xr) / 2.0).clamp(0.0, 1.0));
        mix(&mut p, Spk::L, Spk::Ls, ts.sep_y.clamp(0.0, 1.0));
        mix(&mut p, Spk::R, Spk::Rs, ts.sep_y.clamp(0.0, 1.0));
    }
    let mut g = [0f32; NSPK];
    for i in 0..NSPK {
        g[i] = p[i].max(0.0).sqrt();
    }
    g[Spk::C.idx()] *= level(ts.center_db);
    g
}

/// Guadagno di un offset di livello (−82 dB = −∞).
pub fn level(db: f32) -> f32 {
    if db <= MINUS_INF_DB + 0.01 { 0.0 } else { db_to_gain(db) }
}

/// Matrice di panning: righe = canali d'ingresso (1 mono, 2 stereo), colonne = altoparlanti.
pub fn pan_matrix(f: SurroundFormat, ts: &TrackSurround, src: SrcKind) -> [[f32; NSPK]; 2] {
    let lfe_on = f.has(Spk::Lfe);
    let lfe = if lfe_on { level(ts.lfe_db) } else { 0.0 };
    match src {
        SrcKind::Mono => {
            let mut g = point_gains(f, ts, ts.angle);
            g[Spk::Lfe.idx()] = lfe;
            [g, [0.0; NSPK]]
        }
        SrcKind::Stereo => {
            let mut a = point_gains(f, ts, ts.angle - ts.spread / 2.0);
            let mut b = point_gains(f, ts, ts.angle + ts.spread / 2.0);
            a[Spk::Lfe.idx()] = lfe * 0.5;
            b[Spk::Lfe.idx()] = lfe * 0.5;
            [a, b]
        }
        SrcKind::Surround => {
            // Il segnale stereo dello strip viene esteso al formato (L→L, R→R) e bilanciato.
            let g = balancer_gains(f, ts);
            let mut a = [0f32; NSPK];
            let mut b = [0f32; NSPK];
            a[Spk::L.idx()] = g[Spk::L.idx()];
            b[Spk::R.idx()] = g[Spk::R.idx()];
            [a, b]
        }
    }
}

/// Surround Balancer: guadagno di ogni canale della sorgente surround (nessun panning
/// incrociato; Amount abbassa i canali opposti all'angolo, gli altoparlanti spenti tacciono).
pub fn balancer_gains(f: SurroundFormat, ts: &TrackSurround) -> [f32; NSPK] {
    let mut g = [0f32; NSPK];
    let amt = ts.diversity.clamp(0.0, 1.0);
    let e = ts.elevation.clamp(0.0, 90.0).to_radians();
    for &s in f.speakers() {
        if !ts.speaker_on(s) {
            continue;
        }
        let mut v = if s == Spk::Lfe {
            1.0
        } else {
            let d = wrap(s.az() - ts.angle).to_radians();
            (1.0 - amt * (1.0 - d.cos()) / 2.0).max(0.0)
        };
        if f.has_height() && s != Spk::Lfe {
            v *= if s.is_top() { 1.0 } else { e.cos() };
        }
        g[s.idx()] = v;
    }
    g[Spk::C.idx()] *= level(ts.center_db);
    if ts.lfe_db > MINUS_INF_DB {
        g[Spk::Lfe.idx()] *= level(ts.lfe_db);
    }
    g
}

// ------------------------------------------------------------------ renderer degli oggetti

/// Guadagni di una sorgente nello spazio (cubo) su un layout di altoparlanti: panning
/// basato sulla distanza (Sonora), potenza normalizzata; `size` rende l'immagine più diffusa.
pub fn object_gains(layout: &[Spk], p: [f32; 3], size: f32) -> [f32; NSPK] {
    let mut g = [0f32; NSPK];
    let spks: Vec<Spk> = layout.iter().copied().filter(|s| *s != Spk::Lfe).collect();
    if spks.is_empty() {
        return g;
    }
    // Esatto se la sorgente coincide con un altoparlante.
    if size < 1e-3 {
        if let Some(s) = spks.iter().find(|s| {
            let c = s.cube();
            (c[0] - p[0]).abs() < 1e-3 && (c[1] - p[1]).abs() < 1e-3 && (c[2] - p[2]).abs() < 1e-3
        }) {
            g[s.idx()] = 1.0;
            return g;
        }
    }
    let heights = spks.iter().any(|s| s.is_top());
    let zw = if heights { 1.0 } else { 0.0 };
    let size = size.clamp(0.0, 1.0);
    let blur = 0.02 + size * 3.0;
    let a = 3.0 - size * 2.2;
    let mut sum = 0.0;
    for s in &spks {
        let c = s.cube();
        let d2 = (c[0] - p[0]).powi(2) + (c[1] - p[1]).powi(2) + zw * (c[2] - p[2]).powi(2);
        let w = 1.0 / (d2 + blur).powf(a);
        g[s.idx()] = w;
        sum += w * w;
    }
    let k = 1.0 / sum.sqrt().max(1e-9);
    for v in g.iter_mut() {
        *v *= k;
    }
    g
}

// ------------------------------------------------------------------ Dolby Atmos (renderer)

/// Formati di monitoraggio del plug-in Dolby Atmos.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MonitorFormat {
    /// Binaurale (renderer binaurale di Sonora, con le modalità Off/Near/Mid/Far).
    Binaural,
    Direct20,
    Downmix20From51,
    F51,
    F71,
    F512,
    F514,
    #[default]
    F714,
}

impl MonitorFormat {
    pub const ALL: [MonitorFormat; 8] = [MonitorFormat::Binaural, MonitorFormat::Direct20, MonitorFormat::Downmix20From51, MonitorFormat::F51, MonitorFormat::F71, MonitorFormat::F512, MonitorFormat::F514, MonitorFormat::F714];
    pub fn name(self) -> &'static str {
        match self {
            MonitorFormat::Binaural => tx("Binaurale (renderer Sonora)", "Binaural (Sonora Renderer)"),
            MonitorFormat::Direct20 => tx("2.0 diretto", "2.0 Direct"),
            MonitorFormat::Downmix20From51 => tx("2.0 da downmix 5.1", "2.0 from 5.1 Downmix"),
            MonitorFormat::F51 => "5.1",
            MonitorFormat::F71 => "7.1",
            MonitorFormat::F512 => "5.1.2",
            MonitorFormat::F514 => "5.1.4",
            MonitorFormat::F714 => "7.1.4",
        }
    }
    /// Gruppo del menu: 0 binaurale, 1 altoparlanti dedicati.
    pub fn group(self) -> u8 {
        if self == MonitorFormat::Binaural { 0 } else { 1 }
    }
    pub fn layout(self) -> Vec<Spk> {
        match self {
            MonitorFormat::Binaural | MonitorFormat::Direct20 | MonitorFormat::Downmix20From51 => vec![Spk::L, Spk::R],
            MonitorFormat::F51 => SurroundFormat::F51.speakers().to_vec(),
            MonitorFormat::F71 => SurroundFormat::F71.speakers().to_vec(),
            MonitorFormat::F512 => SurroundFormat::F512.speakers().to_vec(),
            MonitorFormat::F514 => SurroundFormat::F514.speakers().to_vec(),
            MonitorFormat::F714 => SurroundFormat::F714.speakers().to_vec(),
        }
    }
    /// Formato surround equivalente (per le assegnazioni I/O delle uscite).
    pub fn surround(self) -> Option<SurroundFormat> {
        match self {
            MonitorFormat::F51 => Some(SurroundFormat::F51),
            MonitorFormat::F71 => Some(SurroundFormat::F71),
            MonitorFormat::F512 => Some(SurroundFormat::F512),
            MonitorFormat::F514 => Some(SurroundFormat::F514),
            MonitorFormat::F714 => Some(SurroundFormat::F714),
            _ => None,
        }
    }
    /// Impostazioni di trim usate (indice dei cinque layout del pannello Downmix e trim).
    pub fn trim_slot(self) -> Option<usize> {
        match self {
            MonitorFormat::Direct20 => Some(0),
            MonitorFormat::Downmix20From51 | MonitorFormat::F51 => Some(1),
            MonitorFormat::F512 => Some(2),
            MonitorFormat::F514 => Some(3),
            MonitorFormat::F71 => Some(4),
            _ => None,
        }
    }
}

/// Algoritmo del menu "5.1 e 5.1.x".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Downmix51 {
    #[default]
    LoRo,
    ProLogicIIx,
    DirectRoomBalance,
    Direct,
}

impl Downmix51 {
    pub const ALL: [Downmix51; 4] = [Downmix51::LoRo, Downmix51::ProLogicIIx, Downmix51::DirectRoomBalance, Downmix51::Direct];
    pub fn name(self) -> &'static str {
        match self {
            Downmix51::LoRo => tx("Lo/Ro (predefinito)", "Lo/Ro - default"),
            Downmix51::ProLogicIIx => "Dolby Pro Logic IIx",
            Downmix51::DirectRoomBalance => tx("Rendering diretto con bilanciamento della stanza", "Direct render with room balance"),
            Downmix51::Direct => tx("Rendering diretto", "Direct render"),
        }
    }
}

/// Algoritmo del menu "Da 5.1 a 2.0".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Downmix20 {
    #[default]
    LoRo,
    LtRt,
    LtRtPhase90,
}

impl Downmix20 {
    pub const ALL: [Downmix20; 3] = [Downmix20::LoRo, Downmix20::LtRt, Downmix20::LtRtPhase90];
    pub fn name(self) -> &'static str {
        match self {
            Downmix20::LoRo => tx("Lo/Ro (predefinito)", "Lo/Ro - default"),
            Downmix20::LtRt => "Lt/Rt (Dolby Pro Logic II)",
            Downmix20::LtRtPhase90 => tx("Lt/Rt (Dolby Pro Logic II) con fase 90", "Lt/Rt (Dolby Pro Logic II) w/ Phase 90"),
        }
    }
}

/// Trim di un layout (pannello Downmix e trim).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrimSet {
    /// false Automatico, true Manuale.
    pub manual: bool,
    /// Trim del surround e dell'altezza (dB, −∞…0 con −82 = −∞).
    pub surround_db: f32,
    pub height_db: f32,
    /// Bilanciamento davanti/dietro (−100…100 %: positivo verso davanti).
    pub overhead: f32,
    pub listener: f32,
}

impl Default for TrimSet {
    fn default() -> Self {
        TrimSet { manual: false, surround_db: 0.0, height_db: 0.0, overhead: 0.0, listener: 0.0 }
    }
}

/// Nomi dei cinque pulsanti dei layout.
pub fn trim_layout_names() -> [&'static str; 5] {
    [tx("2.0 diretto", "2.0 Direct"), "5.1 & 2.0", "5.1.2", "5.1.4", "7.1"]
}

/// Valori automatici dei trim di un layout.
pub fn auto_trim(slot: usize) -> TrimSet {
    match slot {
        0 | 1 => TrimSet { manual: false, surround_db: -3.0, height_db: -3.0, overhead: 0.0, listener: 0.0 },
        4 => TrimSet { manual: false, surround_db: 0.0, height_db: -3.0, overhead: 0.0, listener: 0.0 },
        _ => TrimSet::default(),
    }
}

/// Stato del plug-in Dolby Atmos (canale surround master).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AtmosSettings {
    pub monitor: MonitorFormat,
    pub downmix51: Downmix51,
    pub downmix20: Downmix20,
    pub trims: [TrimSet; 5],
    /// Modalità binaurale dei canali del letto (indice = `Spk::idx`).
    pub bed_binaural: Vec<BinauralMode>,
    /// Pannello della lista: 0 Letto e oggetti, 1 Rendering binaurale, 2 Downmix e trim.
    pub pane: u8,
    pub list_shown: bool,
    /// Layout selezionato nel pannello trim.
    pub trim_sel: u8,
    /// Visuale del 3D Object Viewer: 0…5 rotazioni predefinite, 6 Personalizzata.
    pub view: u8,
    pub yaw: f32,
    pub pitch: f32,
    /// Oggetti selezionati nella lista (id traccia).
    pub selected: Vec<u64>,
}

impl Default for AtmosSettings {
    fn default() -> Self {
        AtmosSettings { monitor: MonitorFormat::F714, downmix51: Downmix51::LoRo, downmix20: Downmix20::LoRo, trims: [TrimSet::default(); 5], bed_binaural: vec![BinauralMode::Mid; NSPK], pane: 0, list_shown: true, trim_sel: 0, view: 0, yaw: 30.0, pitch: 25.0, selected: Vec::new() }
    }
}

impl AtmosSettings {
    pub fn bed_mode(&self, s: Spk) -> BinauralMode {
        if s == Spk::Lfe {
            return BinauralMode::Off;
        }
        self.bed_binaural.get(s.idx()).copied().unwrap_or_default()
    }
    pub fn trim(&self, slot: usize) -> TrimSet {
        let t = self.trims[slot.min(4)];
        if t.manual { t } else { auto_trim(slot) }
    }
}

/// Numero massimo di oggetti del plug-in Dolby Atmos.
pub const MAX_OBJECTS: usize = 118;

/// Effetti multicanale del canale surround master (moduli di Sonora).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SurFx {
    /// Multichannel Gain: guadagno, mute e inversione di fase per canale.
    Gain { db: Vec<f32>, mute: u32, invert: u32, master_db: f32 },
    /// Down Mixer: riduce il formato (gli altoparlanti mancanti vengono ripiegati).
    DownMixer { to: Option<SurroundFormat>, lfe: bool },
    /// Upmixer: estende un segnale stereo (L, R) al formato surround.
    Upmixer { center: f32, surround: f32 },
    /// Plug-in Dolby Atmos (renderer): inserito automaticamente, non si sceglie dal menu.
    DolbyAtmos,
    /// Effetti multicanale di Sonora (`engine::surfx`, agente C).
    Multi(crate::surfx::MultiFx),
}

impl SurFx {
    pub fn name(&self) -> String {
        match self {
            SurFx::Gain { .. } => tx("Guadagno multicanale", "Multichannel Gain").into(),
            SurFx::DownMixer { .. } => "Down Mixer".into(),
            SurFx::Upmixer { .. } => "Upmixer".into(),
            SurFx::DolbyAtmos => "Dolby Atmos".into(),
            SurFx::Multi(m) => m.name(),
        }
    }
    pub fn new_gain() -> SurFx {
        SurFx::Gain { db: vec![0.0; NSPK], mute: 0, invert: 0, master_db: 0.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurInsert {
    pub fx: SurFx,
    #[serde(default)]
    pub bypass: bool,
}

/// Stato surround/Spatial Audio del progetto.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectSurround {
    pub format: SurroundFormat,
    pub spatial: SpatialAudio,
    /// Effetti in insert del canale surround master (incluso il plug-in Dolby Atmos).
    pub master_inserts: Vec<SurInsert>,
    pub atmos: AtmosSettings,
    /// Assegnazioni I/O correnti (impostazione globale copiata qui per il motore).
    #[serde(skip)]
    pub io: IoAssign,
    /// Effetti in insert dello Stereo Out messi da parte durante il surround.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub saved_stereo_inserts: Vec<crate::model::PluginRef>,
    /// Impostazioni predefinite del panner (Salva come predefinito).
    pub default_panner: Option<TrackSurround>,
    /// Preset del Surround Panner e del 3D Object Panner (nome, parametri).
    pub panner_presets: Vec<(String, TrackSurround)>,
    /// Preset del plug-in Dolby Atmos.
    pub atmos_presets: Vec<(String, AtmosSettings)>,
}

impl Default for ProjectSurround {
    fn default() -> Self {
        ProjectSurround { format: SurroundFormat::F51, spatial: SpatialAudio::Off, master_inserts: Vec::new(), atmos: AtmosSettings::default(), io: IoAssign::default(), saved_stereo_inserts: Vec::new(), default_panner: None, panner_presets: Vec::new(), atmos_presets: Vec::new() }
    }
}

impl ProjectSurround {
    pub fn is_default(&self) -> bool {
        *self == ProjectSurround::default()
    }
    pub fn atmos(&self) -> bool {
        self.spatial == SpatialAudio::DolbyAtmos
    }
}

/// Il progetto è surround (almeno un'uscita surround/oggetto, o Spatial Audio attivo)?
pub fn is_surround(p: &Project) -> bool {
    p.surround.atmos() || p.tracks.iter().any(|t| is_spatial_out(t.output))
}

/// Formato del letto/bus surround del progetto (con Dolby Atmos solo 5.1, 7.1 o 7.1.2).
pub fn bed_format(p: &Project) -> SurroundFormat {
    let f = p.surround.format;
    if p.surround.atmos() && !SurroundFormat::ATMOS.contains(&f) { SurroundFormat::F712 } else { f }
}

/// Layout del segnale all'uscita del canale surround master (misuratori, bounce).
pub fn output_layout(p: &Project) -> Vec<Spk> {
    let mut lay = bed_format(p).speakers().to_vec();
    for ins in p.surround.master_inserts.iter().filter(|i| !i.bypass) {
        match &ins.fx {
            SurFx::DolbyAtmos if p.surround.atmos() => lay = p.surround.atmos.monitor.layout(),
            SurFx::Multi(m) => lay = m.out_layout(&lay),
            SurFx::DownMixer { to, .. } => {
                lay = match to {
                    Some(f) => f.speakers().iter().copied().filter(|s| lay.contains(s) || true).collect(),
                    None => vec![Spk::L, Spk::R],
                }
            }
            _ => {}
        }
    }
    lay
}

/// Formato di monitoraggio binaurale attivo?
pub fn output_binaural(p: &Project) -> bool {
    p.surround.atmos() && p.surround.atmos.monitor == MonitorFormat::Binaural && p.surround.master_inserts.iter().any(|i| i.fx == SurFx::DolbyAtmos && !i.bypass)
}

/// Attiva/disattiva Spatial Audio con Dolby Atmos (Impostazioni progetto ▸ Audio): formato
/// 7.1.2, 24 fps, uscite delle tracce audio su Surround e plug-in Dolby Atmos sul master.
pub fn set_spatial(p: &mut Project, s: SpatialAudio) {
    if p.surround.spatial == s {
        return;
    }
    p.surround.spatial = s;
    if s == SpatialAudio::DolbyAtmos {
        p.surround.format = SurroundFormat::F712;
        p.frame_rate = 24.0;
        for t in p.tracks.iter_mut() {
            if matches!(t.output, Output::Master) && !t.vca && !t.folder {
                t.output = Output::Surround;
            }
        }
        if !p.surround.master_inserts.iter().any(|i| i.fx == SurFx::DolbyAtmos) {
            p.surround.master_inserts.push(SurInsert { fx: SurFx::DolbyAtmos, bypass: false });
        }
        enter_surround(p);
    }
}

/// Passaggio a un progetto surround: gli insert dello Stereo Out vengono messi da parte.
pub fn enter_surround(p: &mut Project) {
    if !p.master_inserts.is_empty() {
        let v = std::mem::take(&mut p.master_inserts);
        p.surround.saved_stereo_inserts.extend(v);
    }
}

/// Ritorno a stereo: gli insert originali dello Stereo Out tornano attivi.
pub fn leave_surround(p: &mut Project) {
    if !is_surround(p) && !p.surround.saved_stereo_inserts.is_empty() {
        let v = std::mem::take(&mut p.surround.saved_stereo_inserts);
        p.master_inserts.extend(v);
    }
}

/// Imposta l'uscita di una traccia (Output ▸ Surround, 3D Object Panner, Pan). Restituisce
/// false se non è possibile (un canale surround non può essere un oggetto).
pub fn set_output(p: &mut Project, id: u64, o: Output) -> bool {
    let default_panner = p.surround.default_panner.clone();
    let atmos = p.surround.atmos();
    let Some(t) = p.track_mut(id) else { return false };
    if o == Output::Object && (!atmos || source_kind(t) == SrcKind::Surround) {
        return false;
    }
    let was = t.output;
    t.output = o;
    if is_spatial_out(o) && !is_spatial_out(was) {
        if let Some(d) = default_panner {
            t.surround = d;
        }
    }
    if is_spatial_out(o) {
        enter_surround(p);
    } else {
        leave_surround(p);
    }
    true
}

/// Numero di oggetti usati (uno stereo conta due).
pub fn object_count(p: &Project) -> usize {
    p.tracks.iter().filter(|t| t.output == Output::Object).map(|t| if source_kind(t) == SrcKind::Stereo { 2 } else { 1 }).sum()
}

// ------------------------------------------------------------------ up/downmix

/// Conversione di formato: ogni canale d'ingresso va al canale omonimo, altrimenti ripiegato
/// sugli altoparlanti più vicini del formato d'arrivo (LFE solo su LFE).
pub fn convert_matrix(from: &[Spk], to: &[Spk], keep_lfe: bool) -> Vec<(Spk, [f32; NSPK])> {
    let mut out = Vec::new();
    for &s in from {
        let mut g = [0f32; NSPK];
        if s == Spk::Lfe {
            if keep_lfe && to.contains(&Spk::Lfe) {
                g[Spk::Lfe.idx()] = 1.0;
            }
        } else if to.contains(&s) {
            g[s.idx()] = 1.0;
        } else if to.len() == 2 && to.contains(&Spk::L) && to.contains(&Spk::R) {
            // Verso stereo: Lo/Ro (centro e lati a −3 dB).
            let k = std::f32::consts::FRAC_1_SQRT_2;
            let x = s.cube()[0];
            if x < -0.01 {
                g[Spk::L.idx()] = k;
            } else if x > 0.01 {
                g[Spk::R.idx()] = k;
            } else {
                g[Spk::L.idx()] = k;
                g[Spk::R.idx()] = k;
            }
        } else {
            let mut c = s.cube();
            if !to.iter().any(|t| t.is_top()) {
                c[2] = 0.0;
            }
            g = object_gains(to, c, 0.0);
        }
        out.push((s, g));
    }
    out
}

/// Downmix in stereo dei canali (per il dispositivo stereo e il bounce non surround).
pub fn fold_stereo(layout: &[Spk], bufs: &[Vec<f32>], n: usize, l: &mut [f32], r: &mut [f32]) {
    let m = convert_matrix(layout, &[Spk::L, Spk::R], false);
    l[..n].iter_mut().for_each(|v| *v = 0.0);
    r[..n].iter_mut().for_each(|v| *v = 0.0);
    for (s, g) in m {
        let b = &bufs[s.idx()];
        let (gl, gr) = (g[Spk::L.idx()], g[Spk::R.idx()]);
        if gl == 0.0 && gr == 0.0 {
            continue;
        }
        for i in 0..n {
            l[i] += b[i] * gl;
            r[i] += b[i] * gr;
        }
    }
}

// ------------------------------------------------------------------ misuratori condivisi

/// Picchi multicanale pubblicati dal motore (master e tracce) e posizioni degli oggetti.
pub struct SharedMeters {
    master: Vec<AtomicU32>,
    tracks: Vec<AtomicU32>,
    /// Per traccia: x, y, z, size, livello (3D Object Viewer).
    objects: Vec<AtomicU32>,
    /// Layout d'uscita (bit per altoparlante) e binaurale.
    layout: AtomicU32,
}

const OBJ_FIELDS: usize = 5;

impl Default for SharedMeters {
    fn default() -> Self {
        let t = crate::engine::MAX_METER_TRACKS;
        SharedMeters { master: (0..NSPK).map(|_| AtomicU32::new(0)).collect(), tracks: (0..t * NSPK).map(|_| AtomicU32::new(0)).collect(), objects: (0..t * OBJ_FIELDS * 2).map(|_| AtomicU32::new(0)).collect(), layout: AtomicU32::new(0) }
    }
}

fn ld(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}
fn st(a: &AtomicU32, v: f32) {
    a.store(v.to_bits(), Ordering::Relaxed);
}

impl SharedMeters {
    pub fn master(&self, s: Spk) -> f32 {
        ld(&self.master[s.idx()])
    }
    pub fn track(&self, ti: usize, s: Spk) -> f32 {
        self.tracks.get(ti * NSPK + s.idx()).map(ld).unwrap_or(0.0)
    }
    /// Posizione (x, y, z), dimensione e livello dell'oggetto `k` (0 o 1) della traccia.
    pub fn object(&self, ti: usize, k: usize) -> ([f32; 3], f32, f32) {
        let b = (ti * 2 + k) * OBJ_FIELDS;
        if b + 4 >= self.objects.len() {
            return ([0.0; 3], 0.0, 0.0);
        }
        ([ld(&self.objects[b]), ld(&self.objects[b + 1]), ld(&self.objects[b + 2])], ld(&self.objects[b + 3]), ld(&self.objects[b + 4]))
    }
    pub fn layout_bits(&self) -> u32 {
        self.layout.load(Ordering::Relaxed)
    }
}

// ------------------------------------------------------------------ motore

const BLOCK: usize = crate::engine::BLOCK;

/// Oggetto di una traccia nel blocco corrente.
#[derive(Clone)]
struct ObjSrc {
    buf: Vec<f32>,
    pos: [f32; 3],
    size: f32,
    mode: BinauralMode,
}

/// Linea di ritardo per il binaurale.
#[derive(Clone)]
struct Delay {
    buf: Vec<f32>,
    w: usize,
}

impl Delay {
    fn new(len: usize) -> Self {
        Delay { buf: vec![0.0; len.max(2)], w: 0 }
    }
    fn push(&mut self, x: f32) {
        self.buf[self.w] = x;
        self.w = (self.w + 1) % self.buf.len();
    }
    fn tap(&self, d: usize) -> f32 {
        let n = self.buf.len();
        self.buf[(self.w + n - 1 - d.min(n - 1)) % n]
    }
}

/// Stato del renderer binaurale (un ingresso per altoparlante virtuale 7.1.4 e modalità).
#[derive(Clone)]
struct Binaural {
    lines: Vec<Delay>,
    lp: Vec<[f32; 2]>,
    sr: f32,
}

impl Binaural {
    fn new(sr: f32) -> Self {
        let len = (sr * 0.06) as usize + 4;
        Binaural { lines: (0..NSPK * 4).map(|_| Delay::new(len)).collect(), lp: vec![[0.0; 2]; NSPK * 4], sr }
    }
}

/// Fase 90° approssimata (due celle passa-tutto) per Lt/Rt con fase 90.
#[derive(Clone, Copy, Default)]
struct Allpass {
    x1: [f32; 2],
    y1: [f32; 2],
}

impl Allpass {
    fn process(&mut self, x: f32) -> f32 {
        let mut v = x;
        for (k, c) in [0.6923878f32, 0.9360654].iter().enumerate() {
            let y = c * (v - self.y1[k]) + self.x1[k];
            self.x1[k] = v;
            self.y1[k] = y;
            v = y;
        }
        v
    }
}

/// Parte surround del motore: bus del letto, oggetti, master surround e uscita multicanale.
pub struct SurroundRt {
    pub active: bool,
    bed: Vec<Vec<f32>>,
    out: Vec<Vec<f32>>,
    tmp: Vec<Vec<f32>>,
    objs: Vec<ObjSrc>,
    prev: Vec<(u64, [[f32; NSPK]; 2])>,
    pub layout: Vec<Spk>,
    binaural: bool,
    bin: Option<Binaural>,
    ap: [Allpass; 2],
    n: usize,
    /// Bounce: canali in ordine canonico del layout invece che secondo le assegnazioni I/O.
    pub direct: bool,
    /// Cattura per l'esportazione ADM BWF: letto (dopo gli effetti prima del Dolby Atmos) e oggetti.
    pub capture: Option<SpatialCapture>,
    mg: (f32, f32, f32),
    /// Stato degli effetti multicanale (`engine::surfx`).
    pub fx: crate::surfx::FxRt,
}

/// Segnali raccolti per l'esportazione ADM BWF.
#[derive(Clone, Debug, Default)]
pub struct SpatialCapture {
    pub bed: Vec<Vec<f32>>,
    /// (id traccia, indice 0/1 per gli stereo, campioni).
    pub objects: Vec<(u64, usize, Vec<f32>)>,
}

impl Default for SurroundRt {
    fn default() -> Self {
        SurroundRt { active: false, bed: vec![vec![0.0; BLOCK]; NSPK], out: vec![vec![0.0; BLOCK]; NSPK], tmp: vec![vec![0.0; BLOCK]; NSPK * 4], objs: Vec::new(), prev: Vec::new(), layout: Vec::new(), binaural: false, bin: None, ap: [Allpass::default(); 2], n: 0, direct: false, capture: None, mg: (1.0, 1.0, 1.0), fx: Default::default() }
    }
}

impl SurroundRt {
    /// Inizio del blocco: azzera il letto.
    pub fn begin(&mut self, p: &Project, n: usize) {
        self.active = is_surround(p);
        self.n = n;
        if !self.active {
            return;
        }
        for b in self.bed.iter_mut() {
            b[..n].iter_mut().for_each(|v| *v = 0.0);
        }
        for o in self.objs.iter_mut() {
            o.buf.clear();
        }
        self.objs.retain(|_| false);
    }

    /// Una traccia con uscita Surround (letto) o Object.
    pub fn add_track(&mut self, ti: usize, p: &Project, t: &Track, ts: &TrackSurround, l: &[f32], r: &[f32], meters: &SharedMeters) {
        let n = self.n.min(l.len()).min(r.len());
        let f = bed_format(p);
        let src = source_kind(t);
        if t.output == Output::Object && p.surround.atmos() && src != SrcKind::Surround {
            let stereo = src == SrcKind::Stereo;
            let pts = ts.object_points(stereo);
            for (k, pt) in pts.iter().enumerate() {
                let buf: Vec<f32> = if stereo { if k == 0 { l[..n].to_vec() } else { r[..n].to_vec() } } else { (0..n).map(|i| (l[i] + r[i]) * 0.5).collect() };
                let peak = buf.iter().fold(0f32, |a, v| a.max(v.abs()));
                let b = (ti * 2 + k) * OBJ_FIELDS;
                if b + 4 < meters.objects.len() {
                    for (j, v) in [pt[0], pt[1], pt[2], ts.obj.size, peak].iter().enumerate() {
                        st(&meters.objects[b + j], *v);
                    }
                }
                if let Some(cap) = self.capture.as_mut() {
                    match cap.objects.iter_mut().find(|o| o.0 == t.id && o.1 == k) {
                        Some(o) => o.2.extend_from_slice(&buf),
                        None => cap.objects.push((t.id, k, buf.clone())),
                    }
                }
                self.objs.push(ObjSrc { buf, pos: *pt, size: ts.obj.size, mode: ts.binaural });
            }
            if ti < crate::engine::MAX_METER_TRACKS {
                let pl = l[..n].iter().fold(0f32, |a, v| a.max(v.abs()));
                let pr = r[..n].iter().fold(0f32, |a, v| a.max(v.abs()));
                st(&meters.tracks[ti * NSPK + Spk::L.idx()], pl);
                st(&meters.tracks[ti * NSPK + Spk::R.idx()], pr);
            }
            return;
        }
        let m = pan_matrix(f, ts, src);
        let g0 = self.prev.iter().find(|x| x.0 == t.id).map(|x| x.1).unwrap_or(m);
        match self.prev.iter_mut().find(|x| x.0 == t.id) {
            Some(x) => x.1 = m,
            None => self.prev.push((t.id, m)),
        }
        let inv = 1.0 / n.max(1) as f32;
        let mono = src == SrcKind::Mono;
        for &s in f.speakers() {
            let k = s.idx();
            let (a1, b1, a0, b0) = (m[0][k], m[1][k], g0[0][k], g0[1][k]);
            if a1 == 0.0 && b1 == 0.0 && a0 == 0.0 && b0 == 0.0 {
                if ti < crate::engine::MAX_METER_TRACKS {
                    st(&meters.tracks[ti * NSPK + k], 0.0);
                }
                continue;
            }
            let bed = &mut self.bed[k];
            let mut peak = 0f32;
            for i in 0..n {
                let x = i as f32 * inv;
                let ga = a0 + (a1 - a0) * x;
                let gb = b0 + (b1 - b0) * x;
                let v = if mono { (l[i] + r[i]) * 0.5 * ga } else { l[i] * ga + r[i] * gb };
                bed[i] += v;
                peak = peak.max(v.abs());
            }
            if ti < crate::engine::MAX_METER_TRACKS {
                st(&meters.tracks[ti * NSPK + k], peak);
            }
        }
    }

    /// Canale surround master: lo Stereo Out entra in L/R del letto, poi gli effetti multicanale,
    /// il plug-in Dolby Atmos (renderer) e il ripiegamento stereo per il dispositivo.
    pub fn master(&mut self, p: &Project, mix_l: &mut [f32], mix_r: &mut [f32], sr: f32, meters: &SharedMeters) {
        if !self.active {
            return;
        }
        let n = self.n.min(mix_l.len());
        for i in 0..n {
            self.bed[Spk::L.idx()][i] += mix_l[i];
            self.bed[Spk::R.idx()][i] += mix_r[i];
        }
        let f = bed_format(p);
        let mut lay: Vec<Spk> = f.speakers().to_vec();
        for k in 0..NSPK {
            self.out[k][..n].copy_from_slice(&self.bed[k][..n]);
        }
        self.binaural = false;
        let mut rendered = false;
        for ins in p.surround.master_inserts.iter().filter(|i| !i.bypass) {
            match &ins.fx {
                SurFx::Gain { db, mute, invert, master_db } => {
                    let mg = db_to_gain(*master_db);
                    for &s in &lay {
                        let k = s.idx();
                        let g = if mute & (1 << k) != 0 { 0.0 } else { db_to_gain(db.get(k).copied().unwrap_or(0.0)) * mg * if invert & (1 << k) != 0 { -1.0 } else { 1.0 } };
                        if g != 1.0 {
                            self.out[k][..n].iter_mut().for_each(|v| *v *= g);
                        }
                    }
                }
                SurFx::DownMixer { to, lfe } => {
                    let target: Vec<Spk> = match to {
                        Some(t) => t.speakers().to_vec(),
                        None => vec![Spk::L, Spk::R],
                    };
                    self.remap(&lay, &target, *lfe, n);
                    lay = target;
                }
                SurFx::Multi(m) => lay = self.fx.process(m, &lay, &mut self.out, n, sr),
                SurFx::Upmixer { center, surround } => {
                    // Centro dalla somma, surround dalla differenza (ritardata di poco: decorrelazione).
                    let (c, s) = (*center, *surround);
                    for i in 0..n {
                        let (l, r) = (self.out[Spk::L.idx()][i], self.out[Spk::R.idx()][i]);
                        if lay.contains(&Spk::C) {
                            self.out[Spk::C.idx()][i] += (l + r) * 0.5 * c;
                        }
                        let d = (l - r) * 0.5 * s;
                        for (sp, sign) in [(Spk::Ls, 1.0), (Spk::Rs, -1.0)] {
                            if lay.contains(&sp) {
                                self.out[sp.idx()][i] += d * sign;
                            }
                        }
                    }
                }
                SurFx::DolbyAtmos => {
                    if !p.surround.atmos() || rendered {
                        continue;
                    }
                    rendered = true;
                    if let Some(cap) = self.capture.as_mut() {
                        if cap.bed.len() != lay.len() {
                            cap.bed = vec![Vec::new(); lay.len()];
                        }
                        for (j, s) in lay.iter().enumerate() {
                            cap.bed[j].extend_from_slice(&self.out[s.idx()][..n]);
                        }
                    }
                    lay = self.render_atmos(p, &lay, n, sr);
                }
            }
        }
        self.layout = lay.clone();
        let mut bits = 0u32;
        for &s in &lay {
            bits |= 1 << s.idx();
        }
        if self.binaural {
            bits |= 1 << 31;
        }
        meters.layout.store(bits, Ordering::Relaxed);
        fold_stereo(&lay, &self.out, n, mix_l, mix_r);
        if lay.len() == 2 {
            mix_l[..n].copy_from_slice(&self.out[Spk::L.idx()][..n]);
            mix_r[..n].copy_from_slice(&self.out[Spk::R.idx()][..n]);
        }
    }

    /// Volume del master (rampa) e canale Master finale sull'uscita multicanale; aggiorna i
    /// misuratori del canale surround master.
    pub fn post_gain(&mut self, g0: f32, g1: f32, fg: f32, meters: &SharedMeters) {
        if !self.active {
            return;
        }
        let n = self.n;
        self.mg = (g0, g1, fg);
        for k in 0..NSPK {
            let on = self.layout.iter().any(|s| s.idx() == k);
            if !on {
                st(&meters.master[k], 0.0);
                continue;
            }
            let mut peak = 0f32;
            for i in 0..n {
                let g = g0 + (g1 - g0) * (i as f32 / n.max(1) as f32);
                let v = self.out[k][i] * g;
                peak = peak.max(v.abs());
                self.out[k][i] = v * fg;
            }
            st(&meters.master[k], peak);
        }
    }

    /// Scrive l'uscita multicanale (dispositivo con più di 2 canali o bounce surround).
    pub fn write(&self, p: &Project, out: &mut [f32], channels: usize, n: usize) {
        if !self.active || channels < 3 {
            return;
        }
        let n = n.min(self.n);
        for i in 0..n {
            for c in 0..channels {
                out[i * channels + c] = 0.0;
            }
        }
        let fmt = layout_format(&self.layout);
        for (j, &s) in self.layout.iter().enumerate() {
            let ch = if self.direct {
                j
            } else {
                match fmt {
                    Some(f) => p.surround.io.out_for(f, s) as usize,
                    None => j + 1,
                }
                .wrapping_sub(1)
            };
            if ch >= channels {
                continue;
            }
            let b = &self.out[s.idx()];
            for i in 0..n {
                out[i * channels + ch] = b[i];
            }
        }
    }

    fn remap(&mut self, from: &[Spk], to: &[Spk], keep_lfe: bool, n: usize) {
        let m = convert_matrix(from, to, keep_lfe);
        for b in self.tmp.iter_mut().take(NSPK) {
            b[..n].iter_mut().for_each(|v| *v = 0.0);
        }
        for (s, g) in m {
            for &d in to {
                let k = g[d.idx()];
                if k != 0.0 {
                    for i in 0..n {
                        self.tmp[d.idx()][i] += self.out[s.idx()][i] * k;
                    }
                }
            }
        }
        for k in 0..NSPK {
            let (a, b) = (&mut self.out[k], &self.tmp[k]);
            a[..n].copy_from_slice(&b[..n]);
        }
    }

    /// Renderer Spatial Audio: letto + oggetti → formato di monitoraggio.
    fn render_atmos(&mut self, p: &Project, bed_lay: &[Spk], n: usize, sr: f32) -> Vec<Spk> {
        let a = &p.surround.atmos;
        let mon = a.monitor;
        // Destinazione del rendering intermedio.
        let target: Vec<Spk> = match mon {
            MonitorFormat::Binaural => SurroundFormat::F714.speakers().to_vec(),
            MonitorFormat::Downmix20From51 | MonitorFormat::F51 => match a.downmix51 {
                Downmix51::LoRo | Downmix51::ProLogicIIx => SurroundFormat::F71.speakers().to_vec(),
                _ => SurroundFormat::F51.speakers().to_vec(),
            },
            MonitorFormat::F512 | MonitorFormat::F514 if matches!(a.downmix51, Downmix51::LoRo | Downmix51::ProLogicIIx) => {
                if mon == MonitorFormat::F512 { SurroundFormat::F712.speakers().to_vec() } else { SurroundFormat::F714.speakers().to_vec() }
            }
            m => m.layout(),
        };
        let trim = mon.trim_slot().map(|s| a.trim(s));
        let room = a.downmix51 == Downmix51::DirectRoomBalance && matches!(mon, MonitorFormat::F51 | MonitorFormat::Downmix20From51);
        let modes = if mon == MonitorFormat::Binaural { 4 } else { 1 };
        // tmp[mode * NSPK + spk]
        for b in self.tmp.iter_mut() {
            b[..n].iter_mut().for_each(|v| *v = 0.0);
        }
        let trim_gain = |pos: [f32; 3], s: Option<Spk>| -> f32 {
            let Some(t) = trim else { return 1.0 };
            let mut g = 1.0;
            let is_h = pos[2] > 0.01 || s.is_some_and(|s| s.is_top());
            if is_h {
                g *= level(t.height_db);
                let b = t.overhead / 100.0;
                if pos[1] < 0.0 && b > 0.0 {
                    g *= 1.0 - b;
                } else if pos[1] > 0.0 && b < 0.0 {
                    g *= 1.0 + b;
                }
            } else {
                let b = t.listener / 100.0;
                if pos[1] < 0.0 && b > 0.0 {
                    g *= 1.0 - b;
                } else if pos[1] > 0.0 && b < 0.0 {
                    g *= 1.0 + b;
                }
            }
            if pos[1] < -0.01 {
                g *= level(t.surround_db);
            }
            g
        };
        let bed_mode = |s: Spk| a.bed_mode(s);
        let mode_idx = |m: BinauralMode| if modes == 1 { 0 } else { m as usize };
        // Letto: ogni canale come sorgente nella sua posizione (copia diretta se l'altoparlante
        // esiste; Ltm/Rtm verso 5.1.4/7.1.4 si dividono sui quattro canali in alto).
        for &s in bed_lay {
            let src = &self.out[s.idx()];
            let mi = mode_idx(bed_mode(s)) * NSPK;
            if s == Spk::Lfe {
                if target.contains(&Spk::Lfe) {
                    for i in 0..n {
                        self.tmp[mi + Spk::Lfe.idx()][i] += src[i];
                    }
                }
                continue;
            }
            let mut c = s.cube();
            if room && c[1] < 0.0 {
                c[1] *= 0.5;
            }
            let g = object_gains(&target, c, 0.0);
            let tg = trim_gain(s.cube(), Some(s));
            for &d in &target {
                let k = g[d.idx()] * tg;
                if k != 0.0 {
                    for i in 0..n {
                        self.tmp[mi + d.idx()][i] += src[i] * k;
                    }
                }
            }
        }
        // Oggetti (mai verso l'LFE).
        for o in &self.objs {
            let mut c = o.pos;
            if room && c[1] < 0.0 {
                c[1] *= 0.5;
            }
            let g = object_gains(&target, c, o.size);
            let tg = trim_gain(o.pos, None);
            let mi = mode_idx(o.mode) * NSPK;
            let nn = n.min(o.buf.len());
            for &d in &target {
                let k = g[d.idx()] * tg;
                if k != 0.0 {
                    for i in 0..nn {
                        self.tmp[mi + d.idx()][i] += o.buf[i] * k;
                    }
                }
            }
        }
        for k in 0..NSPK {
            self.out[k][..n].iter_mut().for_each(|v| *v = 0.0);
        }
        if mon == MonitorFormat::Binaural {
            self.binaural = true;
            self.render_binaural(n, sr);
            return vec![Spk::L, Spk::R];
        }
        for k in 0..NSPK {
            let (a_, b_) = (&mut self.out[k], &self.tmp[k]);
            a_[..n].copy_from_slice(&b_[..n]);
        }
        // Da 7.1(.x) a 5.1(.x): Lo/Ro o Pro Logic IIx.
        let to51 = matches!(mon, MonitorFormat::F51 | MonitorFormat::Downmix20From51 | MonitorFormat::F512 | MonitorFormat::F514);
        if to51 && target.contains(&Spk::Lm) {
            let (c1, c2) = match a.downmix51 {
                Downmix51::ProLogicIIx => (db_to_gain(-1.2), db_to_gain(-6.2)),
                _ => (1.0, 0.0),
            };
            for i in 0..n {
                let (lss, rss) = (self.out[Spk::Lm.idx()][i], self.out[Spk::Rm.idx()][i]);
                let (lrs, rrs) = (self.out[Spk::Ls.idx()][i], self.out[Spk::Rs.idx()][i]);
                if a.downmix51 == Downmix51::ProLogicIIx {
                    self.out[Spk::Ls.idx()][i] = lss + c1 * lrs + c2 * rrs;
                    self.out[Spk::Rs.idx()][i] = rss + c2 * lrs + c1 * rrs;
                } else {
                    self.out[Spk::Ls.idx()][i] = lss + lrs;
                    self.out[Spk::Rs.idx()][i] = rss + rrs;
                }
                self.out[Spk::Lm.idx()][i] = 0.0;
                self.out[Spk::Rm.idx()][i] = 0.0;
            }
        }
        if mon == MonitorFormat::Downmix20From51 {
            let k3 = db_to_gain(-3.0);
            let (k12, k62) = (db_to_gain(-1.2), db_to_gain(-6.2));
            for i in 0..n {
                let g = |s: Spk| self.out[s.idx()][i];
                let (l, r, c, ls, rs) = (g(Spk::L), g(Spk::R), g(Spk::C), g(Spk::Ls), g(Spk::Rs));
                let (lo, ro) = match a.downmix20 {
                    Downmix20::LoRo => (l + k3 * c + k3 * ls, r + k3 * c + k3 * rs),
                    Downmix20::LtRt => (l + k3 * c - k12 * ls - k62 * rs, r + k3 * c + k62 * ls + k12 * rs),
                    Downmix20::LtRtPhase90 => {
                        let (pls, prs) = (self.ap[0].process(ls), self.ap[1].process(rs));
                        (l + k3 * c - k12 * pls - k62 * prs, r + k3 * c + k62 * pls + k12 * prs)
                    }
                };
                self.out[Spk::L.idx()][i] = lo;
                self.out[Spk::R.idx()][i] = ro;
            }
        }
        mon.layout()
    }

    /// Renderer binaurale semplice di Sonora: ITD e ombra della testa per ogni altoparlante
    /// virtuale 7.1.4, più riflessioni precoci secondo la modalità (Near, Mid, Far).
    fn render_binaural(&mut self, n: usize, sr: f32) {
        if self.bin.as_ref().is_none_or(|b| (b.sr - sr).abs() > 1.0) {
            self.bin = Some(Binaural::new(sr));
        }
        let bin = self.bin.as_mut().unwrap();
        let lay = SurroundFormat::F714.speakers();
        let (ol, or) = {
            let (a, b) = self.out.split_at_mut(1);
            (&mut a[0], &mut b[0])
        };
        for mode in 0..4 {
            let (refl, gain) = match mode {
                0 => (0.0, 1.0),
                1 => (0.08, 1.15),
                2 => (0.18, 1.0),
                _ => (0.32, 0.8),
            };
            for &s in lay {
                let k = mode * NSPK + s.idx();
                let src = &self.tmp[k];
                if src[..n].iter().all(|v| *v == 0.0) && bin.lines[k].buf.iter().all(|v| *v == 0.0) {
                    continue;
                }
                let (az, el) = s.real_angle();
                let (az, el) = (az.to_radians(), el.to_radians());
                let lat = az.sin() * el.cos();
                // Ritardo interaurale (fino a ~0,66 ms) e attenuazione dell'orecchio lontano.
                let itd = ((lat.abs() * 0.00066) * sr) as usize;
                let far = 1.0 - 0.45 * lat.abs();
                let cutoff = 20000.0 - 17000.0 * lat.abs();
                let a = (-std::f32::consts::TAU * cutoff / sr).exp();
                let rear = if az.cos() < 0.0 { 0.85 } else { 1.0 };
                let r1 = (sr * (0.007 + 0.004 * mode as f32)) as usize;
                let r2 = (sr * (0.013 + 0.007 * mode as f32)) as usize;
                for i in 0..n {
                    let x = src[i] * gain * if s == Spk::Lfe { 0.5 } else { 1.0 };
                    bin.lines[k].push(x);
                    let line = &bin.lines[k];
                    let near_s = line.tap(0);
                    let far_s = line.tap(itd);
                    let lp = &mut bin.lp[k];
                    lp[0] = far_s + a * (lp[0] - far_s);
                    let far_v = lp[0] * far * rear;
                    let near_v = near_s * rear;
                    let rv = if refl > 0.0 { refl * (line.tap(r1) - 0.7 * line.tap(r2)) } else { 0.0 };
                    let (l, r) = if s == Spk::Lfe || lat.abs() < 1e-3 { (near_v, near_v) } else if lat < 0.0 { (near_v, far_v) } else { (far_v, near_v) };
                    let ex = if el > 0.1 { 0.92 } else { 1.0 };
                    ol[i] += (l * ex + rv) * 0.7;
                    or[i] += (r * ex - rv * 0.8) * 0.7;
                }
            }
        }
    }
}

/// Formato surround che corrisponde a un layout (per le assegnazioni I/O).
pub fn layout_format(lay: &[Spk]) -> Option<SurroundFormat> {
    SurroundFormat::ALL.iter().copied().find(|f| f.speakers() == lay)
}

/// Bounce surround: interlacciato (un file) o diviso (un file mono per canale con le estensioni
/// delle impostazioni). Restituisce i file scritti.
pub fn write_surround(path: &std::path::Path, data: &crate::AudioData, layout: &[Spk], split: bool, io: &IoAssign, format: crate::render::FileFormat, bits: u16) -> Result<Vec<std::path::PathBuf>, String> {
    if !split {
        crate::render::write_audio(path, data, format, bits)?;
        return Ok(vec![path.to_path_buf()]);
    }
    let stem = path.with_extension("");
    let mut out = Vec::new();
    for (k, s) in layout.iter().enumerate() {
        let ext = io.ext_of(*s);
        let p = std::path::PathBuf::from(format!("{}{}.{}", stem.display(), ext, format.ext()));
        let mono = crate::AudioData { sample_rate: data.sample_rate, channels: vec![data.channels.get(k).cloned().unwrap_or_default()] };
        crate::render::write_audio(&p, &mono, format, bits)?;
        out.push(p);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn power(g: &[f32; NSPK]) -> f32 {
        g.iter().map(|v| v * v).sum()
    }

    #[test]
    fn formati_e_canali() {
        assert_eq!(SurroundFormat::ALL.len(), 10);
        assert_eq!(SurroundFormat::F51.channels(), 6);
        assert_eq!(SurroundFormat::F714.channels(), 12);
        assert_eq!(SurroundFormat::F712.channels(), 10);
        assert!(SurroundFormat::F512.has_height());
        assert!(!SurroundFormat::F71Sdds.has_height());
        assert_eq!(SurroundFormat::F61.table_order().len(), 7);
    }

    #[test]
    fn ordine_misuratori_come_tabelle() {
        use Spk::*;
        let f = SurroundFormat::F51.speakers();
        assert_eq!(MeterOrder::Dts.order(f), vec![L, R, Ls, Rs, C, Lfe]);
        assert_eq!(MeterOrder::Smpte.order(f), vec![L, R, C, Lfe, Ls, Rs]);
        assert_eq!(MeterOrder::Clockwise.order(f), vec![Ls, L, C, R, Rs, Lfe]);
        assert_eq!(MeterOrder::Film.order(f), vec![L, C, R, Ls, Rs, Lfe]);
        let f = SurroundFormat::F714.speakers();
        assert_eq!(MeterOrder::Dts.order(f), vec![L, R, Ls, Rs, Lm, Rm, C, Lfe, Lt, Rt, Lts, Rts]);
        assert_eq!(MeterOrder::Smpte.order(f), vec![L, R, C, Lfe, Ls, Rs, Lm, Rm, Lt, Rt, Lts, Rts]);
        assert_eq!(MeterOrder::Clockwise.order(f), vec![Ls, Lm, L, C, R, Rm, Rs, Lfe, Lts, Lt, Rt, Rts]);
        assert_eq!(MeterOrder::Film.order(f), vec![L, C, R, Lm, Rm, Ls, Rs, Lfe, Lt, Rt, Lts, Rts]);
    }

    #[test]
    fn io_default_5_1() {
        // Default: uscita 1 L, 2 R, 3 Ls, 4 Rs, 5 C, 6 LFE.
        let io = IoAssign::default();
        assert_eq!(io.out_for(SurroundFormat::F51, Spk::L), 1);
        assert_eq!(io.out_for(SurroundFormat::F51, Spk::Ls), 3);
        assert_eq!(io.out_for(SurroundFormat::F51, Spk::C), 5);
        assert_eq!(io.out_for(SurroundFormat::F51, Spk::Lfe), 6);
        assert_eq!(IoInit::Itu.map(SurroundFormat::F51), vec![1, 2, 3, 4, 5, 6]);
        assert_eq!(io.ext_of(Spk::Ls), ".Ls");
    }

    #[test]
    fn panner_mono_puntato_su_un_altoparlante() {
        let mut ts = TrackSurround::default();
        ts.angle = -45.0;
        let g = point_gains(SurroundFormat::F51, &ts, ts.angle);
        assert!((g[Spk::L.idx()] - 1.0).abs() < 1e-4);
        assert!(g[Spk::R.idx()] < 1e-4);
        // Tra L e C: potenza costante.
        ts.angle = -22.5;
        let g = point_gains(SurroundFormat::F51, &ts, ts.angle);
        assert!((power(&g) - 1.0).abs() < 1e-3);
        assert!((g[Spk::L.idx()] - g[Spk::C.idx()]).abs() < 1e-3);
    }

    #[test]
    fn diversity_massima_su_tutti_gli_altoparlanti() {
        let mut ts = TrackSurround::default();
        ts.diversity = 1.0;
        let g = point_gains(SurroundFormat::F51, &ts, 0.0);
        for s in SurroundFormat::F51.ear() {
            assert!(g[s.idx()] > 0.2, "{s:?}");
        }
        assert!((power(&g) - 1.0).abs() < 1e-3);
        // Con canali in alto la diversity porta segnale anche in alto (elevazione 0).
        let g = point_gains(SurroundFormat::F714, &ts, 0.0);
        assert!(g[Spk::Lt.idx()] > 0.05);
    }

    #[test]
    fn elevazione_e_altoparlanti_spenti() {
        let mut ts = TrackSurround::default();
        ts.elevation = 90.0;
        let g = point_gains(SurroundFormat::F714, &ts, 0.0);
        assert!(g[Spk::C.idx()] < 1e-4);
        assert!(g[Spk::Lt.idx()] > 0.5);
        let mut ts = TrackSurround::default();
        ts.toggle_speaker(Spk::C);
        let g = point_gains(SurroundFormat::F51, &ts, 0.0);
        assert!(g[Spk::C.idx()] == 0.0);
        assert!(g[Spk::L.idx()] > 0.6 && g[Spk::R.idx()] > 0.6);
    }

    #[test]
    fn livelli_centro_lfe_e_separazione() {
        let mut ts = TrackSurround::default();
        let m = pan_matrix(SurroundFormat::F51, &ts, SrcKind::Mono);
        assert_eq!(m[0][Spk::Lfe.idx()], 0.0);
        ts.lfe_db = 0.0;
        ts.center_db = -6.0;
        let m = pan_matrix(SurroundFormat::F51, &ts, SrcKind::Mono);
        assert!((m[0][Spk::Lfe.idx()] - 1.0).abs() < 1e-4);
        assert!((m[0][Spk::C.idx()] - db_to_gain(-6.0)).abs() < 1e-3);
        let mut ts = TrackSurround::default();
        ts.angle = -45.0;
        ts.separation = true;
        ts.xf = 0.0;
        let g = point_gains(SurroundFormat::F51, &ts, ts.angle);
        assert!((g[Spk::L.idx()] - g[Spk::R.idx()]).abs() < 1e-4);
    }

    #[test]
    fn spread_stereo() {
        // Spread 90: L e R sugli altoparlanti L e R; 180 sui medi; negativo: inversione.
        let ts = TrackSurround::default();
        let m = pan_matrix(SurroundFormat::F71, &ts, SrcKind::Stereo);
        assert!((m[0][Spk::L.idx()] - 1.0).abs() < 1e-4);
        assert!((m[1][Spk::R.idx()] - 1.0).abs() < 1e-4);
        let mut ts = TrackSurround::default();
        ts.spread = 180.0;
        let m = pan_matrix(SurroundFormat::F71, &ts, SrcKind::Stereo);
        assert!((m[0][Spk::Lm.idx()] - 1.0).abs() < 1e-4);
        ts.spread = -90.0;
        let m = pan_matrix(SurroundFormat::F71, &ts, SrcKind::Stereo);
        assert!((m[0][Spk::R.idx()] - 1.0).abs() < 1e-4);
    }

    #[test]
    fn balancer() {
        let mut ts = TrackSurround::default();
        let g = balancer_gains(SurroundFormat::F51, &ts);
        assert!(SurroundFormat::F51.speakers().iter().all(|s| (g[s.idx()] - 1.0).abs() < 1e-4));
        ts.diversity = 1.0;
        ts.angle = 0.0;
        let g = balancer_gains(SurroundFormat::F51, &ts);
        assert!(g[Spk::C.idx()] > 0.99);
        assert!(g[Spk::Ls.idx()] < 0.2);
        ts.toggle_speaker(Spk::C);
        assert_eq!(balancer_gains(SurroundFormat::F51, &ts)[Spk::C.idx()], 0.0);
    }

    #[test]
    fn puck_e_blocchi() {
        let mut ts = TrackSurround::default();
        ts.set_puck(0.5, 0.0, false, false);
        assert!((ts.angle - 90.0).abs() < 1e-3);
        assert!((ts.diversity - 0.5).abs() < 1e-3);
        ts.set_puck(0.0, 1.0, true, false);
        assert!((ts.angle).abs() < 1e-3);
        assert!((ts.diversity - 0.5).abs() < 1e-3);
        ts.set_puck(-1.0, 0.0, false, true);
        assert!((ts.angle).abs() < 1e-3);
        assert!(ts.diversity < 1e-3);
        ts.spherical = true;
        ts.set_puck(0.0, 0.0, false, false);
        assert!((ts.elevation - 90.0).abs() < 1e-3);
    }

    #[test]
    fn oggetti_renderer() {
        let lay = SurroundFormat::F714.speakers();
        let g = object_gains(lay, [-1.0, 1.0, 0.0], 0.0);
        assert!((g[Spk::L.idx()] - 1.0).abs() < 1e-4);
        let g = object_gains(lay, [0.0, 0.0, 1.0], 0.0);
        assert!(g[Spk::Lt.idx()] > g[Spk::C.idx()]);
        assert_eq!(g[Spk::Lfe.idx()], 0.0);
        let g = object_gains(lay, [0.3, -0.2, 0.4], 0.0);
        assert!((power(&g) - 1.0).abs() < 1e-3);
        // La dimensione diffonde l'immagine.
        let a = object_gains(lay, [-0.8, 0.8, 0.0], 0.0);
        let b = object_gains(lay, [-0.8, 0.8, 0.0], 1.0);
        assert!(b[Spk::Rts.idx()] > a[Spk::Rts.idx()]);
        // Ltm/Rtm verso 7.1.4: diviso tra Lt e Lts.
        let g = object_gains(lay, Spk::Ltm.cube(), 0.0);
        assert!((g[Spk::Lt.idx()] - g[Spk::Lts.idx()]).abs() < 1e-3 && g[Spk::Lt.idx()] > 0.5);
    }

    #[test]
    fn downmix_stereo() {
        let m = convert_matrix(SurroundFormat::F51.speakers(), &[Spk::L, Spk::R], false);
        let c = m.iter().find(|x| x.0 == Spk::C).unwrap().1;
        assert!((c[Spk::L.idx()] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-4);
        let lfe = m.iter().find(|x| x.0 == Spk::Lfe).unwrap().1;
        assert_eq!(power(&lfe), 0.0);
    }

    #[test]
    fn progetto_atmos() {
        let mut p = Project::default();
        let id = p.add_track(crate::model::InstrumentKind::Audio);
        assert!(!is_surround(&p));
        set_spatial(&mut p, SpatialAudio::DolbyAtmos);
        assert_eq!(p.surround.format, SurroundFormat::F712);
        assert_eq!(p.frame_rate, 24.0);
        assert_eq!(p.track(id).unwrap().output, Output::Surround);
        assert!(p.surround.master_inserts.iter().any(|i| i.fx == SurFx::DolbyAtmos));
        assert!(set_output(&mut p, id, Output::Object));
        assert_eq!(object_count(&p), 1);
        p.track_mut(id).unwrap().input_format = crate::mix::InputFormat::Surround;
        assert!(!set_output(&mut p, id, Output::Object));
        assert_eq!(output_layout(&p), SurroundFormat::F714.speakers().to_vec());
        p.surround.atmos.monitor = MonitorFormat::Binaural;
        assert_eq!(output_layout(&p).len(), 2);
    }

    #[test]
    fn salvataggio_del_progetto() {
        let mut p = Project::default();
        let id = p.add_track(crate::model::InstrumentKind::Audio);
        set_spatial(&mut p, SpatialAudio::DolbyAtmos);
        p.track_mut(id).unwrap().surround.angle = 33.0;
        p.surround.master_inserts.push(SurInsert { fx: SurFx::new_gain(), bypass: true });
        let j = serde_json::to_string(&p).unwrap();
        let q: Project = serde_json::from_str(&j).unwrap();
        assert_eq!(q.surround, p.surround);
        assert_eq!(q.track(id).unwrap().surround.angle, 33.0);
        assert_eq!(q.track(id).unwrap().output, Output::Surround);
        // Un progetto stereo non salva nulla di surround.
        let s = serde_json::to_string(&Project::default()).unwrap();
        assert!(!s.contains("\"surround\""));
    }

    #[test]
    fn insert_stereo_out_messi_da_parte() {
        let mut p = Project::default();
        let id = p.add_track(crate::model::InstrumentKind::Audio);
        p.master_inserts.push(serde_json::from_str(r#"{"uid":7,"name":"x","path":"","class_id":""}"#).unwrap());
        assert!(set_output(&mut p, id, Output::Surround));
        assert!(p.master_inserts.is_empty());
        assert!(set_output(&mut p, id, Output::Master));
        assert_eq!(p.master_inserts.len(), 1);
        assert_eq!(automation_params(p.track(id).unwrap(), false).len(), 0);
        p.track_mut(id).unwrap().output = Output::Surround;
        assert!(automation_params(p.track(id).unwrap(), false).contains(&AutoParam::Spatial(0)));
        assert_eq!(value_text(5, MINUS_INF_DB), "-∞ dB");
    }

    #[test]
    fn trim_automatici_e_manuali() {
        let mut a = AtmosSettings::default();
        assert_eq!(a.trim(0).surround_db, -3.0);
        a.trims[0] = TrimSet { manual: true, surround_db: -9.0, ..Default::default() };
        assert_eq!(a.trim(0).surround_db, -9.0);
        assert_eq!(a.bed_mode(Spk::Lfe), BinauralMode::Off);
        assert_eq!(a.bed_mode(Spk::L), BinauralMode::Mid);
    }
}

/// Bounce surround del mix (canali nell'ordine canonico del layout d'uscita del canale surround
/// master) e, con `capture`, i segnali per l'esportazione ADM BWF (letto e oggetti).
pub fn render_surround(project: &Project, start: u64, end: u64, tail: bool, sample_rate: u32, plugins: Vec<(u64, Box<dyn crate::plugin::PluginProcessor>)>, audio: Vec<(u64, std::sync::Arc<crate::AudioData>)>, capture: bool) -> (crate::AudioData, Vec<Spk>, Option<SpatialCapture>) {
    use crate::engine::{Command, Engine};
    let mut p = project.clone();
    p.loop_enabled = false;
    p.metronome = false;
    p.varispeed.on = false;
    let layout = output_layout(&p);
    let nch = layout.len().max(3);
    let sr = sample_rate as f64;
    let start_f = (p.tick_to_seconds(start as f64) * sr).round() as usize;
    let end_f = (p.tick_to_seconds(end as f64) * sr).round() as usize;
    let mut engine = Engine::new(sample_rate as f32, std::sync::Arc::new(p));
    engine.surround_rt().direct = true;
    if capture {
        engine.surround_rt().capture = Some(SpatialCapture::default());
    }
    for (uid, processor) in plugins {
        engine.handle(Command::SetPlugin { uid, processor: Some(processor) });
    }
    for (id, data) in audio {
        engine.handle(Command::SetAudio { id, data: Some(data) });
    }
    engine.handle(Command::Seek(start));
    engine.handle(Command::Play);
    let len = end_f.saturating_sub(start_f).max(1);
    let mut chans: Vec<Vec<f32>> = vec![Vec::with_capacity(len); layout.len()];
    let mut buf = vec![0.0f32; 512 * nch];
    let max_tail = if tail { (20.0 * sr) as usize } else { 0 };
    let mut quiet = 0usize;
    let mut got = 0usize;
    loop {
        engine.process(&mut buf, nch);
        let mut loud = false;
        for f in buf.chunks(nch) {
            for (k, c) in chans.iter_mut().enumerate() {
                let v = f[k];
                if v.abs() > 3e-5 {
                    loud = true;
                }
                c.push(v);
            }
        }
        got += 512;
        if got >= len {
            if got >= len + max_tail {
                break;
            }
            quiet = if loud { 0 } else { quiet + 512 };
            if quiet as f64 >= 0.5 * sr || !tail {
                break;
            }
        }
    }
    let keep = if tail { got.saturating_sub(quiet).max(len) } else { len };
    for c in chans.iter_mut() {
        c.truncate(keep);
    }
    let mut cap = engine.surround_rt().capture.take();
    if let Some(c) = cap.as_mut() {
        for b in c.bed.iter_mut() {
            b.truncate(keep);
        }
        for o in c.objects.iter_mut() {
            o.2.resize(keep, 0.0);
        }
    }
    (crate::AudioData { sample_rate, channels: chans }, layout, cap)
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use crate::model::{InstrumentKind, Note, Region};

    fn tone_project() -> (Project, u64) {
        let mut p = Project::default();
        let id = p.add_track(InstrumentKind::Synth);
        let r = Region::new(p.alloc_id(), "n", 0, crate::PPQ * 4, vec![Note::new(60, 0, crate::PPQ * 4, 100)]);
        p.track_mut(id).unwrap().regions.push(r);
        (p, id)
    }

    fn rms(v: &[f32]) -> f32 {
        (v.iter().map(|x| x * x).sum::<f32>() / v.len().max(1) as f32).sqrt()
    }

    #[test]
    fn bounce_surround_panner_a_sinistra_surround() {
        let (mut p, id) = tone_project();
        p.track_mut(id).unwrap().output = Output::Surround;
        p.track_mut(id).unwrap().surround.angle = -135.0;
        let (d, lay, _) = render_surround(&p, 0, crate::PPQ * 2, false, 48000, Vec::new(), Vec::new(), false);
        assert_eq!(lay, SurroundFormat::F51.speakers().to_vec());
        assert_eq!(d.channels.len(), 6);
        let ls = lay.iter().position(|s| *s == Spk::Ls).unwrap();
        let l = lay.iter().position(|s| *s == Spk::L).unwrap();
        assert!(rms(&d.channels[ls]) > 0.01);
        assert!(rms(&d.channels[l]) < rms(&d.channels[ls]) * 0.01);
        // Senza uscite surround il progetto è stereo.
        p.track_mut(id).unwrap().output = Output::Master;
        assert!(!is_surround(&p));
    }

    #[test]
    fn effetti_multicanale_e_down_mixer() {
        let (mut p, id) = tone_project();
        p.track_mut(id).unwrap().output = Output::Surround;
        p.track_mut(id).unwrap().surround.angle = 0.0;
        let mut db = vec![0.0; NSPK];
        db[Spk::C.idx()] = -120.0;
        p.surround.master_inserts.push(SurInsert { fx: SurFx::Gain { db, mute: 0, invert: 0, master_db: 0.0 }, bypass: false });
        let (d, lay, _) = render_surround(&p, 0, crate::PPQ * 2, false, 48000, Vec::new(), Vec::new(), false);
        let c = lay.iter().position(|s| *s == Spk::C).unwrap();
        assert!(rms(&d.channels[c]) < 1e-4);
        p.surround.master_inserts.clear();
        p.surround.master_inserts.push(SurInsert { fx: SurFx::DownMixer { to: None, lfe: false }, bypass: false });
        let (d, lay, _) = render_surround(&p, 0, crate::PPQ * 2, false, 48000, Vec::new(), Vec::new(), false);
        assert_eq!(lay, vec![Spk::L, Spk::R]);
        assert!(rms(&d.channels[0]) > 0.005 && (rms(&d.channels[0]) - rms(&d.channels[1])).abs() < 1e-3);
    }

    #[test]
    fn atmos_oggetto_e_monitoraggio() {
        let (mut p, id) = tone_project();
        set_spatial(&mut p, SpatialAudio::DolbyAtmos);
        assert!(set_output(&mut p, id, Output::Object));
        p.track_mut(id).unwrap().surround.obj = ObjPos { x: 1.0, y: -1.0, z: 0.0, size: 0.0, spread: 0.5 };
        let (d, lay, cap) = render_surround(&p, 0, crate::PPQ * 2, false, 48000, Vec::new(), Vec::new(), true);
        assert_eq!(lay.len(), 12);
        let rs = lay.iter().position(|s| *s == Spk::Rs).unwrap();
        let l = lay.iter().position(|s| *s == Spk::L).unwrap();
        assert!(rms(&d.channels[rs]) > 0.01);
        assert!(rms(&d.channels[l]) < 0.002);
        let cap = cap.unwrap();
        assert_eq!(cap.bed.len(), 10);
        assert_eq!(cap.objects.len(), 1);
        assert!(rms(&cap.objects[0].2) > 0.01);
        // Binaurale: due canali, il segnale a destra-dietro è più forte nell'orecchio destro.
        p.surround.atmos.monitor = MonitorFormat::Binaural;
        let (d, lay, _) = render_surround(&p, 0, crate::PPQ * 2, false, 48000, Vec::new(), Vec::new(), false);
        assert_eq!(lay.len(), 2);
        assert!(rms(&d.channels[1]) > rms(&d.channels[0]));
        // 2.0 da downmix 5.1 con Lo/Ro.
        p.surround.atmos.monitor = MonitorFormat::Downmix20From51;
        let (d, _, _) = render_surround(&p, 0, crate::PPQ * 2, false, 48000, Vec::new(), Vec::new(), false);
        assert!(rms(&d.channels[1]) > rms(&d.channels[0]) * 3.0);
        // Il trim del surround abbassa il segnale nel downmix.
        let before = rms(&d.channels[1]);
        p.surround.atmos.trims[1] = TrimSet { manual: true, surround_db: -12.0, ..Default::default() };
        let (d, _, _) = render_surround(&p, 0, crate::PPQ * 2, false, 48000, Vec::new(), Vec::new(), false);
        assert!(rms(&d.channels[1]) < before * 0.5);
    }

    #[test]
    fn misuratori_multicanale() {
        let (mut p, id) = tone_project();
        p.track_mut(id).unwrap().output = Output::Surround;
        p.track_mut(id).unwrap().surround.angle = 45.0;
        let mut e = crate::engine::Engine::new(48000.0, std::sync::Arc::new(p));
        e.handle(crate::engine::Command::Play);
        let mut buf = vec![0.0; 512 * 2];
        for _ in 0..20 {
            e.process(&mut buf, 2);
        }
        let sh = e.shared();
        assert!(sh.surround.master(Spk::R) > 0.01);
        assert!(sh.surround.master(Spk::L) < 1e-4);
        assert!(sh.surround.track(0, Spk::R) > 0.01);
        // Dispositivo stereo: ripiegamento sul canale destro.
        let r: f32 = buf.chunks(2).map(|f| f[1].abs()).sum();
        let l: f32 = buf.chunks(2).map(|f| f[0].abs()).sum();
        assert!(r > 1.0 && l < 1e-3);
    }
}

/// Testo del valore di un parametro del panner (automazione, campi numerici).
pub fn value_text(i: u8, v: f32) -> String {
    if matches!(i, 4 | 5) && v <= MINUS_INF_DB + 0.01 {
        return "-∞ dB".into();
    }
    match SPATIAL_PARAMS.get(i as usize) {
        Some(d) if d.unit.is_empty() => format!("{v:.2}"),
        Some(d) => format!("{v:.1}{}", d.unit),
        None => format!("{v:.2}"),
    }
}

/// Parametri del panner per il sottomenu Principale del menu dei parametri di automazione
/// (vuoto se l'uscita della traccia non è surround/oggetto).
pub fn automation_params(t: &Track, atmos: bool) -> Vec<AutoParam> {
    if !is_spatial_out(t.output) {
        return Vec::new();
    }
    let stereo = source_kind(t) == SrcKind::Stereo;
    if t.output == Output::Object && atmos {
        let mut v: Vec<AutoParam> = (9..13).map(AutoParam::Spatial).collect();
        if stereo {
            v.push(AutoParam::Spatial(13));
        }
        v
    } else {
        let mut v = vec![AutoParam::Spatial(0), AutoParam::Spatial(1), AutoParam::Spatial(2)];
        if stereo {
            v.push(AutoParam::Spatial(3));
        }
        v.extend((4..9).map(AutoParam::Spatial));
        v
    }
}
