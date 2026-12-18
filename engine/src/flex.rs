//! Elaborazioni "flex" fuori tempo reale: time stretch (WSOLA), pitch shift, rilevamento
//! dell'altezza (YIN), segmentazione in note (per il Flex Pitch) e rilevamento del tempo
//! (equivalente di Smart Tempo). Tutto calcolato in background dall'interfaccia.

use crate::audiofile::AudioData;

/// Somma dei canali (mono) per le analisi.
pub fn mono(data: &AudioData) -> Vec<f32> {
    let n = data.frames();
    let k = data.channels.len().max(1) as f32;
    (0..n).map(|i| data.channels.iter().map(|c| c[i]).sum::<f32>() / k).collect()
}

fn hann(n: usize) -> Vec<f32> {
    (0..n).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos()).collect()
}

/// Time stretch WSOLA: `ratio` > 1 allunga (più lento), < 1 accorcia. L'altezza resta uguale.
/// Gli spostamenti di allineamento sono calcolati sulla somma dei canali e applicati a tutti,
/// così l'immagine stereo resta coerente.
pub fn stretch_wsola(data: &AudioData, ratio: f64) -> AudioData {
    let ratio = ratio.clamp(0.1, 10.0);
    if (ratio - 1.0).abs() < 1e-6 {
        return data.clone();
    }
    let sr = data.sample_rate.max(1) as f64;
    let n_in = data.frames();
    let win_len = ((sr * 0.04) as usize).max(256) & !1;
    let hs = win_len / 2;
    let tol = win_len / 4;
    let win = hann(win_len);
    let m = mono(data);
    let out_len = (n_in as f64 * ratio).round() as usize;
    let mut out: Vec<Vec<f32>> = vec![vec![0.0; out_len + win_len]; data.channels.len()];
    let mut norm = vec![0.0f32; out_len + win_len];
    // Versione decimata per la ricerca grossolana della correlazione.
    const DEC: usize = 4;
    let md: Vec<f32> = m.chunks(DEC).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect();
    let corr_len = win_len / 2;
    let mut prev_in: Option<usize> = None;
    let mut out_pos = 0usize;
    while out_pos < out_len {
        let nominal = (out_pos as f64 / ratio) as isize;
        let best = match prev_in {
            None => nominal.max(0) as usize,
            Some(p) => {
                // Modello: il proseguimento naturale del segmento precedente.
                let tmpl = p + hs;
                let lo = (nominal - tol as isize).max(0) as usize;
                let hi = ((nominal + tol as isize).max(0) as usize).min(n_in.saturating_sub(corr_len + 1));
                if tmpl + corr_len >= n_in || lo >= hi {
                    nominal.clamp(0, n_in as isize) as usize
                } else {
                    // Ricerca grossolana sul segnale decimato.
                    let (tl, cl) = (tmpl / DEC, corr_len / DEC);
                    let mut best = lo;
                    let mut best_c = f32::MIN;
                    let mut c = lo / DEC;
                    while c * DEC <= hi {
                        if c + cl < md.len() && tl + cl < md.len() {
                            let s: f32 = (0..cl).map(|i| md[tl + i] * md[c + i]).sum();
                            if s > best_c {
                                best_c = s;
                                best = c * DEC;
                            }
                        }
                        c += 1;
                    }
                    // Rifinitura a campione singolo.
                    let a = best.saturating_sub(DEC).max(lo);
                    let b = (best + DEC).min(hi);
                    let mut fine = best;
                    let mut fine_c = f32::MIN;
                    for c in a..=b {
                        if c + corr_len < n_in {
                            let s: f32 = (0..corr_len).step_by(2).map(|i| m[tmpl + i] * m[c + i]).sum();
                            if s > fine_c {
                                fine_c = s;
                                fine = c;
                            }
                        }
                    }
                    fine
                }
            }
        };
        if best >= n_in {
            break;
        }
        for (ci, ch) in data.channels.iter().enumerate() {
            let o = &mut out[ci];
            for i in 0..win_len {
                let src = best + i;
                if src >= n_in {
                    break;
                }
                o[out_pos + i] += ch[src] * win[i];
            }
        }
        for i in 0..win_len {
            norm[out_pos + i] += win[i];
        }
        prev_in = Some(best);
        out_pos += hs;
    }
    for ch in &mut out {
        for (v, w) in ch.iter_mut().zip(norm.iter()) {
            if *w > 1e-3 {
                *v /= w;
            }
        }
        ch.truncate(out_len);
    }
    AudioData { sample_rate: data.sample_rate, channels: out }
}

