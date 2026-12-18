//! Fase 18 (agente C): marcatori di taglio scena del filmato e stato dell'audio del filmato.
//!
//! - Rilevamento dei tagli di scena: differenza tra fotogrammi consecutivi (istogramma del colore e
//!   griglia di luminosità/colore ridotta) con una soglia fissa, come "Crea marcatori scena filmato".
//! - Marcatori di scena: marcatori bloccati SMPTE (restano allo stesso tempo assoluto se il ritmo
//!   cambia), con l'icona dell'orologio; conversione da/a marcatori standard.
//! - Set di marcatori: il set attivo è `Project::markers`; gli altri sono conservati qui.
//! L'audio incorporato (volume, Mute) è in `Project::movie` (agente B).

use crate::model::{Marker, Project};
use serde::{Deserialize, Serialize};

/// Stato della fase nel progetto (`Project::movie_cut`).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct MovieCutState {
    /// Id dei marcatori di scena nel set attivo (bloccati alla posizione SMPTE).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scene: Vec<u64>,
    /// Nome del set di marcatori attivo ("" = Senza nome).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub set_name: String,
    /// Set di marcatori non attivi.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sets: Vec<MarkerSet>,
}

/// Set di marcatori conservato (non attivo).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct MarkerSet {
    pub name: String,
    pub markers: Vec<Marker>,
    #[serde(default)]
    pub scene: Vec<u64>,
}

// ---------------------------------------------------------------------------------------------
// Rilevamento dei tagli di scena
// ---------------------------------------------------------------------------------------------

/// Fotogramma RGB a 8 bit (3 byte per pixel, righe contigue).
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<u8>,
}

impl Frame {
    /// Fotogramma di un solo colore.
    pub fn solid(w: usize, h: usize, c: [u8; 3]) -> Frame {
        Frame { w, h, rgb: c.iter().copied().cycle().take(w * h * 3).collect() }
    }

    fn px(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y * self.w + x) * 3;
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }
}

const GRID_W: usize = 16;
const GRID_H: usize = 9;
const BINS: usize = 64;

/// Impronta di un fotogramma: griglia ridotta (media RGB per cella) e istogramma per canale.
#[derive(Clone, Debug, PartialEq)]
pub struct Signature {
    grid: Vec<[f32; 3]>,
    hist: Vec<f32>,
}

/// Soglia fissa del rilevamento (come in Logic: una sola soglia valida per cartoni, riprese
/// dal vero, grafica al computer…).
pub const SCENE_THRESHOLD: f32 = 0.28;
/// Quanto un taglio deve superare la variazione media dei fotogrammi precedenti (moto rapido).
const PEAK_RATIO: f32 = 2.5;
/// Distanza minima tra due tagli (secondi).
pub const MIN_SCENE_SECS: f64 = 0.2;

/// Impronta del fotogramma (indipendente dalla risoluzione).
pub fn signature(f: &Frame) -> Signature {
    let mut grid = vec![[0f32; 3]; GRID_W * GRID_H];
    let mut cnt = vec![0u32; GRID_W * GRID_H];
    let mut hist = vec![0f32; BINS * 3];
    if f.w == 0 || f.h == 0 || f.rgb.len() < f.w * f.h * 3 {
        return Signature { grid, hist };
    }
    // Al massimo ~160×90 campioni: basta per l'impronta e resta veloce sui filmati HD.
    let sx = (f.w / 160).max(1);
    let sy = (f.h / 90).max(1);
    let mut n = 0f32;
    let mut y = 0;
    while y < f.h {
        let gy = y * GRID_H / f.h;
        let mut x = 0;
        while x < f.w {
            let gx = x * GRID_W / f.w;
            let p = f.px(x, y);
            let g = &mut grid[gy * GRID_W + gx];
            for c in 0..3 {
                g[c] += p[c] as f32 / 255.0;
                hist[c * BINS + p[c] as usize * BINS / 256] += 1.0;
            }
            cnt[gy * GRID_W + gx] += 1;
            n += 1.0;
            x += sx;
        }
        y += sy;
    }
    for (g, &k) in grid.iter_mut().zip(&cnt) {
        if k > 0 {
            for v in g.iter_mut() {
                *v /= k as f32;
            }
        }
    }
    for h in hist.iter_mut() {
        *h /= n.max(1.0);
    }
    Signature { grid, hist }
}

