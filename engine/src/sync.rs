//! Impostazioni progetto ▸ Sincronizzazione (Generali, Audio, MIDI), legame tra posizioni
//! musicali e tempo SMPTE, generatore di MIDI Clock / SPP / MTC (nel motore, al campione) e
//! inseguitore della sincronizzazione esterna (Sonora come ricevitore di MTC o MIDI Clock).

use crate::model::{PPQ, Project};
use crate::timecode::{self, ClockEvent, ClockFollower, FrameRate, Mmc, MtcDecoder, Timecode};
use serde::{Deserialize, Serialize};

/// Modo di sincronizzazione (Generali ▸ Modo sincronizzazione).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SyncMode {
    /// Clock interno: Sonora trasmette (MIDI Clock / MTC).
    #[default]
    Internal,
    /// Ableton Link (protocollo di rete: non disponibile).
    AbletonLink,
    /// Segue l'MTC in ingresso.
    Mtc,
    /// Manuale: segue gli impulsi di MIDI Clock in ingresso.
    Manual,
}

/// Una riga della scheda MIDI (fino a 10 destinazioni).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct SyncDest {
    /// Porta di uscita; vuota = nessuna, «*» = Tutte.
    pub port: String,
    pub clock: bool,
    /// Ritardo del clock in ms (negativo = in anticipo).
    pub delay_ms: f32,
    pub pdc: bool,
    pub mtc: bool,
    pub mmc: bool,
}

pub const ALL_PORTS: &str = "*";
pub const MAX_DESTS: usize = 10;

/// Modo clock (scheda MIDI).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ClockMode {
    /// Pattern: Start quantizzato sulla lunghezza del pattern.
    Pattern,
    /// Song: SPP all'avvio e Stop/SPP/Continue al salto del ciclo.
    #[default]
    SongStopSppContinue,
    /// Song: SPP all'avvio e al salto del ciclo.
    SongSppCycle,
    /// Song: SPP solo all'avvio.
    SongSppStart,
}

/// Sincronizzazione dell'audio con l'MTC (scheda Audio, menu «Core Audio»).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AudioSyncMode {
    /// La velocità segue di continuo il trasmettitore.
    #[default]
    MtcContinuous,
    /// Avvio in sincrono, velocità costante adattata a quella misurata nella corsa precedente.
    MtcTriggerAuto,
    /// Avvio in sincrono, velocità nominale.
    MtcTrigger,
    /// Nessun intervento sulla velocità (clock esterno dell'hardware).
    ExternalFree,
}

/// Impostazioni ▸ MIDI ▸ Sincronizzazione (dell'applicazione, non del progetto).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MidiSyncPrefs {
    /// Tutte le uscite MIDI: ritardo (ms, negativo = in anticipo).
    pub out_delay_ms: f32,
    /// Ritardo di aggancio dell'MTC (fotogrammi ignorati all'inizio).
    pub mtc_pickup_frames: u32,
    /// Ritarda la trasmissione dell'MTC di (ms).
    pub mtc_delay_ms: f32,
    /// MMC: false = messaggi standard, true = vecchio formato Fostex.
    pub mmc_fostex: bool,
    /// ID di uscita/ingresso MMC (None = Tutti).
    pub mmc_out_id: Option<u8>,
    pub mmc_in_id: Option<u8>,
    /// Trasmetti Locate quando si preme Stop due volte.
    pub locate_double_stop: bool,
    /// Trasmetti Locate trascinando regioni o eventi (a trasporto fermo).
    pub locate_drag: bool,
    /// Trasmetti l'abilitazione alla registrazione delle tracce audio.
    pub mmc_audio_rec: bool,
}

impl Default for MidiSyncPrefs {
    fn default() -> Self {
        MidiSyncPrefs { out_delay_ms: 0.0, mtc_pickup_frames: 0, mtc_delay_ms: 0.0, mmc_fostex: false, mmc_out_id: None, mmc_in_id: None, locate_double_stop: true, locate_drag: false, mmc_audio_rec: false }
    }
}

impl MidiSyncPrefs {
    /// ID MMC (127 = tutti).
    pub fn out_id(&self) -> u8 {
        self.mmc_out_id.unwrap_or(127)
    }
    pub fn in_id(&self) -> u8 {
        self.mmc_in_id.unwrap_or(127)
    }
}

/// Impostazioni progetto ▸ Sincronizzazione.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncSettings {
    pub mode: SyncMode,
    /// Ableton Link: trasmetti e ricevi Start/Stop.
    pub link_start_stop: bool,
    /// Abilita automaticamente la sincronizzazione esterna e Tap Tempo.
    pub auto_enable: bool,
    /// Drop frame per la frequenza in `Project::frame_rate`.
    pub drop_frame: bool,
    /// Rileva automaticamente il formato dell'MTC.
    pub auto_detect_mtc: bool,
    /// Convalida MTC: 0 = sempre, altrimenti ogni n fotogrammi.
    pub validate_mtc: u32,
    /// La posizione `bar_tick` suona al timecode `smpte_start` (scarto SMPTE del progetto).
    pub bar_tick: u64,
    pub smpte_start: Timecode,
    /// Scarto di vista SMPTE separato.
    pub separate_view: bool,
    pub view_bar_tick: u64,
    pub view_smpte: Timecode,
    pub audio_mode: AudioSyncMode,
    pub dests: Vec<SyncDest>,
    pub clock_mode: ClockMode,
    /// Avvio del clock alla posizione (tick) e lunghezza del pattern (misure).
    pub clock_start: u64,
    pub pattern_bars: u32,
    pub transmit_mmc: bool,
    pub listen_mmc: bool,
}

impl Default for SyncSettings {
    fn default() -> Self {
        SyncSettings {
            mode: SyncMode::Internal,
            link_start_stop: false,
            auto_enable: false,
            drop_frame: false,
            auto_detect_mtc: true,
            validate_mtc: 0,
            bar_tick: 0,
            smpte_start: Timecode::new(1, 0, 0, 0),
            separate_view: false,
            view_bar_tick: 0,
            view_smpte: Timecode::new(0, 0, 0, 0),
            audio_mode: AudioSyncMode::MtcContinuous,
            dests: vec![SyncDest::default(); MAX_DESTS],
            clock_mode: ClockMode::SongStopSppContinue,
            clock_start: 0,
            pattern_bars: 1,
            transmit_mmc: false,
            listen_mmc: false,
        }
    }
}

impl SyncSettings {
    pub fn is_default(&self) -> bool {
        *self == SyncSettings::default()
    }
}

// ---------------------------------------------------------------- posizioni SMPTE

/// Frequenza fotogrammi del progetto (con drop frame).
pub fn rate(p: &Project) -> FrameRate {
    FrameRate::from_f32(p.frame_rate, p.sync.drop_frame)
}

pub fn set_rate(p: &mut Project, r: FrameRate) {
    p.frame_rate = r.as_f32();
    p.sync.drop_frame = r.drop();
}

