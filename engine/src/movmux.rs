//! Fase 18 (agente C): lettura e riscrittura dei filmati QuickTime/MPEG-4 (ISO BMFF) senza
//! ricodificare il video, per "Esporta audio nel filmato".
//!
//! Il video e le tracce audio scelte del filmato originale si copiano così come sono (campioni
//! compressi); il tratto tra i localizzatori si ottiene con una edit list (taglio esatto al
//! fotogramma senza ricodifica). L'audio del progetto si aggiunge come PCM lineare ('lpcm', solo
//! nei .mov) oppure come traccia AAC già codificata (file .m4a, letto con lo stesso parser).

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

use crate::AudioData;

fn err<T>(it: &'static str, en: &'static str) -> Result<T, String> {
    Err(crate::lang::tx(it, en).to_string())
}

// ---------------------------------------------------------------------------------------------
// Lettura
// ---------------------------------------------------------------------------------------------

/// Gruppo di campioni consecutivi nel file sorgente. Per le tracce "uniformi" (dimensione e
/// durata costanti, come il PCM) un gruppo è un blocco intero; altrimenti un solo campione.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    /// Sorgente: 0 = filmato, 1 = file AAC, 2 = audio PCM generato (offset = fotogramma).
    pub src: u8,
    pub off: u64,
    pub frames: u32,
    /// Byte per campione.
    pub size: u32,
    /// Durata di un campione (scala della traccia).
    pub dur: u32,
    /// Tempo di decodifica del primo campione.
    pub dts: i64,
    /// Scarto della composizione (B-frame).
    pub cts: i32,
    pub sync: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub id: u32,
    /// 'vide', 'soun', 'text'…
    pub handler: [u8; 4],
    pub timescale: u32,
    pub language: u16,
    /// Box del media header (vmhd/smhd/gmhd…) così com'è.
    pub media_header: Vec<u8>,
    /// Box hdlr della traccia così com'è.
    pub hdlr: Vec<u8>,
    /// Box stsd così com'è (descrizione dei campioni).
    pub stsd: Vec<u8>,
    /// Matrice e dimensioni (tkhd: 36 + 8 byte).
    pub matrix: Vec<u8>,
    pub alt_group: u16,
    pub uniform: bool,
    pub runs: Vec<Run>,
    /// Edit list: (durata nella scala del filmato, tempo del media; −1 = vuoto).
    pub edits: Vec<(u64, i64)>,
    pub has_ctts: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Movie {
    pub brand: [u8; 4],
    pub timescale: u32,
    pub duration: u64,
    pub tracks: Vec<Track>,
}

/// Informazioni di una traccia per i dialoghi (Importa/Esporta audio).
#[derive(Clone, Debug, PartialEq)]
pub struct TrackInfo {
    pub index: usize,
    pub handler: String,
    pub codec: String,
    pub channels: u16,
    pub sample_rate: u32,
    pub secs: f64,
    pub language: String,
}

impl Movie {
    pub fn is_mov(&self) -> bool {
        &self.brand == b"qt  "
    }

    pub fn duration_secs(&self) -> f64 {
        self.duration as f64 / self.timescale.max(1) as f64
    }

    /// Tracce audio (indici in `tracks`).
    pub fn audio_tracks(&self) -> Vec<usize> {
        (0..self.tracks.len()).filter(|&i| &self.tracks[i].handler == b"soun").collect()
    }

    pub fn info(&self) -> Vec<TrackInfo> {
        self.tracks.iter().enumerate().map(|(i, t)| t.info(i, self.timescale)).collect()
    }
}

impl Track {
    fn entry(&self) -> &[u8] {
        self.stsd.get(16..).unwrap_or(&[])
    }

    /// Codice del formato (avc1, mp4a, lpcm…).
    pub fn codec(&self) -> String {
        self.entry().get(4..8).map(|b| String::from_utf8_lossy(b).trim().to_string()).unwrap_or_default()
    }

    pub fn channels(&self) -> u16 {
        let e = self.entry();
        if &self.handler != b"soun" || e.len() < 36 {
            return 0;
        }
        // Descrizione suono versione 2: canali a 32 bit più avanti.
        if be16(e, 16) == 2 && e.len() >= 56 {
            return be32(e, 48) as u16;
        }
        be16(e, 24)
    }

    pub fn sample_rate(&self) -> u32 {
        let e = self.entry();
        if &self.handler != b"soun" || e.len() < 36 {
            return 0;
        }
        if be16(e, 16) == 2 && e.len() >= 56 {
            return f64::from_bits(u64::from_be_bytes(e[40..48].try_into().unwrap())) as u32;
        }
        be32(e, 32) >> 16
    }

    /// Fine del media (tick della traccia).
    pub fn media_end(&self) -> i64 {
        self.runs.last().map(|r| r.dts + r.frames as i64 * r.dur as i64).unwrap_or(0)
    }

    /// Fine della presentazione nel media (tick della traccia, con gli scarti dei B-frame).
    pub fn pts_end(&self) -> i64 {
        self.runs.iter().map(|r| r.dts + r.cts as i64 + r.frames as i64 * r.dur as i64).max().unwrap_or(0)
    }

    /// Inizio della presentazione (s) e tempo del media corrispondente: edit list semplice
    /// (vuoti iniziali + un tratto normale), come la scrivono i programmi comuni.
    fn presentation(&self, movie_ts: u32) -> (f64, i64) {
        let mut delay = 0u64;
        for &(d, mt) in &self.edits {
            if mt < 0 {
                delay += d;
            } else {
                return (delay as f64 / movie_ts.max(1) as f64, mt);
            }
        }
        (delay as f64 / movie_ts.max(1) as f64, 0)
    }

    pub fn info(&self, index: usize, movie_ts: u32) -> TrackInfo {
        let l = self.language;
        let lang: String = if l == 0 || l == 0x7fff || l < 0x400 { String::new() } else { [(l >> 10) & 31, (l >> 5) & 31, l & 31].iter().map(|c| (*c as u8 + 0x60) as char).collect() };
        let (delay, mt) = self.presentation(movie_ts);
        let secs = delay + (self.pts_end() - mt).max(0) as f64 / self.timescale.max(1) as f64;
        TrackInfo { index, handler: String::from_utf8_lossy(&self.handler).to_string(), codec: self.codec(), channels: self.channels(), sample_rate: self.sample_rate(), secs, language: lang }
    }
}

fn be16(b: &[u8], i: usize) -> u16 {
    b.get(i..i + 2).map(|s| u16::from_be_bytes([s[0], s[1]])).unwrap_or(0)
}
fn be32(b: &[u8], i: usize) -> u32 {
    b.get(i..i + 4).map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]])).unwrap_or(0)
}
fn be64(b: &[u8], i: usize) -> u64 {
    b.get(i..i + 8).map(|s| u64::from_be_bytes(s.try_into().unwrap())).unwrap_or(0)
}