/// Ricampiona di un fattore (`factor` > 1 accorcia e alza). Interpolazione cubica.
pub fn resample(ch: &[f32], factor: f64) -> Vec<f32> {
    let n = ch.len();
    if n == 0 {
        return Vec::new();
    }
    let out_len = ((n as f64) / factor).round().max(1.0) as usize;
    let at = |i: isize| -> f32 { ch[i.clamp(0, n as isize - 1) as usize] };
    (0..out_len)
        .map(|j| {
            let x = j as f64 * factor;
            let i = x.floor() as isize;
            let t = (x - i as f64) as f32;
            let (y0, y1, y2, y3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
            // Catmull-Rom.
            0.5 * ((2.0 * y1) + (-y0 + y2) * t + (2.0 * y0 - 5.0 * y1 + 4.0 * y2 - y3) * t * t + (-y0 + 3.0 * y1 - 3.0 * y2 + y3) * t * t * t)
        })
        .collect()
}

/// Time stretch predefinito (modalità Polifonica).
pub fn stretch(data: &AudioData, ratio: f64) -> AudioData {
    stretch_pv(data, ratio, 4096)
}

/// Pitch shift in centesimi mantenendo la durata (stretch + ricampionamento).
/// Sposta anche le formanti: per le voci si usa `psola`.
pub fn pitch_shift(data: &AudioData, cents: f64) -> AudioData {
    if cents.abs() < 0.5 {
        return data.clone();
    }
    let f = 2f64.powf(cents / 1200.0);
    let s = stretch(data, f);
    let n = data.frames();
    let channels = s
        .channels
        .iter()
        .map(|c| {
            let mut r = resample(c, f);
            r.resize(n, 0.0);
            r
        })
        .collect();
    AudioData { sample_rate: data.sample_rate, channels }
}

// ------------------------------------------------------------------ altezza (YIN)

/// Analisi dell'altezza: un valore ogni `hop` campioni.
#[derive(Clone, Debug)]
pub struct PitchTrack {
    pub hop: usize,
    /// Frequenza fondamentale (0 = non intonato).
    pub f0: Vec<f32>,
    pub rms: Vec<f32>,
}

/// Rilevamento della fondamentale con l'algoritmo YIN (monofonico).
pub fn detect_pitch(samples: &[f32], sr: u32) -> PitchTrack {
    let sr_f = sr.max(1) as f32;
    let win = ((sr_f * 0.046) as usize).max(512);
    let hop = (win / 4).max(64);
    let max_lag = ((sr_f / 60.0) as usize).min(win - 1); // fino a 60 Hz
    let min_lag = ((sr_f / 1500.0) as usize).max(2);
    let mut f0 = Vec::new();
    let mut rms = Vec::new();
    let mut d = vec![0.0f32; max_lag + 1];
    let mut pos = 0;
    while pos + win + max_lag < samples.len() {
        let frame = &samples[pos..pos + win + max_lag];
        let e = (frame[..win].iter().map(|v| v * v).sum::<f32>() / win as f32).sqrt();
        rms.push(e);
        // Funzione differenza.
        for (tau, dv) in d.iter_mut().enumerate().skip(1) {
            let mut s = 0.0;
            for i in (0..win).step_by(2) {
                let x = frame[i] - frame[i + tau];
                s += x * x;
            }
            *dv = s;
        }
        // Differenza normalizzata cumulativa.
        let mut acc = 0.0;
        d[0] = 1.0;
        for tau in 1..=max_lag {
            acc += d[tau];
            d[tau] = if acc > 0.0 { d[tau] * tau as f32 / acc } else { 1.0 };
        }
        let mut found = 0.0;
        if e > 0.005 {
            let mut tau = min_lag;
            while tau < max_lag {
                if d[tau] < 0.15 {
                    while tau + 1 < max_lag && d[tau + 1] < d[tau] {
                        tau += 1;
                    }
                    // Interpolazione parabolica.
                    let (a, b, c) = (d[tau - 1], d[tau], d[tau + 1]);
                    let den = a - 2.0 * b + c;
                    let shift = if den.abs() > 1e-9 { 0.5 * (a - c) / den } else { 0.0 };
                    found = sr_f / (tau as f32 + shift);
                    break;
                }
                tau += 1;
            }
        }
        f0.push(found);
        pos += hop;
    }
    PitchTrack { hop, f0, rms }
}

pub fn hz_to_midi(f: f32) -> f32 {
    69.0 + 12.0 * (f / 440.0).log2()
}

/// Nota rilevata per il Flex Pitch: campioni [start, end) e altezza media (MIDI frazionario).
#[derive(Clone, Debug, PartialEq)]
pub struct PitchNote {
    pub start: usize,
    pub end: usize,
    pub pitch: f32,
}

/// Raggruppa l'analisi YIN in note stabili.
pub fn segment_notes(track: &PitchTrack, min_ms: f32, sr: u32) -> Vec<PitchNote> {
    let min_frames = ((min_ms / 1000.0 * sr as f32) / track.hop as f32).ceil().max(1.0) as usize;
    let mut notes = Vec::new();
    let mut cur: Option<(usize, Vec<f32>)> = None;
    let flush = |cur: &mut Option<(usize, Vec<f32>)>, end: usize, notes: &mut Vec<PitchNote>| {
        if let Some((s, ps)) = cur.take() {
            if ps.len() >= min_frames {
                let mut v = ps.clone();
                v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                notes.push(PitchNote { start: s * track.hop, end: end * track.hop, pitch: v[v.len() / 2] });
            }
        }
    };
    for (i, &f) in track.f0.iter().enumerate() {
        if f <= 0.0 {
            flush(&mut cur, i, &mut notes);
            continue;
        }
        let m = hz_to_midi(f);
        match &mut cur {
            Some((_, ps)) => {
                let mut v = ps.clone();
                v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                let med = v[v.len() / 2];
                if (m - med).abs() > 0.6 {
                    flush(&mut cur, i, &mut notes);
                    cur = Some((i, vec![m]));
                } else {
                    ps.push(m);
                }
            }
            None => cur = Some((i, vec![m])),
        }
    }
    let n = track.f0.len();
    flush(&mut cur, n, &mut notes);
    notes
}

/// Note dopo i tagli (Forbici) e le unioni (Colla) dell'utente: `cuts` divide la nota che li
/// contiene; `merges` unisce la nota che inizia lì (entro un passo d'analisi) alla precedente.
/// L'altezza di ogni nota risultante è la mediana dell'analisi nel suo intervallo.
pub fn resegment(track: &PitchTrack, notes: &[PitchNote], cuts: &[u64], merges: &[u64]) -> Vec<PitchNote> {
    if cuts.is_empty() && merges.is_empty() {
        return notes.to_vec();
    }
    let hop = track.hop.max(1);
    let median = |a: usize, b: usize| -> f32 {
        let mut v: Vec<f32> = track.f0[(a / hop).min(track.f0.len())..(b / hop).min(track.f0.len())].iter().filter(|f| **f > 0.0).map(|f| hz_to_midi(*f)).collect();
        if v.is_empty() {
            return 0.0;
        }
        v.sort_by(|x, y| x.total_cmp(y));
        v[v.len() / 2]
    };
    let mut out: Vec<PitchNote> = Vec::new();
    for n in notes {
        let mut pts: Vec<usize> = cuts.iter().map(|c| *c as usize).filter(|&c| c > n.start + hop && c + hop < n.end).collect();
        pts.sort_unstable();
        let mut s = n.start;
        for c in pts.into_iter().chain(std::iter::once(n.end)) {
            out.push(PitchNote { start: s, end: c, pitch: if c == n.end && s == n.start { n.pitch } else { median(s, c) } });
            s = c;
        }
    }
    let mut merged: Vec<PitchNote> = Vec::new();
    for n in out {
        if let Some(prev) = merged.last_mut() {
            if merges.iter().any(|m| (*m as usize).abs_diff(n.start) <= hop) {
                prev.end = n.end;
                prev.pitch = median(prev.start, prev.end);
                continue;
            }
        }
        merged.push(n);
    }
    merged
}

/// Applica uno spostamento d'altezza (centesimi) a ogni nota, con dissolvenze incrociate ai bordi.
pub fn flex_pitch(data: &AudioData, edits: &[(usize, usize, f64)]) -> AudioData {
    let mut out = data.clone();
    let sr = data.sample_rate as f64;
    let margin = (sr * 0.012) as usize;
    let n = data.frames();
    for &(s, e, cents) in edits {
        if cents.abs() < 0.5 || e <= s || s >= n {
            continue;
        }
        let a = s.saturating_sub(margin);
        let b = (e + margin).min(n);
        let part = AudioData { sample_rate: data.sample_rate, channels: data.channels.iter().map(|c| c[a..b].to_vec()).collect() };
        let shifted = pitch_shift(&part, cents);
        for (ci, ch) in out.channels.iter_mut().enumerate() {
            for i in a..b {
                let k = i - a;
                // Peso: 0 → 1 nella prima zona di margine, 1 → 0 nell'ultima.
                let w = if i < s {
                    k as f32 / (s - a).max(1) as f32
                } else if i >= e {
                    (b - i) as f32 / (b - e).max(1) as f32
                } else {
                    1.0
                };
                ch[i] = ch[i] * (1.0 - w) + shifted.channels[ci][k] * w;
            }
        }
    }
    out
}

// ------------------------------------------------------------------ tempo (Smart Tempo)

/// Risultato del rilevamento del tempo: BPM e posizione del primo battito (in campioni).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TempoEstimate {
    pub bpm: f64,
    pub first_beat: usize,
    /// Affidabilità 0..1.
    pub confidence: f32,
}

/// Inviluppo degli attacchi (flusso di energia a bande, semirettificato).
fn onset_envelope(samples: &[f32], hop: usize) -> Vec<f32> {
    // Due bande: tutto il segnale e la parte alta (differenza prima), utile per charleston e rullante.
    let mut env = Vec::with_capacity(samples.len() / hop + 1);
    let mut prev = (0.0f32, 0.0f32);
    let mut i = 0;
    let mut last = 0.0f32;
    while i + hop <= samples.len() {
        let (mut lo, mut hi) = (0.0f32, 0.0f32);
        for &v in &samples[i..i + hop] {
            lo += v * v;
            let d = v - last;
            hi += d * d;
            last = v;
        }
        let (lo, hi) = ((lo + 1e-9).ln(), (hi + 1e-9).ln());
        let flux = (lo - prev.0).max(0.0) + (hi - prev.1).max(0.0);
        prev = (lo, hi);
        env.push(flux);
        i += hop;
    }
    // Toglie la media mobile per tenere solo i picchi.
    let w = 8;
    let avg: Vec<f32> = (0..env.len())
        .map(|k| {
            let a = k.saturating_sub(w);
            let b = (k + w + 1).min(env.len());
            env[a..b].iter().sum::<f32>() / (b - a) as f32
        })
        .collect();
    env.iter().zip(avg).map(|(e, a)| (e - a).max(0.0)).collect()
}