/// Differenza tra due impronte, 0 (uguali) … 1 (opposte).
pub fn distance(a: &Signature, b: &Signature) -> f32 {
    // Istogramma: distanza tra le distribuzioni cumulative (0..1) per canale, media dei canali.
    // Con la cumulativa un piccolo cambio di luce (dissolvenza) dà una distanza piccola.
    let mut h = 0f32;
    for c in 0..3 {
        let (mut ca, mut cb, mut s) = (0f32, 0f32, 0f32);
        for i in 0..BINS {
            ca += a.hist[c * BINS + i];
            cb += b.hist[c * BINS + i];
            s += (ca - cb).abs();
        }
        h += s / BINS as f32;
    }
    h /= 3.0;
    // Griglia: differenza media assoluta dei colori delle celle.
    let g: f32 = a.grid.iter().zip(&b.grid).map(|(p, q)| ((p[0] - q[0]).abs() + (p[1] - q[1]).abs() + (p[2] - q[2]).abs()) / 3.0).sum::<f32>() / a.grid.len().max(1) as f32;
    // La griglia pesa di più: due scene con colori simili ma composizione diversa sono un taglio.
    (0.4 * h + 0.6 * g * 2.0).min(1.0)
}

/// Rilevatore dei tagli a flusso: si passano i fotogrammi in ordine con il loro tempo.
/// La decisione su un fotogramma arriva con il successivo (per scartare i lampi di un fotogramma).
#[derive(Default)]
pub struct CutDetector {
    prev2: Option<Signature>,
    prev: Option<(f64, Signature, f32)>,
    history: std::collections::VecDeque<f32>,
    last_cut: Option<f64>,
    /// Il fotogramma dopo un lampo torna alla scena: non è un taglio.
    after_flash: bool,
    pub cuts: Vec<f64>,
}

impl CutDetector {
    pub fn new() -> Self {
        Self::default()
    }

    /// Aggiunge il fotogramma al tempo `t` (secondi del filmato).
    pub fn push(&mut self, t: f64, f: &Frame) {
        let sig = signature(f);
        let d = self.prev.as_ref().map(|(_, s, _)| distance(s, &sig)).unwrap_or(0.0);
        // Valuta il fotogramma precedente (candidato) ora che si conosce il successivo.
        if let Some((tp, sp, dp)) = self.prev.take() {
            let mean = if self.history.is_empty() { 0.0 } else { self.history.iter().sum::<f32>() / self.history.len() as f32 };
            let flash = self.prev2.as_ref().is_some_and(|s2| distance(s2, &sig) < SCENE_THRESHOLD * 0.5) && d >= SCENE_THRESHOLD;
            let gap_ok = self.last_cut.is_none_or(|l| tp - l >= MIN_SCENE_SECS);
            let after = std::mem::replace(&mut self.after_flash, flash && dp >= SCENE_THRESHOLD);
            if after || self.after_flash {
                // Lampo (un solo fotogramma diverso): né taglio né variazione media.
            } else if dp >= SCENE_THRESHOLD && dp >= mean * PEAK_RATIO && gap_ok {
                self.cuts.push(tp);
                self.last_cut = Some(tp);
                self.history.clear();
            } else {
                self.history.push_back(dp);
                if self.history.len() > 8 {
                    self.history.pop_front();
                }
            }
            self.prev2 = Some(sp);
        }
        self.prev = Some((t, sig, d));
    }

    /// Fine del filmato: valuta l'ultimo fotogramma.
    pub fn finish(mut self) -> Vec<f64> {
        if let Some((tp, _, dp)) = self.prev.take() {
            let mean = if self.history.is_empty() { 0.0 } else { self.history.iter().sum::<f32>() / self.history.len() as f32 };
            if dp >= SCENE_THRESHOLD && dp >= mean * PEAK_RATIO && self.last_cut.is_none_or(|l| tp - l >= MIN_SCENE_SECS) {
                self.cuts.push(tp);
            }
        }
        self.cuts
    }
}

