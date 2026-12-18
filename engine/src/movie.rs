//! Filmato del progetto (Fase 18): riferimento al file, posizione, regione, volume e la logica
//! pura di sincronizzazione «posizione del progetto → tempo del filmato → fotogramma».
//!
//! Tutti i tempi sono in secondi. I tempi «assoluti» sono secondi SMPTE reali
//! (`sync::smpte_secs`: comprendono l'inizio SMPTE del progetto, es. 01:00:00:00);
//! i tempi «del filmato» sono secondi dall'inizio del file.

use crate::timecode::{FrameRate, Timecode};
use serde::{Deserialize, Serialize};

/// Un solo filmato per progetto (come in Logic). `path == None`: nessun filmato.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MovieSettings {
    /// Percorso del file (assoluto, o relativo alla cartella del progetto se copiato).
    pub path: Option<String>,
    /// Durata del file (s), frequenza fotogrammi e dimensioni originali (lette all'apertura).
    pub duration: f64,
    pub fps: f64,
    pub width: u32,
    pub height: u32,
    /// Impostazioni progetto ▸ Filmato ▸ Posizione filmato: tempo assoluto del fotogramma 0.
    pub movie_pos: f64,
    /// Bordi della regione filmato (tempo assoluto): fuori dalla regione non si vede nulla.
    pub border_start: f64,
    pub border_end: f64,
    /// Volume della traccia audio incorporata (dB) e Mute.
    pub volume_db: f32,
    pub mute: bool,
    /// Impostazioni progetto ▸ Risorse ▸ Copia il file del filmato nel progetto.
    pub copy_into_project: bool,
}

impl Default for MovieSettings {
    fn default() -> Self {
        MovieSettings {
            path: None,
            duration: 0.0,
            fps: 25.0,
            width: 0,
            height: 0,
            movie_pos: 0.0,
            border_start: 0.0,
            border_end: 0.0,
            volume_db: 0.0,
            mute: false,
            copy_into_project: false,
        }
    }
}

/// Dati letti dal file all'apertura.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MovieInfo {
    pub duration: f64,
    pub fps: f64,
    pub width: u32,
    pub height: u32,
}

/// Minimo volume del cursore Volume filmato (sotto = silenzio).
pub const MIN_DB: f32 = -60.0;

impl MovieSettings {
    pub fn is_default(&self) -> bool {
        *self == MovieSettings::default()
    }

    pub fn loaded(&self) -> bool {
        self.path.is_some()
    }

    /// Imposta un nuovo filmato: posizione `start` (di solito il tempo SMPTE dell'inizio del
    /// progetto) e regione sull'intero file. Volume, Mute e «Copia nel progetto» restano.
    pub fn open(&mut self, path: &str, info: MovieInfo, start: f64) {
        self.path = Some(path.to_string());
        self.duration = info.duration.max(0.0);
        self.fps = if info.fps.is_finite() && info.fps > 0.0 { info.fps } else { 25.0 };
        self.width = info.width;
        self.height = info.height;
        self.movie_pos = start;
        self.border_start = start;
        self.border_end = start + self.duration;
    }

    /// Rimuovi filmato: tutti i riferimenti al file spariscono dal progetto.
    pub fn remove(&mut self) {
        let keep = (self.volume_db, self.mute, self.copy_into_project);
        *self = MovieSettings::default();
        (self.volume_db, self.mute, self.copy_into_project) = keep;
    }

    /// Durata di un fotogramma (s).
    pub fn frame_dur(&self) -> f64 {
        1.0 / self.fps.max(1.0)
    }

    /// Numero di fotogrammi del file (almeno 1).
    pub fn frame_count(&self) -> u64 {
        ((self.duration * self.fps).round() as u64).max(1)
    }

    /// Proporzioni dell'immagine (larghezza / altezza).
    pub fn aspect(&self) -> f32 {
        if self.width == 0 || self.height == 0 { 16.0 / 9.0 } else { self.width as f32 / self.height as f32 }
    }

    /// Posizione filmato: sposta l'intero filmato (file e regione insieme).
    pub fn set_movie_pos(&mut self, v: f64) {
        let d = v - self.movie_pos;
        self.movie_pos = v;
        self.border_start += d;
        self.border_end += d;
    }

    /// Posizione regione: sposta la regione (stessa lunghezza) sopra il filmato, che resta fermo.
    /// La regione non esce dal file.
    pub fn set_region_pos(&mut self, v: f64) {
        let len = self.region_len();
        let lo = self.movie_pos;
        let hi = (self.movie_pos + self.duration - len).max(lo);
        self.border_start = v.clamp(lo, hi);
        self.border_end = self.border_start + len;
    }

