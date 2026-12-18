//! Operazioni di Bounce in Place ed Export.

use crate::app::SonoraApp;
use crate::bounce::{BounceDialog, BounceKind, NamePart, safe};
use engine::lang::tx;
use engine::render::RenderOpts;
use engine::{InstrumentKind, PPQ, Region};
use std::path::{Path, PathBuf};

impl SonoraApp {
    /// Nome di un file secondo il pattern della finestra.
    fn pattern_name(&self, d: &BounceDialog, track: u64, region: Option<&Region>) -> String {
        let num = self.project.tracks.iter().filter(|t| !t.channel_only).position(|t| t.id == track).map(|i| i + 1).unwrap_or(0);
        let tname = self.project.track(track).map(|t| t.name.clone()).unwrap_or_default();
        let date = {
            let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            let z = (secs / 86400) as i64 + 719468;
            let era = z.div_euclid(146097);
            let doe = z - era * 146097;
            let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
            let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
            let mp = (5 * doy + 2) / 153;
            let day = doy - (153 * mp + 2) / 5 + 1;
            let month = if mp < 10 { mp + 3 } else { mp - 9 };
            let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
            format!("{year:04}-{month:02}-{day:02}")
        };
        let parts: Vec<String> = d
            .pattern
            .iter()
            .map(|p| match p {
                NamePart::Project => self.project.name.clone(),
                NamePart::Track => tname.clone(),
                NamePart::Number => format!("{num:02}"),
                NamePart::Region => region.map(|r| r.name.clone()).unwrap_or_default(),
                NamePart::Date => date.clone(),
                NamePart::Custom => d.custom.clone(),
            })
            .filter(|s| !s.trim().is_empty())
            .collect();
        let n = safe(&parts.join(" - "));
        if !n.is_empty() {
            n
        } else if !tname.trim().is_empty() {
            safe(&tname)
        } else {
            safe(&self.project.name)
        }
    }

    /// Rendering offline con i plug-in del progetto.
    fn render_opts(&mut self, o: &RenderOpts) -> engine::AudioData {
        let sr = self.audio.sample_rate;
        self.render_opts_sr(o, sr)
    }

    /// Rendering offline alla frequenza indicata.
    pub fn render_opts_sr(&mut self, o: &RenderOpts, sr: u32) -> engine::AudioData {
        self.plugins.store_states(&mut self.project);
        let (procs, _keep) = self.plugins.offline_processors(&self.project, sr);
        let audio = self.pool.render_list(&self.project);
        engine::render::render_range(&self.project, o, sr, procs, audio)
    }

    /// Inizio (alla battuta) e fine delle regioni di una traccia e delle tracce sul suo channel strip.
    fn track_span(&self, id: u64) -> Option<(u64, u64)> {
        let users: Vec<&engine::Track> = self.project.tracks.iter().filter(|t| t.id == id || t.channel_of == Some(id)).collect();
        let a = users.iter().flat_map(|t| t.regions.iter().map(|r| r.start)).min()?;
        let b = users.iter().flat_map(|t| t.regions.iter().map(|r| self.project.region_play_end(t, r))).max()?;
        Some((self.project.snap_bar_floor(a), b))
    }

    /// Regione audio con il file indicato, sulla traccia.
    fn put_audio(&mut self, track: u64, start: u64, fid: u64, frames: u64, name: &str, max_len: Option<u64>) -> u64 {
        let rid = self.project.alloc_id();
        let clip = engine::AudioClip { file: fid, frames, ..Default::default() };
        let len = self.project.clip_len_ticks(start, &clip).unwrap_or(PPQ);
        let mut r = Region::new(rid, name.to_string(), start, max_len.map(|l| l.min(len)).unwrap_or(len), Vec::new());
        r.audio = Some(clip);
        if let Some(t) = self.project.track_mut(track) {
            t.regions.push(r);
            t.regions.sort_by_key(|r| r.start);
        }
        rid
    }

    /// Nuova traccia audio subito sotto `src`, con il suo colore e nello stesso stack.
    fn audio_track_below(&mut self, src: u64, name: &str) -> u64 {
        let id = self.project.add_track(InstrumentKind::Audio);
        let (color, parent) = self.project.track(src).map(|t| (t.color, t.parent)).unwrap_or(([120, 120, 120], None));
        if let Some(nt) = self.project.tracks.pop() {
            let mut at = self.project.tracks.iter().position(|x| x.id == src).map(|i| i + 1).unwrap_or(self.project.tracks.len());
            while at < self.project.tracks.len() && self.project.tracks[at].channel_of == Some(src) {
                at += 1;
            }
            self.project.tracks.insert(at, nt);
        }
        if let Some(t) = self.project.track_mut(id) {
            t.name = name.to_string();
            t.color = color;
            t.parent = parent;
        }
        id
    }

