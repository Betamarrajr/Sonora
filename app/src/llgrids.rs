//! Griglie Live Loop (Scegli un progetto, B-075): modelli di griglia già pronti, con tracce,
//! scene e celle. I contenuti sono generati da Sonora (nomi e pattern inventati).

use crate::app::SonoraApp;
use engine::lang::tx;
use engine::{CellType, Instrument, InstrumentKind, LiveCell, LiveScene, Note, PPQ, Region, Waveform};

/// Modello di griglia: nome del riquadro, pacchetto, ritmo, armatura (fondamentale, minore).
pub struct GridTemplate {
    pub name: &'static str,
    pub pack_it: &'static str,
    pub pack_en: &'static str,
    pub bpm: f64,
    pub root: u8,
    pub minor: bool,
    pub scenes: &'static [&'static str],
    pub tracks: &'static [TrackDef],
}

impl GridTemplate {
    pub fn pack(&self) -> &'static str {
        tx(self.pack_it, self.pack_en)
    }
}

/// Traccia del modello: nome, colore, strumento e uso delle celle per scena (0 = vuota).
pub struct TrackDef {
    pub name: &'static str,
    pub color: [u8; 3],
    pub kind: Part,
    pub cells: &'static [u8],
}

#[derive(Clone, Copy, PartialEq)]
pub enum Part {
    Beat,
    Hats,
    Bass,
    Stab,
    Pad,
    Arp,
    Lead,
    Keys,
    Riser,
    Impact,
}

const DNB_SCENES: &[&str] = &["Intro 1", "Intro 2", "Buildup 1", "Drop 1", "Drop 2", "Buildup 2", "Drop 3", "Drop 4", "Vamp", "Outro"];
const FUNK_SCENES: &[&str] = &["Intro", "Strofa 1", "Strofa 2", "Ritornello 1", "Bridge", "Ritornello 2", "Assolo", "Finale"];

pub const TEMPLATES: &[GridTemplate] = &[
    GridTemplate {
        name: "Neon Rush",
        pack_it: "Pacchetto Neon Drum & Bass",
        pack_en: "Neon Drum & Bass Pack",
        bpm: 175.0,
        root: 5,
        minor: true,
        scenes: DNB_SCENES,
        tracks: &[
            TrackDef { name: "Neon Beats", color: [0xd8, 0xa4, 0x1c], kind: Part::Beat, cells: &[0, 0, 1, 2, 3, 4, 5, 6, 7, 0] },
            TrackDef { name: "Toppers", color: [0xc8, 0xc8, 0x1e], kind: Part::Hats, cells: &[1, 1, 1, 2, 2, 1, 2, 2, 2, 0] },
            TrackDef { name: "Basses", color: [0x84, 0xc0, 0x1c], kind: Part::Bass, cells: &[0, 0, 0, 1, 1, 2, 3, 3, 4, 0] },
            TrackDef { name: "Vox Chops", color: [0x22, 0xc0, 0x5c], kind: Part::Stab, cells: &[1, 1, 1, 0, 2, 0, 0, 1, 0, 1] },
            TrackDef { name: "Leads", color: [0x1c, 0xc0, 0xa0], kind: Part::Lead, cells: &[1, 1, 2, 2, 3, 4, 4, 0, 5, 0] },
            TrackDef { name: "Arps", color: [0x1e, 0x8c, 0xb4], kind: Part::Arp, cells: &[0, 1, 2, 1, 3, 1, 2, 1, 2, 2] },
            TrackDef { name: "Full Synth", color: [0x3c, 0x5c, 0xc8], kind: Part::Pad, cells: &[1, 2, 3, 0, 4, 5, 6, 0, 0, 0] },
            TrackDef { name: "Pianos", color: [0x48, 0x3c, 0xc0], kind: Part::Keys, cells: &[1, 1, 2, 0, 0, 0, 0, 0, 0, 1] },
            TrackDef { name: "FX 1", color: [0x78, 0x3c, 0xc4], kind: Part::Riser, cells: &[0, 1, 2, 1, 1, 1, 1, 2, 1, 0] },
            TrackDef { name: "FX 2", color: [0xa0, 0x28, 0xc0], kind: Part::Riser, cells: &[1, 0, 2, 3, 3, 2, 0, 0, 0, 0] },
            TrackDef { name: "FX 3", color: [0xc0, 0x28, 0xa0], kind: Part::Impact, cells: &[0, 0, 1, 2, 2, 0, 2, 2, 0, 0] },
        ],
    },
    GridTemplate {
        name: "Velvet Groove",
        pack_it: "Pacchetto Velvet Funk",
        pack_en: "Velvet Funk Pack",
        bpm: 104.0,
        root: 4,
        minor: true,
        scenes: FUNK_SCENES,
        tracks: &[
            TrackDef { name: "Groove Kit", color: [0xd8, 0x80, 0x1c], kind: Part::Beat, cells: &[1, 2, 2, 3, 1, 3, 4, 2] },
            TrackDef { name: "Shaker", color: [0xc8, 0xc8, 0x1e], kind: Part::Hats, cells: &[0, 1, 1, 2, 0, 2, 2, 1] },
            TrackDef { name: "Slap Bass", color: [0x84, 0xc0, 0x1c], kind: Part::Bass, cells: &[0, 1, 2, 3, 4, 3, 3, 1] },
            TrackDef { name: "Clav", color: [0x1c, 0xc0, 0xa0], kind: Part::Stab, cells: &[1, 1, 2, 2, 0, 2, 1, 1] },
            TrackDef { name: "Rhodes", color: [0x1e, 0x8c, 0xb4], kind: Part::Keys, cells: &[1, 0, 1, 2, 3, 2, 0, 1] },
            TrackDef { name: "Strings", color: [0x48, 0x3c, 0xc0], kind: Part::Pad, cells: &[0, 0, 1, 2, 3, 2, 0, 0] },
            TrackDef { name: "Lead Synth", color: [0xa0, 0x28, 0xc0], kind: Part::Lead, cells: &[0, 0, 0, 1, 0, 2, 3, 0] },
        ],
    },
];

