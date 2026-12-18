//! Operazioni dell'area tracce dei menu Modifica e Funzioni di Logic Pro: taglia/inserisci tempo,
//! sposta (al cursore, alla traccia selezionata, ridistribuisci, scorri, ruota), rifila, dividi ai
//! localizzatori, separa eventi MIDI, unisci per tracce, lunghezza, ripeti, elimina e sposta,
//! loop/ripetizioni, alias e colori.
//!
//! `sel` vuoto = tutte le regioni (come i pulsanti della barra strumenti di Logic).

use crate::model::{Note, Project, Region};

/// Sezione copiata o tagliata tra i localizzatori (per Inserisci sezione al cursore).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SectionClip {
    pub len: u64,
    /// (traccia, regione con `start` relativo all'inizio della sezione).
    pub parts: Vec<(u64, Region)>,
}

/// Dissolvenza calcolata da una selezione a riquadro: regione, nuova entrata (ms), nuova uscita (ms, tipo).
pub type MarqueeFade = (u64, Option<f32>, Option<(f32, crate::model::FadeType)>);

impl Project {
    /// "Applica l'ultima dissolvenza o dissolvi la selezione a riquadro": per ogni traccia del
    /// riquadro [start, end) sceglie, come Logic, una dissolvenza in uscita, in entrata o una
    /// dissolvenza incrociata a potenza costante sulla giunzione racchiusa.
    pub fn marquee_fades(&self, start: u64, end: u64, tracks: &[u64]) -> Vec<MarqueeFade> {
        use crate::model::FadeType;
        let ms_of = |a: u64, b: u64| ((self.tick_to_seconds(b as f64) - self.tick_to_seconds(a as f64)) * 1000.0).max(0.0) as f32;
        // Tolleranza "entro lo stesso pixel".
        let tol = crate::PPQ / 32;
        let mut edits = Vec::new();
        for tid in tracks {
            let Some(t) = self.track(*tid) else { continue };
            let mut regs: Vec<&crate::model::Region> = t.regions.iter().filter(|r| r.audio.is_some()).collect();
            regs.sort_by_key(|r| r.start);
            for (i, r) in regs.iter().enumerate() {
                let next = regs.get(i + 1).filter(|n| n.start.abs_diff(r.end()) <= 2);
                let prev = i.checked_sub(1).and_then(|k| regs.get(k)).filter(|q| q.end().abs_diff(r.start) <= 2);
                let j = r.end();
                if let Some(n) = next {
                    if start > r.start && end < n.end() && start < j && end > j {
                        edits.push((r.id, None, Some((ms_of(start, end), FadeType::EqP))));
                        continue;
                    }
                }
                if next.is_none() && start > r.start && start < j && (end >= j || end.abs_diff(j) <= tol) {
                    edits.push((r.id, None, Some((ms_of(start, j), FadeType::Out))));
                    continue;
                }
                let starts_on = start.abs_diff(r.start) <= tol;
                if prev.is_none() && (start <= r.start || starts_on) && end > r.start && end < r.end() {
                    edits.push((r.id, Some(ms_of(r.start, end)), None));
                }
            }
        }
        edits
    }

    fn all_region_ids(&self) -> Vec<u64> {
        self.tracks.iter().flat_map(|t| t.regions.iter().map(|r| r.id)).collect()
    }

    fn targets(&self, sel: &[u64]) -> Vec<u64> {
        if sel.is_empty() { self.all_region_ids() } else { sel.to_vec() }
    }

    pub fn track_of_region(&self, rid: u64) -> Option<u64> {
        self.tracks.iter().find(|t| t.regions.iter().any(|r| r.id == rid)).map(|t| t.id)
    }

    /// Divide al tick `at` le regioni indicate che lo attraversano; aggiunge le parti destre a `ids`.
    fn split_targets_at(&mut self, ids: &mut Vec<u64>, at: u64) {
        for id in ids.clone() {
            if let Some(r) = self.region_by_id(id) {
                if r.start < at && r.end() > at {
                    if let Some(n) = self.split_region(id, at) {
                        ids.push(n);
                    }
                }
            }
        }
    }