    /// Bounce Track in Place.
    fn bounce_track_in_place(&mut self, id: u64, d: &BounceDialog, name: &str) -> Result<(), String> {
        let (start, end) = self.track_span(id).ok_or_else(|| tx("La traccia non ha regioni", "The track has no regions").to_string())?;
        let o = RenderOpts { tracks: vec![id], start, end, tail: true, bypass_fx: d.bypass, vol_pan: d.vol_pan, multi_out: d.multi_out, with_sends: false, regions: Vec::new(), master: false };
        let mut data = self.render_opts(&o);
        engine::render::normalize(&mut data, d.normalize);
        let frames = data.frames() as u64;
        let fid = self.store_rendered(data, name)?;
        if d.new_track {
            let nt = self.audio_track_below(id, name);
            self.put_audio(nt, start, fid, frames, name, None);
            if let Some(t) = self.project.track_mut(id) {
                t.mute = true;
            }
            return Ok(());
        }
        // Sostituisci traccia: il contenuto originale e l'automazione (tranne volume, pan e mandate)
        // si perdono e il channel strip diventa audio; con Undo si torna indietro (come in Logic).
        let users = self.project.channel_users(id);
        for t in self.project.tracks.iter_mut().filter(|t| users.contains(&t.id)) {
            t.regions.clear();
        }
        self.pending_track_delete.extend(users);
        if let Some(t) = self.project.track_mut(id) {
            t.instrument = engine::Instrument::Audio(Default::default());
            t.inserts.clear();
            t.midi_fx.clear();
            t.smart.clear();
            t.regions.clear();
            t.alternatives.clear();
            t.alt_active = 0;
            t.frozen = None;
            t.articulation = None;
            t.automation.retain(|l| matches!(l.param, engine::AutoParam::Volume | engine::AutoParam::Pan | engine::AutoParam::Send(_)));
            if d.vol_pan {
                // Volume e pan sono già nel file.
                t.volume_db = 0.0;
                t.pan = 0.0;
                t.automation.retain(|l| !matches!(l.param, engine::AutoParam::Volume | engine::AutoParam::Pan));
            }
        }
        self.put_audio(id, start, fid, frames, name, None);
        Ok(())
    }

    /// Bounce Regions in Place: restituisce il numero di file creati.
    fn bounce_regions_in_place(&mut self, d: &BounceDialog) -> Result<usize, String> {
        let sel = self.selected_region_ids();
        // Gruppi di regioni da rendere in un file.
        let mut groups: Vec<(u64, Vec<u64>)> = Vec::new();
        for t in &self.project.tracks {
            let rs: Vec<u64> = t.regions.iter().filter(|r| sel.contains(&r.id)).map(|r| r.id).collect();
            if rs.is_empty() {
                continue;
            }
            if d.dest_file == 2 {
                groups.extend(rs.into_iter().map(|r| (t.id, vec![r])));
            } else {
                groups.push((t.id, rs));
            }
        }
        if d.dest_file == 0 && groups.len() > 1 {
            let first = groups[0].0;
            let all: Vec<u64> = groups.iter().flat_map(|g| g.1.clone()).collect();
            groups = vec![(first, all)];
        }
        let selected_dest = if d.new_track { None } else { self.selected_track.filter(|t| self.project.track(*t).is_some_and(|x| x.is_audio())) };
        let mut made: Vec<(u64, u64)> = Vec::new();
        let mut count = 0usize;
        for (tid, rids) in groups {
            let regions: Vec<Region> = rids.iter().filter_map(|r| self.region_ref(*r).cloned()).collect();
            let tracks: Vec<u64> = {
                let mut v: Vec<u64> = rids.iter().filter_map(|r| self.track_of_region(*r)).map(|t| self.project.channel_owner(t)).collect();
                v.sort_unstable();
                v.dedup();
                v
            };
            let start = regions.iter().map(|r| r.start).min().unwrap_or(0);
            let end = regions.iter().map(|r| r.end()).max().unwrap_or(start + PPQ);
            let o = RenderOpts { tracks, start, end, tail: d.tail_file, bypass_fx: d.bypass, vol_pan: d.vol_pan, multi_out: d.multi_out, with_sends: false, regions: rids.clone(), master: false };
            let mut data = self.render_opts(&o);
            engine::render::normalize(&mut data, d.normalize);
            let frames = data.frames() as u64;
            let name = if count == 0 { d.name.clone() } else { format!("{} {}", d.name, count + 1) };
            let fid = self.store_rendered(data, &name)?;
            let dest = match selected_dest {
                Some(t) => t,
                None => match made.iter().find(|m| m.0 == tid) {
                    Some(m) => m.1,
                    None => {
                        let tn = format!("{} Bounce", self.project.track(tid).map(|t| t.name.clone()).unwrap_or_default());
                        let nt = self.audio_track_below(tid, &tn);
                        made.push((tid, nt));
                        nt
                    }
                },
            };
            for rid in &rids {
                let src = self.track_of_region(*rid);
                let replace_here = selected_dest.is_some() && src == Some(dest);
                if replace_here || (selected_dest.is_none() && d.source == 2) {
                    if let Some(t) = src.and_then(|s| self.project.track_mut(s)) {
                        t.regions.retain(|r| r.id != *rid);
                    }
                } else if selected_dest.is_none() && d.source == 1 {
                    if let Some(r) = self.region_mut(*rid) {
                        r.muted = true;
                    }
                }
            }
            let max_len = if d.tail_file && d.tail_region { None } else { Some(end - start) };
            self.put_audio(dest, start, fid, frames, &name, max_len);
            count += 1;
        }
        self.clear_region_selection();
        Ok(count)
    }