/// Stima il tempo di un file audio (60–200 BPM) e la fase del battito.
pub fn detect_tempo(data: &AudioData) -> Option<TempoEstimate> {
    let sr = data.sample_rate as f64;
    let m = mono(data);
    if m.len() < (sr * 2.0) as usize {
        return None;
    }
    let hop = 256usize;
    let env = onset_envelope(&m, hop);
    let fps = sr / hop as f64;
    let lag_of = |bpm: f64| fps * 60.0 / bpm;
    let (min_lag, max_lag) = (lag_of(200.0).floor() as usize, lag_of(60.0).ceil() as usize);
    if env.len() <= max_lag * 2 {
        return None;
    }
    // Autocorrelazione dell'inviluppo, con una preferenza morbida intorno ai 120 BPM.
    let ac = |lag: usize| -> f32 { env.iter().zip(env[lag..].iter()).map(|(a, b)| a * b).sum::<f32>() };
    let mut best = (0usize, f32::MIN);
    let mut total = 0.0f32;
    for lag in min_lag..=max_lag {
        let bpm = fps * 60.0 / lag as f64;
        let weight = (-0.5 * ((bpm / 120.0).log2() / 0.9).powi(2)).exp() as f32;
        // Somma anche il doppio del periodo: rafforza la periodicità vera.
        let v = (ac(lag) + 0.5 * if lag * 2 < env.len() { ac(lag * 2) } else { 0.0 }) * weight;
        total += v.max(0.0);
        if v > best.1 {
            best = (lag, v);
        }
    }
    if best.1 <= 0.0 {
        return None;
    }
    // Rifinitura frazionaria del periodo (parabola sui vicini).
    let l = best.0;
    let (a, b, c) = (ac(l - 1), ac(l), ac(l + 1));
    let den = a - 2.0 * b + c;
    let frac = if den.abs() > 1e-9 { (0.5 * (a - c) / den).clamp(-0.5, 0.5) } else { 0.0 };
    let period = l as f64 + frac as f64;
    let mut bpm = fps * 60.0 / period;
    // Arrotonda ai centesimi di BPM, e all'intero se molto vicino.
    if (bpm - bpm.round()).abs() < 0.15 {
        bpm = bpm.round();
    }
    // Fase: la posizione che somma più attacchi sui battiti.
    let mut best_phase = (0usize, f32::MIN);
    for ph in 0..l {
        let mut s = 0.0;
        let mut k = ph as f64;
        while (k as usize) < env.len() {
            s += env[k as usize];
            k += period;
        }
        if s > best_phase.1 {
            best_phase = (ph, s);
        }
    }
    let confidence = (best.1 / (total / (max_lag - min_lag + 1) as f32).max(1e-9) / 4.0).clamp(0.0, 1.0);
    Some(TempoEstimate { bpm, first_beat: best_phase.0 * hop, confidence })
}

/// Stima di loop per l'importazione: tempo costante, primo battito (downbeat) e numero di battute.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoopEstimate {
    pub bpm: f64,
    /// Primo battito in campioni.
    pub first_beat: usize,
    /// Numero di battute (4/4) se il file è un loop.
    pub bars: f64,
    /// Vero se la durata è compatibile con un numero intero di battute.
    pub is_loop: bool,
    pub confidence: f32,
}

/// Rileva se un file importato è un loop (come il rilevamento dei loop di Smart Tempo): la durata
/// deve corrispondere a un numero intero di battute al tempo stimato, con buona affidabilità.
pub fn detect_loop(data: &AudioData) -> Option<LoopEstimate> {
    let e = detect_tempo(data)?;
    if e.confidence < 0.35 {
        return None;
    }
    let sr = data.sample_rate.max(1) as f64;
    let len = data.frames() as f64;
    let beat = sr * 60.0 / e.bpm;
    if beat <= 1.0 {
        return None;
    }
    let beats = len / beat;
    let beats_round = beats.round();
    if beats_round < 8.0 {
        // Meno di due battute: non è un loop musicale affidabile.
        return None;
    }
    let err = (beats - beats_round).abs() / beats_round;
    // Un loop musicale dura un numero intero di battute (multiplo di 4 battiti in 4/4).
    let is_loop = err < 0.03 && (beats_round as i64) % 4 == 0;
    Some(LoopEstimate { bpm: e.bpm, first_beat: e.first_beat, bars: beats_round / 4.0, is_loop, confidence: e.confidence })
}

/// Picco assoluto (per la normalizzazione).
pub fn peak(data: &AudioData, from: usize, to: usize) -> f32 {
    data.channels.iter().map(|c| c[from.min(c.len())..to.min(c.len())].iter().fold(0.0f32, |a, v| a.max(v.abs()))).fold(0.0, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f32, secs: f32, sr: u32) -> AudioData {
        let n = (secs * sr as f32) as usize;
        AudioData { sample_rate: sr, channels: vec![(0..n).map(|i| (i as f32 / sr as f32 * freq * std::f32::consts::TAU).sin() * 0.5).collect()] }
    }

    fn zero_cross_freq(x: &[f32], sr: u32) -> f32 {
        let c = x.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        c as f32 / (x.len() as f32 / sr as f32)
    }

    #[test]
    fn stretch_keeps_pitch_and_changes_length() {
        let s = sine(440.0, 2.0, 44100);
        for ratio in [0.75, 1.5] {
            let o = stretch(&s, ratio);
            assert_eq!(o.frames(), (s.frames() as f64 * ratio).round() as usize);
            let mid = &o.channels[0][8820..o.frames() - 8820];
            let f = zero_cross_freq(mid, 44100);
            assert!((f - 440.0).abs() < 6.0, "ratio {ratio}: {f}");
            let rms = (mid.iter().map(|v| v * v).sum::<f32>() / mid.len() as f32).sqrt();
            assert!((rms - 0.3535).abs() < 0.05, "rms {rms}");
        }
    }

    #[test]
    fn pitch_shift_octave_and_yin() {
        let s = sine(220.0, 1.5, 44100);
        let o = pitch_shift(&s, 1200.0);
        assert_eq!(o.frames(), s.frames());
        let t = detect_pitch(&o.channels[0], 44100);
        let mid: Vec<f32> = t.f0[5..t.f0.len() - 5].to_vec();
        let avg = mid.iter().sum::<f32>() / mid.len() as f32;
        assert!((avg - 440.0).abs() < 4.0, "{avg}");
        let t0 = detect_pitch(&s.channels[0], 44100);
        assert!((t0.f0[10] - 220.0).abs() < 1.0, "{}", t0.f0[10]);
    }

    #[test]
    fn notes_are_segmented_and_flex_pitch_moves_one() {
        let sr = 44100;
        let mut a = sine(220.0, 0.5, sr).channels[0].clone();
        a.extend(vec![0.0; (sr / 10) as usize]);
        a.extend(sine(330.0, 0.5, sr).channels[0].iter());
        let data = AudioData { sample_rate: sr, channels: vec![a] };
        let notes = segment_notes(&detect_pitch(&data.channels[0], sr), 60.0, sr);
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!((notes[0].pitch - hz_to_midi(220.0)).abs() < 0.2);
        assert!((notes[1].pitch - hz_to_midi(330.0)).abs() < 0.2);
        // Seconda nota un semitono sotto.
        let out = flex_pitch(&data, &[(notes[1].start, notes[1].end, -100.0)]);
        let n2 = segment_notes(&detect_pitch(&out.channels[0], sr), 60.0, sr);
        assert!((n2[0].pitch - notes[0].pitch).abs() < 0.2);
        assert!((n2.last().unwrap().pitch - (notes[1].pitch - 1.0)).abs() < 0.25, "{n2:?}");
    }

    #[test]
    fn tempo_of_click_track() {
        for bpm in [96.0f64, 120.0, 140.0] {
            let sr = 44100u32;
            let n = sr as usize * 12;
            let period = sr as f64 * 60.0 / bpm;
            let mut x = vec![0.0f32; n];
            let off = 5000usize;
            let mut k = 0;
            loop {
                let p = off + (k as f64 * period) as usize;
                if p + 2000 >= n {
                    break;
                }
                for i in 0..2000 {
                    let env = (-(i as f32) / 300.0).exp();
                    x[p + i] += env * ((i as f32 * 0.3).sin() + if k % 4 == 0 { 0.5 } else { 0.0 });
                }
                k += 1;
            }
            let e = detect_tempo(&AudioData { sample_rate: sr, channels: vec![x] }).unwrap();
            assert!((e.bpm - bpm).abs() < 0.6, "{bpm}: {e:?}");
            assert!((e.first_beat as i64 - off as i64).abs() < 600, "{e:?}");
        }
    }
}

