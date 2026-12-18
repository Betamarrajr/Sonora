//! Separazione neurale opzionale per lo Stem Splitter con i pesi pubblici di **Spleeter**
//! (Deezer, codice e modelli preaddestrati con licenza MIT: README/LICENSE del progetto e
//! articolo JOSS 10.21105/joss.02154). I pesi **non** sono inclusi in Sonora: l'utente
//! scarica dalla pagina Releases di `deezer/spleeter` l'archivio `2stems`, `4stems` o
//! `5stems`, lo estrae e indica la cartella (`model.index` + `model.data-00000-of-00001`).
//!
//! Inferenza in Rust puro, senza dipendenze: si legge il checkpoint TensorFlow (tabella
//! SSTable dell'indice + tensori float32) e si esegue la U-Net di Spleeter
//! (`spleeter/model/functions/unet.py`): 6 convoluzioni 5×5 passo 2 con BatchNorm ed ELU,
//! 6 convoluzioni trasposte con ELU e BatchNorm e connessioni a salto sulle uscite grezze
//! dell'encoder, convoluzione finale 4×4 dilatata 2 con sigmoide (softmax tra gli
//! strumenti nel modello a 5, `softmax_unet`); la maschera moltiplica lo spettro d'ampiezza. STFT 4096/1024 a 44,1 kHz, 1024 bin, blocchi di 512 fotogrammi,
//! maschere di rapporto con esponente 2 (come `separation_exponent` di Spleeter); sopra i
//! 1024 bin la maschera si estende con la media del fotogramma, così gli stem sommati
//! ricostruiscono il segnale.

use std::collections::HashMap;
use std::path::Path;

use crate::audiofile::AudioData;

const SR: u32 = 44100;
const NFFT: usize = 4096;
const HOP: usize = 1024;
const F: usize = 1024;
const T: usize = 512;
const BN_EPS: f32 = 1e-3;

/// Nomi degli strumenti nell'ordine dei modelli pubblici.
pub fn stem_names(n: usize) -> &'static [&'static str] {
    match n {
        2 => &["vocals", "accompaniment"],
        5 => &["vocals", "piano", "drums", "bass", "other"],
        _ => &["vocals", "drums", "bass", "other"],
    }
}

// ── Lettura del checkpoint TensorFlow ───────────────────────────────────────

fn varint(b: &[u8], i: &mut usize) -> Result<u64, String> {
    let mut r = 0u64;
    let mut s = 0;
    loop {
        let c = *b.get(*i).ok_or("varint fuori dai limiti")?;
        *i += 1;
        r |= ((c & 0x7f) as u64) << s;
        s += 7;
        if c < 0x80 {
            return Ok(r);
        }
        if s > 63 {
            return Err("varint troppo lungo".into());
        }
    }
}

/// Voci di un blocco SSTable (chiavi con prefisso condiviso).
fn sst_block(d: &[u8], off: usize, size: usize) -> Result<Vec<(Vec<u8>, Vec<u8>)>, String> {
    let b = d.get(off..off + size).ok_or("blocco fuori dal file")?;
    if d.get(off + size) != Some(&0) {
        return Err("blocco compresso non supportato".into());
    }
    let nres = u32::from_le_bytes(b[b.len() - 4..].try_into().unwrap()) as usize;
    let end = b.len() - 4 - 4 * nres;
    let mut i = 0;
    let mut key: Vec<u8> = Vec::new();
    let mut out = Vec::new();
    while i < end {
        let sh = varint(b, &mut i)? as usize;
        let ns = varint(b, &mut i)? as usize;
        let vl = varint(b, &mut i)? as usize;
        key.truncate(sh);
        key.extend_from_slice(&b[i..i + ns]);
        i += ns;
        out.push((key.clone(), b[i..i + vl].to_vec()));
        i += vl;
    }
    Ok(out)
}

