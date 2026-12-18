//! Parametri della regione dell'Inspector di Logic (oltre a Mute, Loop, Quantizza, Trasponi e
//! Velocity, che sono campi della regione): colore, Ritardo, Dinamica, Durata gate, Clip Length,
//! Partitura, quantizzazione avanzata (Q-Swing, Q-Strength, Q-Range, Q-Flam, Q-Velocity,
//! Q-Length, Smart Quantize) e alias. Al contrario e intonazione dell'audio sono nel clip audio.
//!
//! Tutti i parametri sono non distruttivi: agiscono in riproduzione e si possono rendere
//! permanenti con Funzioni > Parametri regione MIDI > Applica tutti i parametri in modo permanente.

use crate::model::{Note, Region};
use serde::{Deserialize, Serialize};

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// Dinamica (Dynamics): percentuale di espansione/compressione della velocity attorno a 64,
/// oppure "Fisso" (tutte le note a 64).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Dynamics {
    Pct(u16),
    Fixed,
}

impl Default for Dynamics {
    fn default() -> Self {
        Dynamics::Pct(100)
    }
}

impl Dynamics {
    /// Valori del menu di Logic.
    pub const MENU: [Dynamics; 11] = [
        Dynamics::Fixed,
        Dynamics::Pct(25),
        Dynamics::Pct(50),
        Dynamics::Pct(75),
        Dynamics::Pct(88),
        Dynamics::Pct(100),
        Dynamics::Pct(114),
        Dynamics::Pct(133),
        Dynamics::Pct(150),
        Dynamics::Pct(200),
        Dynamics::Pct(400),
    ];
    pub fn label(self) -> String {
        match self {
            Dynamics::Fixed => crate::lang::tx("Fisso", "Fixed").to_string(),
            Dynamics::Pct(100) => "—".into(),
            Dynamics::Pct(p) => format!("{p}%"),
        }
    }
    pub fn apply(self, v: u8) -> u8 {
        match self {
            Dynamics::Fixed => 64,
            Dynamics::Pct(p) => (64.0 + (v as f32 - 64.0) * p as f32 / 100.0).round().clamp(1.0, 127.0) as u8,
        }
    }
}

/// Durata gate (Gate Time): percentuale della durata, "Fisso" (staccatissimo) o "Legato".
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Gate {
    Pct(u16),
    Fix,
    Legato,
}

impl Default for Gate {
    fn default() -> Self {
        Gate::Pct(100)
    }
}

impl Gate {
    pub const MENU: [Gate; 11] = [Gate::Fix, Gate::Pct(25), Gate::Pct(50), Gate::Pct(75), Gate::Pct(88), Gate::Pct(100), Gate::Pct(114), Gate::Pct(133), Gate::Pct(150), Gate::Pct(200), Gate::Legato];
    pub fn label(self) -> String {
        match self {
            Gate::Fix => crate::lang::tx("Fisso", "Fix").to_string(),
            Gate::Legato => "Legato".into(),
            Gate::Pct(100) => "—".into(),
            Gate::Pct(p) => format!("{p}%"),
        }
    }
}