// ------------------------------------------------------------------ phase vocoder (Polifonico)

use rustfft::FftPlanner;
use rustfft::num_complex::Complex32;

/// Time stretch con phase vocoder a fase bloccata sui picchi (identity phase locking) e
/// riallineamento delle fasi sugli attacchi: adatto a strumenti polifonici e mix.
/// `n` è la dimensione della FFT (potenza di 2): 4096 = polifonico, 1024 = ritmico.
pub fn stretch_pv(data: &AudioData, ratio: f64, n: usize) -> AudioData {
    let ratio = ratio.clamp(0.1, 10.0);
    if (ratio - 1.0).abs() < 1e-6 {
        return data.clone();
    }
    let n = n.max(256);
    let hs = n / 4; // salto di sintesi
    let ha = hs as f64 / ratio; // salto di analisi
    let n_in = data.frames();
    let out_len = (n_in as f64 * ratio).round() as usize;
    let win = hann(n);
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(n);
    let ifft = planner.plan_fft_inverse(n);
    let bins = n / 2 + 1;
    let frames = (out_len / hs) + 2;
    // Attacchi: flusso spettrale sulla somma dei canali (calcolato una volta).
    let m = mono(data);
    let mut transient = vec![false; frames];
    {
        let mut prev = vec![0.0f32; bins];
        let mut flux = Vec::with_capacity(frames);
        let mut buf = vec![Complex32::new(0.0, 0.0); n];
        for f in 0..frames {
            let pos = (f as f64 * ha) as isize - (n / 2) as isize;
            for i in 0..n {
                let k = pos + i as isize;
                let v = if k >= 0 && (k as usize) < n_in { m[k as usize] } else { 0.0 };
                buf[i] = Complex32::new(v * win[i], 0.0);
            }
            fft.process(&mut buf);
            let mut fl = 0.0;
            for b in 0..bins {
                let mag = buf[b].norm();
                fl += (mag - prev[b]).max(0.0);
                prev[b] = mag;
            }
            flux.push(fl);
        }
        for f in 2..frames {
            let a = f.saturating_sub(8);
            let mean = flux[a..f].iter().sum::<f32>() / (f - a) as f32;
            if flux[f] > mean * 2.2 + 1e-3 && flux[f] >= flux[f - 1] && (f + 1 >= frames || flux[f] >= flux[f + 1]) {
                transient[f] = true;
            }
        }
    }
    let mut out_ch = Vec::with_capacity(data.channels.len());
    for ch in &data.channels {
        let mut out = vec![0.0f32; out_len + n];
        let mut norm = vec![0.0f32; out_len + n];
        let mut prev_phase = vec![0.0f32; bins];
        let mut syn_phase = vec![0.0f32; bins];
        let mut buf = vec![Complex32::new(0.0, 0.0); n];
        let mut mag = vec![0.0f32; bins];
        let mut ph = vec![0.0f32; bins];
        for f in 0..frames {
            let pos = (f as f64 * ha) as isize - (n / 2) as isize;
            for i in 0..n {
                let k = pos + i as isize;
                let v = if k >= 0 && (k as usize) < n_in { ch[k as usize] } else { 0.0 };
                buf[i] = Complex32::new(v * win[i], 0.0);
            }
            fft.process(&mut buf);
            for b in 0..bins {
                mag[b] = buf[b].norm();
                ph[b] = buf[b].arg();
            }
            if f == 0 || transient[f] {
                // Primo fotogramma o attacco: fasi originali (attacchi nitidi).
                syn_phase.copy_from_slice(&ph);
            } else {
                // Avanzamento di fase dei picchi; gli altri bin seguono il picco più vicino.
                let mut peaks: Vec<usize> = (1..bins - 1).filter(|&b| mag[b] > mag[b - 1] && mag[b] >= mag[b + 1] && mag[b] > 1e-6).collect();
                if peaks.is_empty() {
                    peaks.push(0);
                }
                let mut new_phase = vec![0.0f32; bins];
                for &p in &peaks {
                    let omega = std::f32::consts::TAU * p as f32 / n as f32;
                    let mut d = ph[p] - prev_phase[p] - omega * ha as f32;
                    d -= std::f32::consts::TAU * (d / std::f32::consts::TAU).round();
                    let inst = omega + d / ha as f32;
                    new_phase[p] = syn_phase[p] + inst * hs as f32;
                }
                // Zona d'influenza: punto medio tra picchi consecutivi.
                let mut pi = 0;
                for b in 0..bins {
                    while pi + 1 < peaks.len() && (b as isize - peaks[pi + 1] as isize).abs() < (b as isize - peaks[pi] as isize).abs() {
                        pi += 1;
                    }
                    let p = peaks[pi];
                    if b != p {
                        new_phase[b] = new_phase[p] + (ph[b] - ph[p]);
                    }
                }
                syn_phase.copy_from_slice(&new_phase);
            }
            prev_phase.copy_from_slice(&ph);
            for b in 0..bins {
                buf[b] = Complex32::from_polar(mag[b], syn_phase[b]);
                if b > 0 && b < n - b {
                    buf[n - b] = buf[b].conj();
                }
            }
            ifft.process(&mut buf);
            let opos = f as isize * hs as isize - (n / 2) as isize;
            for i in 0..n {
                let k = opos + i as isize;
                if k >= 0 && (k as usize) < out.len() {
                    out[k as usize] += buf[i].re / n as f32 * win[i];
                    norm[k as usize] += win[i] * win[i];
                }
            }
        }
        for (v, w) in out.iter_mut().zip(norm.iter()) {
            if *w > 1e-3 {
                *v /= w;
            }
        }
        out.truncate(out_len);
        out_ch.push(out);
    }
    AudioData { sample_rate: data.sample_rate, channels: out_ch }
}

// ------------------------------------------------------------------ attacchi (marcatori Flex)

/// Posizioni degli attacchi (in campioni), per i marcatori Flex e la modalità Slicing.
pub fn detect_transients(data: &AudioData) -> Vec<usize> {
    let m = mono(data);
    let hop = 256;
    let env = onset_envelope(&m, hop);
    let mut out = Vec::new();
    let w = 6;
    let mut last: Option<usize> = None;
    for k in 1..env.len().saturating_sub(1) {
        let a = k.saturating_sub(w);
        let b = (k + w + 1).min(env.len());
        let mean = env[a..b].iter().sum::<f32>() / (b - a) as f32;
        if env[k] > 0.3 && env[k] > mean * 1.8 && env[k] >= env[k - 1] && env[k] >= env[k + 1] {
            let pos = k * hop;
            // Almeno 50 ms tra due attacchi.
            if last.is_none_or(|l| pos - l > data.sample_rate as usize / 20) {
                out.push(pos);
                last = Some(pos);
            }
        }
    }
    out
}

// ------------------------------------------------------------------ PSOLA (Flex Pitch)

/// Modifica Flex Pitch di una nota.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteEdit {
    pub start: usize,
    pub end: usize,
    /// Spostamento dell'altezza media (centesimi).
    pub cents: f32,
    /// Correzione della deriva: 0 = originale, 1 = intonazione piatta (inizio e fine della nota).
    pub drift: f32,
    pub drift_end: f32,
    /// Vibrato: 1 = originale, 0 = senza vibrato, 2 = doppio.
    pub vibrato: f32,
    pub gain_db: f32,
    /// Spostamento delle formanti (centesimi).
    pub formant: f32,
}

/// Elaborazione Flex Pitch (TD-PSOLA): cambia l'intonazione nota per nota mantenendo le
/// formanti (il timbro della voce). `correction` (0–1) porta l'altezza media di ogni nota verso
/// il semitono più vicino; `global_cents` traspone tutto il materiale intonato.
pub fn psola(data: &AudioData, edits: &[NoteEdit], correction: f32, global_cents: f32) -> AudioData {
    psola_opts(data, edits, &PitchOpts { correction, global_cents, ..Default::default() })
}

