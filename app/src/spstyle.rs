//! Session Player: impostazioni legate allo stile (manuale di Logic pp. 410–433) applicate alle
//! note generate da `spgen` e generazione degli eventi di controllo (LFO, slide in pitch bend,
//! ducking del Pump Bass, inviluppo del Pad modulato, accenti in CC, pedale).
//! Tutto è deterministico: stessi parametri e stesso seed danno lo stesso risultato.

use engine::model::{ChordSpec, CtrlEvent, CtrlKind, SessionPlayerKind as K, SessionPlayerParams};
use engine::Note;
use rand::Rng;

type Chords = [(u64, ChordSpec)];

/// Motivi 1–8 di Bass e Keyboard Player: 16 sedicesimi, 2 = accento principale (puntino chiaro),
/// 1 = accento probabile con complessità più alta (puntino scuro), 0 = nessuno (manuale p. 411).
/// Motivi originali di Sonora.
pub const PATTERNS: [[u8; 16]; 8] = [
    [2, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0],
    [2, 0, 1, 0, 2, 0, 1, 0, 2, 0, 1, 0, 2, 0, 1, 0],
    [2, 0, 0, 1, 0, 0, 2, 0, 0, 1, 0, 0, 2, 0, 1, 0],
    [2, 0, 0, 0, 0, 0, 1, 0, 2, 0, 1, 0, 0, 0, 1, 0],
    [2, 0, 1, 1, 0, 0, 2, 0, 0, 1, 2, 0, 0, 1, 0, 1],
    [0, 0, 2, 0, 0, 0, 2, 0, 0, 0, 2, 0, 0, 0, 2, 1],
    [2, 1, 0, 2, 0, 1, 2, 0, 1, 0, 2, 1, 0, 2, 0, 1],
    [2, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 2, 0, 1, 0],
];

/// Motivo scelto (1–8) per Bass e Keyboard.
pub fn pattern(sp: &SessionPlayerParams) -> [u8; 16] {
    PATTERNS[(sp.d.kick_pattern.clamp(1, 8) - 1) as usize]
}

/// Gruppo dello stile (0 = Synth per basso e tastiere).
fn group(sp: &SessionPlayerParams) -> u8 {
    crate::sessionplayer::style_of(sp.kind, &sp.style).map(|s| s.group).unwrap_or(1)
}

pub fn is_synth(sp: &SessionPlayerParams) -> bool {
    sp.kind != K::Drummer && group(sp) == 0
}

fn st(sp: &SessionPlayerParams, en: &str) -> bool {
    sp.style == en
}

/// Il motivo predefinito decide il ritmo (Bass tranne il contrabbasso camminante; Keyboard: Accordi
/// di blocco e Accordi ritmici). Gli altri stili hanno un ritmo proprio.
pub fn uses_pattern(sp: &SessionPlayerParams) -> bool {
    match sp.kind {
        K::Drummer => false,
        K::BassPlayer => !st(sp, "Roots Upright"),
        K::KeyboardPlayer => st(sp, "Block Chords") || st(sp, "Rhythmic Chords"),
    }
}

/// Attacchi di una battuta dal motivo: (step, accento principale). Gli accenti probabili entrano
/// con probabilità crescente con la complessità.
pub fn onsets(sp: &SessionPlayerParams, rng: &mut impl Rng) -> Vec<(u64, bool)> {
    let p = pattern(sp);
    let mut v = Vec::new();
    for (k, &a) in p.iter().enumerate() {
        if a == 2 || (a == 1 && rng.gen_range(0.0..1.0) < sp.complexity * 0.95) {
            v.push((k as u64, a == 2));
        }
    }
    // Accordi di blocco con «Ottavi costanti» (finestra dei motivi): ogni ottavo.
    if sp.kind == K::KeyboardPlayer && st(sp, "Block Chords") && sp.d.x.steady_8ths {
        for k in (0..16u64).step_by(2) {
            if !v.iter().any(|o| o.0 == k) {
                v.push((k, false));
            }
        }
        v.sort_unstable();
    }
    v
}

/// Nuovo ritmo dalle righe di attacchi: le altezze sono quelle generate in quel punto.
pub fn rerhythm(notes: &mut Vec<Note>, bars: u64, tpb: u64, ons_of_bar: &mut dyn FnMut(u64) -> Vec<u64>) {
    let generated = std::mem::take(notes);
    for bar in 0..bars {
        let ons = ons_of_bar(bar);
        for (i, &on) in ons.iter().enumerate() {
            let next = ons.get(i + 1).copied().unwrap_or((bar + 1) * tpb);
            let src = generated.iter().filter(|n| n.start <= on).map(|n| n.start).max().or_else(|| generated.first().map(|n| n.start));
            for n in generated.iter().filter(|n| Some(n.start) == src) {
                notes.push(Note::new(n.pitch, on, (next - on).max(1), n.velocity));
            }
        }
    }
}

fn chord_at(chords: &Chords, abs: u64) -> Option<&ChordSpec> {
    chords.iter().take_while(|(t, _)| *t <= abs).last().map(|(_, c)| c)
}

fn root_pc(chords: &Chords, abs: u64) -> u8 {
    chord_at(chords, abs).map(|c| c.root % 12).unwrap_or(0)
}

/// Classi di altezza dell'accordo (fondamentale per prima).
fn chord_pcs(chords: &Chords, abs: u64) -> Vec<u8> {
    match chord_at(chords, abs) {
        Some(c) => {
            let mut c = c.clone();
            c.bass = None;
            c.notes(0).iter().map(|p| p % 12).collect()
        }
        None => vec![0, 4, 7],
    }
}

/// Altezza della classe `pc` più vicina a `near`.
fn nearest(pc: u8, near: i32) -> i32 {
    let base = near - near.rem_euclid(12) + pc as i32;
    [base - 12, base, base + 12].into_iter().min_by_key(|p| (p - near).abs()).unwrap()
}

/// Valore pseudo-casuale stabile 0…1 per una nota (stesse note, stesse scelte).
fn h01(a: u64, b: u64, seed: u64) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ seed.wrapping_mul(0x1656_67B1_9E37_79F9);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    (x >> 40) as f32 / (1u64 << 24) as f32
}

/// Coppie di note (indici nell'elenco ordinato) fra cui il basso fa uno slide.
pub fn slide_pairs(sp: &SessionPlayerParams, notes: &[Note]) -> Vec<(usize, usize)> {
    let amount = if is_synth(sp) { sp.d.x.sl_amount } else { sp.d.slides * 0.5 };
    let mut v = Vec::new();
    for i in 1..notes.len() {
        let (a, b) = (&notes[i - 1], &notes[i]);
        if b.pitch != a.pitch && b.start > a.start && (b.pitch as i32 - a.pitch as i32).abs() <= 12 && h01(b.start, b.pitch as u64, sp.seed) < amount {
            v.push((i - 1, i));
        }
    }
    v
}