/// Parametri aggiuntivi di una regione (tutti con il valore neutro di default).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RegionParams {
    /// Colore della regione (None = colore della traccia).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    /// Ritardo (positivo) o anticipo (negativo) in tick, oppure in millisecondi.
    #[serde(skip_serializing_if = "is_default")]
    pub delay_ticks: i32,
    #[serde(skip_serializing_if = "is_default")]
    pub delay_ms: f32,
    #[serde(skip_serializing_if = "is_default")]
    pub delay_in_ms: bool,
    #[serde(skip_serializing_if = "is_default")]
    pub dynamics: Dynamics,
    #[serde(skip_serializing_if = "is_default")]
    pub gate: Gate,
    /// Clip Length: le note che superano il bordo destro si fermano alla fine della regione.
    #[serde(skip_serializing_if = "is_default")]
    pub clip_length: bool,
    /// Partitura: nascondi la regione nella partitura.
    #[serde(skip_serializing_if = "is_default")]
    pub score_hide: bool,
    /// Quantizzazione avanzata. Q-Swing in % (50 = neutro), Q-Strength in % (100 = piena).
    #[serde(skip_serializing_if = "is_default")]
    pub q_swing: Option<u8>,
    #[serde(skip_serializing_if = "is_default")]
    pub q_strength: Option<u8>,
    /// Q-Range in tick: > 0 quantizza solo le note più lontane, < 0 solo quelle più vicine.
    #[serde(skip_serializing_if = "is_default")]
    pub q_range: i32,
    /// Q-Flam in tick: arpeggia gli accordi (positivo verso l'alto, negativo verso il basso).
    #[serde(skip_serializing_if = "is_default")]
    pub q_flam: i32,
    /// Q-Velocity e Q-Length in % (con un groove template).
    #[serde(skip_serializing_if = "is_default")]
    pub q_velocity: i8,
    #[serde(skip_serializing_if = "is_default")]
    pub q_length: i8,
    /// Smart Quantize (altrimenti Classic Quantize).
    #[serde(skip_serializing_if = "is_default")]
    pub smart_quantize: bool,
    /// Seconda griglia per le quantizzazioni miste (es. 1/16 e 1/24), in tick.
    #[serde(skip_serializing_if = "is_default")]
    pub quantize2: u64,
    /// Groove template usato come griglia di quantizzazione (id della regione sorgente).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub groove: Option<u64>,
    /// Accordi della regione (Chord ID): (inizio relativo, durata, nome).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub chords: Vec<(u64, u64, String)>,
    /// Regione Session Player impostata su «Segui traccia Accordi globale» anche se ha accordi
    /// propri (manuale: di default una regione con accordi segue i propri).
    #[serde(skip_serializing_if = "is_default")]
    pub follow_global_chords: bool,
    /// Alias MIDI: la regione suona le note della regione con questo id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alias_of: Option<u64>,
}

impl RegionParams {
    pub fn is_neutral(&self) -> bool {
        *self == RegionParams::default()
    }
    pub fn swing(&self) -> u8 {
        self.q_swing.unwrap_or(50)
    }
    pub fn strength(&self) -> u8 {
        self.q_strength.unwrap_or(100)
    }
    /// Ritardo in tick al tempo indicato.
    pub fn delay_at(&self, bpm: f64) -> i64 {
        if self.delay_in_ms {
            (self.delay_ms as f64 / 1000.0 * bpm / 60.0 * crate::PPQ as f64).round() as i64
        } else {
            self.delay_ticks as i64
        }
    }
    /// Nessun parametro MIDI attivo oltre ai campi base.
    pub fn midi_neutral(&self) -> bool {
        self.dynamics == Dynamics::default() && self.gate == Gate::default() && self.q_flam == 0
    }
}

/// Punto della griglia più vicino a `t` con swing (ogni secondo punto spostato) e seconda griglia.
pub fn grid_target(t: u64, grid: u64, swing: u8, grid2: u64, template: Option<&[u64]>) -> u64 {
    if let Some(tpl) = template.filter(|v| !v.is_empty()) {
        // Groove template: posizioni della regione modello ripetute ogni `grid` (la sua durata).
        let len = grid.max(1);
        let base = t / len * len;
        let mut best = (u64::MAX, t);
        for k in [base.saturating_sub(len), base, base + len] {
            for p in tpl {
                let c = k + p;
                let d = c.abs_diff(t);
                if d < best.0 {
                    best = (d, c);
                }
            }
        }
        return best.1;
    }
    let snap = |g: u64| -> u64 {
        if g == 0 {
            return t;
        }
        let shift = |i: u64| -> u64 {
            let p = i * g;
            if swing != 50 && i % 2 == 1 { p + (g as f64 * 2.0 * (swing as f64 - 50.0) / 100.0).round() as u64 } else { p }
        };
        let i = t / g;
        let mut best = (u64::MAX, t);
        for k in [i.saturating_sub(1), i, i + 1] {
            let c = shift(k);
            let d = c.abs_diff(t);
            if d < best.0 {
                best = (d, c);
            }
        }
        best.1
    };
    let a = snap(grid);
    if grid2 > 0 {
        let b = snap(grid2);
        if b.abs_diff(t) < a.abs_diff(t) {
            return b;
        }
    }
    a
}