    /// Lavori di esportazione: (file, opzioni di rendering).
    fn export_jobs(&self, d: &BounceDialog, dir: &Path, single: Option<PathBuf>) -> Vec<(PathBuf, RenderOpts)> {
        let ext = d.format.ext();
        let mut jobs: Vec<(PathBuf, RenderOpts)> = Vec::new();
        let song_end = self.project.end_tick().max(self.project.song_end);
        let mut push = |jobs: &mut Vec<(PathBuf, RenderOpts)>, name: String, o: RenderOpts| {
            let path = match (&single, jobs.is_empty()) {
                (Some(p), true) => p.clone(),
                _ => {
                    // Nomi uguali: si aggiunge un numero.
                    let mut p = dir.join(format!("{name}.{ext}"));
                    let mut k = 2;
                    while jobs.iter().any(|j| j.0 == p) {
                        p = dir.join(format!("{name} {k}.{ext}"));
                        k += 1;
                    }
                    p
                }
            };
            jobs.push((path, o));
        };
        if d.kind == BounceKind::Project {
            let content_end = self.project.tracks.iter().flat_map(|t| t.regions.iter().map(|r| self.project.region_play_end(t, r))).max().unwrap_or(song_end);
            let (start, end) = match d.range {
                1 => (self.project.loop_start, self.project.loop_end),
                2 => (0, song_end),
                _ => (0, content_end.max(PPQ)),
            };
            let o = RenderOpts { tracks: self.project.tracks.iter().map(|t| t.id).collect(), start, end, tail: d.tail_file && d.range != 1, bypass_fx: false, vol_pan: true, multi_out: true, with_sends: true, regions: Vec::new(), master: true };
            let name = self.pattern_name(d, 0, None);
            push(&mut jobs, name, o);
            return jobs;
        }
        if d.kind == BounceKind::ExportRegions {
            for rid in self.selected_region_ids() {
                let (Some(tid), Some(r)) = (self.track_of_region(rid), self.region_ref(rid).cloned()) else { continue };
                let name = self.pattern_name(d, tid, Some(&r));
                let o = RenderOpts {
                    tracks: vec![self.project.channel_owner(tid)],
                    start: r.start,
                    end: r.end(),
                    tail: d.tail_file,
                    bypass_fx: d.bypass,
                    vol_pan: d.vol_pan,
                    multi_out: d.multi_out,
                    with_sends: false,
                    regions: vec![rid],
                    master: false,
                };
                push(&mut jobs, name, o);
            }
            return jobs;
        }
        let ids: Vec<u64> = if d.kind == BounceKind::ExportAllTracks {
            self.project.tracks.iter().filter(|t| !t.channel_only && t.stack.is_none() && t.channel_of.is_none() && !t.vca && self.track_span(t.id).is_some()).map(|t| t.id).collect()
        } else {
            let mut v: Vec<u64> = self.selected_tracks().into_iter().map(|t| self.project.channel_owner(t)).collect();
            v.dedup();
            v
        };
        for id in ids {
            let (start, end) = match d.range {
                1 => (self.project.loop_start, self.project.loop_end),
                2 => (0, song_end),
                _ => (0, self.track_span(id).map(|s| s.1).unwrap_or(song_end)),
            };
            let o = RenderOpts { tracks: vec![id], start, end, tail: d.tail_file && d.range != 1, bypass_fx: d.bypass, vol_pan: d.vol_pan, multi_out: d.multi_out, with_sends: true, regions: Vec::new(), master: false };
            push(&mut jobs, self.pattern_name(d, id, None), o);
        }
        jobs
    }

