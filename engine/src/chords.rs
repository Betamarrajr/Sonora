//! Traccia Accordi di Logic Pro (Fase 7): gruppi di accordi, loop, trasposizione, ritmo degli
//! accordi, progressioni (numeri romani adattati alla tonalità), analisi della tonalità e
//! riconoscimento degli accordi nell'audio (cromagramma).

use crate::audiofile::AudioData;
use crate::model::{ChordMark, ChordSpec, KeyChange, NOTE_NAMES, Project, parse_chord_spec};

/// Scale associabili a un accordo (menu Scala della finestra Modifica accordo).
pub const CHORD_SCALES: [(&str, &str); 13] = [
    ("Di default", "Default"),
    ("Ionica (maggiore)", "Ionian (Major)"),
    ("Dorica", "Dorian"),
    ("Frigia", "Phrygian"),
    ("Lidia", "Lydian"),
    ("Misolidia", "Mixolydian"),
    ("Eolia (minore naturale)", "Aeolian (Natural Minor)"),
    ("Locria", "Locrian"),
    ("Minore armonica", "Harmonic Minor"),
    ("Minore melodica", "Melodic Minor"),
    ("Pentatonica maggiore", "Major Pentatonic"),
    ("Pentatonica minore", "Minor Pentatonic"),
    ("Blues", "Blues"),
];

/// Progressioni di accordi (numeri romani: maiuscolo = maggiore, minuscolo = minore).
/// Ogni accordo dura una battuta.
pub const PROGRESSIONS: [&str; 14] = [
    "I – V – vi – IV",
    "vi – IV – I – V",
    "I – vi – IV – V",
    "I – IV – V – IV",
    "ii – V – I – I",
    "I – IV – vi – V",
    "IV – I – V – vi",
    "I – V – vi – iii – IV – I – IV – V",
    "vi – V – IV – V",
    "I – bVII – IV – I",
    "i – VI – III – VII",
    "i – iv – v – i",
    "i – VII – VI – VII",
    "I – I – I – I – IV – IV – I – I – V – IV – I – V",
];

/// Accordo da un numero romano nella tonalità indicata ("bVII", "vi", "V7", "ii°").
pub fn roman_to_chord(roman: &str, key: KeyChange) -> Option<String> {
    let r = roman.trim();
    let (flat, r) = if let Some(x) = r.strip_prefix('b') { (true, x) } else { (false, r) };
    let numerals = ["vii", "iii", "vi", "iv", "ii", "v", "i"];
    let lower = r.to_lowercase();
    let deg_name = numerals.iter().find(|n| lower.starts_with(**n))?;
    let degree = match *deg_name {
        "i" => 0,
        "ii" => 1,
        "iii" => 2,
        "iv" => 3,
        "v" => 4,
        "vi" => 5,
        _ => 6,
    };
    let rest = &r[deg_name.len()..];
    let minor = r.chars().next()?.is_lowercase();
    let dim = rest.contains('°');
    // Gradi della scala maggiore o minore naturale della tonalità.
    let scale: [u8; 7] = if key.minor { [0, 2, 3, 5, 7, 8, 10] } else { [0, 2, 4, 5, 7, 9, 11] };
    let root = (key.root as i32 + scale[degree] as i32 - if flat { 1 } else { 0 }).rem_euclid(12) as u8;
    let mut name = NOTE_NAMES[root as usize].to_string();
    if dim {
        name.push_str("dim");
    } else if minor {
        name.push('m');
    }
    name.push_str(&rest.replace('°', ""));
    Some(name)
}

/// Note (classi di altezza) di un accordo, dal nome.
pub fn chord_pitch_classes(name: &str) -> Vec<u8> {
    parse_chord_spec(name).map(|s| s.notes(60).into_iter().map(|n| n % 12).collect()).unwrap_or_default()
}

impl Project {
    /// Estensione di un gruppo di accordi: (inizio, fine).
    pub fn chord_group_span(&self, group: u64) -> Option<(u64, u64)> {
        let v: Vec<&ChordMark> = self.chords.iter().filter(|c| c.group == group && group != 0).collect();
        let a = v.iter().map(|c| c.tick).min()?;
        let b = v.iter().map(|c| c.tick + c.length).max()?;
        Some((a, b))
    }

    /// Raggruppa gli accordi indicati (dal primo all'ultimo). Restituisce l'id del gruppo.
    pub fn group_chords(&mut self, ids: &[u64]) -> Option<u64> {
        let sel: Vec<&ChordMark> = self.chords.iter().filter(|c| ids.contains(&c.id)).collect();
        let a = sel.iter().map(|c| c.tick).min()?;
        let b = sel.iter().map(|c| c.tick + c.length).max()?;
        let gid = self.alloc_id();
        for c in self.chords.iter_mut().filter(|c| c.tick >= a && c.tick < b) {
            c.group = gid;
        }
        Some(gid)
    }

