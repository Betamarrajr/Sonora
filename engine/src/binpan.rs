//! Panning binaurale per canale (User Guide, «Use the Binaural Panner knob» / «Work in the
//! Binaural Panner window»). Il puck di direzione si muove sul piano (angolo e raggio); il modo
//! Planare o Sferico, l'offset verticale, l'inclinazione e la dimensione (Size) danno angolo,
//! elevazione e distanza della sorgente. Sui canali stereo lo Spread apre i due canali.
//! Doppler: ritardo di propagazione d/c (cambia l'intonazione quando la sorgente si muove).
//! Compensazione campo diffuso: suono neutro in cuffia.
//! Il modello d'orecchio è quello del renderer binaurale degli oggetti (`surfx::hrtf_angle`):
//! ritardo interaurale di Woodworth, attenuazione e passa-basso dell'orecchio lontano.

use serde::{Deserialize, Serialize};

/// Velocità del suono (m/s).
const C: f32 = 343.0;
/// Distanza di riferimento: più vicino di così il livello non cresce (m).
const REF_M: f32 = 0.5;
/// Lunghezza delle linee di ritardo (campioni): copre Size massimo + ITD a 96 kHz.
const LINE: usize = 1 << 16;

/// Parametri del Binaural Panner di un canale.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BinPan {
    /// Direzione del puck sul piano, in gradi (−180…180, 0 = davanti/in alto, negativo = sinistra).
    pub angle: f32,
    /// Elevazione: campo informativo calcolato (`derive`); conservato per i progetti vecchi.
    pub elevation: f32,
    /// Raggio del puck sul piano (0 = centro, 1 = bordo).
    pub distance: f32,
    /// Apertura dei due canali di una sorgente stereo, in gradi.
    pub spread: f32,
    /// Modo Sferico (altrimenti Planare).
    pub spherical: bool,
    /// Planare: altezza del piano rispetto alle orecchie, in frazioni di Size (−1…1).
    pub vertical_offset: f32,
    /// Planare: inclinazione del piano in gradi (0…90).
    pub tilt_amount: f32,
    /// Planare: direzione verso cui il piano si alza, in gradi (−180…180).
    pub tilt_direction: f32,
    /// Raggio del piano o della sfera in metri (default 1,50 m).
    pub size: f32,
    /// Effetto Doppler.
    pub doppler: bool,
    /// Parametri estesi ▸ Compensazione campo diffuso.
    pub diffuse_field: bool,
}

impl Default for BinPan {
    fn default() -> Self {
        BinPan {
            angle: 0.0,
            elevation: 0.0,
            distance: 0.5,
            spread: 60.0,
            spherical: false,
            vertical_offset: 0.0,
            tilt_amount: 0.0,
            tilt_direction: 0.0,
            size: SIZE_DEFAULT,
            doppler: false,
            diffuse_field: true,
        }
    }
}

/// Size di default (Alt+clic sul campo Size).
pub const SIZE_DEFAULT: f32 = 1.5;

/// Posizione risultante di una sorgente: (azimut °, elevazione °, distanza m).
pub fn derive(p: &BinPan, angle: f32) -> (f32, f32, f32) {
    let r = p.distance.clamp(0.0, 1.0);
    let size = p.size.clamp(0.1, 20.0);
    let az = ((angle + 180.0).rem_euclid(360.0)) - 180.0;
    if p.spherical {
        // Sfera: il centro del piano è sopra la testa, il bordo all'altezza delle orecchie;
        // la metà inferiore del piano porta la sorgente dietro passando sopra la testa.
        (az, 90.0 * (1.0 - r), size)
    } else {
        // Piano circolare: altezza = offset + inclinazione verso la direzione scelta.
        let horiz = r * size;
        let tilt = p.tilt_amount.clamp(0.0, 90.0).to_radians();
        let h = p.vertical_offset.clamp(-1.0, 1.0) * size + horiz * tilt.tan().min(10.0) * (az - p.tilt_direction).to_radians().cos();
        let el = h.atan2(horiz.max(1e-3)).to_degrees();
        (az, el, (horiz * horiz + h * h).sqrt())
    }
}