/// Impostazioni dello stile sulle note generate (prima di sensazione, dinamica e umanizzazione).
pub fn style_pass(sp: &SessionPlayerParams, notes: &mut Vec<Note>, region_len: u64, tpb: u64, chords: &Chords, region_start: u64, rng: &mut impl Rng) {
    let ppq = engine::PPQ;
    let q = ppq / 4;
    let x = &sp.d.x;
    match sp.kind {
        K::Drummer => drummer_pass(sp, notes, region_len, tpb, rng),
        K::BassPlayer => {
            if is_synth(sp) {
                synth_bass(sp, notes, region_len, tpb, chords, region_start, rng);
            } else {
                // Disco slap: trilli (buzz) in trentaduesimi.
                if st(sp, "Disco Slap") && x.buzz_trills > 0.0 {
                    let mut extra = Vec::new();
                    for n in notes.iter().filter(|n| n.length >= ppq / 2) {
                        if rng.gen_range(0.0..1.0) < x.buzz_trills * 0.5 {
                            for k in 1..4u64 {
                                extra.push(Note::new(if k % 2 == 1 { n.pitch + 2 } else { n.pitch }, n.start + k * q / 2, q / 2, n.velocity.saturating_sub(15)));
                            }
                        }
                    }
                    notes.extend(extra);
                }
                // R&B moderno: l'ultimo ottavo del movimento arriva in ritardo (Laid Back).
                if st(sp, "Modern R&B") && x.laid_back > 0.0 {
                    for n in notes.iter_mut().filter(|n| n.start % ppq == ppq / 2) {
                        n.start += (x.laid_back * q as f32 * 0.6) as u64;
                    }
                }
                // Retro Rock e contrabbasso: blue note (terza minore che sale alla maggiore).
                if (st(sp, "Retro Rock") || st(sp, "Roots Upright")) && x.blue_notes > 0.0 {
                    let mut extra = Vec::new();
                    for i in 0..notes.len() {
                        let n = notes[i];
                        if n.start < q / 2 {
                            continue;
                        }
                        let r = root_pc(chords, region_start + n.start);
                        let major = chord_at(chords, region_start + n.start).is_none_or(|c| c.notes(0).iter().any(|p| (p + 12 - c.root % 12) % 12 == 4));
                        if (n.pitch % 12 + 12 - r) % 12 == 4 && rng.gen_range(0.0..1.0) < x.blue_notes {
                            extra.push(Note::new(n.pitch - 1, n.start - q / 2, q / 2, n.velocity.saturating_sub(10)));
                        } else if major && (n.pitch % 12 + 12 - r) % 12 == 0 && n.length >= q * 2 && rng.gen_range(0.0..1.0) < x.blue_notes * 0.5 {
                            // Figura blues sulla fondamentale: terza minore che sale alla maggiore.
                            let at = n.start + n.length / 2;
                            notes[i].length = n.length / 2;
                            extra.push(Note::new(n.pitch + 3, at, q / 2, n.velocity.saturating_sub(10)));
                            extra.push(Note::new(n.pitch + 4, at + q / 2, q, n.velocity.saturating_sub(5)));
                        }
                    }
                    notes.extend(extra);
                }
                // Contrabbasso: slap percussivi in levare sul 2 e sul 4.
                if st(sp, "Roots Upright") && x.slaps {
                    let beats = (tpb / ppq).max(1);
                    let mut t = 0;
                    while t < region_len {
                        for k in (1..beats).step_by(2) {
                            let at = t + k * ppq + ppq / 2;
                            if at < region_len {
                                let pc = root_pc(chords, region_start + at);
                                notes.push(Note::new(28 + (pc + 8) % 12, at, q / 3, 110));
                            }
                        }
                        t += tpb;
                    }
                }
            }
            bass_slides(sp, notes);
        }
        K::KeyboardPlayer => keyboard_pass(sp, notes, region_len, tpb, chords, region_start, rng),
    }
    notes.sort_by_key(|n| (n.start, n.pitch));
}

/// Slide del basso secondo la modalità: Studio Bass = appoggiatura con l'articolazione 1,
/// Pitch bend = solo eventi (in `generate_ctrl`), Sovrapposizione = note che si accavallano.
fn bass_slides(sp: &SessionPlayerParams, notes: &mut Vec<Note>) {
    notes.sort_by_key(|n| (n.start, n.pitch));
    let synth = is_synth(sp);
    let mode = sp.d.x.slide_mode_for(synth);
    let pairs = slide_pairs(sp, notes);
    let q = engine::PPQ / 4;
    match mode {
        1 => {
            let mut extra = Vec::new();
            for (_, b) in &pairs {
                let n = notes[*b];
                if n.start >= q / 2 {
                    let mut g = Note::new(n.pitch.saturating_sub(1), n.start - q / 2, q / 2, 70);
                    g.art = 1;
                    extra.push(g);
                }
            }
            notes.extend(extra);
        }
        2 => {
            for (a, b) in &pairs {
                let end = notes[*b].start + q / 2;
                notes[*a].length = end - notes[*a].start;
            }
        }
        _ => {
            // Pitch bend: con Legato alto la nota d'arrivo non viene riattaccata (manuale p. 423).
            let mut drop = Vec::new();
            for (a, b) in &pairs {
                if synth && h01(notes[*b].start, 7, sp.seed) < sp.d.x.sl_legato {
                    let end = notes[*b].start + notes[*b].length;
                    notes[*a].length = end - notes[*a].start;
                    drop.push(*b);
                }
            }
            let mut k = 0;
            notes.retain(|_| {
                let keep = !drop.contains(&k);
                k += 1;
                keep
            });
        }
    }
}

fn phrase_ticks(sp: &SessionPlayerParams, tpb: u64) -> u64 {
    match sp.d.x.phrase_len {
        0 => tpb / 2,
        2 => tpb * 2,
        3 => tpb * 4,
        _ => tpb,
    }
}