/// Opzioni dell'elaborazione Flex Pitch (parametri dell'algoritmo e della correzione).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PitchOpts {
    /// Correzione dell'intonazione (0–1).
    pub correction: f32,
    /// Trasposizione di tutto il materiale intonato (centesimi).
    pub global_cents: f32,
    /// Quantizzazione su una scala: (tonica 0–11, minore). `None` = cromatica.
    pub scale: Option<(u8, bool)>,
    /// Formant Shift (centesimi) applicato a tutte le note.
    pub formant_shift: f32,
    /// Formant Track (semitoni): oltre questo intervallo le formanti seguono l'altezza
    /// (0 = mai).
    pub formant_track: f32,
    /// Formanti "Elabora sempre": lo spostamento delle formanti vale anche per le parti non
    /// intonate (sibilanti, plosive); altrimenti restano com'erano.
    pub process_unvoiced: bool,
    /// Tagli e unioni di note (vedi `resegment`).
    pub cuts: Vec<u64>,
    pub merges: Vec<u64>,
}

/// Nota più vicina a `p` (MIDI frazionario) nella scala indicata (o nella cromatica).
pub fn scale_snap(p: f32, scale: Option<(u8, bool)>) -> f32 {
    let Some((root, minor)) = scale else { return p.round() };
    let steps: [u8; 7] = if minor { [0, 2, 3, 5, 7, 8, 10] } else { [0, 2, 4, 5, 7, 9, 11] };
    let base = p.floor() as i32;
    let mut best = (f32::MAX, p.round());
    for k in base - 2..=base + 2 {
        if steps.contains(&((k - root as i32).rem_euclid(12) as u8)) {
            let d = (k as f32 - p).abs();
            if d < best.0 {
                best = (d, k as f32);
            }
        }
    }
    best.1
}

pub fn psola_opts(data: &AudioData, edits: &[NoteEdit], o: &PitchOpts) -> AudioData {
    let (correction, global_cents) = (o.correction, o.global_cents);
    let sr = data.sample_rate.max(1) as f32;
    let n = data.frames();
    let m = mono(data);
    let track = detect_pitch(&m, data.sample_rate);
    let notes = resegment(&track, &segment_notes(&track, 70.0, data.sample_rate), &o.cuts, &o.merges);
    let hop = track.hop;
    let f0_at = |pos: usize| -> f32 { track.f0.get((pos / hop).min(track.f0.len().saturating_sub(1))).copied().unwrap_or(0.0) };
    // Curva delle altezze (MIDI) per fotogramma e curva lenta (deriva) per nota.
    let midi: Vec<f32> = track.f0.iter().map(|&f| if f > 0.0 { hz_to_midi(f) } else { 0.0 }).collect();
    let slow_win = ((0.15 * sr) as usize / hop).max(1);
    let mut target = vec![0.0f32; midi.len()]; // spostamento in semitoni per fotogramma
    let mut gain = vec![1.0f32; midi.len()];
    let mut formant = vec![1.0f32; midi.len()];
    for note in &notes {
        let e = edits.iter().find(|e| e.start == note.start && e.end == note.end).copied().unwrap_or(NoteEdit { start: note.start, end: note.end, cents: 0.0, drift: 0.0, drift_end: 0.0, vibrato: 1.0, gain_db: 0.0, formant: 0.0 });
        let p = note.pitch;
        let shifted = p + e.cents / 100.0 + global_cents / 100.0;
        let corr = (scale_snap(shifted, o.scale) - shifted) * correction.clamp(0.0, 1.0);
        // Formant Track: oltre l'intervallo indicato le formanti seguono lo spostamento.
        let moved = shifted + corr - p;
        let follow = if o.formant_track > 0.0 && moved.abs() > o.formant_track { (moved.abs() - o.formant_track) * moved.signum() * 100.0 } else { 0.0 };
        let (a, b) = (note.start / hop, (note.end / hop).min(midi.len()));
        for k in a..b {
            if midi[k] <= 0.0 {
                continue;
            }
            let lo = k.saturating_sub(slow_win).max(a);
            let hi = (k + slow_win + 1).min(b);
            let vals: Vec<f32> = midi[lo..hi].iter().copied().filter(|v| *v > 0.0).collect();
            let slow = vals.iter().sum::<f32>() / vals.len().max(1) as f32;
            let drift = slow - p;
            let vib = midi[k] - slow;
            // Deriva: dall'hotspot d'inizio a quello di fine lungo la nota.
            let u = if b > a + 1 { (k - a) as f32 / (b - a - 1) as f32 } else { 0.0 };
            let dk = e.drift.clamp(0.0, 1.0) * (1.0 - u) + e.drift_end.clamp(0.0, 1.0) * u;
            let new = shifted + corr + drift * (1.0 - dk) + vib * e.vibrato.clamp(0.0, 3.0);
            target[k] = new - midi[k];
            gain[k] = crate::model::db_to_gain(e.gain_db);
            formant[k] = 2f32.powf((e.formant + o.formant_shift + follow) / 1200.0);
        }
    }
    // Rampe di 15 ms ai bordi delle note per evitare salti.
    let ramp = ((0.015 * sr) as usize / hop).max(1);
    let smooth = |v: &Vec<f32>, neutral: f32| -> Vec<f32> {
        (0..v.len())
            .map(|k| {
                let a = k.saturating_sub(ramp);
                let b = (k + ramp + 1).min(v.len());
                v[a..b].iter().map(|x| x - neutral).sum::<f32>() / (b - a) as f32 + neutral
            })
            .collect()
    };
    let target = smooth(&target, 0.0);
    let gain = smooth(&gain, 1.0);
    let formant = smooth(&formant, 1.0);
    let at = |v: &Vec<f32>, pos: usize, d: f32| v.get(pos / hop).copied().unwrap_or(d);
    // Marcatori d'analisi: un periodo per marcatore nelle parti intonate, 10 ms altrove.
    let unv = (0.01 * sr) as usize;
    let mut marks: Vec<(usize, usize, bool)> = Vec::new();
    let mut pos = 0usize;
    while pos < n {
        let f = f0_at(pos);
        if f > 0.0 {
            let t = (sr / f) as usize;
            // Allinea al picco del periodo.
            let a = pos;
            let b = (pos + t).min(n);
            let peak = (a..b).max_by(|&i, &j| m[i].abs().partial_cmp(&m[j].abs()).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(pos);
            marks.push((peak, t.max(16), true));
            pos = peak + t.max(16);
        } else {
            marks.push((pos, unv, false));
            pos += unv;
        }
    }
    let mut out: Vec<Vec<f32>> = vec![vec![0.0; n]; data.channels.len()];
    let mut norm = vec![0.0f32; n];
    let mut ts = marks.first().map(|m| m.0).unwrap_or(0) as f32;
    let mut mi = 0;
    while (ts as usize) < n && !marks.is_empty() {
        while mi + 1 < marks.len() && (marks[mi + 1].0 as f32 - ts).abs() < (marks[mi].0 as f32 - ts).abs() {
            mi += 1;
        }
        let (a, t, voiced) = marks[mi];
        let shift = if voiced { at(&target, a, 0.0) } else { 0.0 };
        let ratio = 2f32.powf(shift / 12.0);
        let g = at(&gain, a, 1.0);
        let fm = if voiced {
            at(&formant, a, 1.0)
        } else if o.process_unvoiced {
            2f32.powf(o.formant_shift / 1200.0)
        } else {
            1.0
        };
        // Chicco di due periodi (finestra di Hann), ricampionato per spostare le formanti.
        let half = t as f32;
        let len_out = (2.0 * half / fm).round().max(4.0) as usize;
        let center = ts as isize;
        for (ci, ch) in data.channels.iter().enumerate() {
            let o = &mut out[ci];
            for j in 0..len_out {
                let w = 0.5 - 0.5 * (std::f32::consts::TAU * j as f32 / len_out as f32).cos();
                let src = a as f32 - half + j as f32 * fm;
                let s0 = src.floor() as isize;
                let fr = src - s0 as f32;
                let get = |k: isize| if k >= 0 && (k as usize) < n { ch[k as usize] } else { 0.0 };
                let v = get(s0) * (1.0 - fr) + get(s0 + 1) * fr;
                let k = center - (len_out / 2) as isize + j as isize;
                if k >= 0 && (k as usize) < n {
                    o[k as usize] += v * w * g;
                    if ci == 0 {
                        norm[k as usize] += w;
                    }
                }
            }
        }
        ts += (t as f32 / ratio).max(8.0);
    }
    for o in &mut out {
        for (v, w) in o.iter_mut().zip(norm.iter()) {
            if *w > 1e-3 {
                *v /= w;
            }
        }
    }
    AudioData { sample_rate: data.sample_rate, channels: out }
}

// ------------------------------------------------------------------ mappa temporale (marcatori Flex)

/// Modalità Flex Time (come in Logic).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FlexMode {
    /// Strumenti monofonici e voci (WSOLA).
    Monophonic,
    /// Strumenti polifonici e mix (phase vocoder).
    #[default]
    Polyphonic,
    /// Taglia agli attacchi senza allungare il suono (batterie).
    Slicing,
    /// Chitarre e tastiere ritmiche (phase vocoder corto).
    Rhythmic,
    /// Velocità: cambia anche l'altezza, come un nastro.
    Speed,
    /// Tempophone (FX): grani ripetuti a velocità originale con dissolvenze incrociate.
    Tempophone,
    /// Flex Pitch: altezza nota per nota (il tempo usa l'algoritmo monofonico).
    Pitch,
}

