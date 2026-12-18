//! Cartelle take e comping, come nel capitolo "Comp your audio recordings" di Logic Pro.
//!
//! Una cartella take è una regione con più corsie (take); ogni corsia contiene una o più
//! regioni take (`TakePart`) con posizione relativa all'inizio della cartella. Il comp corrente
//! (`Region::comp`) indica quale take suona in ogni tratto; le zone non coperte sono silenzio.
//! I comp possono essere salvati con un nome (`Region::comps`).

use crate::lang::tx;
use crate::model::{AudioClip, Comp, CompSegment, Instrument, Note, Project, Region, Take, TakePart, Track};

/// Parte audio da suonare di una cartella take (tick relativi all'inizio della cartella).
#[derive(Clone, Debug, PartialEq)]
pub struct PlayPart {
    pub clip: AudioClip,
    /// Punto in cui suona il primo fotogramma del clip.
    pub anchor: u64,
    /// Tratto udibile [a, b).
    pub a: u64,
    pub b: u64,
    /// Dissolvenze incrociate ai bordi interni del comp.
    pub xa: bool,
    pub xb: bool,
}

/// Voce del menu della cartella take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakeItem {
    Take(usize),
    Comp(usize),
}

impl Take {
    pub fn new(name: impl Into<String>, parts: Vec<TakePart>) -> Take {
        Take { name: name.into(), notes: Vec::new(), audio: None, parts, color: None }
    }

    /// Take con una sola parte audio.
    pub fn audio(name: impl Into<String>, start: u64, length: u64, clip: AudioClip) -> Take {
        Take::new(name, vec![TakePart { start, length, notes: Vec::new(), audio: Some(clip) }])
    }

    /// Take con una sola parte MIDI (note relative all'inizio della parte).
    pub fn midi(name: impl Into<String>, start: u64, length: u64, notes: Vec<Note>) -> Take {
        Take::new(name, vec![TakePart { start, length, notes, audio: None }])
    }

    /// Parte che contiene il tick relativo `rel`.
    pub fn part_at(&self, rel: u64) -> Option<usize> {
        self.parts.iter().position(|p| rel >= p.start && rel < p.end())
    }

    /// Note della take relative all'inizio della cartella.
    pub fn flat_notes(&self) -> Vec<Note> {
        let mut v: Vec<Note> = self.parts.iter().flat_map(|p| p.notes.iter().filter(|n| n.start < p.length).map(move |n| Note { start: n.start + p.start, length: n.length.min(p.length - n.start), ..*n })).collect();
        v.sort_by_key(|n| (n.start, n.pitch));
        v
    }

    pub fn is_audio(&self) -> bool {
        self.parts.iter().any(|p| p.audio.is_some())
    }
}

impl Region {
    /// Converte le take del vecchio formato (una parte che copre tutta la cartella).
    pub fn migrate_takes(&mut self) {
        let len = self.length;
        for t in &mut self.takes {
            if t.parts.is_empty() && (!t.notes.is_empty() || t.audio.is_some()) {
                t.parts.push(TakePart { start: 0, length: len, notes: std::mem::take(&mut t.notes), audio: t.audio.take() });
            }
            t.notes.clear();
            t.audio = None;
        }
        if !self.comp.is_empty() && self.comps.is_empty() {
            self.comps.push(Comp { name: tx("Comp 1", "Comp 1").into(), segs: self.comp.clone() });
            self.active_comp = Some(0);
        }
    }

    /// Aggiorna il contenuto "visibile" della cartella (note e audio della take attiva).
    pub fn sync_folder(&mut self) {
        if self.takes.is_empty() {
            return;
        }
        self.active_take = self.active_take.min(self.takes.len() - 1);
        let t = &self.takes[self.active_take];
        self.notes = t.flat_notes();
        // Audio di riferimento (inspector, editor): la prima parte della take attiva.
        self.audio = t.parts.iter().find_map(|p| p.audio.clone());
    }

    /// Riporta nella take attiva le modifiche fatte alle note della cartella (piano roll).
    pub fn store_active_take(&mut self) {
        if self.takes.is_empty() {
            return;
        }
        let a = self.active_take.min(self.takes.len() - 1);
        let len = self.length;
        let t = &mut self.takes[a];
        if !t.is_audio() {
            let notes = self.notes.clone();
            for p in &mut t.parts {
                p.notes.clear();
            }
            for n in notes {
                match t.part_at(n.start) {
                    Some(i) => {
                        let p = &mut t.parts[i];
                        p.notes.push(Note { start: n.start - p.start, ..n });
                    }
                    None => {
                        // Nota fuori da tutte le parti: la parte più vicina si allunga per contenerla.
                        if t.parts.is_empty() {
                            t.parts.push(TakePart { start: 0, length: len, notes: Vec::new(), audio: None });
                        }
                        let i = t.parts.iter().enumerate().min_by_key(|(_, p)| if n.start < p.start { p.start - n.start } else { n.start - p.end() + 1 }).map(|(i, _)| i).unwrap_or(0);
                        let p = &mut t.parts[i];
                        if n.start < p.start {
                            let d = p.start - n.start;
                            for m in &mut p.notes {
                                m.start += d;
                            }
                            p.start = n.start;
                            p.length += d;
                        } else {
                            p.length = p.length.max(n.start + n.length - p.start);
                        }
                        p.notes.push(Note { start: n.start - p.start, ..n });
                    }
                }
            }
            for p in &mut t.parts {
                p.notes.sort_by_key(|n| (n.start, n.pitch));
            }
        } else if t.parts.len() == 1 {
            if let Some(c) = &self.audio {
                t.parts[0].audio = Some(c.clone());
            }
        }
    }

    /// Rende attiva la take `i` (il comp corrente viene abbandonato).
    pub fn select_take(&mut self, i: usize) {
        if i >= self.takes.len() {
            return;
        }
        self.store_active_take();
        self.active_take = i;
        self.comp.clear();
        self.active_comp = None;
        self.sync_folder();
    }