/// Griglia di un groove template vista da una regione: punti (posizione relativa all'inizio della
/// regione entro un periodo, velocity, durata) che si ripetono ogni `period` tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GrooveGrid {
    pub pts: Vec<(u64, u8, u64)>,
    pub period: u64,
}

impl GrooveGrid {
    /// Punto del groove più vicino a `t` (tick relativi alla regione): (posizione, velocity, durata).
    pub fn nearest(&self, t: u64) -> (u64, u8, u64) {
        let len = self.period.max(1);
        let base = t / len * len;
        let mut best = (u64::MAX, (t, 0, 0));
        for k in [base.saturating_sub(len), base, base + len] {
            for &(p, v, l) in &self.pts {
                let c = k + p;
                let d = c.abs_diff(t);
                if d < best.0 {
                    best = (d, (c, v, l));
                }
            }
        }
        best.1
    }
}

/// Groove template creato da una o più regioni (Quantizza > Crea template groove).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct GrooveTemplate {
    /// Regione sorgente (la prima selezionata): dà il nome e deve restare nel progetto.
    pub source: u64,
    pub name: String,
    /// Altre regioni che contribuiscono.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<u64>,
    /// Attacchi delle regioni audio (transienti) in tick assoluti, rilevati alla creazione.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio_onsets: Vec<u64>,
}

impl crate::model::Project {
    /// Griglia del groove `source` per una regione che inizia a `region_start`. `None` se il
    /// template non esiste o la regione sorgente è stata eliminata (come in Logic: il nome resta,
    /// ma non ha effetto).
    pub fn groove_grid(&self, source: u64, region_start: u64) -> Option<GrooveGrid> {
        let g = self.grooves.iter().find(|g| g.source == source)?;
        let src = self.region(source)?;
        // Attacchi assoluti delle regioni MIDI (aggiornati: il template segue la regione) e audio.
        let mut pts: Vec<(u64, u8, u64)> = Vec::new();
        let mut span = (src.start, src.end());
        for id in std::iter::once(source).chain(g.also.iter().copied()) {
            let Some(r) = self.region(id) else { continue };
            span = (span.0.min(r.start), span.1.max(r.end()));
            if r.audio.is_none() {
                pts.extend(r.notes.iter().filter(|n| n.start < r.length).map(|n| (r.start + n.start, n.velocity, n.length)));
            }
        }
        pts.extend(g.audio_onsets.iter().map(|&t| (t, 0, 0)));
        if pts.is_empty() {
            return None;
        }
        pts.sort_by_key(|p| p.0);
        // Più attacchi attorno alla stessa posizione: conta solo il primo.
        let win = crate::PPQ / 16;
        let mut kept: Vec<(u64, u8, u64)> = Vec::new();
        for p in pts {
            if kept.last().is_none_or(|k| p.0 >= k.0 + win) {
                kept.push(p);
            }
        }
        // Periodo: la durata della sorgente arrotondata a battute intere.
        let bar = self.bar_at(span.0).len.max(1);
        let period = (span.1 - span.0).div_ceil(bar).max(1) * bar;
        let phase = |t: u64| ((t as i128 - region_start as i128).rem_euclid(period as i128)) as u64;
        let mut out: Vec<(u64, u8, u64)> = kept.into_iter().map(|(t, v, l)| (phase(t), v, l)).collect();
        out.sort_by_key(|p| p.0);
        Some(GrooveGrid { pts: out, period })
    }
}