/// Scala (minore naturale o maggiore) a partire dalla fondamentale, in semitoni.
fn scale(minor: bool) -> [u8; 7] {
    if minor { [0, 2, 3, 5, 7, 8, 10] } else { [0, 2, 4, 5, 7, 9, 11] }
}

/// Generatore pseudo-casuale deterministico (stessi pattern a ogni apertura).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn pick(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
}

fn note(pitch: u8, start: u64, length: u64, velocity: u8) -> Note {
    Note { pitch, start, length: length.max(1), velocity, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }
}

/// Contenuto MIDI di una cella: `var` sceglie la variante (1, 2, 3…), lunghezza in battute.
pub fn pattern(part: Part, var: u8, root: u8, minor: bool, bar: u64) -> (Vec<Note>, u64) {
    let sc = scale(minor);
    let deg = |d: i32, oct: i32| -> u8 {
        let i = d.rem_euclid(7) as usize;
        let o = oct + d.div_euclid(7);
        (12 * o + root as i32 + sc[i] as i32).clamp(0, 127) as u8
    };
    let mut r = Rng(0x9E37_79B9_7F4A_7C15 ^ ((part as u64) << 8) ^ var as u64);
    let s16 = PPQ / 4;
    let mut v = Vec::new();
    let bars = match part {
        Part::Pad | Part::Riser | Part::Keys => 4,
        Part::Impact => 2,
        _ => 2,
    };
    for b in 0..bars {
        let o = b * bar;
        match part {
            Part::Beat => {
                // Breakbeat: cassa 1 e 2.3, rullante su 2 e 4, varianti con ghost note.
                for (k, p) in [(0u64, 36u8), (10, 36), (4, 38), (12, 38)] {
                    v.push(note(p, o + k * s16, s16, if p == 38 { 110 } else { 120 }));
                }
                if var > 1 {
                    for _ in 0..var {
                        let k = r.pick(16);
                        v.push(note(38, o + k * s16, s16, 50));
                    }
                }
                if var % 2 == 1 {
                    v.push(note(36, o + 7 * s16, s16, 100));
                }
            }
            Part::Hats => {
                for k in 0..8 {
                    v.push(note(42, o + k * 2 * s16, s16, if k % 2 == 0 { 90 } else { 60 }));
                }
                if var > 1 {
                    v.push(note(46, o + 14 * s16, 2 * s16, 80));
                }
            }
            Part::Bass => {
                let steps = [0, 0, 3, 5, 0, 4, 2, 0];
                for k in 0..4 {
                    let d = steps[((k + var as u64 * 3 + b) % 8) as usize];
                    v.push(note(deg(d, 2), o + k * 4 * s16, 3 * s16, 110));
                }
            }
            Part::Stab => {
                for k in [2u64, 6, 11] {
                    let d = (r.pick(5)) as i32;
                    for (i, x) in [0, 2, 4].iter().enumerate() {
                        v.push(note(deg(d + x, 4), o + (k + var as u64 % 2) * s16, s16, 95 - i as u8 * 5));
                    }
                }
            }
            Part::Pad => {
                let d = [0, 5, 3, 4][((b + var as u64) % 4) as usize];
                for x in [0, 2, 4] {
                    v.push(note(deg(d + x, 3), o, bar, 80));
                }
            }
            Part::Arp => {
                let ch = [0, 2, 4, 7, 4, 2];
                for k in 0..16 {
                    let d = ch[((k + var as u64) % 6) as usize] + ((b as i32 + var as i32) % 3);
                    v.push(note(deg(d, 5), o + k * s16, s16, 85 + (k % 4 == 0) as u8 * 20));
                }
            }
            Part::Lead => {
                let mut t = 0;
                while t < 16 {
                    let len = [2u64, 2, 4, 1, 3][r.pick(5) as usize];
                    if r.pick(4) != 0 {
                        v.push(note(deg(r.pick(7) as i32 + var as i32, 5), o + t * s16, len * s16, 100));
                    }
                    t += len;
                }
            }
            Part::Keys => {
                let d = [0, 3, 5, 4][((b + var as u64) % 4) as usize];
                for k in [0u64, 6, 8, 14] {
                    for x in [0, 2, 4, 6] {
                        v.push(note(deg(d + x, 4), o + k * s16, 2 * s16, 75));
                    }
                }
            }
            Part::Riser => {
                // Salita cromatica che riempie la cella.
                for k in 0..4 {
                    v.push(note((48 + var as u64 * 2 + b * 4 + k) as u8, o + k * PPQ, PPQ, 70 + (b * 10 + k * 3) as u8));
                }
            }
            Part::Impact => {
                if b == 0 {
                    v.push(note(deg(0, 2), o, bar, 127));
                    v.push(note(deg(0, 3), o, bar, 110));
                }
            }
        }
    }
    v.sort_by_key(|n| (n.start, n.pitch));
    (v, bars * bar)
}