    /// Rende attivo il comp salvato `i`.
    pub fn select_comp(&mut self, i: usize) {
        if let Some(segs) = self.comps.get(i).map(|c| c.segs.clone()) {
            self.store_active_take();
            self.comp = segs;
            self.active_comp = Some(i);
            if let Some(s) = self.comp.first() {
                self.active_take = s.take;
            }
            self.sync_folder();
        }
    }

    /// Voce attiva del menu (take o comp).
    pub fn active_item(&self) -> TakeItem {
        match self.active_comp {
            Some(c) if !self.comp.is_empty() => TakeItem::Comp(c),
            _ => TakeItem::Take(self.active_take),
        }
    }

    /// Voci del menu nell'ordine di Logic: comp, poi take.
    pub fn take_items(&self) -> Vec<TakeItem> {
        (0..self.comps.len()).map(TakeItem::Comp).chain((0..self.takes.len()).map(TakeItem::Take)).collect()
    }

    /// Seleziona take o comp precedente/successivo (comandi Select Previous/Next Take or Comp).
    pub fn step_take_or_comp(&mut self, dir: i32) {
        let items = self.take_items();
        if items.is_empty() {
            return;
        }
        let cur = items.iter().position(|x| *x == self.active_item()).unwrap_or(0) as i32;
        let n = items.len() as i32;
        match items[((cur + dir) % n + n) as usize % n as usize] {
            TakeItem::Take(i) => self.select_take(i),
            TakeItem::Comp(i) => self.select_comp(i),
        }
    }

    /// Nome di una voce del menu.
    pub fn item_name(&self, it: TakeItem) -> String {
        match it {
            TakeItem::Take(i) => self.takes.get(i).map(|t| t.name.clone()).unwrap_or_default(),
            TakeItem::Comp(i) => self.comps.get(i).map(|c| c.name.clone()).unwrap_or_default(),
        }
    }

    /// Nome mostrato nell'intestazione della cartella: "Comp 1: Comp 1" o il nome della take.
    pub fn folder_label(&self) -> String {
        match self.active_item() {
            TakeItem::Comp(i) => self.comps.get(i).map(|c| c.name.clone()).unwrap_or_else(|| tx("Comp", "Comp").into()),
            TakeItem::Take(i) => self.takes.get(i).map(|t| t.name.clone()).unwrap_or_default(),
        }
    }

    /// Parti audio da suonare (tick relativi all'inizio della cartella).
    pub fn audio_parts(&self) -> Vec<PlayPart> {
        let mut out = Vec::new();
        if self.takes.is_empty() {
            if let Some(c) = &self.audio {
                out.push(PlayPart { clip: c.clone(), anchor: 0, a: 0, b: self.length, xa: false, xb: false });
            }
            return out;
        }
        let push_take = |out: &mut Vec<PlayPart>, t: &Take, a: u64, b: u64, xa: bool, xb: bool| {
            for p in &t.parts {
                let Some(c) = &p.audio else { continue };
                let (pa, pb) = (p.start.max(a), p.end().min(b));
                if pb > pa {
                    out.push(PlayPart { clip: c.clone(), anchor: p.start, a: pa, b: pb, xa: xa && pa == a, xb: xb && pb == b });
                }
            }
        };
        if self.comp.is_empty() {
            if let Some(t) = self.takes.get(self.active_take) {
                push_take(&mut out, t, 0, self.length, false, false);
            }
        } else {
            for (k, s) in self.comp.iter().enumerate() {
                let Some(t) = self.takes.get(s.take) else { continue };
                // Dissolvenza incrociata solo dove una parte del comp ne tocca un'altra.
                let xa = k > 0 && self.comp[k - 1].end == s.start;
                let xb = self.comp.get(k + 1).is_some_and(|n| n.start == s.end);
                push_take(&mut out, t, s.start, s.end.min(self.length), xa, xb);
            }
        }
        out
    }

    /// Take che suona al tick relativo `rel` (None = silenzio nel comp).
    pub fn take_at(&self, rel: u64) -> Option<usize> {
        if self.comp.is_empty() {
            return Some(self.active_take);
        }
        self.comp.iter().find(|s| rel >= s.start && rel < s.end).map(|s| s.take)
    }

    /// Comp corrente come elenco completo (anche quando suona una take intera).
    fn current_comp(&self) -> Vec<CompSegment> {
        if self.comp.is_empty() {
            vec![CompSegment { start: 0, end: self.length, take: self.active_take }]
        } else {
            self.comp.clone()
        }
    }

    /// Salva il comp corrente nel comp attivo (o ne crea uno nuovo "Comp N").
    fn commit_comp(&mut self, segs: Vec<CompSegment>) {
        let mut segs: Vec<CompSegment> = segs.into_iter().filter(|s| s.end > s.start).collect();
        segs.sort_by_key(|s| s.start);
        let mut merged: Vec<CompSegment> = Vec::with_capacity(segs.len());
        for s in segs {
            match merged.last_mut() {
                Some(l) if l.take == s.take && l.end == s.start => l.end = s.end,
                _ => merged.push(s),
            }
        }
        // Una take intera senza buchi non è un comp.
        if merged.len() == 1 && merged[0].start == 0 && merged[0].end >= self.length && self.active_comp.is_none() {
            let t = merged[0].take;
            self.select_take(t);
            return;
        }
        if let Some(s) = merged.first() {
            self.active_take = s.take;
        }
        self.comp = merged;
        match self.active_comp {
            Some(i) if i < self.comps.len() => self.comps[i].segs = self.comp.clone(),
            _ => {
                let n = self.comps.len() + 1;
                let name = crate::tf!("Comp {}: Comp {}", "Comp {}: Comp {}", n, n);
                self.comps.push(Comp { name, segs: self.comp.clone() });
                self.active_comp = Some(self.comps.len() - 1);
            }
        }
        self.sync_folder();
    }

    /// Quick Swipe: la take `take` suona tra i tick relativi `a` e `b`; lo stesso tratto viene
    /// tolto alle altre take.
    pub fn comp_assign(&mut self, a: u64, b: u64, take: usize) {
        let (a, b) = (a.min(b), a.max(b).min(self.length));
        if b <= a || take >= self.takes.len() {
            return;
        }
        self.store_active_take();
        let mut out = cut_out(&self.current_comp(), a, b);
        out.push(CompSegment { start: a, end: b, take });
        self.commit_comp(out);
    }