    /// Bordi della regione: inizio (tra l'inizio del file e la fine della regione meno un fotogramma).
    pub fn set_border_start(&mut self, v: f64) {
        let hi = (self.border_end - self.frame_dur()).max(self.movie_pos);
        self.border_start = v.clamp(self.movie_pos, hi);
    }

    /// Bordi della regione: fine (tra l'inizio della regione più un fotogramma e la fine del file).
    pub fn set_border_end(&mut self, v: f64) {
        let end = self.movie_pos + self.duration;
        let lo = (self.border_start + self.frame_dur()).min(end);
        self.border_end = v.clamp(lo, end);
    }

    /// Lunghezza della regione (s).
    pub fn region_len(&self) -> f64 {
        (self.border_end - self.border_start).max(0.0)
    }

    /// Tempo del filmato da mostrare al tempo assoluto `abs` (s). `fine_frames` è la regolazione
    /// Impostazioni ▸ Filmato ▸ «Da filmato a progetto» (in fotogrammi). None fuori dalla regione.
    pub fn movie_time_at(&self, abs: f64, fine_frames: f64) -> Option<f64> {
        if !self.loaded() || abs < self.border_start || abs >= self.border_end {
            return None;
        }
        let t = abs - self.movie_pos + fine_frames * self.frame_dur();
        Some(t.clamp(0.0, (self.duration - self.frame_dur() * 0.5).max(0.0)))
    }

    /// Fotogramma (0…n−1) che contiene il tempo del filmato `t`.
    pub fn frame_index(&self, t: f64) -> u64 {
        let f = (t.max(0.0) * self.fps + 1e-6).floor() as u64;
        f.min(self.frame_count() - 1)
    }

    /// Tempo del filmato in cui inizia il fotogramma `n`.
    pub fn frame_time(&self, n: u64) -> f64 {
        n as f64 * self.frame_dur()
    }

    /// Fotogramma da mostrare al tempo assoluto `abs` (posizione di riproduzione).
    pub fn frame_at(&self, abs: f64, fine_frames: f64) -> Option<u64> {
        self.movie_time_at(abs, fine_frames).map(|t| self.frame_index(t))
    }

    /// Inverso: tempo assoluto in cui si vede il tempo del filmato `t` (cursore della finestra
    /// Filmato → il cursore di riproduzione «insegue» la posizione).
    pub fn abs_for_movie_time(&self, t: f64, fine_frames: f64) -> f64 {
        self.movie_pos + t - fine_frames * self.frame_dur()
    }

    /// Guadagno lineare della traccia audio incorporata (Volume filmato e Mute).
    pub fn gain(&self) -> f32 {
        if self.mute || self.volume_db <= MIN_DB { 0.0 } else { 10f32.powf(self.volume_db / 20.0) }
    }

    /// Miniature della traccia Filmato: posizione x e fotogramma di ognuna.
    ///
    /// Come in Logic: tutti i fotogrammi sono allineati a sinistra (il bordo sinistro di una
    /// miniatura è esattamente alla posizione del suo fotogramma), tranne l'ultimo, allineato a
    /// destra: si vedono sempre il primo e l'ultimo fotogramma, a qualsiasi zoom. Il numero dipende
    /// dalla larghezza della miniatura (altezza della traccia × proporzioni) e dallo zoom.
    /// `x_of`: tempo assoluto → x; `abs_of`: x → tempo assoluto; `vis`: intervallo x visibile.
    pub fn thumbnails(&self, thumb_w: f32, x_of: &dyn Fn(f64) -> f32, abs_of: &dyn Fn(f32) -> f64, vis: (f32, f32)) -> Vec<(f32, u64)> {
        let mut out = Vec::new();
        if !self.loaded() || thumb_w < 1.0 || self.region_len() <= 0.0 {
            return out;
        }
        let x0 = x_of(self.border_start);
        let x1 = x_of(self.border_end);
        let first = self.frame_index(self.border_start - self.movie_pos);
        let last = self.frame_index(self.border_end - self.movie_pos - self.frame_dur() * 0.5);
        // Ultima miniatura allineata a destra (se non c'è spazio, resta solo la prima).
        let last_x = (x1 - thumb_w).max(x0);
        let frame_x = |f: u64| x_of(self.movie_pos + self.frame_time(f)).max(x0);
        // Partenza vicino al bordo visibile, su una griglia fissa rispetto all'inizio della regione
        // (le miniature non «saltano» scorrendo la vista).
        let mut x = x0;
        let mut f = first;
        // La prima miniatura si vede sempre (anche se l'ultima la copre in parte).
        let mut force = true;
        if vis.0 - thumb_w > x0 {
            let k = ((vis.0 - x0) / thumb_w).floor() - 1.0;
            if k > 0.0 {
                let xc = x0 + k * thumb_w;
                let t = abs_of(xc) - self.movie_pos;
                f = ((t * self.fps - 1e-6).ceil().max(0.0) as u64).max(first);
                x = frame_x(f);
                force = false;
            }
        }
        while f < last && (force || x + thumb_w <= last_x + 0.5) && x <= vis.1 {
            force = false;
            if x + thumb_w >= vis.0 {
                out.push((x, f));
            }
            // Fotogramma successivo: il primo che inizia dopo la fine di questa miniatura.
            let t = abs_of(x + thumb_w) - self.movie_pos;
            let nf = ((t * self.fps - 1e-6).ceil().max(0.0) as u64).max(f + 1);
            f = nf;
            x = frame_x(f);
        }
        if last_x + thumb_w >= vis.0 && last_x <= vis.1 && (out.is_empty() || out.last().is_some_and(|&(_, lf)| lf != last) || last == first) {
            out.push((last_x, last));
        }
        out
    }
}