/// Synth Bass: XY pad, estensione, frase ripetuta con variazioni, ripetizioni e terzine (808),
/// note aggiunte e accenti (Sequenced), risposta agli accordi.
fn synth_bass(sp: &SessionPlayerParams, notes: &mut Vec<Note>, region_len: u64, tpb: u64, chords: &Chords, region_start: u64, rng: &mut impl Rng) {
    let x = &sp.d.x;
    let ppq = engine::PPQ;
    let q = ppq / 4;
    let (lo, hi) = (x.range.0.min(x.range.1), x.range.0.max(x.range.1).max(x.range.0.min(x.range.1) + 12));
    // Sequenced: note aggiunte (fondamentale in ottavi o sedicesimi nei vuoti).
    if st(sp, "Sequenced Bass") && x.add_notes > 0 {
        let step = if x.add_notes == 1 { ppq / 2 } else { q };
        let mut t = 0;
        let mut extra = Vec::new();
        while t < region_len {
            if !notes.iter().any(|n| n.start <= t && n.start + n.length > t) {
                let pc = chord_at(chords, region_start + t).map(|c| c.bass.unwrap_or(c.root) % 12).unwrap_or(0);
                extra.push(Note::new(28 + (pc + 8) % 12, t, step.min(region_len - t), 70));
            }
            t += step;
        }
        notes.extend(extra);
        notes.sort_by_key(|n| (n.start, n.pitch));
    }
    // XY pad: a destra più note oltre la fondamentale, in alto più salti d'ottava.
    for (i, n) in notes.iter_mut().enumerate() {
        let abs = region_start + n.start;
        let pcs = chord_pcs(chords, abs);
        if i % 2 == 1 && h01(n.start, 11, sp.seed) < x.xy.0 * 0.8 && pcs.len() > 1 {
            let pc = pcs[1 + (h01(n.start, 12, sp.seed) * (pcs.len() - 1) as f32) as usize % (pcs.len() - 1)];
            n.pitch = nearest(pc, n.pitch as i32 + 3).clamp(0, 127) as u8;
        }
        if h01(n.start, 13, sp.seed) < x.xy.1 * 0.7 {
            n.pitch = n.pitch.saturating_add(12);
        }
    }
    // Frase: la prima frase si ripete per tutta la regione, trasposta sugli accordi, con variazioni.
    let pl = if x.phrase_len == 4 { 0 } else { phrase_ticks(sp, tpb).max(q) };
    if pl > 0 && region_len > pl {
        let first: Vec<Note> = notes.iter().filter(|n| n.start < pl).copied().collect();
        let mut out = first.clone();
        let mut k = 1u64;
        while k * pl < region_len {
            let base = k * pl;
            let shift_at = |t: u64| root_pc(chords, region_start + t) as i32;
            for (j, n) in first.iter().enumerate() {
                let t = base + n.start;
                if t >= region_len {
                    continue;
                }
                let resp = if st(sp, "Sequenced Bass") { x.chord_response } else { 0 };
                let delta_at = match resp {
                    3 => shift_at(base) - shift_at(n.start),
                    _ => shift_at(t) - shift_at(n.start),
                };
                let delta = ((delta_at + 18).rem_euclid(12)) - 6;
                let shifted = match resp {
                    0 | 3 => delta,
                    1 => if n.pitch < first.iter().map(|f| f.pitch).min().unwrap_or(0) + 5 { delta } else { 0 },
                    2 => if j == 0 || chord_at(chords, region_start + t).is_some() && chords.iter().any(|(ct, _)| *ct == region_start + t) { delta } else { 0 },
                    _ => 0,
                };
                let mut m = Note::new((n.pitch as i32 + shifted).clamp(0, 127) as u8, t, n.length, n.velocity);
                // Variazioni della frase: ritmo, ottava, melodia.
                if h01(t, 21, sp.seed) < x.var_rhythm * 0.5 {
                    if h01(t, 22, sp.seed) < 0.5 {
                        continue;
                    }
                    m.start = (m.start + q).min(region_len - 1);
                }
                if h01(t, 23, sp.seed) < x.var_octave * 0.5 {
                    m.pitch = if m.pitch + 12 <= hi { m.pitch + 12 } else { m.pitch.saturating_sub(12) };
                }
                if h01(t, 24, sp.seed) < x.var_melody * 0.5 {
                    let pcs = chord_pcs(chords, region_start + t);
                    let pc = pcs[(h01(t, 25, sp.seed) * pcs.len() as f32) as usize % pcs.len()];
                    m.pitch = nearest(pc, m.pitch as i32).clamp(0, 127) as u8;
                }
                out.push(m);
            }
            k += 1;
        }
        *notes = out;
    }
    // 808: ripetizioni in sedicesimi e terzine.
    if st(sp, "808 Bass") {
        let mut extra = Vec::new();
        for n in notes.iter_mut() {
            if x.triplets > 0.0 && n.start % ppq == 0 && rng.gen_range(0.0..1.0) < x.triplets * 0.6 {
                let t3 = ppq / 3;
                n.length = t3;
                for k in 1..3 {
                    extra.push(Note::new(n.pitch, n.start + k * t3, t3, n.velocity.saturating_sub(8)));
                }
            } else if x.repeats > 0.0 && n.length >= q * 3 / 2 && rng.gen_range(0.0..1.0) < x.repeats * 0.7 {
                let reps = (n.length / q).clamp(2, 4);
                n.length = q;
                for k in 1..reps {
                    extra.push(Note::new(n.pitch, n.start + k * q, q, n.velocity.saturating_sub(12)));
                }
            }
        }
        notes.extend(extra);
    }
    // Sequenced: accenti del motivo su velocity e lunghezza.
    if st(sp, "Sequenced Bass") {
        let p = pattern(sp);
        for n in notes.iter_mut() {
            let step = ((n.start % tpb) * 16 / tpb.max(1)) as usize;
            let strong = n.start % (tpb / 16).max(1) == 0 && p[step.min(15)] == 2;
            let v = n.velocity as f32 + if strong { x.acc_velocity * 40.0 } else { -x.acc_velocity * 25.0 };
            n.velocity = v.clamp(1.0, 127.0) as u8;
            if strong {
                n.length = (n.length as f32 * (1.0 + x.acc_length)) as u64;
            } else {
                n.length = ((n.length as f32 * (1.0 - x.acc_length * 0.6)) as u64).max(q / 3);
            }
        }
    }
    // Estensione: ogni nota dentro [lo, hi] a ottave.
    for n in notes.iter_mut() {
        while n.pitch < lo {
            n.pitch += 12;
        }
        while n.pitch > hi && n.pitch >= 12 {
            n.pitch -= 12;
        }
    }
    notes.sort_by_key(|n| (n.start, n.pitch));
}

/// Drummer: tecnica a spazzola, suoni di piatti e tom, gamme dei pezzi elettronici.
fn drummer_pass(sp: &SessionPlayerParams, notes: &mut Vec<Note>, region_len: u64, tpb: u64, rng: &mut impl Rng) {
    let x = &sp.d.x;
    let d = &sp.d;
    let ppq = engine::PPQ;
    let q = ppq / 4;
    // Il motivo della prima riga suona sui pezzi scelti nella vista Principale: charleston,
    // piatto (suono dal menu Piatti) e tom (menu Tom).
    let is_pat = |p: u8| matches!(p, 42 | 44 | 46 | 51);
    let mut out = Vec::with_capacity(notes.len());
    for n in notes.drain(..) {
        if !is_pat(n.pitch) {
            out.push(n);
            continue;
        }
        if d.cymbals[0] {
            out.push(n);
        }
        if d.cymbals[1] {
            let bar_start = n.start % tpb == 0;
            let p = match x.cymbal_sound {
                1 => 49,
                3 => if bar_start { 49 } else { 51 },
                4 => 52,
                _ => 51,
            };
            out.push(Note { pitch: p, ..n });
        }
        if d.cymbals[2] {
            let beat = n.start / ppq;
            let set: &[u8] = match x.toms {
                1 => &[50, 48],
                2 => &[45, 43, 41],
                3 => &[50, 48, 45, 43],
                _ => &[48, 45],
            };
            out.push(Note { pitch: set[(beat as usize) % set.len()], ..n });
        }
    }
    *notes = out;
    // Tom degli stacchi secondo il menu Tom.
    if x.toms > 0 {
        for n in notes.iter_mut().filter(|n| matches!(n.pitch, 41 | 43 | 45 | 47 | 48 | 50)) {
            n.pitch = match (x.toms, n.pitch) {
                (1, 41 | 43 | 45) => 48,
                (2, 47 | 48 | 50) => 45,
                (_, p) => p,
            };
        }
    }
    // Spazzole (Pop Brush: Brush Taps; Roots Brush: Brush Sweep).
    if x.brush && (sp.style == "Pop Brush" || sp.style == "Roots Brush") {
        notes.retain(|n| !(n.pitch == 38 && n.velocity < 40));
        let beats = (tpb / ppq).max(1);
        let mut t = 0;
        while t < region_len {
            if sp.style == "Roots Brush" {
                // Sweep: strisciata lunga e leggera su ogni movimento.
                for k in 0..beats {
                    let at = t + k * ppq;
                    if at < region_len {
                        notes.push(Note::new(38, at, ppq, rng.gen_range(28..42)));
                    }
                }
            } else {
                // Taps: colpetti leggeri sui sedicesimi (non sui tempi deboli).
                let mut s = 0;
                while s < tpb {
                    if s % ppq != 0 && t + s < region_len {
                        notes.push(Note::new(38, t + s, q / 2, rng.gen_range(18..34)));
                    }
                    s += q;
                }
            }
            t += tpb;
        }
    }
    // Drummer elettronico: gamma di complessità di ogni pezzo e variazione della frase.
    if sp.drummer_type == engine::model::DrummerType::Electronic {
        let piece = |p: u8| match p {
            35 | 36 => Some(0),
            37..=40 => Some(1),
            42 | 44 | 46 => Some(2),
            39 | 54 | 56 | 70 | 75 | 76 => Some(3),
            _ => None,
        };
        let mut extra = Vec::new();
        notes.retain(|n| match piece(n.pitch) {
            Some(k) => n.start % ppq == 0 || h01(n.start, n.pitch as u64, sp.seed ^ 0x77) < 0.3 + x.el_pieces[k] * 0.7,
            None => true,
        });
        for n in notes.iter() {
            if let Some(k) = piece(n.pitch) {
                if x.el_pieces[k] > 0.6 && n.start % ppq == 0 && h01(n.start, n.pitch as u64 + 3, sp.seed) < (x.el_pieces[k] - 0.6) * 2.0 {
                    extra.push(Note::new(n.pitch, n.start + q * 3, q, n.velocity.saturating_sub(20)));
                }
            }
        }
        notes.extend(extra);
        let bars = region_len.div_ceil(tpb.max(1));
        for bar in 1..bars {
            if h01(bar, 31, sp.seed) < x.phrase_var * 0.6 {
                let s = bar * tpb + q * (1 + (h01(bar, 32, sp.seed) * 14.0) as u64);
                notes.retain(|n| !(n.start == s));
                notes.push(Note::new(36, s, q, 90));
            }
        }
    }
}