impl Region {
    /// Note della regione come vengono suonate, con tutti i parametri della regione
    /// (quantizzazione avanzata, trasposizione, velocity, dinamica, gate, Q-Flam).
    /// `notes` sono le note sorgente (quelle della regione, o dell'originale per un alias).
    /// `template` = posizioni del groove template (tick relativi), se scelto.
    pub fn playback_notes_from(&self, notes: &[Note], groove: Option<&GrooveGrid>) -> Vec<Note> {
        let p = &self.p;
        let template = groove.filter(|g| !g.pts.is_empty());
        let grid = if template.is_some() { 0 } else { self.quantize };
        let strength = p.strength() as f64 / 100.0;
        let target = |s: u64| -> u64 {
            if grid == 0 && template.is_none() {
                return s;
            }
            let t = match template {
                Some(g) => g.nearest(s).0,
                None => grid_target(s, grid, p.swing(), p.quantize2, None),
            };
            let dist = t.abs_diff(s) as i64;
            if p.q_range > 0 && dist <= p.q_range as i64 {
                return s;
            }
            if p.q_range < 0 && dist > (-p.q_range) as i64 {
                return s;
            }
            (s as f64 + (t as f64 - s as f64) * strength).round().max(0.0) as u64
        };
        // L'ordine delle note in uscita è quello delle note sorgente (stesso indice).
        let mut out: Vec<Note> = notes.to_vec();
        if p.smart_quantize && grid > 0 {
            // Smart Quantize: le note vicine si raggruppano attorno a un baricentro (pesato con la
            // velocity) che va sulla griglia; tutto il gruppo si sposta insieme e l'ordine resta.
            let mut idx: Vec<usize> = (0..notes.len()).collect();
            idx.sort_by_key(|&i| notes[i].start);
            let win = (grid / 2).max(1);
            let mut i = 0;
            while i < idx.len() {
                let mut j = i + 1;
                while j < idx.len() && notes[idx[j]].start - notes[idx[i]].start < win {
                    j += 1;
                }
                let (mut ws, mut wsum) = (0.0, 0.0);
                for &k in &idx[i..j] {
                    let w = notes[k].velocity.max(1) as f64;
                    ws += notes[k].start as f64 * w;
                    wsum += w;
                }
                let c = (ws / wsum).round() as u64;
                let shift = target(c) as i64 - c as i64;
                for &k in &idx[i..j] {
                    out[k].start = (notes[k].start as i64 + shift).max(0) as u64;
                }
                i = j;
            }
        } else {
            for n in &mut out {
                n.start = target(n.start);
            }
        }
        // Groove template: Q-Velocity e Q-Length portano velocity e durata verso quelle del modello.
        if let Some(g) = template {
            for (k, n) in out.iter_mut().enumerate() {
                let (_, v, l) = g.nearest(notes[k].start);
                if p.q_velocity != 0 && v > 0 {
                    let d = (v as f64 - n.velocity as f64) * p.q_velocity as f64 / 100.0;
                    n.velocity = (n.velocity as f64 + d).round().clamp(1.0, 127.0) as u8;
                }
                if p.q_length != 0 && l > 0 {
                    let d = (l as f64 - n.length as f64) * p.q_length as f64 / 100.0;
                    n.length = (n.length as f64 + d).round().max(1.0) as u64;
                }
            }
        }
        let max = self.length.saturating_sub(1);
        for n in &mut out {
            if (grid > 0 || template.is_some()) && n.start > max {
                n.start = max;
            }
            n.pitch = (n.pitch as i16 + self.transpose as i16).clamp(0, 127) as u8;
            let v = (n.velocity as i16 + self.velocity_offset as i16).clamp(1, 127) as u8;
            n.velocity = p.dynamics.apply(v);
        }
        // Durata gate.
        match p.gate {
            Gate::Pct(100) => {}
            Gate::Pct(pc) => {
                for n in &mut out {
                    n.length = ((n.length as f64 * pc as f64 / 100.0).round() as u64).max(1);
                }
            }
            Gate::Fix => {
                for n in &mut out {
                    n.length = n.length.min(crate::PPQ / 32).max(1);
                }
            }
            Gate::Legato => {
                let mut starts: Vec<u64> = out.iter().map(|n| n.start).collect();
                starts.sort_unstable();
                starts.dedup();
                for n in &mut out {
                    if let Some(&next) = starts.iter().find(|&&s| s > n.start) {
                        n.length = next - n.start;
                    }
                }
            }
        }
        // Q-Flam: le note che partono insieme si distribuiscono ad arpeggio.
        if p.q_flam != 0 {
            let mut idx: Vec<usize> = (0..out.len()).collect();
            idx.sort_by_key(|&i| (out[i].start, out[i].pitch));
            let mut i = 0;
            while i < idx.len() {
                let mut j = i + 1;
                while j < idx.len() && out[idx[j]].start == out[idx[i]].start {
                    j += 1;
                }
                let k = j - i;
                for (o, &ix) in idx[i..j].iter().enumerate() {
                    let step = if p.q_flam > 0 { o } else { k - 1 - o } as i64;
                    out[ix].start = (out[ix].start as i64 + step * p.q_flam.unsigned_abs() as i64).max(0) as u64;
                }
                i = j;
            }
        }
        out
    }