/// Tempi (secondi del filmato) dei tagli di scena nei fotogrammi dati.
pub fn detect_scene_cuts(frames: impl IntoIterator<Item = (f64, Frame)>) -> Vec<f64> {
    let mut d = CutDetector::new();
    for (t, f) in frames {
        d.push(t, &f);
    }
    d.finish()
}

// ---------------------------------------------------------------------------------------------
// Marcatori di scena
// ---------------------------------------------------------------------------------------------

/// Il marcatore `id` è un marcatore di scena?
pub fn is_scene(p: &Project, id: u64) -> bool {
    p.movie_cut.scene.contains(&id)
}

/// Crea i marcatori di scena per i tagli `cuts` (secondi del filmato; `tick_of` dà la posizione
/// nel progetto di un tempo del filmato), solo dentro `range` (tick, fine esclusa). I marcatori già
/// presenti sulla stessa posizione non si duplicano. Restituisce quanti ne ha creati.
pub fn create_scene_markers(p: &mut Project, cuts: &[f64], tick_of: &dyn Fn(&Project, f64) -> f64, range: (u64, u64)) -> usize {
    let mut n = 0;
    let mut k = p.markers.iter().filter(|m| p.movie_cut.scene.contains(&m.id)).count();
    for &c in cuts {
        let tick = tick_of(p, c).round().max(0.0) as u64;
        if tick < range.0 || tick >= range.1 || p.markers.iter().any(|m| m.tick == tick) {
            continue;
        }
        k += 1;
        let id = p.alloc_id();
        p.markers.push(Marker { id, tick, name: crate::tf!("Scena {}", "Scene {}", k), length: 0, text: String::new(), color: None });
        p.movie_cut.scene.push(id);
        n += 1;
    }
    p.normalize_markers();
    n
}

/// Rimuove i marcatori di scena nell'intervallo (tick, fine esclusa). Restituisce quanti.
pub fn remove_scene_markers(p: &mut Project, range: (u64, u64)) -> usize {
    let gone: Vec<u64> = p.markers.iter().filter(|m| p.movie_cut.scene.contains(&m.id) && m.tick >= range.0 && m.tick < range.1).map(|m| m.id).collect();
    p.markers.retain(|m| !gone.contains(&m.id));
    p.movie_cut.scene.retain(|id| !gone.contains(id));
    gone.len()
}

/// Rimuove tutti i marcatori di scena (il set resta).
pub fn remove_all_scene_markers(p: &mut Project) -> usize {
    remove_scene_markers(p, (0, u64::MAX))
}

/// Converti in marcatore standard / di scena.
pub fn set_scene(p: &mut Project, id: u64, scene: bool) {
    if !p.markers.iter().any(|m| m.id == id) {
        return;
    }
    p.movie_cut.scene.retain(|x| *x != id);
    if scene {
        p.movie_cut.scene.push(id);
    }
}

/// Toglie dall'elenco i marcatori di scena che non esistono più (eliminati o tagliati).
pub fn prune(p: &mut Project) {
    let ids: Vec<u64> = p.markers.iter().map(|m| m.id).collect();
    p.movie_cut.scene.retain(|id| ids.contains(id));
}

/// Blocco SMPTE dei marcatori di scena: se il ritmo cambia, tornano allo stesso tempo assoluto.
pub fn keep_scene_markers(before: &Project, now: &mut Project) {
    // Solo se il ritmo è cambiato (uno spostamento a mano del marcatore resta).
    if now.movie_cut.scene.is_empty() || (before.bpm == now.bpm && before.tempo_changes == now.tempo_changes) {
        return;
    }
    let scene = now.movie_cut.scene.clone();
    let mut moved = false;
    for m in now.markers.iter_mut().filter(|m| scene.contains(&m.id)) {
        let Some(old) = before.markers.iter().find(|o| o.id == m.id) else { continue };
        let secs = before.tick_to_seconds(old.tick as f64);
        let probe = Project { tempo_changes: now.tempo_changes.clone(), bpm: now.bpm, ..Project::default() };
        let t = probe.seconds_to_tick(secs).round().max(0.0) as u64;
        if t != m.tick {
            m.tick = t;
            moved = true;
        }
    }
    if moved {
        now.normalize_markers();
    }
}

