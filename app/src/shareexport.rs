//! Esportazione del progetto in XML di Final Cut Pro e importazione di partiture MusicXML.

use crate::app::SonoraApp;
use eframe::egui;
use eframe::egui::RichText;
use engine::{InstrumentKind, Note, PPQ, Project, Region, tx};

// ================================================================== XML di Final Cut Pro

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Tempo FCPXML razionale ("n/48000s").
fn fcp(secs: f64, rate: u32) -> String {
    format!("{}/{}s", (secs.max(0.0) * rate as f64).round() as u64, rate)
}

/// URL di file per un percorso assoluto (anche Windows: file:///C:/…).
fn file_url(p: &std::path::Path) -> String {
    let s = p.display().to_string().replace('\\', "/");
    let mut out = String::from("file://");
    if !s.starts_with('/') {
        out.push('/');
    }
    for c in s.chars() {
        match c {
            ' ' => out.push_str("%20"),
            '#' => out.push_str("%23"),
            '%' => out.push_str("%25"),
            '?' => out.push_str("%3F"),
            c => out.push(c),
        }
    }
    out
}

/// Progetto come FCPXML 1.10: ogni traccia audio diventa una corsia (lane) con le sue regioni.
/// Le tracce MIDI vanno prima trasformate in audio (Bounce in posizione), come per Final Cut Pro.
pub fn project_fcpxml(p: &Project, project_path: Option<&std::path::Path>) -> (String, usize, usize) {
    let rate = 48000u32;
    let mut assets = String::new();
    let mut clips = String::new();
    let mut used: Vec<u64> = Vec::new();
    let mut skipped_midi = 0;
    let mut n_clips = 0;
    let mut end = 0.0f64;
    for (lane, t) in p.tracks.iter().filter(|t| !t.channel_only && t.stack.is_none()).enumerate() {
        if !t.is_audio() {
            if t.regions.iter().any(|r| !r.notes.is_empty()) {
                skipped_midi += 1;
            }
            continue;
        }
        for r in t.regions.iter().filter(|r| !r.muted) {
            let Some(c) = r.audio.as_ref() else { continue };
            let Some(f) = p.audio_file(c.file) else { continue };
            if !used.contains(&f.id) {
                used.push(f.id);
                let path = crate::audiopool::resolve(&f.path, project_path);
                let dur = f.frames as f64 / f.sample_rate.max(1) as f64;
                assets += &format!(
                    "    <asset id=\"a{}\" name=\"{}\" start=\"0s\" duration=\"{}\" hasAudio=\"1\" audioSources=\"1\" audioChannels=\"{}\" audioRate=\"{}\">\n      <media-rep kind=\"original-media\" src=\"{}\"/>\n    </asset>\n",
                    f.id,
                    esc(&f.name),
                    fcp(dur, rate),
                    f.channels.max(1),
                    f.sample_rate,
                    esc(&file_url(&path))
                );
            }
            let t0 = p.tick_to_seconds(r.start as f64);
            let t1 = p.tick_to_seconds(r.end() as f64);
            let src = c.offset as f64 / f.sample_rate.max(1) as f64;
            let dur = (t1 - t0).min(c.frames as f64 / f.sample_rate.max(1) as f64).max(0.001);
            end = end.max(t0 + dur);
            let gain = t.volume_db + c.gain_db;
            clips += &format!(
                "            <asset-clip ref=\"a{}\" lane=\"{}\" offset=\"{}\" start=\"{}\" duration=\"{}\" name=\"{}\" audioRole=\"music\">\n              <adjust-volume amount=\"{:+.1}dB\"/>\n{}            </asset-clip>\n",
                f.id,
                lane + 1,
                fcp(t0, rate),
                fcp(src, rate),
                fcp(dur, rate),
                esc(&r.name),
                gain,
                if t.pan.abs() > 1e-3 { format!("              <adjust-panner mode=\"1\" amount=\"{:.0}\"/>\n", t.pan * 100.0) } else { String::new() }
            );
            n_clips += 1;
        }
    }
    let total = fcp(end.max(1.0), rate);
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE fcpxml>\n<fcpxml version=\"1.10\">\n  <resources>\n    <format id=\"r0\" name=\"FFVideoFormat1080p25\" frameDuration=\"1/25s\" width=\"1920\" height=\"1080\"/>\n{assets}  </resources>\n  <library>\n    <event name=\"Sonora\">\n      <project name=\"{}\">\n        <sequence format=\"r0\" duration=\"{total}\" tcStart=\"0s\" tcFormat=\"NDF\" audioLayout=\"stereo\" audioRate=\"48k\">\n          <spine>\n            <gap name=\"Gap\" offset=\"0s\" start=\"0s\" duration=\"{total}\">\n{clips}            </gap>\n          </spine>\n        </sequence>\n      </project>\n    </event>\n  </library>\n</fcpxml>\n",
        esc(&p.name)
    );
    (xml, n_clips, skipped_midi)
}

