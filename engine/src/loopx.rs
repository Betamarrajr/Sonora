//! Estrazione dei loop dalle celle audio (Live Loops ▸ Estrai loop, manuale di Logic «Extract
//! loops from audio cells»). Il segnale viene ridotto a un inviluppo per fotogrammi; un loop è
//! buono quando il passaggio dalla fine all'inizio è morbido, cioè quando ciò che segue (e
//! precede) la fine del loop somiglia a ciò che segue (e precede) l'inizio.

/// Loop candidato: inizio e lunghezza in campioni, punteggio 0…1 (1 = passaggio perfetto).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoopCand {
    pub start: usize,
    pub len: usize,
    pub score: f32,
}

/// Fotogramma dell'inviluppo (campioni).
pub const HOP: usize = 512;

/// Inviluppo RMS per fotogrammi di `HOP` campioni.
pub fn envelope(x: &[f32]) -> Vec<f32> {
    x.chunks(HOP).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len().max(1) as f32).sqrt()).collect()
}

/// Punteggio del passaggio fine→inizio per il loop [start, start+len) (campioni) sull'inviluppo
/// `env`: si confrontano `win` fotogrammi dopo l'inizio con quelli dopo la fine (se il file
/// continua) e quelli prima della fine con quelli prima dell'inizio (se esistono), più la
/// continuità del campione al punto di giunzione.
pub fn score(x: &[f32], env: &[f32], start: usize, len: usize, win: usize) -> f32 {
    // Fotogrammi allineati alle posizioni (l'inviluppo globale serve solo per il picco).
    let peak = env.iter().cloned().fold(1e-9f32, f32::max);
    let rms = |p: usize| -> Option<f32> {
        let c = x.get(p..p + HOP)?;
        Some((c.iter().map(|v| v * v).sum::<f32>() / HOP as f32).sqrt())
    };
    let (a, b) = (start, start + len);
    let mut d = 0.0f32;
    let mut n = 0usize;
    for k in 0..win {
        // Dopo l'inizio e dopo la fine (il loop ripete quello che il materiale farebbe).
        if let (Some(p), Some(q)) = (rms(a + k * HOP), rms(b + k * HOP)) {
            d += (p - q).abs() / peak;
            n += 1;
        }
        // Prima della fine e prima dell'inizio.
        let back = (k + 1) * HOP;
        if a >= back {
            if let (Some(p), Some(q)) = (rms(a - back), rms(b - back)) {
                d += (p - q).abs() / peak;
                n += 1;
            }
        }
    }
    // Senza materiale fuori dal loop si confronta la coda del loop con la sua testa.
    if n == 0 {
        let w = win.min(len / HOP / 2);
        for k in 0..w {
            if let (Some(p), Some(q)) = (rms(a + k * HOP), rms(b - (w - k) * HOP)) {
                d += (p - q).abs() / peak;
                n += 1;
            }
        }
    }
    let env_d = if n > 0 { d / n as f32 } else { 1.0 };
    let jump = match (x.get(start + len - 1), x.get(start)) {
        (Some(e), Some(s)) => (e - s).abs().min(1.0) * 0.25,
        _ => 0.0,
    };
    1.0 / (1.0 + 8.0 * env_d + jump)
}

/// Posizioni possibili d'inizio: tempi forti (`bar`) o anche i battiti (`beat`).
fn starts(n: usize, len: usize, bar: usize, beat: usize, downbeats_only: bool) -> Vec<usize> {
    let step = if downbeats_only { bar } else { beat }.max(1);
    (0..).map(|k| k * step).take_while(|s| s + len <= n).collect()
}

/// Migliori loop lunghi `bars` misure (o di qualsiasi lunghezza intera di misure se `None`),
/// al massimo `max`, senza sovrapposizioni, in ordine di posizione.
pub fn best_loops(x: &[f32], bar: usize, beat: usize, bars: Option<usize>, downbeats_only: bool, max: usize) -> Vec<LoopCand> {
    let env = envelope(x);
    let n = x.len();
    if bar == 0 || n < 2 * bar {
        return Vec::new();
    }
    let win = (bar / HOP / 2).max(2);
    let lens: Vec<usize> = match bars {
        Some(b) => vec![b],
        None => (1..=n / bar).collect(),
    };
    let mut all: Vec<LoopCand> = Vec::new();
    for l in lens {
        let len = l * bar;
        if len > n {
            continue;
        }
        for s in starts(n, len, bar, beat, downbeats_only) {
            // Con «qualsiasi lunghezza» a parità di passaggio vince il loop più lungo.
            let bonus = if bars.is_none() { 1.0 + 0.02 * l as f32 } else { 1.0 };
            all.push(LoopCand { start: s, len, score: score(x, &env, s, len, win) * bonus });
        }
    }
    all.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal).then(a.start.cmp(&b.start)));
    let mut out: Vec<LoopCand> = Vec::new();
    for c in all {
        if out.len() >= max {
            break;
        }
        if out.iter().all(|o| c.start >= o.start + o.len || o.start >= c.start + c.len) {
            out.push(c);
        }
    }
    for c in out.iter_mut() {
        c.score = c.score.min(1.0);
    }
    out.sort_by_key(|c| c.start);
    out
}

