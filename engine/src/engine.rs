//! Motore audio in tempo reale.
//!
//! L'interfaccia possiede il `Project` e, a ogni modifica, ne invia una copia
//! (`Arc`) al motore tramite `Command::SetProject`. Il thread audio non blocca
//! mai: legge i comandi con `try_recv` e pubblica posizione e livelli tramite
//! atomici in `Shared`.
//!
//! Le istanze dei plug-in vengono create dall'interfaccia e consegnate al motore
//! con `Command::SetPlugin`; quando non servono più tornano indietro sul canale
//! "cestino", così vengono distrutte fuori dal thread audio.

use crate::audiofile::AudioData;
use crate::drums::Drums;
use crate::dsp::{Compressor, Reverb};
use crate::midifx::{FxClock, MidiFxState};
use crate::mix::{AutoParam, BUSES, Output};
use crate::model::{Instrument, Note, PPQ, Project, Track, db_to_gain, send_gain};
use crate::plugin::{MidiEvent, MidiMsg, PluginProcessor, RecordedEvent, Transport, RELEASE_VELOCITY};
use crate::synth::Synth;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

pub const MAX_METER_TRACKS: usize = 64;
/// Dimensione massima del blocco interno (anche per i plug-in).
pub const BLOCK: usize = 128;
/// Numero massimo di canali d'ingresso gestiti.
pub const MAX_INPUTS: usize = 16;

/// Ingresso audio dal vivo: campioni interleaved scritti dal flusso d'ingresso.
pub struct InputBus {
    pub consumer: rtrb::Consumer<f32>,
    pub channels: usize,
}

/// Audio catturato in registrazione: `frames` fotogrammi interleaved di `channels` canali
/// che iniziano al tick `tick` (un blocco non attraversa mai la fine del ciclo).
#[derive(Clone, Copy)]
pub struct CaptureChunk {
    pub tick: f64,
    pub frames: u16,
    pub channels: u8,
    pub data: [f32; BLOCK * MAX_INPUTS],
}

pub enum Command {
    SetProject(Arc<Project>),
    Play,
    /// Avvia la riproduzione da `start` (tick, anche negativo) per il conteggio o il pre-roll:
    /// fino a `count_until` il metronomo suona il conteggio. Le posizioni negative scorrono
    /// a vuoto (solo metronomo) fino all'inizio del progetto.
    PlayFrom {
        start: f64,
        count_until: f64,
    },
    /// Uscita MIDI verso le porte esterne (tracce MIDI esterne, clic MIDI).
    SetMidiOut(Option<rtrb::Producer<MidiOutEvent>>),
    /// Nomi delle porte MIDI di uscita.
    SetMidiOutPorts(Vec<String>),
    /// Cattura l'ingresso anche a trasporto fermo (Accordatore).
    SetCaptureIdle(bool),
    /// Sincronizzazione esterna: velocità imposta, sorgenti ricevute e preferenze MIDI Sync.
    SetSync(crate::sync::EngineSync),
    Stop,
    Seek(u64),
    NoteOn {
        track: u64,
        pitch: u8,
        velocity: u8,
    },
    NoteOff {
        track: u64,
        pitch: u8,
    },
    /// Messaggio MIDI dal vivo (tastiera esterna) per una traccia.
    Midi {
        track: u64,
        msg: MidiMsg,
    },
    /// Attiva/disattiva la cattura degli eventi dal vivo durante la riproduzione.
    SetRecording(bool),
    /// Installa (o rimuove, con `None`) il processore del plug-in `uid`.
    SetPlugin {
        uid: u64,
        processor: Option<Box<dyn PluginProcessor>>,
    },
    /// Carica (o rimuove) l'audio decodificato del file `id` del progetto.
    SetAudio {
        id: u64,
        data: Option<Arc<AudioData>>,
    },
    /// Collega (o scollega) il flusso dell'ingresso audio.
    SetInput(Option<InputBus>),
    /// Guadagno d'ingresso per canale dell'interfaccia (dB, 0 = invariato): campo «guadagno
    /// ingresso» del channel strip audio. Vale per registrazione, monitoraggio e meter.
    SetInputGain(Vec<f32>),
    /// Note Repeat: risoluzione in tick e durata relativa delle note (None = spento).
    /// Note Repeat: (risoluzione in tick, durata relativa, velocity fissa; 0 = come suonata).
    SetNoteRepeat(Option<(u64, f32, u8)>),
    /// Anteprima di un file audio (browser dei file e dei loop); None la ferma.
    Preview(Option<Arc<AudioData>>),
    /// Strumento Solo: suona soltanto questa regione (None = normale).
    /// Assolo delle regioni (strumento Solo, pulsante Assolo): vuoto = nessun assolo.
    SoloRegions(Vec<u64>),
    /// Parametri che l'utente sta toccando o scrivendo (automazione Touch/Latch): il motore usa
    /// il valore del controllo invece della curva.
    AutoOverride(Vec<(u64, AutoParam)>),
    /// MIDI da una porta di ingresso (`port` = indice in `SetMidiPorts`, None = tastiera del computer),
    /// instradato come in Logic: traccia con il fuoco e tracce con R o I attivi, secondo il loro MIDI Input.
    MidiIn {
        port: Option<u8>,
        channel: u8,
        msg: MidiMsg,
    },
    /// Fase 21: comandi dell'Environment (fader mossi, tastiere su schermo, invio dei valori…).
    Env(crate::environment::EnvCmd),
    /// Nomi delle porte MIDI di ingresso (per il filtro MIDI Input delle tracce).
    SetMidiPorts(Vec<String>),
    /// Traccia con il fuoco (riceve il MIDI dal vivo).
    Focus(u64),
    /// Note-off per ogni nota su ogni canale (Panic, "Send discrete Note Offs").
    Panic,
    /// Fase 19: preferenze dell'app usate dal motore.
    SetPrefs(crate::psettings::EnginePrefs),
    /// «Invia controller di reset»: i messaggi scelti in Impostazioni ▸ MIDI ▸ Messaggi di reset.
    ResetControllers,
}

impl std::fmt::Debug for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Command::SetProject(_) => write!(f, "SetProject"),
            Command::Play => write!(f, "Play"),
            Command::PlayFrom { start, count_until } => write!(f, "PlayFrom({start},{count_until})"),
            Command::SetMidiOut(o) => write!(f, "SetMidiOut({})", o.is_some()),
            Command::SetMidiOutPorts(v) => write!(f, "SetMidiOutPorts({})", v.len()),
            Command::SetCaptureIdle(b) => write!(f, "SetCaptureIdle({b})"),
            Command::SetSync(e) => write!(f, "SetSync({e:?})"),
            Command::Stop => write!(f, "Stop"),
            Command::Seek(t) => write!(f, "Seek({t})"),
            Command::NoteOn { track, pitch, .. } => write!(f, "NoteOn({track},{pitch})"),
            Command::NoteOff { track, pitch } => write!(f, "NoteOff({track},{pitch})"),
            Command::Midi { track, msg } => write!(f, "Midi({track},{msg:?})"),
            Command::SetRecording(r) => write!(f, "SetRecording({r})"),
            Command::SetPlugin { uid, processor } => write!(f, "SetPlugin({uid},{})", processor.is_some()),
            Command::SetAudio { id, data } => write!(f, "SetAudio({id},{})", data.is_some()),
            Command::SetInput(b) => write!(f, "SetInput({})", b.is_some()),
            Command::SetInputGain(g) => write!(f, "SetInputGain({g:?})"),
            Command::SetNoteRepeat(r) => write!(f, "SetNoteRepeat({r:?})"),
            Command::Preview(p) => write!(f, "Preview({})", p.is_some()),
            Command::SoloRegions(r) => write!(f, "SoloRegions({r:?})"),
            Command::AutoOverride(v) => write!(f, "AutoOverride({})", v.len()),
            Command::MidiIn { port, channel, msg } => write!(f, "MidiIn({port:?},{channel},{msg:?})"),
            Command::Env(c) => write!(f, "Env({c:?})"),
            Command::SetMidiPorts(v) => write!(f, "SetMidiPorts({})", v.len()),
            Command::Focus(t) => write!(f, "Focus({t})"),
            Command::Panic => write!(f, "Panic"),
            Command::SetPrefs(_) => write!(f, "SetPrefs"),
            Command::ResetControllers => write!(f, "ResetControllers"),
        }
    }
}

/// Stato pubblicato dal thread audio verso l'interfaccia.
pub struct Shared {
    position: AtomicU64,
    playing: AtomicBool,
    counting_in: AtomicU64,
    meters: Vec<AtomicU32>,
    inputs: Vec<AtomicU32>,
    /// La registrazione audio ha perso dati (l'interfaccia non ha letto in tempo).
    pub capture_overflow: AtomicBool,
    /// Anteprima in corso.
    pub previewing: AtomicBool,
    /// Carico del motore: tempo di calcolo / durata del blocco (indicatore prestazioni dell'LCD).
    cpu: AtomicU32,
    /// Misuratori multicanale e posizioni degli oggetti (surround e Spatial Audio).
    pub surround: crate::surround::SharedMeters,
}

impl Shared {
    fn new() -> Self {
        Shared {
            position: AtomicU64::new(0f64.to_bits()),
            playing: AtomicBool::new(false),
            counting_in: AtomicU64::new(0f64.to_bits()),
            meters: (0..(MAX_METER_TRACKS + 1) * 2).map(|_| AtomicU32::new(0)).collect(),
            inputs: (0..MAX_INPUTS).map(|_| AtomicU32::new(0)).collect(),
            capture_overflow: AtomicBool::new(false),
            previewing: AtomicBool::new(false),
            cpu: AtomicU32::new(0),
            surround: Default::default(),
        }
    }
    /// Carico del motore audio (0…1 e oltre se il blocco non è pronto in tempo).
    pub fn cpu_load(&self) -> f32 {
        f32::from_bits(self.cpu.load(Ordering::Relaxed))
    }
    /// Posizione corrente in tick.
    pub fn position(&self) -> f64 {
        f64::from_bits(self.position.load(Ordering::Relaxed))
    }
    pub fn playing(&self) -> bool {
        self.playing.load(Ordering::Relaxed)
    }
    /// Tick di pre-conteggio rimanenti (0 = nessun pre-conteggio in corso).
    pub fn count_in_remaining(&self) -> f64 {
        f64::from_bits(self.counting_in.load(Ordering::Relaxed))
    }
    /// Picco dell'ultimo blocco per la traccia `index` (ordine del progetto): (L, R).
    pub fn track_meter(&self, index: usize) -> (f32, f32) {
        if index >= MAX_METER_TRACKS {
            return (0.0, 0.0);
        }
        (self.load_meter(index * 2), self.load_meter(index * 2 + 1))
    }
    pub fn master_meter(&self) -> (f32, f32) {
        (self.load_meter(MAX_METER_TRACKS * 2), self.load_meter(MAX_METER_TRACKS * 2 + 1))
    }
    /// Picco dell'ultimo blocco sul canale d'ingresso `ch`.
    pub fn input_meter(&self, ch: usize) -> f32 {
        self.inputs.get(ch).map(|a| f32::from_bits(a.load(Ordering::Relaxed))).unwrap_or(0.0)
    }
    fn load_meter(&self, i: usize) -> f32 {
        f32::from_bits(self.meters[i].load(Ordering::Relaxed))
    }
    fn store_meter(&self, i: usize, v: f32) {
        self.meters[i].store(v.to_bits(), Ordering::Relaxed);
    }
}