    /// Maiusc+trascinamento: toglie dal comp il tratto [a, b) (silenzio).
    pub fn comp_clear(&mut self, a: u64, b: u64) {
        let (a, b) = (a.min(b), a.max(b).min(self.length));
        if b <= a || self.takes.is_empty() {
            return;
        }
        self.store_active_take();
        let out = cut_out(&self.current_comp(), a, b);
        if out.is_empty() {
            // Tutto silenzio: resta un comp vuoto con un tratto minimo non udibile? Logic lascia la
            // take attiva deselezionata; qui il comp diventa vuoto e la cartella tace.
            self.comp = vec![CompSegment { start: 0, end: 0, take: self.active_take }];
            if let Some(i) = self.active_comp {
                if let Some(c) = self.comps.get_mut(i) {
                    c.segs = self.comp.clone();
                }
            }
            return;
        }
        self.commit_comp(out);
    }

    /// Maiusc+clic sull'intestazione di una take: la toglie dal comp; se non ne fa parte, prende
    /// tutte le zone non selezionate delle altre take.
    pub fn comp_toggle_take(&mut self, take: usize) {
        if take >= self.takes.len() {
            return;
        }
        self.store_active_take();
        let cur = self.current_comp();
        let used = cur.iter().any(|s| s.take == take && s.end > s.start);
        if used {
            let out: Vec<CompSegment> = cur.into_iter().filter(|s| s.take != take).collect();
            if out.is_empty() {
                self.comp_clear(0, self.length);
            } else {
                self.commit_comp(out);
            }
        } else {
            let mut out: Vec<CompSegment> = cur.into_iter().filter(|s| s.end > s.start).collect();
            out.sort_by_key(|s| s.start);
            let mut gaps = Vec::new();
            let mut at = 0;
            for s in &out {
                if s.start > at {
                    gaps.push((at, s.start));
                }
                at = at.max(s.end);
            }
            if at < self.length {
                gaps.push((at, self.length));
            }
            for (a, b) in gaps {
                out.push(CompSegment { start: a, end: b, take });
            }
            self.commit_comp(out);
        }
    }

    /// Sposta il bordo di un tratto del comp. `start` = bordo sinistro. Con `shift` il tratto si
    /// accorcia senza allungare i vicini (crea silenzio); altrimenti i tratti adiacenti si adattano.
    pub fn comp_move_edge(&mut self, seg: usize, start: bool, to: u64, shift: bool) {
        let mut segs = self.current_comp();
        segs.sort_by_key(|s| s.start);
        if seg >= segs.len() {
            return;
        }
        let to = to.min(self.length);
        let s = segs[seg];
        if start {
            let lo = if seg > 0 && !shift { segs[seg - 1].start + 1 } else { 0 };
            let to = to.clamp(lo, s.end.saturating_sub(1));
            segs[seg].start = to;
            if seg > 0 && segs[seg - 1].end >= s.start.min(to) {
                // Vicino adiacente o sovrapposto: si accorcia; se adiacente e senza Maiusc, si allunga.
                if !shift || segs[seg - 1].end > to {
                    segs[seg - 1].end = to;
                }
            }
        } else {
            let hi = if seg + 1 < segs.len() && !shift { segs[seg + 1].end - 1 } else { self.length };
            let to = to.clamp(s.start + 1, hi);
            segs[seg].end = to;
            if seg + 1 < segs.len() && segs[seg + 1].start <= s.end.max(to) && (!shift || segs[seg + 1].start < to) {
                segs[seg + 1].start = to;
            }
        }
        self.commit_comp(segs);
    }

    /// Sposta un tratto del comp di `delta` tick: i vicini si allungano o accorciano.
    pub fn comp_move_section(&mut self, seg: usize, delta: i64) {
        let mut segs = self.current_comp();
        segs.sort_by_key(|s| s.start);
        if seg >= segs.len() {
            return;
        }
        let s = segs[seg];
        let lo = if seg > 0 { segs[seg - 1].start as i64 + 1 } else { 0 };
        let hi = if seg + 1 < segs.len() { segs[seg + 1].end as i64 - 1 } else { self.length as i64 };
        let len = (s.end - s.start) as i64;
        let ns = (s.start as i64 + delta).clamp(lo, (hi - len).max(lo)) as u64;
        let ne = ns + len as u64;
        segs[seg].start = ns;
        segs[seg].end = ne;
        if seg > 0 && segs[seg - 1].end == s.start {
            segs[seg - 1].end = ns;
        }
        if seg + 1 < segs.len() && segs[seg + 1].start == s.end {
            segs[seg + 1].start = ne;
        }
        self.commit_comp(segs);
    }

    /// Duplica comp: salva il comp corrente come nuovo comp.
    pub fn duplicate_comp(&mut self) {
        if self.comp.is_empty() {
            return self.create_new_comp();
        }
        let n = self.comps.len() + 1;
        self.comps.push(Comp { name: crate::tf!("Comp {}: Comp {}", "Comp {}: Comp {}", n, n), segs: self.comp.clone() });
        self.active_comp = Some(self.comps.len() - 1);
    }

    /// Crea nuovo comp dalla take corrente.
    pub fn create_new_comp(&mut self) {
        if self.takes.is_empty() {
            return;
        }
        let n = self.comps.len() + 1;
        let segs = vec![CompSegment { start: 0, end: self.length, take: self.active_take }];
        self.comps.push(Comp { name: crate::tf!("Comp {}: Comp {}", "Comp {}: Comp {}", n, n), segs: segs.clone() });
        self.comp = segs;
        self.active_comp = Some(self.comps.len() - 1);
        self.sync_folder();
    }

    pub fn rename_item(&mut self, it: TakeItem, name: String) {
        match it {
            TakeItem::Take(i) => {
                if let Some(t) = self.takes.get_mut(i) {
                    t.name = name;
                }
            }
            TakeItem::Comp(i) => {
                if let Some(c) = self.comps.get_mut(i) {
                    c.name = name;
                }
            }
        }
    }