/// Strumento della traccia per la parte.
fn instrument(part: Part) -> Instrument {
    match part {
        Part::Beat | Part::Hats => Instrument::Drums(Default::default()),
        _ => {
            let mut s = engine::SynthParams::default();
            let (w, a, d, su, re, cut) = match part {
                Part::Bass => (Waveform::Saw, 0.003, 0.2, 0.7, 0.08, 900.0),
                Part::Stab => (Waveform::Square, 0.002, 0.15, 0.0, 0.1, 2400.0),
                Part::Pad => (Waveform::Saw, 0.6, 0.5, 0.8, 1.2, 1800.0),
                Part::Arp => (Waveform::Square, 0.002, 0.12, 0.3, 0.1, 3000.0),
                Part::Lead => (Waveform::Saw, 0.01, 0.3, 0.6, 0.2, 4000.0),
                Part::Keys => (Waveform::Triangle, 0.005, 0.6, 0.3, 0.4, 2600.0),
                Part::Riser => (Waveform::Sine, 0.3, 0.2, 0.9, 0.6, 5000.0),
                _ => (Waveform::Sine, 0.001, 0.8, 0.0, 0.6, 1200.0),
            };
            s.waveform = w;
            s.attack = a;
            s.decay = d;
            s.sustain = su;
            s.release = re;
            s.cutoff = cut;
            Instrument::Synth(s)
        }
    }
}

/// Riempie il progetto (già creato vuoto con ritmo e armatura del modello) con la griglia.
pub fn build(app: &mut SonoraApp, idx: usize) {
    let Some(t) = TEMPLATES.get(idx) else { return };
    let bar = app.project.ticks_per_bar();
    app.project.live_grid.scenes = t.scenes.iter().map(|s| LiveScene::new(*s)).collect();
    app.project.live_grid.quantize = 0; // 1 misura
    for td in t.tracks {
        let kind = if matches!(td.kind, Part::Beat | Part::Hats) { InstrumentKind::Drums } else { InstrumentKind::Synth };
        let id = app.project.add_track(kind);
        if let Some(tr) = app.project.track_mut(id) {
            tr.name = td.name.to_string();
            tr.color = td.color;
            tr.instrument = instrument(td.kind);
            tr.volume_db = -6.0;
        }
        for (s, &var) in td.cells.iter().enumerate() {
            if var == 0 || s >= t.scenes.len() {
                continue;
            }
            let (notes, len) = pattern(td.kind, var, t.root, t.minor, bar);
            let rid = app.project.alloc_id();
            let r = Region::new(rid, format!("{} {:02}", td.name, var), 0, len, notes);
            let cell = LiveCell { cell_type: CellType::Midi, region_id: None, queued: false, playing: false, recording: false, content: Some(Box::new(r)), opts: Default::default(), takes: Vec::new() };
            app.project.live_grid.scenes[s].cells.insert(id, cell);
        }
    }
    app.ll_cell_w = crate::liveloops::DEFAULT_CELL_W;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modelli_coerenti() {
        for t in TEMPLATES {
            for td in t.tracks {
                assert_eq!(td.cells.len(), t.scenes.len(), "{} {}", t.name, td.name);
            }
        }
        let (n, len) = pattern(Part::Bass, 1, 5, true, PPQ * 4);
        assert!(!n.is_empty() && len == PPQ * 8);
        // Basso in Fa minore: tutte le note nella scala.
        let sc = scale(true);
        assert!(n.iter().all(|x| sc.contains(&(((x.pitch as i32 - 5).rem_euclid(12)) as u8))));
    }
}
