//! Rendering offline ed esportazione WAV.

use crate::audiofile::AudioData;
use crate::engine::{Command, Engine};
use crate::model::Project;
use crate::plugin::PluginProcessor;
use std::path::Path;
use std::sync::Arc;

/// Esegue il rendering del progetto dall'inizio alla fine dell'ultima regione,
/// più `tail_secs` di coda. Il ciclo viene ignorato. Restituisce stereo interleaved.
pub fn render_project(project: &Project, sample_rate: u32, tail_secs: f32) -> Vec<f32> {
    render_project_with(project, sample_rate, tail_secs, Vec::new())
}

/// Come `render_project`, con istanze di plug-in già pronte: (uid, processore).
pub fn render_project_with(project: &Project, sample_rate: u32, tail_secs: f32, plugins: Vec<(u64, Box<dyn PluginProcessor>)>) -> Vec<f32> {
    render_project_full(project, sample_rate, tail_secs, plugins, Vec::new())
}

/// Rendering completo: plug-in e audio dei file del progetto.
pub fn render_project_full(project: &Project, sample_rate: u32, tail_secs: f32, plugins: Vec<(u64, Box<dyn PluginProcessor>)>, audio: Vec<(u64, Arc<AudioData>)>) -> Vec<f32> {
    let mut p = project.clone();
    p.loop_enabled = false;
    p.metronome = false;
    let secs = p.tick_to_seconds(p.end_tick() as f64) as f32 + tail_secs;
    let frames = (secs * sample_rate as f32).ceil() as usize;
    p.varispeed.on = false;
    let mut engine = Engine::new(sample_rate as f32, Arc::new(p));
    for (uid, processor) in plugins {
        engine.handle(Command::SetPlugin { uid, processor: Some(processor) });
    }
    for (id, data) in audio {
        engine.handle(Command::SetAudio { id, data: Some(data) });
    }
    engine.handle(Command::Seek(0));
    engine.handle(Command::Play);
    let mut out = vec![0.0f32; frames * 2];
    for chunk in out.chunks_mut(1024 * 2) {
        engine.process(chunk, 2);
    }
    out
}

/// Rendering di una sola traccia, dall'inizio del brano alla fine della sua ultima regione più la coda.
/// `prefader`: suono di strumento ed effetti prima di fader e pan (Freeze); altrimenti con
/// volume, pan e mandata al riverbero (Bounce in place).
pub fn render_track(project: &Project, track: u64, sample_rate: u32, tail_secs: f32, plugins: Vec<(u64, Box<dyn PluginProcessor>)>, audio: Vec<(u64, Arc<AudioData>)>, prefader: bool) -> Option<AudioData> {
    let t = project.track(track)?;
    let end = t.regions.iter().map(|r| project.region_play_end(t, r)).max().unwrap_or(0);
    let mut p = project.clone();
    p.loop_enabled = false;
    p.metronome = false;
    p.master_volume_db = 0.0;
    if !prefader {
        // Solo la traccia (fuori da eventuali stack), con le sue impostazioni di mix.
        p.tracks.retain(|x| x.id == track);
        for x in &mut p.tracks {
            x.parent = None;
            x.mute = false;
            x.solo = false;
        }
    }
    let secs = p.tick_to_seconds(end as f64) as f32 + tail_secs;
    let frames = (secs * sample_rate as f32).ceil() as usize;
    p.varispeed.on = false;
    let mut engine = Engine::new(sample_rate as f32, Arc::new(p));
    if prefader {
        engine.freeze_track = Some(track);
    }
    for (uid, processor) in plugins {
        engine.handle(Command::SetPlugin { uid, processor: Some(processor) });
    }
    for (id, data) in audio {
        engine.handle(Command::SetAudio { id, data: Some(data) });
    }
    engine.handle(Command::Seek(0));
    engine.handle(Command::Play);
    let mut out = vec![0.0f32; frames * 2];
    for chunk in out.chunks_mut(1024 * 2) {
        engine.process(chunk, 2);
    }
    let l = out.iter().step_by(2).copied().collect();
    let r = out.iter().skip(1).step_by(2).copied().collect();
    Some(AudioData { sample_rate, channels: vec![l, r] })
}

