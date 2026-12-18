//! Decodifica dei fotogrammi di un filmato. Su Windows con Media Foundation (IMFSourceReader con
//! conversione in RGB32, inclusa in Windows 10 e 11: nessuna libreria esterna). Sugli altri
//! sistemi solo un filmato di prova sintetico (variabile d'ambiente SONORA_FAKE_MOVIE), per i
//! test e le prove a schermo su Linux.
//!
//! Il modulo usa solo `std` e `windows` (si può verificare da solo per il target Windows).

use std::path::Path;

/// Dati del file: durata (s), frequenza fotogrammi, dimensioni.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Probe {
    pub duration: f64,
    pub fps: f64,
    pub width: u32,
    pub height: u32,
}

/// Fotogramma decodificato in RGBA (8 bit, non premoltiplicato).
#[derive(Clone, Debug)]
pub struct Frame {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

impl Frame {
    /// Riduzione (media dei pixel) entro `max_w` × `max_h`, mantenendo le proporzioni.
    pub fn downscale(&self, max_w: u32, max_h: u32) -> Frame {
        let k = (max_w as f64 / self.w.max(1) as f64).min(max_h as f64 / self.h.max(1) as f64);
        if k >= 1.0 || self.w == 0 || self.h == 0 {
            return self.clone();
        }
        let nw = ((self.w as f64 * k).round() as u32).max(1);
        let nh = ((self.h as f64 * k).round() as u32).max(1);
        let mut out = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..nh {
            let y0 = (y as u64 * self.h as u64 / nh as u64) as u32;
            let y1 = (((y + 1) as u64 * self.h as u64 / nh as u64) as u32).max(y0 + 1).min(self.h);
            for x in 0..nw {
                let x0 = (x as u64 * self.w as u64 / nw as u64) as u32;
                let x1 = (((x + 1) as u64 * self.w as u64 / nw as u64) as u32).max(x0 + 1).min(self.w);
                // Al massimo 4×4 campioni per pixel: basta per le miniature.
                let sx = ((x1 - x0) / 4).max(1);
                let sy = ((y1 - y0) / 4).max(1);
                let mut acc = [0u32; 4];
                let mut n = 0u32;
                let mut yy = y0;
                while yy < y1 {
                    let mut xx = x0;
                    while xx < x1 {
                        let i = ((yy * self.w + xx) * 4) as usize;
                        for c in 0..4 {
                            acc[c] += self.rgba[i + c] as u32;
                        }
                        n += 1;
                        xx += sx;
                    }
                    yy += sy;
                }
                let o = ((y * nw + x) * 4) as usize;
                for c in 0..4 {
                    out[o + c] = (acc[c] / n.max(1)) as u8;
                }
            }
        }
        Frame { w: nw, h: nh, rgba: out }
    }
}

/// Lettore di un file: va usato sempre nello stesso thread (COM).
pub struct Reader {
    inner: imp::Reader,
}

impl Reader {
    pub fn open(path: &Path) -> Result<(Reader, Probe), String> {
        let (inner, p) = imp::Reader::open(path)?;
        Ok((Reader { inner }, p))
    }