/// Campi di un messaggio protobuf: (numero, varint o byte).
fn pb(b: &[u8]) -> Result<Vec<(u64, u64, Vec<u8>)>, String> {
    let mut i = 0;
    let mut out = Vec::new();
    while i < b.len() {
        let t = varint(b, &mut i)?;
        let (fnum, wt) = (t >> 3, t & 7);
        match wt {
            0 => out.push((fnum, varint(b, &mut i)?, Vec::new())),
            2 => {
                let l = varint(b, &mut i)? as usize;
                out.push((fnum, 0, b.get(i..i + l).ok_or("campo troncato")?.to_vec()));
                i += l;
            }
            5 => i += 4,
            1 => i += 8,
            _ => return Err("tipo protobuf non supportato".into()),
        }
    }
    Ok(out)
}

struct Tensor {
    shape: Vec<usize>,
    data: Vec<f32>,
}

fn load_checkpoint(dir: &Path) -> Result<HashMap<String, Tensor>, String> {
    let idx = std::fs::read(dir.join("model.index")).map_err(|e| format!("model.index: {e}"))?;
    let dat = std::fs::read(dir.join("model.data-00000-of-00001")).map_err(|e| format!("model.data: {e}"))?;
    if idx.len() < 48 {
        return Err("indice troppo corto".into());
    }
    let foot = &idx[idx.len() - 48..];
    let mut i = 0;
    let _mo = varint(foot, &mut i)?;
    let _ms = varint(foot, &mut i)?;
    let io = varint(foot, &mut i)? as usize;
    let is = varint(foot, &mut i)? as usize;
    let mut out = HashMap::new();
    for (_, h) in sst_block(&idx, io, is)? {
        let mut j = 0;
        let o = varint(&h, &mut j)? as usize;
        let s = varint(&h, &mut j)? as usize;
        for (key, val) in sst_block(&idx, o, s)? {
            if key.is_empty() {
                continue;
            }
            let name = String::from_utf8_lossy(&key).to_string();
            // si tengono solo i pesi della rete (non gli stati di Adam)
            if name.contains("Adam") || name.contains("beta1_power") || name.contains("beta2_power") {
                continue;
            }
            let f = pb(&val)?;
            let dtype = f.iter().find(|x| x.0 == 1).map(|x| x.1).unwrap_or(0);
            if dtype != 1 {
                continue; // solo float32
            }
            let mut shape = Vec::new();
            if let Some(sh) = f.iter().find(|x| x.0 == 2) {
                for dim in pb(&sh.2)?.into_iter().filter(|x| x.0 == 2) {
                    let size = pb(&dim.2)?.into_iter().find(|x| x.0 == 1).map(|x| x.1).unwrap_or(0);
                    shape.push(size as usize);
                }
            }
            let off = f.iter().find(|x| x.0 == 4).map(|x| x.1).unwrap_or(0) as usize;
            let size = f.iter().find(|x| x.0 == 5).map(|x| x.1).unwrap_or(0) as usize;
            let raw = dat.get(off..off + size).ok_or_else(|| format!("{name}: fuori dal file dei dati"))?;
            let data = raw.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
            out.insert(name, Tensor { shape, data });
        }
    }
    Ok(out)
}

// ── Strati della U-Net ──────────────────────────────────────────────────────

/// Mappa di caratteristiche [altezza = tempo][larghezza = frequenza][canali].
#[derive(Clone)]
struct Map {
    h: usize,
    w: usize,
    c: usize,
    d: Vec<f32>,
}

impl Map {
    fn new(h: usize, w: usize, c: usize) -> Self {
        Map { h, w, c, d: vec![0.0; h * w * c] }
    }
    #[inline]
    fn px(&self, y: usize, x: usize) -> &[f32] {
        let o = (y * self.w + x) * self.c;
        &self.d[o..o + self.c]
    }
}

struct Conv {
    k: usize,
    cin: usize,
    cout: usize,
    w: Vec<f32>,
    b: Vec<f32>,
}

struct Bn {
    scale: Vec<f32>,
    shift: Vec<f32>,
}

struct UNet {
    enc: Vec<(Conv, Bn)>,
    dec: Vec<(Conv, Bn)>,
    last: Conv,
}

fn sfx(base: &str, i: usize) -> String {
    if i == 0 { base.to_string() } else { format!("{base}_{i}") }
}