/// Scrive un WAV PCM 16 bit stereo. I campioni oltre ±1 vengono limitati.
pub fn write_wav(path: &Path, samples: &[f32], sample_rate: u32) -> Result<(), hound::Error> {
    let spec = hound::WavSpec { channels: 2, sample_rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec)?;
    for &s in samples {
        w.write_sample((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)?;
    }
    w.finalize()
}

pub fn export_wav(project: &Project, path: &Path, sample_rate: u32) -> Result<usize, hound::Error> {
    export_wav_with(project, path, sample_rate, Vec::new())
}

pub fn export_wav_with(project: &Project, path: &Path, sample_rate: u32, plugins: Vec<(u64, Box<dyn PluginProcessor>)>) -> Result<usize, hound::Error> {
    export_wav_full(project, path, sample_rate, plugins, Vec::new())
}

pub fn export_wav_full(project: &Project, path: &Path, sample_rate: u32, plugins: Vec<(u64, Box<dyn PluginProcessor>)>, audio: Vec<(u64, Arc<AudioData>)>) -> Result<usize, hound::Error> {
    let samples = render_project_full(project, sample_rate, 2.0, plugins, audio);
    write_wav(path, &samples, sample_rate)?;
    Ok(samples.len() / 2)
}

/// Traccia isolata per l'esportazione (come «Esporta tutte le tracce come file audio» di Logic):
/// le altre tracce sorgente sono in mute, mentre aux, mandate e master restano attivi, così la traccia
/// ha i suoi effetti di mandata. Tutte le tracce esportate hanno la stessa durata (fine del progetto).
pub fn stem_project(project: &Project, track: u64) -> Project {
    let mut p = project.clone();
    let parent = p.track(track).and_then(|t| t.parent);
    for t in &mut p.tracks {
        t.solo = false;
        let keep = t.id == track || Some(t.id) == parent || t.is_aux_channel() || t.vca;
        if !keep {
            t.mute = true;
        } else if t.id == track {
            t.mute = false;
        }
    }
    p
}

/// Rendering di una traccia isolata lungo quanto tutto il progetto.
pub fn render_stem(project: &Project, track: u64, sample_rate: u32, tail_secs: f32, plugins: Vec<(u64, Box<dyn PluginProcessor>)>, audio: Vec<(u64, Arc<AudioData>)>) -> Vec<f32> {
    render_project_full(&stem_project(project, track), sample_rate, tail_secs, plugins, audio)
}

/// Opzioni di rendering per Bounce in Place ed Export (come nelle finestre di Logic).
#[derive(Clone, Debug)]
pub struct RenderOpts {
    /// Tracce sorgente da rendere (le altre tracce sorgente vengono escluse).
    pub tracks: Vec<u64>,
    /// Intervallo in tick.
    pub start: u64,
    pub end: u64,
    /// Continua dopo la fine finché c'è segnale (coda di effetti e strumenti), al massimo 20 s.
    pub tail: bool,
    /// Bypassa i plug-in e gli effetti interni delle tracce.
    pub bypass_fx: bool,
    /// Volume e pan (e la loro automazione) applicati; altrimenti 0 dB e centro.
    pub vol_pan: bool,
    /// Include le uscite multiple dello strumento (canali aux alimentati dal plug-in).
    pub multi_out: bool,
    /// Tiene aux, mandate e master (export di una traccia) invece del solo channel strip.
    pub with_sends: bool,
    /// Solo queste regioni (vuoto = tutte).
    pub regions: Vec<u64>,
    /// Mix completo dell'uscita principale (bounce del progetto): tutte le tracce, con il master.
    pub master: bool,
}

/// Normalizzazione: 0 = Off, 1 = solo protezione dai sovraccarichi, 2 = On.
pub fn normalize(data: &mut AudioData, mode: u8) {
    let peak = data.channels.iter().flat_map(|c| c.iter()).fold(0.0f32, |m, v| m.max(v.abs()));
    if peak <= 1e-9 {
        return;
    }
    let g = match mode {
        1 if peak > 1.0 => 1.0 / peak,
        2 => 1.0 / peak,
        _ => return,
    };
    for c in data.channels.iter_mut() {
        for v in c.iter_mut() {
            *v *= g;
        }
    }
}

/// Rendering di alcune tracce in un intervallo, con le opzioni di Bounce/Export.
pub fn render_range(project: &Project, o: &RenderOpts, sample_rate: u32, plugins: Vec<(u64, Box<dyn PluginProcessor>)>, audio: Vec<(u64, Arc<AudioData>)>) -> AudioData {
    use crate::mix::AutoParam;
    let mut p = project.clone();
    p.loop_enabled = false;
    p.metronome = false;
    if o.master {
        p.varispeed.on = false;
        return run_render(p, o, sample_rate, plugins, audio);
    }
    p.master_volume_db = 0.0;
    p.master_automation = None;
    p.final_automation = None;
    p.master_inserts.clear();
    let wanted = |t: &crate::model::Track| o.tracks.contains(&t.id) || t.channel_of.is_some_and(|c| o.tracks.contains(&c));
    let outs: Vec<u64> = if o.multi_out { p.tracks.iter().filter(|t| t.plugin_out.is_some_and(|po| o.tracks.contains(&po.track))).map(|t| t.id).collect() } else { Vec::new() };
    if o.with_sends {
        let parents: Vec<u64> = p.tracks.iter().filter(|t| wanted(t)).filter_map(|t| t.parent).collect();
        for t in &mut p.tracks {
            t.solo = false;
            let keep = wanted(t) || parents.contains(&t.id) || t.is_aux_channel() || t.vca;
            if !keep {
                t.mute = true;
            } else if o.tracks.contains(&t.id) {
                t.mute = false;
            }
        }
    } else {
        // Solo il channel strip (e le uscite multiple), fuori da stack e bus.
        p.tracks.retain(|t| wanted(t) || outs.contains(&t.id));
        for t in &mut p.tracks {
            t.parent = None;
            t.mute = false;
            t.solo = false;
            t.vca_assign = None;
            t.sends.clear();
            t.output = crate::mix::Output::Master;
            t.fx.reverb_send = 0.0;
        }
    }
    for t in p.tracks.iter_mut().filter(|t| o.tracks.contains(&t.id) || t.channel_of.is_some_and(|c| o.tracks.contains(&c))) {
        if !o.regions.is_empty() {
            t.regions.retain(|r| o.regions.contains(&r.id));
        }
        t.off = false;
        if o.bypass_fx {
            for i in t.inserts.iter_mut() {
                i.bypass = true;
            }
            t.fx = crate::model::FxSettings { eq_on: true, eq_low_db: 0.0, eq_mid_db: 0.0, eq_high_db: 0.0, comp_enabled: false, comp_threshold_db: 0.0, comp_ratio: 1.0, reverb_send: 0.0, ceq: None };
        }
        if !o.vol_pan {
            t.volume_db = 0.0;
            t.pan = 0.0;
            t.automation.retain(|l| !matches!(l.param, AutoParam::Volume | AutoParam::Pan));
            for r in &mut t.regions {
                r.automation.retain(|l| !matches!(l.param, AutoParam::Volume | AutoParam::Pan));
            }
        }
    }
    p.varispeed.on = false;
    run_render(p, o, sample_rate, plugins, audio)
}

fn run_render(p: Project, o: &RenderOpts, sample_rate: u32, plugins: Vec<(u64, Box<dyn PluginProcessor>)>, audio: Vec<(u64, Arc<AudioData>)>) -> AudioData {
    let sr = sample_rate as f64;
    let start_f = (p.tick_to_seconds(o.start as f64) * sr).round() as usize;
    let end_f = (p.tick_to_seconds(o.end as f64) * sr).round() as usize;
    let mut engine = Engine::new(sample_rate as f32, Arc::new(p));
    for (uid, processor) in plugins {
        engine.handle(Command::SetPlugin { uid, processor: Some(processor) });
    }
    for (id, data) in audio {
        engine.handle(Command::SetAudio { id, data: Some(data) });
    }
    engine.handle(Command::Seek(o.start));
    engine.handle(Command::Play);
    let len = end_f.saturating_sub(start_f).max(1);
    let mut l = Vec::with_capacity(len);
    let mut r = Vec::with_capacity(len);
    let mut buf = vec![0.0f32; 512 * 2];
    let max_tail = if o.tail { (20.0 * sr) as usize } else { 0 };
    let mut quiet = 0usize;
    loop {
        engine.process(&mut buf, 2);
        let mut loud = false;
        for f in buf.chunks(2) {
            l.push(f[0]);
            r.push(f[1]);
            if f[0].abs() > 3e-5 || f[1].abs() > 3e-5 {
                loud = true;
            }
        }
        if l.len() >= len {
            if l.len() >= len + max_tail {
                break;
            }
            if loud {
                quiet = 0;
            } else {
                quiet += 512;
            }
            // Coda finita: mezzo secondo di silenzio.
            if quiet as f64 >= 0.5 * sr {
                break;
            }
        }
    }
    let keep = if o.tail { (l.len() - quiet.min(l.len() - len.min(l.len()))).max(len) } else { len };
    l.truncate(keep);
    r.truncate(keep);
    AudioData { sample_rate, channels: vec![l, r] }
}

/// Dither prima della riduzione a 16 o 24 bit: 0 nessuno, 1 TPDF, 2 TPDF con modellazione
/// leggera del rumore, 3 modellazione più forte (rumore spinto verso le frequenze alte).
pub fn dither(data: &mut AudioData, bits: u16, mode: u8) {
    if mode == 0 || bits >= 32 {
        return;
    }
    let lsb = 1.0 / (1u64 << (bits - 1)) as f32;
    let shape = match mode {
        2 => 0.5f32,
        3 => 0.9,
        _ => 0.0,
    };
    let mut seed: u32 = 0x1234_5678;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    for c in data.channels.iter_mut() {
        let mut err = 0.0f32;
        for v in c.iter_mut() {
            // Rumore triangolare di ±1 LSB, più l'errore di quantizzazione precedente filtrato.
            let noise = (rnd() - rnd()) * lsb;
            let x = *v - shape * err + noise;
            let q = (x / lsb).round() * lsb;
            err = q - (*v - shape * err);
            *v = q.clamp(-1.0, 1.0 - lsb);
        }
    }
}

/// Formato del file esportato.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileFormat {
    Wav,
    Aiff,
    /// Core Audio Format (PCM big-endian, intero o float a 32 bit).
    Caf,
}

