//! Varispeed come in Logic Pro: accelera o rallenta l'intero progetto tra −50 % e +100 %.
//! "Varispeed" e "Varispeed e MIDI" cambiano velocità e altezza come un nastro (l'uscita viene
//! ricampionata); "Solo velocità" compensa l'altezza con un pitch shifter sull'uscita master.
//! "Varispeed e MIDI" traspone anche le tracce MIDI esterne del numero di semitoni più vicino.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VarispeedMode {
    /// Solo velocità: l'altezza non cambia.
    SpeedOnly,
    /// Velocità e altezza (nastro).
    #[default]
    Varispeed,
    /// Velocità e altezza, più le tracce MIDI esterne trasposte.
    VarispeedMidi,
}

/// Unità del valore mostrato.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VarispeedUnit {
    #[default]
    Percent,
    /// Tempo risultante (BPM).
    Bpm,
    /// Scordatura in semitoni e centesimi.
    Detune,
    /// Riferimento di accordatura (Hz).
    Tuning,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Varispeed {
    pub on: bool,
    pub mode: VarispeedMode,
    pub unit: VarispeedUnit,
    /// Variazione in percentuale (−50 … +100).
    pub percent: f64,
}

impl Default for Varispeed {
    fn default() -> Self {
        Varispeed { on: false, mode: VarispeedMode::Varispeed, unit: VarispeedUnit::Percent, percent: 0.0 }
    }
}

impl Varispeed {
    pub fn is_default(&self) -> bool {
        *self == Varispeed::default()
    }
    /// Fattore di velocità effettivo (1 = spento).
    pub fn factor(&self) -> f64 {
        if self.on { 1.0 + self.percent.clamp(-50.0, 100.0) / 100.0 } else { 1.0 }
    }
    /// Scordatura in semitoni corrispondente al fattore.
    pub fn semitones(&self) -> f64 {
        12.0 * self.factor().log2()
    }
    /// Imposta la percentuale a partire da un valore nell'unità indicata.
    pub fn set_from(&mut self, unit: VarispeedUnit, v: f64, bpm: f64) {
        let f = match unit {
            VarispeedUnit::Percent => 1.0 + v / 100.0,
            VarispeedUnit::Bpm => v / bpm.max(1.0),
            VarispeedUnit::Detune => 2f64.powf(v / 12.0),
            VarispeedUnit::Tuning => v / 440.0,
        };
        self.percent = ((f - 1.0) * 100.0).clamp(-50.0, 100.0);
    }
    /// Valore nell'unità indicata (con il tempo corrente per i BPM).
    pub fn value_in(&self, unit: VarispeedUnit, bpm: f64) -> f64 {
        let f = 1.0 + self.percent / 100.0;
        match unit {
            VarispeedUnit::Percent => self.percent,
            VarispeedUnit::Bpm => bpm * f,
            VarispeedUnit::Detune => 12.0 * f.log2(),
            VarispeedUnit::Tuning => 440.0 * f,
        }
    }
    /// Testo dello schermo: "+12.0 %", "132.0 bpm", "+1 st 23 ct", "466.2 Hz".
    pub fn text(&self, bpm: f64) -> String {
        let v = self.value_in(self.unit, bpm);
        match self.unit {
            VarispeedUnit::Percent => format!("{v:+.1} %"),
            VarispeedUnit::Bpm => format!("{v:.1} bpm"),
            VarispeedUnit::Detune => {
                let st = v.trunc();
                let ct = ((v - st) * 100.0).round();
                format!("{st:+.0} st {ct:+.0} ct")
            }
            VarispeedUnit::Tuning => format!("{v:.1} Hz"),
        }
    }
}

/// Pitch shifter in tempo reale a due letture di una linea di ritardo con finestre incrociate
/// (per "Solo velocità").
#[derive(Clone, Debug)]
pub struct PitchShifter {
    buf: Vec<f32>,
    w: usize,
    phase: f32,
    win: f32,
}

impl PitchShifter {
    pub fn new(sr: f32) -> PitchShifter {
        let win = (sr * 0.06).max(64.0);
        PitchShifter { buf: vec![0.0; (win as usize) * 4 + 8], w: 0, phase: 0.0, win }
    }

    /// Elabora un campione con rapporto d'altezza `ratio` (0.5 = un'ottava sotto).
    pub fn process(&mut self, x: f32, ratio: f32) -> f32 {
        let n = self.buf.len();
        self.buf[self.w] = x;
        // Il ritardo varia di (1 - ratio) campioni per campione e si riavvolge ogni finestra.
        self.phase = (self.phase + (1.0 - ratio)).rem_euclid(self.win);
        let read = |d: f32| -> f32 {
            let pos = self.w as f32 - d - 1.0;
            let pos = pos.rem_euclid(n as f32);
            let i = pos.floor() as usize;
            let fr = pos - i as f32;
            self.buf[i % n] * (1.0 - fr) + self.buf[(i + 1) % n] * fr
        };
        let d1 = self.phase;
        let d2 = (self.phase + self.win / 2.0).rem_euclid(self.win);
        // Finestre triangolari sfasate di mezzo periodo: la somma è costante.
        let g1 = 1.0 - (2.0 * d1 / self.win - 1.0).abs();
        let g2 = 1.0 - (2.0 * d2 / self.win - 1.0).abs();
        let y = read(d1) * g1 + read(d2) * g2;
        self.w = (self.w + 1) % n;
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_roundtrip() {
        let mut v = Varispeed { on: true, ..Default::default() };
        v.set_from(VarispeedUnit::Bpm, 132.0, 120.0);
        assert!((v.percent - 10.0).abs() < 1e-9);
        v.set_from(VarispeedUnit::Detune, 12.0, 120.0);
        assert!((v.percent - 100.0).abs() < 1e-9);
        v.set_from(VarispeedUnit::Tuning, 220.0, 120.0);
        assert!((v.percent + 50.0).abs() < 1e-9);
        assert!((v.factor() - 0.5).abs() < 1e-9);
        v.set_from(VarispeedUnit::Percent, 500.0, 120.0);
        assert_eq!(v.percent, 100.0);
    }

    #[test]
    fn shifter_halves_frequency() {
        let sr = 44100.0;
        let mut s = PitchShifter::new(sr);
        let n = 44100usize;
        let f = 880.0;
        let out: Vec<f32> = (0..n).map(|i| s.process((i as f32 / sr * f * std::f32::consts::TAU).sin(), 0.5)).collect();
        // Passaggi per lo zero nella seconda metà: circa 2·440 al secondo.
        let zc = out[n / 2..].windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f32 * 2.0;
        assert!((zc - 440.0).abs() < 40.0, "{zc}");
    }
}