/// Imposta loop completo ottimale: il loop più lungo (misure intere) con un passaggio buono,
/// cioè con un punteggio almeno pari al 90 % del migliore trovato.
pub fn optimal_full_loop(x: &[f32], bar: usize, beat: usize, downbeats_only: bool) -> Option<LoopCand> {
    let env = envelope(x);
    let n = x.len();
    if bar == 0 || n < 2 * bar {
        return None;
    }
    let win = (bar / HOP / 2).max(2);
    let mut cands = Vec::new();
    for l in 1..=n / bar {
        let len = l * bar;
        for s in starts(n, len, bar, beat, downbeats_only) {
            cands.push(LoopCand { start: s, len, score: score(x, &env, s, len, win) });
        }
    }
    let best = cands.iter().map(|c| c.score).fold(0.0f32, f32::max);
    cands.into_iter().filter(|c| c.score >= best * 0.9).max_by(|a, b| a.len.cmp(&b.len).then(b.start.cmp(&a.start)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Segnale a battiti: ogni battito è un colpo che decade, con ampiezze che si ripetono ogni
    /// `period` battiti; prima un'introduzione di `intro` battiti diversa.
    fn beats(sr: usize, beat: usize, n_beats: usize, period: usize, intro: usize) -> Vec<f32> {
        let amps = [1.0f32, 0.3, 0.6, 0.3, 0.9, 0.2, 0.5, 0.25];
        let mut x = vec![0.0f32; beat * n_beats];
        for b in 0..n_beats {
            let a = if b < intro { 0.05 + 0.1 * (b % 3) as f32 } else { amps[(b - intro) % period % amps.len()] };
            for k in 0..beat {
                let t = k as f32 / sr as f32;
                x[b * beat + k] = a * (-t * 12.0).exp() * (t * 2.0 * std::f32::consts::PI * 220.0).sin();
            }
        }
        x
    }

    #[test]
    fn loop_di_due_misure_su_materiale_che_si_ripete_ogni_due_misure() {
        let sr = 8000;
        let beat = sr / 2; // 120 BPM
        let bar = beat * 4;
        // 8 battiti di periodo = 2 misure, 2 misure d'introduzione, 12 misure in tutto.
        let x = beats(sr, beat, 48, 8, 8);
        let two = best_loops(&x, bar, beat, Some(2), true, 10);
        assert!(!two.is_empty() && two.len() <= 10);
        assert!(two.iter().all(|c| c.len == 2 * bar && c.start % bar == 0));
        // I loop dopo l'introduzione hanno un passaggio quasi perfetto e nessuno si sovrappone.
        assert!(two.iter().filter(|c| c.start > 2 * bar).all(|c| c.score > 0.9), "{two:?}");
        for w in two.windows(2) {
            assert!(w[0].start + w[0].len <= w[1].start);
        }
        // Un loop di 1 misura su materiale da 2 misure suona peggio di quello da 2.
        let one = best_loops(&x, bar, beat, Some(1), true, 1);
        let best2 = two.iter().map(|c| c.score).fold(0.0, f32::max);
        assert!(one[0].score < best2, "{} {}", one[0].score, best2);
    }

    #[test]
    fn loop_completo_ottimale_e_punti_sui_battiti() {
        let sr = 8000;
        let beat = sr / 2;
        let bar = beat * 4;
        let x = beats(sr, beat, 48, 8, 8);
        let full = optimal_full_loop(&x, bar, beat, true).unwrap();
        // Il loop più lungo con un buon passaggio è un multiplo del periodo (2 misure).
        assert_eq!(full.len % (2 * bar), 0, "{full:?}");
        assert!(full.len >= 4 * bar);
        // Senza il limite ai tempi forti l'inizio può cadere su un battito qualsiasi.
        let any = best_loops(&x, bar, beat, Some(2), false, 10);
        assert!(any.iter().all(|c| c.start % beat == 0));
        // Troppo corto (meno di 2 misure): niente loop.
        assert!(best_loops(&x[..bar], bar, beat, None, true, 10).is_empty());
        assert!(optimal_full_loop(&x[..bar], bar, beat, true).is_none());
    }
}