/// Estremità dei canali verso l'interfaccia.
pub struct EngineHandles {
    pub tx: Sender<Command>,
    pub shared: Arc<Shared>,
    /// Processori di plug-in rimossi, da distruggere nel thread dell'interfaccia.
    pub trash: Receiver<Box<dyn PluginProcessor>>,
    /// Eventi catturati in registrazione.
    pub recorded: Receiver<RecordedEvent>,
    /// Audio registrato dagli ingressi.
    pub capture: rtrb::Consumer<CaptureChunk>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum EvKind {
    /// Le note-off precedono le note-on allo stesso campione.
    Off = 0,
    AllOff = 1,
    /// Messaggio generico (uscita di un'articolazione): prima della nota.
    Msg = 2,
    On = 3,
    /// Note-off di una nota iniziata nello stesso campione: dopo la sua note-on.
    LateOff = 4,
}

#[derive(Clone, Copy)]
struct Event {
    frame: usize,
    kind: EvKind,
    /// Indice traccia; `usize::MAX` = metronomo.
    track: usize,
    pitch: u8,
    velocity: u8,
    /// Canale MIDI 0–15.
    channel: u8,
    /// Messaggio per `EvKind::Msg`.
    msg: MidiMsg,
}

impl Event {
    fn note(frame: usize, kind: EvKind, track: usize, pitch: u8, velocity: u8, channel: u8) -> Event {
        Event { frame, kind, track, pitch, velocity, channel, msg: MidiMsg::NoteOff { pitch, velocity: RELEASE_VELOCITY } }
    }
}

/// Nota di una traccia come viene suonata (tick assoluti, dopo i parametri della traccia).
#[derive(Clone, Copy)]
struct PlayNote {
    on: i64,
    off: i64,
    pitch: u8,
    velocity: u8,
    art: u8,
    channel: u8,
}

/// Colpi del metronomo tra i tick [a, b) (anche negativi, prima dell'inizio del progetto):
/// (tick, unità ritmica). Senza clic polifonici suona solo l'unità più importante attiva.
fn metro_clicks(p: &Project, a: f64, b: f64, out: &mut Vec<(i64, usize)>) {
    use crate::recording::{CLICK_BAR, CLICK_BEAT, CLICK_DIV, CLICK_GROUP, beat_groups};
    let c = &p.click;
    let units = if c.simple { [true, true, true, false] } else { c.units };
    let div = (PPQ * 4 / p.division.clamp(1, 64) as u64).max(1) as i64;
    let mut bar_at = |bar_start: i64, bar_len: i64, beats: u32, unit: u32| {
        let bl = (PPQ * 4 / unit.max(1) as u64) as i64;
        let step = div.min(bl).max(1);
        let groups = beat_groups(beats, unit);
        let mut gstarts = Vec::with_capacity(groups.len());
        let mut acc = 0i64;
        for g in &groups {
            gstarts.push(acc);
            acc += *g as i64 * bl;
        }
        let mut off = 0i64;
        while off < bar_len {
            let t = bar_start + off;
            if (t as f64) >= a && (t as f64) < b {
                let is = [off == 0, gstarts.contains(&off), off % bl == 0, off % div == 0];
                let mut first = true;
                for u in [CLICK_BAR, CLICK_GROUP, CLICK_BEAT, CLICK_DIV] {
                    if is[u] && units[u] && (first || c.polyphonic) {
                        out.push((t, u));
                        first = false;
                    }
                }
            }
            off += step;
        }
    };
    if a < 0.0 {
        // Prima dell'inizio: si ripete all'indietro la prima battuta.
        let b0 = p.bar_at(0);
        let len = b0.len.max(1) as i64;
        let mut s = ((a / len as f64).floor() as i64) * len;
        while (s as f64) < b.min(0.0) {
            bar_at(s, len, b0.beats, b0.unit);
            s += len;
        }
    }
    if b > 0.0 {
        for bar in p.bars_between((a.max(0.0) as u64).saturating_sub(1), b.ceil() as u64 + 1) {
            bar_at(bar.start as i64, bar.len as i64, bar.beats, bar.unit);
        }
    }
}

/// Campione del clic audio: tono 0 = clic secco filtrato, tono 1 = legnetto intonato.
fn click_sample(v: &mut ClickVoice, tone: f32, sr: f32) -> f32 {
    v.noise ^= v.noise << 13;
    v.noise ^= v.noise >> 17;
    v.noise ^= v.noise << 5;
    let n = (v.noise as f32 / u32::MAX as f32) * 2.0 - 1.0;
    let decay = 70.0 - tone * 45.0;
    let env = (-v.t * decay).exp();
    let body = (v.phase * std::f32::consts::TAU).sin() + 0.35 * (v.phase * 2.0 * std::f32::consts::TAU * 1.37).sin();
    let click = n * (-v.t * 900.0).exp();
    let y = (body * tone + click * (1.0 - tone) * 0.8 + click * 0.25) * env * v.gain;
    v.phase = (v.phase + v.freq / sr) % 1.0;
    v.t += 1.0 / sr;
    if v.t > 0.25 {
        v.active = false;
    }
    y
}

/// Note delle regioni della traccia `ti` che toccano l'intervallo [a, b] (tick), con delay,
/// trasposizione, velocity, limiti, groove e canale della traccia applicati.
/// Finestra (tick) letta per una traccia anticipata di `adv` tick nel segmento [start, end).
fn advance_window(start: f64, end: f64, adv: f64, jumped: bool, wrap: bool) -> (f64, f64) {
    (if jumped { start } else { start + adv }, if wrap { end } else { end + adv })
}

fn track_notes(p: &Project, ti: usize, groove: &[u64], a: f64, b: f64, solo_region: &[u64], mut f: impl FnMut(PlayNote)) {
    let t = &p.tracks[ti];
    if t.off || t.regions.is_empty() {
        return;
    }
    let ch = t.params.out_channel();
    let owner = t.channel_of.and_then(|o| p.track(o)).unwrap_or(t);
    let arts = t.articulation.as_ref().or(owner.articulation.as_ref());
    let use_groove = !groove.is_empty() && t.groove_match && p.groove_track.is_some_and(|g| g != t.id);
    let follows = t.follows_transpose() && !p.transpose_points.is_empty();
    let oct = t.params.transpose_oct as i16 * 12;
    for r in &t.regions {
        if r.muted || r.length == 0 || (!solo_region.is_empty() && !solo_region.contains(&r.id)) || r.audio.is_some() {
            continue;
        }
        let d = t.params.delay_at(p.bpm_at(r.start)) + r.p.delay_at(p.bpm_at(r.start));
        let (ws, we) = (a - d as f64, b - d as f64);
        let play_end = p.region_play_end(t, r);
        if (play_end as f64) < ws || (r.start as f64) >= we + 1.0 {
            continue;
        }
        let len = r.length;
        // Alias: le note sono quelle della regione originale; i parametri sono quelli dell'alias.
        let src: &[Note] = match r.p.alias_of.and_then(|id| p.region(id)) {
            Some(o) => &o.notes,
            None => &r.notes,
        };
        let gtpl = r.p.groove.and_then(|g| p.groove_grid(g, r.start));
        let played = r.playback_notes_from(src, gtpl.as_ref());
        let (k0, k1) = if r.looped {
            let x = ((ws - r.start as f64).max(0.0) / len as f64).floor() as u64;
            let y = ((we - r.start as f64).max(0.0) / len as f64).ceil() as u64 + 1;
            (x.saturating_sub(1), y)
        } else {
            (0, 1)
        };
        for k in k0..k1 {
            let rep_start = r.start + k * len;
            if rep_start >= play_end {
                break;
            }
            let rep_end = (rep_start + len).min(play_end);
            for (n, pn) in src.iter().zip(played.iter()) {
                if n.start >= len || n.muted {
                    continue;
                }
                let mut pn = *pn;
                if t.no_transpose {
                    pn.pitch = n.pitch;
                }
                let on = rep_start + pn.start;
                if on >= rep_end {
                    continue;
                }
                // Clip Length: le note si fermano al bordo destro; altrimenti suonano fino alla loro fine
                // (le ripetizioni di un loop restano comunque separate).
                let off = if r.p.clip_length || r.looped { (on + pn.length.max(1)).min(rep_end) } else { on + pn.length.max(1) };
                let mut pitch = pn.pitch as i16 + oct;
                if follows {
                    pitch += p.transpose_at(on) as i16;
                }
                let pitch = pitch.clamp(0, 127) as u8;
                let velocity = (pn.velocity as i16 + t.params.velocity_offset as i16).clamp(1, 127) as u8;
                if !t.params.accepts(pitch, velocity) {
                    continue;
                }
                let shift = if use_groove { groove_snap(groove, on) as i64 - on as i64 } else { 0 };
                let on_t = on as i64 + d + shift;
                let off_t = (off as i64 + d + shift).max(on_t + 1);
                // Canale: articolazione, poi quello della nota (Imposta canale MIDI su numero voce), poi la traccia.
                let channel = arts.and_then(|s| s.channel_for(pn.art)).unwrap_or(if pn.channel > 0 { pn.channel.clamp(1, 16) - 1 } else { ch });
                f(PlayNote { on: on_t, off: off_t, pitch, velocity, art: pn.art, channel });
            }
        }
    }
}

/// Inizi delle note della traccia groove (ordinati), con le ripetizioni dei loop.
fn groove_onsets(p: &Project) -> Vec<u64> {
    let Some(t) = p.groove_track.and_then(|g| p.track(g)) else { return Vec::new() };
    let mut v = Vec::new();
    for r in t.regions.iter().filter(|r| !r.muted && r.length > 0 && r.audio.is_none()) {
        let end = p.region_play_end(t, r);
        let mut s = r.start;
        while s < end && v.len() < 100_000 {
            v.extend(r.notes.iter().filter(|n| n.start < r.length && s + n.start < end).map(|n| s + r.playback_note(n).start));
            if !r.looped {
                break;
            }
            s += r.length;
        }
    }
    v.sort_unstable();
    v.dedup();
    v
}

/// Posizione di una nota che segue la traccia groove: la nota della groove più vicina
/// entro mezza semicroma, altrimenti la posizione originale.
fn groove_snap(groove: &[u64], tick: u64) -> u64 {
    let win = PPQ / 8;
    let i = groove.partition_point(|&g| g < tick);
    let mut best = tick;
    let mut dist = win + 1;
    for &g in groove[i.saturating_sub(1)..(i + 1).min(groove.len())].iter() {
        let dd = g.abs_diff(tick);
        if dd < dist {
            dist = dd;
            best = g;
        }
    }
    if dist <= win { best } else { tick }
}

const METRO: usize = usize::MAX;
/// Attenuazione del pulsante Dim del canale Master.
pub const DIM_DB: f32 = -20.0;

struct TrackRt {
    id: u64,
    synth: Synth,
    drums: Drums,
    /// Channel EQ a 8 bande.
    ceq: crate::chaneq::EqProc,
    /// Slot «Effetti di Sonora» (Fase 22).
    fx: crate::audiofx::FxEffState,
    /// Formato Dual mono: due istanze per slot (L e R), usate quando un canale ha slot dual mono.
    fx_dual: Vec<(crate::audiofx::FxEffState, crate::audiofx::FxEffState)>,
    /// Panning binaurale del canale.
    bin: crate::binpan::BinRt,
    comp: Compressor,
    /// Note tenute sul plug-in strumento, un bit per canale (per poterle spegnere).
    held: [u16; 128],
    /// Interruttori dell'Articulation Set (esecuzione dal vivo).
    art: crate::artic::ArtState,
    /// Eventi MIDI del blocco corrente per il plug-in strumento.
    midi: Vec<MidiEvent>,
    /// Ingresso di stack (somma delle tracce secondarie).
    bus_l: Vec<f32>,
    bus_r: Vec<f32>,
    midifx: MidiFxState,
    /// Eventi MIDI del blocco per la traccia (dopo gli effetti MIDI).
    inbox: Vec<(usize, MidiMsg, u8)>,
    /// Uscite supplementari del plug-in strumento (multi-output), una coppia stereo ciascuna.
    extra: Vec<(Vec<f32>, Vec<f32>)>,
    /// Linea di ritardo per la compensazione della latenza (interleaved L/R).
    delay: Vec<f32>,
    delay_pos: usize,
    delay_len: usize,
    /// Guadagni L/R applicati nel blocco precedente (rampa senza scatti).
    gain: Option<(f32, f32)>,
    /// Ultimi valori di automazione inviati ai plug-in: (uid, parametro, valore).
    sent: Vec<(u64, u32, f32)>,
}

impl TrackRt {
    fn new(id: u64) -> Self {
        TrackRt {
            id,
            synth: Synth::new(),
            drums: Drums::new(),
            ceq: Default::default(),
            fx: Default::default(),
            fx_dual: Vec::new(),
            bin: Default::default(),
            comp: Compressor::default(),
            held: [0; 128],
            art: crate::artic::ArtState::default(),
            midi: Vec::with_capacity(256),
            bus_l: vec![0.0; BLOCK],
            bus_r: vec![0.0; BLOCK],
            midifx: MidiFxState::default(),
            inbox: Vec::with_capacity(256),
            extra: Vec::new(),
            delay: Vec::new(),
            delay_pos: 0,
            delay_len: 0,
            gain: None,
            sent: Vec::new(),
        }
    }
}

/// Messaggio MIDI verso una porta di uscita: `delay` = secondi dall'inizio del blocco.
#[derive(Clone, Copy, Debug)]
pub struct MidiOutEvent {
    pub port: u16,
    pub bytes: [u8; 3],
    pub len: u8,
    pub delay: f32,
}

/// Voce del clic audio: legnetto intonato (tono alto) o clic secco (tono basso).
#[derive(Clone, Copy, Default)]
struct ClickVoice {
    t: f32,
    phase: f32,
    freq: f32,
    gain: f32,
    noise: u32,
    active: bool,
}

struct Metronome {
    voices: [ClickVoice; 4],
}

pub struct Engine {
    sr: f32,
    /// Fase 19: preferenze dell'app (Dim, compensazione latenza, reset…).
    pub prefs: crate::psettings::EnginePrefs,
    project: Arc<Project>,
    playing: bool,
    recording: bool,
    pos: f64,
    /// Pre-conteggio: tick totali e rimanenti.
    pre_roll_total: f64,
    pre_roll: f64,
    /// Tick prima del quale si sta contando (conteggio / pre-roll).
    count_until: f64,
    /// Uscita MIDI esterna.
    midi_out: Option<rtrb::Producer<MidiOutEvent>>,
    out_ports: Vec<String>,
    /// Fase 21: stato dell'Environment, orologio (tick) ed eventi verso i channel strip del blocco.
    env_rt: crate::environment::Runtime,
    env_clock: f64,
    env_inject: Vec<(usize, usize, MidiMsg, u8)>,
    /// Impostazioni già inviate alle tracce MIDI esterne (banco, programma, volume, pan).
    ext_sent: Vec<(u64, crate::model::ExtMidi)>,
    capture_idle: bool,
    /// Generatore di MIDI Clock / SPP / MTC e stato della sincronizzazione esterna.
    sync_gen: crate::sync::SyncGen,
    ext_sync: crate::sync::EngineSync,
    sync_buf: Vec<crate::sync::SyncOut>,
    sync_segs: Vec<(usize, usize, f64, f64)>,
    tracks: Vec<TrackRt>,
    plugins: Vec<(u64, Box<dyn PluginProcessor>)>,
    audio: Vec<(u64, Arc<AudioData>)>,
    /// Segmenti del blocco corrente: (primo campione, campioni, tick iniziale).
    segments: Vec<(usize, usize, f64)>,
    reverb: Reverb,
    metro: Metronome,
    events: Vec<Event>,
    /// Messaggi dal vivo da applicare all'inizio del prossimo blocco: (indice traccia, msg).
    live: Vec<(usize, MidiMsg, u8)>,
    tl: Vec<f32>,
    tr: Vec<f32>,
    mix_l: Vec<f32>,
    mix_r: Vec<f32>,
    rev_l: Vec<f32>,
    rev_r: Vec<f32>,
    shared: Arc<Shared>,
    rx: Option<Receiver<Command>>,
    trash: Option<Sender<Box<dyn PluginProcessor>>>,
    rec_tx: Option<Sender<RecordedEvent>>,
    input: Option<InputBus>,
    /// Ingresso del blocco corrente: `in_ch` canali interleaved.
    in_buf: Vec<f32>,
    /// Guadagno lineare per canale d'ingresso (Command::SetInputGain).
    in_gain: [f32; MAX_INPUTS],
    /// Varispeed: uscita del motore in attesa di ricampionamento, posizione di lettura,
    /// pitch shifter (Solo velocità), ingresso grezzo e resto frazionario dell'ingresso.
    vs_l: Vec<f32>,
    vs_r: Vec<f32>,
    vs_pos: f64,
    vs_shift: [crate::varispeed::PitchShifter; 2],
    in_raw: Vec<f32>,
    vs_in_acc: f64,
    in_ch: usize,
    capture: Option<rtrb::Producer<CaptureChunk>>,
    repeat: Option<NoteRepeat>,
    /// Ordine di elaborazione delle tracce (le principali degli stack di somma dopo le secondarie).
    order: Vec<usize>,
    /// Rendering di una sola traccia prima del fader (Freeze). Solo per il rendering offline.
    pub freeze_track: Option<u64>,
    /// Anteprima di un file (browser): dati e posizione in secondi.
    preview: Option<(Arc<AudioData>, f64)>,
    /// Strumento Solo: unica regione udibile.
    solo_region: Vec<u64>,
    /// Surround e Spatial Audio (bus multicanale, oggetti, master surround).
    sur: crate::surround::SurroundRt,
    /// Bus 1…64: ingressi dei canali aux.
    buses_l: Vec<f32>,
    buses_r: Vec<f32>,
    /// Ultimo blocco elaborato di ogni traccia (post insert, pre fader) per il sidechain esterno.
    sc_last: Vec<(Vec<f32>, Vec<f32>)>,
    overrides: Vec<(u64, AutoParam)>,
    /// Latenza dei plug-in caricati: (uid, campioni).
    latencies: Vec<(u64, u32)>,
    /// Ritardo di compensazione per traccia (campioni).
    pdc: Vec<usize>,
    /// La traccia è udibile rispetto ai solo (calcolato a ogni cambio del progetto).
    solo_ok: Vec<bool>,
    master_gain: Option<f32>,
    master_ceq: crate::chaneq::EqProc,
    /// Slot «Effetti di Sonora» del canale Stereo Out.
    master_fx: crate::audiofx::FxEffState,
    master_comp: Compressor,
    /// Blocchi dall'ultimo controllo della latenza dei plug-in.
    latency_check: u32,
    /// Traccia (indice) che riceve gli eventi di ogni traccia: sé stessa o il channel strip condiviso.
    route: Vec<usize>,
    /// Inizi delle note della traccia groove.
    groove: Vec<u64>,
    ports: Vec<String>,
    focus: u64,
    /// Al prossimo blocco si suonano le note già iniziate (Chase).
    chase: bool,
    /// Il prossimo chase nasce da un salto del ciclo.
    chase_cycle: bool,
    /// Freeze "Source Only": rendering senza effetti.
    pub freeze_source: bool,
}

struct NoteRepeat {
    rate: u64,
    gate: f32,
    /// Velocity fissa (0 = come suonata).
    vel: u8,
    /// Velocity delle note tenute (0 = non tenuta).
    held: [u8; 128],
    track: usize,
    /// Posizione libera (tick) quando il trasporto è fermo.
    free: f64,
}

impl Engine {
    pub fn new(sample_rate: f32, project: Arc<Project>) -> Self {
        let mut e = Engine {
            sr: sample_rate,
            project: Arc::new(Project::default()),
            playing: false,
            recording: false,
            pos: 0.0,
            pre_roll_total: 0.0,
            pre_roll: 0.0,
            count_until: f64::NEG_INFINITY,
            midi_out: None,
            out_ports: Vec::new(),
            env_rt: crate::environment::Runtime::new(),
            env_clock: 0.0,
            env_inject: Vec::new(),
            ext_sent: Vec::new(),
            capture_idle: false,
            sync_gen: Default::default(),
            ext_sync: Default::default(),
            sync_buf: Vec::with_capacity(256),
            sync_segs: Vec::with_capacity(8),
            tracks: Vec::new(),
            plugins: Vec::new(),
            audio: Vec::new(),
            segments: Vec::with_capacity(8),
            reverb: Reverb::new(sample_rate),
            metro: Metronome { voices: [ClickVoice::default(); 4] },
            events: Vec::with_capacity(1024),
            live: Vec::with_capacity(256),
            tl: vec![0.0; BLOCK],
            tr: vec![0.0; BLOCK],
            mix_l: vec![0.0; BLOCK],
            mix_r: vec![0.0; BLOCK],
            rev_l: vec![0.0; BLOCK],
            rev_r: vec![0.0; BLOCK],
            shared: Arc::new(Shared::new()),
            rx: None,
            trash: None,
            rec_tx: None,
            input: None,
            in_buf: vec![0.0; BLOCK * MAX_INPUTS],
            in_gain: [1.0; MAX_INPUTS],
            vs_l: Vec::with_capacity(BLOCK * 8),
            vs_r: Vec::with_capacity(BLOCK * 8),
            vs_pos: 0.0,
            vs_shift: [crate::varispeed::PitchShifter::new(sample_rate), crate::varispeed::PitchShifter::new(sample_rate)],
            in_raw: vec![0.0; BLOCK * 3 * MAX_INPUTS],
            vs_in_acc: 0.0,
            in_ch: 0,
            capture: None,
            repeat: None,
            order: Vec::new(),
            freeze_track: None,
            preview: None,
            solo_region: Vec::new(),
            buses_l: vec![0.0; BUSES * BLOCK],
            buses_r: vec![0.0; BUSES * BLOCK],
            sc_last: Vec::new(),
            overrides: Vec::new(),
            latencies: Vec::new(),
            pdc: Vec::new(),
            solo_ok: Vec::new(),
            master_gain: None,
            master_ceq: Default::default(),
            master_fx: Default::default(),
            master_comp: Compressor::default(),
            latency_check: 0,
            route: Vec::new(),
            groove: Vec::new(),
            ports: Vec::new(),
            focus: 0,
            prefs: Default::default(),
            chase: false,
            chase_cycle: false,
            freeze_source: false,
            sur: Default::default(),
        };
        e.set_project(project);
        e
    }

    /// Crea un motore collegato ai canali verso l'interfaccia.
    pub fn with_channel(sample_rate: f32, project: Arc<Project>) -> (Engine, EngineHandles) {
        let (tx, rx) = channel();
        let (trash_tx, trash_rx) = channel();
        let (rec_tx, rec_rx) = channel();
        let mut e = Engine::new(sample_rate, project);
        e.rx = Some(rx);
        e.trash = Some(trash_tx);
        e.rec_tx = Some(rec_tx);
        let (cap_tx, cap_rx) = rtrb::RingBuffer::new(1024);
        e.capture = Some(cap_tx);
        let shared = e.shared.clone();
        (e, EngineHandles { tx, shared, trash: trash_rx, recorded: rec_rx, capture: cap_rx })
    }

    /// Parte surround del motore (bounce surround ed esportazione ADM BWF).
    pub fn surround_rt(&mut self) -> &mut crate::surround::SurroundRt {
        &mut self.sur
    }

    pub fn shared(&self) -> Arc<Shared> {
        self.shared.clone()
    }

    pub fn sample_rate(&self) -> f32 {
        self.sr
    }