pub fn export_fcpxml(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_export_fcpxml {
        return;
    }
    let mut open = true;
    let audio_regions: usize = app.project.tracks.iter().filter(|t| t.is_audio()).map(|t| t.regions.iter().filter(|r| r.audio.is_some()).count()).sum();
    let midi_tracks = app.project.tracks.iter().filter(|t| !t.is_audio() && t.regions.iter().any(|r| !r.notes.is_empty())).count();
    egui::Window::new(tx("Esporta progetto in XML di Final Cut Pro", "Export Project to Final Cut Pro XML")).open(&mut open).default_width(380.0).show(ctx, |ui| {
        ui.label(format!("{}: {audio_regions}", tx("Regioni audio", "Audio regions")));
        if midi_tracks > 0 {
            ui.label(RichText::new(engine::tf!("{} tracce MIDI non sono incluse: esegui prima il bounce in posizione.", "{} MIDI tracks are not included: bounce them in place first.", midi_tracks)).size(10.5).color(crate::theme::TEXT_DIM));
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.add_enabled(audio_regions > 0, crate::theme::btnw(ui, RichText::new(tx("Esporta…", "Export…")).strong())).clicked() {
                if let Some(mut path) = crate::ctlsurf::file_dialog().add_filter("Final Cut Pro XML", &["fcpxml"]).set_file_name(format!("{}.fcpxml", app.project.name)).save_file() {
                    if path.extension().is_none() {
                        path.set_extension("fcpxml");
                    }
                    let (xml, n, _) = project_fcpxml(&app.project, app.path.as_deref());
                    app.status = match std::fs::write(&path, xml) {
                        Ok(()) => engine::tf!("Esportate {n} regioni in {}", "Exported {n} regions to {}", path.display()),
                        Err(e) => e.to_string(),
                    };
                    app.show_export_fcpxml = false;
                }
            }
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                app.show_export_fcpxml = false;
            }
        });
    });
    if !open {
        app.show_export_fcpxml = false;
    }
}

// ================================================================== MusicXML

/// Parte letta da un MusicXML: nome e note (tick assoluti).
pub struct XmlPart {
    pub name: String,
    pub notes: Vec<Note>,
}

pub struct XmlScore {
    pub parts: Vec<XmlPart>,
    pub tempo: Option<f64>,
    pub sig: Option<(u32, u32)>,
    pub fifths: Option<i8>,
    pub title: Option<String>,
}