impl FlexMode {
    /// Voci del menu Modalità Flex, nell'ordine di Logic.
    pub const MENU: [FlexMode; 7] = [FlexMode::Pitch, FlexMode::Monophonic, FlexMode::Slicing, FlexMode::Rhythmic, FlexMode::Polyphonic, FlexMode::Speed, FlexMode::Tempophone];
}

/// Modalità del menu Formanti di Flex Pitch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Formants {
    #[default]
    KeepUnvoiced,
    ProcessAlways,
}

/// Parametri degli algoritmi Flex (Inspector traccia).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct FlexParams {
    /// Slicing: riempie gli spazi con il decadimento.
    pub fill_gaps: bool,
    /// Slicing: decadimento (0–1) tra i suoni.
    pub decay: f32,
    /// Slicing: lunghezza delle fette (%).
    pub slice_length: f32,
    /// Rhythmic: lunghezza del loop (0–1 della fetta), decadimento (0–1), spostamento (ms).
    pub loop_length: f32,
    pub loop_decay: f32,
    pub loop_offset_ms: f32,
    /// Monophonic: preserva l'attacco percussivo.
    pub percussive: bool,
    /// Polyphonic: più attacchi interni.
    pub complex: bool,
    /// Tempophone: dimensione dei grani (ms) e dissolvenza incrociata (0–1).
    pub grain_ms: f32,
    pub crossfade: f32,
    /// Flex Pitch: Formant Track (semitoni), Formant Shift (centesimi), Formanti.
    pub formant_track: f32,
    pub formant_shift: f32,
    pub formants: Formants,
}

impl Default for FlexParams {
    fn default() -> Self {
        FlexParams {
            fill_gaps: true,
            decay: 0.5,
            slice_length: 100.0,
            loop_length: 0.25,
            loop_decay: 0.5,
            loop_offset_ms: 0.0,
            percussive: true,
            complex: false,
            grain_ms: 50.0,
            crossfade: 0.5,
            formant_track: 0.0,
            formant_shift: 0.0,
            formants: Formants::KeepUnvoiced,
        }
    }
}

impl FlexParams {
    pub fn is_default(&self) -> bool {
        *self == FlexParams::default()
    }
}

/// Fetta `[a, b)` scritta a `dst` con la durata `len` (> b - a: riempimento): Slicing e Rhythmic.
#[allow(clippy::too_many_arguments)]
fn place_slice(data: &AudioData, out: &mut [Vec<f32>], a: usize, b: usize, dst: usize, len: usize, mode: FlexMode, p: &FlexParams) {
    let sr = data.sample_rate.max(1) as f32;
    let fade = (data.sample_rate as usize / 500).max(8);
    let src_len = b - a;
    let out_len = out.first().map(|o| o.len()).unwrap_or(0);
    let len = len.min(out_len.saturating_sub(dst));
    // Parte suonata direttamente (accorciata dalla Slice Length nello Slicing).
    let body = if mode == FlexMode::Slicing { ((src_len as f32 * p.slice_length.clamp(1.0, 100.0) / 100.0) as usize).max(1) } else { src_len };
    let direct = body.min(len);
    let fills = (mode == FlexMode::Slicing && p.fill_gaps) || mode == FlexMode::Rhythmic;
    let fade_end = direct < src_len || len <= direct || !fills;
    for (ci, ch) in data.channels.iter().enumerate() {
        let o = &mut out[ci];
        for i in 0..direct {
            let tail_fade = if fade_end && direct > 2 * fade && i >= direct - fade { (direct - i) as f32 / fade as f32 } else { 1.0 };
            o[dst + i] += ch[a + i] * tail_fade;
        }
    }
    // Le fette accorciate (Slice Length) restano corte: niente riempimento.
    if len <= direct || !fills || direct < src_len {
        return;
    }
    let gap = len - direct;
    match mode {
        FlexMode::Slicing if p.fill_gaps => {
            // Riempimento: l'ultima parte della fetta ripetuta con un decadimento esponenziale.
            let seg = (sr * 0.02) as usize;
            let seg = seg.min(direct / 2).max(8);
            let tau = (p.decay.clamp(0.01, 1.0) * 0.5 * sr).max(1.0);
            for (ci, ch) in data.channels.iter().enumerate() {
                let o = &mut out[ci];
                for i in 0..gap {
                    let k = a + direct - seg + (i % seg);
                    let env = (-(i as f32) / tau).exp() * if gap > fade && i >= gap - fade { (gap - i) as f32 / fade as f32 } else { 1.0 };
                    // Piccola dissolvenza in entrata a ogni ripetizione per evitare i clic.
                    let w = ((i % seg) as f32 / fade as f32).min(1.0).min(((seg - i % seg) as f32 / fade as f32).max(0.0).min(1.0) + 0.0001);
                    o[dst + direct + i] += ch[k.min(ch.len() - 1)] * env * w;
                }
            }
        }
        FlexMode::Rhythmic => {
            // Rhythmic: si ripete in loop la parte finale della fetta (Loop Length), spostata
            // a sinistra di Loop Offset, con dissolvenze incrociate e decadimento.
            let loop_len = ((src_len as f32 * p.loop_length.clamp(0.02, 1.0)) as usize).clamp(32, src_len.max(32));
            let off = (p.loop_offset_ms.clamp(0.0, 100.0) / 1000.0 * sr) as usize;
            let le = (a + src_len).saturating_sub(off).max(a + loop_len.min(src_len));
            let ls = le.saturating_sub(loop_len).max(a);
            let ll = (le - ls).max(16);
            let xf = (ll / 4).max(4);
            let tau = (p.loop_decay.clamp(0.0, 1.0) * 2.0 * sr).max(1.0);
            for (ci, ch) in data.channels.iter().enumerate() {
                let o = &mut out[ci];
                for i in 0..gap {
                    let ph = i % ll;
                    let k = (ls + ph).min(ch.len() - 1);
                    // Dissolvenza incrociata tra la fine di un giro e l'inizio del successivo.
                    let w = if ph < xf { ph as f32 / xf as f32 } else if ph >= ll - xf { (ll - ph) as f32 / xf as f32 } else { 1.0 };
                    let env = if p.loop_decay > 0.0 { (-(i as f32) / tau).exp() } else { 1.0 };
                    let end = if gap > fade && i >= gap - fade { (gap - i) as f32 / fade as f32 } else { 1.0 };
                    o[dst + direct + i] += ch[k] * w.max(0.0) * env * end;
                }
            }
        }
        _ => {}
    }
}