/// Box figli in `b`: (tipo, inizio del contenuto, fine).
fn boxes(b: &[u8]) -> Vec<([u8; 4], usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 8 <= b.len() {
        let mut size = be32(b, i) as u64;
        let typ: [u8; 4] = b[i + 4..i + 8].try_into().unwrap();
        let mut head = 8;
        if size == 1 {
            size = be64(b, i + 8);
            head = 16;
        } else if size == 0 {
            size = (b.len() - i) as u64;
        }
        if size < head as u64 || i as u64 + size > b.len() as u64 {
            break;
        }
        out.push((typ, i + head, i + size as usize));
        i += size as usize;
    }
    out
}

fn child<'a>(b: &'a [u8], typ: &[u8; 4]) -> Option<&'a [u8]> {
    boxes(b).into_iter().find(|x| &x.0 == typ).map(|(_, s, e)| &b[s..e])
}

/// Box intero (con l'intestazione).
fn child_whole<'a>(b: &'a [u8], typ: &[u8; 4]) -> Option<&'a [u8]> {
    boxes(b).into_iter().find(|x| &x.0 == typ).map(|(_, s, e)| &b[s - 8..e])
}

/// Legge l'indice del filmato (ftyp e moov; i dati dei campioni restano nel file).
pub fn read(path: &Path) -> Result<Movie, String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    let mut pos = 0u64;
    let mut brand = *b"isom";
    let mut moov = None;
    while pos + 8 <= len {
        f.seek(SeekFrom::Start(pos)).map_err(|e| e.to_string())?;
        let mut h = [0u8; 16];
        f.read_exact(&mut h[..8]).map_err(|e| e.to_string())?;
        let mut size = be32(&h, 0) as u64;
        let typ: [u8; 4] = h[4..8].try_into().unwrap();
        let mut head = 8;
        if size == 1 {
            f.read_exact(&mut h[8..16]).map_err(|e| e.to_string())?;
            size = be64(&h, 8);
            head = 16;
        } else if size == 0 {
            size = len - pos;
        }
        if size < head {
            break;
        }
        match &typ {
            b"ftyp" => {
                let mut b = [0u8; 4];
                if f.read_exact(&mut b).is_ok() {
                    brand = b;
                }
            }
            b"moov" => {
                let mut b = vec![0u8; (size - head) as usize];
                f.read_exact(&mut b).map_err(|e| e.to_string())?;
                moov = Some(b);
            }
            b"moof" => return err("Filmato frammentato: non si può riscrivere senza ricodifica", "Fragmented movie: cannot be rewritten without re-encoding"),
            _ => {}
        }
        pos += size;
    }
    let Some(moov) = moov else { return err("Non è un filmato QuickTime/MPEG-4", "Not a QuickTime/MPEG-4 movie") };
    parse_moov(&moov, brand)
}

fn parse_moov(moov: &[u8], brand: [u8; 4]) -> Result<Movie, String> {
    let mvhd = child(moov, b"mvhd").ok_or("mvhd")?;
    let (timescale, duration) = if mvhd.first() == Some(&1) { (be32(mvhd, 20), be64(mvhd, 24)) } else { (be32(mvhd, 12), be32(mvhd, 16) as u64) };
    let mut tracks = Vec::new();
    for (typ, s, e) in boxes(moov) {
        if &typ == b"trak" {
            if let Some(t) = parse_trak(&moov[s..e]) {
                tracks.push(t);
            }
        }
    }
    Ok(Movie { brand, timescale, duration, tracks })
}