    /// Sposta di `delta` tick tutti gli eventi globali da `from` in poi (marker, sezioni, tempo,
    /// metro, armature, trasposizione, accordi, automazione, fine del brano).
    pub fn shift_globals(&mut self, from: u64, delta: i64) {
        let sh = |t: &mut u64| {
            if *t >= from {
                *t = (*t as i64 + delta).max(0) as u64;
            }
        };
        for m in &mut self.markers {
            sh(&mut m.tick);
        }
        for s in &mut self.sections {
            sh(&mut s.start);
        }
        for c in &mut self.tempo_changes {
            sh(&mut c.tick);
        }
        for c in &mut self.signature_changes {
            sh(&mut c.tick);
        }
        for c in &mut self.key_changes {
            if c.tick > 0 {
                sh(&mut c.tick);
            }
        }
        for c in &mut self.transpose_points {
            sh(&mut c.tick);
        }
        for c in &mut self.chords {
            sh(&mut c.tick);
        }
        for t in &mut self.tracks {
            for l in &mut t.automation {
                for p in &mut l.points {
                    sh(&mut p.tick);
                }
            }
        }
        for l in self.master_automation.iter_mut().chain(self.final_automation.iter_mut()) {
            for p in &mut l.points {
                sh(&mut p.tick);
            }
        }
        if self.song_end >= from {
            self.song_end = (self.song_end as i64 + delta).max(0) as u64;
        }
        self.normalize_tempo();
    }

    /// Elimina gli eventi globali in [a, b).
    fn clear_globals(&mut self, a: u64, b: u64) {
        let keep = |t: u64| t < a || t >= b;
        self.markers.retain(|m| keep(m.tick));
        self.sections.retain(|s| keep(s.start));
        self.tempo_changes.retain(|c| keep(c.tick));
        self.signature_changes.retain(|c| keep(c.tick));
        self.key_changes.retain(|c| c.tick == 0 || keep(c.tick));
        self.transpose_points.retain(|c| keep(c.tick));
        self.chords.retain(|c| keep(c.tick));
        for t in &mut self.tracks {
            for l in &mut t.automation {
                l.points.retain(|p| keep(p.tick));
            }
        }
    }

    fn regions_in(&self, ids: &[u64], a: u64, b: u64) -> Vec<(u64, Region)> {
        let mut v = Vec::new();
        for t in &self.tracks {
            for r in t.regions.iter().filter(|r| ids.contains(&r.id) && r.start >= a && r.end() <= b) {
                v.push((t.id, r.clone()));
            }
        }
        v
    }

    fn remove_regions(&mut self, ids: &[u64]) {
        for t in &mut self.tracks {
            t.regions.retain(|r| !ids.contains(&r.id));
        }
    }

    fn shift_regions_from(&mut self, ids: &[u64], from: u64, delta: i64) {
        for t in &mut self.tracks {
            for r in t.regions.iter_mut().filter(|r| ids.contains(&r.id) && r.start >= from) {
                r.start = (r.start as i64 + delta).max(0) as u64;
            }
        }
    }

    /// Modifica > Taglia/inserisci tempo > Taglia sezione tra localizzatori: il contenuto tra
    /// `a` e `b` va negli appunti e tutto quello che segue si sposta a sinistra.
    pub fn cut_section(&mut self, a: u64, b: u64, sel: &[u64], global: bool) -> SectionClip {
        if b <= a {
            return SectionClip::default();
        }
        let mut ids = self.targets(sel);
        self.split_targets_at(&mut ids, a);
        self.split_targets_at(&mut ids, b);
        let inside = self.regions_in(&ids, a, b);
        let inside_ids: Vec<u64> = inside.iter().map(|x| x.1.id).collect();
        self.remove_regions(&inside_ids);
        ids.retain(|i| !inside_ids.contains(i));
        self.shift_regions_from(&ids, b, -((b - a) as i64));
        if global {
            self.clear_globals(a, b);
            self.shift_globals(b, -((b - a) as i64));
        }
        SectionClip { len: b - a, parts: inside.into_iter().map(|(t, mut r)| (t, { r.start -= a; r })).collect() }
    }

    /// Copia sezione tra localizzatori: come Taglia sezione ma senza modificare il progetto.
    pub fn copy_section(&self, a: u64, b: u64, sel: &[u64]) -> SectionClip {
        let mut tmp = self.clone();
        let mut c = tmp.cut_section(a, b, sel, false);
        c.len = b.saturating_sub(a);
        c
    }

    /// Inserisci silenzio tra localizzatori: le regioni vengono divise in `a` e quello che segue
    /// si sposta a destra della durata del ciclo.
    pub fn insert_silence(&mut self, a: u64, b: u64, sel: &[u64], global: bool) {
        if b <= a {
            return;
        }
        let mut ids = self.targets(sel);
        self.split_targets_at(&mut ids, a);
        self.shift_regions_from(&ids, a, (b - a) as i64);
        if global {
            self.shift_globals(a, (b - a) as i64);
        }
    }