    /// Fotogramma visibile al tempo del filmato `t` (s).
    pub fn frame_at(&mut self, t: f64) -> Result<Frame, String> {
        self.inner.frame_at(t)
    }
}

/// Filmato sintetico (solo fuori da Windows): barre colorate, una barra bianca che scorre e il
/// numero del fotogramma in binario, così ogni fotogramma è diverso.
#[allow(dead_code)]
pub fn synthetic_frame(n: u64, w: u32, h: u32) -> Frame {
    const BARS: [[u8; 3]; 7] = [[192, 192, 192], [192, 192, 0], [0, 192, 192], [0, 192, 0], [192, 0, 192], [192, 0, 0], [0, 0, 192]];
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let pos = (n * 7 % w.max(1) as u64) as u32;
    for y in 0..h {
        for x in 0..w {
            let mut c = BARS[(x * 7 / w.max(1)).min(6) as usize];
            if x.abs_diff(pos) < (w / 40).max(1) {
                c = [255, 255, 255];
            }
            if y > h * 3 / 4 {
                let bit = x * 16 / w.max(1);
                c = if (n >> (15 - bit)) & 1 == 1 { [255, 255, 255] } else { [16, 16, 16] };
            }
            let i = ((y * w + x) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    Frame { w, h, rgba }
}

#[cfg(windows)]
mod imp {
    use super::{Frame, Probe};
    use ::windows::Win32::Media::MediaFoundation::*;
    use ::windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use ::windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
    use ::windows::core::{GUID, HSTRING};
    use std::path::Path;

    const STREAM: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

    pub struct Reader {
        reader: IMFSourceReader,
        w: u32,
        h: u32,
        stride: i32,
        fps: f64,
        /// Ultimo campione decodificato (tempo in unità da 100 ns) e il suo fotogramma.
        last: Option<(i64, Frame)>,
        eos: bool,
    }

    fn err(e: ::windows::core::Error) -> String {
        format!("Media Foundation: {}", e.message())
    }

    impl Reader {
        pub fn open(path: &Path) -> Result<(Reader, Probe), String> {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                MFStartup((MF_SDK_VERSION << 16) | MF_API_VERSION, MFSTARTUP_FULL).map_err(err)?;
                let r = Self::create(path);
                if r.is_err() {
                    let _ = MFShutdown();
                    CoUninitialize();
                }
                r.map_err(err)
            }
        }

        unsafe fn create(path: &Path) -> ::windows::core::Result<(Reader, Probe)> {
            unsafe {
                let mut attrs: Option<IMFAttributes> = None;
                MFCreateAttributes(&mut attrs, 2)?;
                let attrs = attrs.ok_or_else(::windows::core::Error::empty)?;
                // Conversione YUV → RGB32 nel lettore.
                attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
                let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), &attrs)?;
                // Solo il video: l'audio del filmato si legge altrove.
                reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
                reader.SetStreamSelection(STREAM, true)?;
                let native = reader.GetNativeMediaType(STREAM, 0)?;
                let rate = native.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(0);
                let (num, den) = ((rate >> 32) as u32, rate as u32);
                let fps = if num > 0 && den > 0 { num as f64 / den as f64 } else { 25.0 };
                let mt = MFCreateMediaType()?;
                mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
                reader.SetCurrentMediaType(STREAM, None, &mt)?;
                let cur = reader.GetCurrentMediaType(STREAM)?;
                let size = cur.GetUINT64(&MF_MT_FRAME_SIZE)?;
                let (w, h) = ((size >> 32) as u32, size as u32);
                let stride = cur.GetUINT32(&MF_MT_DEFAULT_STRIDE).map(|s| s as i32).unwrap_or((w * 4) as i32);
                let pv = reader.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)?;
                let dur = u64::try_from(&pv).unwrap_or(0);
                let probe = Probe { duration: dur as f64 / 1e7, fps, width: w, height: h };
                Ok((Reader { reader, w, h, stride, fps, last: None, eos: false }, probe))
            }
        }

        fn seek(&mut self, ts: i64) -> Result<(), String> {
            let pv = PROPVARIANT::from(ts.max(0));
            unsafe { self.reader.SetCurrentPosition(&GUID::zeroed(), &pv).map_err(err)? };
            self.last = None;
            self.eos = false;
            Ok(())
        }

        /// Prossimo campione: (tempo, fotogramma), None a fine file.
        fn read(&mut self) -> Result<Option<(i64, Frame)>, String> {
            if self.eos {
                return Ok(None);
            }
            loop {
                let mut flags = 0u32;
                let mut ts = 0i64;
                let mut sample: Option<IMFSample> = None;
                unsafe { self.reader.ReadSample(STREAM, 0, None, Some(&mut flags), Some(&mut ts), Some(&mut sample)).map_err(err)? };
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    self.eos = true;
                    return Ok(None);
                }
                let Some(sample) = sample else { continue };
                return Ok(Some((ts, self.convert(&sample)?)));
            }
        }