/// Keyboard Player: posizione delle mani, voicing, stile della mano sinistra, fraseggio, arpeggio,
/// note legate, inizio e lunghezza, strum, velocity, variazioni.
fn keyboard_pass(sp: &SessionPlayerParams, notes: &mut Vec<Note>, region_len: u64, tpb: u64, chords: &Chords, region_start: u64, rng: &mut impl Rng) {
    let x = &sp.d.x;
    let d = &sp.d;
    let ppq = engine::PPQ;
    let q = ppq / 4;
    let split = 55u8;
    let synth = is_synth(sp);
    let mut lh: Vec<Note> = notes.iter().filter(|n| n.pitch < split).copied().collect();
    let mut rh: Vec<Note> = notes.iter().filter(|n| n.pitch >= split).copied().collect();

    // Mano destra: voicing (manuale pp. 414–415) e posizione.
    let mut groups: std::collections::BTreeMap<u64, Vec<Note>> = Default::default();
    for n in &rh {
        groups.entry(n.start).or_default().push(*n);
    }
    let mut new_rh = Vec::new();
    let mut prev: Vec<i32> = Vec::new();
    let all_pcs: Vec<Vec<u8>> = chords.iter().filter(|(t, _)| *t < region_start + region_len).map(|(t, _)| chord_pcs(chords, *t)).collect();
    let common: Vec<u8> = (0..12u8).filter(|pc| !all_pcs.is_empty() && all_pcs.iter().all(|c| c.contains(pc))).collect();
    let center = x.rh_pos as i32;
    for (start, g) in groups {
        let pcs = chord_pcs(chords, region_start + start);
        let root = pcs[0];
        let near = |pc: u8, c: i32| nearest(pc, c);
        let third = pcs.get(1).copied().unwrap_or(root);
        let fifth = pcs.get(2).copied().unwrap_or(root);
        let rootpos = |c: i32| -> Vec<i32> {
            let r = near(root, c - 5);
            pcs.iter().map(|&pc| r + ((pc + 12 - root) % 12) as i32).collect()
        };
        let closest = |c: i32| -> Vec<i32> {
            let mut v: Vec<i32> = pcs.iter().map(|&pc| near(pc, c)).collect();
            v.sort_unstable();
            v
        };
        let mut set: Vec<i32> = match d.rh_voicing {
            1 => {
                let c = prev.iter().copied().max().unwrap_or(center);
                vec![near(third, c - 2), near(fifth, c + 2)]
            }
            2 => {
                let f = near(fifth, center);
                vec![f, f + 5]
            }
            3 => {
                let pool: Vec<u8> = if common.len() >= 2 { common.clone() } else { pcs.iter().rev().take(2).copied().collect() };
                pool.iter().take(2).map(|&pc| near(pc, center)).collect()
            }
            4 => {
                // Triade che si muove il meno possibile rispetto all'accordo precedente.
                let base: Vec<i32> = pcs.iter().take(3).map(|&pc| near(pc, center)).collect();
                if prev.is_empty() {
                    base
                } else {
                    pcs.iter().take(3).map(|&pc| prev.iter().map(|&p| nearest(pc, p)).min_by_key(|c| prev.iter().map(|p| (p - c).abs()).min().unwrap_or(0)).unwrap_or(near(pc, center))).collect()
                }
            }
            5 => rootpos(center),
            6 => {
                let mut v = closest(center);
                v.push(v[0] + 12);
                v
            }
            7 => {
                let mut v = rootpos(center);
                v.push(v[0] + 12);
                v
            }
            8 if synth => vec![near(*pcs.last().unwrap(), center + 4)],
            9 if synth => {
                let r = near(root, center - 12);
                vec![r, near(fifth, r + 12 + 3), near(third, r + 24 + 2)]
            }
            10 | 11 if synth => {
                let mut v = if d.rh_voicing == 11 { rootpos(center) } else { closest(center) };
                let top: Vec<i32> = v.iter().take(2).map(|p| p + 12).collect();
                v.extend(top);
                v
            }
            12..=14 if synth => {
                let mut v = closest(center);
                let r = near(root, center);
                let add: &[i32] = match d.rh_voicing {
                    12 => &[14],
                    13 => &[14, 17],
                    _ => &[9, 14],
                };
                v.extend(add.iter().map(|a| r + a));
                v
            }
            15 if synth => vec![near(root, center)],
            16 if synth => {
                let r = near(root, center);
                vec![r, r + 7]
            }
            17 if synth => {
                let r = near(root, center);
                vec![r, r + 7, r + 12]
            }
            _ => {
                // Accordo completo: le note generate, portate vicino alla posizione della mano.
                let mean = g.iter().map(|n| n.pitch as i32).sum::<i32>() / g.len().max(1) as i32;
                let sh = ((center - mean) as f32 / 12.0).round() as i32 * 12;
                g.iter().map(|n| n.pitch as i32 + sh).collect()
            }
        };
        set.sort_unstable();
        set.dedup();
        let (len, vel) = (g[0].length, g[0].velocity);
        for p in &set {
            new_rh.push(Note::new((*p).clamp(0, 127) as u8, start, len, vel));
        }
        prev = set;
    }
    rh = new_rh;

    // Mano sinistra: voicing, stile e posizione.
    if !lh.is_empty() {
        let lc = x.lh_pos as i32;
        let mut roots: Vec<Note> = Vec::new();
        for n in &lh {
            if !roots.iter().any(|r| r.start == n.start) {
                let mut r = *n;
                r.pitch = nearest(n.pitch % 12, lc).clamp(0, 127) as u8;
                roots.push(r);
            }
        }
        // Attacchi secondo lo Stile della mano sinistra.
        let rh_starts: Vec<u64> = rh.iter().map(|n| n.start).collect();
        let mut ons: Vec<(u64, u64, u8, u8)> = Vec::new(); // (start, len, pitch, vel)
        for (i, r) in roots.iter().enumerate() {
            let end = roots.get(i + 1).map(|n| n.start).unwrap_or(region_len).min(region_len);
            let span = end.saturating_sub(r.start).max(1);
            let mut push_every = |step: u64, len: u64| {
                let mut t = r.start;
                while t < end {
                    ons.push((t, len.min(end - t), r.pitch, r.velocity));
                    t += step;
                }
            };
            match d.lh_style {
                0 => ons.push((r.start, span, r.pitch, r.velocity)),
                1 => {
                    push_every(ppq * 2, ppq * 2);
                    if rng.gen_range(0.0..1.0) < 0.25 && span > ppq {
                        ons.push((end - ppq, ppq / 2, r.pitch, r.velocity.saturating_sub(10)));
                    }
                }
                2 => {
                    push_every(ppq, ppq * 3 / 4);
                    if span >= ppq * 2 {
                        ons.push((end - ppq / 2, ppq / 2, r.pitch, r.velocity.saturating_sub(12)));
                    }
                }
                3 => {
                    let p = pattern(sp);
                    let mut t = r.start;
                    while t < end {
                        let st = ((t % tpb) * 16 / tpb.max(1)) as usize;
                        if p[st.min(15)] > 0 || (t - r.start) % ppq == 0 {
                            ons.push((t, q * 2, r.pitch, r.velocity));
                        }
                        t += q;
                    }
                }
                4 => {
                    for &s in rh_starts.iter().filter(|s| **s >= r.start && **s < end) {
                        ons.push((s, q * 3, r.pitch, r.velocity));
                    }
                }
                5 => push_every(ppq, ppq - q / 2),
                _ => push_every(ppq / 2, ppq / 2 - q / 4),
            }
        }
        ons.sort_unstable();
        ons.dedup_by_key(|o| o.0);
        lh.clear();
        for (k, (s, l, p, v)) in ons.iter().enumerate() {
            let iv: &[i32] = match d.lh_voicing {
                1 => &[0, 7],
                2 => &[0, 12],
                3 => &[0, 7, 12],
                _ => &[0],
            };
            if d.lh_voicing == 4 {
                // Spezzato: fondamentale, quinta e ottava in sequenza.
                let p2 = *p as i32 + [0, 7, 12][k % 3];
                lh.push(Note::new(p2.clamp(0, 127) as u8, *s, *l, *v));
            } else {
                for i in iv {
                    lh.push(Note::new((*p as i32 + i).clamp(0, 127) as u8, *s, *l, *v));
                }
            }
        }
    }
    let mut all: Vec<Note> = Vec::new();
    all.extend(lh);
    all.extend(rh);
    all.sort_by_key(|n| (n.start, n.pitch));

    // Arpeggiato: direzione e accordi sugli accenti del motivo.
    if st(sp, "Arpeggiated") {
        let p = pattern(sp);
        let mut i = 0usize;
        let mut out = Vec::new();
        let mut starts: Vec<u64> = all.iter().filter(|n| n.pitch >= split).map(|n| n.start).collect();
        starts.dedup();
        for s in starts {
            let mut v = keyboard_tones(chords, region_start + s, x.rh_pos);
            if matches!(x.arp_mode, 1 | 4) {
                v.reverse();
            }
            if x.arp_mode == 2 && v.len() > 1 {
                let mut back: Vec<i32> = v[1..v.len() - 1].iter().rev().copied().collect();
                v.append(&mut back);
            }
            let vel = all.iter().find(|n| n.start == s).map(|n| n.velocity).unwrap_or(80);
            let step = ((s % tpb) * 16 / tpb.max(1)) as usize;
            if matches!(x.arp_mode, 3 | 4) && p[step.min(15)] == 2 {
                for t in keyboard_tones(chords, region_start + s, x.rh_pos) {
                    out.push(Note::new(t.clamp(0, 127) as u8, s, ppq / 2, vel));
                }
            } else {
                out.push(Note::new(v[i % v.len()].clamp(0, 127) as u8, s, ppq / 2, vel));
            }
            i += 1;
        }
        all.retain(|n| n.pitch < split);
        all.extend(out);
        all.sort_by_key(|n| (n.start, n.pitch));
    }

    // Fraseggio (Accordi di blocco, Accordi ritmici) e lunghezza delle note.
    let block = st(sp, "Block Chords");
    let rhythmic = st(sp, "Rhythmic Chords");
    let next_start = |all: &[Note], i: usize| -> u64 { all.iter().skip(i).map(|n| n.start).find(|s| *s > all[i].start).unwrap_or(region_len) };
    if block || rhythmic {
        let ends: Vec<u64> = (0..all.len()).map(|i| next_start(&all, i)).collect();
        for (i, n) in all.iter_mut().enumerate() {
            let gap = ends[i] - n.start;
            n.length = match x.k_phrasing {
                0 => (q * 3 / 2).min(gap),
                2 => gap,
                _ => if n.start % ppq == 0 { gap } else { (q * 2).min(gap) },
            };
            if rhythmic {
                n.length = ((n.length as f32) * (0.25 + x.note_length * 0.75)).max(q as f32 / 2.0) as u64;
            }
        }
    }
    // Pad: note legate, inizio e lunghezza.
    if st(sp, "Simple Pad") || st(sp, "Modulated Pad") {
        if x.tie_notes > 0 {
            let mut i = 0;
            while i < all.len() {
                let (p, end) = (all[i].pitch, all[i].start + all[i].length);
                if let Some(j) = all.iter().position(|m| m.pitch == p && m.start == end) {
                    all[i].length += all[j].length;
                    all.remove(j);
                    continue;
                }
                i += 1;
            }
        }
        let sh = (x.note_start * q as f32 * 2.0) as i64;
        for n in all.iter_mut() {
            n.start = (n.start as i64 + sh).max(0) as u64;
            n.length = ((n.length as f32) * (0.2 + x.note_length)).max(q as f32) as u64;
        }
    }
    // Strum (Pad modulato, Accordi ritmici): positivo dal grave all'acuto.
    if (st(sp, "Modulated Pad") || rhythmic) && x.strum != 0.0 {
        let mut groups: std::collections::BTreeMap<u64, Vec<usize>> = Default::default();
        for (i, n) in all.iter().enumerate() {
            groups.entry(n.start).or_default().push(i);
        }
        let dt = (x.strum.abs() * q as f32 * 0.5) as u64;
        for (_, mut idx) in groups {
            idx.sort_by_key(|&i| all[i].pitch);
            if x.strum < 0.0 {
                idx.reverse();
            }
            for (k, i) in idx.into_iter().enumerate() {
                all[i].start += k as u64 * dt;
                all[i].length = all[i].length.saturating_sub(k as u64 * dt).max(1);
            }
        }
    }
    // Pad modulato: velocity fissa.
    if st(sp, "Modulated Pad") {
        for n in all.iter_mut() {
            n.velocity = (20.0 + x.k_velocity * 107.0) as u8;
        }
    }
    // Accordi ritmici: variazioni del ritmo e degli stacchi.
    if rhythmic {
        let bars = region_len.div_ceil(tpb.max(1));
        for bar in 1..bars {
            if h01(bar, 41, sp.seed) < x.k_rhythm_var * 0.7 {
                let s = all.iter().filter(|n| n.start / tpb == bar && n.start % tpb != 0).map(|n| n.start).next();
                if let Some(s) = s {
                    for n in all.iter_mut().filter(|n| n.start == s) {
                        n.start += q;
                    }
                }
            }
            if h01(bar, 42, sp.seed) < x.k_fills_var * 0.7 {
                let t = bar * tpb - q;
                for p in keyboard_tones(chords, region_start + t, x.rh_pos) {
                    all.push(Note::new(p.clamp(0, 127) as u8, t, q, 85));
                }
            }
        }
    }
    all.sort_by_key(|n| (n.start, n.pitch));
    *notes = all;
}