fn parse_trak(trak: &[u8]) -> Option<Track> {
    let tkhd = child(trak, b"tkhd")?;
    let v1 = tkhd.first() == Some(&1);
    let id = if v1 { be32(tkhd, 20) } else { be32(tkhd, 12) };
    let mo = if v1 { 52 } else { 40 };
    let matrix = tkhd.get(mo..mo + 44).map(|b| b.to_vec()).unwrap_or_default();
    let alt_group = be16(tkhd, mo - 6);
    let mut edits = Vec::new();
    if let Some(elst) = child(trak, b"edts").and_then(|e| child(e, b"elst")) {
        let v1 = elst.first() == Some(&1);
        let n = be32(elst, 4) as usize;
        let step = if v1 { 20 } else { 12 };
        for k in 0..n {
            let o = 8 + k * step;
            if v1 {
                edits.push((be64(elst, o), be64(elst, o + 8) as i64));
            } else {
                edits.push((be32(elst, o) as u64, be32(elst, o + 4) as i32 as i64));
            }
        }
    }
    let mdia = child(trak, b"mdia")?;
    let mdhd = child(mdia, b"mdhd")?;
    let (timescale, language) = if mdhd.first() == Some(&1) { (be32(mdhd, 20), be16(mdhd, 32)) } else { (be32(mdhd, 12), be16(mdhd, 20)) };
    let hdlr_box = child_whole(mdia, b"hdlr")?.to_vec();
    let handler: [u8; 4] = hdlr_box.get(16..20)?.try_into().ok()?;
    let minf = child(mdia, b"minf")?;
    let media_header = [b"vmhd", b"smhd", b"gmhd", b"nmhd", b"sthd"].iter().find_map(|t| child_whole(minf, t)).map(|b| b.to_vec()).unwrap_or_default();
    let stbl = child(minf, b"stbl")?;
    let stsd = child_whole(stbl, b"stsd")?.to_vec();
    // Tabelle dei campioni.
    let mut durs: Vec<(u32, u32)> = Vec::new();
    if let Some(b) = child(stbl, b"stts") {
        for k in 0..be32(b, 4) as usize {
            durs.push((be32(b, 8 + k * 8), be32(b, 12 + k * 8)));
        }
    }
    let mut ctts: Vec<(u32, i32)> = Vec::new();
    if let Some(b) = child(stbl, b"ctts") {
        for k in 0..be32(b, 4) as usize {
            ctts.push((be32(b, 8 + k * 8), be32(b, 12 + k * 8) as i32));
        }
    }
    let (const_size, sizes): (u32, Vec<u32>) = if let Some(b) = child(stbl, b"stsz") {
        let cs = be32(b, 4);
        let n = be32(b, 8) as usize;
        (cs, if cs == 0 { (0..n).map(|k| be32(b, 12 + k * 4)).collect() } else { vec![cs; 0] })
    } else if let Some(b) = child(stbl, b"stz2") {
        let fs = b.get(7).copied().unwrap_or(0) as usize;
        let n = be32(b, 8) as usize;
        let v = (0..n)
            .map(|k| match fs {
                4 => {
                    let x = b.get(12 + k / 2).copied().unwrap_or(0);
                    if k % 2 == 0 { (x >> 4) as u32 } else { (x & 15) as u32 }
                }
                8 => b.get(12 + k).copied().unwrap_or(0) as u32,
                _ => be16(b, 12 + k * 2) as u32,
            })
            .collect();
        (0, v)
    } else {
        return None;
    };
    let total: u64 = if const_size != 0 { child(stbl, b"stsz").map(|b| be32(b, 8) as u64).unwrap_or(0) } else { sizes.len() as u64 };
    let mut chunks: Vec<u64> = Vec::new();
    if let Some(b) = child(stbl, b"stco") {
        for k in 0..be32(b, 4) as usize {
            chunks.push(be32(b, 8 + k * 4) as u64);
        }
    } else if let Some(b) = child(stbl, b"co64") {
        for k in 0..be32(b, 4) as usize {
            chunks.push(be64(b, 8 + k * 8));
        }
    }
    let mut stsc: Vec<(u32, u32)> = Vec::new();
    if let Some(b) = child(stbl, b"stsc") {
        for k in 0..be32(b, 4) as usize {
            stsc.push((be32(b, 8 + k * 12), be32(b, 12 + k * 12)));
        }
    }
    let sync: Option<Vec<u32>> = child(stbl, b"stss").map(|b| (0..be32(b, 4) as usize).map(|k| be32(b, 8 + k * 4)).collect());
    let uniform = const_size != 0 && durs.len() <= 1 && ctts.iter().all(|c| c.1 == 0) && sync.is_none();
    // Campioni per blocco.
    let per_chunk = |c: usize| -> u32 {
        let mut n = 0;
        for &(first, spc) in &stsc {
            if first as usize <= c + 1 {
                n = spc;
            }
        }
        n
    };
    let mut runs = Vec::new();
    let mut sample = 0u64;
    let mut dts = 0i64;
    // Iteratori run-length su durate e scarti.
    let (mut di, mut dleft) = (0usize, durs.first().map(|d| d.0).unwrap_or(0));
    let (mut ci, mut cleft) = (0usize, ctts.first().map(|d| d.0).unwrap_or(0));
    let mut next_dur = |n: u32| -> u32 {
        // Durata dei prossimi `n` campioni (uguale per tutti nelle tracce uniformi).
        let d = durs.get(di).map(|d| d.1).unwrap_or(0);
        let mut k = n;
        while k > 0 && di < durs.len() {
            let take = k.min(dleft);
            k -= take;
            dleft -= take;
            if dleft == 0 {
                di += 1;
                dleft = durs.get(di).map(|d| d.0).unwrap_or(0);
            }
        }
        d
    };
    for (c, &off) in chunks.iter().enumerate() {
        let n = per_chunk(c);
        if n == 0 || sample >= total {
            continue;
        }
        let n = (n as u64).min(total - sample) as u32;
        if uniform {
            let d = next_dur(n);
            runs.push(Run { src: 0, off, frames: n, size: const_size, dur: d, dts, cts: 0, sync: true });
            dts += n as i64 * d as i64;
            sample += n as u64;
            continue;
        }
        let mut o = off;
        for _ in 0..n {
            let size = if const_size != 0 { const_size } else { sizes.get(sample as usize).copied().unwrap_or(0) };
            let d = next_dur(1);
            let cts = ctts.get(ci).map(|c| c.1).unwrap_or(0);
            if !ctts.is_empty() {
                cleft = cleft.saturating_sub(1);
                if cleft == 0 {
                    ci += 1;
                    cleft = ctts.get(ci).map(|c| c.0).unwrap_or(0);
                }
            }
            let s = sync.as_ref().is_none_or(|v| v.binary_search(&(sample as u32 + 1)).is_ok());
            runs.push(Run { src: 0, off: o, frames: 1, size, dur: d, dts, cts, sync: s });
            o += size as u64;
            dts += d as i64;
            sample += 1;
        }
    }
    Some(Track { id, handler, timescale, language, media_header, hdlr: hdlr_box, stsd, matrix, alt_group, uniform, runs, edits, has_ctts: !ctts.is_empty() })
}

// ---------------------------------------------------------------------------------------------
// Taglio (edit list)
// ---------------------------------------------------------------------------------------------

/// Tratto della traccia che copre la presentazione [a, b) (secondi): campioni da copiare (dts
/// riportati a 0) ed edit list nella scala `movie_ts`.
pub fn trim(t: &Track, movie_ts: u32, a: f64, b: f64) -> Track {
    let ts = t.timescale.max(1) as f64;
    let mts = movie_ts.max(1) as f64;
    let (delay, mt0) = t.presentation(movie_ts);
    let pres = |dts: i64, cts: i32| (dts + cts as i64 - mt0) as f64 / ts + delay;
    let mut out = Track { runs: Vec::new(), edits: Vec::new(), ..t.clone() };
    if t.runs.is_empty() || b <= a {
        return out;
    }
    // Primo campione: l'ultimo fotogramma chiave che si presenta entro `a`.
    let mut ks = 0usize;
    for (i, r) in t.runs.iter().enumerate() {
        if r.sync && pres(r.dts, r.cts) <= a + 1e-9 {
            ks = i;
        }
    }
    // Ultimo: dopo l'ultimo campione che si presenta prima di `b`.
    let mut ke = ks;
    for (i, r) in t.runs.iter().enumerate().skip(ks) {
        if pres(r.dts, r.cts) < b - 1e-9 {
            ke = i + 1;
        }
    }
    let mut runs: Vec<Run> = t.runs[ks..ke.max(ks + 1).min(t.runs.len())].to_vec();
    // Tracce uniformi: i blocchi ai bordi si tagliano al campione.
    if t.uniform {
        if let Some(r) = runs.first_mut() {
            let skip = (((a - delay) * ts + mt0 as f64 - r.dts as f64) / r.dur.max(1) as f64).floor().clamp(0.0, r.frames.saturating_sub(1) as f64) as u32;
            r.off += skip as u64 * r.size as u64;
            r.frames -= skip;
            r.dts += skip as i64 * r.dur as i64;
        }
        if let Some(r) = runs.last_mut() {
            let end = (((b - delay) * ts + mt0 as f64 - r.dts as f64) / r.dur.max(1) as f64).ceil().clamp(1.0, r.frames as f64) as u32;
            r.frames = end;
        }
    }
    let base = runs[0].dts;
    for r in runs.iter_mut() {
        r.dts -= base;
    }
    let media_end = runs.iter().map(|r| r.dts + r.cts as i64 + r.frames as i64 * r.dur as i64).max().unwrap_or(0);
    // Edit list: vuoto iniziale (se la traccia comincia dopo `a`), poi il tratto normale.
    let start = a.max(delay);
    if start > a + 1e-9 {
        out.edits.push((((start - a) * mts).round() as u64, -1));
    }
    let media_time = (((start - delay) * ts) + mt0 as f64 - base as f64).round().max(0.0) as i64;
    let avail = (media_end - media_time).max(0) as f64 / ts;
    let dur = (b - start).min(avail).max(0.0);
    out.edits.push(((dur * mts).round() as u64, media_time));
    out.runs = runs;
    out
}