/// Fette tra gli attacchi, ciascuna al suo nuovo tempo e alla velocità originale.
fn sliced(data: &AudioData, ratio: f64, mode: FlexMode, p: &FlexParams) -> AudioData {
    let n = data.frames();
    let out_len = (n as f64 * ratio).round() as usize;
    let mut cuts = detect_transients(data);
    cuts.retain(|&c| c > 0 && c < n);
    cuts.insert(0, 0);
    cuts.push(n);
    let mut out = vec![vec![0.0f32; out_len]; data.channels.len()];
    for w in cuts.windows(2) {
        let (a, b) = (w[0], w[1]);
        if b <= a {
            continue;
        }
        let dst = (a as f64 * ratio).round() as usize;
        let next = (b as f64 * ratio).round() as usize;
        place_slice(data, &mut out, a, b, dst, next.saturating_sub(dst), mode, p);
    }
    AudioData { sample_rate: data.sample_rate, channels: out }
}

/// Tempophone: grani di `grain_ms` a velocità originale, presi dalla posizione corrispondente
/// dell'originale e uniti con dissolvenze incrociate (`crossfade` 0 = tagli netti).
fn tempophone(data: &AudioData, ratio: f64, p: &FlexParams) -> AudioData {
    let n = data.frames();
    let out_len = (n as f64 * ratio).round() as usize;
    let g = ((p.grain_ms.clamp(5.0, 500.0) / 1000.0) * data.sample_rate as f32) as usize;
    let g = g.max(16);
    let ramp = ((g as f32 * p.crossfade.clamp(0.0, 1.0) / 2.0) as usize).min(g / 2);
    let step = (g - ramp).max(1);
    let mut out = vec![vec![0.0f32; out_len]; data.channels.len()];
    let mut norm = vec![0.0f32; out_len];
    let mut o = 0usize;
    while o < out_len {
        let src = ((o as f64) / ratio) as usize;
        for j in 0..g {
            let k = o + j;
            if k >= out_len || src + j >= n {
                break;
            }
            let w = if ramp == 0 {
                1.0
            } else if j < ramp {
                j as f32 / ramp as f32
            } else if j >= g - ramp {
                (g - j) as f32 / ramp as f32
            } else {
                1.0
            };
            for (ci, ch) in data.channels.iter().enumerate() {
                out[ci][k] += ch[src + j] * w;
            }
            norm[k] += w;
        }
        o += step;
    }
    for c in &mut out {
        for (v, w) in c.iter_mut().zip(&norm) {
            if *w > 1e-3 {
                *v /= w;
            }
        }
    }
    AudioData { sample_rate: data.sample_rate, channels: out }
}

fn stretch_mode_p(data: &AudioData, ratio: f64, mode: FlexMode, p: &FlexParams) -> AudioData {
    match mode {
        FlexMode::Monophonic | FlexMode::Pitch => stretch_wsola(data, ratio),
        // Complex: finestra più corta, più attacchi interni preservati.
        FlexMode::Polyphonic => stretch_pv(data, ratio, if p.complex { 2048 } else { 4096 }),
        FlexMode::Rhythmic | FlexMode::Slicing => sliced(data, ratio, mode, p),
        FlexMode::Speed => AudioData { sample_rate: data.sample_rate, channels: data.channels.iter().map(|c| resample(c, 1.0 / ratio)).collect() },
        FlexMode::Tempophone => tempophone(data, ratio, p),
    }
}

/// Applica una mappa temporale a tratti: `anchors` = (campione originale, campione riprodotto),
/// ordinati e che partono da (0, 0); dopo l'ultimo ancoraggio vale `tail_ratio`.
pub fn time_map(data: &AudioData, anchors: &[(usize, f64)], tail_ratio: f64, mode: FlexMode) -> AudioData {
    time_map_p(data, anchors, tail_ratio, mode, &FlexParams::default())
}

/// Monofonico "Percussive": la zona subito dopo ogni attacco non viene allungata (l'attacco
/// resta nitido); lo stiramento del tratto si concentra nel resto.
fn percussive_anchors(data: &AudioData, pts: &[(usize, f64)]) -> Vec<(usize, f64)> {
    let keep = (data.sample_rate as usize / 50).max(32); // 20 ms
    let tr = detect_transients(data);
    let mut out: Vec<(usize, f64)> = Vec::new();
    for w in pts.windows(2) {
        let ((sa, da), (sb, db)) = (w[0], w[1]);
        out.push((sa, da));
        if sb <= sa + 4 * keep {
            continue;
        }
        let inside: Vec<usize> = tr.iter().copied().filter(|&t| t > sa + keep && t + keep < sb).collect();
        let ratio = (db - da) / (sb - sa) as f64;
        if inside.is_empty() || (ratio - 1.0).abs() < 1e-3 {
            continue;
        }
        // Durata riprodotta delle zone protette = originale; il resto si adatta.
        let protected = (inside.len() * keep) as f64;
        let free_src = (sb - sa) as f64 - protected;
        let free_dst = (db - da) - protected;
        if free_dst <= free_src * 0.05 {
            continue;
        }
        let r = free_dst / free_src;
        let mut cur_src = sa;
        let mut cur_dst = da;
        for t in inside {
            cur_dst += (t - cur_src) as f64 * r;
            out.push((t, cur_dst));
            cur_dst += keep as f64;
            cur_src = t + keep;
            out.push((cur_src, cur_dst));
        }
    }
    if let Some(l) = pts.last() {
        out.push(*l);
    }
    out
}

/// Come `time_map`, con i parametri dell'algoritmo.
pub fn time_map_p(data: &AudioData, anchors: &[(usize, f64)], tail_ratio: f64, mode: FlexMode, prm: &FlexParams) -> AudioData {
    let n = data.frames();
    let mut pts: Vec<(usize, f64)> = anchors.iter().copied().filter(|p| p.0 < n).collect();
    if pts.first().is_none_or(|p| p.0 != 0) {
        pts.insert(0, (0, 0.0));
    }
    pts.push((n, pts.last().map(|p| p.1 + (n - p.0) as f64 * tail_ratio).unwrap_or(n as f64 * tail_ratio)));
    if matches!(mode, FlexMode::Monophonic | FlexMode::Pitch) && prm.percussive {
        pts = percussive_anchors(data, &pts);
    }
    if pts.len() == 2 {
        return stretch_mode_p(data, tail_ratio, mode, prm);
    }
    let total = pts.last().unwrap().1.round() as usize;
    let mut out = vec![vec![0.0f32; total + 1]; data.channels.len()];
    // Margine di 5 ms per la dissolvenza incrociata (lo Slicing non allunga: niente margini).
    let xf = if matches!(mode, FlexMode::Slicing | FlexMode::Rhythmic) { 0 } else { (data.sample_rate as usize / 200).max(16) };
    for w in pts.windows(2) {
        let ((sa, da), (sb, db)) = (w[0], w[1]);
        if sb <= sa {
            continue;
        }
        // Margine per la dissolvenza incrociata tra i tratti.
        let ma = sa.saturating_sub(xf);
        let mb = (sb + xf).min(n);
        let ratio = ((db - da) / (sb - sa) as f64).max(0.05);
        let part = AudioData { sample_rate: data.sample_rate, channels: data.channels.iter().map(|c| c[ma..mb].to_vec()).collect() };
        let st = stretch_mode_p(&part, ratio, mode, prm);
        let lead = ((sa - ma) as f64 * ratio).round() as usize;
        let tail = ((mb - sb) as f64 * ratio).round() as usize;
        let body_start = da.round() as isize;
        let plen = st.frames();
        for (ci, c) in st.channels.iter().enumerate() {
            for (i, v) in c.iter().enumerate() {
                let k = body_start - lead as isize + i as isize;
                if k < 0 || k as usize > total {
                    continue;
                }
                let w = if i < lead && lead > 0 {
                    i as f32 / lead as f32
                } else if i >= plen.saturating_sub(tail) && tail > 0 {
                    (plen - i) as f32 / tail as f32
                } else {
                    1.0
                };
                out[ci][k as usize] += v * w;
            }
        }
    }
    AudioData { sample_rate: data.sample_rate, channels: out }
}

#[cfg(test)]
mod flex2_tests {
    use super::*;

