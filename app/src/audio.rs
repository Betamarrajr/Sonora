//! Collegamento tra il motore e la scheda audio (cpal: WASAPI su Windows).
//!
//! Uscita e ingresso si scelgono nelle Impostazioni → Audio. Se nessuna uscita è
//! disponibile, il motore gira comunque su un thread "muto" a tempo reale, così
//! trasporto e interfaccia restano utilizzabili.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};
use engine::lang::tx;
use engine::{CaptureChunk, Command, Engine, EngineHandles, InputBus, PluginProcessor, Project, RecordedEvent, Shared};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};

/// Dispositivi scelti dall'utente (nomi; `None` = predefinito di sistema).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct AudioPrefs {
    #[serde(default)]
    pub output: Option<String>,
    #[serde(default)]
    pub input: Option<String>,
    /// Dimensione del buffer di I/O in campioni (`None` = predefinita del driver).
    #[serde(default)]
    pub buffer: Option<u32>,
    /// Ingresso disattivato (nessun flusso d'ingresso aperto).
    #[serde(default)]
    pub input_off: bool,
    /// Ritardo di registrazione aggiuntivo in campioni (come in Logic), oltre alla latenza dei buffer.
    #[serde(default)]
    pub rec_delay: i32,
    /// Driver ASIO scelto (None = WASAPI di Windows).
    #[serde(default)]
    pub asio: Option<String>,
    /// Prima uscita ASIO usata per il master (0 = uscite 1-2).
    #[serde(default)]
    pub asio_out: u8,
    /// Assegnazioni I/O ▸ Uscita ▸ Stereo ▸ Mirroring: l'uscita stereo va anche sulle uscite 1-2.
    #[serde(default)]
    pub mirror: bool,
    /// Guadagno d'ingresso per canale (campo «guadagno ingresso» del channel strip audio, come
    /// in Logic: 18…54, default 51). Sonora lo applica in digitale nel motore: 51 = 0 dB.
    #[serde(default)]
    pub input_gain: Vec<i32>,
}

/// Intervallo e valore di default del guadagno d'ingresso (AX: min 18, max 54, valore 51).
pub const INPUT_GAIN_MIN: i32 = 18;
pub const INPUT_GAIN_MAX: i32 = 54;
pub const INPUT_GAIN_DEFAULT: i32 = 51;

impl AudioPrefs {
    /// Guadagno d'ingresso del canale `ch` (0 = Ingresso 1).
    pub fn input_gain(&self, ch: usize) -> i32 {
        self.input_gain.get(ch).copied().unwrap_or(INPUT_GAIN_DEFAULT)
    }
    pub fn set_input_gain(&mut self, ch: usize, v: i32) {
        let v = v.clamp(INPUT_GAIN_MIN, INPUT_GAIN_MAX);
        if self.input_gain.len() <= ch {
            self.input_gain.resize(ch + 1, INPUT_GAIN_DEFAULT);
        }
        self.input_gain[ch] = v;
    }
    /// dB digitali per il motore (51 = 0 dB).
    pub fn input_gain_db(&self) -> Vec<f32> {
        (0..engine::MAX_INPUTS).map(|c| (self.input_gain(c) - INPUT_GAIN_DEFAULT) as f32).collect()
    }
}

pub struct Audio {
    pub tx: Sender<Command>,
    pub shared: Arc<Shared>,
    pub trash: Receiver<Box<dyn PluginProcessor>>,
    pub recorded: Receiver<RecordedEvent>,
    pub capture: rtrb::Consumer<CaptureChunk>,
    pub sample_rate: u32,
    pub device_name: String,
    pub error: Option<String>,
    pub input_name: Option<String>,
    pub input_channels: usize,
    pub input_error: Option<String>,
    /// Latenza di andata e ritorno stimata dai buffer di uscita e ingresso (campioni).
    pub latency_frames: u32,
    _stream: Option<cpal::Stream>,
    _input: Option<cpal::Stream>,
    asio: Option<asiohost::AsioStream>,
    /// Nomi delle uscite (ASIO) per la scelta della coppia del master.
    pub output_names: Vec<String>,
    stop_dummy: Option<Arc<AtomicBool>>,
}

impl Drop for Audio {
    fn drop(&mut self) {
        if let Some(s) = &self.stop_dummy {
            s.store(true, Ordering::Relaxed);
        }
    }
}