// ---------------------------------------------------------------------------------------------
// Scrittura
// ---------------------------------------------------------------------------------------------

/// Formato dell'audio PCM aggiunto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PcmFormat {
    Int16,
    Int24,
    Float32,
}

impl PcmFormat {
    pub fn bytes(self) -> u32 {
        match self {
            PcmFormat::Int16 => 2,
            PcmFormat::Int24 => 3,
            PcmFormat::Float32 => 4,
        }
    }
}

/// Descrizione 'lpcm' (QuickTime, descrizione suono versione 2, little endian).
pub fn lpcm_stsd(channels: u16, rate: u32, fmt: PcmFormat) -> Vec<u8> {
    let mut e = Vec::new();
    e.extend_from_slice(&[0; 6]);
    e.extend_from_slice(&1u16.to_be_bytes());
    e.extend_from_slice(&2u16.to_be_bytes()); // versione 2
    e.extend_from_slice(&[0; 6]); // revisione, fornitore
    e.extend_from_slice(&3u16.to_be_bytes());
    e.extend_from_slice(&16u16.to_be_bytes());
    e.extend_from_slice(&0xfffeu16.to_be_bytes());
    e.extend_from_slice(&0u16.to_be_bytes());
    e.extend_from_slice(&65536u32.to_be_bytes());
    e.extend_from_slice(&72u32.to_be_bytes());
    e.extend_from_slice(&(rate as f64).to_bits().to_be_bytes());
    e.extend_from_slice(&(channels as u32).to_be_bytes());
    e.extend_from_slice(&0x7f00_0000u32.to_be_bytes());
    e.extend_from_slice(&(fmt.bytes() * 8).to_be_bytes());
    // Flag: float = 1, intero con segno = 4, impacchettato = 8 (little endian: nessun flag big endian).
    let flags: u32 = if fmt == PcmFormat::Float32 { 1 | 8 } else { 4 | 8 };
    e.extend_from_slice(&flags.to_be_bytes());
    e.extend_from_slice(&(fmt.bytes() * channels as u32).to_be_bytes());
    e.extend_from_slice(&1u32.to_be_bytes());
    let entry = mk(b"lpcm", &e);
    let mut p = vec![0u8; 4];
    p.extend_from_slice(&1u32.to_be_bytes());
    p.extend_from_slice(&entry);
    mk(b"stsd", &p)
}

/// Traccia audio PCM dell'audio del progetto (campioni generati da `AudioData`, sorgente 2).
pub fn pcm_track(data: &AudioData, fmt: PcmFormat) -> Track {
    let ch = data.channels.len().clamp(1, 2) as u16;
    let frames = data.frames() as u64;
    let rate = data.sample_rate.max(1);
    let fsize = fmt.bytes() * ch as u32;
    // Blocchi di mezzo secondo.
    let block = (rate / 2).max(1) as u64;
    let mut runs = Vec::new();
    let mut f = 0u64;
    while f < frames {
        let n = block.min(frames - f);
        runs.push(Run { src: 2, off: f, frames: n as u32, size: fsize, dur: 1, dts: f as i64, cts: 0, sync: true });
        f += n;
    }
    let smhd = mk(b"smhd", &[0; 8]);
    Track {
        id: 0,
        handler: *b"soun",
        timescale: rate,
        language: 0x55c4, // "und"
        media_header: smhd,
        hdlr: hdlr(b"soun", "Sonora"),
        stsd: lpcm_stsd(ch, rate, fmt),
        matrix: identity_matrix(0, 0),
        alt_group: 0,
        uniform: true,
        runs,
        edits: vec![],
        has_ctts: false,
    }
}

fn identity_matrix(w: u32, h: u32) -> Vec<u8> {
    let mut m = Vec::new();
    for v in [0x0001_0000u32, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000, w << 16, h << 16] {
        m.extend_from_slice(&v.to_be_bytes());
    }
    m
}

fn hdlr(kind: &[u8; 4], name: &str) -> Vec<u8> {
    let mut p = vec![0u8; 8];
    p.extend_from_slice(kind);
    p.extend_from_slice(&[0; 12]);
    p.extend_from_slice(name.as_bytes());
    p.push(0);
    mk(b"hdlr", &p)
}

fn mk(typ: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(payload.len() + 8);
    b.extend_from_slice(&((payload.len() + 8) as u32).to_be_bytes());
    b.extend_from_slice(typ);
    b.extend_from_slice(payload);
    b
}

fn full(typ: &[u8; 4], version: u8, flags: u32, payload: &[u8]) -> Vec<u8> {
    let mut p = Vec::with_capacity(payload.len() + 4);
    p.extend_from_slice(&((version as u32) << 24 | flags).to_be_bytes());
    p.extend_from_slice(payload);
    mk(typ, &p)
}

/// Sorgenti dei campioni: file del filmato, file AAC, audio PCM.
pub struct Sources<'a> {
    pub files: Vec<File>,
    pub pcm: Option<(&'a AudioData, PcmFormat)>,
}

impl Sources<'_> {
    fn read(&mut self, r: &Run, frames: u32, skip: u32, buf: &mut Vec<u8>) -> Result<(), String> {
        let len = (frames as u64 * r.size as u64) as usize;
        buf.resize(len, 0);
        if r.src == 2 {
            let Some((d, fmt)) = self.pcm else { return Err("pcm".into()) };
            let ch = d.channels.len().clamp(1, 2);
            let mut i = 0;
            for k in 0..frames as usize {
                let f = r.off as usize + skip as usize + k;
                for c in 0..ch {
                    let v = d.channels[c].get(f).copied().unwrap_or(0.0).clamp(-1.0, 1.0);
                    match fmt {
                        PcmFormat::Int16 => buf[i..i + 2].copy_from_slice(&((v * 32767.0).round() as i16).to_le_bytes()),
                        PcmFormat::Int24 => buf[i..i + 3].copy_from_slice(&((v * 8_388_607.0).round() as i32).to_le_bytes()[..3]),
                        PcmFormat::Float32 => buf[i..i + 4].copy_from_slice(&v.to_le_bytes()),
                    }
                    i += fmt.bytes() as usize;
                }
            }
            return Ok(());
        }
        let f = self.files.get_mut(r.src as usize).ok_or("src")?;
        f.seek(SeekFrom::Start(r.off + skip as u64 * r.size as u64)).map_err(|e| e.to_string())?;
        f.read_exact(buf).map_err(|e| e.to_string())
    }
}

/// Blocco scritto: traccia, gruppo, campioni (inizio relativo e quanti), posizione nel file.
struct OutChunk {
    track: usize,
    run: usize,
    skip: u32,
    frames: u32,
    time: f64,
    pos: u64,
}