    /// Rende permanenti i parametri MIDI della regione (Applica tutti i parametri in modo
    /// permanente): le note vengono riscritte e i parametri tornano neutri; Loop e quantizzazione
    /// avanzata restano. Con `keep_delay` il ritardo non viene applicato.
    pub fn apply_params_permanently(&mut self, keep_delay: bool, bpm: f64) {
        if self.audio.is_some() {
            return;
        }
        let mut notes = self.playback_notes_from(&self.notes.clone(), None);
        if !keep_delay {
            let d = self.p.delay_at(bpm);
            if d != 0 {
                for n in &mut notes {
                    n.start = (n.start as i64 + d).max(0) as u64;
                }
                self.p.delay_ticks = 0;
                self.p.delay_ms = 0.0;
            }
        }
        notes.sort_by_key(|n| (n.start, n.pitch));
        self.notes = notes;
        self.transpose = 0;
        self.velocity_offset = 0;
        self.quantize = 0;
        self.p.quantize2 = 0;
        self.p.dynamics = Dynamics::default();
        self.p.gate = Gate::default();
        self.p.q_swing = None;
        self.p.q_flam = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PPQ;

    fn n(start: u64, pitch: u8, vel: u8) -> Note {
        Note { pitch, start, length: PPQ / 2, velocity: vel, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }
    }

    #[test]
    fn swing_strength_and_range() {
        let g = PPQ / 2; // ottavi
        assert_eq!(grid_target(g + 10, g, 50, 0, None), g);
        // Swing 66%: il secondo ottavo va avanti di (66-50)*2% della griglia.
        assert_eq!(grid_target(g + 10, g, 66, 0, None), g + (g as f64 * 0.32).round() as u64);
        let mut r = Region::new(1, "r", 0, PPQ * 4, Vec::new());
        r.quantize = g;
        r.p.q_strength = Some(50);
        let out = r.playback_notes_from(&[n(100, 60, 100)], None);
        assert_eq!(out[0].start, 50);
        r.p.q_strength = None;
        r.p.q_range = 120;
        // Vicina (100 tick): fuori dal Q-Range positivo resta ferma.
        assert_eq!(r.playback_notes_from(&[n(100, 60, 100)], None)[0].start, 100);
        assert_eq!(r.playback_notes_from(&[n(200, 60, 100)], None)[0].start, 0);
    }

    #[test]
    fn dynamics_gate_flam() {
        let mut r = Region::new(1, "r", 0, PPQ * 4, Vec::new());
        r.p.dynamics = Dynamics::Pct(200);
        r.p.gate = Gate::Legato;
        r.p.q_flam = 10;
        let out = r.playback_notes_from(&[n(0, 60, 80), n(0, 64, 48), n(PPQ, 67, 64)], None);
        let by = |p: u8| out.iter().find(|x| x.pitch == p).unwrap().clone();
        assert_eq!(by(60).velocity, 96);
        assert_eq!(by(64).velocity, 32);
        assert_eq!(by(60).start, 0);
        assert_eq!(by(64).start, 10, "flam verso l'alto");
        assert_eq!(by(60).length, PPQ, "legato fino alla nota successiva");
        r.p.dynamics = Dynamics::Fixed;
        assert!(r.playback_notes_from(&[n(0, 60, 10)], None).iter().all(|x| x.velocity == 64));
    }

    #[test]
    fn smart_quantize_keeps_order() {
        let mut r = Region::new(1, "r", 0, PPQ * 4, Vec::new());
        r.quantize = PPQ;
        r.p.smart_quantize = true;
        // Arpeggio rapido vicino al battito 2: si sposta tutto insieme, l'ordine resta.
        let out = r.playback_notes_from(&[n(PPQ + 40, 60, 100), n(PPQ + 60, 64, 100), n(PPQ + 80, 67, 100)], None);
        let s: Vec<u64> = out.iter().map(|x| x.start).collect();
        assert_eq!(s, vec![PPQ - 20, PPQ, PPQ + 20]);
    }

    #[test]
    fn apply_permanently() {
        let mut r = Region::new(1, "r", 0, PPQ * 4, vec![n(10, 60, 100)]);
        r.quantize = PPQ;
        r.transpose = 2;
        r.p.delay_ticks = 5;
        r.apply_params_permanently(false, 120.0);
        assert_eq!(r.notes[0].start, 5);
        assert_eq!(r.notes[0].pitch, 62);
        assert_eq!((r.quantize, r.transpose, r.p.delay_ticks), (0, 0, 0));
    }

    #[test]
    fn groove_template_moves_notes_and_follows_source() {
        use crate::model::{InstrumentKind, Project};
        let mut p = Project::default();
        let t = p.add_track(InstrumentKind::Synth);
        let bar = p.ticks_per_bar();
        // Sorgente: crome con la seconda di ogni coppia in ritardo (swing), 1 battuta, velocity alternate.
        let e = crate::PPQ / 2;
        let src_notes: Vec<Note> = (0..8).map(|i| Note::new(60, i * e + if i % 2 == 1 { 80 } else { 0 }, 100, if i % 2 == 0 { 120 } else { 60 })).collect();
        let sid = p.alloc_id();
        p.track_mut(t).unwrap().regions.push(Region::new(sid, "Groove", 0, bar, src_notes));
        p.grooves.push(GrooveTemplate { source: sid, name: "Groove".into(), also: vec![], audio_onsets: vec![] });
        // Destinazione: crome dritte due battute dopo.
        let rid = p.alloc_id();
        let mut r = Region::new(rid, "Clav", bar * 2, bar, (0..8).map(|i| Note::new(64, i * e, 100, 100)).collect());
        r.p.groove = Some(sid);
        r.p.q_velocity = 100;
        let g = p.groove_grid(sid, r.start).unwrap();
        assert_eq!(g.period, bar);
        let out = r.playback_notes_from(&r.notes.clone(), Some(&g));
        assert_eq!(out[1].start, e + 80);
        assert_eq!(out[2].start, 2 * e);
        assert_eq!(out[1].velocity, 60);
        assert_eq!(out[0].velocity, 120);
        // Sorgente eliminata: il nome resta ma il template non ha effetto.
        p.track_mut(t).unwrap().regions.clear();
        assert!(p.groove_grid(sid, r.start).is_none());
    }
}