fn device_name(d: &cpal::Device) -> String {
    d.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "?".into())
}

/// Nomi dei dispositivi di uscita disponibili.
pub fn output_devices() -> Vec<String> {
    let host = cpal::default_host();
    host.output_devices().map(|it| it.map(|d| device_name(&d)).collect()).unwrap_or_default()
}

/// Nomi dei dispositivi di ingresso disponibili.
pub fn input_devices() -> Vec<String> {
    let host = cpal::default_host();
    host.input_devices().map(|it| it.map(|d| device_name(&d)).collect()).unwrap_or_default()
}

impl Audio {
    pub fn start(project: Arc<Project>, prefs: &AudioPrefs) -> Audio {
        if let Some(driver) = &prefs.asio {
            match Self::start_asio(project.clone(), prefs, driver) {
                Ok(a) => return a,
                Err(e) => {
                    // ASIO non disponibile: si ripiega su WASAPI segnalando il problema.
                    let mut p = prefs.clone();
                    p.asio = None;
                    let mut a = Self::start(project, &p);
                    a.error = Some(engine::tf!("ASIO «{driver}»: {e} — uso WASAPI", "ASIO “{driver}”: {e} — using WASAPI"));
                    return a;
                }
            }
        }
        let mut a = match Self::start_device(project.clone(), prefs) {
            Ok(a) => a,
            Err(e) => Self::start_dummy(project, e),
        };
        if !prefs.input_off {
            match start_input(prefs, a.sample_rate) {
                Ok((stream, bus, name)) => {
                    let inb = stream.buffer_size().unwrap_or(0);
                    let outb = a._stream.as_ref().and_then(|s| s.buffer_size().ok()).unwrap_or(0);
                    a.latency_frames = inb + outb;
                    a.input_channels = bus.channels;
                    a.input_name = Some(name);
                    a.send(Command::SetInput(Some(bus)));
                    a._input = Some(stream);
                }
                Err(e) => a.input_error = Some(e),
            }
        }
        a
    }

    /// Avvia il driver ASIO: uscita, ingresso e motore nella stessa callback (latenza minima).
    fn start_asio(project: Arc<Project>, prefs: &AudioPrefs, driver: &str) -> Result<Audio, String> {
        // La frequenza si conosce solo dopo l'avvio: il motore viene creato alla prima callback
        // con la frequenza vera, quindi qui si prepara un contenitore condiviso.
        let slot: Arc<std::sync::Mutex<Option<(Engine, Option<rtrb::Producer<f32>>)>>> = Arc::new(std::sync::Mutex::new(None));
        let cb = AsioProcess { slot: slot.clone(), active: None, scratch: Vec::new(), out_pair: prefs.asio_out as usize, mirror: prefs.mirror, inter: Vec::new() };
        let stream = asiohost::start(driver, prefs.buffer.map(|b| b as usize), None, Box::new(cb))?;
        let info = stream.info.clone();
        let sr = info.sample_rate.round() as u32;
        let (engine, h) = Engine::with_channel(sr as f32, project);
        let in_ch = if prefs.input_off { 0 } else { info.inputs.min(engine::MAX_INPUTS) };
        let (prod, bus) = if in_ch > 0 {
            let (p, c) = rtrb::RingBuffer::<f32>::new((sr as usize * in_ch).max(4096));
            (Some(p), Some(InputBus { consumer: c, channels: in_ch }))
        } else {
            (None, None)
        };
        if let Ok(mut s) = slot.lock() {
            *s = Some((engine, prod));
        }
        let mut a = Self::from_handles(h, sr, format!("ASIO: {}", info.driver), None, None);
        if let Some(b) = bus {
            a.send(Command::SetInput(Some(b)));
            a.input_channels = in_ch;
            a.input_name = Some(format!("ASIO: {}", info.driver));
        }
        a.latency_frames = (info.input_latency + info.output_latency) as u32;
        a.output_names = info.output_names.clone();
        a.asio = Some(stream);
        Ok(a)
    }

    /// Apre il pannello di controllo del driver ASIO attivo.
    pub fn asio_control_panel(&self) -> bool {
        match &self.asio {
            Some(s) => {
                s.control_panel();
                true
            }
            None => false,
        }
    }

