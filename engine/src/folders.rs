//! Cartelle come in Logic Pro: una regione cartella contiene altre tracce con le loro regioni
//! ("un arrangiamento dentro l'arrangiamento"). Da chiusa si comporta come una regione; da
//! aperta l'area tracce mostra le sue tracce.
//!
//! Le tracce dentro una cartella sono *corsie* che usano il channel strip di una traccia del
//! livello superiore (`FolderLane::track`), come le tracce di Logic assegnate allo stesso canale.
//! Le posizioni delle regioni contenute sono relative all'inizio della cartella, così spostare la
//! cartella sposta tutto il contenuto.
//!
//! Aprire una cartella sostituisce temporaneamente le tracce del progetto con le sue corsie e
//! mette il livello superiore in `Project::folder_stack`; uscirne riscrive il contenuto nella
//! regione cartella. Il motore riproduce sempre la vista "appiattita" (`playback_view`): il
//! contenuto delle cartelle diventa una serie di tracce virtuali che suonano attraverso il canale
//! della traccia di destinazione.

use serde::{Deserialize, Serialize};

use crate::model::{Project, Region, Track};

/// Contenuto di una regione cartella.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct FolderContent {
    pub lanes: Vec<FolderLane>,
    /// Cartella a una traccia creata dallo strumento Ruota su una regione audio: regione
    /// originale (inizio 0) e rotazione accumulata in tick. Le rotazioni seguenti spostano solo
    /// il punto di giunzione fra le due regioni (manuale p. 59).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotated: Option<(Box<Region>, u64)>,
}

/// Una traccia dentro la cartella: usa la traccia (e il canale) `track` del livello superiore.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct FolderLane {
    pub track: u64,
    /// Regioni con l'inizio relativo all'inizio della cartella.
    #[serde(default)]
    pub regions: Vec<Region>,
}

/// Livello superiore messo da parte mentre una cartella è aperta.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct FolderFrame {
    /// Tracce del livello superiore.
    pub outer: Vec<Track>,
    /// Traccia e regione della cartella aperta.
    pub track: u64,
    pub region: u64,
    /// Nome della cartella (per il titolo della finestra).
    #[serde(default)]
    pub name: String,
    /// Corsie la cui traccia non esiste più: si conservano così come sono.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub orphans: Vec<FolderLane>,
}

/// Bit che distingue gli id delle tracce virtuali della riproduzione.
const VIRTUAL: u64 = 1 << 62;