    /// Inserisci sezione al cursore: si apre uno spazio lungo quanto la sezione e la si incolla.
    /// Restituisce gli id delle regioni incollate.
    pub fn insert_section(&mut self, at: u64, clip: &SectionClip, sel: &[u64], global: bool) -> Vec<u64> {
        if clip.len == 0 {
            return Vec::new();
        }
        self.insert_silence(at, at + clip.len, sel, global);
        let mut out = Vec::new();
        for (tid, r) in &clip.parts {
            let id = self.alloc_id();
            let mut n = r.clone();
            n.id = id;
            n.start = at + r.start;
            if let Some(t) = self.track_mut(*tid) {
                t.regions.push(n);
                out.push(id);
            }
        }
        out
    }

    /// Ripeti sezione tra localizzatori: la copia del contenuto tra `a` e `b` va subito dopo `b`.
    pub fn repeat_section(&mut self, a: u64, b: u64, sel: &[u64], global: bool) -> Vec<u64> {
        let c = self.copy_section(a, b, sel);
        self.insert_section(b, &c, sel, global)
    }

    /// Regioni selezionate raggruppate per traccia, ordinate per inizio.
    fn by_track(&self, sel: &[u64]) -> Vec<Vec<u64>> {
        let mut out = Vec::new();
        for t in &self.tracks {
            let mut v: Vec<&Region> = t.regions.iter().filter(|r| sel.contains(&r.id)).collect();
            v.sort_by_key(|r| r.start);
            if !v.is_empty() {
                out.push(v.into_iter().map(|r| r.id).collect());
            }
        }
        out
    }

    /// Sposta > Ridistribuisci a sinistra: su ogni traccia la prima regione resta, le altre si
    /// accostano alla precedente.
    pub fn shuffle_left(&mut self, sel: &[u64]) {
        for g in self.by_track(sel) {
            let mut end = self.region_by_id(g[0]).map(|r| r.end()).unwrap_or(0);
            for id in &g[1..] {
                if let Some(r) = self.region_mut_by_id(*id) {
                    r.start = end;
                    end = r.end();
                }
            }
        }
    }

    /// Ridistribuisci a destra: l'ultima regione resta, le precedenti si accostano a quella dopo.
    pub fn shuffle_right(&mut self, sel: &[u64]) {
        for g in self.by_track(sel) {
            let mut start = self.region_by_id(*g.last().unwrap()).map(|r| r.start).unwrap_or(0);
            for id in g.iter().rev().skip(1) {
                if let Some(r) = self.region_mut_by_id(*id) {
                    r.start = start.saturating_sub(r.length);
                    start = r.start;
                }
            }
        }
    }

    /// Sposta > Scorri (Slip): il contenuto si sposta di `delta` dentro i bordi fermi della regione.
    pub fn slip(&mut self, sel: &[u64], delta: i64) {
        let rates: Vec<(u64, f64)> = sel.iter().filter_map(|id| {
            let r = self.region_by_id(*id)?;
            let c = r.audio.as_ref()?;
            let sr = self.audio_file(c.file)?.sample_rate as f64;
            let secs_per_tick = 60.0 / (self.bpm_at(r.start) * crate::PPQ as f64);
            Some((*id, sr * secs_per_tick / c.stretch.max(1e-6)))
        }).collect();
        for id in sel {
            let rate = rates.iter().find(|x| x.0 == *id).map(|x| x.1);
            let Some(r) = self.region_mut_by_id(*id) else { continue };
            match (r.audio.as_mut(), rate) {
                (Some(c), Some(fpt)) => {
                    let d = (delta as f64 * fpt).round() as i64;
                    // Il materiale del file deve bastare: altrimenti lo scorrimento si ferma al limite.
                    let new_off = (c.offset as i64 - d).max(0) as u64;
                    c.offset = new_off;
                }
                _ => {
                    let len = r.length as i64;
                    let mut keep = Vec::new();
                    let mut pre = Vec::new();
                    let all: Vec<(i64, Note)> = r.notes.iter().map(|n| (n.start as i64, *n)).chain(r.pre_notes.iter().map(|n| (-(n.start as i64), *n))).collect();
                    for (s, n) in all {
                        let ns = s + delta;
                        if ns < 0 {
                            pre.push(Note { start: (-ns) as u64, ..n });
                        } else if ns < len || n.start as i64 + delta < len * 4 {
                            keep.push(Note { start: ns as u64, ..n });
                        }
                    }
                    keep.sort_by_key(|n| (n.start, n.pitch));
                    r.notes = keep;
                    r.pre_notes = pre;
                }
            }
        }
    }

