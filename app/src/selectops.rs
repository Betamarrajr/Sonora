//! Comandi di selezione e incolla del menu contestuale dell'area tracce, come in Logic:
//! Incolla e sostituisci, Incolla in posizione originale, Seleziona tutto all'interno dei
//! localizzatori, Regioni vuote, Seleziona regioni sovrapposte, Seleziona regioni mute.

use engine::Region;

use crate::app::{Clipboard, SonoraApp};

impl SonoraApp {
    fn set_region_selection(&mut self, ids: Vec<(u64, u64)>) {
        self.clear_region_selection();
        if let Some(&(t, r)) = ids.first() {
            self.select_region(t, r);
            self.region_sel = ids.iter().map(|x| x.1).collect();
        }
    }

    fn all_regions(&self) -> Vec<(u64, Region)> {
        self.project.tracks.iter().flat_map(|t| t.regions.iter().map(move |r| (t.id, r.clone()))).collect()
    }

    /// Incolla e sostituisci: le regioni coperte dall'incolla vengono rimosse prima.
    pub fn paste_replace(&mut self) {
        let Some(Clipboard::Regions(regions)) = self.clipboard.clone() else {
            self.paste();
            return;
        };
        let pos = self.position().max(0.0) as u64;
        let first = regions.iter().map(|(_, r)| r.start).min().unwrap_or(0);
        let last = regions.iter().map(|(_, r)| r.end()).max().unwrap_or(first);
        let (a, b) = (pos, pos + (last - first));
        let single = regions.iter().all(|(t, _)| *t == regions[0].0);
        let tracks: Vec<u64> = if single { vec![self.selected_track.unwrap_or(regions[0].0)] } else { regions.iter().map(|x| x.0).collect() };
        for t in tracks {
            if let Some(tr) = self.project.track_mut(t) {
                tr.regions.retain(|r| r.end() <= a || r.start >= b);
            }
        }
        self.paste();
    }

    /// Incolla in posizione originale: stesse tracce e stesse posizioni della copia.
    pub fn paste_original(&mut self) {
        let Some(clip) = self.clipboard.clone() else { return };
        match clip {
            Clipboard::Regions(regions) => {
                let mut ids = Vec::new();
                for (t, r) in regions {
                    let id = self.project.alloc_id();
                    if let Some(tr) = self.project.track_mut(t) {
                        tr.regions.push(Region { id, ..r });
                        ids.push((t, id));
                    }
                }
                self.set_region_selection(ids);
            }
            Clipboard::Notes(_) | Clipboard::Chords(_) => self.paste(),
        }
    }

    /// Seleziona tutto all'interno dei localizzatori.
    pub fn select_inside_locators(&mut self) {
        let (a, b) = (self.project.loop_start, self.project.loop_end);
        let ids = self.all_regions().into_iter().filter(|(_, r)| r.start < b && r.end() > a).map(|(t, r)| (t, r.id)).collect();
        self.set_region_selection(ids);
    }

    /// Regioni vuote (regioni MIDI senza eventi).
    pub fn select_empty_regions(&mut self) {
        let ids = self.all_regions().into_iter().filter(|(_, r)| r.audio.is_none() && r.notes.is_empty() && r.takes.is_empty()).map(|(t, r)| (t, r.id)).collect();
        self.set_region_selection(ids);
    }

    /// Seleziona regioni sovrapposte (sulla stessa traccia).
    pub fn select_overlapped_regions(&mut self) {
        let mut ids = Vec::new();
        for t in &self.project.tracks {
            for r in &t.regions {
                if t.regions.iter().any(|o| o.id != r.id && o.start < r.end() && o.end() > r.start) {
                    ids.push((t.id, r.id));
                }
            }
        }
        self.set_region_selection(ids);
    }

    /// Seleziona regioni mute.
    pub fn select_muted_regions(&mut self) {
        let ids = self.all_regions().into_iter().filter(|(_, r)| r.muted).map(|(t, r)| (t, r.id)).collect();
        self.set_region_selection(ids);
    }

    pub fn any_overlapped(&self) -> bool {
        self.project.tracks.iter().any(|t| t.regions.iter().any(|r| t.regions.iter().any(|o| o.id != r.id && o.start < r.end() && o.end() > r.start)))
    }
}