    pub fn is_asio(&self) -> bool {
        self.asio.is_some()
    }

    /// C'è un dispositivo di uscita reale (non il motore simulato o quello del riavvio).
    pub fn has_output(&self) -> bool {
        // SONORA_FAKE_OUTPUT=1: modalità di prova per le verifiche a schermo senza scheda audio
        // (si comporta come se un dispositivo di uscita fosse presente, come sul Mac dell'audit).
        self._stream.is_some() || self.asio.is_some() || fake_output()
    }

    /// Motore temporaneo senza dispositivi (usato durante il riavvio dell'audio).
    pub fn start_silent() -> Audio {
        let (_, h) = Engine::with_channel(48000.0, Arc::new(Project::default()));
        Self::from_handles(h, 48000, String::new(), None, None)
    }

    fn start_device(project: Arc<Project>, prefs: &AudioPrefs) -> Result<Audio, String> {
        let host = cpal::default_host();
        let device = match &prefs.output {
            // B-060: se il dispositivo scelto manca non si ripiega su quello di sistema: «Nessuna uscita».
            Some(name) => host.output_devices().ok().and_then(|mut it| it.find(|d| device_name(d) == *name)),
            None => host.default_output_device(),
        }
        .ok_or(tx("nessun dispositivo di uscita audio", "no audio output device"))?;
        let device_name = device_name(&device);
        let supported = device.default_output_config().map_err(|e| e.to_string())?;
        let format = supported.sample_format();
        let mut config: StreamConfig = supported.into();
        if let Some(b) = prefs.buffer {
            config.buffer_size = cpal::BufferSize::Fixed(b);
        }
        let sample_rate = config.sample_rate;
        let (engine, h) = Engine::with_channel(sample_rate as f32, project.clone());
        let mut built = build_by_format(&device, format, config.clone(), engine);
        if built.is_err() && prefs.buffer.is_some() {
            // Dimensione del buffer non accettata dal driver: si riprova con quella predefinita.
            config.buffer_size = cpal::BufferSize::Default;
            let (engine, h2) = Engine::with_channel(sample_rate as f32, project);
            built = build_by_format(&device, format, config, engine);
            let stream = built?;
            stream.play().map_err(|e| e.to_string())?;
            return Ok(Self::from_handles(h2, sample_rate, device_name, Some(stream), None));
        }
        let stream = built?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Self::from_handles(h, sample_rate, device_name, Some(stream), None))
    }

    fn from_handles(h: EngineHandles, sample_rate: u32, device_name: String, stream: Option<cpal::Stream>, stop: Option<Arc<AtomicBool>>) -> Audio {
        let EngineHandles { tx, shared, trash, recorded, capture } = h;
        Audio {
            tx,
            shared,
            trash,
            recorded,
            capture,
            sample_rate,
            device_name,
            error: None,
            input_name: None,
            input_channels: 0,
            input_error: None,
            latency_frames: 0,
            _stream: stream,
            _input: None,
            asio: None,
            output_names: Vec::new(),
            stop_dummy: stop,
        }
    }

    fn start_dummy(project: Arc<Project>, reason: String) -> Audio {
        let sample_rate = 48000;
        let (mut engine, h) = Engine::with_channel(sample_rate as f32, project);
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        std::thread::spawn(move || {
            let mut buf = vec![0.0f32; 480 * 2];
            let start = std::time::Instant::now();
            let mut frames: u64 = 0;
            while !stop2.load(Ordering::Relaxed) {
                let target = (start.elapsed().as_secs_f64() * sample_rate as f64) as u64;
                while frames < target {
                    engine.process(&mut buf, 2);
                    frames += 480;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        });
        let mut a = Self::from_handles(h, sample_rate, tx("Nessuna uscita (simulata)", "No Output (simulated)").into(), None, Some(stop));
        a.error = Some(reason);
        a
    }

    pub fn send(&self, cmd: Command) {
        let _ = self.tx.send(cmd);
    }
}

fn build_by_format(device: &cpal::Device, format: SampleFormat, config: StreamConfig, engine: Engine) -> Result<cpal::Stream, String> {
    match format {
        SampleFormat::F32 => build::<f32>(device, config, engine),
        SampleFormat::I16 => build::<i16>(device, config, engine),
        SampleFormat::U16 => build::<u16>(device, config, engine),
        SampleFormat::I32 => build::<i32>(device, config, engine),
        SampleFormat::F64 => build::<f64>(device, config, engine),
        other => Err(engine::tf!("formato audio non supportato: {other}", "unsupported audio format: {other}")),
    }
}

fn build<T>(device: &cpal::Device, config: StreamConfig, mut engine: Engine) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    let mut scratch: Vec<f32> = Vec::with_capacity(8192);
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                if scratch.len() < data.len() {
                    scratch.resize(data.len(), 0.0);
                }
                let buf = &mut scratch[..data.len()];
                engine.process(buf, channels);
                for (o, s) in data.iter_mut().zip(buf.iter()) {
                    *o = T::from_sample(s.clamp(-1.0, 1.0));
                }
            },
            |err| eprintln!("errore stream audio: {err}"),
            None,
        )
        .map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ ingresso