    /// Sposta > Ruota: come Scorri, ma ciò che esce da un lato rientra dall'altro. Per l'audio la
    /// regione diventa due regioni affiancate con il contenuto ruotato.
    pub fn rotate(&mut self, sel: &[u64], delta: i64) -> Vec<u64> {
        let mut made = Vec::new();
        for id in sel.to_vec() {
            let Some(r) = self.region_by_id(id).cloned() else { continue };
            let len = r.length as i64;
            if len <= 0 {
                continue;
            }
            let d = delta.rem_euclid(len);
            if d == 0 {
                continue;
            }
            if r.audio.is_none() {
                if let Some(g) = self.region_mut_by_id(id) {
                    for n in &mut g.notes {
                        n.start = ((n.start as i64 + d).rem_euclid(len)) as u64;
                    }
                    g.notes.sort_by_key(|n| (n.start, n.pitch));
                }
                continue;
            }
            // Audio: la coda [len-d, len) va all'inizio, il resto si sposta a destra di d.
            let cut = r.start + (len - d) as u64;
            if let Some(tail) = self.split_region(id, cut) {
                if let Some(t) = self.region_mut_by_id(tail) {
                    t.start = r.start;
                }
                if let Some(h) = self.region_mut_by_id(id) {
                    h.start = r.start + d as u64;
                }
                made.push(tail);
            }
        }
        made
    }

    /// Sposta le regioni in modo che la prima inizi a `pos` (le altre mantengono la distanza).
    pub fn move_regions_to(&mut self, sel: &[u64], pos: u64) {
        let Some(first) = sel.iter().filter_map(|i| self.region_by_id(*i)).map(|r| r.start).min() else { return };
        let d = pos as i64 - first as i64;
        for id in sel {
            if let Some(r) = self.region_mut_by_id(*id) {
                r.start = (r.start as i64 + d).max(0) as u64;
            }
        }
    }

    /// Sposta > Alla traccia selezionata (stesso tipo: audio su audio, MIDI su strumento).
    pub fn move_regions_to_track(&mut self, sel: &[u64], track: u64) -> usize {
        let Some(audio_dest) = self.track(track).map(|t| t.is_audio()) else { return 0 };
        let mut moved = Vec::new();
        for t in &mut self.tracks {
            if t.id == track {
                continue;
            }
            let (go, stay): (Vec<Region>, Vec<Region>) = t.regions.drain(..).partition(|r| sel.contains(&r.id) && r.audio.is_some() == audio_dest);
            t.regions = stay;
            moved.extend(go);
        }
        let n = moved.len();
        if let Some(t) = self.track_mut(track) {
            t.regions.extend(moved);
            t.regions.sort_by_key(|r| r.start);
        }
        n
    }

    /// Rifila > Fine regione alla regione successiva (Tie): la fine arriva all'inizio della regione
    /// che segue sulla stessa traccia.
    pub fn trim_end_to_next(&mut self, sel: &[u64]) {
        for t in &mut self.tracks {
            let starts: Vec<u64> = t.regions.iter().map(|r| r.start).collect();
            for r in t.regions.iter_mut().filter(|r| sel.contains(&r.id)) {
                if let Some(&next) = starts.iter().filter(|&&s| s > r.start).min() {
                    r.length = next - r.start;
                }
            }
        }
    }

    /// Rifila > Rimuovi sovrapposizioni: una regione che prosegue sotto la successiva si accorcia.
    pub fn remove_overlaps(&mut self, sel: &[u64]) {
        for t in &mut self.tracks {
            let starts: Vec<u64> = t.regions.iter().map(|r| r.start).collect();
            for r in t.regions.iter_mut().filter(|r| sel.contains(&r.id)) {
                if let Some(&next) = starts.iter().filter(|&&s| s > r.start).min() {
                    if r.end() > next {
                        r.length = next - r.start;
                    }
                }
            }
        }
    }

    /// Rifila > Riempi tra i localizzatori: le regioni tra i localizzatori si allungano fino alla
    /// regione successiva o al localizzatore destro.
    pub fn fill_within_locators(&mut self, a: u64, b: u64, sel: &[u64]) {
        let ids = self.targets(sel);
        for t in &mut self.tracks {
            let starts: Vec<u64> = t.regions.iter().map(|r| r.start).collect();
            for r in t.regions.iter_mut().filter(|r| ids.contains(&r.id) && r.start >= a && r.start < b) {
                let next = starts.iter().copied().filter(|&s| s > r.start).min().unwrap_or(b).min(b);
                if next > r.end() {
                    r.length = next - r.start;
                }
            }
        }
    }

