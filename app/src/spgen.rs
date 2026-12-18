//! Generatore delle note del Session Player (Drummer, Bass Player, Keyboard Player).
//! Stesso seed e stessi parametri danno sempre le stesse note.

use engine::model::{DrummerType, SessionPlayerKind, SessionPlayerParams};
use rand::Rng;

/// Note di una regione Session Player con tutti i parametri dell'editor.
pub fn generate_notes(
    sp: &SessionPlayerParams,
    region_id: u64,
    region_len: u64,
    ticks_per_bar: u64,
    chords: &[(u64, engine::model::ChordSpec)],
    region_start: u64,
) -> Vec<engine::Note> {
    use rand::SeedableRng;
    let d = &sp.d;
    // Parametri effettivi: piatti, mani e melodia scelti nell'editor diventano i pezzi attivi.
    let mut e = sp.clone();
    let set = |e: &mut SessionPlayerParams, name: &str, on: bool| {
        match e.pieces.iter_mut().find(|(n, _)| n == name) {
            Some(p) => p.1 = on,
            None => e.pieces.push((name.to_string(), on)),
        }
    };
    match sp.kind {
        SessionPlayerKind::Drummer => {
            // La riga dei piatti suona su charleston, piatto e/o tom (vedi `spstyle::drummer_pass`).
            let any = d.cymbals.iter().any(|b| *b);
            set(&mut e, "HiHat", any && d.hihat != 3);
            set(&mut e, "Ride", any && d.hihat == 3);
            set(&mut e, "Crash", d.cymbals[1]);
        }
        SessionPlayerKind::BassPlayer => {
            set(&mut e, "Root", true);
            set(&mut e, "Fifth", d.melody >= 1);
            set(&mut e, "Octave", d.octaves >= 1);
            set(&mut e, "Chromatic", d.melody == 3);
        }
        SessionPlayerKind::KeyboardPlayer => {
            set(&mut e, "Bass", d.left_hand);
            set(&mut e, "Chord", d.right_hand);
            set(&mut e, "Arpeggio", d.right_hand && d.rh_movement == 2);
            set(&mut e, "Melody", d.right_hand && d.rh_movement >= 1);
        }
    }
    // Swing sui sedicesimi: si applica dopo, sulle note ai sedicesimi dispari.
    if d.swing_16 {
        e.swing = 0.0;
    }
    let mut notes = generate_raw(&e, region_id, region_len, ticks_per_bar, chords, region_start);
    let mut rng = rand::rngs::StdRng::seed_from_u64(sp.seed.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ region_id ^ 0x55);
    let ppq = engine::PPQ;
    let q = ppq / 4;
    let bars = region_len.div_ceil(ticks_per_bar.max(1)).max(1);

    // Motivo manuale (scheda Manuale): sostituisce il ritmo generato.
    if d.manual.iter().any(|r| r.iter().any(|b| *b)) {
        let step = ticks_per_bar / 16;
        match sp.kind {
            SessionPlayerKind::Drummer => {
                const ROWS: [u8; 5] = [49, 51, 42, 38, 36];
                notes.clear();
                // Il motivo (lungo quanto le righe, anche più di 16 step) si ripete per tutta la
                // regione; i pezzi silenziati non suonano (manuale pp. 430–431).
                let total = bars * 16;
                for (ri, row) in d.manual.iter().enumerate().take(ROWS.len()) {
                    if row.is_empty() || d.manual_muted.get(ri).copied().unwrap_or(false) {
                        continue;
                    }
                    for s in 0..total {
                        if row[(s % row.len() as u64) as usize] {
                            notes.push(engine::Note::new(ROWS[ri], s * step, q, 90));
                        }
                    }
                }
            }
            _ => {
                // Bass e Keyboard: gli step indicano gli attacchi; le altezze sono quelle generate in quel punto.
                // Il motivo lungo più di 16 step continua nella battuta seguente.
                let row = &d.manual[0];
                let generated = std::mem::take(&mut notes);
                for bar in 0..bars {
                    let plen = row.len().max(1) as u64;
                    let ons: Vec<u64> = (0..16u64).filter(|k| row[((bar * 16 + k) % plen) as usize]).map(|k| bar * ticks_per_bar + k * step).collect();
                    for (i, &on) in ons.iter().enumerate() {
                        let next = ons.get(i + 1).copied().unwrap_or((bar + 1) * ticks_per_bar);
                        let src_start = generated.iter().filter(|n| n.start <= on).map(|n| n.start).max().or_else(|| generated.first().map(|n| n.start));
                        for n in generated.iter().filter(|n| Some(n.start) == src_start) {
                            notes.push(engine::Note::new(n.pitch, on, next - on, n.velocity));
                        }
                    }
                }
            }
        }
    } else if crate::spstyle::uses_pattern(sp) {
        // Motivo predefinito (1–8): accenti principali sempre, probabili secondo la complessità.
        let step = ticks_per_bar / 16;
        let mut prng = rand::rngs::StdRng::seed_from_u64(sp.seed ^ region_id.wrapping_mul(31) ^ 0x9a7);
        let e2 = sp.clone();
        crate::spstyle::rerhythm(&mut notes, bars, ticks_per_bar, &mut |bar| crate::spstyle::onsets(&e2, &mut prng).into_iter().map(|(k, _)| bar * ticks_per_bar + k * step).collect());
    }

    match sp.kind {
        SessionPlayerKind::Drummer => {
            for n in notes.iter_mut() {
                // Rullante: centro, rimshot o cross stick; charleston: chiuso, semichiuso, aperto.
                if n.pitch == 38 {
                    n.pitch = match d.snare {
                        // Automatico: il batterista varia, rimshot sui colpi più forti.
                        0 if n.velocity >= 100 || n.start % (ppq * 16) == ppq * 15 => 40,
                        2 => 40,
                        3 => 37,
                        _ => 38,
                    };
                }
                if n.pitch == 42 {
                    match d.hihat {
                        0 => n.velocity = n.velocity.saturating_add(8).min(127),
                        2 => n.pitch = 46,
                        _ => n.velocity = (n.velocity as f32 * 0.85) as u8,
                    }
                }
            }
            // Percussione aggiunta.
            if d.percussion > 0 {
                let (pitch, step, off): (u8, u64, u64) = match d.percussion {
                    1 => (70, q, 0),
                    2 => (54, ppq * 2, ppq),
                    3 => (39, ppq * 2, ppq),
                    _ => (56, ppq, 0),
                };
                let mut t = off;
                while t < region_len {
                    notes.push(engine::Note::new(pitch, t, q, rng.gen_range(60..95)));
                    t += step;
                }
            }
        }
        SessionPlayerKind::BassPlayer => {
            let root_at = |t: u64| chords.iter().take_while(|(ct, _)| *ct <= region_start + t).last().map(|(_, c)| c.bass.unwrap_or(c.root) % 12);
            // Fondamentale non allineata: il basso anticipa i cambi di accordo di un ottavo.
            if !d.align_root {
                let changes: Vec<u64> = chords.iter().filter(|(ct, _)| *ct > region_start && *ct < region_start + region_len).map(|(ct, _)| ct - region_start).collect();
                for n in notes.iter_mut() {
                    if changes.contains(&n.start) && n.start >= ppq / 2 {
                        n.start -= ppq / 2;
                    }
                }
            }
            // Allinea fondamentale: un attacco su ogni cambio di accordo.
            if d.align_root {
                for (ct, c) in chords.iter().filter(|(ct, _)| *ct >= region_start && *ct < region_start + region_len) {
                    let rel = ct - region_start;
                    if !notes.iter().any(|n| n.start == rel) {
                        let pc = c.bass.unwrap_or(c.root) % 12;
                        notes.push(engine::Note::new(28 + (pc + 8) % 12, rel, ppq, 90));
                    }
                }
            }
            // Melodia: note dell'accordo sui movimenti deboli.
            if d.melody == 2 {
                for n in notes.iter_mut().filter(|n| n.start % ppq == 0 && (n.start / ppq) % 2 == 1) {
                    n.pitch = n.pitch.saturating_add(if rng.gen_bool(0.5) { 4 } else { 7 });
                }
            }
            // Ottave.
            let oct_p = [0.0, 0.2, 0.45][d.octaves.min(2) as usize];
            for n in notes.iter_mut() {
                if rng.gen_range(0.0..1.0) < oct_p {
                    n.pitch = n.pitch.saturating_add(12).min(127);
                }
            }
            // Nota più bassa: il registro sale di ottava finché serve.
            for n in notes.iter_mut() {
                while n.pitch < d.lowest_note.min(60) {
                    n.pitch += 12;
                }
            }
            // Fraseggio, muto dinamico e scostamento muto: durate.
            let frac = [0.45, 0.8, 1.0][d.phrasing.min(2) as usize];
            for n in notes.iter_mut() {
                let mut l = (n.length as f32 * frac) as u64;
                if d.dynamic_mute && n.start % ppq != 0 {
                    l = l * 2 / 3;
                    n.velocity = (n.velocity as f32 * 0.85) as u8;
                }
                l = l.saturating_sub(d.mute_offset as u64 * (q / 4));
                n.length = l.max(q / 2);
            }
            // Doppie corde: quinta sopra le fondamentali.
            let mut extra = Vec::new();
            for n in notes.iter().filter(|n| n.start % ppq == 0) {
                if rng.gen_range(0..100u8) < d.double_stops.min(100) {
                    extra.push(engine::Note::new(n.pitch + 7, n.start, n.length, n.velocity.saturating_sub(10)));
                }
            }
            // Note fantasma (dead notes): colpi stoppati sui sedicesimi.
            let mut t = q;
            while t < region_len {
                if t % ppq != 0 && rng.gen_range(0.0..1.0) < d.dead_notes * 0.25 {
                    if let Some(pc) = root_at(t).or(Some(0)) {
                        extra.push(engine::Note::new(28 + (pc + 8) % 12, t, q / 3, 25));
                    }
                }
                t += q;
            }
            // Battute in levare (pickup): un sedicesimo prima del tempo forte.
            if d.pickup_hits {
                for bar in 1..bars {
                    let t = bar * ticks_per_bar - q;
                    if let Some(pc) = root_at(bar * ticks_per_bar) {
                        extra.push(engine::Note::new(28 + (pc + 8) % 12, t, q, 80));
                    }
                }
            }
            notes.extend(extra);
        }
        SessionPlayerKind::KeyboardPlayer => {
            let split = 55u8;
            let mut extra = Vec::new();
            // Mani, voicing, stile della mano sinistra e impostazioni degli stili.
            crate::spstyle::style_pass(sp, &mut notes, region_len, ticks_per_bar, chords, region_start, &mut rng);
            // Abbellimenti: nota superiore preceduta da un'appoggiatura.
            for n in notes.iter().filter(|n| n.pitch >= split && n.start >= q / 2) {
                if rng.gen_range(0.0..1.0) < d.grace_notes * 0.15 {
                    extra.push(engine::Note::new(n.pitch.saturating_sub(2), n.start - q / 2, q / 2, n.velocity.saturating_sub(15)));
                }
            }
            notes.extend(extra);
        }
    }

    if sp.kind != SessionPlayerKind::KeyboardPlayer {
        crate::spstyle::style_pass(sp, &mut notes, region_len, ticks_per_bar, chords, region_start, &mut rng);
    }
    // Basso e tastiere: Ritmo dimezzato/raddoppiato, stacchi a fine frase, swing sugli ottavi.
    if sp.kind != SessionPlayerKind::Drummer {
        let tpb = ticks_per_bar.max(1);
        match d.tempo_mode {
            1 => {
                // Ritmo dimezzato: ogni coppia di battute suona la prima battuta allungata al doppio.
                let mut v = Vec::new();
                for n in &notes {
                    let span = n.start / (tpb * 2) * tpb * 2;
                    let rel = n.start - span;
                    if rel < tpb {
                        let mut m = n.clone();
                        m.start = span + rel * 2;
                        m.length = n.length * 2;
                        v.push(m);
                    }
                }
                notes = v;
            }
            2 => {
                // Ritmo raddoppiato: la battuta compressa nella prima metà e ripetuta.
                let mut v = Vec::new();
                for n in &notes {
                    let bar = n.start / tpb * tpb;
                    let rel = n.start - bar;
                    for k in 0..2 {
                        let mut m = n.clone();
                        m.start = bar + rel / 2 + k * tpb / 2;
                        m.length = (n.length / 2).max(1);
                        v.push(m);
                    }
                }
                notes = v;
            }
            _ => {}
        }
        // Stacchi (Fill Amount): nell'ultimo movimento delle battute di fine frase.
        let phrase = if sp.fills > 0.66 { 2 } else { 4 };
        let bars = region_len / tpb;
        let mut extra = Vec::new();
        for bar in 0..bars {
            if (bar + 1) % phrase != 0 || rng.gen_range(0.0..1.0) >= sp.fills * 1.2 {
                continue;
            }
            let start = bar * tpb + tpb - ppq;
            let next = chords.iter().take_while(|(ct, _)| *ct <= region_start + start + ppq).last().map(|(_, c)| c.bass.unwrap_or(c.root) % 12).unwrap_or(0);
            let steps = (2.0 + sp.d.fill_complexity * 4.0).round() as u64;
            let step = ppq / steps;
            // Le note lunghe che entrano nello stacco vengono accorciate.
            for n in notes.iter_mut().filter(|n| n.start < start && n.start + n.length > start) {
                n.length = start - n.start;
            }
            for i in 0..steps {
                let pitch = if sp.kind == SessionPlayerKind::BassPlayer {
                    // Avvicinamento cromatico alla fondamentale seguente.
                    40 + next as i32 - (steps - i) as i32
                } else {
                    60 + next as i32 + [0, 4, 7, 12, 16, 19][i as usize % 6]
                };
                extra.push(engine::Note::new(pitch.clamp(0, 127) as u8, start + i * step, step, rng.gen_range(70..100)));
            }
        }
        notes.extend(extra);
        if !d.swing_16 && sp.swing > 0.0 {
            let eighth = ppq / 2;
            for n in notes.iter_mut() {
                if n.start % ppq == eighth {
                    n.start += (sp.swing * ppq as f32 * 0.33) as u64;
                }
            }
        }
    }
    // Comuni: swing sui sedicesimi, sensazione (tira/spingi), dinamica e umanizzazione.
    let mean = notes.iter().map(|n| n.velocity as f32).sum::<f32>() / notes.len().max(1) as f32;
    for n in notes.iter_mut() {
        if d.swing_16 && n.start % (q * 2) == q {
            n.start += (sp.swing * q as f32 * 0.66) as u64;
        }
        let shift = (-d.feel * q as f32 * 0.25) as i64;
        let jitter = if d.humanize > 0.0 { rng.gen_range(-1.0..1.0) * d.humanize * q as f32 * 0.12 } else { 0.0 } as i64;
        n.start = (n.start as i64 + shift + jitter).max(0) as u64;
        let v = mean + (n.velocity as f32 - mean) * (0.4 + d.dynamics * 1.2) + if d.humanize > 0.0 { rng.gen_range(-1.0..1.0) * d.humanize * 10.0 } else { 0.0 };
        n.velocity = v.clamp(1.0, 127.0) as u8;
    }
    notes.retain(|n| n.start < region_len);
    for n in &mut notes {
        n.length = n.length.min(region_len - n.start).max(1);
    }
    notes.sort_by_key(|n| (n.start, n.pitch));
    notes.dedup_by(|a, b| a.start == b.start && a.pitch == b.pitch);
    notes
}