fn keyboard_tones(chords: &Chords, abs: u64, center: u8) -> Vec<i32> {
    let mut v: Vec<i32> = chord_pcs(chords, abs).iter().map(|&pc| nearest(pc, center as i32)).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// Valore −1…1 dell'onda dell'LFO nella fase `ph` (0…1), con simmetria, curva e S.
pub fn lfo_value(wave: u8, ph: f32, sym: f32, curve: f32, scurve: bool, rnd: f32) -> f32 {
    let ph = ph.rem_euclid(1.0);
    let s = (0.5 + sym.clamp(-0.95, 0.95) * 0.5).clamp(0.025, 0.975);
    let mut v = match wave {
        0 => {
            // Triangolo: simmetria = dente di sega in su o in giù.
            if ph < s { -1.0 + 2.0 * ph / s } else { 1.0 - 2.0 * (ph - s) / (1.0 - s) }
        }
        1 => {
            // Sinusoide inclinata: la fase si piega verso sinistra o destra.
            let w = if ph < s { ph / s * 0.5 } else { 0.5 + (ph - s) / (1.0 - s) * 0.5 };
            (w * std::f32::consts::TAU).sin()
        }
        2 => if ph < s { 1.0 } else { -1.0 },
        _ => rnd * 2.0 - 1.0,
    };
    if curve != 0.0 {
        let u = (v + 1.0) / 2.0;
        let e = if curve > 0.0 { 1.0 + curve * 3.0 } else { 1.0 / (1.0 - curve * 3.0) };
        let u = if scurve {
            if u < 0.5 { 0.5 * (2.0 * u).powf(e) } else { 1.0 - 0.5 * (2.0 * (1.0 - u)).powf(e) }
        } else {
            u.powf(e)
        };
        v = u * 2.0 - 1.0;
    }
    v
}

/// Periodo in tick dell'LFO secondo la sincronizzazione (Regione, Accordo, Battiti, Libero, Casuale).
fn lfo_period(sp: &SessionPlayerParams, t: u64, region_len: u64, tpb: u64, chords: &Chords, region_start: u64, bpm: f64) -> u64 {
    let x = &sp.d.x;
    let ppq = engine::PPQ;
    let cycles = 1 + (x.lfo_rate * 7.0).round() as u64;
    match x.lfo_sync {
        0 => (region_len / cycles).max(ppq / 4),
        1 => {
            let abs = region_start + t;
            let a = chords.iter().take_while(|(ct, _)| *ct <= abs).last().map(|c| c.0).unwrap_or(region_start);
            let b = chords.iter().find(|(ct, _)| *ct > abs).map(|c| c.0).unwrap_or(region_start + region_len);
            ((b - a) / cycles).max(ppq / 4)
        }
        2 => {
            const R: [u64; 8] = [16, 8, 4, 2, 1, 0, 0, 0];
            let k = (x.lfo_rate * 7.0).round() as usize;
            match R[k.min(7)] {
                0 => [ppq / 2, ppq / 4, ppq / 8][k - 5],
                b => (b * tpb / 4).max(1),
            }
        }
        3 => {
            let hz = 0.05 * 200f64.powf(x.lfo_rate as f64);
            ((bpm / 60.0 / hz) * ppq as f64).max(1.0) as u64
        }
        _ => {
            let r = h01(t / ppq, 51, sp.seed);
            (ppq / 2 + (r * (tpb * 2) as f32) as u64).max(1)
        }
    }
}

/// Eventi di controllo della regione e ritocchi delle note che ne dipendono (LFO su velocity e
/// lunghezza). `bpm` serve all'LFO libero.
pub fn generate_ctrl(sp: &SessionPlayerParams, notes: &mut [Note], region_len: u64, tpb: u64, chords: &Chords, region_start: u64, bpm: f64) -> Vec<CtrlEvent> {
    let x = &sp.d.x;
    let ppq = engine::PPQ;
    let q = ppq / 4;
    let mut ev = Vec::new();
    let cc = |tick: u64, num: u8, v: f32| CtrlEvent { tick, kind: CtrlKind::Control, num, value: v.round().clamp(0.0, 127.0) as i32, channel: 0 };
    let synth = is_synth(sp);
    // LFO (tutti gli stili Synth tranne Pad semplice).
    if synth && !st(sp, "Simple Pad") && x.lfo_amount > 0.0 {
        let mut t = 0u64;
        let mut ph = x.lfo_phase;
        let mut cyc = 0u64;
        let mut last = -1;
        let step = q / 2;
        while t < region_len {
            let per = lfo_period(sp, t, region_len, tpb, chords, region_start, bpm).max(1);
            let rnd = h01(cyc, 52, sp.seed);
            let w = lfo_value(x.lfo_wave, ph, x.lfo_sym, x.lfo_curve, x.lfo_scurve, rnd);
            let v = 64.0 + (x.lfo_amount * w + x.lfo_offset) * 63.0;
            let e = cc(t, x.lfo_cc, v);
            if e.value != last {
                ev.push(e);
                last = e.value;
            }
            ph += step as f32 / per as f32;
            if ph >= 1.0 {
                ph -= 1.0;
                cyc += 1;
            }
            t += step;
        }
        if !st(sp, "Modulated Pad") {
            for n in notes.iter_mut() {
                let per = lfo_period(sp, n.start, region_len, tpb, chords, region_start, bpm).max(1);
                let ph = x.lfo_phase + (n.start % per) as f32 / per as f32;
                let w = lfo_value(x.lfo_wave, ph, x.lfo_sym, x.lfo_curve, x.lfo_scurve, h01(n.start / per, 52, sp.seed)) * x.lfo_amount;
                if x.lfo_to_vel != 0.0 {
                    n.velocity = (n.velocity as f32 * (1.0 + w * x.lfo_to_vel * 0.5)).clamp(1.0, 127.0) as u8;
                }
                if x.lfo_to_len != 0.0 {
                    n.length = ((n.length as f32) * (1.0 + w * x.lfo_to_len * 0.5)).max(1.0) as u64;
                }
            }
        }
    }
    // Pump Bass: ducking su ogni movimento (quantità e forma).
    if st(sp, "Pump Bass") && x.pump_amount > 0.0 {
        let step = q / 2;
        let mut t = 0;
        while t < region_len {
            let ph = (t % ppq) as f32 / ppq as f32;
            let e = 0.4 + x.pump_shape * 3.0;
            let v = 127.0 * (1.0 - x.pump_amount * (1.0 - ph.powf(1.0 / e)));
            ev.push(cc(t, 11, v));
            t += step;
        }
    }
    // Slide in pitch bend (Synth Bass; basso elettrico con la modalità Pitch bend).
    if sp.kind == K::BassPlayer && x.slide_mode_for(synth) == 0 {
        let mut sorted: Vec<Note> = notes.to_vec();
        sorted.sort_by_key(|n| (n.start, n.pitch));
        let ch = match x.mono_mode {
            1 => 2,
            2 => 15,
            _ => 0,
        };
        let range = x.pb_range.max(1) as f32;
        for (a, b) in slide_pairs(sp, &sorted) {
            let (na, nb) = (sorted[a], sorted[b]);
            let semis = nb.pitch as f32 - na.pitch as f32;
            let dur = if synth && x.sl_auto { na.length.max(q / 2) } else { ((if synth { x.sl_time } else { 0.3 }) * ppq as f32).max(q as f32 / 4.0) as u64 };
            let (s0, s1) = match if synth { x.sl_start } else { 0 } {
                1 => (nb.start, nb.start + dur),
                2 => (na.start + na.length, na.start + na.length + dur),
                _ => (nb.start.saturating_sub(dur), nb.start),
            };
            let s0 = s0.max(na.start);
            let n = 8u64;
            for k in 0..=n {
                let u = k as f32 / n as f32;
                let c = if synth { x.sl_curve } else { 0.0 };
                let e = if c >= 0.0 { 1.0 + c * 3.0 } else { 1.0 / (1.0 - c * 3.0) };
                let f = if synth && x.sl_scurve { if u < 0.5 { 0.5 * (2.0 * u).powf(e) } else { 1.0 - 0.5 * (2.0 * (1.0 - u)).powf(e) } } else { u.powf(e) };
                let v = (semis * f / range).clamp(-1.0, 1.0) * 8191.0;
                ev.push(CtrlEvent { tick: s0 + (s1 - s0) * k / n, kind: CtrlKind::PitchBend, num: 0, value: v as i32, channel: ch });
            }
            ev.push(CtrlEvent { tick: s1 + 1, kind: CtrlKind::PitchBend, num: 0, value: 0, channel: ch });
        }
    }
    // Sequenced Bass: accenti del motivo su un controller.
    if st(sp, "Sequenced Bass") && x.acc_cc > 0.0 {
        let p = pattern(sp);
        for n in notes.iter() {
            let s = ((n.start % tpb) * 16 / tpb.max(1)) as usize;
            let strong = p[s.min(15)] == 2;
            ev.push(cc(n.start, x.acc_cc_target, 64.0 + if strong { x.acc_cc * 63.0 } else { -x.acc_cc * 40.0 }));
        }
    }
    // Pad modulato: inviluppo sugli accenti del motivo.
    if st(sp, "Modulated Pad") {
        let p = pattern(sp);
        let bars = region_len.div_ceil(tpb.max(1));
        let sixteenth = (tpb / 16).max(1);
        let mut acc: Vec<u64> = Vec::new();
        for bar in 0..bars {
            for (k, &a) in p.iter().enumerate() {
                let mut kk = k as u64;
                if bar > 0 && h01(bar * 16 + kk, 61, sp.seed) < x.phrase_var * 0.4 {
                    kk = (kk + 1) % 16;
                }
                if a == 2 || (a == 1 && h01(bar * 16 + kk, 62, sp.seed) < sp.complexity) {
                    acc.push(bar * tpb + kk * sixteenth);
                }
            }
        }
        acc.sort_unstable();
        acc.dedup();
        let shift = (x.env_shift * sixteenth as f32) as i64;
        for (i, &a0) in acc.iter().enumerate() {
            let next = acc.get(i + 1).copied().unwrap_or(region_len);
            let gap = next.saturating_sub(a0).max(1) as f32;
            let tot = (x.env_attack + x.env_hold + x.env_decay).max(0.01);
            let abs_len = |v: f32| v * ppq as f32;
            let (at, ho, de) = match x.env_len_mode {
                0 => (x.env_attack / tot * gap, x.env_hold / tot * gap, x.env_decay / tot * gap),
                m => {
                    let (a, h, dd) = (abs_len(x.env_attack), abs_len(x.env_hold), abs_len(x.env_decay));
                    let sum = a + h + dd;
                    if sum <= gap {
                        (a, h, dd)
                    } else {
                        match m {
                            1 => (a / sum * gap, h / sum * gap, dd / sum * gap),
                            2 => (a, h, dd),
                            _ => {
                                if a + dd <= gap { (a, gap - a - dd, dd) } else { (a / (a + dd) * gap, 0.0, dd / (a + dd) * gap) }
                            }
                        }
                    }
                }
            };
            let start = a0 as i64 + shift - if x.env_align == 1 { at as i64 } else { 0 };
            let samples = 12;
            let shape = |u: f32, c: f32| {
                let e = if c >= 0.0 { 1.0 + c * 3.0 } else { 1.0 / (1.0 - c * 3.0) };
                u.powf(e)
            };
            let mut pts: Vec<(f32, f32)> = Vec::new();
            for k in 0..=samples {
                let u = k as f32 / samples as f32;
                pts.push((u * at, shape(u, x.env_acurve)));
            }
            pts.push((at + ho, 1.0));
            for k in 1..=samples {
                let u = k as f32 / samples as f32;
                pts.push((at + ho + u * de, 1.0 - shape(u, x.env_dcurve)));
            }
            for (dt, v) in pts {
                let t = start + dt as i64;
                let lim = if x.env_len_mode == 2 { next as i64 } else { region_len as i64 };
                if t < 0 || t >= lim.min(region_len as i64) {
                    continue;
                }
                let v = if x.env_invert { 1.0 - v } else { v };
                ev.push(cc(t as u64, x.env_cc, (v + x.env_offset) * 127.0));
            }
        }
    }
    // Pedale di risonanza (fraseggio «lunghe col pedale» degli Accordi di blocco).
    if st(sp, "Block Chords") && x.k_phrasing == 2 {
        let mut starts: Vec<u64> = chords.iter().filter(|(t, _)| *t >= region_start && *t < region_start + region_len).map(|(t, _)| t - region_start).collect();
        if !starts.contains(&0) {
            starts.insert(0, 0);
        }
        for (i, s) in starts.iter().enumerate() {
            if i > 0 {
                ev.push(cc(s.saturating_sub(q / 4), 64, 0.0));
            }
            ev.push(cc(*s, 64, 127.0));
        }
        ev.push(cc(region_len.saturating_sub(1), 64, 0.0));
    }
    ev.sort_by_key(|e| (e.tick, e.kind, e.num));
    ev
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::model::SessionPlayerParams;

    fn sp(kind: K, style: &str) -> SessionPlayerParams {
        let mut p = SessionPlayerParams { kind, style: style.into(), complexity: 0.8, seed: 3, ..Default::default() };
        p.pieces = crate::sessionplayer::default_pieces(&p);
        crate::sessionplayer::apply_group(&mut p);
        p
    }

    fn chords() -> Vec<(u64, ChordSpec)> {
        let tpb = engine::PPQ * 4;
        vec![(0, ChordSpec { root: 0, kind: 0, ext: vec![], bass: None }), (tpb * 2, ChordSpec { root: 7, kind: 0, ext: vec![], bass: None }), (tpb * 4, ChordSpec { root: 9, kind: 1, ext: vec![], bass: None })]
    }

    fn run(p: &SessionPlayerParams) -> (Vec<Note>, Vec<CtrlEvent>) {
        let tpb = engine::PPQ * 4;
        let ch = chords();
        let mut n = crate::spgen::generate_notes(p, 1, tpb * 8, tpb, &ch, 0);
        let c = generate_ctrl(p, &mut n, tpb * 8, tpb, &ch, 0, 120.0);
        (n, c)
    }

    /// Ogni impostazione di stile cambia le note o gli eventi generati (manuale pp. 413–429).
    #[test]
    fn ogni_impostazione_di_stile_ha_effetto() {
        type F = fn(&mut SessionPlayerParams);
        let cases: Vec<(K, &str, &str, F)> = vec![
            (K::BassPlayer, "Pump Bass", "xy.x", |p| p.d.x.xy.0 = 1.0),
            (K::BassPlayer, "Pump Bass", "xy.y", |p| p.d.x.xy.1 = 1.0),
            (K::BassPlayer, "Pump Bass", "range", |p| p.d.x.range = (40, 60)),
            (K::BassPlayer, "Pump Bass", "phrase_len", |p| p.d.x.phrase_len = 3),
            (K::BassPlayer, "Pump Bass", "var_rhythm", |p| p.d.x.var_rhythm = 1.0),
            (K::BassPlayer, "Pump Bass", "var_octave", |p| p.d.x.var_octave = 1.0),
            (K::BassPlayer, "Pump Bass", "var_melody", |p| p.d.x.var_melody = 1.0),
            (K::BassPlayer, "Pump Bass", "pump_amount", |p| p.d.x.pump_amount = 0.1),
            (K::BassPlayer, "Pump Bass", "pump_shape", |p| p.d.x.pump_shape = 1.0),
            (K::BassPlayer, "808 Bass", "repeats", |p| p.d.x.repeats = 1.0),
            (K::BassPlayer, "808 Bass", "triplets", |p| p.d.x.triplets = 1.0),
            (K::BassPlayer, "Pump Bass", "sl_amount", |p| p.d.x.sl_amount = 1.0),
            (K::BassPlayer, "Pump Bass", "sl_time", |p| p.d.x.sl_time = 1.0),
            (K::BassPlayer, "Pump Bass", "sl_auto", |p| p.d.x.sl_auto = true),
            (K::BassPlayer, "Pump Bass", "sl_legato", |p| p.d.x.sl_legato = 0.0),
            (K::BassPlayer, "Pump Bass", "sl_start", |p| p.d.x.sl_start = 1),
            (K::BassPlayer, "Pump Bass", "sl_curve", |p| p.d.x.sl_curve = 0.8),
            (K::BassPlayer, "Pump Bass", "mono_mode", |p| p.d.x.mono_mode = 1),
            (K::BassPlayer, "Pump Bass", "pb_range", |p| p.d.x.pb_range = 2),
            (K::BassPlayer, "Pump Bass", "slide_mode", |p| p.d.x.slide_mode = 2),
            (K::BassPlayer, "Sequenced Bass", "add_notes", |p| p.d.x.add_notes = 2),
            (K::BassPlayer, "Sequenced Bass", "acc_velocity", |p| p.d.x.acc_velocity = 1.0),
            (K::BassPlayer, "Sequenced Bass", "acc_length", |p| p.d.x.acc_length = 1.0),
            (K::BassPlayer, "Sequenced Bass", "acc_cc", |p| p.d.x.acc_cc = 1.0),
            (K::BassPlayer, "Sequenced Bass", "chord_response", |p| p.d.x.chord_response = 4),
            (K::BassPlayer, "Pump Bass", "lfo_amount", |p| p.d.x.lfo_amount = 1.0),
            (K::BassPlayer, "Disco Slap", "buzz_trills", |p| p.d.x.buzz_trills = 1.0),
            (K::BassPlayer, "Modern R&B", "laid_back", |p| p.d.x.laid_back = 1.0),
            (K::BassPlayer, "Retro Rock", "blue_notes", |p| p.d.x.blue_notes = 1.0),
            (K::BassPlayer, "Roots Upright", "slaps", |p| p.d.x.slaps = true),
            (K::BassPlayer, "Pop Rock", "slide_mode el.", |p| p.d.x.slide_mode = 0),
            (K::BassPlayer, "Pop Rock", "pattern", |p| p.d.kick_pattern = 7),
            (K::KeyboardPlayer, "Freely", "rh_pos", |p| p.d.x.rh_pos = 80),
            (K::KeyboardPlayer, "Freely", "lh_pos", |p| p.d.x.lh_pos = 30),
            (K::KeyboardPlayer, "Freely", "rh_voicing 2 voci", |p| p.d.rh_voicing = 1),
            (K::KeyboardPlayer, "Freely", "rh_voicing 4+", |p| p.d.rh_voicing = 6),
            (K::KeyboardPlayer, "Rhythmic Chords", "rh_voicing shape", |p| p.d.rh_voicing = 12),
            (K::KeyboardPlayer, "Freely", "lh_style", |p| p.d.lh_style = 6),
            (K::KeyboardPlayer, "Rhythmic Chords", "lh_voicing broken", |p| p.d.lh_voicing = 4),
            (K::KeyboardPlayer, "Block Chords", "k_phrasing", |p| p.d.x.k_phrasing = 0),
            (K::KeyboardPlayer, "Block Chords", "steady_8ths", |p| p.d.x.steady_8ths = true),
            (K::KeyboardPlayer, "Block Chords", "pedal", |p| p.d.x.k_phrasing = 2),
            (K::KeyboardPlayer, "Arpeggiated", "arp_mode", |p| p.d.x.arp_mode = 1),
            (K::KeyboardPlayer, "Arpeggiated", "arp_mode chords", |p| p.d.x.arp_mode = 3),
            (K::KeyboardPlayer, "Simple Pad", "tie_notes", |p| p.d.x.tie_notes = 1),
            (K::KeyboardPlayer, "Simple Pad", "note_start", |p| p.d.x.note_start = 1.0),
            (K::KeyboardPlayer, "Simple Pad", "note_length", |p| p.d.x.note_length = 0.1),
            (K::KeyboardPlayer, "Modulated Pad", "strum", |p| p.d.x.strum = -1.0),
            (K::KeyboardPlayer, "Modulated Pad", "k_velocity", |p| p.d.x.k_velocity = 0.1),
            (K::KeyboardPlayer, "Modulated Pad", "env_attack", |p| p.d.x.env_attack = 1.0),
            (K::KeyboardPlayer, "Modulated Pad", "env_invert", |p| p.d.x.env_invert = true),
            (K::KeyboardPlayer, "Modulated Pad", "env_align", |p| p.d.x.env_align = 1),
            (K::KeyboardPlayer, "Modulated Pad", "env_len_mode", |p| p.d.x.env_len_mode = 2),
            (K::KeyboardPlayer, "Modulated Pad", "env_cc", |p| p.d.x.env_cc = 1),
            (K::KeyboardPlayer, "Modulated Pad", "phrase_var", |p| p.d.x.phrase_var = 1.0),
            (K::KeyboardPlayer, "Rhythmic Chords", "note_length", |p| p.d.x.note_length = 0.0),
            (K::KeyboardPlayer, "Rhythmic Chords", "k_rhythm_var", |p| p.d.x.k_rhythm_var = 1.0),
            (K::KeyboardPlayer, "Rhythmic Chords", "k_fills_var", |p| p.d.x.k_fills_var = 1.0),
            (K::KeyboardPlayer, "Rhythmic Chords", "lfo to vel", |p| {
                p.d.x.lfo_amount = 1.0;
                p.d.x.lfo_to_vel = 1.0
            }),
            (K::Drummer, "Pop Brush", "brush", |p| p.d.x.brush = true),
            (K::Drummer, "Roots Brush", "brush sweep", |p| p.d.x.brush = true),
            (K::Drummer, "Pop Rock", "toms row", |p| p.d.cymbals[2] = true),
            (K::Drummer, "Pop Rock", "cymbal sound", |p| {
                p.d.cymbals[1] = true;
                p.d.x.cymbal_sound = 1
            }),
            (K::Drummer, "Tech House", "el_pieces", |p| p.d.x.el_pieces = [0.0; 4]),
            (K::Drummer, "Tech House", "phrase_var", |p| p.d.x.phrase_var = 1.0),
        ];
        let mut bad = Vec::new();
        for (kind, style, name, f) in cases {
            let base = sp(kind, style);
            let mut m = base.clone();
            if name.starts_with("lfo") || name.starts_with("sl_") || name == "mono_mode" || name == "pb_range" {
                m.d.x.sl_amount = base.d.x.sl_amount;
            }
            f(&mut m);
            let mut b2 = base.clone();
            if name == "toms row" || name == "cymbal sound" {
                b2.d.cymbals = [true, false, false];
            }
            if name == "sl_legato" || name == "sl_time" || name == "sl_auto" || name == "sl_start" || name == "sl_curve" || name == "mono_mode" || name == "pb_range" {
                b2.d.x.sl_amount = 0.9;
                m.d.x.sl_amount = 0.9;
            }
            if name == "slide_mode el." {
                b2.d.slides = 1.0;
                m.d.slides = 1.0;
            }
            if name == "lfo to vel" {
                b2.d.x.lfo_amount = 1.0;
            }
            if run(&b2) == run(&m) {
                bad.push(format!("{style}: {name}"));
            }
        }
        assert!(bad.is_empty(), "senza effetto: {bad:?}");
    }

    /// LFO: forme d'onda, simmetria (dente di sega) e curva.
    #[test]
    fn lfo_forme_e_simmetria() {
        assert!((lfo_value(0, 0.5, 0.0, 0.0, false, 0.0) - 1.0).abs() < 1e-4);
        assert!((lfo_value(0, 0.0, 0.0, 0.0, false, 0.0) + 1.0).abs() < 1e-4);
        // Simmetria +1: il picco va verso la fine (dente di sega in su).
        assert!(lfo_value(0, 0.9, 0.95, 0.0, false, 0.0) > 0.8);
        assert_eq!(lfo_value(2, 0.2, 0.0, 0.0, false, 0.0), 1.0);
        assert_eq!(lfo_value(2, 0.7, 0.0, 0.0, false, 0.0), -1.0);
        // Quadra con simmetria = larghezza d'impulso.
        assert_eq!(lfo_value(2, 0.7, 0.6, 0.0, false, 0.0), 1.0);
        assert!(lfo_value(1, 0.25, 0.0, 0.0, false, 0.0) > 0.99);
        assert!(lfo_value(0, 0.25, 0.0, 0.8, false, 0.0) < 0.0);
    }

    /// Slide in pitch bend: rampa verso l'intervallo diviso per l'estensione del pitch bend, canale
    /// del modo MIDI Mono (base 1 → 2, base 16 → 15).
    #[test]
    fn slide_in_pitch_bend_e_modo_mono() {
        let mut p = sp(K::BassPlayer, "Pump Bass");
        p.d.x.sl_amount = 1.0;
        p.d.x.mono_mode = 2;
        p.d.x.lfo_amount = 0.0;
        let (_, ev) = run(&p);
        let pb: Vec<_> = ev.iter().filter(|e| e.kind == CtrlKind::PitchBend).collect();
        assert!(!pb.is_empty());
        assert!(pb.iter().all(|e| e.channel == 15 && e.value.abs() <= 8191));
        assert!(pb.iter().any(|e| e.value == 0));
    }

    /// Motivi di Bass e Keyboard: gli accenti principali ci sono sempre, i probabili solo con la
    /// complessità alta.
    #[test]
    fn motivi_accenti_e_complessita() {
        let mut p = sp(K::BassPlayer, "Pop Rock");
        p.d.kick_pattern = 1;
        p.complexity = 0.0;
        let mut rng = <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(1);
        assert_eq!(onsets(&p, &mut rng), vec![(0, true), (8, true)]);
        p.complexity = 1.0;
        assert_eq!(onsets(&p, &mut rng).len(), 4);
    }
}