    pub fn ungroup_chords(&mut self, group: u64) {
        for c in self.chords.iter_mut().filter(|c| c.group == group) {
            c.group = 0;
        }
        self.chord_loops.retain(|l| l.0 != group);
    }

    /// Loop on/off di un accordo singolo o di un gruppo: si ripete fino all'accordo successivo.
    pub fn toggle_chord_loop(&mut self, chord: u64) {
        let Some(c) = self.chords.iter().find(|c| c.id == chord).cloned() else { return };
        if c.group != 0 {
            if self.chord_loops.iter().any(|l| l.0 == c.group) {
                self.chord_loops.retain(|l| l.0 != c.group);
            } else {
                self.chord_loops.push((c.group, u64::MAX));
            }
        } else if let Some(m) = self.chords.iter_mut().find(|x| x.id == chord) {
            m.loop_len = if m.loop_len == 0 { u64::MAX } else { 0 };
        }
    }

    /// Accordi come suonano, con le ripetizioni dei loop: (tick, durata, nome, ripetizione).
    pub fn chords_expanded(&self) -> Vec<(u64, u64, String, bool)> {
        let mut base: Vec<ChordMark> = self.chords.clone();
        base.sort_by_key(|c| c.tick);
        let mut out: Vec<(u64, u64, String, bool)> = base.iter().map(|c| (c.tick, c.length, c.name.clone(), false)).collect();
        let song_end = self.song_end.max(base.iter().map(|c| c.tick + c.length).max().unwrap_or(0));
        // Unità in loop: (inizio, fine, accordi relativi, durata del loop).
        let mut units: Vec<(u64, u64, Vec<(u64, u64, String)>, u64)> = Vec::new();
        for c in base.iter().filter(|c| c.group == 0 && c.loop_len > 0) {
            units.push((c.tick, c.tick + c.length, vec![(0, c.length, c.name.clone())], c.loop_len));
        }
        for &(g, l) in &self.chord_loops {
            if let Some((a, b)) = self.chord_group_span(g) {
                let v = base.iter().filter(|c| c.group == g).map(|c| (c.tick - a, c.length, c.name.clone())).collect();
                units.push((a, b, v, l));
            }
        }
        for (a, b, v, l) in units {
            let next = base.iter().map(|c| c.tick).filter(|&t| t >= b).min().unwrap_or(song_end);
            let stop = if l == u64::MAX { next } else { (a + l).min(next) };
            let len = b - a;
            let mut s = b;
            while s < stop && len > 0 && out.len() < 100_000 {
                for (rel, ln, n) in &v {
                    let t = s + rel;
                    if t >= stop {
                        break;
                    }
                    out.push((t, (*ln).min(stop - t), n.clone(), true));
                }
                s += len;
            }
        }
        out.sort_by_key(|c| c.0);
        out
    }

    /// Traspone gli accordi indicati di `semis` semitoni (fondamentale e basso).
    pub fn transpose_chords(&mut self, ids: &[u64], semis: i32) {
        for c in self.chords.iter_mut().filter(|c| ids.contains(&c.id)) {
            if let Some(mut s) = parse_chord_spec(&c.name) {
                s.root = (s.root as i32 + semis).rem_euclid(12) as u8;
                s.bass = s.bass.map(|b| (b as i32 + semis).rem_euclid(12) as u8);
                c.name = s.name();
            }
        }
    }

    /// Ritmo degli accordi di un gruppo: `factor` 2 = dimezza (ogni accordo dura il doppio),
    /// 0,5 = raddoppia.
    pub fn scale_chord_rhythm(&mut self, group: u64, factor: f64) {
        let Some((a, b)) = self.chord_group_span(group) else { return };
        let old_len = b - a;
        let ids: Vec<u64> = self.chords.iter().filter(|c| c.group == group).map(|c| c.id).collect();
        for c in self.chords.iter_mut().filter(|c| c.group == group) {
            c.tick = a + ((c.tick - a) as f64 * factor).round() as u64;
            c.length = ((c.length as f64 * factor).round() as u64).max(1);
        }
        if factor > 1.0 {
            // Il gruppo si allunga e sovrascrive ciò che segue.
            let new_end = a + (old_len as f64 * factor) as u64;
            self.chords.retain(|c| ids.contains(&c.id) || c.tick < b || c.tick >= new_end);
        }
        self.chords.sort_by_key(|c| c.tick);
    }

