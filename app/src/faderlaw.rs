//! Legge del fader di volume e scale del channel strip, come in Logic (audit 20/11,
//! `ax/misure/fader_e_scale_mixer.json`, affidabilità A).
//!
//! Il fader non è lineare in dB: è lineare in un indice 0…233 (173 = 0,0 dB); ogni indice vale
//! un passo in dB che cambia a tratti (5 / 2 / 1 / 0,5 / 0,2 / 0,1 dB). Il cappuccio si muove
//! di `corsa / 233` punti per indice e le tacche della scala stanno al centro del cappuccio
//! all'indice del loro valore.

/// Indice massimo (+6 dB).
pub const MAX_INDEX: i32 = 233;
/// Indice di 0,0 dB (valore di default).
pub const ZERO_INDEX: i32 = 173;
/// Geometria misurata: slider 20×180 pt, cappuccio 22×46, corsa 134.
pub const SLIDER_W: f32 = 20.0;
pub const SLIDER_H: f32 = 180.0;
pub const CAP_W: f32 = 22.0;
pub const CAP_H: f32 = 46.0;

/// Tratti della legge: (indice iniziale, dB all'indice iniziale, passo in dB).
const SEGMENTS: [(i32, f32, f32); 6] = [(1, -95.0, 5.0), (8, -60.0, 2.0), (17, -42.0, 1.0), (29, -30.0, 0.5), (53, -18.0, 0.2), (113, -6.0, 0.1)];

/// dB dell'indice (indice 0 = −∞).
pub fn index_to_db(i: i32) -> f32 {
    let i = i.clamp(0, MAX_INDEX);
    if i == 0 {
        return f32::NEG_INFINITY;
    }
    let mut seg = SEGMENTS[0];
    for s in SEGMENTS {
        if i >= s.0 {
            seg = s;
        }
    }
    let v = seg.1 + (i - seg.0) as f32 * seg.2;
    (v * 10.0).round() / 10.0
}

/// Indice più vicino a un valore in dB (sotto −95 dB: 0, cioè −∞).
pub fn db_to_index(db: f32) -> i32 {
    if !db.is_finite() || db < -97.5 {
        return 0;
    }
    let mut best = 0;
    let mut err = f32::INFINITY;
    for i in 1..=MAX_INDEX {
        let e = (index_to_db(i) - db).abs();
        if e < err - 1e-4 {
            err = e;
            best = i;
        }
    }
    best
}

/// Indice frazionario (per i valori fra due passi: interpolazione nel tratto).
pub fn db_to_index_f(db: f32) -> f32 {
    if !db.is_finite() || db <= -95.0 {
        return if db.is_finite() && db > -100.0 { ((db + 100.0) / 5.0).max(0.0) } else { 0.0 };
    }
    let db = db.min(6.0);
    let mut seg = SEGMENTS[0];
    for s in SEGMENTS {
        if db >= s.1 - 1e-4 {
            seg = s;
        }
    }
    seg.0 as f32 + (db - seg.1) / seg.2
}

/// Corsa del cappuccio per uno slider alto `h` (180 → 134).
pub fn travel(h: f32) -> f32 {
    (h - CAP_H).max(10.0)
}

/// Centro verticale del cappuccio (dalla cima dello slider) all'indice frazionario `idx`:
/// `cappuccio_y_top = slider_y_top + 132,745 − 0,57504 × indice` per lo slider da 180 pt.
pub fn cap_center(h: f32, idx: f32) -> f32 {
    let t = travel(h);
    CAP_H / 2.0 - 1.24 * t / 134.0 + (MAX_INDEX as f32 - idx) * t / MAX_INDEX as f32
}

/// Indice frazionario alla quota `y` (dalla cima dello slider) del centro del cappuccio.
pub fn index_at(h: f32, y: f32) -> f32 {
    let t = travel(h);
    (MAX_INDEX as f32 - (y - CAP_H / 2.0 + 1.24 * t / 134.0) * MAX_INDEX as f32 / t).clamp(0.0, MAX_INDEX as f32)
}