/// Apre il flusso d'ingresso alla frequenza del motore (ricampionando se il dispositivo non la supporta).
fn start_input(prefs: &AudioPrefs, engine_sr: u32) -> Result<(cpal::Stream, InputBus, String), String> {
    let host = cpal::default_host();
    let device = match &prefs.input {
        Some(name) => host.input_devices().ok().and_then(|mut it| it.find(|d| device_name(d) == *name)).or_else(|| host.default_input_device()),
        None => host.default_input_device(),
    }
    .ok_or(tx("nessun dispositivo di ingresso audio", "no audio input device"))?;
    let name = device_name(&device);
    let default = device.default_input_config().map_err(|e| e.to_string())?;
    // Preferisce una configurazione alla stessa frequenza dell'uscita.
    let same_rate = device
        .supported_input_configs()
        .ok()
        .and_then(|mut it| it.find(|c| c.min_sample_rate() <= engine_sr && c.max_sample_rate() >= engine_sr && c.channels() == default.channels()))
        .map(|c| c.with_sample_rate(engine_sr));
    let supported = same_rate.unwrap_or(default);
    let format = supported.sample_format();
    let mut config: StreamConfig = supported.into();
    if let Some(b) = prefs.buffer {
        config.buffer_size = cpal::BufferSize::Fixed(b);
    }
    let channels = config.channels as usize;
    let (prod, cons) = rtrb::RingBuffer::<f32>::new((engine_sr as usize * channels).max(4096));
    let ratio = config.sample_rate as f64 / engine_sr as f64;
    let try_build = |config: StreamConfig, prod: rtrb::Producer<f32>| -> Result<cpal::Stream, String> {
        match format {
            SampleFormat::F32 => build_input::<f32>(&device, config, prod, ratio),
            SampleFormat::I16 => build_input::<i16>(&device, config, prod, ratio),
            SampleFormat::U16 => build_input::<u16>(&device, config, prod, ratio),
            SampleFormat::I32 => build_input::<i32>(&device, config, prod, ratio),
            SampleFormat::F64 => build_input::<f64>(&device, config, prod, ratio),
            other => Err(engine::tf!("formato d'ingresso non supportato: {other}", "unsupported input format: {other}")),
        }
    };
    let stream = match try_build(config.clone(), prod) {
        Ok(s) => s,
        Err(_) if prefs.buffer.is_some() => {
            config.buffer_size = cpal::BufferSize::Default;
            let (prod, cons2) = rtrb::RingBuffer::<f32>::new((engine_sr as usize * channels).max(4096));
            let s = try_build(config, prod)?;
            s.play().map_err(|e| e.to_string())?;
            return Ok((s, InputBus { consumer: cons2, channels }, name));
        }
        Err(e) => return Err(e),
    };
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, InputBus { consumer: cons, channels }, name))
}