fn generate_raw(
    sp: &SessionPlayerParams,
    region_id: u64,
    region_len: u64,
    ticks_per_bar: u64,
    chords: &[(u64, engine::model::ChordSpec)],
    region_start: u64,
) -> Vec<engine::Note> {
    use rand::SeedableRng;
    // Stesso seed, stesse note: "Rigenera" cambia il seed; ogni regione ha la sua variante.
    let mut rng = rand::rngs::StdRng::seed_from_u64(sp.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ region_id);
    let mut notes = Vec::new();
    let ppq = engine::PPQ;
    let bars = (region_len / ticks_per_bar).max(1);

    let bars = bars + u64::from(region_len % ticks_per_bar != 0);
    match sp.kind {
        SessionPlayerKind::Drummer => {
            generate_drum_pattern(&mut notes, sp, bars, ticks_per_bar, ppq, &mut rng);
        }
        SessionPlayerKind::BassPlayer => {
            generate_bass_pattern(&mut notes, sp, bars, ticks_per_bar, ppq, &mut rng, chords, region_start);
        }
        SessionPlayerKind::KeyboardPlayer => {
            generate_keyboard_pattern(&mut notes, sp, bars, ticks_per_bar, ppq, &mut rng, chords, region_start);
        }
    }

    // Nessuna nota oltre la fine della regione (metri diversi da 4/4).
    notes.retain(|n| n.start < region_len);
    for n in &mut notes {
        n.length = n.length.min(region_len - n.start).max(1);
    }
    // Kit di batteria VST: le note General MIDI diventano quelle del kit scelto.
    if sp.kind == SessionPlayerKind::Drummer && !sp.drum_map.is_empty() {
        for n in &mut notes {
            n.pitch = sp.map_drum(n.pitch);
        }
    }
    notes.sort_by_key(|n| (n.start, n.pitch));
    notes
}