    /// Elimina il comp `i`.
    pub fn delete_comp(&mut self, i: usize) {
        if i >= self.comps.len() {
            return;
        }
        self.comps.remove(i);
        match self.active_comp {
            Some(a) if a == i => {
                self.active_comp = None;
                let t = self.active_take;
                self.comp.clear();
                self.select_take(t);
            }
            Some(a) if a > i => self.active_comp = Some(a - 1),
            _ => {}
        }
    }

    /// Elimina tutti i comp tranne quello attivo.
    pub fn delete_other_comps(&mut self) {
        if let Some(a) = self.active_comp {
            let keep = self.comps[a].clone();
            self.comps = vec![keep];
            self.active_comp = Some(0);
        }
    }

    /// Elimina la take `i`: le parti del comp che la usano vengono tolte; con una sola take
    /// rimasta la cartella torna una regione normale.
    pub fn delete_take(&mut self, i: usize) {
        if i >= self.takes.len() {
            return;
        }
        self.store_active_take();
        self.takes.remove(i);
        let fix = |segs: &mut Vec<CompSegment>| {
            segs.retain(|s| s.take != i);
            for s in segs.iter_mut() {
                if s.take > i {
                    s.take -= 1;
                }
            }
        };
        fix(&mut self.comp);
        for c in &mut self.comps {
            fix(&mut c.segs);
        }
        self.comps.retain(|c| !c.segs.is_empty());
        if self.active_comp.is_some_and(|a| a >= self.comps.len()) {
            self.active_comp = None;
        }
        if self.active_take == i {
            self.active_take = self.takes.len().saturating_sub(1);
            if self.active_comp.is_none() {
                self.comp.clear();
            }
        } else if self.active_take > i {
            self.active_take -= 1;
        }
        if self.takes.len() <= 1 {
            // Resta una regione normale con il contenuto dell'ultima take.
            let t = self.takes.pop();
            self.takes.clear();
            self.comp.clear();
            self.comps.clear();
            self.active_comp = None;
            self.active_take = 0;
            self.take_open = false;
            if let Some(t) = t {
                self.notes = t.flat_notes();
                let first = t.parts.iter().find(|p| p.audio.is_some());
                self.audio = first.and_then(|p| p.audio.clone());
            }
            return;
        }
        self.sync_folder();
    }

    /// Taglia le regioni take ai bordi delle sezioni del comp (Slice at Comp Section Borders).
    pub fn slice_at_comp_borders(&mut self, p: &Project) {
        let mut cuts: Vec<u64> = self.comp.iter().flat_map(|s| [s.start, s.end]).filter(|&c| c > 0 && c < self.length).collect();
        cuts.sort_unstable();
        cuts.dedup();
        let start = self.start;
        for t in &mut self.takes {
            for &c in &cuts {
                if let Some(pi) = t.part_at(c) {
                    split_part(p, start, t, pi, c);
                }
            }
        }
    }

    /// Accorcia le regioni take alle sezioni attive del comp (Trim to Active Comp Sections).
    pub fn trim_to_active_comp_sections(&mut self, p: &Project) {
        self.slice_at_comp_borders(p);
        let comp = self.current_comp();
        for (ti, t) in self.takes.iter_mut().enumerate() {
            t.parts.retain(|part| comp.iter().any(|s| s.take == ti && s.start < part.end() && s.end > part.start));
        }
    }

    /// Tutti i clip audio della regione (anche quelli delle take).
    pub fn clips(&self) -> impl Iterator<Item = &AudioClip> {
        self.audio.iter().chain(self.takes.iter().flat_map(|t| t.parts.iter().filter_map(|p| p.audio.as_ref())))
    }

    /// Tutti i clip audio della regione, modificabili (anche quelli delle take).
    pub fn clips_mut(&mut self) -> impl Iterator<Item = &mut AudioClip> {
        self.audio.iter_mut().chain(self.takes.iter_mut().flat_map(|t| t.parts.iter_mut().filter_map(|p| p.audio.as_mut())))
    }

    /// Lunghezza effettiva di una corsia (fine dell'ultima parte).
    pub fn lane_end(&self, take: usize) -> u64 {
        self.takes.get(take).and_then(|t| t.parts.iter().map(|p| p.end()).max()).unwrap_or(0)
    }
}

/// Toglie il tratto [a, b) da un elenco di segmenti di comp.
fn cut_out(segs: &[CompSegment], a: u64, b: u64) -> Vec<CompSegment> {
    let mut out = Vec::with_capacity(segs.len() + 2);
    for s in segs {
        if s.end <= a || s.start >= b {
            out.push(*s);
            continue;
        }
        if s.start < a {
            out.push(CompSegment { start: s.start, end: a, take: s.take });
        }
        if s.end > b {
            out.push(CompSegment { start: b, end: s.end, take: s.take });
        }
    }
    out
}

/// Fotogrammi di file tra due punti della timeline (tiene conto del tempo e del Flex Time).
fn frames_between(p: &Project, c: &AudioClip, from_tick: u64, to_tick: u64) -> u64 {
    let Some(f) = p.audio_file(c.file) else { return 0 };
    let sr = f.sample_rate as f64;
    let secs = p.tick_to_seconds(to_tick as f64) - p.tick_to_seconds(from_tick as f64);
    (c.to_src(c.to_play(c.offset as f64) + secs * sr) - c.offset as f64).round().max(0.0) as u64
}

/// Divide la parte `pi` della take al tick relativo `at`.
fn split_part(p: &Project, folder_start: u64, t: &mut Take, pi: usize, at: u64) {
    let part = t.parts[pi].clone();
    if at <= part.start || at >= part.end() {
        return;
    }
    let cut = at - part.start;
    let mut left = part.clone();
    let mut right = part.clone();
    left.length = cut;
    right.start = at;
    right.length = part.length - cut;
    left.notes = part.notes.iter().filter(|n| n.start < cut).map(|n| Note { length: n.length.min(cut - n.start), ..*n }).collect();
    right.notes = part.notes.iter().filter(|n| n.start >= cut).map(|n| Note { start: n.start - cut, ..*n }).collect();
    if let Some(c) = &part.audio {
        let fr = frames_between(p, c, folder_start + part.start, folder_start + at).min(c.frames);
        let mut lc = c.clone();
        lc.frames = fr;
        lc.fade_out_ms = 0.0;
        let mut rc = c.clone();
        rc.offset += fr;
        rc.frames = c.frames - fr;
        rc.fade_in_ms = 0.0;
        left.audio = Some(lc);
        right.audio = Some(rc);
    }
    t.parts[pi] = left;
    t.parts.insert(pi + 1, right);
}