    /// Sostituisce gli accordi da `at` con una progressione (una battuta per accordo) adattata
    /// alla tonalità in quel punto; gli accordi formano un gruppo. Restituisce il gruppo.
    pub fn apply_progression(&mut self, at: u64, progression: &str) -> u64 {
        let key = self.key_at(at);
        let names: Vec<String> = progression.split('–').filter_map(|r| roman_to_chord(r, key)).collect();
        let mut t = at;
        let mut spans = Vec::new();
        for n in &names {
            let len = self.bar_at(t).len;
            spans.push((t, len, n.clone()));
            t += len;
        }
        self.chords.retain(|c| c.tick + c.length <= at || c.tick >= t);
        // Un accordo che inizia prima e prosegue dentro la progressione si accorcia.
        for c in self.chords.iter_mut().filter(|c| c.tick < at && c.tick + c.length > at) {
            c.length = at - c.tick;
        }
        let gid = self.alloc_id();
        for (tick, len, name) in spans {
            let id = self.alloc_id();
            let mut c = ChordMark::new(id, tick, &name, len);
            c.group = gid;
            self.chords.push(c);
        }
        self.chords.sort_by_key(|c| c.tick);
        gid
    }

    /// Analizza la tonalità degli accordi indicati e la scrive come armatura (all'inizio del
    /// primo accordo, o come armatura iniziale se prima non ce ne sono). Restituisce la tonalità.
    pub fn analyze_chord_key(&mut self, ids: &[u64]) -> Option<KeyChange> {
        let sel: Vec<ChordMark> = self.chords.iter().filter(|c| ids.contains(&c.id)).cloned().collect();
        let first = sel.iter().map(|c| c.tick).min()?;
        let last = sel.iter().map(|c| c.tick).max()?;
        let mut w = [0.0f64; 12];
        for c in &sel {
            let pcs = chord_pitch_classes(&c.name);
            for (k, p) in pcs.iter().enumerate() {
                // La fondamentale pesa di più.
                w[*p as usize] += c.length as f64 * if k == 0 { 2.0 } else { 1.0 };
            }
        }
        let key = best_key(&w)?;
        let has_before = self.key_changes.iter().any(|k| k.tick > 0 && k.tick <= last);
        let tick = if has_before { first } else { 0 };
        self.key_changes.retain(|k| k.tick != tick);
        self.key_changes.push(KeyChange { tick, ..key });
        self.key_changes.sort_by_key(|k| k.tick);
        Some(KeyChange { tick, ..key })
    }
}