/// Scrive il filmato `tracks` in `out` (QuickTime se `mov`, altrimenti MPEG-4). Le tracce
/// devono avere l'edit list già pronta (vedi `trim`); la durata è quella della più lunga.
pub fn write(out: &Path, mov: bool, movie_ts: u32, tracks: &[Track], src: &mut Sources) -> Result<(), String> {
    let file = File::create(out).map_err(|e| e.to_string())?;
    let mut w = BufWriter::with_capacity(1 << 20, file);
    let io = |e: std::io::Error| e.to_string();
    let ftyp = if mov {
        let mut p = b"qt  ".to_vec();
        p.extend_from_slice(&0x2005_0300u32.to_be_bytes());
        p.extend_from_slice(b"qt  ");
        mk(b"ftyp", &p)
    } else {
        let mut p = b"isom".to_vec();
        p.extend_from_slice(&512u32.to_be_bytes());
        p.extend_from_slice(b"isomiso2avc1mp41");
        mk(b"ftyp", &p)
    };
    w.write_all(&ftyp).map_err(io)?;
    let mdat_start = ftyp.len() as u64;
    w.write_all(&1u32.to_be_bytes()).map_err(io)?;
    w.write_all(b"mdat").map_err(io)?;
    w.write_all(&0u64.to_be_bytes()).map_err(io)?;
    let mut pos = mdat_start + 16;
    // Blocchi di circa mezzo secondo, alternati tra le tracce in ordine di tempo.
    let mut chunks: Vec<OutChunk> = Vec::new();
    for (ti, t) in tracks.iter().enumerate() {
        let ts = t.timescale.max(1) as f64;
        let mut ri = 0;
        while ri < t.runs.len() {
            let r = &t.runs[ri];
            if t.uniform {
                // Un gruppo uniforme si divide in blocchi di mezzo secondo.
                let per = ((ts * 0.5) / r.dur.max(1) as f64).max(1.0) as u32;
                let mut s = 0;
                while s < r.frames {
                    let n = per.min(r.frames - s);
                    chunks.push(OutChunk { track: ti, run: ri, skip: s, frames: n, time: (r.dts + s as i64 * r.dur as i64) as f64 / ts, pos: 0 });
                    s += n;
                }
                ri += 1;
            } else {
                // Campioni singoli raggruppati fino a mezzo secondo.
                let t0 = r.dts as f64 / ts;
                let mut n = 0;
                while ri + n < t.runs.len() && (n == 0 || (t.runs[ri + n].dts as f64 / ts) < t0 + 0.5) {
                    n += 1;
                }
                chunks.push(OutChunk { track: ti, run: ri, skip: 0, frames: n as u32, time: t0, pos: 0 });
                ri += n;
            }
        }
    }
    // Tempo di presentazione del blocco (con lo scarto dell'edit list) per l'alternanza.
    let shift: Vec<f64> = tracks
        .iter()
        .map(|t| {
            let mut d = 0.0;
            for &(dur, mt) in &t.edits {
                if mt < 0 {
                    d += dur as f64 / movie_ts.max(1) as f64;
                } else {
                    return d - mt as f64 / t.timescale.max(1) as f64;
                }
            }
            d
        })
        .collect();
    chunks.sort_by(|a, b| (a.time + shift[a.track]).total_cmp(&(b.time + shift[b.track])).then(a.track.cmp(&b.track)));
    let mut buf = Vec::new();
    for c in chunks.iter_mut() {
        c.pos = pos;
        let t = &tracks[c.track];
        if t.uniform {
            let r = t.runs[c.run];
            src.read(&r, c.frames, c.skip, &mut buf)?;
            w.write_all(&buf).map_err(io)?;
            pos += buf.len() as u64;
        } else {
            // Campioni contigui nel sorgente: una sola lettura.
            let runs = &t.runs[c.run..c.run + c.frames as usize];
            let mut k = 0;
            while k < runs.len() {
                let mut j = k + 1;
                let mut size = runs[k].size as u64;
                while j < runs.len() && runs[j].src == runs[k].src && runs[j].off == runs[j - 1].off + runs[j - 1].size as u64 && size < (8 << 20) {
                    size += runs[j].size as u64;
                    j += 1;
                }
                let joined = Run { size: size as u32, frames: 1, ..runs[k] };
                src.read(&joined, 1, 0, &mut buf)?;
                w.write_all(&buf).map_err(io)?;
                pos += size;
                k = j;
            }
        }
    }
    let mdat_size = pos - mdat_start;
    // Indice del filmato.
    let mts = movie_ts.max(1) as f64;
    let mut traks = Vec::new();
    let mut movie_dur = 0u64;
    for (ti, t) in tracks.iter().enumerate() {
        let tc: Vec<&OutChunk> = chunks.iter().filter(|c| c.track == ti).collect();
        let media_dur = t.media_end().max(0) as u64;
        let edits = if t.edits.is_empty() { vec![((media_dur as f64 / t.timescale.max(1) as f64 * mts).round() as u64, 0)] } else { t.edits.clone() };
        let tdur: u64 = edits.iter().map(|e| e.0).sum();
        movie_dur = movie_dur.max(tdur);
        traks.push(trak_box(t, ti as u32 + 1, tdur, media_dur, &edits, &tc, mov));
    }
    let mut moov = Vec::new();
    let mut mv = Vec::new();
    mv.extend_from_slice(&[0; 16]);
    mv.extend_from_slice(&movie_ts.to_be_bytes());
    mv.extend_from_slice(&movie_dur.to_be_bytes());
    mv.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    mv.extend_from_slice(&0x0100u16.to_be_bytes());
    mv.extend_from_slice(&[0; 10]);
    mv.extend_from_slice(&identity_matrix(0, 0)[..36]);
    mv.extend_from_slice(&[0; 24]);
    mv.extend_from_slice(&(tracks.len() as u32 + 1).to_be_bytes());
    moov.extend_from_slice(&full(b"mvhd", 1, 0, &mv));
    for t in traks {
        moov.extend_from_slice(&t);
    }
    w.write_all(&mk(b"moov", &moov)).map_err(io)?;
    w.flush().map_err(io)?;
    let mut f = w.into_inner().map_err(|e| e.to_string())?;
    f.seek(SeekFrom::Start(mdat_start + 8)).map_err(io)?;
    f.write_all(&mdat_size.to_be_bytes()).map_err(io)?;
    Ok(())
}