/// Secondi dall'inizio anche per posizioni negative (pre-roll, al tempo iniziale).
fn secs_signed(p: &Project, tick: f64) -> f64 {
    if tick >= 0.0 { p.tick_to_seconds(tick) } else { tick / PPQ as f64 * 60.0 / p.bpm.clamp(5.0, 999.0) }
}

fn tick_signed(p: &Project, rel: f64) -> f64 {
    if rel >= 0.0 { p.seconds_to_tick(rel) } else { rel * p.bpm.clamp(5.0, 999.0) / 60.0 * PPQ as f64 }
}

/// Tempo SMPTE reale (s assoluti) alla posizione `tick` (può essere negativa).
pub fn smpte_secs(p: &Project, tick: f64) -> f64 {
    let r = rate(p);
    p.sync.smpte_start.to_secs(r) + secs_signed(p, tick) - secs_signed(p, p.sync.bar_tick as f64)
}

/// Posizione (tick) del tempo SMPTE reale `s`.
pub fn tick_at_smpte(p: &Project, s: f64) -> f64 {
    let r = rate(p);
    tick_signed(p, s - p.sync.smpte_start.to_secs(r) + secs_signed(p, p.sync.bar_tick as f64))
}

/// Timecode SMPTE reale (Lista dei ritmi).
pub fn real_tc(p: &Project, tick: f64) -> Timecode {
    Timecode::from_secs(smpte_secs(p, tick), rate(p))
}

/// Tempo mostrato nelle finestre (con lo scarto di vista SMPTE separato, se attivo).
pub fn view_secs(p: &Project, tick: f64) -> f64 {
    if p.sync.separate_view {
        p.sync.view_smpte.to_secs(rate(p)) + secs_signed(p, tick) - secs_signed(p, p.sync.view_bar_tick as f64)
    } else {
        smpte_secs(p, tick)
    }
}

/// Timecode da mostrare (LCD, righello, liste) alla posizione `tick`.
pub fn display_tc(p: &Project, tick: f64) -> Timecode {
    Timecode::from_secs(view_secs(p, tick), rate(p))
}

pub fn display_text(p: &Project, tick: f64, sub: bool) -> String {
    display_tc(p, tick).format(rate(p), sub)
}

/// Tick del timecode digitato nelle finestre (inverso di `display_tc`).
pub fn tick_of_display(p: &Project, tc: &Timecode) -> f64 {
    let r = rate(p);
    let s = tc.to_secs(r);
    if p.sync.separate_view {
        tick_signed(p, s - p.sync.view_smpte.to_secs(r) + secs_signed(p, p.sync.view_bar_tick as f64)).max(0.0)
    } else {
        tick_at_smpte(p, s).max(0.0)
    }
}

/// Durata di un fotogramma (s).
pub fn frame_secs(p: &Project) -> f64 {
    1.0 / rate(p).fps()
}

/// Posizione spostata di `frames` fotogrammi (Indietro/Avanti di un fotogramma), allineata al
/// fotogramma intero.
pub fn step_frames(p: &Project, tick: f64, frames: i64) -> f64 {
    let fps = rate(p).fps();
    let s = smpte_secs(p, tick) * fps;
    let cur = (s + 1e-6).floor();
    let target = if frames < 0 && s - cur > 1e-6 { cur + (frames + 1) as f64 } else { cur + frames as f64 };
    tick_at_smpte(p, target / fps).max(0.0)
}

/// Lista dei ritmi: imposta il tempo SMPTE reale dell'evento di tempo `k` cambiando il ritmo
/// dell'evento precedente (o quello iniziale). Restituisce il nuovo ritmo, se possibile.
pub fn place_tempo_at_smpte(p: &mut Project, k: usize, s: f64) -> Option<f64> {
    let tick = p.tempo_changes.get(k)?.tick;
    let prev_tick = if k == 0 { 0 } else { p.tempo_changes[k - 1].tick };
    if tick <= prev_tick {
        return None;
    }
    let target_rel = s - smpte_secs(p, prev_tick as f64);
    if target_rel <= 0.0 {
        return None;
    }
    let bpm = (tick - prev_tick) as f64 / PPQ as f64 * 60.0 / target_rel;
    if !(5.0..=990.0).contains(&bpm) {
        return None;
    }
    if k == 0 {
        p.bpm = bpm;
    } else {
        p.tempo_changes[k - 1].bpm = bpm;
    }
    Some(bpm)
}

// ---------------------------------------------------------------- generatore (motore)

/// Evento d'uscita del generatore: porta, byte (1…3), ritardo nel blocco (s).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SyncOut {
    pub port: u16,
    pub bytes: [u8; 3],
    pub len: u8,
    pub delay: f32,
}

/// Stato della sincronizzazione mandato al motore dall'interfaccia.
#[derive(Clone, Debug, PartialEq)]
pub struct EngineSync {
    /// Velocità imposta dalla sorgente esterna (1 = nominale).
    pub speed: f64,
    /// Sonora riceve MTC / MIDI Clock: non li ritrasmette.
    pub mtc_slave: bool,
    pub clock_slave: bool,
    pub prefs: MidiSyncPrefs,
}

impl Default for EngineSync {
    fn default() -> Self {
        EngineSync { speed: 1.0, mtc_slave: false, clock_slave: false, prefs: MidiSyncPrefs::default() }
    }
}

/// Stato del generatore di MIDI Clock / SPP / MTC.
#[derive(Clone, Debug, Default)]
pub struct SyncGen {
    playing: bool,
    /// Il clock è partito (dopo la posizione di avvio / il quantizzatore del pattern).
    clock_running: bool,
    last_end: Option<f64>,
    /// Ultima posizione a trasporto fermo (SPP alla localizzazione).
    stopped_pos: Option<f64>,
    qf: Vec<(f64, [u8; 2])>,
}

/// Porte di una destinazione (indici in `ports`).
fn dest_ports(d: &SyncDest, ports: &[String]) -> Vec<u16> {
    if d.port == ALL_PORTS {
        (0..ports.len() as u16).collect()
    } else if d.port.is_empty() {
        Vec::new()
    } else {
        ports.iter().position(|p| *p == d.port).map(|i| vec![i as u16]).unwrap_or_default()
    }
}