/// Legge una partitura MusicXML (partwise, non compressa): altezze, durate, accordi, legature di
/// valore, backup/forward fra righi e voci, tempo in chiave, armatura e tempo metronomico.
pub fn parse_musicxml(text: &str) -> Result<XmlScore, String> {
    let doc = roxmltree::Document::parse_with_options(text, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).map_err(|e| e.to_string())?;
    let root = doc.root_element();
    if root.has_tag_name("score-timewise") {
        return Err(tx("Il formato MusicXML timewise non è supportato: esporta in formato partwise", "Timewise MusicXML is not supported: export as partwise").into());
    }
    if !root.has_tag_name("score-partwise") {
        return Err(tx("Il file non è una partitura MusicXML", "The file is not a MusicXML score").into());
    }
    let child_text = |n: roxmltree::Node, tag: &str| n.children().find(|c| c.has_tag_name(tag)).and_then(|c| c.text()).map(|s| s.trim().to_string());
    let names: std::collections::HashMap<String, String> = root
        .descendants()
        .filter(|n| n.has_tag_name("score-part"))
        .map(|sp| (sp.attribute("id").unwrap_or_default().to_string(), child_text(sp, "part-name").unwrap_or_default()))
        .collect();
    let title = root.descendants().find(|n| n.has_tag_name("work-title") || n.has_tag_name("movement-title")).and_then(|n| n.text()).map(|s| s.trim().to_string());
    let mut out = XmlScore { parts: Vec::new(), tempo: None, sig: None, fifths: None, title };
    for part in root.children().filter(|n| n.has_tag_name("part")) {
        let id = part.attribute("id").unwrap_or_default();
        let mut divisions = 1.0f64;
        let mut pos = 0.0f64; // in semiminime
        let mut last_start = 0.0f64;
        let mut notes: Vec<Note> = Vec::new();
        // Note legate in attesa di proseguire: altezza → indice.
        let mut open_ties: std::collections::HashMap<u8, usize> = Default::default();
        for m in part.children().filter(|n| n.has_tag_name("measure")) {
            for el in m.children().filter(|n| n.is_element()) {
                match el.tag_name().name() {
                    "attributes" => {
                        if let Some(d) = child_text(el, "divisions").and_then(|d| d.parse::<f64>().ok()) {
                            divisions = d.max(1e-6);
                        }
                        if out.sig.is_none() {
                            if let Some(t) = el.children().find(|c| c.has_tag_name("time")) {
                                if let (Some(b), Some(u)) = (child_text(t, "beats").and_then(|v| v.parse().ok()), child_text(t, "beat-type").and_then(|v| v.parse().ok())) {
                                    out.sig = Some((b, u));
                                }
                            }
                        }
                        if out.fifths.is_none() {
                            out.fifths = el.children().find(|c| c.has_tag_name("key")).and_then(|k| child_text(k, "fifths")).and_then(|v| v.parse().ok());
                        }
                    }
                    "direction" | "sound" => {
                        if out.tempo.is_none() {
                            let snd = if el.has_tag_name("sound") { Some(el) } else { el.descendants().find(|c| c.has_tag_name("sound")) };
                            out.tempo = snd.and_then(|s| s.attribute("tempo")).and_then(|t| t.parse().ok()).or_else(|| el.descendants().find(|c| c.has_tag_name("per-minute")).and_then(|c| c.text()).and_then(|t| t.trim().parse().ok()));
                        }
                    }
                    "backup" => pos -= child_text(el, "duration").and_then(|d| d.parse::<f64>().ok()).unwrap_or(0.0) / divisions,
                    "forward" => pos += child_text(el, "duration").and_then(|d| d.parse::<f64>().ok()).unwrap_or(0.0) / divisions,
                    "note" => {
                        if el.children().any(|c| c.has_tag_name("grace")) {
                            continue;
                        }
                        let dur = child_text(el, "duration").and_then(|d| d.parse::<f64>().ok()).unwrap_or(0.0) / divisions;
                        let chord = el.children().any(|c| c.has_tag_name("chord"));
                        let start = if chord { last_start } else { pos };
                        if !chord {
                            last_start = pos;
                            pos += dur;
                        }
                        let pitch = el.children().find(|c| c.has_tag_name("pitch")).and_then(|p| {
                            let step = child_text(p, "step")?;
                            let alter: f64 = child_text(p, "alter").and_then(|a| a.parse().ok()).unwrap_or(0.0);
                            let oct: i32 = child_text(p, "octave")?.parse().ok()?;
                            let pc = match step.as_str() {
                                "C" => 0,
                                "D" => 2,
                                "E" => 4,
                                "F" => 5,
                                "G" => 7,
                                "A" => 9,
                                "B" => 11,
                                _ => return None,
                            };
                            Some(((oct + 1) * 12 + pc + alter.round() as i32).clamp(0, 127) as u8)
                        });
                        let Some(pitch) = pitch else { continue };
                        let ties: Vec<&str> = el.children().filter(|c| c.has_tag_name("tie")).filter_map(|c| c.attribute("type")).collect();
                        let st = (start * PPQ as f64).round().max(0.0) as u64;
                        let len = (dur * PPQ as f64).round().max(1.0) as u64;
                        if ties.contains(&"stop") {
                            if let Some(&k) = open_ties.get(&pitch) {
                                let n = &mut notes[k];
                                n.length = (st + len).saturating_sub(n.start);
                                if !ties.contains(&"start") {
                                    open_ties.remove(&pitch);
                                }
                                continue;
                            }
                        }
                        let vel = el.attribute("dynamics").and_then(|d| d.parse::<f64>().ok()).map(|d| (d * 0.9).clamp(1.0, 127.0) as u8).unwrap_or(90);
                        notes.push(Note::new(pitch, st, len, vel));
                        if ties.contains(&"start") {
                            open_ties.insert(pitch, notes.len() - 1);
                        }
                    }
                    _ => {}
                }
            }
        }
        notes.sort_by_key(|n| (n.start, n.pitch));
        let name = names.get(id).cloned().filter(|n| !n.is_empty()).unwrap_or_else(|| id.to_string());
        out.parts.push(XmlPart { name, notes });
    }
    Ok(out)
}