/// Guadagno dovuto alla distanza in metri (pieno fino a 0,5 m, poi 1/d).
pub fn distance_gain(d: f32) -> f32 {
    REF_M / d.max(REF_M)
}

/// Stato in esecuzione: linea di ritardo, filtri e ritardo Doppler per ogni sorgente (L, R).
pub struct BinRt {
    lines: [Vec<f32>; 2],
    w: usize,
    lp: [f32; 2],
    /// Ritardo di propagazione dell'ultimo blocco (campioni), per interpolare il Doppler.
    prop: [f32; 2],
    /// Stato del filtro della compensazione del campo diffuso (L, R).
    df: [f32; 2],
    /// Stato dell'ombra del padiglione per le sorgenti dietro la testa.
    rear: [f32; 2],
}

/// Quanto la sorgente è dietro la testa (0 = davanti o sopra, 1 = esattamente dietro).
pub fn rear_amount(az: f32, el: f32) -> f32 {
    ((az.abs() - 90.0) / 90.0).clamp(0.0, 1.0) * el.to_radians().cos().abs()
}

impl Default for BinRt {
    fn default() -> Self {
        BinRt { lines: [vec![0.0; LINE], vec![0.0; LINE]], w: 0, lp: [0.0; 2], prop: [-1.0; 2], df: [0.0; 2], rear: [0.0; 2] }
    }
}

/// Lettura con interpolazione lineare a `d` campioni nel passato rispetto a `wi`.
fn tap(line: &[f32], wi: usize, d: f32) -> f32 {
    let len = line.len();
    let di = d.floor();
    let f = d - di;
    let i0 = (wi + len - (di as usize % len)) % len;
    let i1 = (i0 + len - 1) % len;
    line[i0] * (1.0 - f) + line[i1] * f
}

