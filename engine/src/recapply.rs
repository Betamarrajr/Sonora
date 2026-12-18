//! Cosa succede a fine registrazione, secondo Impostazioni > Registrazione di Logic Pro:
//! registrazioni MIDI e audio sovrapposte (ciclo attivo e non attivo) e modo Sostituisci.
//!
//! Le funzioni ricevono le note o i clip registrati in tick assoluti e modificano il progetto.

use crate::lang::tx;
use crate::model::{AudioClip, Note, Project, Region, Take, TakePart, TrackAlternative};
use crate::recording::{AudioCycleOff, AudioCycleOn, MidiCycleOff, MidiCycleOn, RecordingPrefs};

/// Passaggio audio registrato: inizio (tick assoluto), durata (tick) e clip.
#[derive(Clone, Debug)]
pub struct AudioPass {
    pub start: u64,
    pub length: u64,
    pub clip: AudioClip,
}

/// Contesto della registrazione MIDI di una traccia.
pub struct MidiRec<'a> {
    pub track: u64,
    pub name: String,
    /// Regione risultante (battute intere che contengono la registrazione).
    pub span: (u64, u64),
    /// Passaggi del ciclo con note assolute (uno solo senza ciclo).
    pub passes: Vec<Vec<Note>>,
    pub cycle: bool,
    pub prefs: &'a RecordingPrefs,
    pub replace: bool,
    /// Regioni selezionate (Sovrapponi/unisci regioni selezionate).
    pub selected: &'a [u64],
    /// Cancella automaticamente i duplicati (Impostazioni progetto > Registrazione).
    pub erase_duplicates: bool,
}

fn overlapping(p: &Project, track: u64, a: u64, b: u64, audio: bool) -> Vec<u64> {
    let Some(t) = p.track(track) else { return Vec::new() };
    let mut v: Vec<&Region> = t.regions.iter().filter(|r| r.start < b && r.end() > a && (r.audio.is_some() || r.takes.iter().any(|k| k.is_audio())) == audio).collect();
    v.sort_by_key(|r| r.start);
    v.into_iter().map(|r| r.id).collect()
}

/// Toglie il tratto [a, b) dalle regioni della traccia (taglia e rimuove la parte centrale).
pub fn erase_range(p: &mut Project, track: u64, a: u64, b: u64, audio: bool) {
    if b <= a {
        return;
    }
    for id in overlapping(p, track, a, b, audio) {
        let Some((s, e)) = p.track(track).and_then(|t| t.regions.iter().find(|r| r.id == id)).map(|r| (r.start, r.end())) else { continue };
        let mut mid = id;
        if s < a {
            match p.split_region(id, a) {
                Some(r) => mid = r,
                None => continue,
            }
        }
        if e > b {
            p.split_region(mid, b);
        }
        if let Some(t) = p.track_mut(track) {
            t.regions.retain(|r| r.id != mid);
        }
    }
}

/// Cancella le note che iniziano in [a, b) nelle regioni MIDI della traccia.
pub fn erase_content(p: &mut Project, track: u64, a: u64, b: u64) {
    let ids = overlapping(p, track, a, b, false);
    if let Some(t) = p.track_mut(track) {
        for r in t.regions.iter_mut().filter(|r| ids.contains(&r.id)) {
            let s = r.start;
            r.notes.retain(|n| s + n.start < a || s + n.start >= b);
            r.store_active_take();
        }
    }
}

/// Unisce note assolute nella regione `rid`, allargandola se serve. Con `erase_dups` le note
/// esistenti con la stessa altezza entro 100 tick dalla nuova vengono eliminate.
pub fn merge_notes(p: &mut Project, rid: u64, notes: &[Note], erase_dups: bool) {
    let Some(r) = p.tracks.iter_mut().flat_map(|t| t.regions.iter_mut()).find(|r| r.id == rid) else { return };
    let (ns, ne) = notes.iter().fold((u64::MAX, 0u64), |(a, b), n| (a.min(n.start), b.max(n.start + n.length)));
    if ns == u64::MAX {
        return;
    }
    if ns < r.start {
        let d = r.start - ns;
        for n in &mut r.notes {
            n.start += d;
        }
        r.start = ns;
        r.length += d;
    }
    if ne > r.end() {
        r.length = ne - r.start;
    }
    for n in notes {
        let rel = n.start - r.start;
        if erase_dups {
            r.notes.retain(|m| m.pitch != n.pitch || m.start.abs_diff(rel) > 100);
        }
        r.notes.push(Note { start: rel, ..*n });
    }
    r.notes.sort_by_key(|n| (n.start, n.pitch));
    r.store_active_take();
}