/// Porte (senza doppioni) delle destinazioni che soddisfano `f`.
pub fn ports_where(s: &SyncSettings, ports: &[String], f: impl Fn(&SyncDest) -> bool) -> Vec<u16> {
    let mut v: Vec<u16> = s.dests.iter().filter(|d| f(d)).flat_map(|d| dest_ports(d, ports)).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// C'è qualcosa da trasmettere (clock o MTC verso almeno una porta)?
pub fn transmits(s: &SyncSettings) -> bool {
    s.dests.iter().any(|d| !d.port.is_empty() && (d.clock || d.mtc))
}

impl SyncGen {
    /// Elabora un blocco. `segments`: (primo campione, campioni, tick iniziale, tick per campione).
    /// `playing`: stato del trasporto; `pos`: posizione quando fermo; `pdc`: compensazione (s).
    #[allow(clippy::too_many_arguments)]
    pub fn process(&mut self, p: &Project, ports: &[String], sr: f64, playing: bool, pos: f64, segments: &[(usize, usize, f64, f64)], pdc: f64, es: &EngineSync, out: &mut Vec<SyncOut>) {
        let s = &p.sync;
        let r = rate(p);
        let prefs = &es.prefs;
        let push = |out: &mut Vec<SyncOut>, ports: &[u16], b: &[u8], delay: f64| {
            for &pt in ports {
                let mut bytes = [0u8; 3];
                bytes[..b.len().min(3)].copy_from_slice(&b[..b.len().min(3)]);
                out.push(SyncOut { port: pt, bytes, len: b.len().min(3) as u8, delay: delay.max(0.0) as f32 });
            }
        };
        // Destinazioni del clock (non ritrasmesso se lo si riceve).
        let rows: Vec<(&SyncDest, Vec<u16>)> = s.dests.iter().filter(|d| d.clock && !es.clock_slave).map(|d| (d, dest_ports(d, ports))).filter(|(_, v)| !v.is_empty()).collect();
        let started = playing && !self.playing;
        let stopped = !playing && self.playing;
        self.playing = playing;
        if stopped {
            self.clock_running = false;
            self.last_end = None;
            self.stopped_pos = Some(pos);
            for (_, pts) in &rows {
                push(out, pts, &[timecode::STOP], 0.0);
                push(out, pts, &timecode::spp(sixteenth(pos)), 0.0);
            }
            return;
        }
        if !playing {
            // Localizzazione a trasporto fermo: nuovo Song Position Pointer.
            if self.stopped_pos.is_some_and(|q| (q - pos).abs() > 0.5) {
                for (_, pts) in &rows {
                    push(out, pts, &timecode::spp(sixteenth(pos)), 0.0);
                }
            }
            self.stopped_pos = Some(pos);
            return;
        }
        self.stopped_pos = None;
        if segments.is_empty() {
            return;
        }
        if started {
            self.clock_running = false;
            self.last_end = None;
        }
        let first_tick = segments[0].2;
        // Salto (ciclo o spostamento durante la riproduzione).
        let jumped = self.last_end.is_some_and(|e| (e - first_tick).abs() > 1.0);
        let mut seg_jump = vec![jumped];
        for w in segments.windows(2) {
            seg_jump.push((w[0].2 + w[0].1 as f64 * w[0].3 - w[1].2).abs() > 1.0);
        }
        let mut began = false;
        let bar0 = p.bar_at(s.clock_start);
        let pattern_len = (bar0.beat_len() as f64 * bar0.beats as f64).max(1.0) * s.pattern_bars.max(1) as f64;
        for (si, &(f0, n, t0, tps)) in segments.iter().enumerate() {
            let tps = tps.max(1e-9);
            let t1 = t0 + n as f64 * tps;
            let base = f0 as f64 / sr;
            // MIDI Clock e SPP.
            for (d, pts) in &rows {
                let dl = (d.delay_ms + prefs.out_delay_ms) as f64 / 1000.0 + if d.pdc { pdc } else { 0.0 };
                let dt = dl * sr * tps;
                let (w0, w1) = (t0 - dt, t1 - dt);
                let at = |tick: f64| base + (tick - t0) / tps / sr + dl;
                if self.clock_running && seg_jump[si] && !(si == 0 && started) {
                    // Salto del ciclo secondo il modo clock.
                    match s.clock_mode {
                        ClockMode::SongStopSppContinue => {
                            push(out, pts, &[timecode::STOP], at(w0));
                            push(out, pts, &timecode::spp(sixteenth(w0.max(0.0))), at(w0));
                            push(out, pts, &[timecode::CONTINUE], at(w0));
                        }
                        ClockMode::SongSppCycle => push(out, pts, &timecode::spp(sixteenth(w0.max(0.0))), at(w0)),
                        _ => {}
                    }
                }
                // Avvio del clock: dalla posizione di avvio, o quantizzato sul pattern.
                if !self.clock_running {
                    let cs = s.clock_start as f64;
                    let go = match s.clock_mode {
                        ClockMode::Pattern => {
                            let k = ((w0 - cs) / pattern_len).ceil().max(0.0);
                            let q = cs + k * pattern_len;
                            (q >= w0 && q < w1).then_some(q)
                        }
                        _ => {
                            if w1 > cs { Some(w0.max(cs)) } else { None }
                        }
                    };
                    if let Some(g) = go {
                        let g = g.max(0.0);
                        if s.clock_mode == ClockMode::Pattern || g <= 0.5 {
                            push(out, pts, &[timecode::START], at(g));
                        } else {
                            push(out, pts, &timecode::spp(sixteenth(g)), at(g));
                            push(out, pts, &[timecode::CONTINUE], at(g));
                        }
                        began = true;
                        // Gli impulsi partono dal punto di avvio.
                        emit_clocks(g, w1, &at, pts, out);
                    }
                } else {
                    emit_clocks(w0, w1, &at, pts, out);
                }
            }
            // MTC (non ritrasmesso se lo si riceve).
            if !es.mtc_slave {
                let base_rate = r.mtc_base();
                let ff = |tick: f64| smpte_secs(p, tick) * base_rate.fps();
                for d in s.dests.iter().filter(|d| d.mtc) {
                    let pts = dest_ports(d, ports);
                    if pts.is_empty() {
                        continue;
                    }
                    let dl = prefs.mtc_delay_ms as f64 / 1000.0 + if d.pdc { pdc } else { 0.0 };
                    let fr0 = ff(t0) - dl * base_rate.fps();
                    let fr1 = ff(t1) - dl * base_rate.fps();
                    let fps = (fr1 - fr0) / (n as f64 / sr).max(1e-9);
                    self.qf.clear();
                    timecode::quarter_frames_between(fr0.max(0.0), fr1.max(0.0), r, &mut self.qf);
                    for (df, m) in &self.qf {
                        push(out, &pts, m, base + df / fps.max(1e-6));
                    }
                }
            }
        }
        if began {
            self.clock_running = true;
        }
        let last = segments.last().unwrap();
        self.last_end = Some(last.2 + last.1 as f64 * last.3);
    }
}

/// Impulsi di clock (ogni PPQ/24 tick) nella finestra [w0, w1).
fn emit_clocks(w0: f64, w1: f64, at: &dyn Fn(f64) -> f64, pts: &[u16], out: &mut Vec<SyncOut>) {
    let step = (PPQ / timecode::CLOCKS_PER_QUARTER) as f64;
    let mut c = (w0 / step).ceil() * step;
    while c < w1 {
        if c >= 0.0 {
            for &pt in pts {
                out.push(SyncOut { port: pt, bytes: [timecode::CLOCK, 0, 0], len: 1, delay: at(c).max(0.0) as f32 });
            }
        }
        c += step;
    }
}

/// Posizione in sedicesimi per l'SPP (arrotondata).
pub fn sixteenth(tick: f64) -> u32 {
    (tick.max(0.0) / (PPQ / 4) as f64).round() as u32
}

/// Messaggi SysEx a una localizzazione (trasporto fermo): Full Frame per le porte MTC.
pub fn full_frame_at(p: &Project, tick: f64) -> [u8; 10] {
    let r = rate(p);
    let base = r.mtc_base();
    let tc = Timecode::from_frames((smpte_secs(p, tick) * base.fps()).floor().max(0.0) as i64, base);
    timecode::full_frame(&tc, base)
}

/// Comando MMC Locate alla posizione `tick`.
pub fn mmc_locate(p: &Project, tick: f64, id: u8) -> Vec<u8> {
    let r = rate(p);
    let base = r.mtc_base();
    let secs = smpte_secs(p, tick).max(0.0);
    let mut tc = Timecode::from_frames((secs * base.fps()).floor() as i64, base);
    tc.sub = (((secs * base.fps()).fract()) * 100.0) as u32;
    Mmc::Locate(tc).bytes(id, base)
}

// ---------------------------------------------------------------- ricezione (Sonora ricevitore)

/// Sorgente a cui Sonora è agganciato.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncSource {
    Mtc,
    Clock,
}