fn mix(a: u64, b: u64) -> u64 {
    // FNV-1a su 16 byte: id deterministici (le voci del motore restano stabili tra un invio e l'altro).
    let mut h: u64 = 0xcbf29ce484222325;
    for x in a.to_le_bytes().into_iter().chain(b.to_le_bytes()) {
        h ^= x as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn shifted(regions: &[Region], by: i64) -> Vec<Region> {
    regions
        .iter()
        .map(|r| {
            let mut r = r.clone();
            r.start = (r.start as i64 + by).max(0) as u64;
            r
        })
        .collect()
}

impl Region {
    pub fn is_folder(&self) -> bool {
        self.folder.is_some()
    }
}

impl Project {
    /// Profondità del livello visualizzato (0 = progetto).
    pub fn folder_level(&self) -> usize {
        self.folder_stack.len()
    }

    /// Nomi delle cartelle aperte, dalla più esterna.
    pub fn folder_path(&self) -> Vec<String> {
        self.folder_stack.iter().map(|f| f.name.clone()).collect()
    }

    /// Traccia con l'id indicato al livello corrente o in uno dei livelli superiori.
    fn find_base(&self, id: u64) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id).or_else(|| self.folder_stack.iter().rev().flat_map(|f| f.outer.iter()).find(|t| t.id == id))
    }

    /// Serve l'appiattimento per la riproduzione?
    pub fn needs_folder_view(&self) -> bool {
        !self.folder_stack.is_empty() || self.tracks.iter().any(|t| t.folder || t.regions.iter().any(|r| r.folder.is_some()))
    }

    /// Il motore (e l'elaborazione Flex) deve usare una vista diversa dal progetto?
    pub fn needs_engine_view(&self) -> bool {
        self.needs_folder_view()
            || self.tracks.iter().any(|t| match &t.instrument {
                crate::model::Instrument::Audio(ap) => t.regions.iter().flat_map(|r| r.clips()).any(|c| {
                    if ap.flex {
                        c.flex_mode != ap.flex_mode || c.flex_params != ap.flex_params
                    } else {
                        !c.flex_markers.is_empty() || !c.flex_notes.is_empty() || c.pitch_correction > 0.0
                    }
                }),
                _ => false,
            })
    }

    /// Vista per il motore: cartelle appiattite e Flex della traccia applicato ai clip (algoritmo
    /// e parametri della traccia; con Flex spento i marcatori e le modifiche Flex Pitch non valgono).
    pub fn engine_view(&self) -> Project {
        let mut p = if self.needs_folder_view() { self.playback_view() } else { self.clone() };
        for t in p.tracks.iter_mut() {
            let crate::model::Instrument::Audio(ap) = &t.instrument else { continue };
            let ap = ap.clone();
            for r in t.regions.iter_mut() {
                for c in r.clips_mut() {
                    if ap.flex {
                        c.flex_mode = ap.flex_mode;
                        c.flex_params = ap.flex_params;
                    } else {
                        c.flex_markers.clear();
                        c.flex_notes.clear();
                        c.pitch_correction = 0.0;
                    }
                }
            }
        }
        p
    }

    // ------------------------------------------------------------------ impacchetta / spacchetta

    /// Funzioni > Cartella > Impacchetta cartella. Le regioni selezionate entrano in una cartella:
    /// sulla loro traccia se sono tutte sulla stessa, altrimenti su una nuova traccia cartella.
    /// Restituisce (traccia, regione) della cartella.
    pub fn pack_folder(&mut self, sel: &[u64]) -> Option<(u64, u64)> {
        let mut picked: Vec<(u64, Region)> = Vec::new();
        for t in &self.tracks {
            for r in &t.regions {
                if sel.contains(&r.id) {
                    picked.push((t.id, r.clone()));
                }
            }
        }
        if picked.is_empty() {
            return None;
        }
        let start = picked.iter().map(|(_, r)| r.start).min().unwrap_or(0);
        let end = picked.iter().map(|(t, r)| self.track(*t).map(|t| self.region_play_end(t, r)).unwrap_or(r.end())).max().unwrap_or(start + 1);
        // Corsie nell'ordine delle tracce.
        let mut lanes: Vec<FolderLane> = Vec::new();
        for (t, r) in &picked {
            let mut r = r.clone();
            r.start -= start;
            match lanes.iter_mut().find(|l| l.track == *t) {
                Some(l) => l.regions.push(r),
                None => lanes.push(FolderLane { track: *t, regions: vec![r] }),
            }
        }
        for t in self.tracks.iter_mut() {
            t.regions.retain(|r| !sel.contains(&r.id));
        }
        let single = lanes.len() == 1;
        let host = if single {
            lanes[0].track
        } else {
            // Nuova traccia cartella sopra la prima traccia coinvolta.
            let first = self.tracks.iter().position(|t| lanes.iter().any(|l| l.track == t.id)).unwrap_or(0);
            self.new_folder_track(first)
        };
        let id = self.alloc_id();
        let mut fr = Region::new(id, crate::lang::tx("Cartella", "Folder"), start, end.saturating_sub(start).max(1), Vec::new());
        fr.folder = Some(Box::new(FolderContent { lanes, ..Default::default() }));
        if let Some(t) = self.track_mut(host) {
            t.regions.push(fr);
            t.regions.sort_by_key(|r| r.start);
        }
        Some((host, id))
    }

    /// Strumento Ruota su una regione audio (o su una cartella già ruotata): la regione diventa
    /// una cartella a una traccia, con lo stesso id, che contiene due regioni; il contenuto che
    /// esce da un lato rientra dall'altro. Restituisce false se la regione non è audio.
    pub fn rotate_audio_region(&mut self, region: u64, delta: i64) -> bool {
        let Some((ti, ri)) = self.tracks.iter().enumerate().find_map(|(ti, t)| t.regions.iter().position(|r| r.id == region).map(|ri| (ti, ri))) else { return false };
        let r = self.tracks[ti].regions[ri].clone();
        let (orig, c0) = match r.folder.as_ref().and_then(|f| f.rotated.clone()) {
            Some((src, c)) => (*src, c),
            None if r.audio.is_some() && r.folder.is_none() => {
                let mut o = r.clone();
                o.start = 0;
                (o, 0)
            }
            None => return false,
        };
        let len = orig.length;
        if len == 0 || orig.audio.is_none() {
            return false;
        }
        let c = (c0 as i64 + delta).rem_euclid(len as i64) as u64;
        let mut whole = orig.clone();
        whole.start = r.start;
        let inner = if c == 0 {
            let mut w = whole.clone();
            w.start = 0;
            w.id = self.alloc_id();
            vec![w]
        } else {
            let at = r.start + len - c;
            let id_r = self.alloc_id();
            let mut left = whole.clone();
            let Some(mut right) = left.split_at(at, id_r) else { return false };
            let Some((lc, rc)) = whole.audio.as_ref().and_then(|a| self.split_clip(a, whole.start, at)) else { return false };
            left.audio = Some(lc);
            right.audio = Some(rc);
            left.id = self.alloc_id();
            // La coda (lunga `c`) va all'inizio, il resto dopo.
            right.start = 0;
            left.start = c;
            vec![right, left]
        };
        let track = self.tracks[ti].id;
        let mut fr = Region::new(region, orig.name.clone(), r.start, len, Vec::new());
        fr.p = r.p.clone();
        fr.folder = Some(Box::new(FolderContent { lanes: vec![FolderLane { track, regions: inner }], rotated: Some((Box::new(orig), c)) }));
        self.tracks[ti].regions[ri] = fr;
        true
    }

    /// Cartella vuota (Impacchetta cartella senza regioni selezionate): contiene una traccia per
    /// ogni canale del livello corrente.
    pub fn pack_empty_folder(&mut self, start: u64, length: u64) -> (u64, u64) {
        let lanes = self.tracks.iter().filter(|t| !t.folder && !t.is_aux_channel()).map(|t| FolderLane { track: t.id, regions: Vec::new() }).collect();
        let host = self.new_folder_track(self.tracks.len());
        let id = self.alloc_id();
        let mut fr = Region::new(id, crate::lang::tx("Cartella", "Folder"), start, length.max(1), Vec::new());
        fr.folder = Some(Box::new(FolderContent { lanes, ..Default::default() }));
        if let Some(t) = self.track_mut(host) {
            t.regions.push(fr);
        }
        (host, id)
    }

    fn new_folder_track(&mut self, at: usize) -> u64 {
        let id = self.add_track(crate::model::InstrumentKind::Synth);
        let mut t = self.tracks.pop().expect("traccia appena creata");
        t.name = crate::lang::tx("Cartella", "Folder").into();
        t.folder = true;
        t.color = [150, 150, 160];
        self.tracks.insert(at.min(self.tracks.len()), t);
        id
    }

    /// Funzioni > Cartella > Spacchetta cartella in nuove tracce (`existing` = false) o in tracce
    /// esistenti. Restituisce gli id delle regioni estratte.
    pub fn unpack_folder(&mut self, region: u64, existing: bool) -> Vec<u64> {
        let Some(host) = self.tracks.iter().find(|t| t.regions.iter().any(|r| r.id == region && r.folder.is_some())).map(|t| t.id) else {
            return Vec::new();
        };
        let hi = self.tracks.iter().position(|t| t.id == host).unwrap_or(0);
        let t = self.track_mut(host).expect("traccia");
        let pos = t.regions.iter().position(|r| r.id == region).expect("regione");
        let fr = t.regions.remove(pos);
        let start = fr.start;
        let content = *fr.folder.expect("cartella");
        let mut out = Vec::new();
        let mut insert_at = hi + 1;
        for lane in content.lanes {
            let regs = shifted(&lane.regions, start as i64);
            out.extend(regs.iter().map(|r| r.id));
            if existing && lane.track != host {
                if let Some(t) = self.track_mut(lane.track) {
                    t.regions.extend(regs);
                    t.regions.sort_by_key(|r| r.start);
                    continue;
                }
            }
            if existing && lane.track == host && !self.track(host).is_some_and(|t| t.folder) {
                let t = self.track_mut(host).expect("traccia");
                t.regions.extend(regs);
                t.regions.sort_by_key(|r| r.start);
                continue;
            }
            if regs.is_empty() {
                continue;
            }
            // Nuova traccia assegnata allo stesso canale della corsia.
            let Some(base) = self.find_base(lane.track).cloned() else { continue };
            let id = self.alloc_id();
            let mut nt = base.clone();
            nt.id = id;
            nt.regions = regs;
            nt.hidden = false;
            nt.solo = false;
            nt.mute = false;
            nt.automation.clear();
            nt.alternatives.clear();
            nt.alt_active = 0;
            if !base.folder {
                nt.channel_of = Some(base.channel_of.unwrap_or(base.id));
            }
            self.tracks.insert(insert_at.min(self.tracks.len()), nt);
            insert_at += 1;
        }
        // La traccia cartella rimasta vuota scompare.
        if self.track(host).is_some_and(|t| t.folder && t.regions.is_empty()) {
            self.tracks.retain(|t| t.id != host);
        }
        out
    }

    /// Aggiunge regioni (trascinate sulla cartella) al contenuto della cartella `folder`,
    /// alla loro posizione assoluta.
    pub fn add_to_folder(&mut self, sel: &[u64], folder: u64) -> bool {
        self.add_to_folder_from(sel, &[], folder)
    }

    /// Come `add_to_folder`, ma `lanes` indica per alcune regioni la traccia di provenienza (per
    /// una regione trascinata in verticale, la traccia da cui è partita).
    pub fn add_to_folder_from(&mut self, sel: &[u64], lanes: &[(u64, u64)], folder: u64) -> bool {
        let Some(fstart) = self.region(folder).filter(|r| r.folder.is_some()).map(|r| r.start) else {
            return false;
        };
        let mut moved: Vec<(u64, Region)> = Vec::new();
        for t in self.tracks.iter_mut() {
            let (take, keep): (Vec<Region>, Vec<Region>) = std::mem::take(&mut t.regions).into_iter().partition(|r| sel.contains(&r.id) && r.id != folder);
            t.regions = keep;
            moved.extend(take.into_iter().map(|r| (t.id, r)));
        }
        if moved.is_empty() {
            return false;
        }
        let fr = self.tracks.iter_mut().flat_map(|t| t.regions.iter_mut()).find(|r| r.id == folder).expect("cartella");
        let content = fr.folder.as_mut().expect("cartella");
        for (t, mut r) in moved {
            let t = lanes.iter().find(|(id, _)| *id == r.id).map(|(_, l)| *l).unwrap_or(t);
            r.start = r.start.saturating_sub(fstart);
            match content.lanes.iter_mut().find(|l| l.track == t) {
                Some(l) => l.regions.push(r),
                None => content.lanes.push(FolderLane { track: t, regions: vec![r] }),
            }
        }
        true
    }

    // ------------------------------------------------------------------ apri / chiudi

    /// Apre la cartella (doppio clic o "Vai nella cartella o nella regione").
    pub fn enter_folder(&mut self, region: u64) -> bool {
        let Some((track, fr)) = self.tracks.iter().find_map(|t| t.regions.iter().find(|r| r.id == region && r.folder.is_some()).map(|r| (t.id, r.clone()))) else {
            return false;
        };
        let content = fr.folder.as_deref().cloned().unwrap_or_default();
        let mut lanes: Vec<Track> = Vec::new();
        let mut orphans = Vec::new();
        for lane in content.lanes {
            let regs = shifted(&lane.regions, fr.start as i64);
            if let Some(t) = lanes.iter_mut().find(|t| t.id == lane.track) {
                t.regions.extend(regs);
                continue;
            }
            match self.find_base(lane.track) {
                Some(b) => {
                    let mut t = b.clone();
                    t.regions = regs;
                    lanes.push(t);
                }
                None => orphans.push(lane),
            }
        }
        let outer = std::mem::replace(&mut self.tracks, lanes);
        self.folder_stack.push(FolderFrame { outer, track, region, name: fr.name.clone(), orphans });
        self.fresh_folder_ids();
        true
    }

    /// Torna al livello superiore (doppio clic sullo sfondo o pulsante Livello di visualizzazione).
    pub fn leave_folder(&mut self) -> bool {
        let Some(frame) = self.folder_stack.pop() else {
            return false;
        };
        let inner = std::mem::replace(&mut self.tracks, frame.outer);
        let Some(start) = self.track(frame.track).and_then(|t| t.regions.iter().find(|r| r.id == frame.region)).map(|r| r.start) else {
            return true;
        };
        let mut lanes: Vec<FolderLane> = inner.iter().map(|t| FolderLane { track: t.id, regions: shifted(&t.regions, -(start as i64)) }).collect();
        lanes.extend(frame.orphans);
        // Le impostazioni dei canali modificate dentro la cartella valgono anche fuori.
        for t in &inner {
            match self.tracks.iter_mut().find(|o| o.id == t.id) {
                Some(o) => {
                    let regs = std::mem::take(&mut o.regions);
                    let hidden = o.hidden;
                    *o = t.clone();
                    o.regions = regs;
                    o.hidden = hidden;
                }
                None => {
                    // Traccia creata dentro la cartella: il suo canale esiste anche fuori, nascosto.
                    let mut n = t.clone();
                    n.regions.clear();
                    n.hidden = true;
                    self.tracks.push(n);
                }
            }
        }
        if let Some(r) = self.tracks.iter_mut().flat_map(|t| t.regions.iter_mut()).find(|r| r.id == frame.region) {
            r.folder = Some(Box::new(FolderContent { lanes, ..Default::default() }));
        }
        true
    }

    /// Progetto con tutte le cartelle chiuse (livello principale).
    pub fn collapsed(&self) -> Project {
        let mut p = self.clone();
        while p.leave_folder() {}
        p
    }

    /// Lo stesso progetto aperto allo stesso livello di cartella di `other` (Annulla e Ripristina
    /// non cambiano il livello visualizzato).
    pub fn at_folder_level(self, other: &Project) -> Project {
        let want: Vec<u64> = other.folder_stack.iter().map(|f| f.region).collect();
        if self.folder_stack.iter().map(|f| f.region).eq(want.iter().copied()) {
            return self;
        }
        let mut p = self.collapsed();
        for r in want {
            if !p.enter_folder(r) {
                break;
            }
        }
        p
    }

    /// Le regioni copiate insieme a una cartella condividono gli id del contenuto: aprendo la
    /// cartella si rinumerano quelle che si ripetono.
    fn fresh_folder_ids(&mut self) {
        fn visit(r: &Region, seen: &mut std::collections::HashSet<u64>) {
            seen.insert(r.id);
            if let Some(f) = &r.folder {
                for l in &f.lanes {
                    for x in &l.regions {
                        visit(x, seen);
                    }
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        for f in &self.folder_stack {
            for t in &f.outer {
                for r in &t.regions {
                    // Il contenuto delle cartelle aperte è quello mostrato ai livelli interni: non va contato due volte.
                    if f.region == r.id {
                        seen.insert(r.id);
                    } else {
                        visit(r, &mut seen);
                    }
                }
            }
        }
        let mut next = self.next_id;
        let mut renumber = |r: &mut Region, seen: &mut std::collections::HashSet<u64>| {
            if !seen.insert(r.id) {
                r.id = next;
                next += 1;
                seen.insert(r.id);
            }
        };
        for t in self.tracks.iter_mut() {
            for r in t.regions.iter_mut() {
                renumber(r, &mut seen);
            }
        }
        self.next_id = next;
    }

    // ------------------------------------------------------------------ riproduzione

    /// Vista per il motore: cartelle chiuse e contenuto in tracce virtuali che suonano attraverso
    /// il canale della traccia di destinazione.
    pub fn playback_view(&self) -> Project {
        let mut p = self.collapsed();
        let mut virt: Vec<Track> = Vec::new();
        for t in &p.tracks {
            for r in &t.regions {
                if let Some(f) = &r.folder {
                    emit(&p, f, r.start, r.start, p.region_play_end(t, r).max(r.end()), t.mute || r.muted, t.solo, r.id, &mut virt);
                }
            }
        }
        for t in p.tracks.iter_mut().filter(|t| t.folder) {
            t.off = true;
        }
        p.tracks.extend(virt);
        p
    }
}

#[allow(clippy::too_many_arguments)]
fn emit(p: &Project, content: &FolderContent, origin: u64, a: u64, b: u64, mute: bool, solo: bool, key: u64, out: &mut Vec<Track>) {
    for lane in &content.lanes {
        let Some(base) = p.track(lane.track) else { continue };
        for r in &lane.regions {
            let s = origin + r.start;
            if s >= b || s + r.length.max(1) <= a {
                continue;
            }
            if let Some(f) = &r.folder {
                emit(p, f, s, s.max(a), (s + r.length).min(b), mute || r.muted || base.mute, solo || base.solo, mix(key, r.id), out);
                continue;
            }
            if base.folder {
                continue;
            }
            let id = VIRTUAL | (mix(key, lane.track) & (VIRTUAL - 1));
            let i = match out.iter().position(|v| v.id == id) {
                Some(i) => i,
                None => {
                    let owner = base.channel_of.unwrap_or(base.id);
                    let mut v = base.clone();
                    v.id = id;
                    v.regions = Vec::new();
                    v.channel_of = Some(owner);
                    v.mute = mute;
                    v.solo = solo || p.track(owner).is_some_and(|o| o.solo) || base.solo;
                    v.automation.clear();
                    v.alternatives.clear();
                    v.hidden = true;
                    v.off = base.off;
                    out.push(v);
                    out.len() - 1
                }
            };
            let mut rr = r.clone();
            rr.start = s;
            if rr.end() > b {
                rr.length = b - s;
                rr.loop_end = 0;
            }
            out[i].regions.push(rr);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{InstrumentKind, Note};

    fn proj() -> (Project, u64, u64, u64, u64) {
        let mut p = Project::default();
        let a = p.add_track(InstrumentKind::Synth);
        let b = p.add_track(InstrumentKind::Synth);
        let ra = p.alloc_id();
        let rb = p.alloc_id();
        p.track_mut(a).unwrap().regions.push(Region::new(ra, "A", 3840, 3840, vec![Note { pitch: 60, start: 0, length: 480, velocity: 100, art: Default::default(), muted: false, orig: None, locked: false, sattr: 0, channel: 0 }]));
        p.track_mut(b).unwrap().regions.push(Region::new(rb, "B", 7680, 1920, vec![Note { pitch: 64, start: 0, length: 480, velocity: 100, art: Default::default(), muted: false, orig: None, locked: false, sattr: 0, channel: 0 }]));
        (p, a, b, ra, rb)
    }

    #[test]
    fn pack_keeps_sound_and_unpack_restores() {
        let (mut p, a, b, ra, rb) = proj();
        let before = crate::render::render_project(&p, 22050, 0.5);
        let (host, f) = p.pack_folder(&[ra, rb]).unwrap();
        assert!(p.track(host).unwrap().folder);
        assert!(p.track(a).unwrap().regions.is_empty() && p.track(b).unwrap().regions.is_empty());
        let fr = p.region(f).unwrap();
        assert_eq!((fr.start, fr.length), (3840, 5760));
        let v = p.playback_view();
        assert_eq!(v.tracks.iter().filter(|t| t.channel_of == Some(a) || t.channel_of == Some(b)).count(), 2);
        let after = crate::render::render_project(&p, 22050, 0.5);
        assert_eq!(before.len(), after.len());
        let diff = before.iter().zip(&after).map(|(x, y)| (x - y).abs()).fold(0.0f32, f32::max);
        assert!(diff < 1e-4, "la cartella cambia il suono: {diff}");
        // Spacchetta nelle tracce esistenti: tutto torna com'era.
        p.unpack_folder(f, true);
        assert!(p.track(host).is_none());
        assert_eq!(p.track(a).unwrap().regions[0].start, 3840);
        assert_eq!(p.track(b).unwrap().regions[0].start, 7680);
    }

    #[test]
    fn same_track_pack_and_new_tracks_unpack() {
        let (mut p, a, _b, ra, _rb) = proj();
        let (host, f) = p.pack_folder(&[ra]).unwrap();
        assert_eq!(host, a);
        assert!(p.region(f).unwrap().is_folder());
        let n = p.tracks.len();
        p.unpack_folder(f, false);
        assert_eq!(p.tracks.len(), n + 1);
        let nt = &p.tracks[1];
        assert_eq!(nt.channel_of, Some(a));
        assert_eq!(nt.regions[0].start, 3840);
    }

    #[test]
    fn enter_edit_leave_roundtrip() {
        let (mut p, a, b, ra, rb) = proj();
        let (_host, f) = p.pack_folder(&[ra, rb]).unwrap();
        let top = p.tracks.len();
        assert!(p.enter_folder(f));
        assert_eq!(p.folder_level(), 1);
        assert_eq!(p.tracks.iter().map(|t| t.id).collect::<Vec<_>>(), vec![a, b]);
        assert_eq!(p.tracks[0].regions[0].start, 3840);
        // Modifiche dentro la cartella: sposta una regione e cambia il volume del canale.
        p.tracks[1].regions[0].start = 5760;
        p.tracks[1].volume_db = -6.0;
        // Mentre è aperta, il motore sente comunque tutto il progetto.
        let v = p.playback_view();
        assert_eq!(v.folder_level(), 0);
        assert!(v.tracks.iter().any(|t| t.channel_of == Some(b) && t.regions.iter().any(|r| r.start == 5760)));
        assert!(p.leave_folder());
        assert_eq!(p.tracks.len(), top);
        assert_eq!(p.track(b).unwrap().volume_db, -6.0);
        assert!(p.track(b).unwrap().regions.is_empty());
        let fr = p.region(f).unwrap();
        let lane = fr.folder.as_ref().unwrap().lanes.iter().find(|l| l.track == b).unwrap();
        assert_eq!(lane.regions[0].start, 5760 - 3840);
    }

    #[test]
    fn nested_folders_play() {
        let (mut p, _a, b, ra, rb) = proj();
        let (_h, f1) = p.pack_folder(&[ra]).unwrap();
        let (_h2, f2) = p.pack_folder(&[f1, rb]).unwrap();
        let v = p.playback_view();
        let notes: usize = v.tracks.iter().filter(|t| t.id & VIRTUAL != 0).flat_map(|t| t.regions.iter()).map(|r| r.notes.len()).sum();
        assert_eq!(notes, 2);
        assert!(p.enter_folder(f2));
        assert!(p.enter_folder(f1));
        assert_eq!(p.folder_level(), 2);
        let c = p.collapsed();
        assert_eq!(c.folder_level(), 0);
        assert!(c.track(b).is_some());
    }
}
