//! Strisce d'ingresso del mixer (Fase 20): una per coppia di ingressi dell'interfaccia audio, con
//! livello, pan, mute e monitoraggio (l'ingresso va allo Stereo Out). Non cambiano ciò che si
//! registra sulle tracce.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct InputStrip {
    pub stereo: bool,
    pub volume_db: f32,
    pub pan: f32,
    pub mute: bool,
    pub monitor: bool,
}

impl Default for InputStrip {
    fn default() -> Self {
        InputStrip { stereo: true, volume_db: 0.0, pan: 0.0, mute: false, monitor: false }
    }
}

impl InputStrip {
    /// Guadagni sinistro/destro: volume e bilanciamento (stereo) o pan a potenza costante (mono).
    pub fn gains(&self) -> (f32, f32) {
        let g = if self.volume_db <= -60.0 { 0.0 } else { 10f32.powf(self.volume_db / 20.0) };
        let p = self.pan.clamp(-1.0, 1.0);
        if self.stereo {
            (g * (1.0 - p.max(0.0)), g * (1.0 + p.min(0.0)))
        } else {
            let a = (p + 1.0) * std::f32::consts::FRAC_PI_4;
            (g * a.cos(), g * a.sin())
        }
    }
}

/// Nome della striscia `k` (ingressi 1-2, 3-4…).
pub fn name(k: usize, stereo: bool) -> String {
    if stereo { format!("Input {}-{}", k * 2 + 1, k * 2 + 2) } else { format!("Input {}", k * 2 + 1) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn input_gains() {
        let mut s = InputStrip::default();
        assert_eq!(s.gains(), (1.0, 1.0));
        s.pan = 1.0;
        assert_eq!(s.gains(), (0.0, 1.0));
        s.volume_db = -60.0;
        assert_eq!(s.gains(), (0.0, 0.0));
        s.volume_db = -6.0;
        s.pan = 0.0;
        s.stereo = false;
        let (l, r) = s.gains();
        assert!((l - r).abs() < 1e-6 && (l - 0.3548).abs() < 0.01);
        assert_eq!(name(1, true), "Input 3-4");
    }
}