impl SonoraApp {
    pub fn import_musicxml_file(&mut self, path: &std::path::Path, replace: bool) {
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mxl")) {
            self.status = tx("I file MusicXML compressi (.mxl) non sono supportati: usa un file .musicxml o .xml", "Compressed MusicXML (.mxl) is not supported: use a .musicxml or .xml file").into();
            return;
        }
        let parsed = std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|t| parse_musicxml(&t));
        let score = match parsed {
            Ok(s) => s,
            Err(e) => {
                self.status = engine::tf!("MusicXML non valido: {e}", "Invalid MusicXML: {e}");
                return;
            }
        };
        if replace {
            self.project.tracks.clear();
            self.selected_region = None;
        }
        let empty = self.project.tracks.iter().all(|t| t.regions.is_empty());
        if empty {
            if let Some(bpm) = score.tempo {
                self.project.bpm = bpm.clamp(5.0, 990.0);
            }
            if let Some((b, u)) = score.sig {
                self.project.beats_per_bar = b.max(1);
                self.project.beat_unit = u.max(1);
            }
            if let Some(f) = score.fifths {
                // Armatura come tonalità maggiore del progetto.
                let root = [11u8, 6, 1, 8, 3, 10, 5, 0, 7, 2, 9, 4, 11, 6, 1][(f.clamp(-7, 7) + 7) as usize];
                self.project.key_changes.retain(|k| k.tick != 0);
                self.project.key_changes.push(engine::model::KeyChange { tick: 0, root, minor: false });
            }
            if let Some(t) = &score.title {
                self.project.score_settings.title = t.clone();
            }
        }
        let mut made = 0;
        let mut last = None;
        for part in score.parts.into_iter().filter(|p| !p.notes.is_empty()) {
            let id = self.project.add_track(InstrumentKind::Synth);
            let rid = self.project.alloc_id();
            let end = part.notes.iter().map(|n| n.start + n.length).max().unwrap_or(PPQ);
            let bar = self.project.bar_at(end.saturating_sub(1));
            let region = Region::new(rid, part.name.clone(), 0, bar.end(), part.notes);
            if let Some(t) = self.project.track_mut(id) {
                t.name = part.name;
                t.regions.push(region);
            }
            made += 1;
            last = Some((id, rid));
        }
        match last {
            Some((t, r)) => {
                self.select_region(t, r);
                self.status = engine::tf!("Importate {made} parti da {}", "Imported {made} parts from {}", path.display());
            }
            None => self.status = tx("La partitura non contiene note", "The score contains no notes").into(),
        }
    }
}

