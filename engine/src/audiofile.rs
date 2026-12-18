//! File audio: decodifica (WAV, AIFF, MP3, FLAC, OGG Vorbis), dati in memoria,
//! anteprima della forma d'onda e scrittura WAV.

use std::fs::File;
use std::path::Path;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Audio decodificato in memoria (canali separati, campioni float -1..1).
#[derive(Debug, Clone, PartialEq)]
pub struct AudioData {
    pub sample_rate: u32,
    /// Uno (mono) o due (stereo) canali; i canali oltre il secondo vengono scartati.
    pub channels: Vec<Vec<f32>>,
}

impl AudioData {
    pub fn frames(&self) -> usize {
        self.channels.first().map(|c| c.len()).unwrap_or(0)
    }

    pub fn duration_secs(&self) -> f64 {
        self.frames() as f64 / self.sample_rate.max(1) as f64
    }

    /// Campione stereo al fotogramma frazionario `pos` (interpolazione lineare).
    #[inline]
    pub fn sample_at(&self, pos: f64) -> (f32, f32) {
        let n = self.frames();
        if pos < 0.0 || n == 0 {
            return (0.0, 0.0);
        }
        let i = pos as usize;
        if i + 1 >= n {
            if i < n {
                let l = self.channels[0][i];
                let r = self.channels.get(1).map(|c| c[i]).unwrap_or(l);
                return (l, r);
            }
            return (0.0, 0.0);
        }
        let f = (pos - i as f64) as f32;
        let ch = |c: &Vec<f32>| c[i] + (c[i + 1] - c[i]) * f;
        let l = ch(&self.channels[0]);
        let r = self.channels.get(1).map(ch).unwrap_or(l);
        (l, r)
    }

    /// Anteprima della forma d'onda: (min, max) per gruppi di `bucket` fotogrammi (canali sommati).
    pub fn peaks(&self, bucket: usize) -> Vec<(f32, f32)> {
        let bucket = bucket.max(1);
        let n = self.frames();
        let mut out = Vec::with_capacity(n / bucket + 1);
        let mut i = 0;
        while i < n {
            let e = (i + bucket).min(n);
            let (mut lo, mut hi) = (0f32, 0f32);
            for c in &self.channels {
                for &v in &c[i..e] {
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
            out.push((lo, hi));
            i = e;
        }
        out
    }
}

/// Informazioni di un file audio lette dall'intestazione (senza decodificarlo).
#[derive(Clone, Debug, PartialEq)]
pub struct FileInfo {
    pub sample_rate: u32,
    /// Bit per campione (0 = formato compresso).
    pub bits: u32,
    pub channels: u32,
    pub frames: u64,
    /// Formato: "WAVE", "AIFF", "CAF", "MP3", "AAC", "ALAC", "FLAC"…
    pub format: String,
    /// Compresso (MP3, AAC…).
    pub compressed: bool,
}

/// Legge le informazioni di un file audio.
pub fn probe(path: &Path) -> Option<FileInfo> {
    let file = File::open(path).ok()?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    hint.with_extension(&ext);
    let probed = symphonia::default::get_probe().format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default()).ok()?;
    let track = probed.format.tracks().iter().find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)?;
    let cp = &track.codec_params;
    use symphonia::core::codecs::*;
    let (format, compressed) = match cp.codec {
        CODEC_TYPE_MP3 => ("MP3", true),
        CODEC_TYPE_AAC => ("AAC", true),
        CODEC_TYPE_ALAC => ("Apple Lossless", true),
        CODEC_TYPE_FLAC => ("FLAC", true),
        CODEC_TYPE_VORBIS => ("Ogg Vorbis", true),
        _ => (
            match ext.as_str() {
                "wav" | "wave" | "bwf" => "WAVE",
                "aif" | "aiff" | "aifc" => "AIFF",
                "caf" => "CAF",
                _ => "PCM",
            },
            false,
        ),
    };
    Some(FileInfo {
        sample_rate: cp.sample_rate.unwrap_or(0),
        bits: cp.bits_per_sample.or(cp.bits_per_coded_sample).unwrap_or(0),
        channels: cp.channels.map(|c| c.count() as u32).unwrap_or(1),
        frames: cp.n_frames.unwrap_or(0),
        format: format.to_string(),
        compressed,
    })
}