fn trak_box(t: &Track, id: u32, tdur: u64, media_dur: u64, edits: &[(u64, i64)], chunks: &[&OutChunk], mov: bool) -> Vec<u8> {
    let mut th = Vec::new();
    th.extend_from_slice(&[0; 16]);
    th.extend_from_slice(&id.to_be_bytes());
    th.extend_from_slice(&[0; 4]);
    th.extend_from_slice(&tdur.to_be_bytes());
    th.extend_from_slice(&[0; 8]);
    th.extend_from_slice(&0u16.to_be_bytes());
    th.extend_from_slice(&t.alt_group.to_be_bytes());
    th.extend_from_slice(&(if &t.handler == b"soun" { 0x0100u16 } else { 0 }).to_be_bytes());
    th.extend_from_slice(&[0; 2]);
    if t.matrix.len() == 44 { th.extend_from_slice(&t.matrix) } else { th.extend_from_slice(&identity_matrix(0, 0)) }
    let tkhd = full(b"tkhd", 1, 7, &th);
    let mut el = Vec::new();
    el.extend_from_slice(&(edits.len() as u32).to_be_bytes());
    for &(d, mt) in edits {
        el.extend_from_slice(&d.to_be_bytes());
        el.extend_from_slice(&mt.to_be_bytes());
        el.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    }
    let edts = mk(b"edts", &full(b"elst", 1, 0, &el));
    let mut md = Vec::new();
    md.extend_from_slice(&[0; 16]);
    md.extend_from_slice(&t.timescale.to_be_bytes());
    md.extend_from_slice(&media_dur.to_be_bytes());
    md.extend_from_slice(&t.language.to_be_bytes());
    md.extend_from_slice(&[0; 2]);
    let mdhd = full(b"mdhd", 1, 0, &md);
    // Riferimento ai dati: nel file stesso.
    let dref_entry = if mov { full(b"alis", 0, 1, &[]) } else { full(b"url ", 0, 1, &[]) };
    let mut dr = 1u32.to_be_bytes().to_vec();
    dr.extend_from_slice(&dref_entry);
    let dinf = mk(b"dinf", &full(b"dref", 0, 0, &dr));
    let stbl = mk(b"stbl", &sample_tables(t, chunks));
    let mut minf = t.media_header.clone();
    if minf.is_empty() {
        minf = if &t.handler == b"soun" { mk(b"smhd", &[0; 8]) } else { full(b"nmhd", 0, 0, &[]) };
    }
    minf.extend_from_slice(&dinf);
    minf.extend_from_slice(&stbl);
    let mut mdia = mdhd;
    mdia.extend_from_slice(&t.hdlr);
    mdia.extend_from_slice(&mk(b"minf", &minf));
    let mut trak = tkhd;
    trak.extend_from_slice(&edts);
    trak.extend_from_slice(&mk(b"mdia", &mdia));
    mk(b"trak", &trak)
}

fn sample_tables(t: &Track, chunks: &[&OutChunk]) -> Vec<u8> {
    let mut out = t.stsd.clone();
    // Durate (run-length).
    let mut stts: Vec<(u32, u32)> = Vec::new();
    let push = |v: &mut Vec<(u32, u32)>, n: u32, d: u32| match v.last_mut() {
        Some(l) if l.1 == d => l.0 += n,
        _ => v.push((n, d)),
    };
    let mut ctts: Vec<(u32, i32)> = Vec::new();
    let mut sizes: Vec<u32> = Vec::new();
    let mut sync: Vec<u32> = Vec::new();
    let mut n = 0u32;
    for r in &t.runs {
        push(&mut stts, r.frames, r.dur);
        if t.has_ctts {
            match ctts.last_mut() {
                Some(l) if l.1 == r.cts => l.0 += r.frames,
                _ => ctts.push((r.frames, r.cts)),
            }
        }
        if !t.uniform {
            sizes.push(r.size);
            if r.sync {
                sync.push(n + 1);
            }
        }
        n += r.frames;
    }
    let mut b = (stts.len() as u32).to_be_bytes().to_vec();
    for (c, d) in &stts {
        b.extend_from_slice(&c.to_be_bytes());
        b.extend_from_slice(&d.to_be_bytes());
    }
    out.extend_from_slice(&full(b"stts", 0, 0, &b));
    if t.has_ctts {
        let neg = ctts.iter().any(|c| c.1 < 0);
        let mut b = (ctts.len() as u32).to_be_bytes().to_vec();
        for (c, o) in &ctts {
            b.extend_from_slice(&c.to_be_bytes());
            b.extend_from_slice(&o.to_be_bytes());
        }
        out.extend_from_slice(&full(b"ctts", if neg { 1 } else { 0 }, 0, &b));
    }
    if !t.uniform && sync.len() < sizes.len() {
        let mut b = (sync.len() as u32).to_be_bytes().to_vec();
        for s in &sync {
            b.extend_from_slice(&s.to_be_bytes());
        }
        out.extend_from_slice(&full(b"stss", 0, 0, &b));
    }
    // Campioni per blocco.
    let mut stsc: Vec<(u32, u32)> = Vec::new();
    for (i, c) in chunks.iter().enumerate() {
        if stsc.last().is_none_or(|l| l.1 != c.frames) {
            stsc.push((i as u32 + 1, c.frames));
        }
    }
    let mut b = (stsc.len() as u32).to_be_bytes().to_vec();
    for (f, s) in &stsc {
        b.extend_from_slice(&f.to_be_bytes());
        b.extend_from_slice(&s.to_be_bytes());
        b.extend_from_slice(&1u32.to_be_bytes());
    }
    out.extend_from_slice(&full(b"stsc", 0, 0, &b));
    let mut b = Vec::new();
    if t.uniform {
        b.extend_from_slice(&t.runs.first().map(|r| r.size).unwrap_or(0).to_be_bytes());
        b.extend_from_slice(&n.to_be_bytes());
    } else {
        b.extend_from_slice(&0u32.to_be_bytes());
        b.extend_from_slice(&(sizes.len() as u32).to_be_bytes());
        for s in &sizes {
            b.extend_from_slice(&s.to_be_bytes());
        }
    }
    out.extend_from_slice(&full(b"stsz", 0, 0, &b));
    let mut b = (chunks.len() as u32).to_be_bytes().to_vec();
    for c in chunks {
        b.extend_from_slice(&c.pos.to_be_bytes());
    }
    out.extend_from_slice(&full(b"co64", 0, 0, &b));
    out
}

// ---------------------------------------------------------------------------------------------
// Esporta audio nel filmato
// ---------------------------------------------------------------------------------------------