    /// Dividi > Regioni ai localizzatori.
    pub fn split_by_locators(&mut self, a: u64, b: u64, sel: &[u64]) -> Vec<u64> {
        let mut ids = self.targets(sel);
        let n0 = ids.len();
        self.split_targets_at(&mut ids, a);
        self.split_targets_at(&mut ids, b);
        ids[n0..].to_vec()
    }

    /// Separa eventi MIDI > Per tono: ogni altezza va su una nuova traccia (stesso channel strip).
    /// Restituisce le tracce create.
    pub fn demix_by_pitch(&mut self, sel: &[u64]) -> Vec<u64> {
        let mut made = Vec::new();
        for id in sel.to_vec() {
            let Some(tid) = self.track_of_region(id) else { continue };
            let Some(r) = self.region_by_id(id).cloned().filter(|r| r.audio.is_none() && !r.notes.is_empty()) else { continue };
            let mut pitches: Vec<u8> = r.notes.iter().map(|n| n.pitch).collect();
            pitches.sort_unstable();
            pitches.dedup();
            if pitches.len() < 2 {
                continue;
            }
            let owner = self.channel_owner(tid);
            let at = self.tracks.iter().position(|t| t.id == tid).map(|i| i + 1).unwrap_or(self.tracks.len());
            for p in pitches.iter().rev() {
                let nt = self.add_track(crate::model::InstrumentKind::Synth);
                let mut t = self.tracks.pop().unwrap();
                if let Some(src) = self.track(owner).cloned() {
                    t.instrument = src.instrument.clone();
                    t.color = src.color;
                }
                t.channel_of = Some(owner);
                t.name = crate::model::note_label(*p);
                let rid = self.alloc_id();
                let mut nr = r.clone();
                nr.id = rid;
                nr.notes.retain(|n| n.pitch == *p);
                nr.name = format!("{} {}", r.name, t.name);
                t.regions = vec![nr];
                self.tracks.insert(at.min(self.tracks.len()), t);
                made.push(nt);
            }
            self.remove_regions(&[id]);
        }
        made
    }

    /// Unisci per tracce: su ogni traccia le regioni selezionate diventano una sola (MIDI).
    pub fn join_per_track(&mut self, sel: &[u64]) -> Vec<u64> {
        let mut out = Vec::new();
        for g in self.by_track(sel) {
            let regions: Vec<Region> = g.iter().filter_map(|i| self.region_by_id(*i).cloned()).filter(|r| r.audio.is_none()).collect();
            if regions.len() < 2 {
                continue;
            }
            let ids: Vec<u64> = regions.iter().map(|r| r.id).collect();
            let Some(tid) = self.track_of_region(ids[0]) else { continue };
            if let Some(j) = crate::model::glue_regions(regions) {
                self.remove_regions(&ids);
                out.push(j.id);
                if let Some(t) = self.track_mut(tid) {
                    t.regions.push(j);
                }
            }
        }
        out
    }

    /// Lunghezza > Cambia: moltiplica la durata (MIDI: note riscalate; audio: Flex Time).
    pub fn change_length(&mut self, sel: &[u64], factor: f64) {
        for id in sel {
            let start = self.region_by_id(*id).map(|r| r.start).unwrap_or(0);
            let mut new_len = None;
            if let Some(r) = self.region_mut_by_id(*id) {
                if let Some(c) = r.audio.as_mut() {
                    c.follow_tempo = None;
                    let s = c.stretch * factor;
                    c.set_stretch(s);
                } else {
                    for n in &mut r.notes {
                        n.start = (n.start as f64 * factor).round() as u64;
                        n.length = ((n.length as f64 * factor).round() as u64).max(1);
                    }
                    r.length = ((r.length as f64 * factor).round() as u64).max(1);
                }
            }
            if let Some(c) = self.region_by_id(*id).and_then(|r| r.audio.clone()) {
                new_len = self.clip_len_ticks(start, &c);
            }
            if let (Some(l), Some(r)) = (new_len, self.region_mut_by_id(*id)) {
                r.length = l;
            }
        }
    }

    /// Lunghezza > Raddoppia: la regione MIDI diventa lunga il doppio con il contenuto ripetuto.
    pub fn double_length(&mut self, sel: &[u64]) {
        for id in sel {
            if let Some(r) = self.region_mut_by_id(*id).filter(|r| r.audio.is_none()) {
                let len = r.length;
                let copy: Vec<Note> = r.notes.iter().filter(|n| n.start < len).map(|n| Note { start: n.start + len, ..*n }).collect();
                r.notes.extend(copy);
                r.length = len * 2;
            }
        }
    }