fn rel_notes(notes: &[Note], start: u64) -> Vec<Note> {
    let mut v: Vec<Note> = notes.iter().map(|n| Note { start: n.start.saturating_sub(start), ..*n }).collect();
    v.sort_by_key(|n| (n.start, n.pitch));
    v
}

fn push_region(p: &mut Project, track: u64, r: Region) -> u64 {
    let id = r.id;
    if let Some(t) = p.track_mut(track) {
        t.regions.push(r);
    }
    id
}

/// Nuova traccia (stesso channel strip) subito sotto `track` con la regione `r`.
fn track_below(p: &mut Project, track: u64, r: Region, suffix: usize) -> u64 {
    let Some(ti) = p.tracks.iter().position(|t| t.id == track) else { return push_region(p, track, r) };
    let id = p.alloc_id();
    let src = p.tracks[ti].clone();
    let mut t = src.clone();
    t.id = id;
    t.name = format!("{} {}", src.name, suffix);
    t.regions = vec![r];
    t.alternatives.clear();
    t.alt_active = 0;
    t.automation.clear();
    t.rec_armed = false;
    if let crate::model::Instrument::Audio(a) = &mut t.instrument {
        a.armed = false;
        a.monitor = false;
    }
    t.channel_of = Some(src.channel_of.unwrap_or(src.id));
    // Dopo eventuali tracce già create per i passaggi precedenti.
    let mut pos = ti + 1;
    while pos < p.tracks.len() && p.tracks[pos].channel_of == t.channel_of && p.tracks[pos].name.starts_with(&src.name) {
        pos += 1;
    }
    p.tracks.insert(pos, t);
    id
}

/// Nuova alternativa della traccia: le regioni attuali (tranne quelle indicate) più `r`.
fn new_alternative(p: &mut Project, track: u64, r: Region) {
    let mut next = p.next_id;
    let Some(t) = p.track_mut(track) else { return };
    if t.alternatives.is_empty() {
        t.alternatives.push(TrackAlternative { name: "A".into(), regions: Vec::new() });
        t.alt_active = 0;
    }
    let a = t.alt_active.min(t.alternatives.len() - 1);
    t.alternatives[a].regions = t.regions.clone();
    let mut regions: Vec<Region> = t
        .regions
        .iter()
        .map(|g| {
            let mut g = g.clone();
            g.id = next;
            next += 1;
            g
        })
        .collect();
    regions.push(r);
    let name = ((b'A' + (t.alternatives.len() % 26) as u8) as char).to_string();
    t.alternatives.push(TrackAlternative { name, regions: regions.clone() });
    t.alt_active = t.alternatives.len() - 1;
    t.regions = regions;
    p.next_id = next.max(p.next_id);
}