        fn convert(&self, sample: &IMFSample) -> Result<Frame, String> {
            unsafe {
                let buf = sample.ConvertToContiguousBuffer().map_err(err)?;
                let mut p: *mut u8 = std::ptr::null_mut();
                let mut len = 0u32;
                buf.Lock(&mut p, None, Some(&mut len)).map_err(err)?;
                let data = std::slice::from_raw_parts(p, len as usize);
                let (w, h) = (self.w as usize, self.h as usize);
                let pitch = self.stride.unsigned_abs() as usize;
                let mut rgba = vec![255u8; w * h * 4];
                if pitch >= w * 4 && data.len() >= pitch * h {
                    for y in 0..h {
                        // Passo negativo: immagine dal basso verso l'alto.
                        let sy = if self.stride < 0 { h - 1 - y } else { y };
                        let row = &data[sy * pitch..sy * pitch + w * 4];
                        let out = &mut rgba[y * w * 4..(y + 1) * w * 4];
                        for x in 0..w {
                            // BGRX → RGBA.
                            out[x * 4] = row[x * 4 + 2];
                            out[x * 4 + 1] = row[x * 4 + 1];
                            out[x * 4 + 2] = row[x * 4];
                        }
                    }
                }
                let _ = buf.Unlock();
                Ok(Frame { w: self.w, h: self.h, rgba })
            }
        }

        pub fn frame_at(&mut self, t: f64) -> Result<Frame, String> {
            let fd = (1e7 / self.fps.max(1.0)) as i64;
            let target = (t.max(0.0) * 1e7) as i64;
            // Stesso fotogramma dell'ultima lettura.
            if let Some((ts, f)) = &self.last {
                if (*ts - fd / 2..*ts + fd / 2).contains(&target) {
                    return Ok(f.clone());
                }
            }
            // In avanti di poco (riproduzione): si continua a leggere, altrimenti si salta.
            let near = self.last.as_ref().is_some_and(|(ts, _)| target > *ts && target - *ts < 10_000_000);
            if !near {
                self.seek(target)?;
            }
            let mut prev = self.last.take();
            loop {
                match self.read()? {
                    Some((ts, f)) => {
                        if ts > target + fd / 2 {
                            // Oltre: si mostra il precedente (se c'è).
                            let pick = prev.take().unwrap_or((ts, f));
                            let out = pick.1.clone();
                            self.last = Some(pick);
                            return Ok(out);
                        }
                        if ts + fd / 2 > target {
                            let out = f.clone();
                            self.last = Some((ts, f));
                            return Ok(out);
                        }
                        prev = Some((ts, f));
                    }
                    None => {
                        // Fine del file: l'ultimo fotogramma letto.
                        return match prev {
                            Some((ts, f)) => {
                                let out = f.clone();
                                self.last = Some((ts, f));
                                Ok(out)
                            }
                            None => Err("Media Foundation: nessun fotogramma".into()),
                        };
                    }
                }
            }
        }
    }

    impl Drop for Reader {
        fn drop(&mut self) {
            unsafe {
                let _ = MFShutdown();
                CoUninitialize();
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{Frame, Probe, synthetic_frame};
    use std::path::Path;

    /// Fuori da Windows: solo il filmato di prova (SONORA_FAKE_MOVIE), 60 s a 25 fps, 320×180.
    pub struct Reader {
        p: Probe,
    }

    impl Reader {
        pub fn open(path: &Path) -> Result<(Reader, Probe), String> {
            if std::env::var_os("SONORA_FAKE_MOVIE").is_none() || !path.exists() {
                return Err(engine::lang::tx("I filmati si possono aprire solo su Windows (Media Foundation).", "Movies can only be opened on Windows (Media Foundation).").into());
            }
            let p = Probe { duration: 60.0, fps: 25.0, width: 320, height: 180 };
            Ok((Reader { p }, p))
        }

        pub fn frame_at(&mut self, t: f64) -> Result<Frame, String> {
            let n = (t.max(0.0) * self.p.fps + 1e-6).floor() as u64;
            Ok(synthetic_frame(n, self.p.width, self.p.height))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn riduzione_mantiene_proporzioni() {
        let f = synthetic_frame(3, 320, 180);
        let s = f.downscale(64, 64);
        assert_eq!((s.w, s.h), (64, 36));
        assert_eq!(s.rgba.len(), 64 * 36 * 4);
        // Nessun ingrandimento.
        let s = f.downscale(1000, 1000);
        assert_eq!((s.w, s.h), (320, 180));
        // Colori medi plausibili (prima barra grigia in alto a sinistra).
        let s = f.downscale(32, 18);
        assert!(s.rgba[0] > 150 && s.rgba[3] == 255);
    }

    #[test]
    fn fotogrammi_sintetici_diversi() {
        assert_ne!(synthetic_frame(1, 64, 36).rgba, synthetic_frame(2, 64, 36).rgba);
    }
}