// ---------------------------------------------------------------------------------------------
// Set di marcatori
// ---------------------------------------------------------------------------------------------

/// Nome visibile del set attivo.
pub fn active_set_name(p: &Project) -> String {
    if p.movie_cut.set_name.is_empty() { crate::lang::tx("Senza nome", "Untitled").to_string() } else { p.movie_cut.set_name.clone() }
}

/// Mette da parte il set attivo e attiva un set nuovo (vuoto) con il nome dato.
pub fn new_set(p: &mut Project, name: &str) {
    let cur = MarkerSet { name: active_set_name(p), markers: std::mem::take(&mut p.markers), scene: std::mem::take(&mut p.movie_cut.scene) };
    p.movie_cut.sets.push(cur);
    p.movie_cut.set_name = name.to_string();
}

/// Attiva il set conservato `i` (quello attivo va tra i conservati).
pub fn switch_set(p: &mut Project, i: usize) {
    if i >= p.movie_cut.sets.len() {
        return;
    }
    let s = p.movie_cut.sets.remove(i);
    let cur = MarkerSet { name: active_set_name(p), markers: std::mem::replace(&mut p.markers, s.markers), scene: std::mem::replace(&mut p.movie_cut.scene, s.scene) };
    p.movie_cut.sets.insert(i, cur);
    p.movie_cut.set_name = s.name;
}

/// Elimina il set attivo (con i suoi marcatori); diventa attivo il primo conservato, se c'è.
pub fn delete_set(p: &mut Project) {
    p.markers.clear();
    p.movie_cut.scene.clear();
    p.movie_cut.set_name.clear();
    if !p.movie_cut.sets.is_empty() {
        let s = p.movie_cut.sets.remove(0);
        p.markers = s.markers;
        p.movie_cut.scene = s.scene;
        p.movie_cut.set_name = s.name;
    }
}

/// Duplica il set attivo e attiva la copia.
pub fn duplicate_set(p: &mut Project) {
    let name = crate::tf!("{} copia", "{} copy", active_set_name(p));
    let markers = p.markers.clone();
    let scene = p.movie_cut.scene.clone();
    new_set(p, &name);
    // Id nuovi per le copie.
    for mut m in markers {
        let old = m.id;
        m.id = p.alloc_id();
        if scene.contains(&old) {
            p.movie_cut.scene.push(m.id);
        }
        p.markers.push(m);
    }
}