    fn tone(freqs: &[f32], secs: f32, sr: u32) -> AudioData {
        let n = (secs * sr as f32) as usize;
        AudioData { sample_rate: sr, channels: vec![(0..n).map(|i| freqs.iter().map(|f| (i as f32 / sr as f32 * f * std::f32::consts::TAU).sin()).sum::<f32>() * 0.3 / freqs.len() as f32).collect()] }
    }

    /// Frequenza del picco più forte (FFT) in una finestra centrale.
    fn peaks(x: &[f32], sr: u32, k: usize) -> Vec<f32> {
        let n = 16384;
        let s = x.len() / 2 - n / 2;
        let mut buf: Vec<Complex32> = (0..n).map(|i| Complex32::new(x[s + i] * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos()), 0.0)).collect();
        FftPlanner::new().plan_fft_forward(n).process(&mut buf);
        let mags: Vec<f32> = buf[..n / 2].iter().map(|c| c.norm()).collect();
        let mut idx: Vec<usize> = (1..n / 2 - 1).filter(|&b| mags[b] > mags[b - 1] && mags[b] >= mags[b + 1]).collect();
        idx.sort_by(|a, b| mags[*b].partial_cmp(&mags[*a]).unwrap());
        let mut f: Vec<f32> = idx.iter().take(k).map(|&b| b as f32 * sr as f32 / n as f32).collect();
        f.sort_by(|a, b| a.partial_cmp(b).unwrap());
        f
    }

    /// Clic ogni 0,25 s su un tono: materiale "ritmico".
    fn clicks(sr: u32, secs: f32) -> AudioData {
        let n = (secs * sr as f32) as usize;
        let per = sr as usize / 4;
        AudioData { sample_rate: sr, channels: vec![(0..n).map(|i| { let k = i % per; if k < 400 { (1.0 - k as f32 / 400.0) * ((i as f32 * 0.3).sin()) } else { 0.3 * (i as f32 * 0.05).sin() } }).collect()] }
    }

    #[test]
    fn new_flex_algorithms_keep_length() {
        let sr = 22050;
        let d = clicks(sr, 2.0);
        let p = FlexParams::default();
        for mode in [FlexMode::Tempophone, FlexMode::Rhythmic, FlexMode::Slicing, FlexMode::Pitch] {
            for ratio in [0.75, 1.5] {
                let o = time_map_p(&d, &[], ratio, mode, &p);
                let want = (d.frames() as f64 * ratio).round() as usize;
                assert!(o.frames().abs_diff(want) <= 2, "{mode:?} {ratio}: {} vs {want}", o.frames());
                assert!(o.channels[0].iter().all(|v| v.is_finite()));
            }
        }
    }

    #[test]
    fn rhythmic_fills_gaps_slicing_without_fill_leaves_silence() {
        let sr = 22050;
        let d = clicks(sr, 2.0);
        let energy = |o: &AudioData| {
            // Energia nella seconda metà di ogni intervallo allungato (dove c'è lo spazio).
            let per = (sr as f64 / 4.0 * 2.0) as usize;
            (0..o.frames()).filter(|i| i % per > per * 3 / 4).map(|i| o.channels[0][i].abs()).sum::<f32>()
        };
        assert!(detect_transients(&d).len() >= 6, "attacchi: {:?}", detect_transients(&d));
        let mut p = FlexParams { fill_gaps: false, ..Default::default() };
        let sl = time_map_p(&d, &[], 2.0, FlexMode::Slicing, &p);
        p.loop_decay = 0.0;
        let rh = time_map_p(&d, &[], 2.0, FlexMode::Rhythmic, &p);
        assert!(energy(&rh) > energy(&sl) * 3.0, "{} {}", energy(&rh), energy(&sl));
    }

    #[test]
    fn scale_snap_major_minor() {
        assert_eq!(scale_snap(61.2, None), 61.0);
        // Do maggiore: Do# va a Do o Re.
        let v = scale_snap(61.2, Some((0, false)));
        assert!(v == 60.0 || v == 62.0);
        // La minore: Sol# → Sol o La.
        let v = scale_snap(68.0, Some((9, true)));
        assert!(v == 67.0 || v == 69.0);
    }

    #[test]
    fn phase_vocoder_keeps_chord_frequencies() {
        let sr = 44100;
        let chord = [220.0f32, 277.18, 329.63];
        let d = tone(&chord, 3.0, sr);
        for ratio in [0.7, 1.6] {
            let o = stretch_pv(&d, ratio, 4096);
            assert_eq!(o.frames(), (d.frames() as f64 * ratio).round() as usize);
            let p = peaks(&o.channels[0], sr, 3);
            for (a, b) in p.iter().zip(chord.iter()) {
                assert!((a - b).abs() < 4.0, "{ratio}: {p:?}");
            }
        }
    }

    #[test]
    fn psola_shifts_voice_pitch_and_keeps_formant() {
        // Voce sintetica: impulsi a 150 Hz filtrati da una risonanza a 1000 Hz.
        let sr = 44100u32;
        let n = sr as usize * 2;
        let mut x = vec![0.0f32; n];
        let period = sr as f32 / 150.0;
        let (mut y1, mut y2) = (0.0f32, 0.0f32);
        let (r, th) = (0.995f32, std::f32::consts::TAU * 1000.0 / sr as f32);
        for i in 0..n {
            let imp = if (i as f32 % period) < 1.0 { 1.0 } else { 0.0 };
            let y = imp + 2.0 * r * th.cos() * y1 - r * r * y2;
            y2 = y1;
            y1 = y;
            x[i] = y * 0.02;
        }
        let d = AudioData { sample_rate: sr, channels: vec![x] };
        let notes = segment_notes(&detect_pitch(&d.channels[0], sr), 70.0, sr);
        assert_eq!(notes.len(), 1, "{notes:?}");
        let e = NoteEdit { start: notes[0].start, end: notes[0].end, cents: 700.0, drift: 0.0, drift_end: 0.0, vibrato: 1.0, gain_db: 0.0, formant: 0.0 };
        let o = psola(&d, &[e], 0.0, 0.0);
        let t = detect_pitch(&o.channels[0], sr);
        let mid: Vec<f32> = t.f0[t.f0.len() / 3..2 * t.f0.len() / 3].to_vec();
        let avg = mid.iter().sum::<f32>() / mid.len() as f32;
        assert!((avg - 150.0 * 1.4983).abs() < 3.0, "{avg}");
        // La formante (picco più forte) resta vicino a 1000 Hz.
        let p = peaks(&o.channels[0], sr, 1)[0];
        assert!((p - 1000.0).abs() < 150.0, "{p}");
        // Correzione dell'intonazione: 150 Hz (≈ D3 −0,4 st) va al semitono.
        let c = psola(&d, &[], 1.0, 0.0);
        let t = detect_pitch(&c.channels[0], sr);
        let m = hz_to_midi(t.f0[t.f0.len() / 2]);
        assert!((m - m.round()).abs() < 0.08, "{m}");
    }

    #[test]
    fn time_map_moves_marker() {
        // Clic ogni 0,5 s; il marcatore sposta il secondo clic da 0,5 s a 0,75 s.
        let sr = 44100u32;
        let n = sr as usize * 2;
        let mut x = vec![0.0f32; n];
        for k in 0..4 {
            for i in 0..200 {
                x[k * sr as usize / 2 + i] = (1.0 - i as f32 / 200.0) * 0.8;
            }
        }
        let d = AudioData { sample_rate: sr, channels: vec![x] };
        let tr = detect_transients(&d);
        // Il clic a 0 coincide con l'inizio del file: si rilevano gli altri tre.
        assert_eq!(tr.len(), 3, "{tr:?}");
        let half = sr as usize / 2;
        let o = time_map(&d, &[(0, 0.0), (half, half as f64 * 1.5), (2 * half, 2.0 * half as f64)], 1.0, FlexMode::Slicing);
        assert_eq!(o.frames(), n + 1);
        let tr2 = detect_transients(&o);
        assert!((tr2[0] as i64 - (half as f64 * 1.5) as i64).abs() < 600, "{tr2:?}");
        assert!((tr2[1] as i64 - 2 * half as i64).abs() < 600, "{tr2:?}");
    }
}
