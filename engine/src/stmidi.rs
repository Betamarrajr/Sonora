//! Ritmo smart per le regioni MIDI (manuale di Logic, «Smart Tempo Editor»: «You can also use
//! Smart Tempo with MIDI regions … the Smart Tempo analysis and any edits you make in the Smart
//! Tempo Editor are saved directly to the MIDI regions»). Analisi delle note (marcatori dei
//! battiti), suggerimenti di battere/battito, raddoppio/dimezzamento, spostamento dei marcatori,
//! «Applica il tempo della regione al tempo del progetto» e «Applica il tempo del progetto alla
//! regione e al battere».

use serde::{Deserialize, Serialize};

use crate::model::{Project, Region, TempoChange};
use crate::PPQ;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct MidiSmartTempo {
    /// Marcatori dei battiti (tick dall'inizio della regione), crescenti.
    pub markers: Vec<u64>,
    /// Indice del marcatore che è un battere (gli altri battere ogni `bpb`).
    pub downbeat: usize,
    /// Battiti per misura.
    pub bpb: u32,
    /// Suggerimenti: (tick, battere?).
    #[serde(default)]
    pub hints: Vec<(u64, bool)>,
}

impl MidiSmartTempo {
    pub fn is_downbeat(&self, k: usize) -> bool {
        let b = self.bpb.max(1) as i64;
        (k as i64 - self.downbeat as i64).rem_euclid(b) == 0
    }

    /// Ritmo rilevato (BPM) con il ritmo del progetto `bpm`: media degli intervalli.
    pub fn tempo(&self, bpm: f64) -> f64 {
        if self.markers.len() < 2 {
            return bpm;
        }
        let span = (self.markers[self.markers.len() - 1] - self.markers[0]) as f64 / (self.markers.len() - 1) as f64;
        bpm * PPQ as f64 / span.max(1.0)
    }

    /// Ritmo costante (intervalli entro 1 tick) o variabile.
    pub fn constant(&self) -> bool {
        let d: Vec<u64> = self.markers.windows(2).map(|w| w[1] - w[0]).collect();
        d.iter().all(|x| x.abs_diff(d[0]) <= 1)
    }

    /// Raddoppia il ritmo (un marcatore in mezzo a ogni intervallo).
    pub fn double(&mut self) {
        let mut out = Vec::new();
        for w in self.markers.windows(2) {
            out.push(w[0]);
            out.push((w[0] + w[1]) / 2);
        }
        if let Some(l) = self.markers.last() {
            out.push(*l);
        }
        self.markers = out;
        self.downbeat *= 2;
    }

    /// Dimezza il ritmo (un marcatore ogni due, il battere resta).
    pub fn half(&mut self) {
        let start = self.downbeat % 2;
        self.markers = self.markers.iter().skip(start).step_by(2).copied().collect();
        self.downbeat = (self.downbeat - start) / 2;
    }

    /// Sposta il marcatore `k` (fra i vicini).
    pub fn move_marker(&mut self, k: usize, t: u64) {
        let lo = if k > 0 { self.markers[k - 1] + 1 } else { 0 };
        let hi = self.markers.get(k + 1).map(|x| x - 1).unwrap_or(u64::MAX);
        if let Some(m) = self.markers.get_mut(k) {
            *m = t.clamp(lo, hi.max(lo));
        }
    }

    /// Posizione musicale (in battiti dal primo marcatore) di un tick della regione.
    pub fn beat_of(&self, t: u64) -> f64 {
        let m = &self.markers;
        if m.len() < 2 {
            return (t as f64 - m.first().copied().unwrap_or(0) as f64) / PPQ as f64;
        }
        let k = match m.binary_search(&t) {
            Ok(k) => return k as f64,
            Err(k) => k.clamp(1, m.len() - 1) - 1,
        };
        k as f64 + (t as f64 - m[k] as f64) / (m[k + 1] - m[k]) as f64
    }
}