/// Etichette della scala del fader (colonna etichette del mixer): f32::NEG_INFINITY = «∞».
/// Etichette di una scala che si possono scrivere senza sovrapporsi: `ys` sono i centri (pt,
/// dall'alto verso il basso), `keep` quelle da tenere sempre (estremi e 0 dB), `gap` la distanza
/// minima fra due centri (altezza del testo). Le altre si saltano dall'alto in basso se toccano
/// una già tenuta, come fa Logic quando lo spazio non basta.
pub fn visible_labels(ys: &[f32], keep: &[bool], gap: f32) -> Vec<bool> {
    let mut vis: Vec<bool> = keep.to_vec();
    for i in 0..ys.len() {
        if vis[i] {
            continue;
        }
        let clash = ys.iter().zip(vis.iter()).any(|(&y, &v)| v && (y - ys[i]).abs() < gap);
        vis[i] = !clash;
    }
    vis
}

/// Distanza minima fra i centri delle etichette (testo da 8 pt della scala del fader, 7 pt del
/// meter).
pub const FADER_LABEL_GAP: f32 = 9.0;
pub const METER_LABEL_GAP: f32 = 8.0;

pub const FADER_LABELS: [f32; 11] = [6.0, 3.0, 0.0, -3.0, -6.0, -10.0, -15.0, -20.0, -30.0, -40.0, f32::NEG_INFINITY];

/// Tacche minori del fader, come indici (PNG base_mixer_strisce_fader_meter: ogni 1 dB da +6 a
/// −18, ogni 2 dB fino a −30, −35, poi indici 15 e 8).
pub fn fader_minor_ticks() -> Vec<f32> {
    let mut v = Vec::new();
    let mut db = 5.0;
    while db > -18.5 {
        if !FADER_LABELS.contains(&db) {
            v.push(db_to_index_f(db));
        }
        db -= 1.0;
    }
    for db in [-22.0, -24.0, -26.0, -28.0, -35.0] {
        v.push(db_to_index_f(db));
    }
    v.push(15.0);
    v.push(8.0);
    v
}

/// Scala del meter: valore (dB) e scarto dalla tacca 0 dB per una corsa di 134 pt
/// (ax/misure: 0 dB del meter allineato a +6 dB del fader, −60 a −∞).
pub const METER_TICKS: [(f32, f32); 15] = [
    (0.0, 0.0),
    (-3.0, 9.0),
    (-6.0, 18.0),
    (-9.0, 27.0),
    (-12.0, 35.5),
    (-15.0, 44.5),
    (-18.0, 53.5),
    (-21.0, 62.5),
    (-24.0, 71.5),
    (-30.0, 83.5),
    (-35.0, 93.5),
    (-40.0, 103.0),
    (-45.0, 113.0),
    (-50.0, 123.0),
    (-60.0, 134.0),
];

/// Scarto (per una corsa di 134 pt) di un livello in dB sul meter: interpolazione nella tabella.
pub fn meter_offset(db: f32) -> f32 {
    if db >= 0.0 {
        return 0.0;
    }
    for w in METER_TICKS.windows(2) {
        let (a, b) = (w[0], w[1]);
        if db >= b.0 {
            return a.1 + (a.0 - db) / (a.0 - b.0) * (b.1 - a.1);
        }
    }
    134.0
}