/// Decodifica un file audio in memoria.
pub fn decode_file(path: &Path) -> Result<AudioData, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe().format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default()).map_err(|e| crate::tf!("formato non riconosciuto: {e}", "unrecognized format: {e}"))?;
    let mut format = probed.format;
    let track =
        format.tracks().iter().find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL).ok_or_else(|| crate::lang::tx("nessuna traccia audio nel file", "no audio track in the file").to_string())?;
    let track_id = track.id;
    let mut decoder = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default()).map_err(|e| crate::tf!("codec non supportato: {e}", "unsupported codec: {e}"))?;
    let mut sample_rate = track.codec_params.sample_rate.unwrap_or(44100);
    let mut channels: Vec<Vec<f32>> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(SymError::ResetRequired) => break,
            Err(e) => return Err(e.to_string()),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(SymError::DecodeError(_)) => continue,
            Err(e) => return Err(e.to_string()),
        };
        let spec = *decoded.spec();
        sample_rate = spec.rate;
        let nch = spec.channels.count().max(1);
        let mut buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        buf.copy_interleaved_ref(decoded);
        let keep = nch.min(2);
        if channels.is_empty() {
            channels = vec![Vec::new(); keep];
        }
        for frame in buf.samples().chunks(nch) {
            for (c, ch) in channels.iter_mut().enumerate() {
                ch.push(frame[c.min(frame.len() - 1)]);
            }
        }
    }
    if channels.is_empty() || channels[0].is_empty() {
        return Err(crate::lang::tx("il file non contiene audio", "the file contains no audio").into());
    }
    Ok(AudioData { sample_rate, channels })
}

/// Decodifica un file audio mantenendo fino a `max_ch` canali.
///
/// A differenza di [`decode_file`] non riduce a due canali: serve alle
/// risposte all'impulso true-stereo (4 canali) e ai formati AIFF/CAF/FLAC
/// letti da Symphonia.
pub fn decode_channels(path: &Path, max_ch: usize) -> Result<(u32, Vec<Vec<f32>>), String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| crate::tf!("formato non riconosciuto: {e}", "unrecognized format: {e}"))?;
    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)
        .ok_or_else(|| crate::lang::tx("nessuna traccia audio nel file", "no audio track in the file").to_string())?;
    let track_id = track.id;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| crate::tf!("codec non supportato: {e}", "unsupported codec: {e}"))?;
    let mut sample_rate = track.codec_params.sample_rate.unwrap_or(44100);
    let mut channels: Vec<Vec<f32>> = Vec::new();
    let keep_max = max_ch.max(1);
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(SymError::ResetRequired) => break,
            Err(e) => return Err(e.to_string()),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(SymError::DecodeError(_)) => continue,
            Err(e) => return Err(e.to_string()),
        };
        let spec = *decoded.spec();
        sample_rate = spec.rate;
        let nch = spec.channels.count().max(1);
        let keep = nch.min(keep_max);
        let mut buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        buf.copy_interleaved_ref(decoded);
        if channels.is_empty() {
            channels = vec![Vec::new(); keep];
        }
        for frame in buf.samples().chunks(nch) {
            for (c, ch) in channels.iter_mut().enumerate() {
                ch.push(frame[c.min(frame.len() - 1)]);
            }
        }
    }
    if channels.is_empty() || channels[0].is_empty() {
        return Err(crate::lang::tx("il file non contiene audio", "the file contains no audio").into());
    }
    Ok((sample_rate, channels))
}