/// Tempo SMPTE (s) → «hh:mm:ss:ff» (o «;» in drop frame) con la frequenza del progetto.
pub fn format_smpte(secs: f64, rate: FrameRate) -> String {
    Timecode::from_secs(secs, rate).format(rate, false)
}

/// «hh:mm:ss:ff» → tempo SMPTE (s).
pub fn parse_smpte(text: &str, rate: FrameRate) -> Option<f64> {
    Timecode::parse(text, rate).map(|tc| tc.to_secs(rate))
}

/// Tempo SMPTE del progetto alla posizione `tick` (stessa base della posizione del filmato).
pub fn abs_at(p: &crate::model::Project, tick: f64) -> f64 {
    crate::sync::smpte_secs(p, tick)
}

/// Posizione (tick) del tempo SMPTE `s`.
pub fn tick_at(p: &crate::model::Project, s: f64) -> f64 {
    crate::sync::tick_at_smpte(p, s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn movie() -> MovieSettings {
        let mut m = MovieSettings::default();
        m.open("clip.mp4", MovieInfo { duration: 10.0, fps: 25.0, width: 1920, height: 1080 }, 0.0);
        m
    }

    #[test]
    fn apertura_e_rimozione() {
        let mut m = movie();
        assert!(m.loaded());
        assert_eq!((m.border_start, m.border_end), (0.0, 10.0));
        assert_eq!(m.frame_count(), 250);
        m.volume_db = -6.0;
        m.remove();
        assert!(!m.loaded());
        assert_eq!(m.volume_db, -6.0);
        assert_eq!(m.duration, 0.0);
    }

    #[test]
    fn posizione_e_fotogramma() {
        let mut m = movie();
        assert_eq!(m.frame_at(0.0, 0.0), Some(0));
        assert_eq!(m.frame_at(1.0, 0.0), Some(25));
        assert_eq!(m.frame_at(1.039, 0.0), Some(25));
        assert_eq!(m.frame_at(1.04, 0.0), Some(26));
        assert_eq!(m.frame_at(10.0, 0.0), None);
        assert_eq!(m.frame_at(-0.1, 0.0), None);
        // Posizione filmato a 2 s: al tempo 2 s si vede il fotogramma 0.
        m.set_movie_pos(2.0);
        assert_eq!((m.border_start, m.border_end), (2.0, 12.0));
        assert_eq!(m.frame_at(1.9, 0.0), None);
        assert_eq!(m.frame_at(2.0, 0.0), Some(0));
        assert_eq!(m.frame_at(3.0, 0.0), Some(25));
        // «Da filmato a progetto»: +2 fotogrammi.
        assert_eq!(m.frame_at(3.0, 2.0), Some(27));
        assert_eq!(m.frame_at(3.0, -1.0), Some(24));
        // Inverso.
        let t = m.frame_time(50);
        assert!((m.abs_for_movie_time(t, 0.0) - 4.0).abs() < 1e-9);
        assert_eq!(m.frame_at(m.abs_for_movie_time(t, 2.0), 2.0), Some(50));
        // Ultimo fotogramma mai oltre il file.
        assert_eq!(m.frame_at(11.999, 5.0), Some(249));
    }

    #[test]
    fn bordi_e_posizione_regione() {
        let mut m = movie();
        m.set_border_start(2.0);
        m.set_border_end(5.0);
        assert_eq!(m.region_len(), 3.0);
        assert_eq!(m.frame_at(1.0, 0.0), None);
        assert_eq!(m.frame_at(2.0, 0.0), Some(50));
        assert_eq!(m.frame_at(5.0, 0.0), None);
        // Posizione regione: la regione si sposta, il filmato no.
        m.set_region_pos(6.0);
        assert_eq!((m.border_start, m.border_end), (6.0, 9.0));
        assert_eq!(m.frame_at(6.0, 0.0), Some(150));
        m.set_region_pos(100.0);
        assert_eq!((m.border_start, m.border_end), (7.0, 10.0));
        // I bordi non escono dal file e non si incrociano.
        m.set_border_end(50.0);
        assert_eq!(m.border_end, 10.0);
        m.set_border_start(20.0);
        assert!((m.border_start - (10.0 - 0.04)).abs() < 1e-9);
        m.set_border_start(-3.0);
        assert_eq!(m.border_start, 0.0);
        // Posizione filmato sposta tutto.
        m.set_movie_pos(1.0);
        assert_eq!((m.border_start, m.border_end), (1.0, 11.0));
    }

    #[test]
    fn volume_e_mute() {
        let mut m = movie();
        assert_eq!(m.gain(), 1.0);
        m.volume_db = -6.0;
        assert!((m.gain() - 0.501).abs() < 0.01);
        m.mute = true;
        assert_eq!(m.gain(), 0.0);
        m.mute = false;
        m.volume_db = MIN_DB;
        assert_eq!(m.gain(), 0.0);
    }

    #[test]
    fn miniature_prima_e_ultima() {
        let m = movie();
        // 10 px al secondo: regione 0…100 px; miniature larghe 16 px.
        let x_of = |s: f64| (s * 10.0) as f32;
        let abs_of = |x: f32| x as f64 / 10.0;
        let th = m.thumbnails(16.0, &x_of, &abs_of, (0.0, 1000.0));
        assert_eq!(th.first(), Some(&(0.0, 0)));
        assert_eq!(th.last(), Some(&(84.0, 249)));
        // Allineate a sinistra sul proprio fotogramma, senza sovrapposizioni.
        for w in th.windows(2) {
            assert!(w[1].0 >= w[0].0 + 16.0 - 0.01, "{th:?}");
            assert!(w[1].1 > w[0].1);
        }
        for &(x, f) in &th[..th.len() - 1] {
            assert!((x - x_of(m.frame_time(f))).abs() < 0.01);
        }
        // Zoom molto ridotto: restano solo la prima e l'ultima.
        let x_of2 = |s: f64| (s * 2.0) as f32;
        let abs_of2 = |x: f32| x as f64 / 2.0;
        let th = m.thumbnails(16.0, &x_of2, &abs_of2, (0.0, 1000.0));
        assert_eq!(th, vec![(0.0, 0), (4.0, 249)]);
        // Zoom molto ampio (ogni fotogramma più largo della miniatura): fotogrammi consecutivi.
        let x_of3 = |s: f64| (s * 1000.0) as f32;
        let abs_of3 = |x: f32| x as f64 / 1000.0;
        let th = m.thumbnails(16.0, &x_of3, &abs_of3, (0.0, 200.0));
        assert_eq!(&th[..3], &[(0.0, 0), (40.0, 1), (80.0, 2)]);
        // Partenza vicino al bordo visibile: nessuna miniatura fuori vista.
        let th = m.thumbnails(16.0, &x_of3, &abs_of3, (5000.0, 5200.0));
        assert!(th.iter().all(|&(x, _)| x + 16.0 >= 5000.0 && x <= 5200.0));
        assert!(th.iter().any(|&(_, f)| f == 125));
    }

    #[test]
    fn smpte_e_inizio_progetto() {
        let r = FrameRate::F25;
        assert_eq!(format_smpte(3661.48, r), "01:01:01:12");
        assert_eq!(parse_smpte("01:01:01:12", r).map(|s| (s * 100.0).round()), Some(366148.0));
        assert_eq!(format_smpte(1.5, FrameRate::F29_97D).contains(';'), true);
        // Apertura con l'inizio SMPTE del progetto (01:00:00:00 di default): il fotogramma 0
        // si vede all'inizio del progetto.
        let mut p = crate::model::Project::default();
        let start = abs_at(&p, 0.0);
        let mut m = MovieSettings::default();
        m.open("a.mov", MovieInfo { duration: 4.0, fps: 25.0, width: 640, height: 360 }, start);
        assert_eq!(m.frame_at(abs_at(&p, 0.0), 0.0), Some(0));
        // Una battuta a 120 bpm = 2 s = 50 fotogrammi.
        let bar = crate::model::PPQ as f64 * 4.0;
        assert_eq!(m.frame_at(abs_at(&p, bar), 0.0), Some(50));
        // Il ritmo cambia la posizione musicale, non il tempo del filmato.
        p.bpm = 60.0;
        assert_eq!(m.frame_at(abs_at(&p, bar), 0.0), None);
        assert_eq!(m.frame_at(abs_at(&p, bar / 2.0), 0.0), Some(50));
        assert!((tick_at(&p, m.abs_for_movie_time(2.0, 0.0)) - bar / 2.0).abs() < 1e-6);
    }
}