/// Tonalità più probabile da un profilo di classi di altezza (profili di Krumhansl-Kessler).
pub fn best_key(w: &[f64; 12]) -> Option<KeyChange> {
    const MAJ: [f64; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
    const MIN: [f64; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];
    if w.iter().sum::<f64>() <= 0.0 {
        return None;
    }
    let corr = |prof: &[f64; 12], root: usize| -> f64 {
        let mx = w.iter().sum::<f64>() / 12.0;
        let mp = prof.iter().sum::<f64>() / 12.0;
        let (mut num, mut dx, mut dy) = (0.0, 0.0, 0.0);
        for i in 0..12 {
            let x = w[(i + root) % 12] - mx;
            let y = prof[i] - mp;
            num += x * y;
            dx += x * x;
            dy += y * y;
        }
        num / (dx * dy).sqrt().max(1e-9)
    };
    let mut best = (f64::MIN, 0u8, false);
    for root in 0..12 {
        for (minor, prof) in [(false, &MAJ), (true, &MIN)] {
            let c = corr(prof, root);
            if c > best.0 {
                best = (c, root as u8, minor);
            }
        }
    }
    Some(KeyChange { tick: 0, root: best.1, minor: best.2 })
}

/// Cromagramma (energia per classe di altezza) di una porzione di audio, con l'algoritmo di
/// Goertzel sulle note da Do1 a Si5.
pub fn chroma(data: &AudioData, from: usize, to: usize) -> [f32; 12] {
    let mut out = [0.0f32; 12];
    let to = to.min(data.frames());
    if to <= from + 64 {
        return out;
    }
    let sr = data.sample_rate as f32;
    // Al massimo ~2 s analizzati, mixati a mono e sottocampionati per le note basse.
    let step = ((to - from) / (sr as usize * 2)).max(1);
    let mono: Vec<f32> = (from..to).step_by(step).map(|i| data.channels.iter().map(|c| c[i]).sum::<f32>() / data.channels.len().max(1) as f32).collect();
    let esr = sr / step as f32;
    for midi in 24u8..84 {
        let f = 440.0 * 2f32.powf((midi as f32 - 69.0) / 12.0);
        if f >= esr / 2.2 {
            break;
        }
        let k = 2.0 * (std::f32::consts::TAU * f / esr).cos();
        let (mut s1, mut s2) = (0.0f32, 0.0f32);
        for x in &mono {
            let s0 = x + k * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        let p = s1 * s1 + s2 * s2 - k * s1 * s2;
        out[(midi % 12) as usize] += p.max(0.0).sqrt();
    }
    out
}

/// Accordo da un cromagramma (come il riconoscimento dalle note MIDI).
pub fn chord_from_chroma(c: &[f32; 12]) -> Option<String> {
    let max = c.iter().cloned().fold(0.0f32, f32::max);
    if max <= 1e-6 {
        return None;
    }
    // Le classi deboli (sotto il 35% del massimo) non contano.
    let notes: Vec<(u8, u64)> = c.iter().enumerate().filter(|(_, v)| **v >= max * 0.35).map(|(k, v)| (48 + k as u8, (v / max * 100.0) as u64)).collect();
    crate::model::detect_chord(&notes)
}

/// Nome dell'accordo con la scala scelta (per i suggerimenti).
pub fn scale_label(i: u8) -> &'static str {
    let s = CHORD_SCALES.get(i as usize).copied().unwrap_or(CHORD_SCALES[0]);
    crate::lang::tx(s.0, s.1)
}

#[allow(dead_code)]
fn _spec(_: &ChordSpec) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PPQ;

    #[test]
    fn roman_numerals() {
        let d = KeyChange { tick: 0, root: 2, minor: false };
        assert_eq!(roman_to_chord("vi", d).unwrap(), "Bm");
        assert_eq!(roman_to_chord("V", d).unwrap(), "A");
        assert_eq!(roman_to_chord("bVII", d).unwrap(), "C");
        let am = KeyChange { tick: 0, root: 9, minor: true };
        assert_eq!(roman_to_chord("VI", am).unwrap(), "F");
        assert_eq!(roman_to_chord("iv", am).unwrap(), "Dm");
    }

    #[test]
    fn progression_group_loop_rhythm() {
        let mut p = Project::default();
        let bar = p.ticks_per_bar();
        let g = p.apply_progression(0, PROGRESSIONS[0]);
        let names: Vec<String> = p.chords.iter().map(|c| c.name.clone()).collect();
        assert_eq!(names, vec!["C", "G", "Am", "F"]);
        assert_eq!(p.chord_group_span(g), Some((0, bar * 4)));
        p.song_end = bar * 12;
        let first = p.chords[0].id;
        p.toggle_chord_loop(first);
        let ex = p.chords_expanded();
        assert_eq!(ex.len(), 12, "il gruppo si ripete fino alla fine del brano");
        assert!(ex[4].3 && ex[4].2 == "C");
        p.scale_chord_rhythm(g, 2.0);
        assert_eq!(p.chord_group_span(g), Some((0, bar * 8)));
        p.transpose_chords(&[first], 2);
        assert_eq!(p.chords[0].name, "D");
        let _ = PPQ;
    }

    #[test]
    fn key_analysis() {
        let mut p = Project::default();
        p.apply_progression(0, "vi – IV – I – V");
        // Ricollocato in La minore? I gradi in Do maggiore: Am F C G → Do maggiore.
        let ids: Vec<u64> = p.chords.iter().map(|c| c.id).collect();
        let k = p.analyze_chord_key(&ids).unwrap();
        assert!(k.root == 0 && !k.minor || k.root == 9 && k.minor, "{:?}", k);
        p.chords.clear();
        for (i, n) in ["Em", "Am", "B7", "Em"].iter().enumerate() {
            let id = p.alloc_id();
            p.chords.push(ChordMark::new(id, i as u64 * 3840, n, 3840));
        }
        let ids: Vec<u64> = p.chords.iter().map(|c| c.id).collect();
        let k = p.analyze_chord_key(&ids).unwrap();
        assert_eq!((k.root, k.minor), (4, true));
    }

    #[test]
    fn chroma_detects_triad() {
        let sr = 22050;
        let n = sr as usize;
        let mut ch = vec![0.0f32; n];
        for f in [261.63f32, 329.63, 392.0, 130.81] {
            for (i, s) in ch.iter_mut().enumerate() {
                *s += (std::f32::consts::TAU * f * i as f32 / sr as f32).sin() * 0.2;
            }
        }
        let data = AudioData { sample_rate: sr, channels: vec![ch] };
        let c = chroma(&data, 0, n);
        assert_eq!(chord_from_chroma(&c).as_deref(), Some("C"));
    }
}