/// Audio del progetto da mettere nel filmato.
pub enum NewAudio<'a> {
    Pcm(&'a AudioData, PcmFormat),
    /// File .m4a/.mp4 con la traccia AAC già codificata.
    Aac(&'a Path),
}

/// Riscrive `input` in `output`: video e tracce audio originali con indice in `keep_audio` (indici
/// di `Movie::tracks`), tagliati alla presentazione [a, b) secondi del filmato, più l'audio del
/// progetto che inizia ad `a`. `mov` = contenitore QuickTime (obbligatorio per il PCM).
pub fn export_audio_to_movie(input: &Path, output: &Path, keep_audio: &[usize], range: (f64, f64), audio: NewAudio, mov: bool) -> Result<(), String> {
    if input == output {
        return err("Il nuovo filmato deve essere un file diverso dall'originale", "The new movie must be a different file from the original");
    }
    let m = read(input)?;
    let movie_ts = if m.timescale >= 600 { m.timescale } else { 1000 };
    let (a, b) = (range.0.max(0.0), range.1.min(m.duration_secs().max(range.0)));
    let mut tracks: Vec<Track> = Vec::new();
    for (i, t) in m.tracks.iter().enumerate() {
        let keep = match &t.handler {
            b"vide" => true,
            b"soun" => keep_audio.contains(&i),
            _ => false,
        };
        if keep && !t.runs.is_empty() {
            tracks.push(trim(t, movie_ts, a, b));
        }
    }
    let mut files = vec![File::open(input).map_err(|e| e.to_string())?];
    let len_ts = ((b - a).max(0.0) * movie_ts as f64).round() as u64;
    let pcm = match audio {
        NewAudio::Pcm(d, fmt) => {
            if !mov {
                return err("L'audio PCM richiede un filmato QuickTime (.mov)", "PCM audio requires a QuickTime movie (.mov)");
            }
            let mut t = pcm_track(d, fmt);
            let media = (d.frames() as f64 / d.sample_rate.max(1) as f64 * movie_ts as f64).round() as u64;
            t.edits = vec![(media.min(len_ts.max(1)), 0)];
            tracks.push(t);
            Some((d, fmt))
        }
        NewAudio::Aac(p) => {
            let am = read(p)?;
            let Some(mut t) = am.tracks.into_iter().find(|t| &t.handler == b"soun") else { return err("Nessuna traccia AAC", "No AAC track") };
            for r in t.runs.iter_mut() {
                r.src = 1;
            }
            let (delay, mt) = t.presentation(am.timescale);
            let _ = delay;
            let media = ((t.media_end() - mt).max(0) as f64 / t.timescale.max(1) as f64 * movie_ts as f64).round() as u64;
            t.edits = vec![(media.min(len_ts.max(1)), mt)];
            t.hdlr = hdlr(b"soun", "Sonora");
            tracks.push(t);
            files.push(File::open(p).map_err(|e| e.to_string())?);
            None
        }
    };
    let mut src = Sources { files, pcm };
    write(output, mov, movie_ts, &tracks, &mut src)
}

/// Le tracce del file (per i dialoghi). Errore se non è un filmato ISO/QuickTime.
pub fn probe(path: &Path) -> Result<Vec<TrackInfo>, String> {
    Ok(read(path)?.info())
}

/// Decodifica la traccia audio `n` (0 = prima traccia audio) del filmato con symphonia
/// (MPEG-4/QuickTime con AAC, ALAC, MP3 o PCM). I canali oltre il secondo si scartano.
pub fn decode_audio_track(path: &Path, n: usize) -> Result<AudioData, String> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
    use symphonia::core::errors::Error as SymError;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("mp4");
    let probed = symphonia::default::get_probe().format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default()).map_err(|e| e.to_string())?;
    let mut format = probed.format;
    let tracks: Vec<_> = format.tracks().iter().filter(|t| t.codec_params.codec != CODEC_TYPE_NULL && t.codec_params.sample_rate.is_some()).cloned().collect();
    let Some(track) = tracks.get(n) else { return err("Traccia audio del filmato non trovata o codec non supportato", "Movie audio track not found or unsupported codec") };
    let mut dec = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default()).map_err(|e| e.to_string())?;
    let mut rate = track.codec_params.sample_rate.unwrap_or(48000);
    let mut ch: Vec<Vec<f32>> = Vec::new();
    loop {
        let pkt = match format.next_packet() {
            Ok(p) => p,
            Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(SymError::ResetRequired) => break,
            Err(e) => return Err(e.to_string()),
        };
        if pkt.track_id() != track.id {
            continue;
        }
        let d = match dec.decode(&pkt) {
            Ok(d) => d,
            Err(SymError::DecodeError(_)) => continue,
            Err(e) => return Err(e.to_string()),
        };
        let spec = *d.spec();
        rate = spec.rate;
        let nch = spec.channels.count().max(1);
        let mut buf = SampleBuffer::<f32>::new(d.capacity() as u64, spec);
        buf.copy_interleaved_ref(d);
        if ch.is_empty() {
            ch = vec![Vec::new(); nch.min(2)];
        }
        for f in buf.samples().chunks(nch) {
            for (c, v) in ch.iter_mut().enumerate() {
                v.push(f[c.min(f.len() - 1)]);
            }
        }
    }
    if ch.first().is_none_or(|c| c.is_empty()) {
        return err("La traccia audio del filmato è vuota", "The movie audio track is empty");
    }
    Ok(AudioData { sample_rate: rate, channels: ch })
}

