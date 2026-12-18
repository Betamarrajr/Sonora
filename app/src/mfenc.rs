//! Codifica MP3 e AAC (M4A) con i codificatori di Windows (Media Foundation, inclusi in
//! Windows 10 e 11: nessuna libreria esterna né licenza aggiuntiva). Sugli altri sistemi la
//! codifica compressa non è disponibile.

use engine::AudioData;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    Mp3,
    Aac,
}

/// Bit rate accettati dai codificatori di Windows (kbit/s).
pub const MP3_RATES: [u32; 8] = [64, 80, 96, 128, 160, 192, 256, 320];
pub const AAC_RATES: [u32; 4] = [96, 128, 160, 192];

/// Codifica `data` in `path`. `kbps` è il bit rate (stereo o mono secondo i canali).
pub fn encode(path: &Path, data: &AudioData, codec: Codec, kbps: u32) -> Result<(), String> {
    let path = path.to_path_buf();
    let data = data.clone();
    // Thread proprio: Media Foundation vuole COM inizializzato in modalità multithread.
    std::thread::spawn(move || imp::encode(&path, &data, codec, kbps)).join().map_err(|_| "encoder panic".to_string())?
}

/// Tag ID3v2.3 (titolo, artista, album, anno) davanti al file MP3.
pub fn write_id3(path: &Path, title: &str, artist: &str, album: &str, year: &str) -> Result<(), String> {
    let body = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut frames = Vec::new();
    for (id, v) in [(b"TIT2", title), (b"TPE1", artist), (b"TALB", album), (b"TYER", year)] {
        if v.is_empty() {
            continue;
        }
        // Testo UTF-16 con BOM (codifica 1).
        let mut text = vec![1u8, 0xff, 0xfe];
        for u in v.encode_utf16() {
            text.extend_from_slice(&u.to_le_bytes());
        }
        frames.extend_from_slice(id);
        frames.extend_from_slice(&(text.len() as u32).to_be_bytes());
        frames.extend_from_slice(&[0, 0]);
        frames.extend_from_slice(&text);
    }
    if frames.is_empty() {
        return Ok(());
    }
    let n = frames.len() as u32;
    let size = [((n >> 21) & 0x7f) as u8, ((n >> 14) & 0x7f) as u8, ((n >> 7) & 0x7f) as u8, (n & 0x7f) as u8];
    let mut out = b"ID3\x03\x00\x00".to_vec();
    out.extend_from_slice(&size);
    out.extend_from_slice(&frames);
    out.extend_from_slice(&body);
    std::fs::write(path, out).map_err(|e| e.to_string())
}

#[cfg(windows)]
mod imp {
    use super::Codec;
    use engine::AudioData;
    use std::path::Path;
    use ::windows::Win32::Media::MediaFoundation::*;
    use ::windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
    use ::windows::core::{HSTRING, PCWSTR};

    pub fn encode(path: &Path, data: &AudioData, codec: Codec, kbps: u32) -> Result<(), String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let r = run(path, data, codec, kbps);
            CoUninitialize();
            r.map_err(|e| e.message().to_string())
        }
    }

    unsafe fn run(path: &Path, data: &AudioData, codec: Codec, kbps: u32) -> ::windows::core::Result<()> {
        unsafe {
            MFStartup((MF_SDK_VERSION << 16) | MF_API_VERSION, MFSTARTUP_FULL)?;
            let res = (|| {
                let ch = data.channels.len().clamp(1, 2) as u32;
                let sr = data.sample_rate;
                let mut attrs: Option<IMFAttributes> = None;
                MFCreateAttributes(&mut attrs, 1)?;
                let attrs = attrs.unwrap();
                attrs.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, if codec == Codec::Mp3 { &MFTranscodeContainerType_MP3 } else { &MFTranscodeContainerType_MPEG4 })?;
                let url = HSTRING::from(path.as_os_str());
                let writer = MFCreateSinkWriterFromURL(PCWSTR(url.as_ptr()), None, &attrs)?;
                let out = MFCreateMediaType()?;
                out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                out.SetGUID(&MF_MT_SUBTYPE, if codec == Codec::Mp3 { &MFAudioFormat_MP3 } else { &MFAudioFormat_AAC })?;
                out.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, sr)?;
                out.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, ch)?;
                out.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, kbps * 1000 / 8)?;
                if codec == Codec::Aac {
                    out.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                }
                let stream = writer.AddStream(&out)?;
                let inp = MFCreateMediaType()?;
                inp.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                inp.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
                inp.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, sr)?;
                inp.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, ch)?;
                inp.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                inp.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, ch * 2)?;
                inp.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, sr * ch * 2)?;
                writer.SetInputMediaType(stream, &inp, None)?;
                writer.BeginWriting()?;
                let frames = data.frames();
                let chunk = (sr as usize / 10).max(1);
                let mut pos = 0usize;
                while pos < frames {
                    let n = chunk.min(frames - pos);
                    let bytes = (n * ch as usize * 2) as u32;
                    let buf = MFCreateMemoryBuffer(bytes)?;
                    let mut p: *mut u8 = std::ptr::null_mut();
                    buf.Lock(&mut p, None, None)?;
                    let out16 = std::slice::from_raw_parts_mut(p as *mut i16, n * ch as usize);
                    for i in 0..n {
                        for c in 0..ch as usize {
                            let v = data.channels.get(c).or(data.channels.first()).map(|x| x[pos + i]).unwrap_or(0.0);
                            out16[i * ch as usize + c] = (v.clamp(-1.0, 1.0) * 32767.0) as i16;
                        }
                    }
                    buf.Unlock()?;
                    buf.SetCurrentLength(bytes)?;
                    let sample = MFCreateSample()?;
                    sample.AddBuffer(&buf)?;
                    sample.SetSampleTime((pos as i64 * 10_000_000) / sr as i64)?;
                    sample.SetSampleDuration((n as i64 * 10_000_000) / sr as i64)?;
                    writer.WriteSample(stream, &sample)?;
                    pos += n;
                }
                writer.Finalize()
            })();
            let _ = MFShutdown();
            res
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Codec;
    use engine::AudioData;
    use std::path::Path;

    pub fn encode(_path: &Path, _data: &AudioData, _codec: Codec, _kbps: u32) -> Result<(), String> {
        Err(engine::lang::tx("La codifica MP3 e AAC usa i codificatori di Windows: non è disponibile su questo sistema", "MP3 and AAC encoding uses the Windows encoders: not available on this system").into())
    }
}