fn piece_active(sp: &SessionPlayerParams, name: &str) -> bool {
    sp.pieces.iter().any(|(n, b)| n == name && *b)
}

fn vel(sp: &SessionPlayerParams, rng: &mut impl rand::Rng) -> u8 {
    let base = 40.0 + sp.loudness * 80.0;
    let variation = 10.0;
    (base + rng.gen_range(-variation..variation)).clamp(1.0, 127.0) as u8
}

fn swing_offset(sp: &SessionPlayerParams, beat_in_pair: bool, ppq: u64) -> u64 {
    if beat_in_pair {
        (sp.swing * ppq as f32 * 0.33) as u64
    } else {
        0
    }
}

fn tempo_double(sp: &SessionPlayerParams) -> bool {
    sp.d.tempo_mode == 2
}

/// Caratteristiche del groove ricavate dallo stile.
struct Groove {
    four_on_floor: bool,
    half_time: bool,
    boom_bap: bool,
    trap_rolls: bool,
    offbeat_open_hat: bool,
    ride: bool,
    soft: f32,
    min_swing: f32,
}

fn groove(sp: &SessionPlayerParams) -> Groove {
    let s = sp.style.to_lowercase();
    let has = |k: &str| s.contains(k);
    // Ritmo: Metà / Doppio (scheda Dettagli) cambiano il passo del groove.
    Groove {
        four_on_floor: (has("house") || has("edm") || has("disco") || has("synthpop") || has("80s")) && sp.d.tempo_mode != 1,
        half_time: (has("trap") || has("dubstep") || sp.d.tempo_mode == 1) && sp.d.tempo_mode != 2,
        boom_bap: has("boom bap") || (has("hip hop") && !has("modern")),
        trap_rolls: has("trap"),
        offbeat_open_hat: has("house") || has("disco") || has("edm"),
        ride: has("psychedelic") || has("experimental") || has("neo soul"),
        soft: if has("brush") || has("songwriter") || has("roots") { 0.8 } else { 1.0 },
        min_swing: if has("neo soul") || has("boom bap") || has("roots brush") { 0.35 } else { 0.0 },
    }
}