fn take(t: &mut HashMap<String, Tensor>, n: &str) -> Result<Tensor, String> {
    t.remove(n).ok_or_else(|| format!("tensore mancante: {n}"))
}

fn conv(t: &mut HashMap<String, Tensor>, name: &str) -> Result<Conv, String> {
    let k = take(t, &format!("{name}/kernel"))?;
    let b = take(t, &format!("{name}/bias"))?;
    if k.shape.len() != 4 {
        return Err(format!("{name}: forma inattesa"));
    }
    Ok(Conv { k: k.shape[0], cin: k.shape[2], cout: k.shape[3], w: k.data, b: b.data })
}

fn bn(t: &mut HashMap<String, Tensor>, name: &str) -> Result<Bn, String> {
    let g = take(t, &format!("{name}/gamma"))?.data;
    let be = take(t, &format!("{name}/beta"))?.data;
    let m = take(t, &format!("{name}/moving_mean"))?.data;
    let v = take(t, &format!("{name}/moving_variance"))?.data;
    let scale: Vec<f32> = g.iter().zip(&v).map(|(g, v)| g / (v + BN_EPS).sqrt()).collect();
    let shift = be.iter().zip(&m).zip(&scale).map(|((b, m), s)| b - m * s).collect();
    Ok(Bn { scale, shift })
}

#[inline]
fn elu(x: f32) -> f32 {
    if x > 0.0 { x } else { x.exp() - 1.0 }
}

fn threads() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 16)
}

/// Esegue `f(riga, uscita_riga)` in parallelo sulle righe di `out`.
fn par_rows(out: &mut Map, f: &(dyn Fn(usize, &mut [f32]) + Sync)) {
    let row = out.w * out.c;
    let n = threads();
    let per = out.h.div_ceil(n).max(1);
    std::thread::scope(|s| {
        for (ci, chunk) in out.d.chunks_mut(row * per).enumerate() {
            s.spawn(move || {
                for (k, r) in chunk.chunks_mut(row).enumerate() {
                    f(ci * per + k, r);
                }
            });
        }
    });
}

/// Convoluzione 2D «same» con passo `st` e dilatazione `dil` (correlazione, come TF).
fn conv2d(inp: &Map, cv: &Conv, st: usize, dil: usize) -> Map {
    let oh = inp.h.div_ceil(st);
    let ow = inp.w.div_ceil(st);
    let ke = (cv.k - 1) * dil + 1;
    let pt = ((oh - 1) * st + ke).saturating_sub(inp.h) / 2;
    let pl = ((ow - 1) * st + ke).saturating_sub(inp.w) / 2;
    let mut out = Map::new(oh, ow, cv.cout);
    let (k, cin, cout) = (cv.k, cv.cin, cv.cout);
    par_rows(&mut out, &|y, row| {
        for x in 0..ow {
            let acc = &mut row[x * cout..(x + 1) * cout];
            acc.copy_from_slice(&cv.b);
            for ky in 0..k {
                let iy = (y * st + ky * dil) as isize - pt as isize;
                if iy < 0 || iy >= inp.h as isize {
                    continue;
                }
                for kx in 0..k {
                    let ix = (x * st + kx * dil) as isize - pl as isize;
                    if ix < 0 || ix >= inp.w as isize {
                        continue;
                    }
                    let px = inp.px(iy as usize, ix as usize);
                    let wb = &cv.w[(ky * k + kx) * cin * cout..];
                    for (i, &v) in px.iter().enumerate() {
                        if v == 0.0 {
                            continue;
                        }
                        let w = &wb[i * cout..(i + 1) * cout];
                        for (a, &ww) in acc.iter_mut().zip(w) {
                            *a += v * ww;
                        }
                    }
                }
            }
        }
    });
    out
}