/// Analisi: periodo e fase della griglia che meglio spiega gli attacchi delle note (preferendo
/// il ritmo del progetto); i suggerimenti di battere fissano fase e, se sono almeno due, periodo.
pub fn analyze(r: &Region, bpb: u32, hints: &[(u64, bool)]) -> MidiSmartTempo {
    let len = r.length.max(1);
    let mut on: Vec<u64> = r.notes.iter().filter(|n| n.start < len).map(|n| n.start).collect();
    on.sort_unstable();
    on.dedup();
    let mut db: Vec<u64> = hints.iter().filter(|h| h.1).map(|h| h.0).collect();
    db.sort_unstable();
    let beats_hint: Vec<u64> = hints.iter().map(|h| h.0).collect();
    let (mut period, mut phase) = (PPQ as f64, 0.0f64);
    if db.len() >= 2 {
        let span = (db[db.len() - 1] - db[0]) as f64;
        let bars = (span / (bpb.max(1) as f64 * PPQ as f64)).round().max(1.0);
        period = span / (bars * bpb.max(1) as f64);
        phase = db[0] as f64 % period;
    } else if on.len() + beats_hint.len() >= 3 {
        let pts: Vec<f64> = on.iter().chain(beats_hint.iter()).map(|&t| t as f64).collect();
        let mut best = (f64::MIN, period, phase);
        let mut p = PPQ as f64 * 0.5;
        while p <= PPQ as f64 * 2.0 + 0.1 {
            let phases: Vec<f64> = match db.first() {
                Some(&d) => vec![d as f64 % p],
                None => (0..24).map(|k| k as f64 * p / 24.0).collect(),
            };
            for ph in phases {
                let score: f64 = pts.iter().map(|&t| {
                    let d = ((t - ph) / p).rem_euclid(1.0);
                    let d = d.min(1.0 - d);
                    (-(d * 12.0).powi(2)).exp()
                }).sum::<f64>() * (1.0 - 0.15 * (p / PPQ as f64).log2().abs()) - 0.001 * ph / p;
                if score > best.0 + 1e-9 {
                    best = (score, p, ph);
                }
            }
            p += PPQ as f64 / 96.0;
        }
        period = best.1;
        phase = best.2;
    }
    let mut markers = Vec::new();
    let mut t = phase;
    while t <= len as f64 + 0.5 {
        markers.push(t.round() as u64);
        t += period;
    }
    let downbeat = match db.first() {
        Some(&d) => markers.iter().enumerate().min_by_key(|(_, m)| m.abs_diff(d)).map(|(k, _)| k % bpb.max(1) as usize).unwrap_or(0),
        None => 0,
    };
    MidiSmartTempo { markers, downbeat, bpb: bpb.max(1), hints: hints.to_vec() }
}

/// Mappa i tick della regione sulla griglia: il marcatore k va al battito k (dal primo), con
/// estrapolazione prima del primo e dopo l'ultimo.
fn remap(st: &MidiSmartTempo, t: u64, origin: f64) -> f64 {
    origin + st.beat_of(t) * PPQ as f64
}

fn remap_region(r: &mut Region, st: &MidiSmartTempo, new_start_abs: f64) {
    let origin = new_start_abs;
    let s0 = remap(st, 0, origin);
    for n in r.notes.iter_mut() {
        let a = remap(st, n.start, origin);
        let b = remap(st, n.start + n.length, origin);
        n.start = (a - s0).round().max(0.0) as u64;
        n.length = ((b - a).round() as u64).max(1);
    }
    for c in r.ctrl.iter_mut() {
        c.tick = (remap(st, c.tick, origin) - s0).round().max(0.0) as u64;
    }
    r.length = ((remap(st, r.length, origin) - s0).round() as u64).max(1);
}

/// «Applica il tempo della regione al tempo del progetto»: il ritmo del progetto segue la
/// regione (un cambio di ritmo per battito) e le note vanno sulla griglia, quindi suonano negli
/// stessi istanti di prima. Con `align` il primo battere va sulla misura più vicina.
pub fn apply_region_tempo(p: &mut Project, track: u64, region: u64, align: bool) -> bool {
    let Some(r) = p.region_by_id(region).cloned() else { return false };
    let Some(st) = r.smart_tempo.clone().filter(|s| s.markers.len() >= 2) else { return false };
    let bpm = p.bpm_at(r.start);
    let a0 = r.start + st.markers[0];
    // Primo battito sulla griglia: al suo posto, o sul battere della misura più vicina.
    let g0 = if align {
        let first_db = st.markers.get(st.downbeat).copied().unwrap_or(st.markers[0]);
        let bar = p.bar_at(r.start + first_db);
        let near = if (r.start + first_db) - bar.start > bar.end() - (r.start + first_db) { bar.end() } else { bar.start };
        near.saturating_sub(st.downbeat as u64 * PPQ)
    } else {
        a0
    };
    let n = st.markers.len();
    let g_end = g0 + (n as u64 - 1) * PPQ;
    p.tempo_changes.retain(|c| c.tick < g0 || c.tick > g_end);
    for k in 0..n - 1 {
        let d = (st.markers[k + 1] - st.markers[k]).max(1) as f64;
        let bpm_k = ((bpm * PPQ as f64 / d) * 100.0).round() / 100.0;
        p.tempo_changes.push(TempoChange { tick: g0 + k as u64 * PPQ, bpm: bpm_k });
    }
    p.tempo_changes.push(TempoChange { tick: g_end, bpm });
    p.tempo_changes.sort_by_key(|c| c.tick);
    p.tempo_changes.dedup_by_key(|c| c.tick);
    let new_start = remap(&st, 0, g0 as f64).round().max(0.0);
    if let Some(r) = p.region_mut_by_id(region) {
        remap_region(r, &st, g0 as f64);
        r.start = new_start as u64;
        let off = g0 as i64 - r.start as i64;
        r.smart_tempo = Some(MidiSmartTempo { markers: (0..n as u64).map(|k| (off + (k * PPQ) as i64).max(0) as u64).collect(), downbeat: st.downbeat, bpb: st.bpb, hints: Vec::new() });
    }
    p.refresh_audio_lengths();
    let _ = track;
    true
}