/// Applica una registrazione MIDI. Restituisce le regioni create o modificate.
pub fn apply_midi(p: &mut Project, rec: MidiRec) -> Vec<u64> {
    let passes: Vec<Vec<Note>> = rec.passes.into_iter().filter(|v| !v.is_empty()).collect();
    if passes.is_empty() {
        return Vec::new();
    }
    let (s, e) = rec.span;
    let len = e.saturating_sub(s).max(1);
    let all: Vec<Note> = passes.iter().flatten().copied().collect();
    let last = passes.last().cloned().unwrap_or_default();
    let ev_span = |v: &[Note]| v.iter().fold((u64::MAX, 0u64), |(a, b), n| (a.min(n.start), b.max(n.start + n.length)));
    let new_region = |p: &mut Project, notes: &[Note], name: &str| -> Region {
        let id = p.alloc_id();
        Region::new(id, name.to_string(), s, len, rel_notes(notes, s))
    };

    // Sostituisci.
    if rec.replace {
        let mode = rec.prefs.replace;
        let (a, b) = if mode.punch() { ev_span(&last) } else { (s, e) };
        if mode.content() {
            erase_content(p, rec.track, a, b);
            if let Some(&first) = overlapping(p, rec.track, s, e, false).first() {
                merge_notes(p, first, &last, rec.erase_duplicates);
                return vec![first];
            }
        } else {
            erase_range(p, rec.track, a, b, false);
        }
        let r = new_region(p, &last, &rec.name);
        return vec![push_region(p, rec.track, r)];
    }

    let existing = overlapping(p, rec.track, s, e, false);
    if rec.cycle {
        match rec.prefs.midi_cycle_on {
            MidiCycleOn::TakeFolder => {
                if passes.len() == 1 && existing.is_empty() {
                    let r = new_region(p, &last, &rec.name);
                    return vec![push_region(p, rec.track, r)];
                }
                let target = match existing.first() {
                    Some(&id) => id,
                    None => {
                        let mut r = new_region(p, &passes[0], &rec.name);
                        r.name = tx("Cartella take", "Take Folder").into();
                        r.takes.push(Take::midi(tx("Take 1", "Take 1"), 0, len, rel_notes(&passes[0], s)));
                        r.sync_folder();
                        push_region(p, rec.track, r)
                    }
                };
                let skip = usize::from(existing.is_empty());
                for (k, pass) in passes.iter().enumerate().skip(skip) {
                    let n = p.tracks.iter().flat_map(|t| t.regions.iter()).find(|r| r.id == target).map(|r| r.takes.len().max(1)).unwrap_or(1);
                    let name = crate::tf!("Take {}", "Take {}", n + 1);
                    let _ = k;
                    p.add_take_over(target, name, s, TakePart { start: 0, length: len, notes: rel_notes(pass, s), audio: None });
                }
                if let Some(r) = p.tracks.iter_mut().flat_map(|t| t.regions.iter_mut()).find(|r| r.id == target) {
                    r.name = tx("Cartella take", "Take Folder").into();
                }
                vec![target]
            }
            MidiCycleOn::Merge => {
                if let Some(&first) = existing.first() {
                    merge_notes(p, first, &all, rec.erase_duplicates);
                    return vec![first];
                }
                let r = new_region(p, &all, &rec.name);
                vec![push_region(p, rec.track, r)]
            }
            MidiCycleOn::MergeCurrentOnly => {
                let r = new_region(p, &all, &rec.name);
                vec![push_region(p, rec.track, r)]
            }
            MidiCycleOn::CreateTracks | MidiCycleOn::CreateTracksMute => {
                let mute = rec.prefs.midi_cycle_on == MidiCycleOn::CreateTracksMute;
                let n = passes.len();
                let mut out = Vec::new();
                for (k, pass) in passes.iter().enumerate() {
                    let mut r = new_region(p, pass, &rec.name);
                    r.muted = mute && k + 1 < n;
                    out.push(if k == 0 { push_region(p, rec.track, r) } else {
                        let id = r.id;
                        track_below(p, rec.track, r, k + 1);
                        id
                    });
                }
                out
            }
            MidiCycleOn::CreateAlternatives => {
                let mut out = Vec::new();
                for pass in &passes {
                    let r = new_region(p, pass, &rec.name);
                    out.push(r.id);
                    new_alternative(p, rec.track, r);
                }
                out
            }
        }
    } else {
        let r = new_region(p, &last, &rec.name);
        if existing.is_empty() {
            return vec![push_region(p, rec.track, r)];
        }
        match rec.prefs.midi_cycle_off {
            MidiCycleOff::TakeFolder => {
                let target = existing[0];
                let n = p.tracks.iter().flat_map(|t| t.regions.iter()).find(|g| g.id == target).map(|g| g.takes.len().max(1)).unwrap_or(1);
                p.add_take_over(target, crate::tf!("Take {}", "Take {}", n + 1), s, TakePart { start: 0, length: len, notes: r.notes.clone(), audio: None });
                if let Some(g) = p.tracks.iter_mut().flat_map(|t| t.regions.iter_mut()).find(|g| g.id == target) {
                    g.name = tx("Cartella take", "Take Folder").into();
                }
                vec![target]
            }
            MidiCycleOff::Merge => {
                merge_notes(p, existing[0], &last, rec.erase_duplicates);
                vec![existing[0]]
            }
            MidiCycleOff::Overlap => vec![push_region(p, rec.track, r)],
            MidiCycleOff::OverlapMergeSelected => {
                let sel: Vec<u64> = existing.iter().copied().filter(|id| rec.selected.contains(id)).collect();
                match sel.first() {
                    Some(&first) => {
                        // Le regioni selezionate sovrapposte diventano una sola con la registrazione.
                        let mut notes = last.clone();
                        for &id in &sel[1..] {
                            if let Some(g) = p.tracks.iter().flat_map(|t| t.regions.iter()).find(|g| g.id == id) {
                                notes.extend(g.notes.iter().map(|n| Note { start: n.start + g.start, ..*n }));
                            }
                            if let Some(t) = p.track_mut(rec.track) {
                                t.regions.retain(|g| g.id != id);
                            }
                        }
                        merge_notes(p, first, &notes, rec.erase_duplicates);
                        vec![first]
                    }
                    None => vec![push_region(p, rec.track, r)],
                }
            }
            MidiCycleOff::CreateTrack => {
                let id = r.id;
                track_below(p, rec.track, r, 2);
                vec![id]
            }
            MidiCycleOff::CreateAlternative => {
                let id = r.id;
                new_alternative(p, rec.track, r);
                vec![id]
            }
        }
    }
}