/// Esportare o spostare in una nuova traccia: take o comp attivi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpackMode {
    /// Tracce con lo stesso channel strip (tutte silenziate tranne il comp attivo).
    SameChannel,
    /// Tracce indipendenti.
    Independent,
    /// Tracce indipendenti con le take inattive silenziate.
    IndependentMuteInactive,
    /// Alternative della traccia.
    Alternatives,
}

impl Project {
    fn find_region(&self, rid: u64) -> Option<(usize, usize)> {
        self.tracks.iter().enumerate().find_map(|(ti, t)| t.regions.iter().position(|r| r.id == rid).map(|ri| (ti, ri)))
    }

    /// Converte il formato vecchio delle cartelle take di tutto il progetto.
    pub fn migrate_takes(&mut self) {
        for t in &mut self.tracks {
            let alts = t.alternatives.iter_mut().flat_map(|a| a.regions.iter_mut());
            for r in t.regions.iter_mut().chain(alts) {
                r.migrate_takes();
                r.sync_folder();
            }
        }
    }

    /// Regioni del comp o della take attiva come regioni normali (relative alla timeline).
    pub fn folder_result_regions(&mut self, r: &Region, name: &str) -> Vec<Region> {
        let mut out = Vec::new();
        if r.takes.is_empty() {
            return out;
        }
        let audio = r.takes.iter().any(|t| t.is_audio());
        if !audio {
            let id = self.alloc_id();
            let mut g = Region::new(id, name.to_string(), r.start, r.length, r.takes[r.active_take].flat_notes());
            g.muted = r.muted;
            out.push(g);
            return out;
        }
        for pp in r.audio_parts() {
            let skip = frames_between(self, &pp.clip, r.start + pp.anchor, r.start + pp.a).min(pp.clip.frames);
            let len = frames_between(self, &pp.clip, r.start + pp.a, r.start + pp.b).min(pp.clip.frames - skip);
            if len == 0 {
                continue;
            }
            let id = self.alloc_id();
            let mut g = Region::new(id, name.to_string(), r.start + pp.a, pp.b - pp.a, Vec::new());
            g.muted = r.muted;
            g.audio = Some(AudioClip { offset: pp.clip.offset + skip, frames: len, fade_in_ms: if pp.xa { 5.0 } else { pp.clip.fade_in_ms }, fade_out_ms: if pp.xb { 5.0 } else { pp.clip.fade_out_ms }, ..pp.clip.clone() });
            out.push(g);
        }
        out
    }

    /// Regioni di una take come regioni normali.
    fn take_regions(&mut self, r: &Region, take: usize) -> Vec<Region> {
        let Some(t) = r.takes.get(take).cloned() else { return Vec::new() };
        let mut out = Vec::new();
        for p in &t.parts {
            let id = self.alloc_id();
            let mut g = Region::new(id, format!("{}: {}", r.name, t.name), r.start + p.start, p.length, p.notes.clone());
            g.audio = p.audio.clone();
            out.push(g);
        }
        out
    }

    /// Appiattisci: la cartella diventa le regioni del comp (o della take) attivo.
    pub fn flatten_take_folder(&mut self, rid: u64) -> Vec<u64> {
        let Some((ti, ri)) = self.find_region(rid) else { return Vec::new() };
        let mut r = self.tracks[ti].regions[ri].clone();
        if !r.is_take_folder() {
            return vec![rid];
        }
        r.store_active_take();
        let name = r.name.clone();
        let mut parts = self.folder_result_regions(&r, &name);
        if let Some(first) = parts.first_mut() {
            first.id = rid;
        }
        let ids = parts.iter().map(|g| g.id).collect();
        let t = &mut self.tracks[ti];
        t.regions.remove(ri);
        t.regions.extend(parts);
        ids
    }

    /// Nuova traccia sotto `ti` con lo stesso tipo di canale e le regioni indicate.
    fn new_track_below(&mut self, ti: usize, name: String, regions: Vec<Region>, same_channel: bool, mute: bool) -> u64 {
        let id = self.alloc_id();
        let src = self.tracks[ti].clone();
        let mut t: Track = src.clone();
        t.id = id;
        t.name = name;
        t.regions = regions;
        t.alternatives.clear();
        t.alt_active = 0;
        t.automation.clear();
        t.solo = false;
        t.mute = mute;
        t.frozen = None;
        if same_channel {
            t.channel_of = Some(src.channel_of.unwrap_or(src.id));
        } else {
            t.channel_of = None;
            // I plug-in non si duplicano: la nuova traccia riceve una copia delle impostazioni
            // quando l'interfaccia li ricarica (stessa configurazione del canale d'origine).
        }
        if t.mute && same_channel {
            // Con lo stesso channel strip il mute è delle regioni (il canale è condiviso).
            t.mute = false;
            for r in &mut t.regions {
                r.muted = true;
            }
        }
        let pos = self.tracks[ti + 1..].iter().position(|x| x.parent != Some(src.id)).map(|k| ti + 1 + k).unwrap_or(self.tracks.len());
        self.tracks.insert(pos.min(self.tracks.len()), t);
        id
    }

    /// Esporta (o sposta) la take o il comp attivo in una nuova traccia sotto la cartella.
    pub fn export_active_to_track(&mut self, rid: u64, remove: bool) -> Option<u64> {
        let (ti, ri) = self.find_region(rid)?;
        let mut r = self.tracks[ti].regions[ri].clone();
        if !r.is_take_folder() {
            return None;
        }
        r.store_active_take();
        let item = r.active_item();
        let label = r.item_name(item);
        let regions = match item {
            TakeItem::Take(i) => self.take_regions(&r, i),
            TakeItem::Comp(_) => {
                let name = format!("{}: {}", r.name, label);
                self.folder_result_regions(&r, &name)
            }
        };
        let tname = format!("{} – {}", self.tracks[ti].name, label);
        let id = self.new_track_below(ti, tname, regions, false, false);
        if remove {
            if let Some((ti, ri)) = self.find_region(rid) {
                let g = &mut self.tracks[ti].regions[ri];
                match item {
                    TakeItem::Take(i) => g.delete_take(i),
                    TakeItem::Comp(i) => g.delete_comp(i),
                }
            }
        }
        Some(id)
    }