fn generate_drum_pattern(
    notes: &mut Vec<engine::Note>,
    sp: &SessionPlayerParams,
    bars: u64,
    tpb: u64,
    ppq: u64,
    rng: &mut impl rand::Rng,
) {
    let g = groove(sp);
    let mut sp = sp.clone();
    sp.swing = sp.swing.max(g.min_swing);
    let sp = &sp;
    let eighth = ppq / 2;
    let sixteenth = ppq / 4;
    let complexity = sp.complexity;
    let beats = (tpb / ppq).max(1);
    let soft = |v: u8| ((v as f32 * g.soft) as u8).max(1);
    let percussion = sp.drummer_type == DrummerType::Percussion;
    // Rullante (o clap nel tipo Percussion) sui tempi deboli; in half-time solo sul 3.
    let backbeats: Vec<u64> = if g.half_time && beats >= 4 { vec![2] } else { (0..beats).filter(|b| b % 2 == 1).collect() };

    for bar in 0..bars {
        let b = bar * tpb;
        // Fill nell'ultimo movimento delle battute di fine frase (ogni 4).
        let phrase = if sp.fills > 0.66 { 2 } else { 4 };
        let fill_bar = (bar + 1) % phrase == 0 && rng.gen_range(0.0..1.0) < sp.fills.max(0.05) * 1.2;

        if piece_active(sp, "Kick") && !percussion {
            // Varianti 1–8 del motivo cassa/rullante (numero nella scheda Principale).
            let variant = sp.d.kick_pattern.clamp(1, 8);
            let mut hits: Vec<u64> = if g.four_on_floor {
                (0..beats).map(|k| k * ppq).collect()
            } else if g.boom_bap {
                vec![0, ppq + eighth, ppq * 2 + eighth]
            } else if g.half_time {
                vec![0, ppq + eighth + sixteenth]
            } else {
                (0..beats).filter(|k| k % 2 == 0).map(|k| k * ppq).collect()
            };
            if complexity > 0.5 && !g.four_on_floor && rng.gen_range(0.0..1.0) < complexity - 0.2 {
                hits.push(ppq * (beats - 1) + eighth);
            }
            if complexity > 0.75 && rng.gen_range(0.0..1.0) < 0.5 {
                hits.push(ppq + sixteenth * 3);
            }
            match variant {
                1 => hits.retain(|h| *h == 0),
                2 => hits.push(ppq * 2 + eighth),
                3 => hits.push(eighth * 3),
                4 => hits.retain(|h| *h != ppq * 2),
                6 => hits.push(ppq + eighth),
                7 => hits.extend([eighth, ppq * 2 + sixteenth * 3]),
                8 => hits.extend([ppq * 3, ppq * 3 + eighth]),
                _ => {}
            }
            hits.sort_unstable();
            hits.dedup();
            if tempo_double(sp) {
                hits = (0..beats * 2).map(|k| k * eighth).filter(|k| k % ppq == 0 || variant >= 5).collect();
            }
            for h in hits.into_iter().filter(|h| *h < tpb) {
                let on = b + h + if (h / eighth) % 2 == 1 { swing_offset(sp, true, ppq) } else { 0 };
                notes.push(engine::Note::new(36, on, sixteenth, vel(sp, rng)));
            }
        }

        if piece_active(sp, "Snare") && !percussion {
            for &k in &backbeats {
                if fill_bar && k == beats - 1 {
                    continue;
                }
                notes.push(engine::Note::new(38, b + k * ppq, sixteenth, soft(vel(sp, rng))));
            }
            if tempo_double(sp) {
                for k in 0..beats {
                    notes.push(engine::Note::new(38, b + k * ppq + eighth, sixteenth, soft(vel(sp, rng))));
                }
            }
            // Note fantasma (scheda Dettagli): colpi leggeri sui sedicesimi deboli.
            let mut pos = sixteenth;
            while pos < tpb {
                if pos % ppq != 0 && rng.gen_range(0.0..1.0) < sp.d.ghost * 0.35 * (0.5 + complexity) {
                    notes.push(engine::Note::new(38, b + pos, sixteenth, (vel(sp, rng) / 4).max(1)));
                }
                pos += sixteenth;
            }
        }

        let hat_pitch = if g.ride || piece_active(sp, "Ride") && !piece_active(sp, "HiHat") { 51u8 } else { 42u8 };
        if piece_active(sp, "HiHat") || piece_active(sp, "Ride") {
            // Motivo dei piatti 1–8: semiminime, ottavi, sedicesimi, levare… (la complessità aggiunge varianti).
            let step = match sp.d.cym_pattern.clamp(1, 8) {
                1 => ppq,
                2 | 4 | 5 => if complexity > 0.75 { sixteenth } else { eighth },
                3 | 7 => sixteenth,
                _ => if g.offbeat_open_hat && complexity < 0.5 { eighth } else if complexity > 0.55 { sixteenth } else { eighth },
            };
            let offbeat_only = sp.d.cym_pattern == 4;
            let mut pos = 0;
            let mut s = 0u64;
            while pos < tpb {
                // Swing sulle suddivisioni pari (ottavi o sedicesimi, secondo la griglia).
                let on = b + pos + if s % 2 == 1 { (sp.swing * step as f32 * 0.66) as u64 } else { 0 };
                let off = pos % ppq == eighth;
                let accent = if pos % ppq == 0 { 0i16 } else { -18 };
                let v = soft((vel(sp, rng) as i16 + accent).clamp(1, 127) as u8);
                let pitch = if g.offbeat_open_hat && off { 46 } else if hat_pitch == 42 && complexity > 0.7 && s % 8 == 7 && rng.gen_range(0.0..1.0) < 0.4 { 46 } else { hat_pitch };
                let pitch = if sp.d.cym_pattern == 5 && pos == tpb - eighth { 46 } else { pitch };
                if !(offbeat_only && pos % ppq == 0) {
                    notes.push(engine::Note::new(pitch, on, step.min(sixteenth), v));
                }
                // Rullate di charleston in trentaduesimi (Trap).
                if g.trap_rolls && complexity > 0.4 && pos % ppq == ppq - step && rng.gen_range(0.0..1.0) < complexity * 0.5 {
                    let t32 = sixteenth / 2;
                    for r in 1..(step / t32.max(1)) {
                        notes.push(engine::Note::new(42, on + r * t32, t32, v.saturating_sub(10).max(1)));
                    }
                }
                pos += step;
                s += 1;
            }
        }

        // Percussioni: clap sui tempi deboli (Perc1) e rim in levare (Perc2).
        if piece_active(sp, "Perc1") || percussion {
            for &k in &backbeats {
                notes.push(engine::Note::new(39, b + k * ppq, sixteenth, soft(vel(sp, rng))));
            }
        }
        if piece_active(sp, "Perc2") || percussion {
            let mut pos = eighth;
            while pos < tpb {
                if complexity > 0.4 || pos % ppq == eighth {
                    notes.push(engine::Note::new(37, b + pos + swing_offset(sp, true, ppq), sixteenth, soft((vel(sp, rng) as f32 * 0.8) as u8)));
                }
                pos += if complexity > 0.7 { sixteenth * 3 } else { ppq };
            }
        }

        if fill_bar && (piece_active(sp, "Tom1") || piece_active(sp, "Tom2") || piece_active(sp, "Snare")) {
            let toms: Vec<u8> = match (piece_active(sp, "Tom1"), piece_active(sp, "Tom2")) {
                (true, true) => vec![50, 48, 45, 43],
                (true, false) => vec![50, 48, 47, 45],
                (false, true) => vec![45, 43, 41, 41],
                _ => vec![38, 38, 38, 38],
            };
            let start = b + tpb - ppq;
            // Complessità stacchi: da 2 a 12 colpi nell'ultimo movimento.
            let n = (2.0 + sp.d.fill_complexity * 10.0).round() as u64;
            let step = ppq / n;
            for i in 0..n {
                let p = toms[(i as usize * toms.len()) / n as usize];
                notes.push(engine::Note::new(p, start + i * step, step, vel(sp, rng)));
            }
        }

        if piece_active(sp, "Crash") && (bar == 0 || (bar % 4 == 0 && bar > 0)) {
            notes.push(engine::Note::new(49, b, ppq, vel(sp, rng)));
        }
    }
}