/// Azioni sul trasporto chieste dalla sorgente esterna.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Follow {
    /// Avvia da questo tick.
    Play(f64),
    /// Sposta il cursore (anche durante la riproduzione, per correggere la deriva).
    Locate(f64),
    Stop,
    /// Nuova frequenza fotogrammi rilevata dall'MTC.
    Rate(FrameRate),
}

/// Fotogrammi senza quarter frame dopo cui l'MTC si considera fermo.
pub const MTC_TIMEOUT_FRAMES: f64 = 8.0;
/// Deriva oltre cui si rilocalizza (fotogrammi).
pub const MTC_TOLERANCE_FRAMES: f64 = 2.0;
/// Guadagno della correzione di fase (velocità relativa per secondo di deriva) e suo limite.
const PHASE_GAIN: f64 = 0.5;
const PHASE_MAX: f64 = 0.02;
/// MIDI Clock fermo dopo questo silenzio (s).
pub const CLOCK_TIMEOUT: f64 = 0.5;

/// Inseguitore della sincronizzazione esterna: riceve i messaggi MIDI di sistema con l'istante
/// di arrivo e, a ogni aggiornamento, dice al trasporto cosa fare e a che velocità andare.
#[derive(Clone, Debug)]
pub struct SyncFollower {
    pub mtc: MtcDecoder,
    pub clock: ClockFollower,
    /// Sorgente agganciata.
    pub source: Option<SyncSource>,
    /// Trasporto avviato dalla sorgente esterna.
    pub running: bool,
    /// Velocità da imporre al motore.
    pub speed: f64,
    /// Rapporto misurato tra MTC ricevuto e frequenza nominale (scheda Audio).
    pub mtc_ratio: f64,
    /// Ultima deviazione di fase (s, positiva = Sonora in anticipo).
    pub drift: f64,
    /// Frequenza dell'MTC in ingresso (display MIDI Activity).
    pub in_rate: Option<FrameRate>,
    /// MTC Trigger + Auto Speed Detection: velocità misurata per il prossimo avvio.
    auto_ratio: f64,
    last_validate: f64,
    started_at: f64,
    last_code: Option<u8>,
    mmc: Vec<Mmc>,
}

impl Default for SyncFollower {
    fn default() -> Self {
        SyncFollower { mtc: MtcDecoder::default(), clock: ClockFollower::default(), source: None, running: false, speed: 1.0, mtc_ratio: 1.0, drift: 0.0, in_rate: None, auto_ratio: 1.0, last_validate: 0.0, started_at: f64::NEG_INFINITY, last_code: None, mmc: Vec::new() }
    }
}

impl SyncFollower {
    /// Messaggio di sistema ricevuto all'istante `t` (s). `mmc_id`: ID d'ingresso MMC.
    pub fn input(&mut self, b: &[u8], t: f64, mmc_id: u8) {
        match b.first() {
            Some(0xF1) if b.len() >= 2 => self.mtc.quarter(b[1], t),
            Some(0xF0) => {
                if let Some((tc, code)) = timecode::parse_full_frame(b) {
                    self.mtc.full(tc, code);
                } else if let Some(m) = Mmc::parse(b, mmc_id) {
                    self.mmc.push(m);
                }
            }
            Some(0xF2 | 0xF8 | 0xFA | 0xFB | 0xFC) => self.clock.byte(b, t),
            _ => {}
        }
    }

    /// Libera la sorgente e torna a velocità nominale.
    pub fn release(&mut self) {
        self.source = None;
        self.running = false;
        self.speed = 1.0;
        self.drift = 0.0;
    }