    /// Spacchetta la cartella take: una traccia (o alternativa) per il comp attivo, ogni take e
    /// ogni altro comp, nell'ordine del menu. Restituisce le nuove tracce.
    pub fn unpack_take_folder_mode(&mut self, rid: u64, mode: UnpackMode) -> Vec<u64> {
        let Some((ti, ri)) = self.find_region(rid) else { return Vec::new() };
        let mut r = self.tracks[ti].regions[ri].clone();
        if !r.is_take_folder() {
            return Vec::new();
        }
        r.store_active_take();
        let active = r.active_item();
        // Ordine: comp attivo (o take attiva), poi le take, poi i comp restanti.
        let mut order = vec![active];
        order.extend((0..r.takes.len()).map(TakeItem::Take).filter(|x| *x != active));
        order.extend((0..r.comps.len()).map(TakeItem::Comp).filter(|x| *x != active));
        let mut contents: Vec<(String, Vec<Region>)> = Vec::new();
        for it in &order {
            let mut rr = r.clone();
            let regs = match *it {
                TakeItem::Take(i) => self.take_regions(&rr, i),
                TakeItem::Comp(i) => {
                    rr.select_comp(i);
                    let n = format!("{}: {}", r.name, r.item_name(*it));
                    self.folder_result_regions(&rr, &n)
                }
            };
            contents.push((r.item_name(*it), regs));
        }
        let mut made = Vec::new();
        match mode {
            UnpackMode::Alternatives => {
                // La traccia tiene la prima versione; le altre diventano alternative.
                let base: Vec<Region> = self.tracks[ti].regions.iter().filter(|g| g.id != rid).cloned().collect();
                let mut alts = Vec::new();
                for (name, regs) in &contents {
                    let mut all = base.clone();
                    all.extend(regs.iter().cloned());
                    alts.push(crate::model::TrackAlternative { name: name.clone(), regions: all });
                }
                // Ogni alternativa ha regioni con id propri.
                for a in alts.iter_mut().skip(1) {
                    for g in &mut a.regions {
                        g.id = self.alloc_id();
                    }
                }
                let t = &mut self.tracks[ti];
                let at = if t.alternatives.is_empty() {
                    0
                } else {
                    let a = t.alt_active.min(t.alternatives.len() - 1);
                    t.alternatives.remove(a);
                    a
                };
                for (k, alt) in alts.into_iter().enumerate() {
                    t.alternatives.insert(at + k, alt);
                }
                t.alt_active = at;
                t.regions = t.alternatives[at].regions.clone();
                made.push(t.id);
            }
            _ => {
                // La cartella sparisce: la traccia originale resta senza di essa.
                self.tracks[ti].regions.retain(|g| g.id != rid);
                let mut at = ti;
                for (k, (name, regs)) in contents.into_iter().enumerate() {
                    let mute = match mode {
                        UnpackMode::SameChannel | UnpackMode::IndependentMuteInactive => k > 0,
                        _ => false,
                    };
                    let tname = format!("{} – {}", self.tracks[ti].name, name);
                    let id = self.new_track_below(at, tname, regs, mode == UnpackMode::SameChannel, mute);
                    at = self.tracks.iter().position(|x| x.id == id).unwrap_or(at);
                    made.push(id);
                }
            }
        }
        made
    }

    /// Spacchetta (formato precedente): tracce indipendenti con le take inattive silenziate.
    pub fn unpack_take_folder(&mut self, rid: u64) -> Vec<u64> {
        self.unpack_take_folder_mode(rid, UnpackMode::IndependentMuteInactive)
    }

    /// Impacchetta le regioni in una cartella take (Pack Take Folder). La cartella va sulla
    /// traccia più in alto. Regioni una dopo l'altra sulla stessa traccia danno un comp.
    pub fn pack_take_folder(&mut self, ids: &[u64]) -> Option<u64> {
        let mut found: Vec<(usize, Region)> = ids.iter().filter_map(|&id| self.find_region(id).map(|(ti, ri)| (ti, self.tracks[ti].regions[ri].clone()))).collect();
        if found.is_empty() {
            return None;
        }
        found.sort_by_key(|(ti, r)| (*ti, r.start));
        let top = found.iter().map(|(ti, _)| *ti).min()?;
        let start = found.iter().map(|(_, r)| r.start).min()?;
        let end = found.iter().map(|(_, r)| r.end()).max()?;
        let same_track = found.iter().all(|(ti, _)| *ti == found[0].0);
        let sequential = same_track && found.windows(2).all(|w| w[0].1.end() <= w[1].1.start);
        let mut takes = Vec::new();
        for (k, (_, r)) in found.iter().enumerate() {
            if r.is_take_folder() {
                for t in &r.takes {
                    let mut t = t.clone();
                    for p in &mut t.parts {
                        p.start += r.start - start;
                    }
                    takes.push(t);
                }
                continue;
            }
            let name = crate::tf!("Take {}", "Take {}", k + 1);
            takes.push(Take::new(name, vec![TakePart { start: r.start - start, length: r.length, notes: r.notes.clone(), audio: r.audio.clone() }]));
        }
        for (ti, r) in &found {
            self.tracks[*ti].regions.retain(|g| g.id != r.id);
        }
        let id = self.alloc_id();
        let mut g = Region::new(id, found[0].1.name.clone(), start, end - start, Vec::new());
        g.takes = takes;
        if g.takes.len() == 1 {
            // Una sola regione: diventa la take, senza comp.
            g.active_take = 0;
        } else {
            g.active_take = g.takes.len() - 1;
            if sequential {
                let segs: Vec<CompSegment> = g.takes.iter().enumerate().flat_map(|(i, t)| t.parts.iter().map(move |p| CompSegment { start: p.start, end: p.end(), take: i })).collect();
                g.comp = segs.clone();
                g.comps.push(Comp { name: crate::tf!("Comp {}: Comp {}", "Comp {}: Comp {}", 1, 1), segs });
                g.active_comp = Some(0);
            }
        }
        g.sync_folder();
        self.tracks[top].regions.push(g);
        Some(id)
    }