impl FileFormat {
    pub fn ext(self) -> &'static str {
        match self {
            FileFormat::Wav => "wav",
            FileFormat::Aiff => "aif",
            FileFormat::Caf => "caf",
        }
    }
}

/// Formato "Diviso": un file mono per canale con suffisso .L e .R (percorso senza estensione
/// già ripulito). Restituisce i percorsi scritti.
pub fn write_audio_split(path: &Path, data: &AudioData, format: FileFormat, bits: u16) -> Result<Vec<std::path::PathBuf>, String> {
    write_audio_split_ext(path, data, format, bits, [".L", ".R"])
}

/// Come `write_audio_split`, con le estensioni scelte in Assegnazioni I/O ▸ Estensioni bounce ▸ Stereo.
pub fn write_audio_split_ext(path: &Path, data: &AudioData, format: FileFormat, bits: u16, exts: [&str; 2]) -> Result<Vec<std::path::PathBuf>, String> {
    if data.channels.len() < 2 {
        write_audio(path, data, format, bits)?;
        return Ok(vec![path.to_path_buf()]);
    }
    let stem = path.with_extension("");
    let mut out = Vec::new();
    for (i, suf) in exts.iter().enumerate() {
        let p = std::path::PathBuf::from(format!("{}{}.{}", stem.display(), suf, format.ext()));
        let mono = AudioData { sample_rate: data.sample_rate, channels: vec![data.channels[i].clone()] };
        write_audio(&p, &mono, format, bits)?;
        out.push(p);
    }
    Ok(out)
}