/// Testo del campo del volume: «0,0 dB» → «0,0», «−∞» all'indice 0 (virgola decimale).
pub fn db_text(db: f32) -> String {
    if !db.is_finite() || db <= -95.0 && db_to_index(db) == 0 {
        return "-∞".into();
    }
    let s = format!("{:.1}", db).replace('.', ",");
    if s == "-0,0" { "0,0".into() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legge_a_tratti() {
        assert_eq!(index_to_db(ZERO_INDEX), 0.0);
        assert_eq!(index_to_db(233), 6.0);
        assert_eq!(index_to_db(113), -6.0);
        assert_eq!(index_to_db(53), -18.0);
        assert_eq!(index_to_db(29), -30.0);
        assert_eq!(index_to_db(17), -42.0);
        assert_eq!(index_to_db(8), -60.0);
        assert_eq!(index_to_db(1), -95.0);
        assert!(index_to_db(0).is_infinite());
        assert_eq!(index_to_db(174), 0.1);
        assert_eq!(index_to_db(54), -17.8);
        assert_eq!(index_to_db(30), -29.5);
        for i in 1..=MAX_INDEX {
            assert_eq!(db_to_index(index_to_db(i)), i, "indice {i}");
        }
    }

    /// Tacche della scala del fader: centro del cappuccio all'indice del valore (ax/misure,
    /// coordinate dello schermo, slider del mixer a y 686 dello schermo).
    #[test]
    fn tacche_del_fader_come_logic() {
        let top = 686.0;
        let exp = [(6.0, 707.0), (3.0, 724.5), (0.0, 741.5), (-3.0, 759.0), (-6.0, 776.0), (-10.0, 787.5), (-15.0, 802.0), (-20.0, 813.0), (-30.0, 824.5), (-40.0, 830.0)];
        for (db, y) in exp {
            let got = top + cap_center(180.0, db_to_index_f(db));
            assert!((got - y).abs() < 1.0, "{db} dB: {got} invece di {y}");
        }
        assert!((top + cap_center(180.0, 0.0) - 841.0).abs() < 1.0);
        // Formula dell'audit per il bordo superiore del cappuccio.
        for i in [0, 50, 173, 233] {
            let cap_top = cap_center(180.0, i as f32) - CAP_H / 2.0;
            assert!((cap_top - (132.745 - 0.57504 * i as f32)).abs() < 0.5);
        }
        // Trascinare: l'indice alla quota del centro torna quello di partenza.
        assert!((index_at(180.0, cap_center(180.0, 173.0)) - 173.0).abs() < 0.01);
    }

    #[test]
    fn scala_del_meter() {
        assert_eq!(meter_offset(0.0), 0.0);
        assert_eq!(meter_offset(-24.0), 71.5);
        assert_eq!(meter_offset(-60.0), 134.0);
        assert_eq!(meter_offset(-90.0), 134.0);
        assert!((meter_offset(-1.0) - 2.98).abs() < 0.05);
        assert_eq!(db_text(0.0), "0,0");
        assert_eq!(db_text(-12.5), "-12,5");
        assert_eq!(db_text(f32::NEG_INFINITY), "-∞");
    }
}

#[cfg(test)]
mod label_tests {
    use super::*;

    /// Nessuna etichetta della scala del fader o del meter si sovrappone, a nessuna altezza.
    #[test]
    fn scale_senza_sovrapposizioni() {
        for h in (80..=600).step_by(5) {
            let h = h as f32;
            let ys: Vec<f32> = FADER_LABELS.iter().map(|&v| cap_center(h, if v.is_finite() { db_to_index_f(v) } else { 0.0 })).collect();
            let keep: Vec<bool> = FADER_LABELS.iter().map(|&v| v == 0.0 || !v.is_finite()).collect();
            let vis = visible_labels(&ys, &keep, FADER_LABEL_GAP);
            assert!(vis[2] && vis[10], "0 e ∞ sempre presenti (h {h})");
            let shown: Vec<f32> = ys.iter().zip(&vis).filter(|(_, v)| **v).map(|(y, _)| *y).collect();
            for w in shown.windows(2) {
                assert!(w[1] - w[0] >= FADER_LABEL_GAP - 0.01, "fader h {h}: {:?}", shown);
            }
            let k = travel(h) / 134.0;
            let ys: Vec<f32> = METER_TICKS.iter().map(|(v, _)| meter_offset(*v) * k).collect();
            let n = ys.len();
            let keep: Vec<bool> = (0..n).map(|i| i == 0 || i == n - 1).collect();
            let vis = visible_labels(&ys, &keep, METER_LABEL_GAP);
            let shown: Vec<f32> = ys.iter().zip(&vis).filter(|(_, v)| **v).map(|(y, _)| *y).collect();
            for w in shown.windows(2) {
                assert!(w[1] - w[0] >= METER_LABEL_GAP - 0.01, "meter h {h}: {:?}", shown);
            }
        }
        // A 180 pt (mixer di default) la scala del fader salta solo −40 (a 5,5 pt da −30).
        let h = 180.0;
        let ys: Vec<f32> = FADER_LABELS.iter().map(|&v| cap_center(h, if v.is_finite() { db_to_index_f(v) } else { 0.0 })).collect();
        let keep: Vec<bool> = FADER_LABELS.iter().map(|&v| v == 0.0 || !v.is_finite()).collect();
        let vis = visible_labels(&ys, &keep, FADER_LABEL_GAP);
        assert_eq!(vis.iter().filter(|v| !**v).count(), 1);
        assert!(!vis[9]);
    }
}
