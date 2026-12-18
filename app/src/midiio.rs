//! File MIDI standard: File → Esporta → Selezione come file MIDI, e importazione.

use crate::app::SonoraApp;
use engine::lang::tx;
use engine::{InstrumentKind, Note, Region};

impl SonoraApp {
    /// Note delle regioni MIDI scelte, con i parametri della regione e i loop applicati.
    fn smf_tracks(&self, only: &[u64]) -> Vec<engine::smf::SmfTrack> {
        let mut out = Vec::new();
        for t in &self.project.tracks {
            let regs: Vec<&Region> = t.regions.iter().filter(|r| r.audio.is_none() && (only.is_empty() || only.contains(&r.id))).collect();
            if regs.is_empty() {
                continue;
            }
            let mut notes: Vec<Note> = Vec::new();
            for r in regs {
                let end = self.project.region_play_end(t, r);
                let mut s = r.start;
                loop {
                    for n in &r.notes {
                        let pn = r.playback_note(n);
                        let at = s + pn.start;
                        if pn.start < r.length && at < end {
                            notes.push(Note { start: at, length: pn.length.min(end - at).max(1), ..pn });
                        }
                    }
                    if !r.looped || r.length == 0 {
                        break;
                    }
                    s += r.length;
                    if s >= end {
                        break;
                    }
                }
            }
            notes.sort_by_key(|n| (n.start, n.pitch));
            out.push(engine::smf::SmfTrack { name: t.name.clone(), channel: t.params.out_channel(), notes });
        }
        out
    }

    /// File → Esporta → Selezione come file MIDI (formato 1; formato 0 con l'impostazione e una sola regione).
    pub fn export_midi_file(&mut self) {
        let sel = self.selected_region_ids();
        self.export_midi_regions(&sel);
    }

    /// Esporta le regioni indicate (tutte le regioni MIDI se l'elenco è vuoto).
    pub fn export_midi_regions(&mut self, sel: &[u64]) {
        let sel = sel.to_vec();
        let tracks = self.smf_tracks(&sel);
        if tracks.is_empty() {
            self.status = tx("Nessuna regione MIDI da esportare", "No MIDI regions to export").into();
            return;
        }
        let name = crate::bounce::safe(&self.project.name);
        let Some(mut path) = crate::ctlsurf::file_dialog().add_filter("MIDI", &["mid"]).set_file_name(format!("{name}.mid")).save_file() else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("mid");
        }
        let format0 = self.editing.midi_format0 && sel.len() == 1;
        let bytes = engine::smf::write(&self.project, &tracks, format0);
        self.status = match std::fs::write(&path, bytes) {
            Ok(()) => engine::tf!("File MIDI esportato in {}", "MIDI file exported to {}", path.display()),
            Err(e) => engine::tf!("Esportazione non riuscita: {e}", "Export failed: {e}"),
        };
    }

    /// Importa un file MIDI: una traccia strumento per ogni traccia e canale del file.
    pub fn import_midi_file(&mut self, path: &std::path::Path) {
        let parsed = std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| engine::smf::read(&b));
        let data = match parsed {
            Ok(d) => d,
            Err(e) => {
                self.status = engine::tf!("File MIDI non valido: {e}", "Invalid MIDI file: {e}");
                return;
            }
        };
        // In un progetto vuoto il tempo del file diventa quello del progetto.
        if let Some(bpm) = data.tempo {
            if self.project.tracks.iter().all(|t| t.regions.is_empty()) {
                self.project.bpm = bpm;
            }
        }
        let mut last = None;
        for (name, ch, notes) in data.tracks {
            let id = self.project.add_track(InstrumentKind::Synth);
            let rid = self.project.alloc_id();
            let region = engine::smf::region_from(&self.project, rid, &name, notes);
            if let Some(t) = self.project.track_mut(id) {
                t.name = name;
                t.params.midi_out_channel = ch + 1;
                t.regions.push(region);
            }
            last = Some(id);
        }
        match last {
            Some(id) => {
                self.selected_track = Some(id);
                self.status = engine::tf!("Importato {}", "Imported {}", path.display());
            }
            None => self.status = tx("Il file MIDI non contiene note", "The MIDI file contains no notes").into(),
        }
    }
}
