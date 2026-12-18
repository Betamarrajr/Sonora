//! File MIDI standard (SMF): esportazione (formato 0 e 1) e importazione delle note.

use crate::model::{Note, PPQ, Project, Region};

fn vlq(mut v: u32, out: &mut Vec<u8>) {
    let mut buf = [0u8; 5];
    let mut n = 0;
    loop {
        buf[n] = (v & 0x7f) as u8;
        n += 1;
        v >>= 7;
        if v == 0 {
            break;
        }
    }
    for i in (0..n).rev() {
        out.push(buf[i] | if i > 0 { 0x80 } else { 0 });
    }
}

fn chunk(id: &[u8; 4], data: &[u8], out: &mut Vec<u8>) {
    out.extend_from_slice(id);
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(data);
}

/// Una traccia da esportare: nome, canale (0–15) e note in tick assoluti.
pub struct SmfTrack {
    pub name: String,
    pub channel: u8,
    pub notes: Vec<Note>,
}

fn track_bytes(name: &str, events: &mut Vec<(u64, u8, Vec<u8>)>) -> Vec<u8> {
    let mut d = Vec::new();
    if !name.is_empty() {
        d.push(0);
        d.extend_from_slice(&[0xff, 0x03]);
        vlq(name.len() as u32, &mut d);
        d.extend_from_slice(name.as_bytes());
    }
    events.sort_by_key(|e| (e.0, e.1));
    let mut last = 0u64;
    for (t, _, bytes) in events.iter() {
        vlq((t - last) as u32, &mut d);
        d.extend_from_slice(bytes);
        last = *t;
    }
    d.extend_from_slice(&[0, 0xff, 0x2f, 0]);
    d
}

fn note_events(t: &SmfTrack) -> Vec<(u64, u8, Vec<u8>)> {
    let mut ev = Vec::new();
    for n in &t.notes {
        ev.push((n.start, 1, vec![0x90 | (t.channel & 15), n.pitch & 127, n.velocity.clamp(1, 127)]));
        ev.push((n.start + n.length.max(1), 0, vec![0x80 | (t.channel & 15), n.pitch & 127, 64]));
    }
    ev
}

/// Tempo, metrica e marker del progetto (traccia del tempo).
fn conductor(p: &Project) -> Vec<(u64, u8, Vec<u8>)> {
    let mut ev = Vec::new();
    let tempo = |tick: u64, bpm: f64, ev: &mut Vec<(u64, u8, Vec<u8>)>| {
        let us = (60_000_000.0 / bpm.max(1.0)).round() as u32;
        ev.push((tick, 0, vec![0xff, 0x51, 3, (us >> 16) as u8, (us >> 8) as u8, us as u8]));
    };
    tempo(0, p.bpm, &mut ev);
    for c in &p.tempo_changes {
        tempo(c.tick, c.bpm, &mut ev);
    }
    let sig = |tick: u64, beats: u32, unit: u32, ev: &mut Vec<(u64, u8, Vec<u8>)>| {
        ev.push((tick, 0, vec![0xff, 0x58, 4, beats as u8, (unit.max(1) as f32).log2() as u8, 24, 8]));
    };
    sig(0, p.beats_per_bar, p.beat_unit, &mut ev);
    for s in &p.signature_changes {
        sig(s.tick, s.beats, s.unit, &mut ev);
    }
    for m in &p.markers {
        let mut b = vec![0xff, 0x06];
        vlq(m.name.len() as u32, &mut b);
        b.extend_from_slice(m.name.as_bytes());
        ev.push((m.tick, 0, b));
    }
    ev
}

/// File MIDI: formato 1 (traccia del tempo + una per traccia) o formato 0 (tutto in una).
pub fn write(p: &Project, tracks: &[SmfTrack], format0: bool) -> Vec<u8> {
    let mut out = Vec::new();
    let ntr = if format0 { 1 } else { tracks.len() + 1 };
    let mut hdr = Vec::new();
    hdr.extend_from_slice(&(if format0 { 0u16 } else { 1 }).to_be_bytes());
    hdr.extend_from_slice(&(ntr as u16).to_be_bytes());
    hdr.extend_from_slice(&(PPQ as u16).to_be_bytes());
    chunk(b"MThd", &hdr, &mut out);
    if format0 {
        let mut ev = conductor(p);
        for t in tracks {
            ev.extend(note_events(t));
        }
        let name = tracks.first().map(|t| t.name.clone()).unwrap_or_default();
        chunk(b"MTrk", &track_bytes(&name, &mut ev), &mut out);
    } else {
        chunk(b"MTrk", &track_bytes(&p.name, &mut conductor(p)), &mut out);
        for t in tracks {
            chunk(b"MTrk", &track_bytes(&t.name, &mut note_events(t)), &mut out);
        }
    }
    out
}

/// Contenuto letto da un file MIDI.
pub struct SmfImport {
    pub tempo: Option<f64>,
    /// (nome, canale, regione con le note).
    pub tracks: Vec<(String, u8, Vec<Note>)>,
}