impl BinRt {
    /// Elabora il blocco: `mono` = sorgente mono (L e R uguali, un solo puck).
    pub fn process(&mut self, p: &BinPan, mono: bool, l: &mut [f32], r: &mut [f32], sr: f32) {
        let n = l.len().min(r.len());
        let srcs: Vec<f32> = if mono { vec![p.angle] } else { vec![p.angle - p.spread / 2.0, p.angle + p.spread / 2.0] };
        let mut out_l = vec![0f32; n];
        let mut out_r = vec![0f32; n];
        let max_d = (LINE - 4) as f32;
        for (k, a) in srcs.iter().enumerate() {
            let (az, el, dist) = derive(p, *a);
            let (_, far, g_near, g_far, cut, left) = crate::surfx::hrtf_angle(az, el, sr);
            let gd = distance_gain(dist);
            // Doppler: ritardo di propagazione, interpolato lungo il blocco (cambio d'intonazione).
            let target = if p.doppler { (dist / C * sr).min(max_d / 2.0) } else { 0.0 };
            let from = if self.prop[k] < 0.0 { target } else { self.prop[k] };
            self.prop[k] = target;
            let a_lp = (-2.0 * std::f32::consts::PI * cut / sr).exp();
            // Dietro la testa il padiglione scherma gli acuti (passa-basso a 5 kHz, dosato).
            let rear = rear_amount(az, el);
            let a_rear = (-2.0 * std::f32::consts::PI * 5000.0 / sr).exp();
            let w0 = self.w;
            for i in 0..n {
                let x = if mono { 0.5 * (l[i] + r[i]) } else if k == 0 { l[i] } else { r[i] };
                self.rear[k] = x * (1.0 - a_rear) + self.rear[k] * a_rear;
                let x = x + rear * (self.rear[k] - x);
                let wi = (w0 + i) % LINE;
                self.lines[k][wi] = x;
                let dp = from + (target - from) * (i as f32 + 1.0) / n as f32;
                let near = tap(&self.lines[k], wi, dp) * g_near * gd;
                let d = tap(&self.lines[k], wi, (dp + far as f32).min(max_d)) * gd;
                self.lp[k] = d * (1.0 - a_lp) + self.lp[k] * a_lp;
                let farv = self.lp[k] * g_far;
                if left {
                    out_l[i] += near;
                    out_r[i] += farv;
                } else {
                    out_r[i] += near;
                    out_l[i] += farv;
                }
            }
        }
        self.w = (self.w + n) % LINE;
        // Compensazione campo diffuso: mensola sugli acuti (+3 dB sopra ~4 kHz) che riporta neutro
        // il timbro medio dell'ascolto binaurale in cuffia.
        if p.diffuse_field {
            let a = (-2.0 * std::f32::consts::PI * 4000.0 / sr).exp();
            let k = 10f32.powf(3.0 / 20.0) - 1.0;
            for (c, out) in [&mut out_l, &mut out_r].into_iter().enumerate() {
                for v in out.iter_mut() {
                    self.df[c] = *v * (1.0 - a) + self.df[c] * a;
                    *v += k * (*v - self.df[c]);
                }
            }
        }
        l[..n].copy_from_slice(&out_l);
        r[..n].copy_from_slice(&out_r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48000.0;

    fn run(p: &BinPan, sig: impl Fn(usize) -> f32, blocks: usize) -> (Vec<f32>, Vec<f32>) {
        let mut rt = BinRt::default();
        let (mut ol, mut or) = (Vec::new(), Vec::new());
        for b in 0..blocks {
            let mut l: Vec<f32> = (0..128).map(|i| sig(b * 128 + i)).collect();
            let mut r = l.clone();
            rt.process(p, true, &mut l, &mut r, SR);
            ol.extend(l);
            or.extend(r);
        }
        (ol, or)
    }
    fn energy(v: &[f32]) -> f32 {
        v.iter().map(|x| x * x).sum()
    }
    fn sine(i: usize) -> f32 {
        (i as f32 * 0.07).sin()
    }

    /// A destra più forte a destra; davanti simmetrico.
    #[test]
    fn destra_piu_forte_a_destra() {
        let (l, r) = run(&BinPan { angle: 90.0, ..Default::default() }, sine, 20);
        assert!(energy(&r) > energy(&l) * 2.0);
        let (l, r) = run(&BinPan::default(), sine, 20);
        assert!((energy(&l) - energy(&r)).abs() < 0.05 * energy(&l));
    }

    /// Sferico: al centro del piano la sorgente è sopra la testa (simmetrica) e alla distanza Size;
    /// il bordo è all'altezza delle orecchie.
    #[test]
    fn sferico_centro_sopra_la_testa() {
        let p = BinPan { spherical: true, distance: 0.0, angle: 90.0, ..Default::default() };
        let (_, el, d) = derive(&p, p.angle);
        assert!((el - 90.0).abs() < 1e-3 && (d - SIZE_DEFAULT).abs() < 1e-3);
        let (_, el, _) = derive(&BinPan { spherical: true, distance: 1.0, ..Default::default() }, 0.0);
        assert!(el.abs() < 1e-3);
    }

    /// Planare: l'offset verticale alza la sorgente; l'inclinazione la alza verso la sua direzione
    /// e la abbassa dalla parte opposta.
    #[test]
    fn planare_offset_e_inclinazione() {
        let (_, el, _) = derive(&BinPan { vertical_offset: 0.5, ..Default::default() }, 0.0);
        assert!(el > 20.0, "{el}");
        let p = BinPan { distance: 1.0, tilt_amount: 30.0, tilt_direction: 0.0, ..Default::default() };
        let (_, front, _) = derive(&p, 0.0);
        let (_, back, _) = derive(&p, 180.0);
        assert!(front > 25.0 && back < -25.0, "{front} {back}");
    }

    /// Size: un piano più grande allontana la sorgente e abbassa il livello.
    #[test]
    fn size_allontana() {
        let near = run(&BinPan { distance: 1.0, size: 1.0, ..Default::default() }, sine, 20);
        let far = run(&BinPan { distance: 1.0, size: 4.0, ..Default::default() }, sine, 20);
        assert!(energy(&far.0) < energy(&near.0) * 0.2);
    }

    /// Doppler: l'impulso arriva dopo d/c secondi; senza Doppler subito.
    #[test]
    fn doppler_ritardo_di_propagazione() {
        let p = BinPan { distance: 1.0, size: 3.43, doppler: true, diffuse_field: false, ..Default::default() };
        let (l, _) = run(&p, |i| if i == 0 { 1.0 } else { 0.0 }, 10);
        let pk = l.iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap().0;
        assert!((pk as i32 - 480).abs() <= 2, "picco a {pk}, atteso 480 (10 ms)");
        let (l, _) = run(&BinPan { doppler: false, ..p }, |i| if i == 0 { 1.0 } else { 0.0 }, 10);
        let pk = l.iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap().0;
        assert!(pk < 4, "{pk}");
    }

    /// Doppler: mentre la sorgente si allontana l'intonazione scende di v/c; senza Doppler resta.
    #[test]
    fn doppler_cambia_intonazione_in_movimento() {
        let f0 = 1000.0;
        let freq = |doppler: bool| {
            let mut rt = BinRt::default();
            let mut out = Vec::new();
            // Size cresce di 34,3 m/s (blocchi da 480 campioni = 10 ms → 0,343 m a blocco): −10 %.
            for b in 0..40 {
                let p = BinPan { distance: 1.0, size: 1.0 + 0.343 * b as f32, doppler, diffuse_field: false, ..Default::default() };
                let mut l: Vec<f32> = (0..480).map(|i| ((b * 480 + i) as f32 * 2.0 * std::f32::consts::PI * f0 / SR).sin()).collect();
                let mut r = l.clone();
                rt.process(&p, true, &mut l, &mut r, SR);
                out.extend(l);
            }
            // Frequenza dai passaggi per lo zero nella seconda metà.
            let seg = &out[9600..19200];
            let z = seg.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
            z as f32 / (seg.len() as f32 / SR)
        };
        let (on, off) = (freq(true), freq(false));
        assert!((off - f0).abs() < 8.0, "senza Doppler {off}");
        assert!((on - 900.0).abs() < 12.0, "con Doppler {on}, atteso 900 Hz");
    }

    /// Spread (stereo): a 0° i due canali coincidono davanti; aperto, il canale sinistro va a
    /// sinistra e il destro a destra.
    #[test]
    fn spread_apre_i_canali() {
        let go = |spread: f32, left_only: bool| {
            let mut rt = BinRt::default();
            let p = BinPan { spread, ..Default::default() };
            let (mut el, mut er) = (0.0, 0.0);
            for b in 0..20 {
                let x: Vec<f32> = (0..128).map(|i| sine(b * 128 + i)).collect();
                let (mut l, mut r) = if left_only { (x, vec![0.0; 128]) } else { (vec![0.0; 128], x) };
                rt.process(&p, false, &mut l, &mut r, SR);
                el += energy(&l);
                er += energy(&r);
            }
            (el, er)
        };
        let (l, r) = go(0.0, true);
        assert!((l - r).abs() < 0.05 * l, "spread 0: {l} {r}");
        let (l, r) = go(120.0, true);
        assert!(l > r * 1.5, "canale sinistro a sinistra: {l} {r}");
        let (l, r) = go(120.0, false);
        assert!(r > l * 1.5, "canale destro a destra: {l} {r}");
    }

    /// Distanza (raggio del puck): più lontano dal centro, livello più basso.
    #[test]
    fn raggio_del_puck_allontana() {
        let near = run(&BinPan { distance: 0.4, size: 3.0, ..Default::default() }, sine, 20);
        let far = run(&BinPan { distance: 1.0, size: 3.0, ..Default::default() }, sine, 20);
        assert!(energy(&far.0) < energy(&near.0) * 0.3);
    }

    /// Sferico contro Planare sull'audio: con il puck a metà raggio a destra, in Sferico la
    /// sorgente è alta (45°) e alla distanza Size: meno differenza tra le orecchie e meno livello.
    #[test]
    fn sferico_cambia_il_suono() {
        let base = BinPan { angle: 90.0, distance: 0.5, size: 2.0, ..Default::default() };
        let (pl, pr) = run(&base, sine, 20);
        let (sl, sr) = run(&BinPan { spherical: true, ..base }, sine, 20);
        assert!(energy(&pr) / energy(&pl) > energy(&sr) / energy(&sl) * 1.2, "ILD planare maggiore");
        assert!(energy(&sr) < energy(&pr) * 0.5, "sferico più lontano (2 m contro 1 m)");
    }

    /// Offset verticale e inclinazione sull'audio: la sorgente si alza e si allontana, quindi la
    /// differenza tra le orecchie e il livello scendono; l'inclinazione agisce verso la sua direzione.
    #[test]
    fn offset_e_inclinazione_cambiano_il_suono() {
        let base = BinPan { angle: 90.0, distance: 1.0, ..Default::default() };
        let (bl, br) = run(&base, sine, 20);
        let (ol, or) = run(&BinPan { vertical_offset: 1.0, ..base }, sine, 20);
        assert!(energy(&or) < energy(&br) * 0.7 && energy(&br) / energy(&bl) > energy(&or) / energy(&ol) * 1.1);
        // Inclinato verso destra (90°): la sorgente a destra sale; verso davanti (0°) resta dov'è.
        let (_, tr) = run(&BinPan { tilt_amount: 45.0, tilt_direction: 90.0, ..base }, sine, 20);
        assert!(energy(&tr) < energy(&br) * 0.7, "{} {}", energy(&tr), energy(&br));
        let (_, fr) = run(&BinPan { tilt_amount: 45.0, tilt_direction: 0.0, ..base }, sine, 20);
        assert!((energy(&fr) / energy(&br) - 1.0).abs() < 0.02);
    }

    /// Metà inferiore del piano = dietro la testa: gli acuti sono schermati, i bassi no.
    #[test]
    fn dietro_meno_acuti() {
        let hi = |i: usize| (i as f32 * 2.0 * std::f32::consts::PI * 12000.0 / SR).sin();
        let lo = |i: usize| (i as f32 * 2.0 * std::f32::consts::PI * 200.0 / SR).sin();
        let front = BinPan { angle: 0.0, ..Default::default() };
        let back = BinPan { angle: 180.0, ..Default::default() };
        assert!(energy(&run(&back, hi, 40).0) < energy(&run(&front, hi, 40).0) * 0.5);
        let (a, b) = (energy(&run(&back, lo, 40).0), energy(&run(&front, lo, 40).0));
        assert!((a / b - 1.0).abs() < 0.05, "{a} {b}");
    }

    /// Compensazione campo diffuso: più energia sugli acuti, invariata sui bassi.
    #[test]
    fn campo_diffuso_alza_gli_acuti() {
        let hi = |i: usize| (i as f32 * 2.0 * std::f32::consts::PI * 10000.0 / SR).sin();
        let lo = |i: usize| (i as f32 * 2.0 * std::f32::consts::PI * 100.0 / SR).sin();
        let on = BinPan { diffuse_field: true, ..Default::default() };
        let off = BinPan { diffuse_field: false, ..Default::default() };
        assert!(energy(&run(&on, hi, 40).0) > energy(&run(&off, hi, 40).0) * 1.5);
        let (a, b) = (energy(&run(&on, lo, 40).0), energy(&run(&off, lo, 40).0));
        assert!((a / b - 1.0).abs() < 0.1, "{a} {b}");
    }
}