/// Scrive l'audio nel formato e con la profondità indicati (16, 24 bit o 32 bit float per WAV).
pub fn write_audio(path: &Path, data: &AudioData, format: FileFormat, bits: u16) -> Result<(), String> {
    let n = data.frames();
    let ch = data.channels.len().max(1);
    match format {
        FileFormat::Wav => {
            let float = bits == 32;
            let spec = hound::WavSpec { channels: ch as u16, sample_rate: data.sample_rate, bits_per_sample: bits, sample_format: if float { hound::SampleFormat::Float } else { hound::SampleFormat::Int } };
            let mut w = hound::WavWriter::create(path, spec).map_err(|e| e.to_string())?;
            for i in 0..n {
                for c in &data.channels {
                    let v = c[i];
                    let r = match bits {
                        32 => w.write_sample(v),
                        24 => w.write_sample((v.clamp(-1.0, 1.0) * 8_388_607.0) as i32),
                        8 => w.write_sample((v.clamp(-1.0, 1.0) * 127.0) as i8),
                        _ => w.write_sample((v.clamp(-1.0, 1.0) * 32767.0) as i16),
                    };
                    r.map_err(|e| e.to_string())?;
                }
            }
            w.finalize().map_err(|e| e.to_string())
        }
        FileFormat::Aiff => {
            let bits = match bits {
                24 => 24,
                8 => 8,
                _ => 16,
            };
            let bps = bits as usize / 8;
            let mut ssnd = Vec::with_capacity(n * ch * bps + 8);
            ssnd.extend_from_slice(&0u32.to_be_bytes());
            ssnd.extend_from_slice(&0u32.to_be_bytes());
            for i in 0..n {
                for c in &data.channels {
                    let v = c[i].clamp(-1.0, 1.0);
                    if bits == 24 {
                        let x = (v * 8_388_607.0) as i32;
                        ssnd.extend_from_slice(&x.to_be_bytes()[1..]);
                    } else if bits == 8 {
                        ssnd.push((v * 127.0) as i8 as u8);
                    } else {
                        ssnd.extend_from_slice(&((v * 32767.0) as i16).to_be_bytes());
                    }
                }
            }
            let mut comm = Vec::new();
            comm.extend_from_slice(&(ch as u16).to_be_bytes());
            comm.extend_from_slice(&(n as u32).to_be_bytes());
            comm.extend_from_slice(&(bits as u16).to_be_bytes());
            comm.extend_from_slice(&ieee_extended(data.sample_rate as f64));
            let mut out = Vec::new();
            out.extend_from_slice(b"FORM");
            out.extend_from_slice(&((4 + 8 + comm.len() + 8 + ssnd.len()) as u32).to_be_bytes());
            out.extend_from_slice(b"AIFF");
            out.extend_from_slice(b"COMM");
            out.extend_from_slice(&(comm.len() as u32).to_be_bytes());
            out.extend_from_slice(&comm);
            out.extend_from_slice(b"SSND");
            out.extend_from_slice(&(ssnd.len() as u32).to_be_bytes());
            out.extend_from_slice(&ssnd);
            std::fs::write(path, out).map_err(|e| e.to_string())
        }
        FileFormat::Caf => {
            let bits: u32 = match bits {
                24 => 24,
                32 => 32,
                8 => 8,
                _ => 16,
            };
            let bps = bits as usize / 8;
            let float = bits == 32;
            let mut out = Vec::with_capacity(n * ch * bps + 80);
            out.extend_from_slice(b"caff");
            out.extend_from_slice(&1u16.to_be_bytes());
            out.extend_from_slice(&0u16.to_be_bytes());
            // Descrizione del flusso.
            out.extend_from_slice(b"desc");
            out.extend_from_slice(&32i64.to_be_bytes());
            out.extend_from_slice(&(data.sample_rate as f64).to_be_bytes());
            out.extend_from_slice(b"lpcm");
            out.extend_from_slice(&(if float { 1u32 } else { 0 }).to_be_bytes());
            out.extend_from_slice(&((bps * ch) as u32).to_be_bytes());
            out.extend_from_slice(&1u32.to_be_bytes());
            out.extend_from_slice(&(ch as u32).to_be_bytes());
            out.extend_from_slice(&bits.to_be_bytes());
            out.extend_from_slice(b"data");
            out.extend_from_slice(&((n * ch * bps + 4) as i64).to_be_bytes());
            out.extend_from_slice(&0u32.to_be_bytes());
            for i in 0..n {
                for c in &data.channels {
                    let v = c[i].clamp(-1.0, 1.0);
                    match bits {
                        32 => out.extend_from_slice(&c[i].to_be_bytes()),
                        24 => out.extend_from_slice(&((v * 8_388_607.0) as i32).to_be_bytes()[1..]),
                        8 => out.push((v * 127.0) as i8 as u8),
                        _ => out.extend_from_slice(&((v * 32767.0) as i16).to_be_bytes()),
                    }
                }
            }
            std::fs::write(path, out).map_err(|e| e.to_string())
        }
    }
}

/// Numero in virgola mobile estesa a 80 bit (frequenza nell'intestazione AIFF).
fn ieee_extended(v: f64) -> [u8; 10] {
    let mut out = [0u8; 10];
    if v <= 0.0 {
        return out;
    }
    let exp = v.log2().floor() as i32;
    let mant = (v / 2f64.powi(exp) * (1u64 << 63) as f64) as u64;
    let e = (exp + 16383) as u16;
    out[0..2].copy_from_slice(&e.to_be_bytes());
    out[2..10].copy_from_slice(&mant.to_be_bytes());
    out
}