fn build_input<T>(device: &cpal::Device, config: StreamConfig, mut prod: rtrb::Producer<f32>, ratio: f64) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let ch = config.channels as usize;
    // Ricampionatore lineare (solo se la frequenza del dispositivo è diversa).
    let mut prev: Vec<f32> = vec![0.0; ch];
    let mut frac = 0.0f64;
    device
        .build_input_stream(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                if (ratio - 1.0).abs() < 1e-9 {
                    let n = data.len().min(prod.slots());
                    if let Ok(mut chunk) = prod.write_chunk(n) {
                        let (a, b) = chunk.as_mut_slices();
                        for (o, s) in a.iter_mut().chain(b.iter_mut()).zip(data.iter()) {
                            *o = (*s).to_sample::<f32>();
                        }
                        chunk.commit_all();
                    }
                    return;
                }
                let frames = data.len() / ch;
                // Interpola tra il fotogramma precedente e quello corrente.
                for f in 0..frames {
                    while frac < 1.0 {
                        if prod.slots() < ch {
                            break;
                        }
                        for c in 0..ch {
                            let cur = data[f * ch + c].to_sample::<f32>();
                            let _ = prod.push(prev[c] + (cur - prev[c]) * frac as f32);
                        }
                        frac += ratio;
                    }
                    frac -= 1.0;
                    for c in 0..ch {
                        prev[c] = data[f * ch + c].to_sample::<f32>();
                    }
                }
            },
            |err| eprintln!("errore ingresso audio: {err}"),
            None,
        )
        .map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ ASIO

/// Elaborazione nella callback ASIO: ingressi → anello del motore, motore → uscite.
struct AsioProcess {
    slot: Arc<std::sync::Mutex<Option<(Engine, Option<rtrb::Producer<f32>>)>>>,
    active: Option<(Engine, Option<rtrb::Producer<f32>>)>,
    scratch: Vec<f32>,
    inter: Vec<f32>,
    out_pair: usize,
    mirror: bool,
}

impl asiohost::AsioCallback for AsioProcess {
    fn process(&mut self, inputs: &[Vec<f32>], outputs: &mut [Vec<f32>]) {
        if self.active.is_none() {
            // Il motore arriva una sola volta, subito dopo l'avvio (try_lock: mai bloccare).
            if let Ok(mut s) = self.slot.try_lock() {
                self.active = s.take();
            }
        }
        let Some((engine, prod)) = self.active.as_mut() else {
            return;
        };
        let n = outputs.first().map(|o| o.len()).unwrap_or(0);
        if let Some(p) = prod.as_mut() {
            let ch = inputs.len().min(engine::MAX_INPUTS);
            if ch > 0 && p.slots() >= n * ch {
                self.inter.resize(n * ch, 0.0);
                for f in 0..n {
                    for c in 0..ch {
                        self.inter[f * ch + c] = inputs[c][f];
                    }
                }
                if let Ok(mut chunk) = p.write_chunk(n * ch) {
                    let (a, b) = chunk.as_mut_slices();
                    let k = a.len();
                    a.copy_from_slice(&self.inter[..k]);
                    b.copy_from_slice(&self.inter[k..]);
                    chunk.commit_all();
                }
            }
        }
        if self.scratch.len() < n * 2 {
            self.scratch.resize(n * 2, 0.0);
        }
        engine.process(&mut self.scratch[..n * 2], 2);
        let l = self.out_pair.min(outputs.len().saturating_sub(1));
        let r = (l + 1).min(outputs.len() - 1);
        for f in 0..n {
            outputs[l][f] = self.scratch[f * 2];
            if r != l {
                outputs[r][f] = self.scratch[f * 2 + 1];
            }
            if self.mirror && l >= 2 && outputs.len() >= 2 {
                outputs[0][f] = self.scratch[f * 2];
                outputs[1][f] = self.scratch[f * 2 + 1];
            }
        }
    }
}

/// Modalità di prova (variabile d'ambiente SONORA_FAKE_OUTPUT=1).
pub fn fake_output() -> bool {
    static F: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *F.get_or_init(|| std::env::var("SONORA_FAKE_OUTPUT").is_ok_and(|v| v == "1"))
}

#[cfg(test)]
mod input_gain_tests {
    use super::*;
    #[test]
    fn guadagno_ingresso_come_logic() {
        let mut p = AudioPrefs::default();
        assert_eq!(p.input_gain(0), 51);
        assert!(p.input_gain_db().iter().all(|d| *d == 0.0));
        p.set_input_gain(1, 60);
        assert_eq!(p.input_gain(1), 54);
        assert_eq!(p.input_gain_db()[1], 3.0);
        p.set_input_gain(0, 0);
        assert_eq!(p.input_gain(0), 18);
        assert_eq!(p.input_gain_db()[0], -33.0);
    }
}