fn chord_at(chords: &[(u64, engine::model::ChordSpec)], abs_tick: u64) -> Option<&engine::model::ChordSpec> {
    chords.iter().take_while(|(t, _)| *t <= abs_tick).last().map(|(_, c)| c)
}

/// Fondamentale (0–11) dell'accordo in `abs_tick` (Do senza accordi).
fn chord_root_at(chords: &[(u64, engine::model::ChordSpec)], abs_tick: u64) -> u8 {
    chord_at(chords, abs_tick).map(|c| c.root % 12).unwrap_or(0)
}

/// Basso dell'accordo (nota dopo la barra, se c'è) in `abs_tick`.
fn chord_bass_at(chords: &[(u64, engine::model::ChordSpec)], abs_tick: u64) -> u8 {
    chord_at(chords, abs_tick).map(|c| c.bass.unwrap_or(c.root) % 12).unwrap_or(0)
}


type Chords = [(u64, engine::model::ChordSpec)];

/// Basso nel registro del basso elettrico (Mi1–Re#2).
fn bass_pitch(pc: u8) -> u8 {
    28 + (pc + 8) % 12
}

fn generate_bass_pattern(
    notes: &mut Vec<engine::Note>,
    sp: &SessionPlayerParams,
    bars: u64,
    tpb: u64,
    ppq: u64,
    rng: &mut impl rand::Rng,
    chords: &Chords,
    region_start: u64,
) {
    let eighth = ppq / 2;
    let sixteenth = ppq / 4;
    let complexity = sp.complexity;
    // Fondamentale (o basso dell'accordo con barra) nel punto indicato, relativo alla regione.
    let root_at = |pos: u64| bass_pitch(chord_bass_at(chords, region_start + pos));
    let fifth_at = |pos: u64| bass_pitch(chord_root_at(chords, region_start + pos)) + 7;

    for bar in 0..bars {
        let b = bar * tpb;
        let beats = (tpb / ppq).max(1);
        let style = sp.style.to_lowercase();
        let walking = style.contains("upright") || style.contains("motown");
        let slap = style.contains("slap");
        if walking && piece_active(sp, "Root") {
            // Basso camminante: fondamentale, nota dell'accordo, quinta e avvicinamento cromatico.
            let mut k = 0;
            while k < beats {
                let pos = b + k * ppq;
                let r = root_at(pos);
                let p = match k % 4 {
                    0 => r,
                    1 => if complexity > 0.4 { r + 4 } else { r },
                    2 => r + 7,
                    _ => {
                        let next = root_at(b + tpb);
                        if rng.gen_bool(0.5) { next + 1 } else { next.saturating_sub(1) }
                    }
                };
                notes.push(engine::Note::new(p, pos, ppq - ppq / 8, vel(sp, rng)));
                k += 1;
            }
            continue;
        }
        if slap && piece_active(sp, "Root") {
            // Disco slap: ottavi alternati fra fondamentale e ottava.
            let mut pos = 0;
            while pos < tpb {
                let r = root_at(b + pos);
                let up = (pos / eighth) % 2 == 1;
                notes.push(engine::Note::new(if up { r + 12 } else { r }, b + pos, eighth - eighth / 4, vel(sp, rng)));
                pos += eighth;
            }
            continue;
        }
        if piece_active(sp, "Root") {
            // Semplice: una nota per battuta; poi sulle metà; poi su ogni movimento (o in ottavi).
            // Pump e Disco: ottavi fissi; Sequenced: sedicesimi; 808: note lunghe.
            let step = if style.contains("808") {
                if complexity < 0.5 { tpb } else { (ppq * 2).min(tpb) }
            } else if style.contains("sequenced") {
                sixteenth
            } else if style.contains("pump") || style.contains("disco") {
                eighth
            } else if complexity < 0.3 { tpb } else if complexity < 0.55 { ppq * 2 } else if complexity < 0.8 { ppq } else { eighth };
            let mut pos = b;
            while pos < b + tpb {
                let on = pos + if (pos / eighth) % 2 == 1 { swing_offset(sp, true, ppq) } else { 0 };
                let len = (step - step / 8).max(sixteenth);
                notes.push(engine::Note::new(root_at(pos), on, len, vel(sp, rng)));
                pos += step;
            }
        }
        if piece_active(sp, "Fifth") && complexity > 0.4 && beats >= 2 {
            let pos = b + ppq * (beats - 1);
            notes.push(engine::Note::new(fifth_at(pos), pos, eighth, vel(sp, rng)));
        }
        if piece_active(sp, "Octave") && complexity > 0.6 && beats >= 4 {
            let pos = b + ppq * 1 + eighth;
            notes.push(engine::Note::new(root_at(pos) + 12, pos + swing_offset(sp, true, ppq), sixteenth, vel(sp, rng)));
        }
        if piece_active(sp, "Chromatic") && complexity > 0.7 && rng.gen_range(0.0..1.0) < 0.5 {
            // Nota di avvicinamento cromatico alla fondamentale della battuta seguente.
            let next = root_at(b + tpb);
            let approach = if rng.gen_bool(0.5) { next + 1 } else { next.saturating_sub(1) };
            notes.push(engine::Note::new(approach, b + tpb - sixteenth, sixteenth, vel(sp, rng)));
        }
    }
}