/// Scrive un WAV float 32 bit (usato per le registrazioni).
pub fn write_wav_f32(path: &Path, data: &AudioData) -> Result<(), String> {
    let spec = hound::WavSpec { channels: data.channels.len() as u16, sample_rate: data.sample_rate, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(path, spec).map_err(|e| e.to_string())?;
    for i in 0..data.frames() {
        for c in &data.channels {
            w.write_sample(c[i]).map_err(|e| e.to_string())?;
        }
    }
    w.finalize().map_err(|e| e.to_string())
}

/// Campioni interleaved convertiti nel formato richiesto (little o big endian).
fn encode_samples(data: &AudioData, bits: u16, float: bool, big: bool) -> Vec<u8> {
    let n = data.frames();
    let ch = data.channels.len().max(1);
    let bps = (bits / 8) as usize;
    let mut out = Vec::with_capacity(n * ch * bps);
    for i in 0..n {
        for c in &data.channels {
            let v = c[i].clamp(-1.0, 1.0);
            let mut b: Vec<u8> = if float {
                if big { c[i].to_be_bytes().to_vec() } else { c[i].to_le_bytes().to_vec() }
            } else if bits == 16 {
                let x = (v * 32767.0).round() as i16;
                if big { x.to_be_bytes().to_vec() } else { x.to_le_bytes().to_vec() }
            } else {
                let x = (v * 8_388_607.0).round() as i32;
                let le = x.to_le_bytes();
                if big { vec![le[2], le[1], le[0]] } else { vec![le[0], le[1], le[2]] }
            };
            out.append(&mut b);
        }
    }
    out
}

/// Numero in virgola mobile a 80 bit (frequenza di campionamento degli AIFF).
fn ieee_extended(v: f64) -> [u8; 10] {
    let mut out = [0u8; 10];
    if v <= 0.0 {
        return out;
    }
    let exp = v.log2().floor() as i32;
    let mant = (v / 2f64.powi(exp) * (1u64 << 63) as f64) as u64;
    let e = (exp + 16383) as u16;
    out[..2].copy_from_slice(&e.to_be_bytes());
    out[2..].copy_from_slice(&mant.to_be_bytes());
    out
}

/// Scrive un file audio come le registrazioni di Logic: WAVE (BWF, con il riferimento
/// temporale `time_ref` in campioni), AIFF (AIFC per la virgola mobile) o CAF.
/// `bits`: 16, 24 o 32 (32 = virgola mobile).
pub fn write_audio(path: &Path, data: &AudioData, kind: crate::recording::RecFileType, bits: u16, time_ref: u64) -> Result<(), String> {
    use crate::recording::RecFileType;
    let ch = data.channels.len().max(1) as u16;
    let float = bits >= 32;
    let bits = if float { 32 } else if bits <= 16 { 16 } else { 24 };
    let frames = data.frames() as u32;
    let mut f: Vec<u8> = Vec::new();
    match kind {
        RecFileType::Wave => {
            let samples = encode_samples(data, bits, float, false);
            let block = ch * bits / 8;
            let mut fmt = Vec::new();
            fmt.extend((if float { 3u16 } else { 1u16 }).to_le_bytes());
            fmt.extend(ch.to_le_bytes());
            fmt.extend(data.sample_rate.to_le_bytes());
            fmt.extend((data.sample_rate * block as u32).to_le_bytes());
            fmt.extend(block.to_le_bytes());
            fmt.extend(bits.to_le_bytes());
            // bext (Broadcast Wave): descrizione, autore, data e riferimento temporale.
            let mut bext = vec![0u8; 602];
            let desc = b"Sonora";
            bext[..desc.len()].copy_from_slice(desc);
            bext[256..256 + 6].copy_from_slice(b"Sonora");
            bext[338..346].copy_from_slice(&time_ref.to_le_bytes());
            let mut body = Vec::new();
            body.extend(b"WAVE");
            for (id, c) in [(b"fmt ", &fmt), (b"bext", &bext), (b"data", &samples)] {
                body.extend(id);
                body.extend((c.len() as u32).to_le_bytes());
                body.extend(c.iter());
                if c.len() % 2 == 1 {
                    body.push(0);
                }
            }
            f.extend(b"RIFF");
            f.extend((body.len() as u32).to_le_bytes());
            f.extend(body);
        }
        RecFileType::Aiff => {
            let samples = encode_samples(data, bits, float, true);
            let mut comm = Vec::new();
            comm.extend(ch.to_be_bytes());
            comm.extend(frames.to_be_bytes());
            comm.extend(bits.to_be_bytes());
            comm.extend(ieee_extended(data.sample_rate as f64));
            if float {
                comm.extend(b"fl32");
                comm.extend([12u8]);
                comm.extend(b"32-bit float");
                comm.push(0);
            }
            let mut ssnd = vec![0u8; 8];
            ssnd.extend(samples);
            let mut body = Vec::new();
            body.extend(if float { b"AIFC" } else { b"AIFF" });
            if float {
                body.extend(b"FVER");
                body.extend(4u32.to_be_bytes());
                body.extend(0xA280_5140u32.to_be_bytes());
            }
            for (id, c) in [(b"COMM", &comm), (b"SSND", &ssnd)] {
                body.extend(id);
                body.extend((c.len() as u32).to_be_bytes());
                body.extend(c.iter());
                if c.len() % 2 == 1 {
                    body.push(0);
                }
            }
            f.extend(b"FORM");
            f.extend((body.len() as u32).to_be_bytes());
            f.extend(body);
        }
        RecFileType::Caf => {
            let samples = encode_samples(data, bits, float, false);
            f.extend(b"caff");
            f.extend(1u16.to_be_bytes());
            f.extend(0u16.to_be_bytes());
            f.extend(b"desc");
            f.extend(32u64.to_be_bytes());
            f.extend((data.sample_rate as f64).to_be_bytes());
            f.extend(b"lpcm");
            // Flag: virgola mobile (1) e little endian (2).
            f.extend((if float { 1u32 | 2 } else { 2 }).to_be_bytes());
            let bpf = ch as u32 * bits as u32 / 8;
            f.extend(bpf.to_be_bytes());
            f.extend(1u32.to_be_bytes());
            f.extend((ch as u32).to_be_bytes());
            f.extend((bits as u32).to_be_bytes());
            f.extend(b"data");
            f.extend(((samples.len() + 4) as u64).to_be_bytes());
            f.extend(0u32.to_be_bytes());
            f.extend(samples);
        }
    }
    std::fs::write(path, f).map_err(|e| e.to_string())
}

#[cfg(test)]
mod write_tests {
    use super::*;
    use crate::recording::RecFileType;

    #[test]
    fn formats_round_trip() {
        let n = 2000;
        let l: Vec<f32> = (0..n).map(|i| ((i as f32) * 0.01).sin() * 0.5).collect();
        let r: Vec<f32> = l.iter().map(|v| -v).collect();
        let d = AudioData { sample_rate: 48000, channels: vec![l.clone(), r] };
        let dir = std::env::temp_dir().join("sonora_fmt_test");
        let _ = std::fs::create_dir_all(&dir);
        for kind in RecFileType::ALL {
            for bits in [16u16, 24, 32] {
                let p = dir.join(format!("t{bits}.{}", kind.ext()));
                write_audio(&p, &d, kind, bits, 1234).unwrap();
                let back = decode_file(&p).unwrap_or_else(|e| panic!("{kind:?} {bits}: {e}"));
                assert_eq!(back.sample_rate, 48000, "{kind:?} {bits}");
                assert_eq!(back.frames(), n, "{kind:?} {bits}");
                let tol = if bits == 16 { 1e-4 } else { 1e-6 };
                assert!((back.channels[0][700] - l[700]).abs() < tol, "{kind:?} {bits}: {} vs {}", back.channels[0][700], l[700]);
                assert!((back.channels[1][700] + l[700]).abs() < tol);
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Segnalibri (marcatori) di un file WAV: blocchi «cue » con le etichette di «LIST/adtl/labl».
/// Restituisce (fotogramma, nome); vuoto se il file non è un WAV o non ne ha.
pub fn read_cue_markers(path: &Path) -> Vec<(u64, String)> {
    let Ok(b) = std::fs::read(path) else { return Vec::new() };
    parse_cue(&b)
}

fn chunks(b: &[u8]) -> Vec<(&[u8], usize, usize)> {
    // (id, inizio dati, lunghezza) dei blocchi di primo livello di un file RIFF/WAVE.
    let mut out = Vec::new();
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return out;
    }
    let mut p = 12;
    while p + 8 <= b.len() {
        let id = &b[p..p + 4];
        let len = u32::from_le_bytes([b[p + 4], b[p + 5], b[p + 6], b[p + 7]]) as usize;
        let s = p + 8;
        if s + len > b.len() {
            break;
        }
        out.push((id, s, len));
        p = s + len + (len & 1);
    }
    out
}

fn parse_cue(b: &[u8]) -> Vec<(u64, String)> {
    let cs = chunks(b);
    let mut pts: Vec<(u32, u64)> = Vec::new();
    let mut labels: Vec<(u32, String)> = Vec::new();
    for (id, s, len) in &cs {
        let d = &b[*s..*s + *len];
        if *id == b"cue " && d.len() >= 4 {
            let n = u32::from_le_bytes([d[0], d[1], d[2], d[3]]) as usize;
            for i in 0..n {
                let o = 4 + i * 24;
                if o + 24 > d.len() {
                    break;
                }
                let cid = u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]]);
                let off = u32::from_le_bytes([d[o + 20], d[o + 21], d[o + 22], d[o + 23]]) as u64;
                pts.push((cid, off));
            }
        } else if *id == b"LIST" && d.len() >= 4 && &d[0..4] == b"adtl" {
            let mut p = 4;
            while p + 8 <= d.len() {
                let sid = &d[p..p + 4];
                let l = u32::from_le_bytes([d[p + 4], d[p + 5], d[p + 6], d[p + 7]]) as usize;
                let s2 = p + 8;
                if s2 + l > d.len() {
                    break;
                }
                if sid == b"labl" && l >= 4 {
                    let cid = u32::from_le_bytes([d[s2], d[s2 + 1], d[s2 + 2], d[s2 + 3]]);
                    let txt = String::from_utf8_lossy(&d[s2 + 4..s2 + l]).trim_end_matches('\0').to_string();
                    labels.push((cid, txt));
                }
                p = s2 + l + (l & 1);
            }
        }
    }
    pts.sort_by_key(|p| p.1);
    pts.into_iter().map(|(cid, off)| (off, labels.iter().find(|l| l.0 == cid).map(|l| l.1.clone()).unwrap_or_else(|| format!("{cid}")))).collect()
}

/// Riscrive i segnalibri di un file WAV (sostituisce i blocchi «cue » e «LIST/adtl»).
pub fn write_cue_markers(path: &Path, list: &[(u64, String)]) -> Result<(), String> {
    let b = std::fs::read(path).map_err(|e| e.to_string())?;
    let cs = chunks(&b);
    if cs.is_empty() {
        return Err("non è un file WAV".into());
    }
    let mut out: Vec<u8> = b"RIFF\0\0\0\0WAVE".to_vec();
    for (id, s, len) in &cs {
        let d = &b[*s..*s + *len];
        if *id == b"cue " || (*id == b"LIST" && d.len() >= 4 && &d[0..4] == b"adtl") {
            continue;
        }
        out.extend_from_slice(id);
        out.extend_from_slice(&(*len as u32).to_le_bytes());
        out.extend_from_slice(d);
        if len & 1 == 1 {
            out.push(0);
        }
    }
    if !list.is_empty() {
        let mut cue = (list.len() as u32).to_le_bytes().to_vec();
        for (i, (off, _)) in list.iter().enumerate() {
            let id = i as u32 + 1;
            cue.extend_from_slice(&id.to_le_bytes());
            cue.extend_from_slice(&(*off as u32).to_le_bytes());
            cue.extend_from_slice(b"data");
            cue.extend_from_slice(&0u32.to_le_bytes());
            cue.extend_from_slice(&0u32.to_le_bytes());
            cue.extend_from_slice(&(*off as u32).to_le_bytes());
        }
        out.extend_from_slice(b"cue ");
        out.extend_from_slice(&(cue.len() as u32).to_le_bytes());
        out.extend_from_slice(&cue);
        let mut adtl = b"adtl".to_vec();
        for (i, (_, name)) in list.iter().enumerate() {
            let mut t = (i as u32 + 1).to_le_bytes().to_vec();
            t.extend_from_slice(name.as_bytes());
            t.push(0);
            adtl.extend_from_slice(b"labl");
            adtl.extend_from_slice(&(t.len() as u32).to_le_bytes());
            let odd = t.len() & 1 == 1;
            adtl.extend_from_slice(&t);
            if odd {
                adtl.push(0);
            }
        }
        out.extend_from_slice(b"LIST");
        out.extend_from_slice(&(adtl.len() as u32).to_le_bytes());
        out.extend_from_slice(&adtl);
    }
    let total = (out.len() - 8) as u32;
    out[4..8].copy_from_slice(&total.to_le_bytes());
    std::fs::write(path, out).map_err(|e| e.to_string())
}

#[cfg(test)]
mod cue_tests {
    #[test]
    fn segnalibri_wav_scritti_e_riletti() {
        let dir = std::env::temp_dir().join("sonora_cue_test.wav");
        let data = super::AudioData { sample_rate: 48000, channels: vec![vec![0.0; 4800]] };
        super::write_wav_f32(&dir, &data).unwrap();
        assert!(super::read_cue_markers(&dir).is_empty());
        super::write_cue_markers(&dir, &[(100, "Uno".into()), (2400, "Due".into())]).unwrap();
        assert_eq!(super::read_cue_markers(&dir), vec![(100, "Uno".to_string()), (2400, "Due".to_string())]);
        assert!(super::decode_file(&dir).is_ok());
        super::write_cue_markers(&dir, &[]).unwrap();
        assert!(super::read_cue_markers(&dir).is_empty());
    }
}