    pub fn position(&self) -> f64 {
        self.pos
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn active_voices(&self) -> usize {
        self.tracks.iter().map(|t| t.synth.active_voices() + t.drums.active_voices()).sum()
    }

    fn set_project(&mut self, p: Arc<Project>) {
        // Cartelle: il motore suona sempre il progetto appiattito.
        let p = if p.needs_engine_view() { Arc::new(p.engine_view()) } else { p };
        // Riallinea lo stato runtime all'ordine delle tracce, conservando le voci.
        let mut old = std::mem::take(&mut self.tracks);
        for t in &p.tracks {
            if let Some(i) = old.iter().position(|r| r.id == t.id) {
                self.tracks.push(old.swap_remove(i));
            } else {
                self.tracks.push(TrackRt::new(t.id));
            }
        }
        // Accordatura del progetto per gli strumenti inclusi (solo se diversa da quella equabile).
        let tun = &p.settings.ext.tuning;
        let want = (*tun != crate::psettings::Tuning::default()).then(|| tun.clone());
        for rt in &mut self.tracks {
            if rt.synth.tuning.as_deref() != want.as_ref() {
                rt.synth.tuning = want.clone().map(Box::new);
            }
        }
        self.route = p.tracks.iter().enumerate().map(|(i, t)| t.channel_of.and_then(|o| p.tracks.iter().position(|x| x.id == o && x.channel_of.is_none())).unwrap_or(i)).collect();
        self.groove = groove_onsets(&p);
        self.env_rt.on_project(&self.project.environment, &p.environment);
        self.project = p;
        self.rebuild_graph();
    }

    /// Ordine di elaborazione, solo e compensazione della latenza.
    fn rebuild_graph(&mut self) {
        let p = &self.project;
        let n = p.tracks.len();
        let idx = |id: u64| p.tracks.iter().position(|t| t.id == id);
        let aux_of = |b: u8| p.tracks.iter().position(|t| t.aux_input == Some(b));
        // Prima le tracce normali, poi le principali degli stack di somma, infine i canali aux
        // in ordine di dipendenza (un aux dopo tutto ciò che alimenta il suo bus).
        self.order.clear();
        let summing = |t: &Track| t.stack == Some(crate::model::StackKind::Summing);
        let mut placed = vec![false; n];
        for pass in 0..2 {
            for (i, t) in p.tracks.iter().enumerate() {
                if !t.is_aux_channel() && summing(t) == (pass == 1) {
                    self.order.push(i);
                    placed[i] = true;
                }
            }
        }
        let mut remaining: Vec<usize> = (0..n).filter(|&i| !placed[i]).collect();
        while !remaining.is_empty() {
            let ready = remaining.iter().position(|&i| {
                let t = &p.tracks[i];
                let src_ok = t.plugin_out.is_none_or(|po| idx(po.track).is_none_or(|s| placed[s]));
                let bus_ok = t.aux_input.is_none_or(|b| p.tracks.iter().enumerate().all(|(j, o)| j == i || placed[j] || !(o.output == Output::Bus(b) || o.sends.iter().any(|s| s.on && s.bus == b))));
                src_ok && bus_ok
            });
            // Un ciclo di instradamento non si può risolvere: si procede comunque.
            let k = ready.unwrap_or(0);
            let i = remaining.remove(k);
            placed[i] = true;
            self.order.push(i);
        }

        // Solo: tracce in solo (anche tramite stack o VCA), più i canali aux che ricevono il loro audio
        // e le sorgenti di un aux messo in solo (come in Logic).
        let any = p.tracks.iter().any(|t| t.solo);
        self.solo_ok = vec![!any; n];
        if any {
            let direct = |t: &Track| {
                let parent = t.parent.and_then(|q| p.track(q));
                let vca = t.vca_assign.and_then(|q| p.track(q));
                t.solo
                    || parent.is_some_and(|q| q.solo)
                    || vca.is_some_and(|q| q.solo)
                    || (t.stack.is_some() && p.tracks.iter().any(|m| m.parent == Some(t.id) && m.solo))
                    || p.tracks.iter().any(|m| m.channel_of == Some(t.id) && m.solo)
            };
            let mut s: Vec<bool> = p.tracks.iter().map(direct).collect();
            // A monte: sorgenti degli aux in solo.
            let mut up: Vec<bool> = p.tracks.iter().map(|t| t.solo && t.is_aux_channel()).collect();
            for _ in 0..n {
                let mut changed = false;
                for i in 0..n {
                    if !up[i] {
                        continue;
                    }
                    if let Some(b) = p.tracks[i].aux_input {
                        for (j, o) in p.tracks.iter().enumerate() {
                            if !up[j] && (o.output == Output::Bus(b) || o.sends.iter().any(|x| x.on && x.bus == b)) {
                                up[j] = true;
                                changed = true;
                            }
                        }
                    }
                    if let Some(j) = p.tracks[i].plugin_out.and_then(|po| idx(po.track)) {
                        if !up[j] {
                            up[j] = true;
                            changed = true;
                        }
                    }
                }
                if !changed {
                    break;
                }
            }
            for i in 0..n {
                s[i] |= up[i];
            }
            // A valle: gli aux che ricevono audio da tracce in solo.
            for _ in 0..n {
                let mut changed = false;
                for i in 0..n {
                    if !s[i] {
                        continue;
                    }
                    let t = &p.tracks[i];
                    let mut targets: Vec<usize> = t.sends.iter().filter(|x| x.on).filter_map(|x| aux_of(x.bus)).collect();
                    if let Output::Bus(b) = t.output {
                        targets.extend(aux_of(b));
                    }
                    targets.extend(p.tracks.iter().enumerate().filter(|(_, o)| o.plugin_out.is_some_and(|po| po.track == t.id)).map(|(j, _)| j));
                    for j in targets {
                        if !s[j] {
                            s[j] = true;
                            changed = true;
                        }
                    }
                }
                if !changed {
                    break;
                }
            }
            self.solo_ok = s;
        }

        // Compensazione della latenza: ogni percorso verso il master arriva con lo stesso ritardo.
        let lat_of = |uid: u64| self.latencies.iter().find(|(u, _)| *u == uid).map(|(_, l)| *l as usize).unwrap_or(0);
        let own: Vec<usize> = p
            .tracks
            .iter()
            .map(|t| {
                if t.frozen.is_some() {
                    return 0;
                }
                // «Tracce audio e strumenti software»: la latenza dei canali aux non si compensa.
                if self.prefs.pdc == crate::psettings::PdcMode::AudioInstrument && matches!(t.instrument, Instrument::Aux) {
                    return 0;
                }
                let inst = if let Instrument::Plugin(r) = &t.instrument { if r.bypass { 0 } else { lat_of(r.uid) } } else { 0 };
                inst + t.inserts.iter().filter(|r| !r.bypass).map(|r| lat_of(r.uid)).sum::<usize>()
                    + t.sfx.iter().filter(|f| f.enabled()).map(|f| f.latency(self.sr) as usize).sum::<usize>()
            })
            .collect();
        let mut path = vec![usize::MAX; n];
        fn path_of(i: usize, p: &Project, own: &[usize], path: &mut Vec<usize>, depth: usize) -> usize {
            if path[i] != usize::MAX {
                return path[i];
            }
            if depth > 64 {
                return own[i];
            }
            let t = &p.tracks[i];
            let parent = t.parent.and_then(|q| p.tracks.iter().position(|x| x.id == q)).filter(|&q| p.tracks[q].stack == Some(crate::model::StackKind::Summing));
            let next = match (parent, t.output) {
                (Some(q), _) => path_of(q, p, own, path, depth + 1),
                (None, Output::Bus(b)) => p.tracks.iter().position(|x| x.aux_input == Some(b)).filter(|&q| q != i).map(|q| path_of(q, p, own, path, depth + 1)).unwrap_or(0),
                _ => 0,
            };
            path[i] = own[i] + next;
            path[i]
        }
        for i in 0..n {
            path_of(i, p, &own, &mut path, 0);
        }
        let max = path.iter().copied().max().unwrap_or(0);
        self.pdc = if self.prefs.pdc == crate::psettings::PdcMode::Off { vec![0; n] } else { path.iter().map(|&l| max - l).collect() };
    }

    /// Latenza totale compensata (campioni): ritardo aggiunto all'uscita.
    pub fn compensation(&self) -> usize {
        self.pdc.iter().copied().max().unwrap_or(0)
    }

    fn discard(&mut self, proc_: Box<dyn PluginProcessor>) {
        match &self.trash {
            Some(tx) => {
                let _ = tx.send(proc_);
            }
            None => drop(proc_),
        }
    }

    fn track_index(&self, id: u64) -> Option<usize> {
        self.project.tracks.iter().position(|t| t.id == id)
    }

    pub fn handle(&mut self, cmd: Command) {
        match cmd {
            Command::SetProject(p) => self.set_project(p),
            Command::Play => {
                self.playing = true;
                self.chase = true;
                self.start_extras();
            }
            Command::PlayFrom { start, count_until } => {
                self.playing = true;
                self.chase = true;
                self.start_extras();
                self.count_until = count_until;
                self.all_notes_off();
                if start < 0.0 {
                    self.pre_roll_total = -start;
                    self.pre_roll = -start;
                    self.pos = 0.0;
                } else {
                    self.pos = start;
                }
            }
            Command::SetMidiOut(o) => self.midi_out = o,
            Command::SetMidiOutPorts(v) => {
                self.out_ports = v;
                self.ext_sent.clear();
            }
            Command::SetCaptureIdle(b) => self.capture_idle = b,
            Command::SetSync(e) => self.ext_sync = e,
            Command::Stop => {
                self.playing = false;
                self.pre_roll = 0.0;
                self.count_until = f64::NEG_INFINITY;
                self.recording = false;
                self.all_notes_off();
            }
            Command::Seek(tick) => {
                self.pos = tick as f64;
                self.all_notes_off();
                self.chase = self.playing;
            }
            Command::NoteOn { track, pitch, velocity } => self.live_midi(track, MidiMsg::NoteOn { pitch, velocity }, false, None),
            Command::NoteOff { track, pitch } => self.live_midi(track, MidiMsg::NoteOff { pitch, velocity: RELEASE_VELOCITY }, false, None),
            Command::Midi { track, msg } => self.live_midi(track, msg, true, None),
            Command::MidiIn { port, channel, msg } => self.midi_in(port, channel, msg),
            Command::Env(c) => self.env_cmd(c),
            Command::SetMidiPorts(v) => self.ports = v,
            Command::Focus(t) => self.focus = t,
            Command::SetPrefs(p) => {
                self.prefs = p;
                let pr = self.project.clone();
                self.set_project(pr);
            }
            Command::ResetControllers => self.reset_controllers(),
            Command::Panic => {
                self.env_rt.reset();
                for i in 0..self.tracks.len() {
                    for ch in 0..16u8 {
                        self.live.push((i, MidiMsg::Cc { cc: 123, value: 0 }, ch));
                        self.live.push((i, MidiMsg::Cc { cc: 120, value: 0 }, ch));
                    }
                }
            }
            Command::SetRecording(r) => self.recording = r,
            Command::Preview(p) => self.preview = p.map(|d| (d, 0.0)),
            Command::SoloRegions(r) => {
                self.solo_region = r;
                self.all_notes_off();
            }
            Command::AutoOverride(v) => self.overrides = v,
            Command::SetNoteRepeat(r) => {
                self.repeat = r.map(|(rate, gate, vel)| {
                    let mut n = NoteRepeat { rate, gate, vel, held: [0; 128], track: 0, free: 0.0 };
                    if let Some(old) = &self.repeat {
                        n.held = old.held;
                        n.track = old.track;
                    }
                    n
                });
            }
            Command::SetInput(bus) => {
                self.input = bus;
                self.in_ch = 0;
            }
            Command::SetInputGain(g) => {
                for (k, v) in self.in_gain.iter_mut().enumerate() {
                    let db = g.get(k).copied().unwrap_or(0.0);
                    *v = if db.abs() < 1e-6 { 1.0 } else { 10f32.powf(db / 20.0) };
                }
            }
            Command::SetAudio { id, data } => {
                self.audio.retain(|(i, _)| *i != id);
                if let Some(d) = data {
                    self.audio.push((id, d));
                }
            }
            Command::SetPlugin { uid, processor } => {
                if let Some(i) = self.plugins.iter().position(|(u, _)| *u == uid) {
                    let (_, old) = self.plugins.swap_remove(i);
                    self.discard(old);
                }
                self.latencies.retain(|(u, _)| *u != uid);
                if let Some(p) = processor {
                    self.latencies.push((uid, p.latency()));
                    self.plugins.push((uid, p));
                }
                self.rebuild_graph();
            }
        }
    }

    /// MIDI da una porta: va alla traccia con il fuoco e alle tracce con R o I attivi
    /// il cui MIDI Input accetta la porta e il canale (come in Logic).
    fn midi_in(&mut self, port: Option<u8>, channel: u8, msg: MidiMsg) {
        let p = self.project.clone();
        // Impostazioni progetto ▸ MIDI ▸ Filtro ingresso.
        if p.settings.ext.input_filter.blocks(&msg) {
            return;
        }
        // Fase 21: l'evento entra dal Physical Input dell'Environment e arriva alle tracce solo
        // attraverso il Sequencer Input (Environment predefinito = comportamento di sempre).
        let ev = crate::environment::Ev::from_msg(channel, msg);
        self.env_run(|rt, ctx| rt.input(ctx, port, ev));
    }

    /// Canale (1–16) della traccia con il fuoco o dell'oggetto a cui è assegnata (Channelize).
    fn focus_channel(&self, p: &Project) -> u8 {
        let Some(t) = p.tracks.iter().find(|t| t.id == self.focus) else { return 1 };
        if let Some(a) = p.environment.assigned(t.id) {
            if a.sub > 0 {
                return a.sub;
            }
            let c = p.environment.obj(a.obj).map(|o| o.kind.channel()).unwrap_or(0);
            if c > 0 {
                return c;
            }
        }
        t.params.out_channel() + 1
    }

    /// Esegue un'operazione sull'Environment (all'istante dell'orologio) e instrada le uscite.
    fn env_run(&mut self, f: impl FnOnce(&mut crate::environment::Runtime, &crate::environment::Ctx)) {
        let p = self.project.clone();
        let reg = |id: u64| crate::environment::region_data(&p, id);
        let ctx = crate::environment::Ctx { env: &p.environment, regions: &reg, now: self.env_clock, song: self.pos, playing: self.playing, focus_channel: self.focus_channel(&p) };
        let mut rt = std::mem::take(&mut self.env_rt);
        f(&mut rt, &ctx);
        self.env_rt = rt;
        let c = self.env_clock;
        self.env_dispatch(c, 1.0, 1);
    }

    fn env_cmd(&mut self, c: crate::environment::EnvCmd) {
        self.env_run(|rt, ctx| rt.command(ctx, c));
    }

    /// Uscite dell'Environment: porte MIDI, Sequencer Input, channel strip, registrazione, interfaccia.
    fn env_dispatch(&mut self, t0: f64, tpf: f64, n: usize) {
        use crate::environment::{EvType, Out};
        let outs = std::mem::take(&mut self.env_rt.out);
        if outs.is_empty() {
            self.env_rt.publish();
            return;
        }
        let p = self.project.clone();
        let frame = |at: f64| ((at - t0) / tpf.max(1e-9)).max(0.0);
        let mut again: Vec<(u64, crate::environment::Ev, f64)> = Vec::new();
        let mut ui = Vec::new();
        let mut sx: Vec<(String, Vec<u8>)> = Vec::new();
        for o in outs {
            match o {
                Out::Port { port, ev, at } => {
                    if ev.ty == EvType::SysEx {
                        sx.push((port, ev.sysex));
                        continue;
                    }
                    let Some(b) = ev.bytes() else { continue };
                    let delay = frame(at) as f32 / self.sr;
                    let idx: Vec<usize> = if port == crate::environment::PORT_ALL { (0..self.out_ports.len()).collect() } else { self.out_ports.iter().position(|x| *x == port).into_iter().collect() };
                    if let Some(o) = self.midi_out.as_mut() {
                        let mut bytes = [0u8; 3];
                        let len = b.len().min(3);
                        bytes[..len].copy_from_slice(&b[..len]);
                        for k in idx {
                            let _ = o.push(MidiOutEvent { port: k as u16, bytes, len: len as u8, delay });
                        }
                    }
                }
                Out::Seq { ev, channelize, .. } => {
                    if let Some((ch, msg)) = ev.to_msg() {
                        let ch = if channelize { self.focus_channel(&p).clamp(1, 16) - 1 } else { ch };
                        self.seq_in(ev.port, ch, msg);
                    }
                }
                Out::Strip { track, ev, at } => {
                    if let (Some(ti), Some((ch, msg))) = (self.track_index(track), ev.to_msg()) {
                        let f = (frame(at) as usize).min(n.max(1) - 1);
                        self.env_inject.push((ti, f, msg, ch));
                    }
                }
                Out::TrackPlay { track, ev, at } => {
                    // Le regioni dei Touch Tracks suonano attraverso l'oggetto assegnato alla loro traccia.
                    if p.environment.assigned(track).is_some() {
                        again.push((track, ev, at));
                    } else if let (Some(ti), Some((_, msg))) = (self.track_index(track), ev.to_msg()) {
                        let ch = p.tracks[ti].params.out_channel();
                        let f = (frame(at) as usize).min(n.max(1) - 1);
                        let target = self.route.get(ti).copied().unwrap_or(ti);
                        self.env_inject.push((target, f, msg, ch));
                    }
                }
                Out::Record { ev, .. } => {
                    if let (Some(tx), Some((_, msg))) = (&self.rec_tx, ev.to_msg()) {
                        let _ = tx.send(RecordedEvent { track: self.focus, tick: self.pos, msg, playing: self.playing && self.pre_roll == 0.0, art: 0 });
                    }
                }
                Out::Ui(c) => ui.push(c),
            }
        }
        if !ui.is_empty() || !sx.is_empty() {
            if let Ok(mut f) = crate::environment::feedback().lock() {
                f.ui.extend(ui);
                f.sysex.extend(sx);
            }
        }
        if !again.is_empty() {
            let reg = |id: u64| crate::environment::region_data(&p, id);
            let fc = self.focus_channel(&p);
            let mut rt = std::mem::take(&mut self.env_rt);
            for (track, ev, at) in again {
                let ctx = crate::environment::Ctx { env: &p.environment, regions: &reg, now: at, song: self.pos, playing: self.playing, focus_channel: fc };
                rt.track_event(&ctx, track, ev);
            }
            self.env_rt = rt;
            // Un solo livello di rinvio (niente cicli).
            let left: Vec<Out> = std::mem::take(&mut self.env_rt.out).into_iter().filter(|o| !matches!(o, Out::TrackPlay { .. })).collect();
            self.env_rt.out = left;
            self.env_dispatch(t0, tpf, n);
            return;
        }
        self.env_rt.publish();
    }

    /// Evento arrivato al Sequencer Input: traccia con il fuoco e tracce con R/I attivi.
    fn seq_in(&mut self, port: Option<u8>, channel: u8, msg: MidiMsg) {
        let name = port.and_then(|i| self.ports.get(i as usize)).cloned();
        let p = self.project.clone();
        for t in &p.tracks {
            let wanted = t.id == self.focus || ((t.rec_armed || t.input_monitor) && !t.is_audio());
            if wanted && t.params.accepts_input(name.as_deref(), channel) && t.channel_only == false {
                self.live_midi(t.id, msg, t.id == self.focus || t.rec_armed, Some(channel));
            }
        }
    }

    /// Messaggio dal vivo per una traccia: interruttori delle articolazioni, parametri della traccia
    /// (trasposizione, velocity, limiti) e channel strip condiviso.
    fn live_midi(&mut self, track: u64, msg: MidiMsg, capture: bool, _in_ch: Option<u8>) {
        let Some(i) = self.track_index(track) else { return };
        let p = self.project.clone();
        let t = &p.tracks[i];
        let target = self.route.get(i).copied().unwrap_or(i);
        let owner = &p.tracks[target];
        let set = t.articulation.as_ref().or(owner.articulation.as_ref());
        // Interruttori dell'Articulation Set (keyswitch in ingresso).
        if let Some(set) = set {
            match self.tracks[i].art.input(set, &msg, _in_ch.unwrap_or(0)) {
                crate::artic::ArtInput::Pass => {}
                _ => return,
            }
        }
        let art = self.tracks[i].art.current;
        // Tutto ciò che si suona va all'interfaccia: registrazione, "Cattura come registrazione"
        // e inserimento a passi (a trasporto fermo).
        if capture {
            if let Some(tx) = &self.rec_tx {
                let _ = tx.send(RecordedEvent { track, tick: self.pos, msg, playing: self.playing && self.pre_roll == 0.0, art });
            }
            if let Some(rep) = &mut self.repeat {
                match msg {
                    MidiMsg::NoteOn { pitch, velocity } if velocity > 0 => {
                        if rep.track != i {
                            rep.held = [0; 128];
                            rep.track = i;
                        }
                        rep.held[pitch as usize] = velocity;
                        if !self.playing {
                            rep.free = 0.0;
                        }
                    }
                    MidiMsg::NoteOn { pitch, .. } | MidiMsg::NoteOff { pitch, .. } => rep.held[pitch as usize] = 0,
                    _ => {}
                }
            }
        }
        // «Strumento senza MIDI Thru»: si registra ma non si suona.
        if _in_ch.is_some() && p.settings.ext.no_thru_track.is_some_and(|x| x == track || x == owner.id) {
            return;
        }
        // Parametri della traccia applicati in uscita (come in Logic).
        let ch = set.and_then(|s| s.channel_for(art)).unwrap_or(t.params.out_channel());
        let oct = t.params.transpose_oct as i16 * 12;
        let msg = match msg {
            MidiMsg::NoteOn { pitch, velocity } => {
                let pitch = (pitch as i16 + oct).clamp(0, 127) as u8;
                let velocity = (velocity as i16 + t.params.velocity_offset as i16).clamp(1, 127) as u8;
                if !t.params.accepts(pitch, velocity) {
                    return;
                }
                if art > 0 {
                    if let Some(set) = set {
                        for (c, m) in set.output_for(art) {
                            let c = c.unwrap_or(ch);
                            self.live.push((target, m, c));
                            if let MidiMsg::NoteOn { pitch, .. } = m {
                                self.live.push((target, MidiMsg::NoteOff { pitch, velocity: RELEASE_VELOCITY }, c));
                            }
                        }
                    }
                }
                MidiMsg::NoteOn { pitch, velocity }
            }
            MidiMsg::NoteOff { pitch, velocity } => MidiMsg::NoteOff { pitch: (pitch as i16 + oct).clamp(0, 127) as u8, velocity },
            MidiMsg::PolyAftertouch { pitch, value } => MidiMsg::PolyAftertouch { pitch: (pitch as i16 + oct).clamp(0, 127) as u8, value },
            m => m,
        };
        self.live.push((target, msg, ch));
    }

    /// Note Repeat: ripete le note tenute alla risoluzione scelta, a tempo con il brano.
    fn note_repeat(&mut self, n: usize) {
        let Some(rep) = &mut self.repeat else { return };
        if rep.held.iter().all(|v| *v == 0) || rep.track >= self.project.tracks.len() {
            return;
        }
        let rate = rep.rate.max(1) as f64;
        let gate = rep.gate.clamp(0.05, 1.0) as f64 * rate;
        let mut segs: [(usize, usize, f64); 8] = [(0, 0, 0.0); 8];
        let mut count = 0;
        if self.playing && !self.segments.is_empty() {
            for &s in self.segments.iter().take(8) {
                segs[count] = s;
                count += 1;
            }
        } else if !self.playing {
            segs[0] = (0, n, rep.free);
            count = 1;
            let tps = self.project.bpm_at(self.pos.max(0.0) as u64) * PPQ as f64 / 60.0 / self.sr as f64;
            rep.free += n as f64 * tps;
        }
        let track = rep.track;
        let mut held = rep.held;
        if rep.vel > 0 {
            for v in held.iter_mut().filter(|v| **v > 0) {
                *v = rep.vel;
            }
        }
        let tid = self.project.tracks[track].id;
        let recording = self.playing && self.pre_roll == 0.0;
        for &(f0, len, tick0) in &segs[..count] {
            let tps = if self.playing { self.tps_at(tick0) } else { self.project.bpm_at(self.pos.max(0.0) as u64) * PPQ as f64 / 60.0 / self.sr as f64 };
            let end = tick0 + len as f64 * tps;
            // Il primo colpo è già stato suonato alla pressione del tasto: si parte dalla griglia successiva.
            let mut g = (tick0 / rate).floor() * rate;
            while g < end {
                for (k, at) in [(EvKind::Off, g + gate), (EvKind::Off, g), (EvKind::On, g)] {
                    if at < tick0 || at >= end || (at <= 0.0 && !self.playing) {
                        continue;
                    }
                    let frame = f0 + (((at - tick0) / tps) as usize).min(len.saturating_sub(1));
                    for (p, &v) in held.iter().enumerate() {
                        if v == 0 {
                            continue;
                        }
                        let ch = self.project.tracks[track].params.out_channel();
                        self.events.push(Event::note(frame, k, track, p as u8, v, ch));
                        if recording {
                            if let Some(tx) = &self.rec_tx {
                                let msg = if k == EvKind::On { MidiMsg::NoteOn { pitch: p as u8, velocity: v } } else { MidiMsg::NoteOff { pitch: p as u8, velocity: RELEASE_VELOCITY } };
                                let _ = tx.send(RecordedEvent { track: tid, tick: at, msg, playing: true, art: 0 });
                            }
                        }
                    }
                }
                g += rate;
            }
        }
        self.events.sort_by_key(|e| (e.frame, e.kind));
    }

    /// All'avvio: reset MIDI completo prima del chase (se richiesto) e pre-roll di riproduzione
    /// pari alla compensazione della latenza, così i transienti sulla posizione di partenza non si perdono.
    fn start_extras(&mut self) {
        if self.project.settings.ext.chase.full_reset {
            self.reset_controllers();
        }
        if self.prefs.playback_preroll && self.pre_roll == 0.0 {
            let comp = self.compensation();
            if comp > 0 && self.pos > 0.0 {
                let tps = self.tps_at(self.pos);
                self.pos = (self.pos - comp as f64 * tps).max(0.0);
            }
        }
    }

    /// Invia i messaggi di reset scelti: agli strumenti software sulle tracce e, per il MIDI
    /// esterno, su tutti i canali di tutte le porte di uscita (Impostazioni ▸ MIDI ▸ Messaggi di reset).
    fn reset_controllers(&mut self) {
        let sw = self.prefs.reset.messages(false);
        for i in 0..self.tracks.len() {
            if self.project.tracks.get(i).is_some_and(|t| t.ext_midi.is_some()) {
                continue;
            }
            for m in &sw {
                self.live.push((i, *m, 0));
            }
        }
        let ext = self.prefs.reset.messages(true);
        if let Some(o) = self.midi_out.as_mut() {
            for port in 0..self.out_ports.len() {
                for ch in 0..16u8 {
                    for m in &ext {
                        let (b, len) = m.bytes(ch);
                        let mut bytes = [0u8; 3];
                        let len = len.min(3);
                        bytes[..len].copy_from_slice(&b[..len]);
                        let _ = o.push(MidiOutEvent { port: port as u16, bytes, len: len as u8, delay: 0.0 });
                    }
                }
            }
        }
        // «Invia le impostazioni degli strumenti usati al reset»: si rimandano banco, programma, volume, pan.
        if self.prefs.reset.ext_send_inst_settings {
            self.ext_sent.clear();
        }
    }

    fn all_notes_off(&mut self) {
        for i in 0..self.tracks.len() {
            if self.project.tracks.get(i).is_some_and(|t| t.params.no_reset) {
                continue;
            }
            self.live.push((i, MidiMsg::Cc { cc: 123, value: 0 }, 0));
        }
    }

    /// La registrazione è effettiva in `tick` (finito il conteggio, dentro il punch automatico)?
    fn rec_active(&self, tick: f64) -> bool {
        if self.pre_roll > 0.0 || tick < self.count_until {
            return false;
        }
        let p = &self.project;
        !(p.punch_enabled && p.punch_end > p.punch_start) || (tick >= p.punch_start as f64 && tick < p.punch_end as f64)
    }

    /// Tick per campione al tempo in vigore in `tick`.
    fn tps_at(&self, tick: f64) -> f64 {
        self.project.bpm_at(tick.max(0.0) as u64) * PPQ as f64 / (60.0 * self.sr as f64)
    }

    /// Raccoglie gli eventi dei `seg` campioni che iniziano al tick `start` (campione `base`).
    /// L'appartenenza di un evento al segmento è decisa in campioni (con arrotondamento
    /// tollerante), così un evento sul confine finisce sempre in uno solo dei due blocchi.
    /// Fase 21: tracce assegnate a strumenti dell'Environment con ritardo negativo. Le note si leggono
    /// in anticipo di `adv` tick (finestra [start+adv, end+adv)); dopo un salto (avvio, ciclo) la finestra
    /// parte da `start` (le note già «passate» escono subito), prima del ritorno del ciclo si ferma a `end`.
    fn collect_advanced(&mut self, start: f64, end: f64, base: usize, tps: f64, seg: usize, jumped: bool, wrap: bool) {
        let p = self.project.clone();
        let tick_per_ms = p.bpm_at(start.max(0.0) as u64) * PPQ as f64 / 60_000.0;
        let groove = std::mem::take(&mut self.groove);
        let solo = self.solo_region.clone();
        for ti in 0..p.tracks.len() {
            let adv = p.environment.advance_ms(p.tracks[ti].id) * tick_per_ms;
            if adv <= 0.0 {
                continue;
            }
            let target = self.route.get(ti).copied().unwrap_or(ti);
            let (lo, hi) = advance_window(start, end, adv, jumped, wrap);
            let events = &mut self.events;
            let frame_of = |tick: i64| -> Option<usize> {
                let t = tick as f64;
                (t >= lo && t < hi).then(|| base + (((t - adv - start) / tps).max(0.0) as usize).min(seg.saturating_sub(1)))
            };
            track_notes(&p, ti, &groove, lo, hi, &solo, |n| {
                let on = frame_of(n.on);
                if let Some(f) = on {
                    events.push(Event::note(f, EvKind::On, target, n.pitch, n.velocity, n.channel));
                }
                if let Some(f) = frame_of(n.off) {
                    let kind = if on == Some(f) { EvKind::LateOff } else { EvKind::Off };
                    events.push(Event::note(f, kind, target, n.pitch, 0, n.channel));
                }
            });
        }
        self.groove = groove;
    }

    fn collect(&mut self, start: f64, end: f64, base: usize, tps: f64, seg: usize, hard_end: bool) {
        let frame_of = |tick: i64| -> Option<usize> {
            // Segmento che termina su un confine (fine ciclo, cambio tempo): esclusivo.
            if hard_end && tick as f64 >= end - 1e-6 {
                return None;
            }
            let f = (tick as f64 - start) / tps;
            let r = f.round();
            let f = if (f - r).abs() < 1e-4 { r } else { f.floor() };
            (f >= 0.0 && (f as usize) < seg).then(|| base + f as usize)
        };
        let p = self.project.clone();
        let groove = std::mem::take(&mut self.groove);
        let solo = self.solo_region.clone();
        for ti in 0..p.tracks.len() {
            let target = self.route.get(ti).copied().unwrap_or(ti);
            let t = &p.tracks[ti];
            // Note lette in anticipo da `collect_advanced`.
            if p.environment.advance_ms(t.id) > 0.0 {
                continue;
            }
            let owner = &p.tracks[target];
            let arts = t.articulation.as_ref().or(owner.articulation.as_ref());
            // Ingresso MIDI interno: le tracce che ascoltano questa ricevono le stesse note.
            let listeners: Vec<usize> = p.tracks.iter().enumerate().filter(|(j, o)| *j != ti && o.params.internal_in == Some(t.id) && !o.off).map(|(j, _)| self.route.get(j).copied().unwrap_or(j)).collect();
            let events = &mut self.events;
            track_notes(&p, ti, &groove, start, end, &solo, |n| {
                for &l in &listeners {
                    if let Some(f) = frame_of(n.on) {
                        events.push(Event::note(f, EvKind::On, l, n.pitch, n.velocity, n.channel));
                    }
                    if let Some(f) = frame_of(n.off) {
                        let kind = if frame_of(n.on) == Some(f) { EvKind::LateOff } else { EvKind::Off };
                        events.push(Event::note(f, kind, l, n.pitch, 0, n.channel));
                    }
                }
                let on_frame = frame_of(n.on);
                if let Some(f) = on_frame {
                    if n.art > 0 {
                        if let Some(set) = arts {
                            for (c, m) in set.output_for(n.art) {
                                let c = c.unwrap_or(n.channel);
                                events.push(Event { frame: f, kind: EvKind::Msg, track: target, pitch: 0, velocity: 0, channel: c, msg: m });
                                if let MidiMsg::NoteOn { pitch, .. } = m {
                                    events.push(Event { frame: f, kind: EvKind::Msg, track: target, pitch: 0, velocity: 0, channel: c, msg: MidiMsg::NoteOff { pitch, velocity: RELEASE_VELOCITY } });
                                }
                            }
                        }
                    }
                    events.push(Event::note(f, EvKind::On, target, n.pitch, n.velocity, n.channel));
                }
                if let Some(f) = frame_of(n.off) {
                    let kind = if on_frame == Some(f) { EvKind::LateOff } else { EvKind::Off };
                    events.push(Event::note(f, kind, target, n.pitch, 0, n.channel));
                }
            });
        }
        // Eventi controller delle regioni (con le ripetizioni delle regioni in loop).
        for ti in 0..p.tracks.len() {
            let t = &p.tracks[ti];
            if t.off || t.mute {
                continue;
            }
            let target = self.route.get(ti).copied().unwrap_or(ti);
            let tch = t.params.out_channel();
            for r in t.regions.iter().filter(|r| !r.muted && !r.ctrl.is_empty() && r.audio.is_none()) {
                let play_end = p.region_play_end(t, r);
                if (play_end as f64) < start || (r.start as f64) > end {
                    continue;
                }
                let len = r.length.max(1);
                let mut k = (start as u64).saturating_sub(r.start) / len;
                k = k.saturating_sub(1);
                loop {
                    let base = r.start + k * len;
                    if base as f64 > end || base >= play_end || (k > 0 && !r.looped) {
                        break;
                    }
                    for e in &r.ctrl {
                        let at = base + e.tick;
                        if e.tick >= len || at >= play_end {
                            continue;
                        }
                        if let Some(f) = frame_of(at as i64) {
                            let c = if e.channel == 0 { tch } else { e.channel.clamp(1, 16) - 1 };
                            self.events.push(Event { frame: f, kind: EvKind::Msg, track: target, pitch: 0, velocity: 0, channel: c, msg: e.to_msg() });
                        }
                    }
                    // Impostazioni progetto ▸ MIDI ▸ Lunghezza clip: valori di riposo alla fine della
                    // regione per i tipi di evento presenti.
                    let rend = (base + len).min(play_end);
                    if !(r.looped && base + len < play_end) {
                        if let Some(f) = frame_of(rend as i64) {
                            let mut done: Vec<(crate::model::CtrlKind, u8, u8)> = Vec::new();
                            for e in r.ctrl.iter().filter(|e| e.tick < len) {
                                let c = if e.channel == 0 { tch } else { e.channel.clamp(1, 16) - 1 };
                                let key = (e.kind, if e.kind == crate::model::CtrlKind::Control { e.num } else { 0 }, c);
                                if done.contains(&key) {
                                    continue;
                                }
                                done.push(key);
                                if let Some(m) = p.settings.ext.clip_length.reset_for(e.kind, e.num) {
                                    self.events.push(Event { frame: f, kind: EvKind::Msg, track: target, pitch: 0, velocity: 0, channel: c, msg: m });
                                }
                            }
                        }
                    }
                    k += 1;
                }
            }
        }
        self.groove = groove;
        let counting = start < self.count_until;
        if p.click.audible(p.metronome, counting, self.recording) {
            let mut clicks = Vec::new();
            // Finestra allargata di un paio di tick: è frame_of a decidere il blocco di ogni colpo
            // (come per le note), così un colpo sul confine tra due blocchi non va perso.
            metro_clicks(&p, start - 2.0, end + 2.0, &mut clicks);
            for (t, unit) in clicks {
                if let Some(frame) = frame_of(t) {
                    self.push_click(frame, unit, tps);
                }
            }
        }
    }

    /// MIDI Clock / SPP / MTC del blocco verso le porte scelte in Sincronizzazione ▸ MIDI.
    fn sync_out(&mut self, _n: usize) {
        if !crate::sync::transmits(&self.project.sync) {
            return;
        }
        self.sync_segs.clear();
        for &(f, l, t) in &self.segments {
            let tps = self.tps_at(t);
            self.sync_segs.push((f, l, t, tps));
        }
        let pdc = self.compensation() as f64 / self.sr.max(1.0) as f64;
        let factor = (self.project.varispeed.factor() * self.ext_sync.speed).max(1e-3);
        let mut out = std::mem::take(&mut self.sync_buf);
        out.clear();
        self.sync_gen.process(&self.project, &self.out_ports, self.sr as f64, self.playing, self.pos, &self.sync_segs, pdc, &self.ext_sync, &mut out);
        if let Some(o) = self.midi_out.as_mut() {
            for e in &out {
                let _ = o.push(MidiOutEvent { port: e.port, bytes: e.bytes, len: e.len, delay: e.delay / factor as f32 });
            }
        }
        self.sync_buf = out;
    }

    /// Accoda un colpo del metronomo (audio e/o MIDI) per l'unità ritmica `unit`.
    fn push_click(&mut self, frame: usize, unit: usize, _tps: f64) {
        // Clic MIDI dell'Environment collegato con cavi: le note passano dal grafo.
        if let Some(obj) = self.project.environment.click_cabled() {
            let c = self.project.click.clone();
            if c.midi_click {
                let ch = c.midi_channels[unit].clamp(1, 16) - 1;
                let (note, vel) = (c.midi_notes[unit] & 0x7f, c.midi_velocities[unit].clamp(1, 127));
                let at = self.env_clock + frame as f64 * _tps;
                self.env_run(|rt, ctx| {
                    let ctx = crate::environment::Ctx { now: at, ..*ctx };
                    rt.from_object(&ctx, obj, crate::environment::Ev::note(ch, note, vel));
                    let ctx2 = crate::environment::Ctx { now: at + 30.0, ..ctx };
                    rt.from_object(&ctx2, obj, crate::environment::Ev::note(ch, note, 0));
                });
            }
            if c.audio_click {
                self.events.push(Event::note(frame, EvKind::On, METRO, c.notes[unit], c.velocities[unit], unit as u8));
            }
            return;
        }
        let c = &self.project.click;
        if c.audio_click {
            self.events.push(Event::note(frame, EvKind::On, METRO, c.notes[unit], c.velocities[unit], unit as u8));
        }
        if c.midi_click {
            if let Some(port) = self.out_ports.iter().position(|n| *n == c.midi_port) {
                let ch = c.midi_channels[unit].clamp(1, 16) - 1;
                let delay = frame as f32 / self.sr;
                let note = c.midi_notes[unit] & 0x7f;
                let vel = c.midi_velocities[unit].clamp(1, 127);
                if let Some(o) = self.midi_out.as_mut() {
                    let _ = o.push(MidiOutEvent { port: port as u16, bytes: [0x90 | ch, note, vel], len: 3, delay });
                    let _ = o.push(MidiOutEvent { port: port as u16, bytes: [0x80 | ch, note, 0], len: 3, delay: delay + 0.03 });
                }
            }
        }
    }

    /// Chase: suona dal punto `at` le note iniziate prima e ancora in corso (al campione `frame`)
    /// e invia l'ultimo valore dei controller scelti in Impostazioni progetto ▸ MIDI ▸ Chase.
    fn chase_notes(&mut self, at: f64, frame: usize) {
        let p = self.project.clone();
        let ce = p.settings.ext.chase;
        let from_cycle = std::mem::take(&mut self.chase_cycle);
        if from_cycle && !ce.on_cycle_jump {
            return;
        }
        let notes = p.settings.chase_notes && !(from_cycle && !ce.cycle_notes);
        let groove = std::mem::take(&mut self.groove);
        for ti in 0..p.tracks.len() {
            let t = &p.tracks[ti];
            let target = self.route.get(ti).copied().unwrap_or(ti);
            // Controller: ultimo evento di ogni tipo prima del punto di partenza.
            let mut last: Vec<((crate::model::CtrlKind, u8, u8), u64, MidiMsg)> = Vec::new();
            let mut sustain_from: Option<u64> = None;
            let mut pedal: Vec<(u64, bool)> = Vec::new();
            if !t.off {
                let tch = t.params.out_channel();
                for r in t.regions.iter().filter(|r| !r.muted && r.audio.is_none() && (r.start as f64) < at) {
                    for e in &r.ctrl {
                        let abs = r.start + e.tick;
                        if e.tick >= r.length.max(1) || abs as f64 >= at {
                            continue;
                        }
                        if e.kind == crate::model::CtrlKind::Control && e.num == 64 {
                            pedal.push((abs, e.value >= 64));
                        }
                        if !ce.wants(e.kind, e.num) {
                            continue;
                        }
                        let c = if e.channel == 0 { tch } else { e.channel.clamp(1, 16) - 1 };
                        // «Insegui i canali separati negli strumenti Tutti i canali».
                        let key = (e.kind, e.num, if ce.separate_channels { c } else { 0 });
                        match last.iter_mut().find(|x| x.0 == key) {
                            Some(x) if x.1 <= abs => {
                                x.1 = abs;
                                x.2 = e.to_msg();
                            }
                            Some(_) => {}
                            None => last.push((key, abs, e.to_msg())),
                        }
                    }
                }
                // Pedale premuto al punto di partenza: da quando (ultima pressione senza rilascio).
                pedal.sort_by_key(|x| x.0);
                for (at_, down) in pedal {
                    sustain_from = if down { sustain_from.or(Some(at_)) } else { None };
                }
                for (k, _, m) in &last {
                    let ch = if ce.separate_channels { k.2 } else { tch };
                    self.events.push(Event { frame, kind: EvKind::Msg, track: target, pitch: 0, velocity: 0, channel: ch, msg: *m });
                }
            }
            if !notes || (t.no_transpose && !p.settings.chase_no_transpose) || matches!(t.instrument, Instrument::Drums(_)) {
                continue;
            }
            let events = &mut self.events;
            // Note sostenute: finite prima del punto ma ancora tenute dal pedale (CC 64).
            let sus = if ce.sustained { sustain_from } else { None };
            let a = sus.map(|s| s as f64).unwrap_or(at).min(at);
            track_notes(&p, ti, &groove, a, at, &self.solo_region, |n| {
                let held = (n.off as f64) > at + 1.0;
                let sustained = sus.is_some_and(|s| n.off >= s as i64) && (n.off as f64) <= at + 1.0;
                if (n.on as f64) < at - 0.5 && (held || sustained) {
                    events.push(Event::note(frame, EvKind::On, target, n.pitch, n.velocity, n.channel));
                }
            });
        }
        self.groove = groove;
    }

    /// Calcola gli eventi del blocco e avanza la posizione.
    fn schedule(&mut self, frames: usize) {
        self.events.clear();
        self.segments.clear();
        if !self.playing {
            return;
        }
        let mut frame = 0;

        // Pre-conteggio: solo metronomo, la posizione resta ferma.
        if self.pre_roll > 0.0 {
            let tps = self.tps_at(self.pos);
            let seg = ((self.pre_roll / tps).ceil() as usize).clamp(1, frames);
            // Posizioni negative: [a, b) prima dell'inizio del progetto.
            let a = -self.pre_roll;
            let b = a + seg as f64 * tps;
            let p = self.project.clone();
            if p.click.audible(p.metronome, a < self.count_until, self.recording) {
                let mut clicks = Vec::new();
                metro_clicks(&p, a, b, &mut clicks);
                for (t, unit) in clicks {
                    let f = (((t as f64) - a) / tps + 1e-6) as usize;
                    self.push_click(f.min(frames - 1), unit, tps);
                }
            }
            self.pre_roll = (self.pre_roll - seg as f64 * tps).max(0.0);
            if self.pre_roll < 1e-6 {
                self.pre_roll = 0.0;
            }
            frame = seg;
        }

        let cycle = self.project.loop_enabled && self.project.loop_end > self.project.loop_start;
        // Skip Cycle: la parte tra i locatori viene saltata invece di ripetuta.
        let skip = cycle && self.project.skip_cycle;
        let (loop_on, ls, le) = (cycle && !skip, self.project.loop_start as f64, self.project.loop_end as f64);
        let mut start = self.pos;
        if loop_on && start >= le {
            start = ls;
        }
        if skip && start >= ls && start < le {
            start = le;
        }
        while frame < frames {
            let tps = self.tps_at(start);
            let remaining = frames - frame;
            let mut end = start + remaining as f64 * tps;
            let mut seg = remaining;
            let mut wrap = false;
            let mut hard_end = false;
            // Primo confine nel blocco: fine del ciclo o cambio di tempo.
            let mut boundary = f64::INFINITY;
            if loop_on && start < le {
                boundary = le;
            }
            if skip && start < ls {
                boundary = ls;
            }
            if let Some(tc) = self.project.next_tempo_change(start) {
                boundary = boundary.min(tc as f64);
            }
            if boundary < end {
                seg = (((boundary - start) / tps).ceil() as usize).clamp(1, remaining);
                end = boundary;
                hard_end = true;
                wrap = (loop_on && boundary == le) || (skip && boundary == ls);
            }
            let jumped = self.chase;
            if std::mem::take(&mut self.chase) {
                self.chase_notes(start, frame);
            }
            self.collect(start, end, frame, tps, seg, hard_end);
            self.collect_advanced(start, end, frame, tps, seg, jumped, wrap);
            self.segments.push((frame, seg, start));
            frame += seg;
            if wrap {
                for ti in 0..self.project.tracks.len() {
                    if self.project.tracks[ti].params.no_reset {
                        continue;
                    }
                    self.events.push(Event::note(frame.min(frames - 1), EvKind::AllOff, ti, 0, 0, 0));
                }
                start = if skip { le } else { ls };
                self.chase = true;
                self.chase_cycle = true;
            } else {
                start = end;
            }
        }
        self.pos = start;
        for e in &mut self.events {
            e.frame = e.frame.min(frames - 1);
        }
        self.events.sort_by_key(|e| (e.frame, e.kind));
    }

    /// Elabora un buffer interleaved di `channels` canali (i primi due ricevono L/R).
    pub fn process(&mut self, out: &mut [f32], channels: usize) {
        let t0 = std::time::Instant::now();
        self.process_inner(out, channels);
        let frames = out.len() / channels.max(1);
        if frames > 0 && self.sr > 0.0 {
            let load = t0.elapsed().as_secs_f32() / (frames as f32 / self.sr);
            // Picco che scende piano, come gli indicatori di Logic.
            let prev = self.shared.cpu_load();
            let v = if load > prev { load } else { prev * 0.97 + load * 0.03 };
            self.shared.cpu.store(v.to_bits(), Ordering::Relaxed);
        }
    }

    fn process_inner(&mut self, out: &mut [f32], channels: usize) {
        let channels = channels.max(1);
        if let Some(rx) = self.rx.take() {
            while let Ok(cmd) = rx.try_recv() {
                self.handle(cmd);
            }
            self.rx = Some(rx);
        }
        let total = out.len() / channels;
        let vs = self.project.varispeed;
        // La sincronizzazione esterna (MTC continuo, MIDI Clock) regola la velocità come un varispeed.
        let factor = vs.factor() * self.ext_sync.speed;
        if (factor - 1.0).abs() > 1e-9 {
            // Varispeed: il motore produce `factor` campioni per ogni campione d'uscita, poi si
            // ricampiona (velocità e altezza insieme, come un nastro).
            let ratio = (1.0 / vs.factor()) as f32;
            let speed_only = vs.on && vs.mode == crate::varispeed::VarispeedMode::SpeedOnly;
            for i in 0..total {
                let need = self.vs_pos.floor() as usize + 2;
                while self.vs_l.len() < need {
                    self.process_block(BLOCK);
                    self.vs_l.extend_from_slice(&self.mix_l[..BLOCK]);
                    self.vs_r.extend_from_slice(&self.mix_r[..BLOCK]);
                }
                let k = self.vs_pos.floor() as usize;
                let fr = (self.vs_pos - k as f64) as f32;
                let mut l = self.vs_l[k] * (1.0 - fr) + self.vs_l[k + 1] * fr;
                let mut r = self.vs_r[k] * (1.0 - fr) + self.vs_r[k + 1] * fr;
                if speed_only {
                    l = self.vs_shift[0].process(l, ratio);
                    r = self.vs_shift[1].process(r, ratio);
                }
                let o = i * channels;
                out[o] = l;
                if channels > 1 {
                    out[o + 1] = r;
                    for c in 2..channels {
                        out[o + c] = 0.0;
                    }
                }
                self.vs_pos += factor;
            }
            let d = (self.vs_pos.floor() as usize).min(self.vs_l.len());
            self.vs_l.drain(..d);
            self.vs_r.drain(..d);
            self.vs_pos -= d as f64;
        } else {
            self.vs_l.clear();
            self.vs_r.clear();
            self.vs_pos = 0.0;
        }
        let mut done = if (factor - 1.0).abs() > 1e-9 { total } else { 0 };
        while done < total {
            let n = (total - done).min(BLOCK);
            self.process_block(n);
            for i in 0..n {
                let o = (done + i) * channels;
                out[o] = self.mix_l[i];
                if channels > 1 {
                    out[o + 1] = self.mix_r[i];
                    for c in 2..channels {
                        out[o + c] = 0.0;
                    }
                }
            }
            // Uscita multicanale secondo le assegnazioni I/O (o nell'ordine dei canali per il bounce).
            if channels > 2 {
                let p = self.project.clone();
                self.sur.write(&p, &mut out[done * channels..], channels, n);
            }
            done += n;
        }
        self.shared.position.store(self.pos.to_bits(), Ordering::Relaxed);
        self.shared.playing.store(self.playing, Ordering::Relaxed);
        let eff = if self.pre_roll > 0.0 { -self.pre_roll } else { self.pos };
        let left = if self.playing && eff < self.count_until { self.count_until - eff } else { 0.0 };
        self.shared.counting_in.store(left.to_bits(), Ordering::Relaxed);
    }

    /// Legge dal flusso d'ingresso i campioni di questo blocco.
    fn read_input(&mut self, n: usize) {
        let Some(bus) = self.input.as_mut() else {
            self.in_ch = 0;
            return;
        };
        let dev_ch = bus.channels.max(1);
        let ch = dev_ch.min(MAX_INPUTS);
        self.in_ch = ch;
        // Troppi dati accumulati (deriva tra i clock dei dispositivi): si recupera la latenza.
        let avail = bus.consumer.slots();
        let limit = dev_ch * BLOCK * 16;
        if avail > limit {
            let skip = (avail - dev_ch * BLOCK * 2) / dev_ch * dev_ch;
            if let Ok(c) = bus.consumer.read_chunk(skip) {
                c.commit_all();
            }
        }
        // Con il Varispeed il blocco del motore corrisponde a n / fattore campioni del dispositivo.
        let factor = self.project.varispeed.factor() * self.ext_sync.speed;
        let m = if (factor - 1.0).abs() < 1e-9 {
            n
        } else {
            let x = n as f64 / factor + self.vs_in_acc;
            let m = (x.floor() as usize).clamp(1, BLOCK * 3);
            self.vs_in_acc = x - m as f64;
            m
        };
        let want = (m * dev_ch).min(bus.consumer.slots() / dev_ch * dev_ch);
        let buf = &mut self.in_raw[..m * ch];
        buf.iter_mut().for_each(|v| *v = 0.0);
        if want > 0 {
            if let Ok(chunk) = bus.consumer.read_chunk(want) {
                let (a, b) = chunk.as_slices();
                let mut i = 0;
                for &v in a.iter().chain(b.iter()) {
                    let (frame, c) = (i / dev_ch, i % dev_ch);
                    if c < ch {
                        buf[frame * ch + c] = v;
                    }
                    i += 1;
                }
                chunk.commit_all();
            }
        }
        // Ricampionamento lineare da m a n campioni (identità senza Varispeed).
        let out = &mut self.in_buf[..n * ch];
        if m == n {
            out.copy_from_slice(&self.in_raw[..n * ch]);
        } else {
            for j in 0..n {
                let pos = j as f64 * m as f64 / n as f64;
                let k = (pos.floor() as usize).min(m - 1);
                let k1 = (k + 1).min(m - 1);
                let fr = (pos - k as f64) as f32;
                for c in 0..ch {
                    out[j * ch + c] = self.in_raw[k * ch + c] * (1.0 - fr) + self.in_raw[k1 * ch + c] * fr;
                }
            }
        }
        // Guadagno d'ingresso (come il preamplificatore dell'interfaccia: prima di meter e registrazione).
        for c in 0..ch {
            let g = self.in_gain[c];
            if (g - 1.0).abs() > 1e-7 {
                for f in 0..n {
                    self.in_buf[f * ch + c] *= g;
                }
            }
        }
        for c in 0..ch {
            let peak = (0..n).map(|f| self.in_buf[f * ch + c].abs()).fold(0.0f32, f32::max);
            self.shared.inputs[c].store(peak.to_bits(), Ordering::Relaxed);
        }
    }

    /// Accoda l'ingresso dei segmenti suonati (registrazione audio).
    fn capture_input(&mut self, n: usize) {
        if !self.playing && self.capture_idle && self.in_ch > 0 {
            // A trasporto fermo (Accordatore): un blocco con la posizione corrente.
            let ch = self.in_ch;
            let Some(prod) = self.capture.as_mut() else { return };
            let mut chunk = CaptureChunk { tick: self.pos, frames: n as u16, channels: ch as u8, data: [0.0; BLOCK * MAX_INPUTS] };
            chunk.data[..n * ch].copy_from_slice(&self.in_buf[..n * ch]);
            let _ = prod.push(chunk);
            return;
        }
        if !self.playing || self.in_ch == 0 || self.segments.is_empty() {
            return;
        }
        // Si cattura anche in sola riproduzione (Acquisizione flashback, punch rapido): basta una
        // traccia audio abilitata o con il fuoco.
        let focus_audio = self.project.track(self.focus).is_some_and(|t| t.is_audio());
        if !self.recording && !focus_audio && !self.project.tracks.iter().any(|t| matches!(&t.instrument, Instrument::Audio(p) if p.armed)) {
            return;
        }
        let Some(prod) = self.capture.as_mut() else { return };
        let ch = self.in_ch;
        for &(f0, len, tick) in &self.segments {
            let mut chunk = CaptureChunk { tick, frames: len as u16, channels: ch as u8, data: [0.0; BLOCK * MAX_INPUTS] };
            chunk.data[..len * ch].copy_from_slice(&self.in_buf[f0 * ch..(f0 + len) * ch]);
            if prod.push(chunk).is_err() {
                self.shared.capture_overflow.store(true, Ordering::Relaxed);
            }
        }
    }

    fn process_block(&mut self, n: usize) {
        // La latenza di un plug-in può cambiare (es. modalità di qualità): si ricontrolla ogni tanto.
        self.latency_check += 1;
        if self.latency_check >= 256 {
            self.latency_check = 0;
            let mut changed = false;
            for (uid, p) in &self.plugins {
                let l = p.latency();
                match self.latencies.iter_mut().find(|(u, _)| u == uid) {
                    Some(e) if e.1 != l => {
                        e.1 = l;
                        changed = true;
                    }
                    Some(_) => {}
                    None => {
                        self.latencies.push((*uid, l));
                        changed = true;
                    }
                }
            }
            if changed {
                self.rebuild_graph();
            }
        }
        let block_start = self.pos;
        let was_playing = self.playing;
        let rec_active_now = self.recording && self.playing && self.rec_active(block_start);
        self.read_input(n);
        self.schedule(n);
        self.sync_out(n);
        self.note_repeat(n);
        self.capture_input(n);
        let sr = self.sr;
        for b in [&mut self.mix_l, &mut self.mix_r, &mut self.rev_l, &mut self.rev_r] {
            b[..n].iter_mut().for_each(|v| *v = 0.0);
        }
        let project = self.project.clone();
        self.sur.begin(&project, n);
        let any_solo = project.any_solo();
        let transport = Transport {
            playing: was_playing,
            bpm: project.bpm_at(block_start as u64),
            ppq_position: block_start / PPQ as f64,
            beats_per_bar: project.bar_at(block_start.max(0.0) as u64).beats,
            beat_unit: project.bar_at(block_start.max(0.0) as u64).unit,
            bar_start_ppq: project.bar_at(block_start.max(0.0) as u64).start as f64 / PPQ as f64,
            sample_rate: sr as f64,
            cycle: project.loop_enabled.then(|| (project.loop_start as f64 / PPQ as f64, project.loop_end as f64 / PPQ as f64)),
        };
        // Tempo del blocco per gli effetti sincronizzati (Tape Delay).
        crate::audiofx::set_bpm(transport.bpm);
        let live = std::mem::take(&mut self.live);

        for rt in self.tracks.iter_mut() {
            rt.bus_l[..n].iter_mut().for_each(|v| *v = 0.0);
            rt.bus_r[..n].iter_mut().for_each(|v| *v = 0.0);
        }
        self.buses_l.iter_mut().for_each(|v| *v = 0.0);
        self.buses_r.iter_mut().for_each(|v| *v = 0.0);
        // Posizione del blocco per l'automazione e gli effetti MIDI.
        let t0 = self.segments.first().map(|s| s.2).unwrap_or(self.pos.max(0.0));
        let tps_block = if was_playing && !self.segments.is_empty() { self.tps_at(t0) } else { project.bpm_at(self.pos.max(0.0) as u64) * PPQ as f64 / 60.0 / sr as f64 };
        let t1 = match self.segments.last() {
            Some(&(_, len, t)) => t + len as f64 * self.tps_at(t),
            None => t0,
        };
        // Fase 21: eventi delle tracce assegnate a oggetti dell'Environment, poi gli eventi programmati
        // (ripetizioni, arpeggi, Touch Tracks) e l'instradamento delle uscite.
        let env_on: Vec<bool> = project.tracks.iter().map(|t| project.environment.assigned(t.id).is_some()).collect();
        {
            use crate::environment::{Ctx, Ev};
            let t0c = self.env_clock;
            let tpf = tps_block.max(1e-9);
            let until = t0c + n as f64 * tpf;
            let mut evs: Vec<(usize, u64, Ev)> = Vec::new();
            for (ti, on) in env_on.iter().enumerate() {
                if !*on {
                    continue;
                }
                let tid = project.tracks[ti].id;
                for &(_, msg, ch) in live.iter().filter(|l| l.0 == ti) {
                    evs.push((0, tid, Ev::from_msg(ch, msg)));
                }
                for ev in self.events.iter().filter(|e| e.track == ti) {
                    let msg = match ev.kind {
                        EvKind::On => MidiMsg::NoteOn { pitch: ev.pitch, velocity: ev.velocity },
                        EvKind::Off | EvKind::LateOff => MidiMsg::NoteOff { pitch: ev.pitch, velocity: RELEASE_VELOCITY },
                        EvKind::AllOff => MidiMsg::Cc { cc: 123, value: 0 },
                        EvKind::Msg => ev.msg,
                    };
                    evs.push((ev.frame, tid, Ev::from_msg(ev.channel, msg)));
                }
            }
            if !evs.is_empty() || self.env_rt.has_work() {
                evs.sort_by_key(|e| e.0);
                let p = project.clone();
                let fc = self.focus_channel(&p);
                let reg = |id: u64| crate::environment::region_data(&p, id);
                let mut rt = std::mem::take(&mut self.env_rt);
                for (f, tid, e) in evs {
                    let ctx = Ctx { env: &p.environment, regions: &reg, now: t0c + f as f64 * tpf, song: block_start + if was_playing { f as f64 * tpf } else { 0.0 }, playing: was_playing, focus_channel: fc };
                    rt.track_event(&ctx, tid, e);
                }
                let ctx = Ctx { env: &p.environment, regions: &reg, now: t0c, song: block_start, playing: was_playing, focus_channel: fc };
                rt.tick(&ctx, until);
                self.env_rt = rt;
            }
            self.env_dispatch(t0c, tpf, n);
            self.env_clock = until;
        }
        let freeze = self.freeze_track;
        let overrides = std::mem::take(&mut self.overrides);
        // L'automazione si legge in riproduzione; da fermo valgono i controlli (che l'interfaccia porta
        // al valore della curva nel punto del cursore), così si possono provare valori diversi.
        let auto = |t: &Track, p: AutoParam, tick: f64| -> Option<f32> { if !was_playing || overrides.contains(&(t.id, p)) { None } else { t.auto_at(p, tick) } };
        // Un blocco per traccia per la chiave del sidechain esterno.
        if self.sc_last.len() != project.tracks.len() {
            self.sc_last.resize(project.tracks.len(), (Vec::new(), Vec::new()));
        }
        for oi in 0..self.order.len() {
            let ti = self.order[oi];
            let track = &project.tracks[ti];
            // Rendering di una sola traccia prima del fader (Freeze).
            if freeze.is_some_and(|f| f != track.id) {
                continue;
            }
            // Tracce che usano il channel strip di un'altra: i loro eventi vanno a quella.
            if self.route.get(ti).is_some_and(|&r| r != ti) {
                continue;
            }
            // Il VCA non ha audio proprio.
            if track.vca {
                if ti < MAX_METER_TRACKS {
                    self.shared.store_meter(ti * 2, 0.0);
                    self.shared.store_meter(ti * 2 + 1, 0.0);
                }
                continue;
            }
            self.tl[..n].iter_mut().for_each(|v| *v = 0.0);
            self.tr[..n].iter_mut().for_each(|v| *v = 0.0);
            // Ingresso dei canali aux: un bus o un'uscita supplementare di un plug-in.
            if let Some(b) = track.aux_input {
                let o = (b as usize % BUSES) * BLOCK;
                self.tl[..n].copy_from_slice(&self.buses_l[o..o + n]);
                self.tr[..n].copy_from_slice(&self.buses_r[o..o + n]);
            } else if let Some(po) = track.plugin_out {
                if let Some(si) = project.tracks.iter().position(|t| t.id == po.track) {
                    if let Some((el, er)) = self.tracks[si].extra.get((po.pair as usize).saturating_sub(1)) {
                        self.tl[..n].copy_from_slice(&el[..n]);
                        self.tr[..n].copy_from_slice(&er[..n]);
                    }
                }
            }
            let (tl, tr) = (&mut self.tl[..n], &mut self.tr[..n]);
            let rt = &mut self.tracks[ti];
            let frozen_data = if freeze.is_none() { track.frozen.filter(|f| self.audio.iter().any(|(id, _)| id == f)) } else { None };

            // Automazione dei parametri dei plug-in.
            for param in track.auto_params() {
                if let AutoParam::Plugin { uid, id } = param {
                    if let Some(v) = auto(track, param, t0) {
                        let changed = match rt.sent.iter_mut().find(|e| e.0 == uid && e.1 == id) {
                            Some(e) if (e.2 - v).abs() < 1e-6 => false,
                            Some(e) => {
                                e.2 = v;
                                true
                            }
                            None => {
                                rt.sent.push((uid, id, v));
                                true
                            }
                        };
                        if changed {
                            if let Some((_, p)) = self.plugins.iter_mut().find(|(u, _)| *u == uid) {
                                p.set_param(id, v as f64);
                            }
                        }
                    }
                }
            }

            // Freeze "Source Only": il file contiene solo la sorgente, gli effetti restano attivi.
            let source_only = track.params.freeze_mode == crate::model::FreezeMode::SourceOnly;
            if let Some(fid) = frozen_data {
                // Traccia congelata: si riproduce il file del Freeze al posto di strumento (ed effetti).
                if let Some(len) = self.audio.iter().find(|(id, _)| *id == fid).map(|(_, d)| d.frames()) {
                    let clip = crate::model::AudioClip { file: fid, frames: len as u64, ..Default::default() };
                    let w = ClipWindow { rs: 0.0, re: f64::INFINITY, wa: 0.0, wb: f64::INFINITY, xa: false, xb: false, xin: None, xout: None };
                    let covered = [0.0f32; BLOCK];
                    let mut mine = [0.0f32; BLOCK];
                    render_clip(&clip, &w, &self.audio, &self.segments, &project, sr, tl, tr, &covered, &mut mine);
                }
            }
            if frozen_data.is_none() || source_only {
                if !track.is_aux_channel() && frozen_data.is_none() {
                    match &track.instrument {
                        Instrument::Aux => {
                            // Stack di somma: ingresso = tracce secondarie già mixate.
                            if track.stack == Some(crate::model::StackKind::Summing) {
                                tl.copy_from_slice(&rt.bus_l[..n]);
                                tr.copy_from_slice(&rt.bus_r[..n]);
                            }
                        }
                        Instrument::Audio(p) => {
                            // In registrazione (dopo il conteggio e dentro il punch) la traccia
                            // abilitata fa sentire l'ingresso al posto delle regioni esistenti.
                            let in_rec = rec_active_now && p.armed;
                            if !track.off && !in_rec {
                                render_audio_regions(&project, track, &self.audio, &self.segments, sr, tl, tr, &self.solo_region);
                            }
                            // Tracce che usano questo channel strip (New Track With Same Channel).
                            for st in project.tracks.iter().filter(|st| st.channel_of == Some(track.id) && !st.off && st.is_audio()) {
                                render_audio_regions(&project, st, &self.audio, &self.segments, sr, tl, tr, &self.solo_region);
                            }
                            // Monitoraggio dell'ingresso (pulsante I, oppure traccia abilitata alla registrazione).
                            let ch = self.in_ch;
                            // Monitoraggio ingresso automatico: la traccia abilitata fa sentire
                            // l'ingresso da ferma e mentre registra; in riproduzione si sentono le regioni.
                            let auto_ok = !project.auto_monitor || !was_playing || in_rec;
                            // «Monitoraggio d'ingresso solo per la traccia in evidenza e solo con il pulsante attivo».
                            let mon = if self.prefs.monitor_focused_only { p.monitor && track.id == self.focus } else { p.monitor || (p.armed && auto_ok) };
                            if mon && ch > 0 && freeze.is_none() && project.settings.software_monitoring {
                                let a = p.input as usize;
                                let b = if p.stereo { a + 1 } else { a };
                                if b < ch {
                                    for i in 0..n {
                                        tl[i] += self.in_buf[i * ch + a];
                                        tr[i] += self.in_buf[i * ch + b];
                                    }
                                }
                            }
                        }
                        inst => {
                            // MIDI del blocco (dal vivo e dalle regioni), poi gli effetti MIDI.
                            let mut inbox = std::mem::take(&mut rt.inbox);
                            inbox.clear();
                            // Fase 21: con la traccia assegnata a un oggetto dell'Environment i suoi eventi
                            // sono già passati dal grafo; arrivano qui quelli cablati al channel strip.
                            let via_env = env_on.get(ti).copied().unwrap_or(false);
                            for &(_, msg, ch) in live.iter().filter(|(lt, _, _)| *lt == ti && !via_env) {
                                inbox.push((0, msg, ch));
                            }
                            for &(_, f, msg, ch) in self.env_inject.iter().filter(|x| x.0 == ti) {
                                inbox.push((f.min(n - 1), msg, ch));
                            }
                            for ev in self.events.iter().filter(|e| e.track == ti && !via_env) {
                                let msg = match ev.kind {
                                    EvKind::On => MidiMsg::NoteOn { pitch: ev.pitch, velocity: ev.velocity },
                                    EvKind::Off | EvKind::LateOff => MidiMsg::NoteOff { pitch: ev.pitch, velocity: RELEASE_VELOCITY },
                                    EvKind::AllOff => MidiMsg::Cc { cc: 123, value: 0 },
                                    EvKind::Msg => ev.msg,
                                };
                                inbox.push((ev.frame, msg, ev.channel));
                            }
                            if !track.midi_fx.is_empty() {
                                // Gli effetti MIDI lavorano su un solo canale: quello degli eventi se è unico,
                                // altrimenti quello della traccia.
                                let ch0 = inbox.first().map(|e| e.2).unwrap_or(track.params.out_channel());
                                let ch = if inbox.iter().all(|e| e.2 == ch0) { ch0 } else { track.params.out_channel() };
                                let mut plain: Vec<(usize, MidiMsg)> = inbox.iter().map(|e| (e.0, e.1)).collect();
                                let clock = FxClock { n, segments: &self.segments, tps: tps_block, sr: self.sr };
                                rt.midifx.process(&track.midi_fx, &mut plain, &clock);
                                inbox.clear();
                                inbox.extend(plain.into_iter().map(|(f, m)| (f, m, ch)));
                            }
                            if let Some(x) = &track.ext_midi {
                                // Traccia MIDI esterna: gli eventi vanno alla porta, nessun suono interno.
                                if let Some(port) = self.out_ports.iter().position(|nm| *nm == x.port) {
                                    if let Some(o) = self.midi_out.as_mut() {
                                        let fresh = !self.ext_sent.iter().any(|(id, e)| *id == track.id && e == x);
                                        if fresh {
                                            self.ext_sent.retain(|(id, _)| *id != track.id);
                                            self.ext_sent.push((track.id, x.clone()));
                                            for b in x.setup_messages() {
                                                let len = if b[0] & 0xF0 == 0xC0 { 2 } else { 3 };
                                                let _ = o.push(MidiOutEvent { port: port as u16, bytes: b, len, delay: 0.0 });
                                            }
                                        }
                                        // Varispeed e MIDI: note trasposte del numero di semitoni più vicino.
                                        let vs = self.project.varispeed;
                                        let shift = if vs.on && vs.mode == crate::varispeed::VarispeedMode::VarispeedMidi { vs.semitones().round() as i16 } else { 0 };
                                        for &(f, msg, ch) in &inbox {
                                            let ch = if x.channel == 0 { ch } else { x.channel.clamp(1, 16) - 1 };
                                            let (b, len) = msg.bytes(ch);
                                            let mut bytes = [0u8; 3];
                                            let len = len.min(3);
                                            bytes[..len].copy_from_slice(&b[..len]);
                                            if shift != 0 && len == 3 && matches!(bytes[0] & 0xF0, 0x80 | 0x90 | 0xA0) {
                                                bytes[1] = (bytes[1] as i16 + shift).clamp(0, 127) as u8;
                                            }
                                            let _ = o.push(MidiOutEvent { port: port as u16, bytes, len: len as u8, delay: f.min(n) as f32 / sr });
                                        }
                                    }
                                }
                                rt.inbox = inbox;
                                tl.fill(0.0);
                                tr.fill(0.0);
                                // External Instrument: il suono torna da un ingresso audio.
                                if let Some((a, stereo)) = x.audio_in {
                                    let ch = self.in_ch;
                                    let a = a as usize;
                                    let b = if stereo { a + 1 } else { a };
                                    if b < ch {
                                        for i in 0..n {
                                            tl[i] = self.in_buf[i * ch + a];
                                            tr[i] = self.in_buf[i * ch + b];
                                        }
                                    }
                                }
                            } else {
                            match inst {
                                Instrument::Plugin(pref) => {
                                    // Tutti gli eventi del blocco vanno al plug-in in un'unica chiamata.
                                    rt.midi.clear();
                                    for &(f, msg, ch) in &inbox {
                                        push_plugin_msg(rt, (f.min(n - 1)) as u32, msg, ch);
                                    }
                                    if let Some((_, p)) = self.plugins.iter_mut().find(|(u, _)| *u == pref.uid) {
                                        if !pref.bypass {
                                            p.process(&rt.midi, &transport, tl, tr);
                                        }
                                        // Uscite supplementari (multi-output).
                                        let pairs = p.aux_outputs();
                                        if rt.extra.len() != pairs {
                                            rt.extra.resize_with(pairs, || (vec![0.0; BLOCK], vec![0.0; BLOCK]));
                                        }
                                        for k in 0..pairs {
                                            if let Some((l, r)) = p.aux_output(k) {
                                                let m = n.min(l.len()).min(r.len());
                                                rt.extra[k].0[..m].copy_from_slice(&l[..m]);
                                                rt.extra[k].1[..m].copy_from_slice(&r[..m]);
                                            }
                                        }
                                    }
                                }
                                inst => {
                                    // Automazione dei parametri dello strumento interno.
                                    let inst_auto;
                                    let params = track.auto_params();
                                    let inst = if params.iter().any(|p| matches!(p, AutoParam::Builtin(_))) {
                                        let mut c = inst.clone();
                                        for &p in &params {
                                            if let AutoParam::Builtin(i) = p {
                                                if let Some(v) = auto(track, p, t0) {
                                                    crate::mix::set_builtin(&mut c, i, v);
                                                }
                                            }
                                        }
                                        inst_auto = c;
                                        &inst_auto
                                    } else {
                                        inst
                                    };
                                    // Rendering a segmenti tra un evento e il successivo.
                                    let mut cursor = 0;
                                    for &(f, msg, _) in &inbox {
                                        let f = f.min(n);
                                        if f > cursor {
                                            render_instrument(inst, rt, &mut tl[cursor..f], sr);
                                            cursor = f;
                                        }
                                        match msg {
                                            MidiMsg::Cc { cc: 123, .. } => rt.synth.all_off(),
                                            m => apply_internal(inst, rt, m),
                                        }
                                    }
                                    render_instrument(inst, rt, &mut tl[cursor..], sr);
                                    tr.copy_from_slice(tl);
                                }
                            }
                            rt.inbox = inbox;
                            }
                        }
                    }
                }

                // Effetti plug-in in insert (non nel rendering del Freeze "Source Only").
                let skip_fx = freeze.is_some() && self.freeze_source;
                // Modalità a bassa latenza: sulle tracce che si suonano dal vivo i plug-in con latenza tacciono.
                let live = match &track.instrument {
                    Instrument::Audio(a) => a.armed || a.monitor,
                    _ => track.rec_armed || track.input_monitor || track.id == self.focus,
                };
                let low_lat = project.low_latency && live;
                // Limite della bassa latenza (Impostazioni ▸ Audio ▸ Generali): latenza totale ammessa.
                let ll_limit = (self.prefs.low_latency_ms.clamp(0.0, 30.0) * 0.001 * self.sr) as usize;
                let mut ll_sum = 0usize;
                for ins in track.inserts.iter().filter(|p| !p.bypass && !skip_fx) {
                    if let Some((_, p)) = self.plugins.iter_mut().find(|(u, _)| *u == ins.uid) {
                        if low_lat && p.latency() > 0 {
                            if ll_sum + p.latency() as usize > ll_limit {
                                continue;
                            }
                            ll_sum += p.latency() as usize;
                        }
                        p.process(&[], &transport, tl, tr);
                    }
                }

                // Equalizzatore a 3 bande + compressore (con automazione).
                let fx_auto;
                let params = track.auto_params();
                let fx = if params.iter().any(|p| matches!(p, AutoParam::Fx(_))) {
                    let mut f = track.fx.clone();
                    for &p in &params {
                        if let AutoParam::Fx(i) = p {
                            if let Some(v) = auto(track, p, t0) {
                                crate::mix::set_fx(&mut f, i, v);
                            }
                        }
                    }
                    fx_auto = f;
                    &fx_auto
                } else {
                    &track.fx
                };
                let ceq = if fx.eq_on { fx.eq() } else { crate::chaneq::ChannelEq { bands: Vec::new(), master_db: 0.0, q_couple: false, ..Default::default() } };
                rt.ceq.configure(&ceq, sr);
                for i in 0..n {
                    if skip_fx {
                        break;
                    }
                    let (mut l, mut r) = rt.ceq.process(tl[i], tr[i]);
                    if fx.comp_enabled {
                        let g = rt.comp.gain(l.abs().max(r.abs()), fx.comp_threshold_db, fx.comp_ratio, sr);
                        l *= g;
                        r *= g;
                    }
                    tl[i] = l;
                    tr[i] = r;
                }

                // Slot «Effetti di Sonora» (EQ, dinamica, misura e utility), con automazione.
                if !skip_fx && !track.sfx.is_empty() {
                    let sfx_auto;
                    let sfx: &[crate::audiofx::AudioFx] = if params.iter().any(|p| matches!(p, AutoParam::Sfx { .. })) {
                        let mut v = track.sfx.clone();
                        for &p in &params {
                            if let AutoParam::Sfx { slot, param } = p {
                                if let Some(f) = v.get_mut(slot as usize) {
                                    if let Some(val) = auto(track, p, t0) {
                                        f.set_param(param, val);
                                    }
                                }
                            }
                        }
                        sfx_auto = v;
                        &sfx_auto
                    } else {
                        &track.sfx
                    };
                    // Sidechain esterno: la chiave viene dall'ultimo blocco della traccia scelta
                    // (post insert, pre fader). Senza chiave il rilevatore usa il segnale interno.
                    let key_idx = track.sidechain_key.and_then(|id| project.tracks.iter().position(|t| t.id == id));
                    let key = key_idx
                        .and_then(|ki| self.sc_last.get(ki))
                        .filter(|(kl, _)| kl.len() >= n)
                        .map(|(kl, kr)| (&kl[..n], &kr[..n]));
                    if track.sfx_dual.iter().any(|d| *d) {
                        // Formato Dual mono (menu dello slot): l'effetto gira in due istanze
                        // indipendenti, una sul canale sinistro e una sul destro.
                        rt.fx_dual.resize_with(sfx.len(), Default::default);
                        for (si, f) in sfx.iter().enumerate() {
                            let (a, b) = &mut rt.fx_dual[si];
                            if track.sfx_dual.get(si).copied().unwrap_or(false) {
                                let m = tl.len();
                                let (mut l1, mut l2, mut r1, mut r2) = ([0f32; BLOCK], [0f32; BLOCK], [0f32; BLOCK], [0f32; BLOCK]);
                                l1[..m].copy_from_slice(tl);
                                l2[..m].copy_from_slice(tl);
                                r1[..m].copy_from_slice(tr);
                                r2[..m].copy_from_slice(tr);
                                a.process_slot(ti, si, &mut l1[..m], &mut l2[..m], sr, f, key);
                                // Letture dell'istanza destra nel secondo banco (finestra: L e R).
                                b.process_slot(ti + crate::audiofx::TI_DUAL_R, si, &mut r1[..m], &mut r2[..m], sr, f, key);
                                tl.copy_from_slice(&l1[..m]);
                                tr.copy_from_slice(&r2[..m]);
                            } else {
                                a.process_slot(ti, si, tl, tr, sr, f, key);
                            }
                        }
                    } else {
                        rt.fx_dual.clear();
                        rt.fx.process_key(ti, tl, tr, sr, sfx, key);
                    }
                }
            }

            // Copia dell'uscita post insert, pre fader: chiave del sidechain al blocco seguente.
            {
                let (kl, kr) = &mut self.sc_last[ti];
                kl.clear();
                kl.extend_from_slice(tl);
                kr.clear();
                kr.extend_from_slice(tr);
            }

            // Freeze: uscita prima del fader, senza pan né mandate.
            if freeze.is_some() {
                for i in 0..n {
                    self.mix_l[i] += tl[i];
                    self.mix_r[i] += tr[i];
                }
                continue;
            }

            // Compensazione della latenza dei plug-in.
            let d = self.pdc.get(ti).copied().unwrap_or(0);
            delay_line(rt, tl, tr, d);

            let parent = track.parent.and_then(|p| project.tracks.iter().position(|t| t.id == p));
            let parent_track = parent.map(|p| &project.tracks[p]);
            let vca = track.vca_assign.and_then(|v| project.track(v));
            let sr_ids = &self.solo_region;
            let solo_ok = if sr_ids.is_empty() {
                self.solo_ok.get(ti).copied().unwrap_or(!any_solo)
            } else {
                // Assolo di regioni: si sentono solo le tracce che le contengono (e i loro stack).
                track.regions.iter().any(|r| sr_ids.contains(&r.id)) || (track.stack.is_some() && project.tracks.iter().any(|m| m.parent == Some(track.id) && m.regions.iter().any(|r| sr_ids.contains(&r.id))))
            };
            let muted =
                track.mute || parent_track.is_some_and(|p| p.mute) || auto(track, AutoParam::Mute, t0).is_some_and(|m| m > 0.5) || vca.is_some_and(|v| v.mute || auto(v, AutoParam::Mute, t0).is_some_and(|m| m > 0.5));
            let audible = solo_ok && !muted;
            // Stack cartella: il volume della principale vale anche per le secondarie; VCA idem.
            let folder_gain = parent_track.filter(|p| p.stack == Some(crate::model::StackKind::Folder)).map(|p| db_to_gain(auto(p, AutoParam::Volume, t0).unwrap_or(p.volume_db))).unwrap_or(1.0);
            let vca_gain = vca.map(|v| db_to_gain(auto(v, AutoParam::Volume, t0).unwrap_or(v.volume_db))).unwrap_or(1.0);
            let vol = auto(track, AutoParam::Volume, t1).unwrap_or(track.volume_db);
            let g = if audible { db_to_gain(vol) * folder_gain * vca_gain } else { 0.0 };
            // Sorgenti mono: pan a potenza costante; sorgenti stereo (plug-in, audio, aux): bilanciamento.
            let pan = auto(track, AutoParam::Pan, t0).unwrap_or(track.pan).clamp(-1.0, 1.0);
            let (pl, pr) = if crate::surround::is_spatial_out(track.output) && self.sur.active {
                (1.0, 1.0)
            } else if track.binaural.is_some() {
                // Panning binaurale: la posizione si applica sotto con il renderer binaurale.
                (1.0, 1.0)
            } else if track.pan_stereo && matches!(track.instrument, Instrument::Plugin(_) | Instrument::Audio(_) | Instrument::Aux) {
                // Pan stereo: il posizionamento dei due canali si fa sotto con la matrice.
                (1.0, 1.0)
            } else if matches!(track.instrument, Instrument::Plugin(_) | Instrument::Audio(_) | Instrument::Aux) {
                // Bilanciamento stereo (con la compensazione della legge pan, se richiesta).
                project.settings.ext.pan_law.balance_gains(pan, project.settings.ext.pan_law_balancers)
            } else {
                // Impostazioni progetto ▸ Audio ▸ Legge pan (−3 dB = potenza costante).
                project.settings.ext.pan_law.mono_gains(pan)
            };
            let target = (g * pl, g * pr);
            let (gl0, gr0) = rt.gain.unwrap_or(target);
            rt.gain = Some(target);
            let is_folder_main = track.stack == Some(crate::model::StackKind::Folder);

            // Mandate pre-fader (prima di fader e pan) e post-fader senza pan (dopo il fader,
            // senza seguire il pan del canale), come in Logic.
            if audible && !is_folder_main {
                for s in track.sends.iter().filter(|s| s.on && (s.pre || !s.post_pan || s.indep) && (s.bus as usize) < BUSES) {
                    let sg = send_gain(auto(track, AutoParam::Send(s.bus), t0).unwrap_or(s.level_db)) * if s.pre { 1.0 } else { g };
                    let o = s.bus as usize * BLOCK;
                    if s.indep {
                        // Panning indipendente: il pan della mandata al posto di quello del canale.
                        let stereo_src = matches!(track.instrument, Instrument::Plugin(_) | Instrument::Audio(_) | Instrument::Aux);
                        let m = send_pan_matrix(s, stereo_src, project.settings.ext.pan_law, project.settings.ext.pan_law_balancers);
                        for i in 0..n {
                            let (l, r) = (tl[i], tr[i]);
                            self.buses_l[o + i] += (l * m[0] + r * m[1]) * sg;
                            self.buses_r[o + i] += (l * m[2] + r * m[3]) * sg;
                        }
                        continue;
                    }
                    for i in 0..n {
                        self.buses_l[o + i] += tl[i] * sg;
                        self.buses_r[o + i] += tr[i] * sg;
                    }
                }
            }
            // Misurazione pre-fader (Mix ▸ Misurazione pre-fader): picco prima di fader e pan.
            let pre_peak = if project.settings.pre_fader_metering && !is_folder_main {
                let (mut a, mut b) = (0f32, 0f32);
                for i in 0..n {
                    a = a.max(tl[i].abs());
                    b = b.max(tr[i].abs());
                }
                Some((a, b))
            } else {
                None
            };
            // Panning binaurale (Binaural Panner del canale).
            if let Some(bp) = track.binaural.filter(|_| !is_folder_main && !(crate::surround::is_spatial_out(track.output) && self.sur.active)) {
                let mono = !matches!(track.instrument, Instrument::Plugin(_) | Instrument::Audio(_) | Instrument::Aux);
                rt.bin.process(&bp, mono, tl, tr, sr);
            }
            // Pan stereo (clic destro sul pan): L e R vanno a pan ∓ larghezza, ciascuno con la legge pan.
            if !is_folder_main && track.binaural.is_none() && track.pan_stereo && matches!(track.instrument, Instrument::Plugin(_) | Instrument::Audio(_) | Instrument::Aux) && !(crate::surround::is_spatial_out(track.output) && self.sur.active) {
                let w = track.pan_spread.clamp(0.0, 1.0);
                let law = project.settings.ext.pan_law;
                let (ll, lr) = law.mono_gains((pan - w).clamp(-1.0, 1.0));
                let (rl, rr) = law.mono_gains((pan + w).clamp(-1.0, 1.0));
                for i in 0..n {
                    let (l, r) = (tl[i], tr[i]);
                    tl[i] = l * ll + r * rl;
                    tr[i] = l * lr + r * rr;
                }
            }
            // Fader e pan, con una rampa dal blocco precedente (automazione senza scatti).
            if !is_folder_main {
                let inv = 1.0 / n as f32;
                for i in 0..n {
                    let a = i as f32 * inv;
                    tl[i] *= gl0 + (target.0 - gl0) * a;
                    tr[i] *= gr0 + (target.1 - gr0) * a;
                }
            }
            // Mandate post-fader.
            if audible && !is_folder_main {
                for s in track.sends.iter().filter(|s| s.on && !s.pre && s.post_pan && !s.indep && (s.bus as usize) < BUSES) {
                    let sg = send_gain(auto(track, AutoParam::Send(s.bus), t0).unwrap_or(s.level_db));
                    let o = s.bus as usize * BLOCK;
                    for i in 0..n {
                        self.buses_l[o + i] += tl[i] * sg;
                        self.buses_r[o + i] += tr[i] * sg;
                    }
                }
            }
            let send = track.fx.reverb_send.clamp(0.0, 1.0);
            let send = auto(track, AutoParam::Fx(5), t0).unwrap_or(send).clamp(0.0, 1.0);
            let stack_parent = parent.filter(|_| parent_track.is_some_and(|p| p.stack.is_some()));
            let summing_child = stack_parent.is_some_and(|pi| project.tracks[pi].stack == Some(crate::model::StackKind::Summing));
            let (mut peak_l, mut peak_r) = (0f32, 0f32);
            for i in 0..n {
                let (l, r) = if is_folder_main { (rt.bus_l[i], rt.bus_r[i]) } else { (tl[i], tr[i]) };
                peak_l = peak_l.max(l.abs());
                peak_r = peak_r.max(r.abs());
            }
            if let Some((a, b)) = pre_peak {
                peak_l = a;
                peak_r = b;
            }
            if !is_folder_main {
                for i in 0..n {
                    let (l, r) = (tl[i], tr[i]);
                    self.rev_l[i] += l * send;
                    self.rev_r[i] += r * send;
                }
                if let Some(pi) = stack_parent {
                    // Lo stack riceve l'audio delle secondarie (di somma: ingresso; cartella: solo meter).
                    for i in 0..n {
                        self.tracks[pi].bus_l[i] += self.tl[i];
                        self.tracks[pi].bus_r[i] += self.tr[i];
                    }
                }
                if !summing_child {
                    match track.output {
                        Output::Bus(b) if (b as usize) < BUSES => {
                            let o = b as usize * BLOCK;
                            for i in 0..n {
                                self.buses_l[o + i] += self.tl[i];
                                self.buses_r[o + i] += self.tr[i];
                            }
                        }
                        Output::None => {}
                        Output::Surround | Output::Object if self.sur.active => {
                            let ts = crate::surround::effective(track, &|p| auto(track, p, t0));
                            self.sur.add_track(ti, &project, track, &ts, &self.tl[..n], &self.tr[..n], &self.shared.surround);
                        }
                        _ => {
                            for i in 0..n {
                                self.mix_l[i] += self.tl[i];
                                self.mix_r[i] += self.tr[i];
                            }
                        }
                    }
                }
            }
            if ti < MAX_METER_TRACKS {
                self.shared.store_meter(ti * 2, peak_l);
                self.shared.store_meter(ti * 2 + 1, peak_r);
            }
        }
        self.overrides = overrides;
        self.env_inject.clear();
        let mut live = live;
        live.clear();
        if self.live.is_empty() {
            self.live = live; // riusa la capacità
        }

        // Riverbero master (bus di mandata).
        if self.freeze_track.is_some() {
            return;
        }
        for i in 0..n {
            let (wl, wr) = self.reverb.process(self.rev_l[i], self.rev_r[i]);
            self.mix_l[i] += wl;
            self.mix_r[i] += wr;
        }
        // Strisce d'ingresso: monitoraggio diretto degli ingressi verso lo Stereo Out.
        let ich = self.in_ch;
        for (k, s) in project.input_strips.iter().enumerate() {
            if ich == 0 || k * 2 >= ich || !s.monitor || s.mute {
                continue;
            }
            let a = k * 2;
            let b = if s.stereo { (a + 1).min(ich - 1) } else { a };
            let (gl, gr) = s.gains();
            for i in 0..n {
                self.mix_l[i] += self.in_buf[i * ich + a] * gl;
                self.mix_r[i] += self.in_buf[i * ich + b] * gr;
            }
        }
        // Channel EQ (e compressore) del canale Stereo Out, prima degli insert.
        let mf = &project.master_fx;
        if mf.eq_on || mf.comp_enabled {
            let ceq = if mf.eq_on { mf.eq() } else { crate::chaneq::ChannelEq { bands: Vec::new(), master_db: 0.0, q_couple: false, ..Default::default() } };
            self.master_ceq.configure(&ceq, sr);
            for i in 0..n {
                let (mut l, mut r) = self.master_ceq.process(self.mix_l[i], self.mix_r[i]);
                if mf.comp_enabled {
                    let g = self.master_comp.gain(l.abs().max(r.abs()), mf.comp_threshold_db, mf.comp_ratio, sr);
                    l *= g;
                    r *= g;
                }
                self.mix_l[i] = l;
                self.mix_r[i] = r;
            }
        }
        // Slot «Effetti di Sonora» del canale Stereo Out.
        self.master_fx.process(crate::audiofx::TI_MASTER, &mut self.mix_l[..n], &mut self.mix_r[..n], sr, &project.master_sfx);
        // Effetti in insert sul canale Stereo Out.
        for ins in project.master_inserts.iter().filter(|p| !p.bypass) {
            if let Some((_, p)) = self.plugins.iter_mut().find(|(u, _)| *u == ins.uid) {
                p.process(&[], &transport, &mut self.mix_l[..n], &mut self.mix_r[..n]);
            }
        }

        // Metronomo.
        let tone = project.click.tone.clamp(0.0, 1.0);
        let vol = db_to_gain(project.click.volume_db);
        let mut ev_iter = self.events.iter().filter(|e| e.track == METRO).peekable();
        for i in 0..n {
            while let Some(e) = ev_iter.peek() {
                if e.frame > i {
                    break;
                }
                // Le voci sono per unità ritmica: un nuovo colpo della stessa unità riparte.
                let v = &mut self.metro.voices[(e.channel as usize).min(3)];
                *v = ClickVoice { t: 0.0, phase: 0.0, freq: 440.0 * 2f32.powf((e.pitch as f32 - 69.0) / 12.0), gain: (e.velocity as f32 / 127.0).powi(2), noise: 0x1234_5678 ^ e.pitch as u32, active: true };
                ev_iter.next();
            }
            let mut y = 0.0;
            for v in self.metro.voices.iter_mut().filter(|v| v.active) {
                y += click_sample(v, tone, sr);
            }
            y *= vol * 0.5;
            self.mix_l[i] += y;
            self.mix_r[i] += y;
        }

        // Canale surround master (effetti multicanale, Dolby Atmos, ripiegamento stereo).
        self.sur.master(&project, &mut self.mix_l[..n], &mut self.mix_r[..n], sr, &self.shared.surround);
        // Volume master (con automazione), in rampa dal blocco precedente.
        let mdb = project.master_automation.as_ref().filter(|_| was_playing && project.master_auto_read).and_then(|l| l.value_at(t1)).unwrap_or(project.master_volume_db);
        let mg = if project.stereo_mute { 0.0 } else { db_to_gain(mdb) };
        let mg0 = self.master_gain.unwrap_or(mg);
        self.master_gain = Some(mg);
        // Anteprima del browser: dopo il master, a volume fisso.
        let mut pv_end = false;
        let pvg = 0.8 * db_to_gain(project.preview_db);
        // Il canale Preview esce dopo Stereo Out (il suo volume non dipende dal master).
        let mut has_pv = false;
        if let Some((d, pos)) = self.preview.as_mut() {
            let step = d.sample_rate as f64 / sr as f64;
            for i in 0..n {
                let (l, r) = d.sample_at(*pos);
                self.tl[i] = l * pvg;
                self.tr[i] = r * pvg;
                *pos += step;
            }
            has_pv = true;
            pv_end = *pos >= d.frames() as f64;
        }
        if pv_end {
            self.preview = None;
        }
        self.shared.previewing.store(self.preview.is_some(), Ordering::Relaxed);
        let (mut pl, mut pr) = (0f32, 0f32);
        // Bilanciamento del canale Stereo Out.
        let bal = project.master_pan.clamp(-1.0, 1.0);
        let (bl, br) = (if bal > 0.0 { 1.0 - bal } else { 1.0 }, if bal < 0.0 { 1.0 + bal } else { 1.0 });
        for i in 0..n {
            let g = mg0 + (mg - mg0) * (i as f32 / n as f32);
            self.mix_l[i] *= g * bl;
            self.mix_r[i] *= g * br;
            pl = pl.max(self.mix_l[i].abs());
            pr = pr.max(self.mix_r[i].abs());
        }
        self.shared.store_meter(MAX_METER_TRACKS * 2, pl);
        self.shared.store_meter(MAX_METER_TRACKS * 2 + 1, pr);
        if has_pv {
            for i in 0..n {
                self.mix_l[i] += self.tl[i];
                self.mix_r[i] += self.tr[i];
            }
        }
        // Canale Master (dopo Stereo Out): volume finale, mute e Dim.
        let fg = if project.final_mute { 0.0 } else { db_to_gain(project.final_db_at(t1, was_playing)) * if project.final_dim { db_to_gain(self.prefs.dim_db) } else { 1.0 } };
        self.sur.post_gain(mg0, mg, fg, &self.shared.surround);
        if fg != 1.0 {
            for i in 0..n {
                self.mix_l[i] *= fg;
                self.mix_r[i] *= fg;
            }
        }
    }

    pub fn reset_reverb(&mut self) {
        self.reverb.clear();
    }
}

/// Ritarda il blocco di `d` campioni (compensazione della latenza dei plug-in).
fn delay_line(rt: &mut TrackRt, tl: &mut [f32], tr: &mut [f32], d: usize) {
    if d == 0 {
        if rt.delay_len != 0 {
            rt.delay_len = 0;
            rt.delay = Vec::new();
        }
        return;
    }
    if rt.delay_len != d {
        rt.delay = vec![0.0; d * 2];
        rt.delay_len = d;
        rt.delay_pos = 0;
    }
    for i in 0..tl.len().min(tr.len()) {
        let j = rt.delay_pos * 2;
        let (ol, or) = (rt.delay[j], rt.delay[j + 1]);
        rt.delay[j] = tl[i];
        rt.delay[j + 1] = tr[i];
        tl[i] = ol;
        tr[i] = or;
        rt.delay_pos += 1;
        if rt.delay_pos == d {
            rt.delay_pos = 0;
        }
    }
}

/// Una traccia suona? Considera mute e solo della traccia e del suo stack.
#[allow(dead_code)]
fn stack_audible(project: &Project, t: &crate::model::Track, parent: Option<&crate::model::Track>, any_solo: bool) -> bool {
    if t.mute || parent.is_some_and(|p| p.mute) {
        return false;
    }
    if !any_solo {
        return true;
    }
    t.solo || parent.is_some_and(|p| p.solo) || (t.stack.is_some() && project.tracks.iter().any(|m| m.parent == Some(t.id) && m.solo))
}

/// Somma nel buffer della traccia le regioni audio che cadono nei segmenti del blocco.
/// Il tempo reale di ogni campione si ricava dal tick di inizio del segmento: dentro un
/// segmento il tempo è costante, quindi i secondi avanzano di 1/sr per campione.
/// Dove due regioni si sovrappongono suona quella in primo piano (l'ultima della traccia);
/// durante la sua dissolvenza in entrata/uscita si sente quella sotto (dissolvenza incrociata).
#[allow(clippy::too_many_arguments)]
fn render_audio_regions(project: &Project, track: &crate::model::Track, audio: &[(u64, Arc<AudioData>)], segments: &[(usize, usize, f64)], sr: f32, tl: &mut [f32], tr: &mut [f32], solo: &[u64]) {
    if segments.is_empty() {
        return;
    }
    let mut covered = [0.0f32; BLOCK];
    let mut mine = [0.0f32; BLOCK];
    for r in track.regions.iter().rev().filter(|r| !r.muted && (solo.is_empty() || solo.contains(&r.id))) {
        mine.iter_mut().for_each(|m| *m = 0.0);
        // Ripetizioni del loop della regione (una sola senza loop).
        let play_end = if r.looped { project.region_play_end(track, r) } else { r.end() };
        let mut rep_start = r.start;
        while rep_start < play_end && r.length > 0 {
            let rep_end = (rep_start + r.length).min(play_end);
            let rs = project.tick_to_seconds(rep_start as f64);
            let region_end = project.tick_to_seconds(rep_end as f64);
            if r.takes.is_empty() {
                if let Some(clip) = &r.audio {
                    let mut w = ClipWindow { rs, re: region_end, wa: rs, wb: region_end, xa: false, xb: false, xin: None, xout: None };
                    if !r.looped {
                        // Dissolvenza incrociata in uscita verso la regione che segue subito.
                        if let Some((j, len, ty)) = crossfade_out(project, track, r) {
                            w.re = j + len / 2.0;
                            w.wb = w.re;
                            w.xout = Some((j - len / 2.0, len, ty));
                        }
                        // Dissolvenza incrociata in entrata dalla regione precedente.
                        if let Some(p) = track.regions.iter().find(|p| p.id != r.id && !p.muted && crossfade_out(project, track, p).is_some_and(|x| (x.0 - rs).abs() < 1e-6)) {
                            let (j, len, ty) = crossfade_out(project, track, p).unwrap();
                            w.wa = j - len / 2.0;
                            w.xin = Some((j - len / 2.0, len, ty));
                        }
                    }
                    render_clip(clip, &w, audio, segments, project, sr, tl, tr, &covered, &mut mine);
                }
            } else {
                // Cartella take: parti della take attiva o del comp (con i buchi silenziosi).
                for pp in r.audio_parts() {
                    let w = ClipWindow {
                        rs: project.tick_to_seconds((rep_start + pp.anchor) as f64),
                        re: region_end,
                        wa: project.tick_to_seconds((rep_start + pp.a) as f64),
                        wb: project.tick_to_seconds((rep_start + pp.b) as f64).min(region_end),
                        xa: pp.xa,
                        xb: pp.xb,
                        xin: None,
                        xout: None,
                    };
                    render_clip(&pp.clip, &w, audio, segments, project, sr, tl, tr, &covered, &mut mine);
                }
            }
            if !r.looped {
                break;
            }
            rep_start += r.length;
        }
        for (c, m) in covered.iter_mut().zip(mine.iter()) {
            *c += (1.0 - *c) * m.clamp(0.0, 1.0);
        }
    }
}

/// Dissolvenza incrociata in uscita della regione `r` verso quella che inizia alla sua fine (o
/// prima): (punto di giunzione in secondi, durata in secondi, tipo).
fn crossfade_out(project: &Project, track: &crate::model::Track, r: &crate::model::Region) -> Option<(f64, f64, crate::model::FadeType)> {
    let c = r.audio.as_ref()?;
    if !c.fade_out_type.is_cross() || c.fade_out_ms <= 0.0 || r.looped {
        return None;
    }
    let next = track.regions.iter().filter(|n| n.id != r.id && !n.muted && n.audio.is_some() && n.start > r.start && n.start <= r.end()).min_by_key(|n| n.start)?;
    Some((project.tick_to_seconds(next.start as f64), c.fade_out_ms as f64 / 1000.0, c.fade_out_type))
}

/// Finestra di riproduzione di un clip: inizio/fine della regione e parte da suonare (secondi).
/// `xa`/`xb`: dissolvenza incrociata ai bordi interni di un comp.
struct ClipWindow {
    rs: f64,
    re: f64,
    wa: f64,
    wb: f64,
    xa: bool,
    xb: bool,
    /// Dissolvenza incrociata (tipo X, EqP, X S) con la regione precedente / successiva:
    /// (inizio in secondi, durata, tipo). La zona è centrata sul punto di giunzione.
    xin: Option<(f64, f64, crate::model::FadeType)>,
    xout: Option<(f64, f64, crate::model::FadeType)>,
}

/// Durata della dissolvenza incrociata tra le parti di un comp.
const COMP_XFADE: f64 = 0.005;

#[allow(clippy::too_many_arguments)]
fn render_clip(
    clip: &crate::model::AudioClip,
    w: &ClipWindow,
    audio: &[(u64, Arc<AudioData>)],
    segments: &[(usize, usize, f64)],
    project: &Project,
    sr: f32,
    tl: &mut [f32],
    tr: &mut [f32],
    covered: &[f32; BLOCK],
    mine: &mut [f32; BLOCK],
) {
    // Con Flex i dati sono la versione elaborata del file (stessa frequenza, durata × stretch).
    let key = clip.render_key();
    let Some((_, data)) = audio.iter().find(|(id, _)| *id == key) else { return };
    let fsr = data.sample_rate as f64;
    let srd = sr as f64;
    // Dati elaborati: la posizione segue la mappa del Flex Time (marcatori e stretch).
    let (offset, play) = if key == clip.file { (clip.offset as f64, clip.frames as f64) } else { (clip.to_play(clip.offset as f64), clip.play_frames() as f64) };
    // Con una dissolvenza incrociata in uscita si legge anche oltre la fine del clip (materiale del file).
    let re = if w.xout.is_some() { w.re } else { (w.rs + play / fsr).min(w.re) };
    let h = COMP_XFADE * 0.5;
    let wa = if w.xin.is_some() { w.wa } else { if w.xa { w.wa - h } else { w.wa }.max(w.rs) };
    let wb = if w.xb { w.wb + h } else { w.wb }.min(re);
    if wb <= wa {
        return;
    }
    let gain = crate::model::db_to_gain(clip.gain_db);
    let fi = (clip.fade_in_ms as f64 / 1000.0).max(0.0);
    let fo = (clip.fade_out_ms as f64 / 1000.0).max(0.0);
    for &(f0, n, tick0) in segments {
        let s0 = project.tick_to_seconds(tick0);
        let s1 = s0 + n as f64 / srd;
        if s1 <= wa || s0 >= wb {
            continue;
        }
        let j0 = (((wa - s0) * srd).ceil().max(0.0) as usize).min(n);
        let j1 = (((wb - s0) * srd).ceil().max(0.0) as usize).min(n);
        for j in j0..j1 {
            let k = f0 + j;
            if k >= tl.len() || covered[k] >= 1.0 {
                continue;
            }
            let t = s0 + j as f64 / srd;
            let rel = t - w.rs;
            // Accelera / Rallenta: la velocità di lettura sale da 0 a 1 (o scende da 1 a 0).
            let len = re - w.rs;
            let mut prel = rel;
            if clip.fade_in_speed && fi > 0.0 && rel >= 0.0 && rel < fi {
                let u = rel / fi;
                prel = fi / 2.0 * (1.0 + u * u);
            } else if clip.fade_out_speed && fo > 0.0 && w.xout.is_none() && rel > len - fo {
                let v = ((len - rel) / fo).clamp(0.0, 1.0);
                prel = (len - fo) + fo / 2.0 * (1.0 - v * v);
            }
            let (l, rr) = data.sample_at(offset + prel * fsr);
            // Inviluppo delle dissolvenze (vale anche come "copertura" delle regioni sotto).
            let mut env = 1.0f32;
            let mut cross = false;
            if let Some((a, d, ty)) = w.xin.filter(|x| t >= x.0 && t < x.0 + x.1) {
                env *= ty.gain((t - a) / d, 0.0, true);
                cross = true;
            } else if fi > 0.0 && rel < fi && !clip.fade_in_speed && w.xin.is_none() {
                env *= crate::model::FadeType::Out.gain(rel / fi, clip.fade_in_curve, true);
            }
            if let Some((a, d, ty)) = w.xout.filter(|x| t >= x.0) {
                env *= ty.gain((t - a) / d, 0.0, false);
                cross = true;
            } else if fo > 0.0 && re - t < fo && !clip.fade_out_speed && w.xout.is_none() {
                env *= crate::model::FadeType::Out.gain(1.0 - (re - t) / fo, clip.fade_out_curve, false);
            }
            if w.xa && t < w.wa + h {
                env *= ((t - (w.wa - h)) / COMP_XFADE).clamp(0.0, 1.0) as f32;
            }
            if w.xb && t > w.wb - h {
                env *= (((w.wb + h) - t) / COMP_XFADE).clamp(0.0, 1.0) as f32;
            }
            let g = gain * env * (1.0 - covered[k]);
            tl[k] += l * g;
            tr[k] += rr * g;
            // Nella zona di una dissolvenza incrociata le due regioni si sommano (nessuna copertura).
            if !cross {
                mine[k] = mine[k].max(env);
            }
        }
    }
}

/// Accoda un messaggio per il plug-in strumento, tenendo traccia delle note tenute.
fn push_plugin_msg(rt: &mut TrackRt, frame: u32, msg: MidiMsg, channel: u8) {
    let ch = channel & 15;
    let bit = 1u16 << ch;
    match msg {
        MidiMsg::NoteOn { pitch, .. } => rt.held[pitch as usize & 127] |= bit,
        MidiMsg::NoteOff { pitch, .. } => {
            if rt.held[pitch as usize & 127] & bit == 0 {
                return;
            }
            rt.held[pitch as usize & 127] &= !bit;
        }
        MidiMsg::Cc { cc: 123, .. } => {
            // "All notes off": note-off esplicite per le note tenute (su ogni canale).
            for p in 0..128u8 {
                let h = rt.held[p as usize];
                if h != 0 {
                    rt.held[p as usize] = 0;
                    for c in 0..16u8 {
                        if h & (1 << c) != 0 {
                            rt.midi.push(MidiEvent { frame, msg: MidiMsg::NoteOff { pitch: p, velocity: RELEASE_VELOCITY }, channel: c });
                        }
                    }
                }
            }
            return;
        }
        _ => {}
    }
    rt.midi.push(MidiEvent { frame, msg, channel: ch });
}

fn apply_internal(inst: &Instrument, rt: &mut TrackRt, msg: MidiMsg) {
    match (msg, inst) {
        (MidiMsg::NoteOn { pitch, velocity }, Instrument::Synth(_)) => rt.synth.note_on(pitch, velocity),
        (MidiMsg::NoteOn { pitch, velocity }, Instrument::Drums(_)) => rt.drums.note_on(pitch, velocity),
        (MidiMsg::NoteOn { pitch, velocity }, Instrument::SessionPlayer(sp)) => match sp.kind {
            crate::model::SessionPlayerKind::Drummer => rt.drums.note_on(pitch, velocity),
            _ => rt.synth.note_on(pitch, velocity),
        },
        (MidiMsg::NoteOff { pitch, .. }, Instrument::Synth(_) | Instrument::SessionPlayer(_)) => rt.synth.note_off(pitch),
        (MidiMsg::Cc { cc: 123, .. }, _) => rt.synth.all_off(),
        _ => {}
    }
}

fn render_instrument(inst: &Instrument, rt: &mut TrackRt, buf: &mut [f32], sr: f32) {
    if buf.is_empty() {
        return;
    }
    match inst {
        Instrument::Synth(p) => rt.synth.render(p, buf, sr),
        Instrument::Drums(p) => rt.drums.render(p, buf, sr),
        Instrument::Plugin(_) | Instrument::Audio(_) | Instrument::Aux => {}
        Instrument::SessionPlayer(sp) => {
            match sp.kind {
                crate::model::SessionPlayerKind::Drummer => rt.drums.render(&crate::model::DrumParams::default(), buf, sr),
                _ => rt.synth.render(&crate::model::SynthParams::default(), buf, sr),
            }
        }
    }
}


/// Matrice 2×2 del pan indipendente di una mandata ([LL, RL, LR, RR]: uscita sinistra = L·m0 +
/// R·m1, destra = L·m2 + R·m3). Sorgenti mono: Pan con la legge pan; stereo: Bilanciamento, o Pan
/// stereo (i due canali a pan ∓ larghezza) se scelto nel menu del pan in Mandate sui fader.
pub fn send_pan_matrix(s: &crate::mix::BusSend, stereo_src: bool, law: crate::psettings::PanLaw, balancers: bool) -> [f32; 4] {
    let pan = s.pan.clamp(-1.0, 1.0);
    if stereo_src && s.pan_stereo {
        let w = s.pan_spread.clamp(0.0, 1.0);
        let (ll, lr) = law.mono_gains((pan - w).clamp(-1.0, 1.0));
        let (rl, rr) = law.mono_gains((pan + w).clamp(-1.0, 1.0));
        return [ll, rl, lr, rr];
    }
    let (gl, gr) = if stereo_src { law.balance_gains(pan, balancers) } else { law.mono_gains(pan) };
    [gl, 0.0, 0.0, gr]
}