pub fn import_musicxml(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_import_musicxml {
        return;
    }
    let mut open = true;
    egui::Window::new(tx("Importa MusicXML", "Import MusicXML")).open(&mut open).default_width(380.0).show(ctx, |ui| {
        ui.label(tx("Ogni parte della partitura diventa una traccia strumento con una regione MIDI.", "Each part of the score becomes an instrument track with a MIDI region."));
        ui.horizontal(|ui| {
            ui.label(tx("File", "File"));
            ui.text_edit_singleline(&mut app.share_import_path);
            if crate::theme::btn(ui, "…").clicked() {
                if let Some(p) = crate::ctlsurf::file_dialog().add_filter("MusicXML", &["musicxml", "xml"]).pick_file() {
                    app.share_import_path = p.display().to_string();
                }
            }
        });
        crate::theme::check_box(ui, &mut app.share_import_replace, tx("Sostituisci le tracce attuali", "Replace Current Tracks"));
        ui.separator();
        ui.horizontal(|ui| {
            if ui.add_enabled(!app.share_import_path.is_empty(), crate::theme::btnw(ui, RichText::new(tx("Importa", "Import")).strong())).clicked() {
                let p = std::path::PathBuf::from(app.share_import_path.clone());
                let replace = app.share_import_replace;
                app.import_musicxml_file(&p, replace);
                app.show_import_musicxml = false;
            }
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                app.show_import_musicxml = false;
            }
        });
    });
    if !open {
        app.show_import_musicxml = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn musicxml_andata_e_ritorno() {
        // La partitura esportata da Sonora si reimporta con le stesse note (legature comprese).
        let mut p = Project::default();
        let id = p.add_track(InstrumentKind::Synth);
        let notes = vec![Note::new(60, 0, PPQ, 90), Note::new(64, 0, PPQ, 90), Note::new(67, PPQ * 3, PPQ * 3, 90)];
        p.track_mut(id).unwrap().regions.push(Region::new(5, "r", 0, PPQ * 8, notes));
        let xml = crate::notation::musicxml(&p, &[id], 0, PPQ * 8);
        let s = parse_musicxml(&xml).unwrap();
        let n = &s.parts[0].notes;
        assert_eq!(n.len(), 3, "{n:?}");
        assert_eq!((n[2].pitch, n[2].start, n[2].length), (67, PPQ * 3, PPQ * 3));
        assert_eq!(s.sig, Some((4, 4)));
    }

    #[test]
    fn fcpxml_si_reimporta() {
        let mut p = Project::default();
        let id = p.add_track(InstrumentKind::Audio);
        p.audio_files.push(engine::model::AudioFileRef { id: 77, path: "/tmp/x.wav".into(), name: "x".into(), sample_rate: 48000, channels: 2, frames: 48000 * 4 });
        let mut r = Region::new(9, "clip", PPQ * 4, PPQ * 4, Vec::new());
        r.audio = Some(engine::AudioClip { file: 77, frames: 48000 * 2, ..Default::default() });
        p.track_mut(id).unwrap().regions.push(r);
        let (xml, n, _) = project_fcpxml(&p, None);
        assert_eq!(n, 1);
        let tl = crate::importers::parse_fcpxml(&xml, std::path::Path::new("/tmp")).unwrap();
        let c = &tl.tracks[0].clips[0];
        assert!((c.start - 2.0).abs() < 1e-3, "{}", c.start);
        assert!((c.dur - 2.0).abs() < 1e-3);
    }
}