/// Legge i dati del campione `k` della traccia (per i test e la verifica).
pub fn sample_bytes(path: &Path, t: &Track, k: usize) -> Result<Vec<u8>, String> {
    let mut f = BufReader::new(File::open(path).map_err(|e| e.to_string())?);
    let mut idx = 0usize;
    for r in &t.runs {
        if k < idx + r.frames as usize {
            let off = r.off + (k - idx) as u64 * r.size as u64;
            f.seek(SeekFrom::Start(off)).map_err(|e| e.to_string())?;
            let mut b = vec![0u8; r.size as usize];
            f.read_exact(&mut b).map_err(|e| e.to_string())?;
            return Ok(b);
        }
        idx += r.frames as usize;
    }
    Err("k".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("sonora_movmux_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        d.join(name)
    }

    /// Traccia "video" finta: 50 fotogrammi a 25 fps (scala 2500), chiave ogni 10, ognuno con
    /// byte che ne identificano l'indice. Più una traccia audio PCM.
    fn make_input(path: &Path) -> (Vec<Vec<u8>>, AudioData) {
        let frames: Vec<Vec<u8>> = (0..50u32).map(|i| vec![i as u8; 10 + (i as usize % 7)]).collect();
        // I dati del video vanno in un file "sorgente" da cui leggere.
        let raw = path.with_extension("raw");
        let mut all = Vec::new();
        let mut runs = Vec::new();
        for (i, f) in frames.iter().enumerate() {
            runs.push(Run { src: 0, off: all.len() as u64, frames: 1, size: f.len() as u32, dur: 100, dts: i as i64 * 100, cts: 0, sync: i % 10 == 0 });
            all.extend_from_slice(f);
        }
        std::fs::write(&raw, &all).unwrap();
        let mut avc = vec![0u8; 6];
        avc.extend_from_slice(&1u16.to_be_bytes());
        avc.extend_from_slice(&[0; 70]);
        let mut sd = vec![0u8; 4];
        sd.extend_from_slice(&1u32.to_be_bytes());
        sd.extend_from_slice(&mk(b"avc1", &avc));
        let video = Track {
            id: 1,
            handler: *b"vide",
            timescale: 2500,
            language: 0x55c4,
            media_header: full(b"vmhd", 0, 1, &[0; 8]),
            hdlr: hdlr(b"vide", "Video"),
            stsd: mk(b"stsd", &sd[..]),
            matrix: identity_matrix(320, 240),
            alt_group: 0,
            uniform: false,
            runs,
            edits: vec![],
            has_ctts: false,
        };
        let audio = AudioData { sample_rate: 8000, channels: vec![(0..16000).map(|i| ((i % 100) as f32 / 100.0) - 0.5).collect(), vec![0.25; 16000]] };
        let at = pcm_track(&audio, PcmFormat::Int16);
        let mut src = Sources { files: vec![File::open(&raw).unwrap()], pcm: Some((&audio, PcmFormat::Int16)) };
        write(path, true, 600, &[video, at], &mut src).unwrap();
        (frames, audio)
    }

    #[test]
    fn scrive_e_rilegge_un_filmato() {
        let p = tmp("in.mov");
        let (frames, _) = make_input(&p);
        let m = read(&p).unwrap();
        assert!(m.is_mov());
        assert_eq!(m.tracks.len(), 2);
        let v = &m.tracks[0];
        assert_eq!(&v.handler, b"vide");
        assert_eq!(v.runs.len(), 50);
        assert_eq!(v.runs.iter().filter(|r| r.sync).count(), 5);
        assert_eq!(sample_bytes(&p, v, 17).unwrap(), frames[17]);
        let a = &m.tracks[1];
        assert!(a.uniform);
        assert_eq!(a.channels(), 2);
        assert_eq!(a.sample_rate(), 8000);
        assert_eq!(a.codec(), "lpcm");
        assert!((m.duration_secs() - 2.0).abs() < 0.01);
        let info = m.info();
        assert!((info[1].secs - 2.0).abs() < 0.01);
    }

    #[test]
    fn taglio_al_fotogramma_con_edit_list() {
        let p = tmp("in2.mov");
        make_input(&p);
        let m = read(&p).unwrap();
        // Da 0,5 s (fotogramma 12,5 → chiave 10) a 1,0 s.
        let t = trim(&m.tracks[0], 600, 0.5, 1.0);
        assert!(t.runs[0].sync);
        assert_eq!(t.runs[0].dts, 0);
        assert_eq!(t.runs.len(), 15); // fotogrammi 10..24
        // Tempo del media: 2,5 fotogrammi dopo la chiave = 250 (scala 2500).
        assert_eq!(t.edits, vec![(300, 250)]);
        // Traccia uniforme: taglio al campione.
        let a = trim(&m.tracks[1], 600, 0.5, 1.0);
        let frames: u32 = a.runs.iter().map(|r| r.frames).sum();
        assert_eq!(frames, 4000);
        assert_eq!(a.edits, vec![(300, 0)]);
    }

    #[test]
    fn esporta_audio_nel_filmato_e_reimporta() {
        let p = tmp("in3.mov");
        let (frames, _) = make_input(&p);
        let out = tmp("out3.mov");
        let new = AudioData { sample_rate: 48000, channels: vec![vec![0.5; 24000], vec![-0.5; 24000]] };
        // Tieni l'audio originale (traccia 1), intervallo 1,0–1,5 s.
        export_audio_to_movie(&p, &out, &[1], (1.0, 1.5), NewAudio::Pcm(&new, PcmFormat::Int24), true).unwrap();
        let m = read(&out).unwrap();
        assert_eq!(m.tracks.len(), 3);
        assert!((m.duration_secs() - 0.5).abs() < 0.01);
        // Primo fotogramma copiato = chiave 20 (0,8 s; l'edit list parte da 1,0 s), dati identici.
        assert_eq!(sample_bytes(&out, &m.tracks[0], 0).unwrap(), frames[20]);
        assert_eq!(m.tracks[2].sample_rate(), 48000);
        let s = sample_bytes(&out, &m.tracks[2], 100).unwrap();
        let l = i32::from_le_bytes([s[0], s[1], s[2], if s[2] & 0x80 != 0 { 0xff } else { 0 }]);
        assert!((l as f32 / 8_388_607.0 - 0.5).abs() < 1e-4);
        // Senza l'audio originale: solo video + nuovo audio.
        export_audio_to_movie(&p, &out, &[], (0.0, 10.0), NewAudio::Pcm(&new, PcmFormat::Int16), true).unwrap();
        let m = read(&out).unwrap();
        assert_eq!(m.audio_tracks().len(), 1);
        assert_eq!(m.tracks[0].runs.len(), 50);
        // Il PCM nel .mp4 non è ammesso; lo stesso file in ingresso e in uscita nemmeno.
        assert!(export_audio_to_movie(&p, &tmp("x.mp4"), &[], (0.0, 1.0), NewAudio::Pcm(&new, PcmFormat::Int16), false).is_err());
        assert!(export_audio_to_movie(&p, &p, &[], (0.0, 1.0), NewAudio::Pcm(&new, PcmFormat::Int16), true).is_err());
    }

    #[test]
    fn importa_audio_dal_filmato() {
        let p = tmp("in4.mov");
        let (_, audio) = make_input(&p);
        let d = decode_audio_track(&p, 0).unwrap();
        assert_eq!(d.sample_rate, 8000);
        assert_eq!(d.channels.len(), 2);
        assert_eq!(d.frames(), 16000);
        assert!((d.channels[0][1234] - audio.channels[0][1234]).abs() < 1e-3);
        assert!((d.channels[1][99] - 0.25).abs() < 1e-3);
        assert!(decode_audio_track(&p, 1).is_err());
    }

    /// Prova manuale su un filmato vero: SONORA_TEST_MOVIE=percorso cargo test -- --ignored.
    #[test]
    #[ignore]
    fn filmato_vero() {
        let Ok(p) = std::env::var("SONORA_TEST_MOVIE") else { return };
        let p = std::path::PathBuf::from(p);
        let m = read(&p).unwrap();
        eprintln!("{:?}", m.info());
        let d = decode_audio_track(&p, 1).unwrap();
        eprintln!("audio 2: {} Hz, {} fotogrammi", d.sample_rate, d.frames());
        let new = AudioData { sample_rate: 48000, channels: vec![(0..96000).map(|i| (i as f32 * 0.05).sin() * 0.3).collect(); 2] };
        export_audio_to_movie(&p, &p.with_file_name("out_full.mov"), &[1], (0.0, 100.0), NewAudio::Pcm(&new, PcmFormat::Int24), true).unwrap();
        export_audio_to_movie(&p, &p.with_file_name("out_cut.mov"), &[2], (1.3, 3.3), NewAudio::Pcm(&new, PcmFormat::Int16), true).unwrap();
    }
}