    /// Lunghezza > Dimezza: la regione si accorcia a metà (la parte destra si scarta).
    pub fn halve_length(&mut self, sel: &[u64]) {
        for id in sel {
            if let Some(r) = self.region_mut_by_id(*id) {
                let half = (r.length / 2).max(1);
                r.length = half;
                r.notes.retain(|n| n.start < half);
                if let Some(c) = r.audio.as_mut() {
                    c.frames = (c.frames / 2).max(1);
                }
            }
        }
    }

    /// Ripeti > Più volte: `copies` copie dopo il blocco selezionato, con la durata del blocco
    /// arrotondata a `grid` tick (0 = nessun arrotondamento). Con `aliases` le copie MIDI sono alias.
    pub fn repeat_regions(&mut self, sel: &[u64], copies: u32, grid: u64, aliases: bool) -> Vec<u64> {
        let regs: Vec<(u64, Region)> = sel.iter().filter_map(|i| Some((self.track_of_region(*i)?, self.region_by_id(*i)?.clone()))).collect();
        let Some(a) = regs.iter().map(|r| r.1.start).min() else { return Vec::new() };
        let b = regs.iter().map(|r| r.1.end()).max().unwrap_or(a);
        let mut span = b - a;
        if grid > 0 {
            span = span.div_ceil(grid) * grid;
        }
        let mut out = Vec::new();
        for k in 1..=copies as u64 {
            for (tid, r) in &regs {
                let id = self.alloc_id();
                let mut n = r.clone();
                n.id = id;
                n.start = r.start + k * span;
                if aliases && r.audio.is_none() {
                    n.p.alias_of = Some(r.p.alias_of.unwrap_or(r.id));
                    n.notes.clear();
                }
                if let Some(t) = self.track_mut(*tid) {
                    t.regions.push(n);
                    out.push(id);
                }
            }
        }
        out
    }

    /// Elimina e sposta: le regioni eliminate lasciano spazio che le successive della stessa
    /// traccia vanno a chiudere.
    pub fn delete_and_move(&mut self, sel: &[u64]) {
        for t in &mut self.tracks {
            let mut gone: Vec<(u64, u64)> = t.regions.iter().filter(|r| sel.contains(&r.id)).map(|r| (r.start, r.length)).collect();
            if gone.is_empty() {
                continue;
            }
            gone.sort();
            t.regions.retain(|r| !sel.contains(&r.id));
            for r in &mut t.regions {
                let shift: u64 = gone.iter().filter(|(s, _)| *s < r.start).map(|(_, l)| *l).sum();
                r.start = r.start.saturating_sub(shift);
            }
        }
    }

    /// Converti > Ripetizioni in loop: le copie identiche e consecutive di una regione diventano il
    /// loop della prima.
    pub fn repetitions_to_loops(&mut self, sel: &[u64]) -> usize {
        let mut merged = 0;
        for g in self.by_track(sel) {
            let mut i = 0;
            while i < g.len() {
                let Some(first) = self.region_by_id(g[i]).cloned() else { i += 1; continue };
                let same = |r: &Region| r.length == first.length && r.notes == first.notes && r.audio == first.audio && r.transpose == first.transpose;
                let mut j = i + 1;
                let mut end = first.end();
                let mut gone = Vec::new();
                while j < g.len() {
                    let Some(r) = self.region_by_id(g[j]).cloned() else { break };
                    if r.start != end || !same(&r) {
                        break;
                    }
                    end = r.end();
                    gone.push(r.id);
                    j += 1;
                }
                if !gone.is_empty() {
                    merged += gone.len();
                    self.remove_regions(&gone);
                    if let Some(r) = self.region_mut_by_id(first.id) {
                        r.looped = true;
                        r.loop_len = end - first.start;
                    }
                }
                i = j;
            }
        }
        merged
    }

    /// Crea un alias MIDI della regione `src` sulla traccia `track` al tick `at`.
    pub fn make_alias(&mut self, src: u64, track: u64, at: u64) -> Option<u64> {
        let r = self.region_by_id(src)?.clone();
        if r.audio.is_some() {
            return None;
        }
        let id = self.alloc_id();
        let mut a = Region::new(id, r.name.clone(), at, r.length, Vec::new());
        a.p.alias_of = Some(r.p.alias_of.unwrap_or(src));
        a.looped = r.looped;
        self.track_mut(track)?.regions.push(a);
        Some(id)
    }

    /// Alias > Converti in copia della regione: l'alias diventa una regione con le sue note.
    pub fn alias_to_copy(&mut self, sel: &[u64]) {
        for id in sel {
            let Some(src) = self.region_by_id(*id).and_then(|r| r.p.alias_of) else { continue };
            let notes = self.region_by_id(src).map(|r| r.notes.clone()).unwrap_or_default();
            if let Some(r) = self.region_mut_by_id(*id) {
                r.notes = notes;
                r.p.alias_of = None;
            }
        }
    }