    /// Divide una cartella take al tick `at`: tutte le take vengono tagliate nello stesso punto.
    pub fn split_take_folder(&mut self, rid: u64, at: u64, new_id: u64) -> Option<(Region, Region)> {
        let (ti, ri) = self.find_region(rid)?;
        let mut r = self.tracks[ti].regions[ri].clone();
        if at <= r.start || at >= r.end() {
            return None;
        }
        r.store_active_take();
        let cut = at - r.start;
        let mut left = r.clone();
        let mut right = r.clone();
        right.id = new_id;
        right.start = at;
        right.length = r.length - cut;
        left.length = cut;
        for (k, t) in r.takes.iter().enumerate() {
            let mut tt = t.clone();
            if let Some(pi) = tt.part_at(cut) {
                split_part(self, r.start, &mut tt, pi, cut);
            }
            left.takes[k].parts = tt.parts.iter().filter(|p| p.start < cut).cloned().collect();
            right.takes[k].parts = tt.parts.iter().filter(|p| p.start >= cut).map(|p| TakePart { start: p.start - cut, ..p.clone() }).collect();
        }
        let lsegs = |segs: &[CompSegment]| -> Vec<CompSegment> { segs.iter().filter(|s| s.start < cut).map(|s| CompSegment { end: s.end.min(cut), ..*s }).collect() };
        let rsegs = |segs: &[CompSegment]| -> Vec<CompSegment> { segs.iter().filter(|s| s.end > cut).map(|s| CompSegment { start: s.start.max(cut) - cut, end: s.end - cut, take: s.take }).collect() };
        left.comp = lsegs(&r.comp);
        right.comp = rsegs(&r.comp);
        for (i, c) in r.comps.iter().enumerate() {
            left.comps[i].segs = lsegs(&c.segs);
            right.comps[i].segs = rsegs(&c.segs);
        }
        left.sync_folder();
        right.sync_folder();
        Some((left, right))
    }

    /// Cartella take dalla regione `rid` esistente e da una nuova registrazione: la registrazione
    /// diventa l'ultima take (attiva). `new_start`/`new_len` in tick assoluti.
    pub fn add_take_over(&mut self, rid: u64, name: String, new_start: u64, new_part: TakePart) -> Option<u64> {
        let (ti, ri) = self.find_region(rid)?;
        let mut r = self.tracks[ti].regions[ri].clone();
        r.store_active_take();
        if !r.is_take_folder() {
            let base = Take::new(tx("Take 1", "Take 1"), vec![TakePart { start: 0, length: r.length, notes: r.notes.clone(), audio: r.audio.clone() }]);
            r.takes = vec![base];
            r.active_take = 0;
        }
        // Allarga la cartella per contenere la nuova take.
        let new_end = new_start + new_part.length;
        if new_start < r.start {
            let d = r.start - new_start;
            for t in &mut r.takes {
                for p in &mut t.parts {
                    p.start += d;
                }
            }
            for s in r.comp.iter_mut().chain(r.comps.iter_mut().flat_map(|c| c.segs.iter_mut())) {
                s.start += d;
                s.end += d;
            }
            r.start = new_start;
            r.length += d;
        }
        if new_end > r.end() {
            r.length = new_end - r.start;
        }
        r.takes.push(Take::new(name, vec![TakePart { start: new_start - r.start, ..new_part }]));
        r.active_take = r.takes.len() - 1;
        r.comp.clear();
        r.active_comp = None;
        r.sync_folder();
        self.tracks[ti].regions[ri] = r;
        Some(rid)
    }

    /// Accorcia o allunga una regione take. Con `junction` (bordo condiviso con la regione vicina
    /// della stessa corsia) la vicina si adatta, così non resta silenzio.
    pub fn trim_take_part(&mut self, rid: u64, take: usize, part: usize, new_start: Option<u64>, new_end: Option<u64>, junction: bool) {
        let Some((ti, ri)) = self.find_region(rid) else { return };
        let r = self.tracks[ti].regions[ri].clone();
        let Some(t) = r.takes.get(take) else { return };
        let Some(p) = t.parts.get(part).cloned() else { return };
        let mut parts = t.parts.clone();
        let fs = r.start;
        if let Some(ns) = new_start {
            let lo = if part > 0 { parts[part - 1].start + 1 } else { 0 };
            let ns = ns.clamp(lo, p.end().saturating_sub(1));
            let mut np = p.clone();
            if ns > p.start {
                let d = ns - p.start;
                if let Some(c) = np.audio.as_mut() {
                    let fr = frames_between(self, c, fs + p.start, fs + ns).min(c.frames.saturating_sub(1));
                    c.offset += fr;
                    c.frames -= fr;
                }
                np.notes = np.notes.into_iter().filter(|n| n.start >= d).map(|n| Note { start: n.start - d, ..n }).collect();
            } else if ns < p.start {
                let d = p.start - ns;
                if let Some(c) = np.audio.as_mut() {
                    let fr = frames_between(self, c, fs + ns, fs + p.start).min(c.offset);
                    c.offset -= fr;
                    c.frames += fr;
                }
                for n in &mut np.notes {
                    n.start += d;
                }
            }
            np.length = p.end() - ns;
            np.start = ns;
            if junction && part > 0 && parts[part - 1].end() >= p.start.min(ns) {
                parts[part - 1].length = ns - parts[part - 1].start;
            }
            parts[part] = np;
        }
        if let Some(ne) = new_end {
            let p = parts[part].clone();
            let hi = if part + 1 < parts.len() { parts[part + 1].end() - 1 } else { r.length };
            let ne = ne.clamp(p.start + 1, hi);
            let mut np = p.clone();
            np.length = ne - p.start;
            if let Some(c) = np.audio.as_mut() {
                let want = frames_between(self, c, fs + p.start, fs + ne);
                let total = self.audio_file(c.file).map(|f| f.frames).unwrap_or(u64::MAX);
                c.frames = want.min(total.saturating_sub(c.offset)).max(1);
            }
            parts[part] = np;
            if junction && part + 1 < parts.len() && parts[part + 1].start <= p.end().max(ne) {
                let next = parts[part + 1].clone();
                let d_new = ne;
                if next.start != d_new {
                    // La vicina comincia dove finisce questa.
                    let mut nn = next.clone();
                    if d_new > next.start {
                        let cut = d_new - next.start;
                        if let Some(c) = nn.audio.as_mut() {
                            let fr = frames_between(self, c, fs + next.start, fs + d_new).min(c.frames.saturating_sub(1));
                            c.offset += fr;
                            c.frames -= fr;
                        }
                        nn.notes = nn.notes.into_iter().filter(|n| n.start >= cut).map(|n| Note { start: n.start - cut, ..n }).collect();
                    } else {
                        let add = next.start - d_new;
                        if let Some(c) = nn.audio.as_mut() {
                            let fr = frames_between(self, c, fs + d_new, fs + next.start).min(c.offset);
                            c.offset -= fr;
                            c.frames += fr;
                        }
                        for n in &mut nn.notes {
                            n.start += add;
                        }
                    }
                    nn.length = next.end() - d_new;
                    nn.start = d_new;
                    parts[part + 1] = nn;
                }
            }
        }
        let g = &mut self.tracks[ti].regions[ri];
        g.takes[take].parts = parts;
        g.sync_folder();
    }