/// Contesto della registrazione audio di una traccia.
pub struct AudioRec<'a> {
    pub track: u64,
    pub name: String,
    pub passes: Vec<AudioPass>,
    /// Ciclo attivo: locatori.
    pub cycle: Option<(u64, u64)>,
    pub prefs: &'a RecordingPrefs,
    pub replace: bool,
    pub colorize: bool,
}

/// Applica una registrazione audio. Restituisce le regioni create o modificate.
pub fn apply_audio(p: &mut Project, rec: AudioRec) -> Vec<u64> {
    let passes = rec.passes;
    if passes.is_empty() {
        return Vec::new();
    }
    let region_of = |p: &mut Project, ps: &AudioPass, name: &str| -> Region {
        let id = p.alloc_id();
        let mut r = Region::new(id, name.to_string(), ps.start, ps.length, Vec::new());
        r.audio = Some(ps.clip.clone());
        r
    };
    let (s, e) = (passes.iter().map(|x| x.start).min().unwrap_or(0), passes.iter().map(|x| x.start + x.length).max().unwrap_or(0));
    if rec.replace {
        // Le regioni nel tratto registrato vengono cancellate, anche se non si è suonato nulla.
        erase_range(p, rec.track, s, e, true);
        let last = passes.last().unwrap().clone();
        let r = region_of(p, &last, &rec.name);
        return vec![push_region(p, rec.track, r)];
    }
    let existing = overlapping(p, rec.track, s, e, true);
    let multi = rec.cycle.is_some() && passes.len() > 1;
    let folder = |p: &mut Project, target: Option<u64>| -> u64 {
        // Cartella take: la regione esistente (se c'è) e un passaggio per take.
        let (fs, fe) = match rec.cycle {
            Some((a, b)) => (a.min(s), b.max(e)),
            None => (s, e),
        };
        let target = match target {
            Some(t) => t,
            None => {
                let id = p.alloc_id();
                let mut r = Region::new(id, format!("{}: {}", rec.name, tx("Cartella take", "Take Folder")), fs, fe - fs, Vec::new());
                let first = &passes[0];
                r.takes.push(Take::audio(tx("Take 1", "Take 1"), first.start - fs, first.length, first.clip.clone()));
                r.sync_folder();
                push_region(p, rec.track, r)
            }
        };
        let skip = usize::from(!existing.contains(&target));
        for ps in passes.iter().skip(skip) {
            let n = p.tracks.iter().flat_map(|t| t.regions.iter()).find(|g| g.id == target).map(|g| g.takes.len().max(1)).unwrap_or(1);
            p.add_take_over(target, crate::tf!("Take {}", "Take {}", n + 1), ps.start, TakePart { start: 0, length: ps.length, notes: Vec::new(), audio: Some(ps.clip.clone()) });
        }
        if let Some(g) = p.tracks.iter_mut().flat_map(|t| t.regions.iter_mut()).find(|g| g.id == target) {
            if !g.name.contains(tx("Cartella take", "Take Folder")) {
                g.name = format!("{}: {}", rec.name, tx("Cartella take", "Take Folder"));
            }
        }
        if rec.colorize {
            p.colorize_takes(target);
        }
        target
    };
    if multi {
        match rec.prefs.audio_cycle_on {
            AudioCycleOn::TakeFolder => vec![folder(p, existing.first().copied())],
            AudioCycleOn::CreateTracksMute => {
                let mut out = Vec::new();
                for (k, ps) in passes.iter().enumerate() {
                    let mut r = region_of(p, ps, &rec.name);
                    if k == 0 {
                        out.push(push_region(p, rec.track, r));
                    } else {
                        r.muted = true;
                        out.push(r.id);
                        track_below(p, rec.track, r, k + 1);
                    }
                }
                out
            }
            AudioCycleOn::CreateAlternatives => {
                let mut out = Vec::new();
                for ps in &passes {
                    let r = region_of(p, ps, &rec.name);
                    out.push(r.id);
                    new_alternative(p, rec.track, r);
                }
                out
            }
        }
    } else {
        let last = passes.last().unwrap().clone();
        if existing.is_empty() {
            let r = region_of(p, &last, &rec.name);
            return vec![push_region(p, rec.track, r)];
        }
        match rec.prefs.audio_cycle_off {
            AudioCycleOff::TakeFolder => vec![folder(p, Some(existing[0]))],
            AudioCycleOff::CreateTrack => {
                let r = region_of(p, &last, &rec.name);
                let id = r.id;
                track_below(p, rec.track, r, 2);
                vec![id]
            }
            AudioCycleOff::CreateAlternative => {
                let r = region_of(p, &last, &rec.name);
                let id = r.id;
                new_alternative(p, rec.track, r);
                vec![id]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{InstrumentKind, PPQ};
    use crate::recording::ReplaceMode;

    fn note(start: u64, pitch: u8) -> Note {
        Note { pitch, start, length: PPQ / 2, velocity: 100, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 }
    }

    fn setup() -> (Project, u64, u64) {
        let mut p = Project::default();
        let t = p.add_track(InstrumentKind::Synth);
        let id = p.alloc_id();
        let bar = p.ticks_per_bar();
        p.track_mut(t).unwrap().regions.push(Region::new(id, "old", 0, bar * 2, vec![note(0, 60), note(bar, 62)]));
        (p, t, id)
    }

    fn rec<'a>(t: u64, bar: u64, passes: Vec<Vec<Note>>, cycle: bool, prefs: &'a RecordingPrefs, replace: bool) -> MidiRec<'a> {
        MidiRec { track: t, name: "Rec".into(), span: (0, bar * 2), passes, cycle, prefs, replace, selected: &[], erase_duplicates: false }
    }

    #[test]
    fn midi_cycle_off_modes() {
        let bar = PPQ * 4;
        // Il default ora è «Unisci» (dump AX): la cartella take va chiesta esplicitamente.
        let prefs = RecordingPrefs { midi_cycle_off: MidiCycleOff::TakeFolder, ..Default::default() };
        assert_eq!(RecordingPrefs::default().midi_cycle_off, MidiCycleOff::Merge);
        let (mut p, t, old) = setup();
        let made = apply_midi(&mut p, rec(t, bar, vec![vec![note(PPQ, 64)]], false, &prefs, false));
        assert_eq!(made, vec![old]);
        let r = &p.track(t).unwrap().regions[0];
        assert_eq!(r.takes.len(), 2, "cartella take con la regione esistente");
        assert_eq!(r.active_take, 1);
        assert_eq!(r.notes, vec![Note { start: PPQ, ..note(0, 64) }]);

        let merge = RecordingPrefs { midi_cycle_off: MidiCycleOff::Merge, ..Default::default() };
        let (mut p, t, old) = setup();
        apply_midi(&mut p, rec(t, bar, vec![vec![note(PPQ, 64)]], false, &merge, false));
        let r = p.track(t).unwrap().regions.iter().find(|r| r.id == old).unwrap();
        assert_eq!(r.notes.len(), 3);

        let overlap = RecordingPrefs { midi_cycle_off: MidiCycleOff::Overlap, ..Default::default() };
        let (mut p, t, _) = setup();
        apply_midi(&mut p, rec(t, bar, vec![vec![note(PPQ, 64)]], false, &overlap, false));
        assert_eq!(p.track(t).unwrap().regions.len(), 2);

        let newtrack = RecordingPrefs { midi_cycle_off: MidiCycleOff::CreateTrack, ..Default::default() };
        let (mut p, t, _) = setup();
        apply_midi(&mut p, rec(t, bar, vec![vec![note(PPQ, 64)]], false, &newtrack, false));
        assert_eq!(p.tracks.len(), 2);
        assert_eq!(p.tracks[1].channel_of, Some(t));
    }

    #[test]
    fn midi_cycle_on_modes() {
        let bar = PPQ * 4;
        let passes = vec![vec![note(0, 60)], vec![note(PPQ, 62)], vec![note(PPQ * 2, 64)]];
        let mut p = Project::default();
        let t = p.add_track(InstrumentKind::Synth);
        let prefs = RecordingPrefs { midi_cycle_on: MidiCycleOn::TakeFolder, ..Default::default() };
        assert_eq!(RecordingPrefs::default().midi_cycle_on, MidiCycleOn::Merge);
        apply_midi(&mut p, rec(t, bar, passes.clone(), true, &prefs, false));
        let r = &p.track(t).unwrap().regions[0];
        assert_eq!(r.takes.len(), 3);
        assert_eq!(r.notes[0].pitch, 64);

        let mut p = Project::default();
        let t = p.add_track(InstrumentKind::Synth);
        let ct = RecordingPrefs { midi_cycle_on: MidiCycleOn::CreateTracksMute, ..Default::default() };
        apply_midi(&mut p, rec(t, bar, passes.clone(), true, &ct, false));
        assert_eq!(p.tracks.len(), 3);
        assert!(p.tracks[0].regions[0].muted && p.tracks[1].regions[0].muted && !p.tracks[2].regions[0].muted);

        let mut p = Project::default();
        let t = p.add_track(InstrumentKind::Synth);
        let alt = RecordingPrefs { midi_cycle_on: MidiCycleOn::CreateAlternatives, ..Default::default() };
        apply_midi(&mut p, rec(t, bar, passes, true, &alt, false));
        assert_eq!(p.track(t).unwrap().alternatives.len(), 4);
    }

    #[test]
    fn replace_modes() {
        let bar = PPQ * 4;
        // Cancella regione: la registrazione nella prima battuta toglie quella parte della vecchia regione.
        let prefs = RecordingPrefs::default();
        let (mut p, t, _) = setup();
        let mut r = rec(t, bar, vec![vec![note(PPQ, 64)]], false, &prefs, true);
        r.span = (0, bar);
        apply_midi(&mut p, r);
        let regs = &p.track(t).unwrap().regions;
        assert_eq!(regs.len(), 2);
        assert!(regs.iter().any(|g| g.start == bar && g.notes.len() == 1 && g.notes[0].pitch == 62));
        // Cancella contenuto: le note nel tratto spariscono, la nuova entra nella regione esistente.
        let content = RecordingPrefs { replace: ReplaceMode::ContentErase, ..Default::default() };
        let (mut p, t, old) = setup();
        let mut r = rec(t, bar, vec![vec![note(PPQ, 64)]], false, &content, true);
        r.span = (0, bar);
        apply_midi(&mut p, r);
        let g = p.track(t).unwrap().regions.iter().find(|g| g.id == old).unwrap();
        assert_eq!(g.notes.iter().map(|n| n.pitch).collect::<Vec<_>>(), vec![64, 62]);
    }

    #[test]
    fn audio_take_folder_over_existing() {
        let mut p = Project::default();
        let t = p.add_track(InstrumentKind::Audio);
        let clip = |off| AudioClip { file: 1, offset: off, frames: 48000, ..Default::default() };
        let id = p.alloc_id();
        let mut old = Region::new(id, "old", PPQ, PPQ * 2, vec![]);
        old.audio = Some(clip(0));
        p.track_mut(t).unwrap().regions.push(old);
        let prefs = RecordingPrefs::default();
        let made = apply_audio(&mut p, AudioRec { track: t, name: "Audio".into(), passes: vec![AudioPass { start: 0, length: PPQ * 2, clip: clip(1000) }], cycle: None, prefs: &prefs, replace: false, colorize: true });
        assert_eq!(made, vec![id]);
        let r = &p.track(t).unwrap().regions[0];
        assert_eq!((r.start, r.length), (0, PPQ * 3));
        assert_eq!(r.takes.len(), 2);
        assert_eq!(r.takes[0].parts[0].start, PPQ);
        assert_eq!(r.takes[1].parts[0].start, 0);
        assert!(r.takes.iter().all(|k| k.color.is_some()));
        // Sostituisci: la regione esistente nel tratto viene tolta.
        let mut p2 = Project::default();
        let t2 = p2.add_track(InstrumentKind::Audio);
        p2.audio_files.push(crate::model::AudioFileRef { id: 1, path: "a.wav".into(), name: "a".into(), sample_rate: 48000, channels: 1, frames: 480000 });
        let id2 = p2.alloc_id();
        let mut old = Region::new(id2, "old", 0, PPQ * 4, vec![]);
        old.audio = Some(clip(0));
        p2.track_mut(t2).unwrap().regions.push(old);
        apply_audio(&mut p2, AudioRec { track: t2, name: "A".into(), passes: vec![AudioPass { start: PPQ, length: PPQ, clip: clip(5) }], cycle: None, prefs: &prefs, replace: true, colorize: false });
        let regs = &p2.track(t2).unwrap().regions;
        assert_eq!(regs.len(), 3);
    }
}