    /// Alias orfani (l'originale non esiste più).
    pub fn orphan_aliases(&self) -> Vec<u64> {
        self.tracks.iter().flat_map(|t| t.regions.iter()).filter(|r| r.p.alias_of.is_some_and(|s| self.region_by_id(s).is_none())).map(|r| r.id).collect()
    }

    /// Alias di una regione.
    pub fn aliases_of(&self, src: u64) -> Vec<u64> {
        self.tracks.iter().flat_map(|t| t.regions.iter()).filter(|r| r.p.alias_of == Some(src)).map(|r| r.id).collect()
    }

    /// Prima di eliminare regioni originali: i loro alias diventano copie (Logic chiede; qui si
    /// conservano sempre le note).
    pub fn detach_aliases_of(&mut self, gone: &[u64]) {
        let aliases: Vec<u64> = self.tracks.iter().flat_map(|t| t.regions.iter()).filter(|r| r.p.alias_of.is_some_and(|s| gone.contains(&s))).map(|r| r.id).collect();
        self.alias_to_copy(&aliases);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{InstrumentKind, Marker, Note, PPQ};

    fn proj() -> (Project, u64, u64) {
        let mut p = Project::default();
        let t = p.add_track(InstrumentKind::Synth);
        let bar = p.ticks_per_bar();
        let id = p.alloc_id();
        let notes: Vec<Note> = (0..16).map(|k| Note { pitch: 60 + (k % 3) as u8, start: k * PPQ, length: PPQ / 2, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }).collect();
        p.track_mut(t).unwrap().regions.push(Region::new(id, "A", 0, bar * 4, notes));
        (p, t, id)
    }

    #[test]
    fn cut_and_insert_section() {
        let (mut p, t, _) = proj();
        let bar = p.ticks_per_bar();
        p.markers.push(Marker { id: 99, tick: bar * 3, name: "M".into(), length: 0, text: String::new(), color: None });
        let clip = p.cut_section(bar, bar * 2, &[], true);
        assert_eq!(clip.len, bar);
        assert_eq!(clip.parts.len(), 1);
        let rs: Vec<(u64, u64)> = p.track(t).unwrap().regions.iter().map(|r| (r.start, r.length)).collect();
        assert_eq!(rs, vec![(0, bar), (bar, bar * 2)]);
        assert_eq!(p.markers[0].tick, bar * 2, "il marker segue");
        // Reinserita al cursore: torna com'era.
        p.insert_section(bar, &clip, &[], true);
        let mut rs: Vec<(u64, u64)> = p.track(t).unwrap().regions.iter().map(|r| (r.start, r.length)).collect();
        rs.sort();
        assert_eq!(rs, vec![(0, bar), (bar, bar), (bar * 2, bar * 2)]);
        assert_eq!(p.markers[0].tick, bar * 3);
    }

    #[test]
    fn repeat_section_and_silence() {
        let (mut p, t, _) = proj();
        let bar = p.ticks_per_bar();
        p.repeat_section(0, bar, &[], false);
        let mut rs: Vec<u64> = p.track(t).unwrap().regions.iter().map(|r| r.start).collect();
        rs.sort();
        assert_eq!(rs, vec![0, bar, bar * 2]);
        let total: u64 = p.track(t).unwrap().regions.iter().map(|r| r.length).sum();
        assert_eq!(total, bar * 5);
        p.insert_silence(bar * 2, bar * 3, &[], false);
        assert!(p.track(t).unwrap().regions.iter().any(|r| r.start == bar * 3));
    }

    #[test]
    fn shuffle_slip_rotate() {
        let (mut p, t, a) = proj();
        let b = p.alloc_id();
        let bar = p.ticks_per_bar();
        p.track_mut(t).unwrap().regions.push(Region::new(b, "B", bar * 6, bar, vec![]));
        p.shuffle_left(&[a, b]);
        assert_eq!(p.region_by_id(b).unwrap().start, bar * 4);
        p.shuffle_right(&[a, b]);
        assert_eq!(p.region_by_id(a).unwrap().start, 0);
        p.rotate(&[a], PPQ as i64);
        let r = p.region_by_id(a).unwrap();
        assert_eq!(r.notes.first().unwrap().start, 0, "l'ultima nota rientra all'inizio");
        assert_eq!(r.notes.len(), 16);
        p.slip(&[a], PPQ as i64 / 2);
        assert_eq!(p.region_by_id(a).unwrap().notes[0].start, PPQ / 2);
    }

    #[test]
    fn trim_length_repeat_aliases() {
        let (mut p, t, a) = proj();
        let bar = p.ticks_per_bar();
        let b = p.alloc_id();
        p.track_mut(t).unwrap().regions.push(Region::new(b, "B", bar * 6, bar, vec![]));
        p.trim_end_to_next(&[a]);
        assert_eq!(p.region_by_id(a).unwrap().length, bar * 6);
        p.region_mut_by_id(a).unwrap().length = bar * 8;
        p.remove_overlaps(&[a]);
        assert_eq!(p.region_by_id(a).unwrap().length, bar * 6);
        p.region_mut_by_id(a).unwrap().length = bar;
        p.halve_length(&[a]);
        assert_eq!(p.region_by_id(a).unwrap().length, bar / 2);
        p.double_length(&[a]);
        assert_eq!(p.region_by_id(a).unwrap().length, bar);
        let copies = p.repeat_regions(&[a], 2, bar, true);
        assert_eq!(copies.len(), 2);
        assert_eq!(p.region_by_id(copies[1]).unwrap().start, bar * 2);
        assert_eq!(p.region_by_id(copies[0]).unwrap().p.alias_of, Some(a));
        assert_eq!(p.aliases_of(a).len(), 2);
        p.detach_aliases_of(&[a]);
        assert!(p.aliases_of(a).is_empty());
        assert_eq!(p.region_by_id(copies[0]).unwrap().notes.len(), p.region_by_id(a).unwrap().notes.len());
    }

    #[test]
    fn repetitions_and_delete_move() {
        let (mut p, t, a) = proj();
        let bar = p.ticks_per_bar();
        let copies = p.repeat_regions(&[a], 2, 0, false);
        assert_eq!(p.repetitions_to_loops(&[a, copies[0], copies[1]]), 2);
        let r = p.region_by_id(a).unwrap();
        assert!(r.looped && r.loop_len == bar * 12);
        let b = p.alloc_id();
        p.track_mut(t).unwrap().regions.push(Region::new(b, "B", bar * 20, bar, vec![]));
        p.region_mut_by_id(a).unwrap().looped = false;
        p.delete_and_move(&[a]);
        assert_eq!(p.region_by_id(b).unwrap().start, bar * 16);
    }

    #[test]
    fn demix_and_join() {
        let (mut p, t, a) = proj();
        let made = p.demix_by_pitch(&[a]);
        assert_eq!(made.len(), 3);
        assert!(p.region_by_id(a).is_none());
        assert!(made.iter().all(|m| p.track(*m).unwrap().channel_of == Some(t)));
        let regions: Vec<u64> = made.iter().map(|m| p.track(*m).unwrap().regions[0].id).collect();
        // Unisci per tracce: una regione per traccia resta com'è.
        assert!(p.join_per_track(&regions).is_empty());
    }

    #[test]
    fn marquee_fade_rules() {
        use crate::model::{AudioClip, FadeType, InstrumentKind, Region};
        let mut p = Project::default();
        let t = p.add_track(InstrumentKind::Audio);
        let mk = |p: &mut Project, s: u64, l: u64| {
            let id = p.alloc_id();
            let mut r = Region::new(id, "A", s, l, Vec::new());
            r.audio = Some(AudioClip { file: 1, offset: 0, frames: 48000, ..Default::default() });
            p.track_mut(t).unwrap().regions.push(r);
            id
        };
        let a = mk(&mut p, 0, 3840);
        let b = mk(&mut p, 3840, 3840);
        let c = mk(&mut p, 11520, 3840);
        // Giunzione a–b racchiusa: dissolvenza incrociata EqP sulla prima.
        let e = p.marquee_fades(3000, 4500, &[t]);
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].0, a);
        assert!(matches!(e[0].2, Some((_, FadeType::EqP))));
        // Fine di b seguita da uno spazio: dissolvenza in uscita da inizio riquadro alla fine.
        let e = p.marquee_fades(6720, 9000, &[t]);
        assert_eq!(e[0].0, b);
        let (ms, ty) = e[0].2.unwrap();
        assert_eq!(ty, FadeType::Out);
        assert!((ms - 500.0).abs() < 1.0, "{ms}");
        // Inizio di c dopo uno spazio: dissolvenza in entrata fino alla fine del riquadro.
        let e = p.marquee_fades(10000, 12480, &[t]);
        assert_eq!(e[0].0, c);
        assert!((e[0].1.unwrap() - 500.0).abs() < 1.0);
    }
}