/// Intervallo "automatico" (tick): selezione a cornice, poi ciclo, poi regioni selezionate, poi tutto.
pub fn auto_range(marquee: Option<(u64, u64)>, cycle: Option<(u64, u64)>, regions: Option<(u64, u64)>) -> (u64, u64) {
    marquee.or(cycle).or(regions).filter(|r| r.1 > r.0).unwrap_or((0, u64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(w: usize, h: usize, seed: u32, base: [u8; 3], amp: i32) -> Frame {
        let mut s = seed.wrapping_mul(2654435761).max(1);
        let mut rgb = Vec::with_capacity(w * h * 3);
        for _ in 0..w * h {
            for c in base {
                s ^= s << 13;
                s ^= s >> 17;
                s ^= s << 5;
                let v = c as i32 + (s % (2 * amp as u32 + 1)) as i32 - amp;
                rgb.push(v.clamp(0, 255) as u8);
            }
        }
        Frame { w, h, rgb }
    }

    /// Scena con un quadrato chiaro che si sposta (movimento, nessun taglio).
    fn moving(w: usize, h: usize, i: usize, bg: [u8; 3]) -> Frame {
        let mut f = Frame::solid(w, h, bg);
        let x0 = (i * 2) % (w - 12);
        for y in 10..22 {
            for x in x0..x0 + 12 {
                let k = (y * w + x) * 3;
                f.rgb[k..k + 3].copy_from_slice(&[240, 240, 200]);
            }
        }
        f
    }

    #[test]
    fn rileva_i_tagli_tra_scene() {
        let fps = 25.0;
        let mut frames = Vec::new();
        for i in 0..100 {
            let f = if i < 40 {
                moving(64, 36, i, [20, 40, 120])
            } else if i < 70 {
                noise(64, 36, i as u32, [200, 120, 40], 10)
            } else {
                moving(64, 36, i, [10, 140, 30])
            };
            frames.push((i as f64 / fps, f));
        }
        let cuts = detect_scene_cuts(frames);
        assert_eq!(cuts.len(), 2, "{cuts:?}");
        assert!((cuts[0] - 40.0 / fps).abs() < 1e-9);
        assert!((cuts[1] - 70.0 / fps).abs() < 1e-9);
    }

    #[test]
    fn dissolvenza_e_lampo_non_sono_tagli() {
        let mut frames = Vec::new();
        // Dissolvenza lenta dal nero al bianco in 50 fotogrammi.
        for i in 0..50u32 {
            let v = (i * 255 / 49) as u8;
            frames.push((i as f64 / 25.0, Frame::solid(32, 18, [v, v, v])));
        }
        // Lampo di un solo fotogramma dentro una scena ferma.
        for i in 50..80u32 {
            let c = if i == 65 { [255, 255, 0] } else { [255, 255, 255] };
            frames.push((i as f64 / 25.0, Frame::solid(32, 18, c)));
        }
        assert!(detect_scene_cuts(frames).is_empty());
    }

    #[test]
    fn taglio_con_colori_simili_ma_composizione_diversa() {
        // Metà sinistra chiara → metà destra chiara: stesso istogramma, griglia opposta.
        let half = |left: bool| {
            let mut f = Frame::solid(32, 18, [0, 0, 0]);
            for y in 0..18 {
                for x in 0..32 {
                    if (x < 16) == left {
                        let k = (y * 32 + x) * 3;
                        f.rgb[k..k + 3].copy_from_slice(&[255, 255, 255]);
                    }
                }
            }
            f
        };
        let frames: Vec<(f64, Frame)> = (0..20).map(|i| (i as f64 * 0.04, half(i < 10))).collect();
        let cuts = detect_scene_cuts(frames);
        assert_eq!(cuts.len(), 1);
        assert!((cuts[0] - 0.4).abs() < 1e-9);
    }

    #[test]
    fn distanza_minima_tra_tagli() {
        // Alternanza rapidissima di due scene: al massimo un taglio ogni MIN_SCENE_SECS.
        let frames: Vec<(f64, Frame)> = (0..40).map(|i| (i as f64 * 0.04, Frame::solid(16, 9, if (i / 2) % 2 == 0 { [0, 0, 0] } else { [255, 0, 0] }))).collect();
        let cuts = detect_scene_cuts(frames);
        for w in cuts.windows(2) {
            assert!(w[1] - w[0] >= MIN_SCENE_SECS - 1e-9);
        }
    }

    #[test]
    fn marcatori_di_scena_bloccati_smpte() {
        let mut p = Project::default();
        p.bpm = 120.0;
        let n = create_scene_markers(&mut p, &[1.0, 2.0, 3.0], &|p, c| p.seconds_to_tick(0.5 + c), (0, u64::MAX));
        assert_eq!(n, 3);
        assert_eq!(p.movie_cut.scene.len(), 3);
        // 1,5 s a 120 BPM = 3 battiti.
        assert_eq!(p.markers[0].tick, crate::PPQ * 3);
        // Ripetere non duplica.
        assert_eq!(create_scene_markers(&mut p, &[1.0], &|p, c| p.seconds_to_tick(0.5 + c), (0, u64::MAX)), 0);
        // Un marcatore normale non si sposta, quelli di scena sì.
        let id = p.alloc_id();
        p.markers.push(Marker { id, tick: crate::PPQ * 8, name: "M".into(), length: 0, text: String::new(), color: None });
        let before = p.clone();
        p.bpm = 60.0;
        keep_scene_markers(&before, &mut p);
        let first = p.markers.iter().find(|m| m.id == before.markers[0].id).unwrap().clone();
        assert_eq!(first.tick, (crate::PPQ as f64 * 1.5) as u64);
        assert_eq!(p.markers.iter().find(|m| m.id == id).unwrap().tick, crate::PPQ * 8);
        // Converti in standard: non è più bloccato.
        set_scene(&mut p, first.id, false);
        assert!(!is_scene(&p, first.id));
        set_scene(&mut p, id, true);
        assert!(is_scene(&p, id));
    }

    #[test]
    fn rimozione_per_intervallo_e_totale() {
        let mut p = Project::default();
        p.bpm = 120.0;
        create_scene_markers(&mut p, &[0.5, 1.0, 1.5, 2.0], &|p, c| p.seconds_to_tick(0.0 + c), (0, u64::MAX));
        let id = p.alloc_id();
        p.markers.push(Marker { id, tick: 10, name: "M".into(), length: 0, text: String::new(), color: None });
        // Intervallo dei primi due (0,5 s e 1 s = 1 e 2 battiti).
        assert_eq!(remove_scene_markers(&mut p, (crate::PPQ, crate::PPQ * 2 + 1)), 2);
        assert_eq!(p.markers.len(), 3);
        // Tutti i marcatori di scena: il normale resta.
        assert_eq!(remove_all_scene_markers(&mut p), 2);
        assert_eq!(p.markers.len(), 1);
        assert!(p.movie_cut.scene.is_empty());
        // Solo dentro l'intervallo dato.
        assert_eq!(create_scene_markers(&mut p, &[0.5, 3.0], &|p, c| p.seconds_to_tick(0.0 + c), (0, crate::PPQ * 2)), 1);
    }

    #[test]
    fn set_di_marcatori() {
        let mut p = Project::default();
        let id = p.alloc_id();
        p.markers.push(Marker { id, tick: 0, name: "A".into(), length: 0, text: String::new(), color: None });
        new_set(&mut p, "Tagli");
        assert!(p.markers.is_empty());
        create_scene_markers(&mut p, &[1.0], &|p, c| p.seconds_to_tick(0.0 + c), (0, u64::MAX));
        assert_eq!(active_set_name(&p), "Tagli");
        switch_set(&mut p, 0);
        assert_eq!(p.markers[0].name, "A");
        assert!(p.movie_cut.scene.is_empty());
        switch_set(&mut p, 0);
        assert_eq!(p.movie_cut.scene.len(), 1);
        duplicate_set(&mut p);
        assert_eq!(p.movie_cut.sets.len(), 2);
        assert_eq!(p.movie_cut.scene.len(), 1);
        assert_ne!(p.movie_cut.scene[0], p.movie_cut.sets[1].scene[0]);
        delete_set(&mut p);
        assert_eq!(p.movie_cut.sets.len(), 1);
        assert_eq!(active_set_name(&p), p.movie_cut.set_name);
    }

    #[test]
    fn intervallo_automatico() {
        assert_eq!(auto_range(Some((1, 2)), Some((3, 4)), Some((5, 6))), (1, 2));
        assert_eq!(auto_range(None, Some((3, 4)), Some((5, 6))), (3, 4));
        assert_eq!(auto_range(None, None, Some((5, 6))), (5, 6));
        assert_eq!(auto_range(None, None, None), (0, u64::MAX));
    }

    /// Prova manuale: SONORA_TEST_RGB=fotogrammi rgb24 160×90 a 25 fps.
    #[test]
    #[ignore]
    fn fotogrammi_veri() {
        let Ok(p) = std::env::var("SONORA_TEST_RGB") else { return };
        let b = std::fs::read(p).unwrap();
        let fs = 160 * 90 * 3;
        let frames = b.chunks_exact(fs).enumerate().map(|(i, c)| (i as f64 / 25.0, Frame { w: 160, h: 90, rgb: c.to_vec() }));
        eprintln!("tagli: {:?}", detect_scene_cuts(frames));
    }
}