/// Convoluzione trasposta 5×5 passo 2 «same» (uscita doppia). Kernel TF [k][k][out][in].
fn deconv2d(inp: &Map, cv: &Conv) -> Map {
    // per la trasposta il kernel è [k, k, out, in]: `cin` del tensore = canali d'uscita
    let (k, cout, cin) = (cv.k, cv.cin, cv.cout);
    let (oh, ow) = (inp.h * 2, inp.w * 2);
    let pt = ((inp.h - 1) * 2 + k).saturating_sub(oh) / 2;
    let pl = ((inp.w - 1) * 2 + k).saturating_sub(ow) / 2;
    let mut out = Map::new(oh, ow, cout);
    par_rows(&mut out, &|oy, row| {
        for ox in 0..ow {
            let acc = &mut row[ox * cout..(ox + 1) * cout];
            acc.copy_from_slice(&cv.b);
            for ky in 0..k {
                let ny = oy as isize + pt as isize - ky as isize;
                if ny < 0 || ny % 2 != 0 || (ny / 2) as usize >= inp.h {
                    continue;
                }
                for kx in 0..k {
                    let nx = ox as isize + pl as isize - kx as isize;
                    if nx < 0 || nx % 2 != 0 || (nx / 2) as usize >= inp.w {
                        continue;
                    }
                    let px = inp.px((ny / 2) as usize, (nx / 2) as usize);
                    let wb = &cv.w[(ky * k + kx) * cout * cin..];
                    for (o, a) in acc.iter_mut().enumerate() {
                        let w = &wb[o * cin..(o + 1) * cin];
                        let mut s = 0.0;
                        for (&v, &ww) in px.iter().zip(w) {
                            s += v * ww;
                        }
                        *a += s;
                    }
                }
            }
        }
    });
    out
}

fn bn_elu(m: &mut Map, b: &Bn, elu_first: bool) {
    let c = m.c;
    for px in m.d.chunks_mut(c) {
        for (j, v) in px.iter_mut().enumerate() {
            *v = if elu_first { elu(*v) * b.scale[j] + b.shift[j] } else { elu(*v * b.scale[j] + b.shift[j]) };
        }
    }
}

fn concat(a: &Map, b: &Map) -> Map {
    let mut o = Map::new(a.h, a.w, a.c + b.c);
    for y in 0..a.h {
        for x in 0..a.w {
            let base = (y * a.w + x) * o.c;
            o.d[base..base + a.c].copy_from_slice(a.px(y, x));
            o.d[base + a.c..base + o.c].copy_from_slice(b.px(y, x));
        }
    }
    o
}

impl UNet {
    /// Logit della maschera dello strumento (uscita della convoluzione finale).
    fn run(&self, x: &Map) -> Map {
        // encoder: conv → BN → ELU; si conservano le uscite grezze per i salti
        let mut raw: Vec<Map> = Vec::with_capacity(6);
        let mut h = x.clone();
        for (cv, b) in &self.enc {
            let c = conv2d(&h, cv, 2, 1);
            let mut a = c.clone();
            bn_elu(&mut a, b, false);
            raw.push(c);
            h = a;
        }
        // decoder: deconv → ELU → BN, concatenato con l'uscita grezza dell'encoder
        let mut d = raw[5].clone();
        for (n, (cv, b)) in self.dec.iter().enumerate() {
            let mut u = deconv2d(&d, cv);
            bn_elu(&mut u, b, true);
            d = if n < 5 { concat(&raw[4 - n], &u) } else { u };
        }
        conv2d(&d, &self.last, 1, 2)
    }
}

/// Modello Spleeter caricato (2, 4 o 5 strumenti).
pub struct SpleeterModel {
    nets: Vec<UNet>,
}

impl SpleeterModel {
    pub fn load(dir: &Path) -> Result<Self, String> {
        let mut t = load_checkpoint(dir)?;
        let n = (0..)
            .take_while(|s| t.contains_key(&format!("{}/kernel", sfx("conv2d", s * 7 + 6))))
            .count();
        if !matches!(n, 2 | 4 | 5) {
            return Err(format!("checkpoint non riconosciuto ({n} reti)"));
        }
        let mut nets = Vec::with_capacity(n);
        for s in 0..n {
            let mut enc = Vec::new();
            for k in 0..6 {
                enc.push((conv(&mut t, &sfx("conv2d", s * 7 + k))?, bn(&mut t, &sfx("batch_normalization", s * 12 + k))?));
            }
            let mut dec = Vec::new();
            for k in 0..6 {
                dec.push((conv(&mut t, &sfx("conv2d_transpose", s * 6 + k))?, bn(&mut t, &sfx("batch_normalization", s * 12 + 6 + k))?));
            }
            let last = conv(&mut t, &sfx("conv2d", s * 7 + 6))?;
            nets.push(UNet { enc, dec, last });
        }
        Ok(SpleeterModel { nets })
    }