/// Legge un file MIDI (formati 0 e 1): note per traccia e canale, tempo iniziale.
pub fn read(bytes: &[u8]) -> Result<SmfImport, String> {
    let mut i = 0usize;
    let rd32 = |b: &[u8], i: usize| -> Option<u32> { Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?)) };
    if bytes.get(0..4) != Some(b"MThd") {
        return Err("not a MIDI file".into());
    }
    let hl = rd32(bytes, 4).ok_or("bad header")? as usize;
    let division = u16::from_be_bytes([bytes[12], bytes[13]]) as u64;
    if division == 0 || division & 0x8000 != 0 {
        return Err("SMPTE time division not supported".into());
    }
    let scale = |t: u64| t * PPQ / division;
    i += 8 + hl;
    let mut out = SmfImport { tempo: None, tracks: Vec::new() };
    while i + 8 <= bytes.len() {
        let id = &bytes[i..i + 4];
        let len = rd32(bytes, i + 4).ok_or("bad chunk")? as usize;
        let data = bytes.get(i + 8..i + 8 + len).ok_or("truncated file")?;
        i += 8 + len;
        if id != b"MTrk" {
            continue;
        }
        let mut k = 0usize;
        let mut t = 0u64;
        let mut status = 0u8;
        let mut name = String::new();
        let mut open: Vec<(u8, u8, u64, u8)> = Vec::new();
        let mut notes: [Vec<Note>; 16] = Default::default();
        while k < data.len() {
            let mut dt = 0u64;
            loop {
                let b = *data.get(k).ok_or("truncated track")?;
                k += 1;
                dt = (dt << 7) | (b & 0x7f) as u64;
                if b & 0x80 == 0 {
                    break;
                }
            }
            t += dt;
            let mut b = *data.get(k).ok_or("truncated track")?;
            if b & 0x80 != 0 {
                status = b;
                k += 1;
            } else {
                b = status;
            }
            match b {
                0xff => {
                    let ty = *data.get(k).ok_or("truncated")?;
                    k += 1;
                    let mut l = 0usize;
                    loop {
                        let x = *data.get(k).ok_or("truncated")?;
                        k += 1;
                        l = (l << 7) | (x & 0x7f) as usize;
                        if x & 0x80 == 0 {
                            break;
                        }
                    }
                    let d = data.get(k..k + l).ok_or("truncated")?;
                    if ty == 0x03 && name.is_empty() {
                        name = String::from_utf8_lossy(d).into_owned();
                    }
                    if ty == 0x51 && l == 3 && out.tempo.is_none() {
                        let us = ((d[0] as u32) << 16) | ((d[1] as u32) << 8) | d[2] as u32;
                        out.tempo = Some(60_000_000.0 / us.max(1) as f64);
                    }
                    k += l;
                }
                0xf0 | 0xf7 => {
                    let mut l = 0usize;
                    loop {
                        let x = *data.get(k).ok_or("truncated")?;
                        k += 1;
                        l = (l << 7) | (x & 0x7f) as usize;
                        if x & 0x80 == 0 {
                            break;
                        }
                    }
                    k += l;
                }
                s => {
                    let n = if matches!(s & 0xf0, 0xc0 | 0xd0) { 1 } else { 2 };
                    let d = data.get(k..k + n).ok_or("truncated")?;
                    k += n;
                    let ch = s & 15;
                    match s & 0xf0 {
                        0x90 if d[1] > 0 => open.push((ch, d[0], t, d[1])),
                        0x80 | 0x90 => {
                            if let Some(p) = open.iter().position(|o| o.0 == ch && o.1 == d[0]) {
                                let (c, pitch, on, vel) = open.remove(p);
                                notes[c as usize].push(Note::new(pitch, scale(on), scale(t.saturating_sub(on)).max(1), vel));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        for (ch, mut ns) in notes.into_iter().enumerate() {
            if ns.is_empty() {
                continue;
            }
            ns.sort_by_key(|n| (n.start, n.pitch));
            let nm = if name.is_empty() { format!("MIDI {}", out.tracks.len() + 1) } else { name.clone() };
            out.tracks.push((nm, ch as u8, ns));
        }
    }
    Ok(out)
}

/// Regione con le note (inizio alla prima battuta che le contiene).
pub fn region_from(p: &Project, id: u64, name: &str, notes: Vec<Note>) -> Region {
    let first = notes.iter().map(|n| n.start).min().unwrap_or(0);
    let start = p.snap_bar_floor(first);
    let end = notes.iter().map(|n| n.start + n.length).max().unwrap_or(start + PPQ);
    let bar = p.bar_at(end).len.max(1);
    let len = (end - start).div_ceil(bar) * bar;
    let notes = notes.into_iter().map(|n| Note { start: n.start - start, ..n }).collect();
    Region::new(id, name, start, len.max(bar), notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_format1() {
        let p = Project::default();
        let tr = SmfTrack { name: "Piano".into(), channel: 2, notes: vec![Note::new(60, 0, PPQ, 100), Note::new(64, PPQ * 2, PPQ / 2, 90)] };
        let bytes = write(&p, &[tr], false);
        let r = read(&bytes).unwrap();
        assert_eq!(r.tempo.map(|t| t.round()), Some(120.0));
        assert_eq!(r.tracks.len(), 1);
        assert_eq!(r.tracks[0].0, "Piano");
        assert_eq!(r.tracks[0].1, 2);
        assert_eq!(r.tracks[0].2, vec![Note::new(60, 0, PPQ, 100), Note::new(64, PPQ * 2, PPQ / 2, 90)]);
    }

    #[test]
    fn format0_single_track() {
        let p = Project::default();
        let tr = SmfTrack { name: "A".into(), channel: 0, notes: vec![Note::new(36, 0, 10, 100)] };
        let bytes = write(&p, &[tr], true);
        assert_eq!(&bytes[8..10], &[0, 0]);
        assert_eq!(read(&bytes).unwrap().tracks.len(), 1);
    }
}