    /// Aggiornamento all'istante `t`: `pos` e `playing` sono lo stato attuale del trasporto.
    #[allow(clippy::too_many_arguments)]
    pub fn update(&mut self, p: &Project, prefs: &MidiSyncPrefs, t: f64, pos: f64, playing: bool, out: &mut Vec<Follow>) {
        let s = &p.sync;
        let ext = p.settings.sync_on;
        let listen_mtc = (ext && s.mode == SyncMode::Mtc) || s.auto_enable;
        let listen_clock = (ext && s.mode == SyncMode::Manual) || s.auto_enable;
        let mut r = rate(p);
        // Formato dell'MTC in ingresso (Rileva automaticamente il formato).
        if self.mtc.frames.is_some() && self.last_code != Some(self.mtc.code) {
            self.last_code = Some(self.mtc.code);
            let nr = FrameRate::interpret_mtc(self.mtc.code, r);
            self.in_rate = Some(nr);
            if s.auto_detect_mtc && listen_mtc && nr != r {
                out.push(Follow::Rate(nr));
                r = nr;
            }
        }
        let base_fps = r.mtc_base().fps();
        let mtc_frames = self.mtc.frames_at(t, MTC_TIMEOUT_FRAMES / base_fps);
        let pickup = prefs.mtc_pickup_frames as f64 / base_fps;
        let mtc_ok = mtc_frames.is_some() && self.mtc.started.is_some_and(|st| t - st >= pickup);
        if mtc_frames.is_none() {
            self.mtc_ratio = 1.0;
        } else {
            self.mtc_ratio = 1.0 + self.mtc.deviation(r);
        }
        let clock_alive = self.clock.last_at().is_some_and(|l| t - l < CLOCK_TIMEOUT);
        // Sorgente non più ascoltata: si libera.
        match self.source {
            Some(SyncSource::Mtc) if !listen_mtc => self.stop_ext(out),
            Some(SyncSource::Clock) if !listen_clock => self.stop_ext(out),
            _ => {}
        }
        // Aggancio alla prima sorgente che arriva.
        if self.source.is_none() {
            if listen_mtc && mtc_ok {
                self.source = Some(SyncSource::Mtc);
            } else if listen_clock && (clock_alive || !self.clock.events.is_empty()) {
                self.source = Some(SyncSource::Clock);
            }
        }
        if self.source != Some(SyncSource::Clock) {
            self.clock.events.clear();
        }
        match self.source {
            Some(SyncSource::Mtc) => self.follow_mtc(p, r, mtc_frames.filter(|_| mtc_ok), t, pos, playing, out),
            Some(SyncSource::Clock) => self.follow_clock(p, t, pos, playing, clock_alive, out),
            None => {}
        }
        // Rilascio automatico (Abilita automaticamente): la sorgente tace.
        if s.auto_enable && !ext && !self.running {
            let alive = match self.source {
                Some(SyncSource::Mtc) => mtc_frames.is_some(),
                Some(SyncSource::Clock) => clock_alive,
                None => true,
            };
            if !alive {
                self.release();
            }
        }
        // Full Frame e MMC (ignorati se arriva MTC).
        let full = self.mtc.full_frame.take();
        let mmc = std::mem::take(&mut self.mmc);
        if mtc_frames.is_none() {
            if let Some((tc, code)) = full {
                if s.listen_mmc || listen_mtc {
                    let fr = match code & 3 {
                        0 => FrameRate::F24,
                        1 => FrameRate::F25,
                        2 => FrameRate::F29_97D,
                        _ => FrameRate::F29_97,
                    };
                    let secs = tc.to_frames(fr) as f64 / r.mtc_base().fps();
                    out.push(Follow::Locate(tick_at_smpte(p, secs).max(0.0)));
                }
            }
            if s.listen_mmc {
                for m in mmc {
                    match m {
                        Mmc::Play | Mmc::DeferredPlay if !playing => out.push(Follow::Play(pos)),
                        Mmc::Stop if playing => out.push(Follow::Stop),
                        Mmc::Locate(tc) => {
                            let secs = tc.to_frames(r.mtc_base()) as f64 / r.mtc_base().fps();
                            out.push(Follow::Locate(tick_at_smpte(p, secs).max(0.0)));
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    fn stop_ext(&mut self, out: &mut Vec<Follow>) {
        if self.running {
            out.push(Follow::Stop);
        }
        self.release();
    }

    #[allow(clippy::too_many_arguments)]
    fn follow_mtc(&mut self, p: &Project, r: FrameRate, frames: Option<f64>, t: f64, pos: f64, playing: bool, out: &mut Vec<Follow>) {
        let base_fps = r.mtc_base().fps();
        let Some(fr) = frames else {
            if self.running {
                // L'MTC si è fermato.
                if p.sync.audio_mode == AudioSyncMode::MtcTriggerAuto {
                    self.auto_ratio = self.auto_ratio.clamp(0.9, 1.1);
                }
                out.push(Follow::Stop);
                self.running = false;
                self.speed = 1.0;
            }
            return;
        };
        let secs = fr / base_fps;
        let tick = tick_at_smpte(p, secs);
        let ratio = self.mtc_ratio;
        let restart = !playing && t - self.started_at > 0.25;
        if !self.running || restart {
            out.push(Follow::Play(tick.max(0.0)));
            self.running = true;
            self.started_at = t;
            self.last_validate = t;
            self.drift = 0.0;
            self.speed = match p.sync.audio_mode {
                AudioSyncMode::MtcContinuous => ratio,
                AudioSyncMode::MtcTriggerAuto => self.auto_ratio,
                _ => 1.0,
            };
            return;
        }
        if !playing {
            return;
        }
        let drift = smpte_secs(p, pos) - secs;
        self.drift = drift;
        let v = p.sync.validate_mtc;
        if v == 0 || (t - self.last_validate) * base_fps >= v as f64 {
            self.last_validate = t;
            if drift.abs() > MTC_TOLERANCE_FRAMES / base_fps {
                out.push(Follow::Locate(tick.max(0.0)));
                self.drift = 0.0;
            }
        }
        match p.sync.audio_mode {
            AudioSyncMode::MtcContinuous => self.speed = (ratio * (1.0 - (drift * PHASE_GAIN).clamp(-PHASE_MAX, PHASE_MAX))).clamp(0.5, 2.0),
            AudioSyncMode::MtcTriggerAuto => self.auto_ratio = ratio,
            _ => self.speed = 1.0,
        }
    }

    fn follow_clock(&mut self, p: &Project, t: f64, pos: f64, playing: bool, alive: bool, out: &mut Vec<Follow>) {
        let step = (PPQ / timecode::CLOCKS_PER_QUARTER) as f64;
        for ev in std::mem::take(&mut self.clock.events) {
            match ev {
                ClockEvent::Start => {
                    out.push(Follow::Play(0.0));
                    self.running = true;
                    self.started_at = t;
                }
                ClockEvent::Continue => {
                    out.push(Follow::Play(self.clock.clocks as f64 * step));
                    self.running = true;
                    self.started_at = t;
                }
                ClockEvent::Stop => {
                    if self.running || playing {
                        out.push(Follow::Stop);
                    }
                    self.running = false;
                    self.speed = 1.0;
                }
                ClockEvent::Position(sp) => {
                    if !self.running {
                        out.push(Follow::Locate(sp as f64 * (PPQ / 4) as f64));
                    }
                }
            }
        }
        if !self.running || !playing || t - self.started_at < 0.05 {
            return;
        }
        if !alive {
            // Impulsi interrotti: si mantiene la velocità attuale.
            return;
        }
        let Some(bpm) = self.clock.bpm() else { return };
        let ext_tick = self.clock.ticks_at(t);
        let drift_ticks = pos - ext_tick;
        let tps = bpm / 60.0 * PPQ as f64;
        self.drift = drift_ticks / tps;
        if drift_ticks.abs() > (PPQ / 4) as f64 {
            out.push(Follow::Locate(ext_tick.max(0.0)));
            self.drift = 0.0;
        }
        let local = p.bpm_at(pos.max(0.0) as u64).max(1.0);
        self.speed = (bpm / local * (1.0 - (self.drift * PHASE_GAIN).clamp(-PHASE_MAX, PHASE_MAX))).clamp(0.25, 4.0);
    }

    /// Stato per il motore.
    pub fn engine_state(&self, prefs: &MidiSyncPrefs) -> EngineSync {
        EngineSync { speed: if self.running { self.speed } else { 1.0 }, mtc_slave: self.source == Some(SyncSource::Mtc), clock_slave: self.source == Some(SyncSource::Clock), prefs: prefs.clone() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proj() -> Project {
        let mut p = Project::default();
        p.bpm = 120.0;
        p.tempo_changes.clear();
        p.signature_changes.clear();
        p.sync.dests[0] = SyncDest { port: "A".into(), clock: true, ..Default::default() };
        p
    }

    #[test]
    fn smpte_offset_mapping() {
        let mut p = proj();
        set_rate(&mut p, FrameRate::F25);
        // Predefinito: 1 1 1 1 suona a 01:00:00:00.
        assert_eq!(display_text(&p, 0.0, false), "01:00:00:00");
        // 2 s = 4 semiminime a 120.
        assert_eq!(display_text(&p, 4.0 * PPQ as f64, false), "01:00:02:00");
        assert!((tick_at_smpte(&p, 3602.0) - 4.0 * PPQ as f64).abs() < 1e-6);
        p.sync.separate_view = true;
        assert_eq!(display_text(&p, 4.0 * PPQ as f64, false), "00:00:02:00");
        // La Lista dei ritmi mostra sempre il tempo SMPTE reale.
        assert_eq!(real_tc(&p, 4.0 * PPQ as f64).format(rate(&p), false), "01:00:02:00");
        let tc = Timecode::new(0, 0, 2, 0);
        assert!((tick_of_display(&p, &tc) - 4.0 * PPQ as f64).abs() < 1e-6);
        // Misura 2 (tick 3840) suona a 10:00:00:00.
        p.sync.separate_view = false;
        p.sync.bar_tick = 4 * PPQ;
        p.sync.smpte_start = Timecode::new(10, 0, 0, 0);
        assert_eq!(display_text(&p, 4.0 * PPQ as f64, false), "10:00:00:00");
        assert_eq!(display_text(&p, 0.0, false), "09:59:58:00");
        set_rate(&mut p, FrameRate::F29_97D);
        assert!(display_text(&p, 0.0, false).contains(';'));
        assert_eq!(rate(&p), FrameRate::F29_97D);
        // Sottofotogrammi: mezzo fotogramma a 25 fps = 40/80.
        set_rate(&mut p, FrameRate::F25);
        let half = tick_at_smpte(&p, 36000.0 + 0.02);
        assert_eq!(display_text(&p, half, true), "10:00:00:00.40");
    }

    #[test]
    fn frame_steps_and_tempo_placement() {
        let mut p = proj();
        set_rate(&mut p, FrameRate::F25);
        // Un fotogramma a 25 fps e 120 BPM = 0,04 s = 76,8 tick.
        let one = step_frames(&p, 0.0, 1);
        assert!((one - 76.8).abs() < 1e-6, "{one}");
        assert!((step_frames(&p, one, -1)).abs() < 1e-6);
        // Da metà fotogramma, indietro va all'inizio del fotogramma.
        assert!((step_frames(&p, 100.0, -1) - 76.8).abs() < 1e-6);
        // Posiziona la misura 3 a 01:00:05:00: il ritmo iniziale diventa 96 BPM.
        p.tempo_changes.push(crate::model::TempoChange { tick: 8 * PPQ, bpm: 140.0 });
        let bpm = place_tempo_at_smpte(&mut p, 0, 3605.0).unwrap();
        assert!((bpm - 96.0).abs() < 1e-9);
        assert_eq!(real_tc(&p, 8.0 * PPQ as f64).format(rate(&p), false), "01:00:05:00");
        assert!(place_tempo_at_smpte(&mut p, 0, 3599.0).is_none());
    }

    fn run(g: &mut SyncGen, p: &Project, playing: bool, t0: f64, n: usize) -> Vec<SyncOut> {
        let sr = 48000.0;
        let tps = p.bpm / 60.0 * PPQ as f64 / sr;
        let mut out = Vec::new();
        g.process(p, &["A".into(), "B".into()], sr, playing, t0, &[(0, n, t0, tps)], 0.0, &EngineSync::default(), &mut out);
        out
    }

    #[test]
    fn clock_start_and_pulses() {
        let p = proj();
        let mut g = SyncGen::default();
        // Un secondo a 120 BPM = 2 semiminime = 48 impulsi, con Start all'inizio.
        let out = run(&mut g, &p, true, 0.0, 48000);
        assert_eq!(out[0].bytes[0], timecode::START);
        assert_eq!(out.iter().filter(|e| e.bytes[0] == timecode::CLOCK).count(), 48);
        let next = run(&mut g, &p, true, 1920.0, 24000);
        assert_eq!(next.iter().filter(|e| e.bytes[0] == timecode::CLOCK).count(), 24);
        assert!(next.iter().all(|e| e.bytes[0] == timecode::CLOCK));
        // Salto del ciclo: Stop, SPP, Continue.
        let jump = run(&mut g, &p, true, 0.0, 480);
        assert_eq!(jump[0].bytes[0], timecode::STOP);
        assert_eq!(jump[1].bytes[0], 0xF2);
        assert_eq!(jump[2].bytes[0], timecode::CONTINUE);
        let stop = run(&mut g, &p, false, 960.0, 480);
        assert_eq!(stop[0].bytes[0], timecode::STOP);
        assert_eq!(&stop[1].bytes, &timecode::spp(4));
        // Localizzazione da fermo: nuovo SPP.
        assert!(run(&mut g, &p, false, 960.0, 480).is_empty());
        assert_eq!(&run(&mut g, &p, false, 1920.0, 480)[0].bytes, &timecode::spp(8));
        // Avvio a metà brano: SPP + Continue.
        let mid = run(&mut g, &p, true, 3840.0, 480);
        assert_eq!(&mid[0].bytes, &timecode::spp(16));
        assert_eq!(mid[1].bytes[0], timecode::CONTINUE);
    }

    #[test]
    fn clock_modes_on_cycle_jump() {
        let mut p = proj();
        for (mode, first) in [(ClockMode::SongSppCycle, Some(0xF2u8)), (ClockMode::SongSppStart, None)] {
            p.sync.clock_mode = mode;
            let mut g = SyncGen::default();
            run(&mut g, &p, true, 0.0, 4800);
            let jump = run(&mut g, &p, true, 0.0, 480);
            let non_clock: Vec<u8> = jump.iter().map(|e| e.bytes[0]).filter(|b| *b != timecode::CLOCK).collect();
            assert_eq!(non_clock.first().copied(), first, "{mode:?}");
        }
    }

    #[test]
    fn clock_delay_pattern_and_slave() {
        let mut p = proj();
        p.sync.dests[0].delay_ms = 10.0;
        let mut g = SyncGen::default();
        let out = run(&mut g, &p, true, 0.0, 4800);
        assert!((out[0].delay - 0.010).abs() < 1e-4);
        // Pattern di 1 misura (4/4): lo Start arriva sulla misura successiva.
        p.sync.dests[0].delay_ms = 0.0;
        p.sync.clock_mode = ClockMode::Pattern;
        let mut g = SyncGen::default();
        let a = run(&mut g, &p, true, 960.0, 96000);
        let st = a.iter().find(|e| e.bytes[0] == timecode::START).unwrap();
        // Da 960 a 3840: 2880 tick = 1,5 s.
        assert!((st.delay - 1.5).abs() < 1e-3, "{}", st.delay);
        // Lunghezza del pattern di 2 misure: Start a 7680.
        p.sync.pattern_bars = 2;
        let mut g = SyncGen::default();
        let a = run(&mut g, &p, true, 960.0, 48000 * 4);
        let st = a.iter().find(|e| e.bytes[0] == timecode::START).unwrap();
        assert!((st.delay - 3.5).abs() < 1e-3, "{}", st.delay);
        // Ricevendo il clock non lo si ritrasmette.
        let mut g = SyncGen::default();
        let mut out = Vec::new();
        let es = EngineSync { clock_slave: true, ..Default::default() };
        g.process(&p, &["A".into()], 48000.0, true, 0.0, &[(0, 4800, 0.0, 0.04)], 0.0, &es, &mut out);
        assert!(out.is_empty());
        // Clock senza destinazione: niente.
        p.sync.dests[0].port.clear();
        let mut g = SyncGen::default();
        assert!(run(&mut g, &p, true, 0.0, 4800).is_empty());
    }

    #[test]
    fn mtc_quarter_frames() {
        let mut p = proj();
        p.sync.dests[0] = SyncDest { port: ALL_PORTS.into(), mtc: true, ..Default::default() };
        set_rate(&mut p, FrameRate::F25);
        let mut g = SyncGen::default();
        let out = run(&mut g, &p, true, 0.0, 48000);
        // 25 fotogrammi · 4 quarti · 2 porte.
        assert_eq!(out.len(), 200);
        let mut dec = timecode::MtcDecoder::default();
        for e in out.iter().filter(|e| e.port == 1) {
            dec.quarter(e.bytes[1], e.delay as f64);
        }
        let f = dec.frames.unwrap();
        // Ultimo quarto (pezzo 3) a 24,75 fotogrammi.
        let expect = 3600.0 * 25.0 + 24.75;
        assert!((f - expect).abs() < 1e-6, "{f}");
        let mut out = Vec::new();
        let es = EngineSync { mtc_slave: true, ..Default::default() };
        g.process(&p, &["A".into()], 48000.0, true, 0.0, &[(0, 480, 1920.0, 0.04)], 0.0, &es, &mut out);
        assert!(out.is_empty(), "niente MTC quando si riceve MTC");
        // Ritardo di trasmissione dell'MTC: si trasmette il timecode di 20 ms prima.
        let mut g = SyncGen::default();
        let mut out = Vec::new();
        let es = EngineSync { prefs: MidiSyncPrefs { mtc_delay_ms: 20.0, ..Default::default() }, ..Default::default() };
        g.process(&p, &["A".into()], 48000.0, true, 0.0, &[(0, 48000, 0.0, 0.04)], 0.0, &es, &mut out);
        // 20 ms = mezzo fotogramma: all'istante 0 si manda il quarto di 89999,5 fotogrammi (pezzo 6).
        assert_eq!(out[0].bytes[1] >> 4, 6);
        assert_eq!(out[0].delay, 0.0);
        // Full Frame e Locate MMC.
        let ff = full_frame_at(&p, 4.0 * PPQ as f64);
        assert_eq!(timecode::parse_full_frame(&ff), Some((Timecode::new(1, 0, 2, 0), 1)));
        assert_eq!(Mmc::parse(&mmc_locate(&p, 0.0, 127), 127), Some(Mmc::Locate(Timecode::new(1, 0, 0, 0))));
    }

    /// Manda al ricevitore l'MTC di `secs` secondi a partire dal timecode `start` (s), con il
    /// trasmettitore che va a `speed` volte la velocità nominale; ogni `step` s si aggiorna.
    fn feed_mtc(f: &mut SyncFollower, p: &Project, start: f64, secs: f64, speed: f64, t0: f64) -> f64 {
        let fps = rate(p).mtc_base().fps();
        let mut q = Vec::new();
        let f0 = start * fps;
        timecode::quarter_frames_between(f0, f0 + secs * fps, rate(p), &mut q);
        let mut last = t0;
        for (df, m) in q {
            last = t0 + df / fps / speed;
            f.input(&m, last, 127);
        }
        last
    }

    #[test]
    fn follow_mtc_lock_drift_and_stop() {
        let mut p = proj();
        set_rate(&mut p, FrameRate::F25);
        p.settings.sync_on = true;
        p.sync.mode = SyncMode::Mtc;
        let prefs = MidiSyncPrefs::default();
        let mut f = SyncFollower::default();
        let mut out = Vec::new();
        // MTC da 01:00:02:00: Sonora parte da 4 semiminime (tick 3840) circa.
        let t = feed_mtc(&mut f, &p, 3602.0, 0.2, 1.0, 0.0);
        f.update(&p, &prefs, t, 0.0, false, &mut out);
        assert_eq!(f.source, Some(SyncSource::Mtc));
        let Some(Follow::Play(tick)) = out.first().copied() else { panic!("{out:?}") };
        assert!((tick - 3840.0 - 0.2 * 1920.0).abs() < 20.0, "{tick}");
        assert!((f.speed - 1.0).abs() < 1e-3);
        // Trasmettitore più veloce dell'1%: MTC Continuo segue la velocità.
        out.clear();
        let t2 = feed_mtc(&mut f, &p, 3602.2, 0.5, 1.01, t);
        let ext_tick = tick_at_smpte(&p, 3602.2 + 0.5 - 0.25 / 25.0);
        f.update(&p, &prefs, t2, ext_tick, true, &mut out);
        assert!(out.is_empty(), "{out:?}");
        assert!((f.mtc_ratio - 1.01).abs() < 2e-3, "{}", f.mtc_ratio);
        assert!((f.speed - 1.01).abs() < 0.01, "{}", f.speed);
        // Deriva oltre la tolleranza: rilocalizza.
        f.update(&p, &prefs, t2, ext_tick + 500.0, true, &mut out);
        assert!(matches!(out.last(), Some(Follow::Locate(_))), "{out:?}");
        // MTC Trigger: velocità nominale.
        p.sync.audio_mode = AudioSyncMode::MtcTrigger;
        f.update(&p, &prefs, t2, ext_tick, true, &mut out);
        assert_eq!(f.speed, 1.0);
        // L'MTC si ferma: Stop.
        out.clear();
        f.update(&p, &prefs, t2 + 1.0, ext_tick, true, &mut out);
        assert_eq!(out, vec![Follow::Stop]);
        assert!(!f.running);
        // Sync spento: nessun aggancio.
        p.settings.sync_on = false;
        let mut g = SyncFollower::default();
        let t = feed_mtc(&mut g, &p, 3602.0, 0.2, 1.0, 10.0);
        out.clear();
        g.update(&p, &prefs, t, 0.0, false, &mut out);
        assert!(out.is_empty() && g.source.is_none());
    }

    #[test]
    fn mtc_pickup_rate_detection_and_validation() {
        let mut p = proj();
        set_rate(&mut p, FrameRate::F25);
        p.settings.sync_on = true;
        p.sync.mode = SyncMode::Mtc;
        // MTC a 30 fps con Rileva automaticamente: diventa 29,97 (non drop).
        let mut q = Vec::new();
        timecode::quarter_frames_between(108000.0, 108012.0, FrameRate::F30, &mut q);
        let mut f = SyncFollower::default();
        let mut last = 0.0;
        for (df, m) in &q {
            last = df / 30.0;
            f.input(m, last, 127);
        }
        let mut out = Vec::new();
        let prefs = MidiSyncPrefs { mtc_pickup_frames: 25, ..Default::default() };
        f.update(&p, &prefs, last, 0.0, false, &mut out);
        assert_eq!(out, vec![Follow::Rate(FrameRate::F29_97)]);
        // Ritardo di aggancio di 25 fotogrammi: non si parte prima di ~1 s.
        assert!(f.source.is_none());
        set_rate(&mut p, FrameRate::F29_97);
        // Senza rilevamento automatico la frequenza resta.
        p.sync.auto_detect_mtc = false;
        let mut g = SyncFollower::default();
        for (df, m) in &q {
            g.input(m, df / 30.0, 127);
        }
        out.clear();
        set_rate(&mut p, FrameRate::F25);
        g.update(&p, &MidiSyncPrefs::default(), last, 0.0, false, &mut out);
        assert!(!out.contains(&Follow::Rate(FrameRate::F29_97)));
        assert_eq!(g.in_rate, Some(FrameRate::F29_97));
        // Convalida ogni 8 fotogrammi: la deriva non si controlla prima.
        p.sync.validate_mtc = 8;
        p.sync.auto_detect_mtc = true;
        set_rate(&mut p, FrameRate::F25);
        let mut h = SyncFollower::default();
        let t = feed_mtc(&mut h, &p, 3600.0, 0.2, 1.0, 0.0);
        out.clear();
        h.update(&p, &MidiSyncPrefs::default(), t, 0.0, false, &mut out);
        let t2 = feed_mtc(&mut h, &p, 3600.2, 0.1, 1.0, t);
        out.clear();
        h.update(&p, &MidiSyncPrefs::default(), t2, 5000.0, true, &mut out);
        assert!(out.is_empty(), "{out:?}");
        let t3 = feed_mtc(&mut h, &p, 3600.3, 0.3, 1.0, t2);
        h.update(&p, &MidiSyncPrefs::default(), t3, 5000.0, true, &mut out);
        assert!(matches!(out.last(), Some(Follow::Locate(_))), "{out:?}");
    }

    #[test]
    fn follow_midi_clock() {
        let mut p = proj();
        p.settings.sync_on = true;
        p.sync.mode = SyncMode::Manual;
        let prefs = MidiSyncPrefs::default();
        let mut f = SyncFollower::default();
        let mut out = Vec::new();
        // SPP a 16 sedicesimi da fermo: localizza a 3840.
        f.input(&timecode::spp(16), 0.0, 127);
        f.update(&p, &prefs, 0.0, 0.0, false, &mut out);
        assert_eq!(out, vec![Follow::Locate(3840.0)]);
        // Continue + clock a 150 BPM (il progetto è a 120): velocità 1,25.
        out.clear();
        f.input(&[timecode::CONTINUE], 0.0, 127);
        f.update(&p, &prefs, 0.0, 3840.0, false, &mut out);
        assert_eq!(out, vec![Follow::Play(3840.0)]);
        out.clear();
        let iv = 60.0 / 150.0 / 24.0;
        for i in 0..48 {
            f.input(&[timecode::CLOCK], i as f64 * iv, 127);
        }
        let t = 47.0 * iv;
        f.update(&p, &prefs, t + 0.1, 3840.0 + 47.0 * 40.0, true, &mut out);
        assert!(out.is_empty(), "{out:?}");
        assert!((f.speed - 1.25).abs() < 0.03, "{}", f.speed);
        assert!(f.engine_state(&prefs).clock_slave);
        // Lontani di una semiminima: rilocalizza.
        f.update(&p, &prefs, t, 3840.0 + 47.0 * 40.0 + 960.0, true, &mut out);
        assert!(matches!(out.last(), Some(Follow::Locate(_))));
        // Stop.
        out.clear();
        f.input(&[timecode::STOP], t + 0.01, 127);
        f.update(&p, &prefs, t + 0.01, 0.0, true, &mut out);
        assert_eq!(out, vec![Follow::Stop]);
        assert_eq!(f.engine_state(&prefs).speed, 1.0);
        // Start: da capo.
        out.clear();
        f.input(&[timecode::START], t + 0.02, 127);
        f.update(&p, &prefs, t + 0.02, 0.0, false, &mut out);
        assert_eq!(out, vec![Follow::Play(0.0)]);
        // Modo MTC: il clock è ignorato.
        p.sync.mode = SyncMode::Mtc;
        f.update(&p, &prefs, t + 0.03, 0.0, true, &mut out);
        assert!(f.source.is_none());
    }

    #[test]
    fn auto_enable_and_mmc_listen() {
        let mut p = proj();
        set_rate(&mut p, FrameRate::F25);
        p.sync.auto_enable = true;
        let prefs = MidiSyncPrefs::default();
        let mut f = SyncFollower::default();
        let mut out = Vec::new();
        // Senza Sync attivo, la prima sorgente che arriva (MTC) aggancia.
        let t = feed_mtc(&mut f, &p, 3600.0, 0.2, 1.0, 0.0);
        f.update(&p, &prefs, t, 0.0, false, &mut out);
        assert_eq!(f.source, Some(SyncSource::Mtc));
        // Il clock che arriva dopo non cambia sorgente.
        f.input(&[timecode::START], t, 127);
        f.update(&p, &prefs, t, 0.0, true, &mut out);
        assert_eq!(f.source, Some(SyncSource::Mtc));
        // L'MTC tace: Stop e si rilascia.
        f.update(&p, &prefs, t + 2.0, 0.0, true, &mut out);
        f.update(&p, &prefs, t + 2.0, 0.0, false, &mut out);
        assert!(f.source.is_none());
        // Ascolta MMC: Play, Stop, Locate e Full Frame.
        p.sync.auto_enable = false;
        p.sync.listen_mmc = true;
        let mut g = SyncFollower::default();
        out.clear();
        g.input(&Mmc::Play.bytes(127, FrameRate::F25), 0.0, 127);
        g.update(&p, &prefs, 0.0, 100.0, false, &mut out);
        assert_eq!(out, vec![Follow::Play(100.0)]);
        out.clear();
        g.input(&Mmc::Stop.bytes(127, FrameRate::F25), 0.0, 127);
        g.input(&Mmc::Locate(Timecode::new(1, 0, 2, 0)).bytes(127, FrameRate::F25), 0.0, 127);
        g.update(&p, &prefs, 0.0, 100.0, true, &mut out);
        assert_eq!(out, vec![Follow::Stop, Follow::Locate(3840.0)]);
        out.clear();
        g.input(&timecode::full_frame(&Timecode::new(1, 0, 1, 0), FrameRate::F25), 0.0, 127);
        g.update(&p, &prefs, 0.0, 0.0, false, &mut out);
        assert_eq!(out, vec![Follow::Locate(1920.0)]);
        // ID d'ingresso diverso: ignorato.
        out.clear();
        g.input(&Mmc::Play.bytes(5, FrameRate::F25), 0.0, 3);
        g.update(&p, &prefs, 0.0, 0.0, false, &mut out);
        assert!(out.is_empty());
        // Senza «Ascolta MMC» niente.
        p.sync.listen_mmc = false;
        g.input(&Mmc::Play.bytes(127, FrameRate::F25), 0.0, 127);
        g.update(&p, &prefs, 0.0, 0.0, false, &mut out);
        assert!(out.is_empty());
    }
}