    pub fn stems(&self) -> usize {
        self.nets.len()
    }

    /// Separa `data` negli strumenti del modello (ordine di [`stem_names`]).
    /// Gli stem hanno la frequenza di campionamento e la lunghezza dell'originale e la
    /// loro somma ricostruisce il segnale (l'ultimo è il residuo).
    pub fn separate(&self, data: &AudioData) -> Vec<AudioData> {
        self.separate_with(data, T, F)
    }

    /// Come `separate`, con blocco temporale e numero di bin scelti (prove veloci).
    pub fn separate_with(&self, data: &AudioData, tlen: usize, fbins: usize) -> Vec<AudioData> {
        let ns = self.nets.len();
        let len = data.frames();
        let src_sr = data.sample_rate.max(1);
        // stereo a 44,1 kHz
        let st: Vec<Vec<f32>> = (0..2)
            .map(|c| {
                let ch = data.channels.get(c).or_else(|| data.channels.first()).cloned().unwrap_or_default();
                resample(&ch, src_sr, SR)
            })
            .collect();
        let n44 = st[0].len();
        // STFT con NFFT campioni di silenzio iniziale (come Spleeter)
        let total = NFFT + n44 + NFFT;
        let frames = (total - NFFT) / HOP + 1;
        let bins = NFFT / 2 + 1;
        let win: Vec<f32> = (0..NFFT).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / NFFT as f32).cos()).collect();
        let mut planner = rustfft::FftPlanner::<f32>::new();
        let fwd = planner.plan_fft_forward(NFFT);
        let inv = planner.plan_fft_inverse(NFFT);
        use rustfft::num_complex::Complex;
        let mut spec = vec![vec![Complex::new(0.0f32, 0.0); frames * bins]; 2];
        for c in 0..2 {
            let mut buf = vec![Complex::new(0.0f32, 0.0); NFFT];
            for t in 0..frames {
                for (i, b) in buf.iter_mut().enumerate() {
                    let s = (t * HOP + i) as isize - NFFT as isize;
                    let v = if s >= 0 && (s as usize) < n44 { st[c][s as usize] } else { 0.0 };
                    *b = Complex::new(v * win[i], 0.0);
                }
                fwd.process(&mut buf);
                spec[c][t * bins..(t + 1) * bins].copy_from_slice(&buf[..bins]);
            }
        }
        // stime d'ampiezza di ogni strumento, a blocchi di `tlen` fotogrammi
        let fb = fbins.min(bins);
        let mut est = vec![vec![0.0f32; frames * fb * 2]; ns];
        let mut t0 = 0;
        while t0 < frames {
            let mut x = Map::new(tlen, fb, 2);
            for t in 0..tlen.min(frames - t0) {
                for f in 0..fb {
                    for c in 0..2 {
                        x.d[(t * fb + f) * 2 + c] = spec[c][(t0 + t) * bins + f].norm();
                    }
                }
            }
            let mut logits: Vec<Map> = self.nets.iter().map(|net| net.run(&x)).collect();
            // maschere: sigmoide per strumento (modelli a 2 e 4, `unet`), softmax tra gli
            // strumenti per il modello a 5 (`softmax_unet` di Spleeter)
            if ns == 5 {
                for j in 0..x.d.len() {
                    let mx = logits.iter().map(|m| m.d[j]).fold(f32::MIN, f32::max);
                    let sum: f32 = logits.iter().map(|m| (m.d[j] - mx).exp()).sum();
                    for m in logits.iter_mut() {
                        m.d[j] = (m.d[j] - mx).exp() / sum * x.d[j];
                    }
                }
            } else {
                for m in logits.iter_mut() {
                    for (v, &xi) in m.d.iter_mut().zip(&x.d) {
                        *v = xi / (1.0 + (-*v).exp());
                    }
                }
            }
            for (s, y) in logits.iter().enumerate() {
                for t in 0..tlen.min(frames - t0) {
                    let o = ((t0 + t) * fb) * 2;
                    est[s][o..o + fb * 2].copy_from_slice(&y.d[t * fb * 2..(t + 1) * fb * 2]);
                }
            }
            t0 += tlen;
        }
        // maschere di rapporto (esponente 2), estese sopra `fb` con la media del fotogramma
        let mut outs: Vec<[Vec<f32>; 2]> = (0..ns).map(|_| [vec![0.0; total], vec![0.0; total]]).collect();
        let mut wsum = vec![0.0f32; total];
        for t in 0..frames {
            for i in 0..NFFT {
                wsum[t * HOP + i] += win[i] * win[i];
            }
        }
        let mut buf = vec![Complex::new(0.0f32, 0.0); NFFT];
        let mut mask = vec![0.0f32; ns * bins];
        for c in 0..2 {
            for t in 0..frames {
                for f in 0..fb {
                    let mut sum = 1e-10f32;
                    for s in 0..ns {
                        let e = est[s][(t * fb + f) * 2 + c];
                        sum += e * e;
                    }
                    for s in 0..ns {
                        let e = est[s][(t * fb + f) * 2 + c];
                        mask[s * bins + f] = (e * e + 1e-10 / ns as f32) / sum;
                    }
                }
                for s in 0..ns {
                    let mean = mask[s * bins..s * bins + fb].iter().sum::<f32>() / fb as f32;
                    for f in fb..bins {
                        mask[s * bins + f] = mean;
                    }
                }
                for s in 0..ns {
                    for f in 0..bins {
                        buf[f] = spec[c][t * bins + f] * mask[s * bins + f];
                    }
                    for f in bins..NFFT {
                        buf[f] = buf[NFFT - f].conj();
                    }
                    inv.process(&mut buf);
                    let o = &mut outs[s][c];
                    for i in 0..NFFT {
                        o[t * HOP + i] += buf[i].re / NFFT as f32 * win[i];
                    }
                }
            }
        }
        // normalizzazione, ritaglio, ritorno alla frequenza originale
        let nch = data.channels.len().max(1);
        let mut res: Vec<AudioData> = Vec::with_capacity(ns);
        for s in 0..ns {
            let mut chans = Vec::with_capacity(nch);
            for c in 0..nch.min(2) {
                let o = &outs[s][c];
                let v: Vec<f32> = (0..n44).map(|i| {
                    let w = wsum[i + NFFT];
                    if w > 1e-6 { o[i + NFFT] / w } else { 0.0 }
                }).collect();
                let mut back = resample(&v, SR, src_sr);
                back.resize(len, 0.0);
                chans.push(back);
            }
            while chans.len() < nch {
                chans.push(chans[0].clone());
            }
            res.push(AudioData { sample_rate: src_sr, channels: chans });
        }
        // l'ultimo stem è il residuo: la somma ricostruisce esattamente l'originale
        if ns > 1 {
            for c in 0..nch {
                for i in 0..len {
                    let others: f32 = (0..ns - 1).map(|s| res[s].channels[c][i]).sum();
                    res[ns - 1].channels[c][i] = data.channels[c][i] - others;
                }
            }
        }
        res
    }
}

/// Ricampionamento cubico (Catmull-Rom) da `from` a `to` Hz.
fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || x.is_empty() {
        return x.to_vec();
    }
    let ratio = from as f64 / to as f64;
    let n = ((x.len() as f64) / ratio).round() as usize;
    let at = |i: isize| -> f32 { x[i.clamp(0, x.len() as isize - 1) as usize] };
    (0..n)
        .map(|k| {
            let p = k as f64 * ratio;
            let i = p.floor() as isize;
            let t = (p - i as f64) as f32;
            let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
            b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
        })
        .collect()
}