    /// Taglia una regione take al tick relativo `at` (forbici sulla corsia).
    pub fn cut_take_part(&mut self, rid: u64, take: usize, at: u64) {
        let Some((ti, ri)) = self.find_region(rid) else { return };
        let r = self.tracks[ti].regions[ri].clone();
        let Some(mut t) = r.takes.get(take).cloned() else { return };
        if let Some(pi) = t.part_at(at) {
            split_part(self, r.start, &mut t, pi, at);
            self.tracks[ti].regions[ri].takes[take] = t;
        }
    }

    /// Sposta una regione take (nella stessa corsia o in un'altra). Nelle cartelle le regioni take
    /// non si sovrappongono mai: quelle coperte nella corsia di arrivo vengono accorciate.
    pub fn move_take_part(&mut self, rid: u64, take: usize, part: usize, new_start: u64, to_take: usize) {
        let Some((ti, ri)) = self.find_region(rid) else { return };
        let mut r = self.tracks[ti].regions[ri].clone();
        if take >= r.takes.len() || part >= r.takes[take].parts.len() {
            return;
        }
        let mut p = r.takes[take].parts.remove(part);
        let len = p.length;
        let ns = new_start.min(r.length.saturating_sub(len.min(r.length)));
        // L'audio si ancora alla nuova posizione: stesso contenuto, altro punto della cartella.
        p.start = ns;
        let to = to_take.min(r.takes.len());
        if to == r.takes.len() {
            // Nuova corsia sotto la cartella.
            r.takes.push(Take::new(crate::tf!("Take {}", "Take {}", r.takes.len() + 1), Vec::new()));
        }
        let lane = &mut r.takes[to].parts;
        let (a, b) = (p.start, p.end());
        let mut kept = Vec::new();
        for q in lane.drain(..) {
            if q.end() <= a || q.start >= b {
                kept.push(q);
            } else if q.start < a {
                let mut l = q.clone();
                l.length = a - q.start;
                if let Some(c) = l.audio.as_mut() {
                    c.frames = frames_between(self, c, r.start + q.start, r.start + a).max(1);
                }
                kept.push(l);
            }
        }
        kept.push(p);
        kept.sort_by_key(|q| q.start);
        r.takes[to].parts = kept;
        // Le corsie rimaste vuote spariscono.
        let mut removed = Vec::new();
        for k in (0..r.takes.len()).rev() {
            if r.takes[k].parts.is_empty() {
                removed.push(k);
            }
        }
        for k in removed {
            r.delete_take(k);
        }
        r.sync_folder();
        self.tracks[ti].regions[ri] = r;
    }

    /// Colora le take di una cartella come in Logic: stessa riga della tavolozza, avanzando di
    /// alcune colonne per ogni take (Colora automaticamente le take).
    pub fn colorize_takes(&mut self, rid: u64) {
        let Some((ti, ri)) = self.find_region(rid) else { return };
        let base = self.tracks[ti].color;
        let r = &mut self.tracks[ti].regions[ri];
        for (k, t) in r.takes.iter_mut().enumerate() {
            t.color = Some(rotate_hue(base, k as f32 * 0.17));
        }
    }

    /// Tipo di traccia adatto a una cartella (MIDI o audio).
    pub fn folder_is_audio(&self, rid: u64) -> bool {
        self.find_region(rid).is_some_and(|(ti, _)| matches!(self.tracks[ti].instrument, Instrument::Audio(_)))
    }
}

/// Ruota la tinta di un colore RGB (0..1 = giro completo).
pub fn rotate_hue(c: [u8; 3], turn: f32) -> [u8; 3] {
    let (r, g, b) = (c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    let (mut h, s) = if d == 0.0 {
        (0.0, 0.0)
    } else {
        let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-6);
        let h = if max == r { ((g - b) / d).rem_euclid(6.0) } else if max == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
        (h / 6.0, s)
    };
    h = (h + turn).rem_euclid(1.0);
    let c2 = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c2 * (1.0 - ((h * 6.0) % 2.0 - 1.0).abs());
    let m = l - c2 / 2.0;
    let (r1, g1, b1) = match (h * 6.0) as u32 {
        0 => (c2, x, 0.0),
        1 => (x, c2, 0.0),
        2 => (0.0, c2, x),
        3 => (0.0, x, c2),
        4 => (x, 0.0, c2),
        _ => (c2, 0.0, x),
    };
    [((r1 + m) * 255.0).round() as u8, ((g1 + m) * 255.0).round() as u8, ((b1 + m) * 255.0).round() as u8]
}