    fn export_files(&mut self, d: &BounceDialog, dir: &Path, single: Option<PathBuf>) -> Result<usize, String> {
        let jobs = self.export_jobs(d, dir, single);
        let n = jobs.len();
        for (path, o) in jobs {
            let mut data = self.render_opts(&o);
            engine::render::normalize(&mut data, d.normalize);
            // Formato principale e formati aggiuntivi, ognuno con il suo dither.
            let mut outs = vec![(path.clone(), d.format, d.bits)];
            for (f, b) in &d.extra_formats {
                let ext = f.ext();
                let mut p = path.with_extension(ext);
                if outs.iter().any(|o| o.0 == p) {
                    p = path.with_file_name(format!("{} ({b} bit).{ext}", path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()));
                }
                outs.push((p, *f, *b));
            }
            for (p, f, b) in outs {
                let mut out = data.clone();
                engine::render::dither(&mut out, b, d.dither);
                engine::render::write_audio(&p, &out, f, b)?;
                if d.add_to_browser {
                    self.pool.import(&mut self.project, &p)?;
                }
            }
        }
        Ok(n)
    }

    /// Esegue la finestra confermata.
    pub fn run_bounce(&mut self, d: BounceDialog) {
        let res: Result<String, String> = match d.kind {
            BounceKind::TrackInPlace => {
                let mut ids: Vec<u64> = self.selected_tracks().into_iter().map(|t| self.project.channel_owner(t)).collect();
                ids.dedup();
                let many = ids.len() > 1;
                let mut done = 0;
                let mut err = None;
                for id in ids {
                    let name = if many { format!("{}_bip", self.project.track(id).map(|t| t.name.clone()).unwrap_or_default()) } else { d.name.clone() };
                    match self.bounce_track_in_place(id, &d, &name) {
                        Ok(()) => done += 1,
                        Err(e) => err = Some(e),
                    }
                }
                match err {
                    Some(e) if done == 0 => Err(e),
                    _ => Ok(engine::tf!("Bounce in posizione di {done} tracce", "{done} tracks bounced in place")),
                }
            }
            BounceKind::AllInPlace => {
                let ids: Vec<u64> =
                    self.project.tracks.iter().filter(|t| !t.channel_only && t.stack.is_none() && t.channel_of.is_none() && !t.vca && !t.is_aux_channel() && self.track_span(t.id).is_some()).map(|t| t.id).collect();
                let mut dd = d.clone();
                dd.new_track = false;
                let mut done = 0;
                for id in ids {
                    let name = format!("{}_bip", self.project.track(id).map(|t| t.name.clone()).unwrap_or_default());
                    if self.bounce_track_in_place(id, &dd, &name).is_ok() {
                        done += 1;
                    }
                }
                Ok(engine::tf!("{done} tracce sostituite con il loro bounce", "{done} tracks replaced by their bounce"))
            }
            BounceKind::RegionsInPlace => self.bounce_regions_in_place(&d).map(|n| engine::tf!("Bounce in posizione: {n} file", "Bounce in place: {n} files")),
            _ => {
                let ext = d.format.ext();
                let jobs = self.export_jobs(&d, Path::new("."), None);
                if jobs.is_empty() {
                    Err(tx("Niente da esportare", "Nothing to export").into())
                } else if jobs.len() == 1 {
                    let suggested = jobs[0].0.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    let suggested = if d.kind == BounceKind::ExportRegions && !d.name.trim().is_empty() { format!("{}.{ext}", safe(&d.name)) } else { suggested };
                    match crate::ctlsurf::file_dialog().add_filter(if ext == "wav" { "WAV" } else { "AIFF" }, &[ext]).set_file_name(suggested).save_file() {
                        Some(mut p) => {
                            if p.extension().is_none() {
                                p.set_extension(ext);
                            }
                            let dir = p.parent().map(Path::to_path_buf).unwrap_or_default();
                            self.export_files(&d, &dir, Some(p.clone())).map(|_| engine::tf!("Esportato {}", "Exported {}", p.display()))
                        }
                        None => return,
                    }
                } else {
                    match crate::ctlsurf::file_dialog().set_title(tx("Cartella dei file esportati", "Folder for the exported files")).pick_folder() {
                        Some(dir) => self.export_files(&d, &dir, None).map(|n| engine::tf!("Esportati {n} file in {}", "Exported {n} files to {}", dir.display())),
                        None => return,
                    }
                }
            }
        };
        self.status = match res {
            Ok(s) => s,
            Err(e) => engine::tf!("Operazione non riuscita: {e}", "Operation failed: {e}"),
        };
    }
}