/// Voci dell'accordo per le tastiere (Do4 circa), al massimo quattro.
fn keyboard_voicing(chords: &Chords, abs: u64) -> Vec<u8> {
    let mut v = match chord_at(chords, abs) {
        Some(c) => {
            let mut c = c.clone();
            c.bass = None;
            c.notes(if c.root % 12 >= 7 { 48 } else { 60 })
        }
        None => vec![60, 64, 67],
    };
    v.sort_unstable();
    v.dedup();
    v.truncate(4);
    v
}

fn generate_keyboard_pattern(
    notes: &mut Vec<engine::Note>,
    sp: &SessionPlayerParams,
    bars: u64,
    tpb: u64,
    ppq: u64,
    rng: &mut impl rand::Rng,
    chords: &Chords,
    region_start: u64,
) {
    let eighth = ppq / 2;
    let complexity = sp.complexity;
    for bar in 0..bars {
        let b = bar * tpb;
        let style = sp.style.to_lowercase();
        let pad = style.contains("pad");
        let arp_style = style.contains("arpegg");
        if piece_active(sp, "Chord") && style.contains("broken") {
            // Accordi spezzati: nota grave sul tempo, le altre in levare.
            let mut pos = 0;
            let mut i = 0usize;
            while pos < tpb {
                let v = keyboard_voicing(chords, region_start + b + pos);
                let len = (ppq / 2).min(tpb - pos);
                if pos % ppq == 0 {
                    notes.push(engine::Note::new(v[0], b + pos, len, vel(sp, rng)));
                } else {
                    for &p in &v[1..] {
                        notes.push(engine::Note::new(p, b + pos + swing_offset(sp, true, ppq), len, vel(sp, rng)));
                    }
                }
                pos += ppq / 2;
                i += 1;
            }
            let _ = i;
        } else if piece_active(sp, "Chord") && style.contains("rhythmic") {
            // Accordi ritmici sincopati (1, 2&, 3&, 4).
            for off in [0, ppq + ppq / 2, ppq * 2 + ppq / 2, ppq * 3] {
                if off >= tpb {
                    continue;
                }
                let len = (ppq / 2).min(tpb - off);
                for p in keyboard_voicing(chords, region_start + b + off) {
                    notes.push(engine::Note::new(p, b + off, len, vel(sp, rng)));
                }
            }
        } else if piece_active(sp, "Chord") && !arp_style {
            let step = if pad { tpb } else if complexity < 0.4 { tpb } else if complexity < 0.7 { (ppq * 2).min(tpb) } else { ppq };
            let mut pos = b;
            while pos < b + tpb {
                let mut v = keyboard_voicing(chords, region_start + pos);
                if style.contains("modulated") && (pos / tpb) % 2 == 1 {
                    // Pad modulato: voce superiore spostata di un'ottava a battute alterne.
                    if let Some(top) = v.last_mut() {
                        *top += 12;
                    }
                }
                let v_vel = if pad { (vel(sp, rng) as f32 * 0.8) as u8 } else { vel(sp, rng) };
                for p in v {
                    notes.push(engine::Note::new(p, pos, step.min(b + tpb - pos), v_vel.max(1)));
                }
                pos += step;
            }
        }
        if piece_active(sp, "Bass") {
            let half = (ppq * 2).min(tpb);
            let mut pos = b;
            while pos < b + tpb {
                let pc = chord_bass_at(chords, region_start + pos);
                notes.push(engine::Note::new(36 + pc, pos, half, vel(sp, rng)));
                if complexity <= 0.4 {
                    break;
                }
                pos += half;
            }
        }
        if (piece_active(sp, "Arpeggio") && complexity > 0.5) || (arp_style && piece_active(sp, "Chord")) {
            let mut pos = b;
            let mut i = 0usize;
            while pos < b + tpb {
                let v = keyboard_voicing(chords, region_start + pos);
                let p = v[i % v.len()] + if (i / v.len()) % 2 == 1 { 12 } else { 0 };
                notes.push(engine::Note::new(p, pos + swing_offset(sp, i % 2 == 1, ppq), eighth, vel(sp, rng)));
                pos += if arp_style && complexity > 0.7 { eighth / 2 } else { eighth };
                i += 1;
            }
        }
        if piece_active(sp, "Melody") && (complexity > 0.6 || style.contains("freely")) && !pad {
            // Note dell'accordo un'ottava sopra, in ottavi nella seconda metà della battuta.
            let start = b + tpb / 2;
            let mut pos = start;
            while pos < b + tpb {
                let v = keyboard_voicing(chords, region_start + pos);
                if rng.gen_range(0.0..1.0) < 0.6 {
                    let p = v[rng.gen_range(0..v.len())] + 12;
                    notes.push(engine::Note::new(p, pos, eighth, vel(sp, rng)));
                }
                pos += eighth;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::model::{SessionPlayerKind as K, SessionPlayerParams};

    fn sp(kind: K) -> SessionPlayerParams {
        let mut p = SessionPlayerParams { kind, complexity: 0.9, ..Default::default() };
        p.pieces = crate::sessionplayer::default_pieces(&p);
        p
    }

    #[test]
    fn stesso_seed_stesse_note() {
        let tpb = engine::PPQ * 4;
        let a = generate_notes(&sp(K::Drummer), 7, tpb * 8, tpb, &[], 0);
        let b = generate_notes(&sp(K::Drummer), 7, tpb * 8, tpb, &[], 0);
        assert_eq!(a, b);
        let mut p = sp(K::Drummer);
        p.seed += 1;
        assert_ne!(a, generate_notes(&p, 7, tpb * 8, tpb, &[], 0));
    }

    #[test]
    fn note_dentro_la_regione_anche_in_3_4() {
        let tpb = engine::PPQ * 3;
        let len = tpb * 4 + engine::PPQ;
        for k in [K::Drummer, K::BassPlayer, K::KeyboardPlayer] {
            let n = generate_notes(&sp(k), 1, len, tpb, &[], 0);
            assert!(!n.is_empty());
            assert!(n.iter().all(|n| n.start + n.length <= len), "{k:?}");
        }
    }

    #[test]
    fn tastiere_seguono_accordo_minore() {
        let tpb = engine::PPQ * 4;
        let am = engine::model::parse_chord_spec("Am").unwrap();
        let mut p = sp(K::KeyboardPlayer);
        p.complexity = 0.1;
        let n = generate_notes(&p, 1, tpb, tpb, &[(0, am)], 0);
        let pcs: Vec<u8> = n.iter().map(|n| n.pitch % 12).collect();
        assert!(pcs.contains(&0) && pcs.contains(&9) && pcs.contains(&4), "{pcs:?}");
        assert!(!pcs.contains(&1), "{pcs:?}");
    }

    #[test]
    fn basso_segue_la_fondamentale() {
        let tpb = engine::PPQ * 4;
        let f = engine::model::parse_chord_spec("F").unwrap();
        let mut p = sp(K::BassPlayer);
        p.complexity = 0.1;
        let n = generate_notes(&p, 1, tpb, tpb, &[(0, f)], 0);
        assert!(n.iter().all(|n| n.pitch % 12 == 5), "{:?}", n.iter().map(|n| n.pitch).collect::<Vec<_>>());
    }

    /// Ogni manopola e parametro del Session Player deve cambiare le note generate.
    #[test]
    fn ogni_parametro_ha_effetto() {
        let tpb = engine::PPQ * 4;
        let ch: Vec<(u64, engine::model::ChordSpec)> = ["C", "G", "Am", "F"].iter().enumerate().map(|(k, n)| (k as u64 * tpb * 2, engine::model::parse_chord_spec(n).unwrap())).collect();
        let mut dead = Vec::new();
        for kind in [K::Drummer, K::BassPlayer, K::KeyboardPlayer] {
            let base = sp(kind);
            let genr = |p: &SessionPlayerParams| generate_notes(p, 7, tpb * 8, tpb, &ch, 0);
            let b = genr(&base);
            let mut check = |name: &str, f: &dyn Fn(&mut SessionPlayerParams)| {
                let mut p = base.clone();
                f(&mut p);
                if genr(&p) == b {
                    dead.push(format!("{kind:?}: {name}"));
                }
            };
            check("complexity", &|p| p.complexity = 0.1);
            check("loudness", &|p| p.loudness = 0.1);
            check("fills", &|p| p.fills = 1.0);
            check("swing", &|p| p.swing = 0.9);
            check("feel", &|p| p.d.feel = 0.9);
            check("dynamics", &|p| p.d.dynamics = 0.9);
            check("humanize", &|p| p.d.humanize = 0.9);
            check("tempo_mode", &|p| p.d.tempo_mode = 2);
            match kind {
                K::Drummer => {
                    check("fill_complexity", &|p| { p.fills = 1.0; p.d.fill_complexity = 1.0; });
                    check("swing_16", &|p| { p.swing = 0.8; p.d.swing_16 = !p.d.swing_16; });
                    check("cym_pattern", &|p| p.d.cym_pattern = 0);
                    check("kick_pattern", &|p| p.d.kick_pattern = 1);
                    check("ghost", &|p| p.d.ghost = 1.0);
                    check("snare", &|p| p.d.snare = 1);
                    check("percussion", &|p| p.d.percussion = 2);
                    check("hihat", &|p| p.d.hihat = 2);
                    check("cymbals", &|p| p.d.cymbals = [true, true, true]);
                }
                K::BassPlayer => {
                    check("melody", &|p| p.d.melody = 2);
                    check("octaves", &|p| p.d.octaves = 2);
                    check("phrasing", &|p| p.d.phrasing = 2);
                    check("lowest_note", &|p| p.d.lowest_note = 40);
                    check("dead_notes", &|p| p.d.dead_notes = 1.0);
                    check("slides", &|p| p.d.slides = 1.0);
                    check("pickup_hits", &|p| p.d.pickup_hits = !p.d.pickup_hits);
                    check("dynamic_mute", &|p| p.d.dynamic_mute = !p.d.dynamic_mute);
                    check("align_root", &|p| p.d.align_root = !p.d.align_root);
                    check("double_stops", &|p| p.d.double_stops = 80);
                    check("mute_offset", &|p| { p.d.dynamic_mute = true; p.d.mute_offset = 3; });
                }
                _ => {
                    check("left_hand", &|p| p.d.left_hand = !p.d.left_hand);
                    check("right_hand", &|p| p.d.right_hand = !p.d.right_hand);
                    check("lh_voicing", &|p| p.d.lh_voicing = 2);
                    check("lh_style", &|p| p.d.lh_style = 2);
                    check("rh_voicing", &|p| p.d.rh_voicing = 2);
                    check("rh_movement", &|p| p.d.rh_movement = 2);
                    check("grace_notes", &|p| p.d.grace_notes = 1.0);
                }
            }
        }
        assert!(dead.is_empty(), "parametri senza effetto: {dead:?}");
    }

    #[test]
    fn mappatura_kit_vst_rimappa_le_note() {
        let tpb = engine::PPQ * 4;
        let len = tpb * 4;
        // Kit che vuole cassa 60, rullante 62, charleston 64.
        let mut p = sp(K::Drummer);
        p.d.snare = 1; // centro: il rullante resta 38 e viene rimappato
        p.drum_map = vec![(36, 60), (38, 62), (42, 64)];
        let n = generate_notes(&p, 5, len, tpb, &[], 0);
        assert!(n.iter().all(|x| ![36, 38, 42].contains(&x.pitch)), "le note General MIDI non devono restare");
        assert!(n.iter().any(|x| x.pitch == 60), "la cassa deve finire sulla nota del kit");
        assert!(n.iter().any(|x| x.pitch == 62), "il rullante deve finire sulla nota del kit");
        assert!(n.iter().any(|x| x.pitch == 64), "il charleston deve finire sulla nota del kit");
        // Senza mappatura (o dopo il ripristino) restano le note General MIDI.
        let mut q = sp(K::Drummer);
        q.d.snare = 1;
        assert!(generate_notes(&q, 5, len, tpb, &[], 0).iter().any(|x| x.pitch == 36));
        q.drum_map = vec![(36, 60)];
        q.set_drum_target(36, 36);
        assert!(q.drum_map.is_empty(), "la voce che torna uguale si toglie");
        assert_eq!(q.drum_target(36), 36);
    }
}