/// «Applica il tempo del progetto alla regione e al battere»: il ritmo del progetto resta, le
/// note si adattano alla griglia del progetto e il battere della regione va sul battere.
pub fn apply_project_tempo(p: &mut Project, region: u64) -> bool {
    let Some(r) = p.region_by_id(region).cloned() else { return false };
    let Some(st) = r.smart_tempo.clone().filter(|s| s.markers.len() >= 2) else { return false };
    let first_db = st.markers.get(st.downbeat).copied().unwrap_or(st.markers[0]);
    let bar = p.bar_at(r.start + first_db);
    let near = if (r.start + first_db) - bar.start > bar.end() - (r.start + first_db) { bar.end() } else { bar.start };
    let g0 = near.saturating_sub(st.downbeat as u64 * PPQ);
    let new_start = remap(&st, 0, g0 as f64).round().max(0.0);
    let n = st.markers.len() as u64;
    if let Some(r) = p.region_mut_by_id(region) {
        remap_region(r, &st, g0 as f64);
        r.start = new_start as u64;
        let off = g0 as i64 - r.start as i64;
        r.smart_tempo = Some(MidiSmartTempo { markers: (0..n).map(|k| (off + (k * PPQ) as i64).max(0) as u64).collect(), downbeat: st.downbeat, bpb: st.bpb, hints: Vec::new() });
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Note;

    fn note(start: u64) -> Note {
        Note { pitch: 60, start, length: 100, velocity: 90, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }
    }

    #[test]
    fn analisi_di_note_suonate_piu_lente() {
        // Battiti ogni 1200 tick (ritmo 96 se il progetto è a 120), dal tick 300.
        let notes: Vec<Note> = (0..12).map(|k| note(300 + k * 1200)).collect();
        let r = Region::new(1, "r", 0, 15000, notes);
        let st = analyze(&r, 4, &[]);
        assert!((st.tempo(120.0) - 96.0).abs() < 1.5, "{}", st.tempo(120.0));
        assert!(st.markers[0].abs_diff(300) <= 15, "{:?}", &st.markers[..3]);
    }

    #[test]
    fn suggerimenti_di_battere_fissano_il_periodo() {
        let r = Region::new(1, "r", 0, PPQ * 16, Vec::new());
        let st = analyze(&r, 4, &[(100, true), (100 + PPQ * 8, true)]);
        // 8 battiti in 2 misure → periodo PPQ·8/8.
        assert_eq!(st.markers[1] - st.markers[0], PPQ);
        assert_eq!(st.markers[st.downbeat], 100);
    }

    #[test]
    fn un_suggerimento_di_battere_fissa_la_fase() {
        let r = Region::new(1, "r", 0, PPQ * 4, vec![note(0)]);
        let st = analyze(&r, 4, &[(1470, true), (2500, false)]);
        assert!(st.markers.contains(&1470), "{:?}", st.markers);
        assert_eq!(st.markers[st.downbeat], 1470);
    }

    #[test]
    fn raddoppio_e_dimezzamento() {
        let mut st = MidiSmartTempo { markers: vec![0, 960, 1920, 2880], downbeat: 0, bpb: 4, hints: Vec::new() };
        st.double();
        assert_eq!(st.markers, vec![0, 480, 960, 1440, 1920, 2400, 2880]);
        st.half();
        assert_eq!(st.markers, vec![0, 960, 1920, 2880]);
        st.move_marker(1, 5000);
        assert_eq!(st.markers[1], 1919);
    }

    #[test]
    fn applica_tempo_regione_al_progetto_mantiene_gli_istanti() {
        let mut p = Project::default();
        p.bpm = 120.0;
        let t = p.add_track(crate::model::InstrumentKind::Synth);
        let notes: Vec<Note> = (0..8).map(|k| note(k * 1200)).collect();
        let mut r = Region::new(p.alloc_id(), "r", PPQ * 4, 1200 * 8, notes);
        r.smart_tempo = Some(analyze(&r, 4, &[(0, true)]));
        let rid = r.id;
        let secs_before: Vec<f64> = r.notes.iter().map(|n| p.tick_to_seconds((r.start + n.start) as f64)).collect();
        p.track_mut(t).unwrap().regions.push(r);
        assert!(apply_region_tempo(&mut p, t, rid, false));
        let r = p.region_by_id(rid).unwrap();
        // Note sulla griglia (un battito l'una) e negli stessi istanti.
        for (k, n) in r.notes.iter().enumerate() {
            assert!(n.start.abs_diff(k as u64 * PPQ) <= 2, "nota {k}: {}", n.start);
            let s = p.tick_to_seconds((r.start + n.start) as f64);
            assert!((s - secs_before[k]).abs() < 0.01, "nota {k}: {s} vs {}", secs_before[k]);
        }
        assert!((p.bpm_at(r.start + PPQ) - 96.0).abs() < 0.5);
    }
}
