//! Parametri dei plug-in interni con gli stessi passi di Logic (vista Controlli).
//!
//! Fonte: `engine/data/plugin_params/` (scheda e scansione di ogni cursore lette con
//! l'accessibilità di macOS). Le tabelle sono generate da `gen_logicpar.py` in
//! `logicpar_data.rs`: per ogni parametro, nell'ordine della vista Controlli di Logic, il
//! tipo, il passo di default, il testo mostrato a ogni passo e il valore corrispondente nel
//! motore di Sonora (`AudioFx::get_param` / `set_param`, indice `eng`).
//!
//! Regola: il parametro di Sonora ha lo stesso numero di passi di Logic; trascinamenti,
//! ⌥-clic e automazione lavorano sull'indice del passo, il motore riceve il valore del passo.

use crate::audiofx::{AudioFx, K_CHANNEL_EQ, K_CHROMAVERB, K_COMPRESSOR, K_TAPE_DELAY};

/// Tipo di controllo nella vista Controlli di Logic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LKind {
    /// Cursore a passi (testo e valore per ogni passo).
    Slider,
    /// Menu a comparsa (testi = opzioni, valori = valore del motore per opzione).
    Menu,
    /// Pulsanti di opzione.
    Radio,
    /// Casella di controllo (0/1).
    Check,
    /// Indicatore in sola lettura (riduzione di guadagno).
    Meter,
}

/// Un parametro come lo espone Logic.
#[derive(Clone, Copy, Debug)]
pub struct LParam {
    /// Nome nella vista Controlli (in inglese anche con Logic in italiano).
    pub name: &'static str,
    pub kind: LKind,
    /// Passo (o opzione) di default.
    pub def: u32,
    /// Indice del parametro nel motore (`-1`: nessuno, es. indicatori).
    pub eng: i16,
    /// Titolo di sezione mostrato sopra il parametro (es. «Side Chain Filter»).
    pub header: Option<&'static str>,
    pub texts: &'static [&'static str],
    pub vals: &'static [f32],
}

include!("logicpar_data.rs");

impl LParam {
    /// Numero di passi (cursori) o di opzioni.
    pub fn steps(&self) -> u32 {
        match self.kind {
            LKind::Check => 2,
            _ => self.vals.len() as u32,
        }
    }
    /// Valore del motore al passo `s`.
    pub fn value(&self, s: u32) -> f32 {
        self.vals[(s as usize).min(self.vals.len() - 1)]
    }
    /// Passo più vicino al valore del motore.
    pub fn step_of(&self, v: f32) -> u32 {
        let mut best = 0usize;
        let mut d = f32::MAX;
        for (k, x) in self.vals.iter().enumerate() {
            let e = (x - v).abs();
            if e < d {
                d = e;
                best = k;
            }
        }
        best as u32
    }
    /// Testo mostrato da Logic al passo `s`.
    pub fn text(&self, s: u32) -> &'static str {
        match self.kind {
            LKind::Check => "",
            _ => self.texts.get(s as usize).copied().unwrap_or(""),
        }
    }
    /// Posizione 0–1 del passo (manopole e cursori: lineari rispetto al passo).
    pub fn frac(&self, s: u32) -> f32 {
        let n = self.steps().max(2) - 1;
        s.min(n) as f32 / n as f32
    }
    /// Passo alla posizione 0–1.
    pub fn step_at(&self, f: f32) -> u32 {
        let n = self.steps().max(2) - 1;
        (f.clamp(0.0, 1.0) * n as f32).round() as u32
    }
}

/// Tabella dei parametri di Logic per il tipo di effetto, se l'audit la documenta.
pub fn table(kind: u8) -> Option<&'static [LParam]> {
    match kind {
        K_COMPRESSOR => Some(&COMPRESSOR),
        K_CHANNEL_EQ => Some(&CHANNEL_EQ),
        K_CHROMAVERB => Some(&CHROMAVERB),
        K_TAPE_DELAY => Some(&TAPE_DELAY),
        _ => None,
    }
}

/// Parametro di Logic legato all'indice `eng` del motore.
pub fn by_eng(kind: u8, eng: u8) -> Option<&'static LParam> {
    table(kind)?.iter().find(|p| p.eng == eng as i16)
}

/// Porta un valore del motore sul passo di Logic più vicino (stesso numero di passi).
pub fn snap(kind: u8, eng: u8, v: f32) -> f32 {
    match by_eng(kind, eng) {
        Some(p) if p.kind != LKind::Meter => p.value(p.step_of(v)),
        _ => v,
    }
}

/// Testo di Logic per il valore del motore (vista Controlli, automazione, campi).
pub fn text_of(kind: u8, eng: u8, v: f32) -> Option<&'static str> {
    let p = by_eng(kind, eng)?;
    match p.kind {
        LKind::Check => Some(if v >= 0.5 { "On" } else { "Off" }),
        LKind::Meter => None,
        _ => Some(p.text(p.step_of(v))),
    }
}

/// Passo corrente di un parametro di Logic letto dall'effetto.
pub fn step(fx: &AudioFx, p: &LParam) -> u32 {
    if p.eng < 0 {
        return p.def;
    }
    let v = fx.get_param(p.eng as u8).unwrap_or(p.value(p.def));
    match p.kind {
        LKind::Check => (v >= 0.5) as u32,
        _ => p.step_of(v),
    }
}

/// Scrive il passo `s` nel motore. Vero se il valore è cambiato.
pub fn set_step(fx: &mut AudioFx, p: &LParam, s: u32) -> bool {
    if p.eng < 0 || p.kind == LKind::Meter {
        return false;
    }
    let s = s.min(p.steps() - 1);
    if step(fx, p) == s {
        return false;
    }
    let v = match p.kind {
        LKind::Check => s as f32,
        _ => p.value(s),
    };
    fx.set_param(p.eng as u8, v);
    true
}
