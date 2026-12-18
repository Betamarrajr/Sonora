//! Effetti MIDI (slot MIDI FX): elaborano gli eventi di una traccia prima dello strumento.
//!
//! Sono implementati i dieci plug-in MIDI del manuale: Arpeggiator, Chord Trigger,
//! Modifier, Modulator, Note Repeater, Randomizer, Scripter, Transposer,
//! Velocity Processor e il segnaposto «Record MIDI to Track».

use crate::mix::{
    ArpMode, ArpeggiatorParams, ChordTriggerParams, CrescMode, CtMode, EnvTrigger, LatchMode, MidiFx, ModEvent, ModOut,
    ModWave, ModifierParams, ModulatorParams, NoteRepeaterParams, RandEvent, RandomizerParams, ScripterParams,
    TransposerParams, VelocityProcessorParams, VpMode,
};
use crate::plugin::{MidiMsg, RELEASE_VELOCITY};
use crate::scripter::{ScripterState, TimingInfo};
use std::sync::Mutex;

/// Accordo appreso dal Chord Trigger: l'app lo legge e lo applica ai parametri.
#[derive(Clone, Debug, PartialEq)]
pub struct LearntChord {
    /// Modalità Multiplo: l'accordo è assegnato a un tasto specifico.
    pub multi: bool,
    /// Tasto di trigger (prima nota premuta).
    pub key: u8,
    /// Intervalli dell'accordo rispetto al tasto di trigger.
    pub intervals: Vec<i8>,
}

static LEARNT: Mutex<Vec<LearntChord>> = Mutex::new(Vec::new());

fn push_learnt(multi: bool, key: u8, intervals: Vec<i8>) {
    if let Ok(mut g) = LEARNT.lock() {
        g.push(LearntChord { multi, key, intervals });
    }
}

/// Preleva gli accordi appresi dal Chord Trigger (li rimuove dalla coda).
pub fn take_learnt_chords() -> Vec<LearntChord> {
    match LEARNT.lock() {
        Ok(mut g) => std::mem::take(&mut *g),
        Err(_) => Vec::new(),
    }
}

/// Tempo del blocco per gli effetti MIDI.
pub struct FxClock<'a> {
    /// Campioni del blocco.
    pub n: usize,
    /// Segmenti suonati: (primo campione, campioni, tick iniziale). Vuoto a trasporto fermo.
    pub segments: &'a [(usize, usize, f64)],
    /// Tick per campione.
    pub tps: f64,
    /// Frequenza di campionamento.
    pub sr: f32,
}

impl FxClock<'_> {
    /// Tempo in BPM ricavato dai tick per campione.
    fn bpm(&self) -> f64 {
        (self.tps * 60.0 / crate::model::PPQ as f64).max(1.0)
    }
    /// Campioni corrispondenti a una durata in tick.
    fn frames_of_ticks(&self, ticks: u64) -> f64 {
        if self.tps <= 0.0 {
            0.0
        } else {
            ticks as f64 / self.tps
        }
    }
    /// Tick assoluto del trasporto al campione `frame` del blocco.
    fn tick_at(&self, frame: usize) -> f64 {
        match self.segments.first() {
            Some((s0, _, t0)) => t0 + (frame as f64 - *s0 as f64) * self.tps,
            None => 0.0,
        }
    }
    fn playing(&self) -> bool {
        !self.segments.is_empty()
    }
    fn timing(&self) -> TimingInfo {
        let (start, end) = match self.segments.first() {
            Some((_, _, t0)) => (*t0, self.segments.last().map(|s| s.2 + s.1 as f64 * self.tps).unwrap_or(*t0)),
            None => (0.0, 0.0),
        };
        TimingInfo {
            playing: self.playing(),
            block_start_beat: start / crate::model::PPQ as f64,
            block_end_beat: end / crate::model::PPQ as f64,
            block_length: (end - start) / crate::model::PPQ as f64,
            tempo: self.bpm(),
            meter_num: 4,
            meter_den: 4,
            tps: self.tps,
        }
    }
}

/// Stato di uno slot MIDI FX.
struct Slot {
    /// Tipo di effetto dello stato (per azzerarlo quando cambia).
    kind: u8,
    /// Note tenute (altezza, velocity) nell'ordine in cui sono state suonate.
    held: Vec<(u8, u8)>,
    /// Tasti fisicamente premuti (per il latch e il modo «Trasponi a gate»).
    keys_down: i32,
    /// Latch: tutte le note rilasciate, la prossima pressione riparte da zero.
    released: bool,
    /// Eventi programmati: (campioni mancanti dal prossimo blocco, messaggio).
    pending: Vec<(f64, MidiMsg)>,
    /// Mappa nota in uscita → nota in ingresso (per le note-off).
    map: Vec<(u8, u8)>,
    /// Note in uscita attualmente suonanti.
    sounding: Vec<u8>,
    /// Il trasporto era in esecuzione nel blocco precedente.
    playing: bool,
    rng: u32,
    /// Ultimo seme del Randomizer applicato al generatore.
    rand_seed: u32,
    // ── Arpeggiator ──
    seq: Vec<(u8, u8)>,
    idx: usize,
    t: f64,
    cycle: u32,
    /// Posizione nella griglia a 16 passi dell'arpeggiatore.
    step_i: u32,
    /// Ultimi valori visti dei contatori Clear / Delete Last.
    arp_clear_seen: u32,
    arp_del_seen: u32,
    /// Valori (0–127) ricevuti dai quattro controller assegnati; -1 = mai ricevuto.
    arp_ctl: [i16; 4],
    /// Latch Transpose: un solo tasto premuto sta trasponendo l'arpeggio.
    arp_single: bool,
    /// Tasto (altezza, velocity) che sta trasponendo.
    arp_key: (u8, u8),
    // ── Modulator ──
    lfo_phase: f32,
    held_count: i32,
    env_stage: u8,
    env_pos: f64,
    last_out: i16,
    /// Valore normalizzato dell'inviluppo (per Env→LFO).
    env_level: f32,
    /// Ultimo valore casuale grezzo dell'onda LFO casuale (per la somiglianza).
    lfo_noise: f32,
    // ── Scripter ──
    scripter: Option<ScripterState>,
}

impl Default for Slot {
    fn default() -> Self {
        Slot {
            kind: u8::MAX,
            held: Vec::new(),
            keys_down: 0,
            released: false,
            pending: Vec::new(),
            map: Vec::new(),
            sounding: Vec::new(),
            playing: false,
            rng: 0x9e37_79b9,
            rand_seed: 0,
            seq: Vec::new(),
            idx: 0,
            t: 0.0,
            cycle: 0,
            step_i: 0,
            arp_clear_seen: 0,
            arp_del_seen: 0,
            arp_ctl: [-1; 4],
            arp_single: false,
            arp_key: (0, 0),
            lfo_phase: 0.0,
            held_count: 0,
            env_stage: 0,
            env_pos: 0.0,
            last_out: -1,
            env_level: 0.0,
            lfo_noise: 0.0,
            scripter: None,
        }
    }
}

impl Slot {
    fn rand(&mut self) -> u32 {
        next_rand(&mut self.rng)
    }
    fn rand01(&mut self) -> f32 {
        (self.rand() >> 8) as f32 / (1 << 24) as f32
    }
    /// Ricorda che la nota `out` deriva dalla nota `src`.
    fn map_push(&mut self, out: u8, src: u8) {
        self.sounding.retain(|p| *p != out);
        self.sounding.push(out);
        self.map.push((out, src));
    }
    /// Rilascia tutte le note in uscita.
    fn all_off(&mut self, out: &mut Vec<(usize, MidiMsg)>) {
        for p in self.sounding.drain(..) {
            out.push((0, MidiMsg::NoteOff { pitch: p, velocity: RELEASE_VELOCITY }));
        }
        self.map.clear();
    }
}

/// Programma un evento a `frame` campioni dall'inizio del blocco.
fn emit(slot: &mut Slot, out: &mut Vec<(usize, MidiMsg)>, n: f64, frame: f64, msg: MidiMsg) {
    if frame < 0.0 {
        out.push((0, msg));
    } else if frame < n {
        out.push((frame as usize, msg));
    } else {
        slot.pending.push((frame - n, msg));
    }
}

fn kind_tag(f: &MidiFx) -> u8 {
    match f {
        MidiFx::Arpeggiator(_) => 0,
        MidiFx::ChordTrigger(_) => 1,
        MidiFx::Modifier(_) => 2,
        MidiFx::Modulator(_) => 3,
        MidiFx::NoteRepeater(_) => 4,
        MidiFx::Randomizer(_) => 5,
        MidiFx::Scripter(_) => 6,
        MidiFx::Transposer(_) => 7,
        MidiFx::VelocityProcessor(_) => 8,
        MidiFx::RecordMidi => 9,
    }
}

/// Stato degli effetti MIDI di una traccia.
#[derive(Default)]
pub struct MidiFxState {
    slots: Vec<Slot>,
}

impl MidiFxState {
    /// Elabora sul posto gli eventi del blocco (ordinati per campione).
    pub fn process(&mut self, fx: &[MidiFx], events: &mut Vec<(usize, MidiMsg)>, clock: &FxClock) {
        if self.slots.len() != fx.len() {
            self.slots.resize_with(fx.len(), Slot::default);
        }
        let n = clock.n as f64;
        let playing = clock.playing();
        for (k, f) in fx.iter().enumerate() {
            let slot = &mut self.slots[k];
            let tag = kind_tag(f);
            if slot.kind != tag {
                *slot = Slot::default();
                slot.kind = tag;
            }
            if !playing {
                // Trasporto fermo: alla transizione rilascia le note e azzera lo stato.
                if slot.playing {
                    slot.all_off(events);
                    slot.pending.clear();
                    slot.held.clear();
                    slot.keys_down = 0;
                    slot.released = false;
                    slot.seq.clear();
                    slot.idx = 0;
                    slot.step_i = 0;
                    slot.env_stage = 0;
                    slot.env_pos = 0.0;
                    slot.env_level = 0.0;
                    slot.lfo_phase = 0.0;
                    slot.last_out = -1;
                    slot.rand_seed = 0;
                    slot.playing = false;
                    if let Some(st) = &mut slot.scripter {
                        st.reset_script();
                    }
                }
                continue;
            }
            slot.playing = true;
            let mut out: Vec<(usize, MidiMsg)> = Vec::new();
            // Eventi programmati in precedenza che cadono in questo blocco.
            let mut i = 0;
            while i < slot.pending.len() {
                if slot.pending[i].0 < n {
                    let (t, m) = slot.pending.swap_remove(i);
                    out.push((t.max(0.0) as usize, m));
                } else {
                    slot.pending[i].0 -= n;
                    i += 1;
                }
            }
            let src: Vec<(usize, MidiMsg)> = std::mem::take(events);
            match f {
                MidiFx::Arpeggiator(p) => arp(slot, p, &src, &mut out, clock, n),
                MidiFx::ChordTrigger(p) => chord_trigger(slot, p, &src, &mut out),
                MidiFx::Modifier(p) => modifier(slot, p, &src, &mut out, clock),
                MidiFx::Modulator(p) => modulator(slot, p, &src, &mut out, clock, n),
                MidiFx::NoteRepeater(p) => note_repeater(slot, p, &src, &mut out, clock),
                MidiFx::Randomizer(p) => randomizer(slot, p, &src, &mut out),
                MidiFx::Scripter(p) => scripter(slot, p, &src, &mut out, clock, n),
                MidiFx::Transposer(p) => transposer(slot, p, &src, &mut out),
                MidiFx::VelocityProcessor(p) => velocity_processor(p, &src, &mut out),
                MidiFx::RecordMidi => {
                    for (fr, m) in &src {
                        out.push((*fr, m.clone()));
                    }
                }
            }
            out.sort_by_key(|(fr, _)| *fr);
            *events = out;
        }
    }
}

// ───────────────────────────── Arpeggiator ─────────────────────────────

/// Avanza un generatore xorshift.
fn next_rand(state: &mut u32) -> u32 {
    let mut x = if *state == 0 { 0x9e37_79b9 } else { *state };
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    x
}

/// Costruisce la sequenza di note (altezza, velocity) secondo modalità e variazioni.
fn arp_sequence(p: &ArpeggiatorParams, held: &[(u8, u8)], variation: u8, rng: &mut u32) -> Vec<(u8, u8)> {
    if held.is_empty() {
        return Vec::new();
    }
    let mut notes = held.to_vec();
    let dir = if variation == 2 {
        // Variazione 2: direzione invertita.
        match p.direction {
            ArpMode::Up => ArpMode::Down,
            ArpMode::Down => ArpMode::Up,
            other => other,
        }
    } else {
        p.direction
    };
    if !p.direction_lock && dir != ArpMode::AsPlayed && dir != ArpMode::Random {
        notes.sort_by_key(|(p, _)| *p);
    }
    match dir {
        ArpMode::Down => notes.reverse(),
        ArpMode::UpDown if notes.len() > 2 => {
            let mut v = notes.clone();
            let back: Vec<(u8, u8)> = notes[1..notes.len() - 1].iter().rev().copied().collect();
            v.extend(back);
            notes = v;
        }
        ArpMode::OutsideIn => {
            let mut v = Vec::with_capacity(notes.len());
            let (mut a, mut b) = (0usize, notes.len());
            while a < b {
                v.push(notes[a]);
                a += 1;
                if a < b {
                    b -= 1;
                    v.push(notes[b]);
                }
            }
            notes = v;
        }
        ArpMode::Random => {
            for i in (1..notes.len()).rev() {
                let j = (next_rand(rng) as usize) % (i + 1);
                notes.swap(i, j);
            }
        }
        _ => {}
    }
    // Ottave / inversioni.
    let mut v: Vec<(u8, u8)> = Vec::new();
    match p.octave_mode {
        crate::mix::ArpOctaveMode::Range => {
            for o in 0..p.octaves.clamp(1, 4) as i16 {
                for (pitch, vel) in &notes {
                    let q = *pitch as i16 + 12 * o;
                    if (0..=127).contains(&q) {
                        v.push((q as u8, *vel));
                    }
                }
            }
        }
        crate::mix::ArpOctaveMode::Inversions => {
            let inv = p.inversions.clamp(1, 4) as usize;
            for i in 0..inv {
                for (k, (pitch, vel)) in notes.iter().enumerate() {
                    let q = *pitch as i16 + if k < i { 12 } else { 0 };
                    if (0..=127).contains(&q) {
                        v.push((q as u8, *vel));
                    }
                }
            }
        }
    }
    match variation {
        3 => {
            // Variazione 3: intercala grave/acuto.
            let mut o = Vec::with_capacity(v.len());
            let (mut a, mut b) = (0usize, v.len());
            while a < b {
                o.push(v[a]);
                a += 1;
                if a < b {
                    b -= 1;
                    o.push(v[b]);
                }
            }
            v = o;
        }
        4 => {
            // Variazione 4: ordine casuale.
            for i in (1..v.len()).rev() {
                let j = (next_rand(rng) as usize) % (i + 1);
                v.swap(i, j);
            }
        }
        _ => {}
    }
    v
}

const ZONE_ARP: u8 = 0;
const ZONE_REMOTE: u8 = 1;
const ZONE_THROUGH: u8 = 2;

/// Zona della tastiera a cui appartiene una nota (arpeggio, remota o passante).
fn arp_zone(p: &ArpeggiatorParams, pitch: u8) -> u8 {
    if p.key_split {
        if pitch >= p.remote_lo && pitch <= p.remote_hi {
            ZONE_REMOTE
        } else if pitch >= p.arp_lo && pitch <= p.arp_hi {
            ZONE_ARP
        } else {
            ZONE_THROUGH
        }
    } else if p.split_on {
        if pitch >= p.split_note {
            ZONE_REMOTE
        } else {
            ZONE_ARP
        }
    } else {
        ZONE_ARP
    }
}

/// Campione (assoluto nel blocco) in cui avviare l'arpeggio, agganciato allo snap.
fn snap_start(p: &ArpeggiatorParams, clock: &FxClock, frame: usize) -> f64 {
    let snap = p.input_snap.ticks(p.rate);
    if snap == 0 || clock.tps <= 0.0 {
        return frame as f64;
    }
    let tick = clock.tick_at(frame);
    let rem = tick.rem_euclid(snap as f64);
    let add = if rem < 1e-6 { 0.0 } else { (snap as f64 - rem) / clock.tps };
    frame as f64 + add
}

#[allow(clippy::too_many_arguments)]
/// Applica ai parametri i valori ricevuti dai controller MIDI assegnati (scheda CONTROLLER).
fn arp_apply_ctl(p: &mut ArpeggiatorParams, vals: &[i16; 4]) {
    use crate::mix::ArpDest;
    for (c, &v) in p.ctl.clone().iter().zip(vals.iter()) {
        if c.cc.is_none() || v < 0 {
            continue;
        }
        let x = v as f32 / 127.0;
        match c.dest {
            ArpDest::None => {}
            ArpDest::Latch => p.latch = v >= 64,
            ArpDest::NoteLength => p.note_length = 1.0 + x * 149.0,
            ArpDest::NoteLengthRandom => p.random_len = x * 100.0,
            ArpDest::VelocityRange => p.velocity = x * 100.0,
            ArpDest::VelocityBase => p.velocity_base = (v as u8).clamp(1, 127),
            ArpDest::Crescendo => {
                p.crescendo = match p.cresc_mode {
                    CrescMode::Crescendo => x * 200.0 - 100.0,
                    CrescMode::Random => x * 100.0,
                }
            }
        }
    }
}

fn arp(slot: &mut Slot, p0: &ArpeggiatorParams, src: &[(usize, MidiMsg)], out: &mut Vec<(usize, MidiMsg)>, clock: &FxClock, n: f64) {
    // Controller MIDI assegnati: il valore ricevuto pilota la destinazione.
    for (_, msg) in src {
        if let MidiMsg::Cc { cc, value } = *msg {
            for (k, c) in p0.ctl.iter().enumerate() {
                if c.cc == Some(cc) && c.dest != crate::mix::ArpDest::None {
                    slot.arp_ctl[k] = value as i16;
                }
            }
        }
    }
    let mut pp = p0.clone();
    arp_apply_ctl(&mut pp, &slot.arp_ctl);
    let p = &pp;
    // Clear: svuota la memoria del latch e ferma l'arpeggio.
    if p.clear_n != slot.arp_clear_seen {
        slot.arp_clear_seen = p.clear_n;
        slot.all_off(out);
        slot.held.clear();
        slot.seq.clear();
        slot.released = false;
        slot.arp_single = false;
        slot.idx = 0;
        slot.step_i = 0;
    }
    // Delete Last: toglie l'ultima nota aggiunta all'arpeggio.
    if p.delete_last_n != slot.arp_del_seen {
        slot.arp_del_seen = p.delete_last_n;
        slot.held.pop();
        slot.seq = arp_sequence(p, &slot.held, p.variation, &mut slot.rng);
        if slot.held.is_empty() {
            slot.all_off(out);
        }
    }
    if !p.play {
        for (fr, m) in src {
            out.push((*fr, m.clone()));
        }
        return;
    }
    // Note in ingresso: aggiornano l'insieme delle note tenute.
    for &(frame, ref msg) in src {
        match *msg {
            MidiMsg::NoteOn { pitch, velocity } => {
                let zone = arp_zone(p, pitch);
                if zone == ZONE_REMOTE {
                    // Tasto di controllo remoto: azzera il latch.
                    slot.held.clear();
                    slot.seq.clear();
                    slot.released = false;
                    continue;
                }
                if zone == ZONE_THROUGH {
                    out.push((frame, msg.clone()));
                    continue;
                }
                let pitch = p.snap_to_scale(pitch);
                let keep_latch = p.latch || p.silent_capture;
                let transp = p.latch && !p.silent_capture && matches!(p.latch_mode, LatchMode::Transpose | LatchMode::GatedTranspose);
                if transp && !slot.held.is_empty() && (slot.released || slot.arp_single) {
                    if slot.keys_down == 0 {
                        // Un solo tasto: traspone l'arpeggio rispetto alla nota più bassa.
                        let low = slot.held.iter().map(|h| h.0).min().unwrap_or(pitch) as i16;
                        let d = pitch as i16 - low;
                        for h in slot.held.iter_mut() {
                            h.0 = (h.0 as i16 + d).clamp(0, 127) as u8;
                        }
                        slot.released = false;
                        slot.arp_single = true;
                        slot.arp_key = (pitch, velocity);
                        slot.keys_down += 1;
                        slot.seq = arp_sequence(p, &slot.held, p.variation, &mut slot.rng);
                        continue;
                    }
                    // Più tasti insieme: l'arpeggio latchato si azzera e ne parte uno nuovo
                    // con tutti i tasti premuti.
                    slot.held.clear();
                    if slot.arp_single {
                        slot.held.push(slot.arp_key);
                    }
                    slot.arp_single = false;
                    slot.idx = 0;
                    slot.t = snap_start(p, clock, frame);
                }
                if keep_latch && slot.released {
                    if !p.silent_capture
                        && !matches!(p.latch_mode, LatchMode::Add | LatchMode::AddTemporarily | LatchMode::Through | LatchMode::GatedTranspose)
                    {
                        slot.held.clear();
                    }
                    slot.released = false;
                }
                let was_empty = slot.held.is_empty();
                slot.held.retain(|h| h.0 != pitch);
                if was_empty {
                    slot.idx = 0;
                    slot.cycle = 0;
                    slot.t = snap_start(p, clock, frame);
                }
                slot.held.push((pitch, velocity));
                slot.keys_down += 1;
                slot.seq = arp_sequence(p, &slot.held, p.variation, &mut slot.rng);
            }
            MidiMsg::NoteOff { pitch, .. } => {
                let zone = arp_zone(p, pitch);
                if zone == ZONE_THROUGH {
                    out.push((frame, msg.clone()));
                    continue;
                }
                if zone == ZONE_REMOTE {
                    continue;
                }
                let pitch = p.snap_to_scale(pitch);
                slot.keys_down = (slot.keys_down - 1).max(0);
                if slot.arp_single {
                    // Rilascio del tasto di trasposizione: l'arpeggio latchato resta.
                    if slot.keys_down == 0 {
                        slot.arp_single = false;
                        slot.released = true;
                    }
                    continue;
                }
                let keep = (p.latch || p.silent_capture) && !matches!(p.latch_mode, LatchMode::AddTemporarily | LatchMode::Through);
                if !keep {
                    slot.held.retain(|h| h.0 != pitch);
                }
                if slot.keys_down == 0 {
                    if let LatchMode::Through = p.latch_mode {
                        slot.held.retain(|h| h.0 != pitch);
                    }
                    slot.released = true;
                }
                slot.seq = arp_sequence(p, &slot.held, p.variation, &mut slot.rng);
            }
            MidiMsg::Cc { cc: 123, .. } => {
                slot.all_off(out);
                slot.held.clear();
                slot.keys_down = 0;
                slot.released = false;
                slot.seq.clear();
                continue;
            }
            other => {
                out.push((frame, other.clone()));
                continue;
            }
        }
        // Le note suonate non passano allo strumento, tranne nel modo «Passa».
        if p.latch_mode == LatchMode::Through && !p.silent_capture {
            out.push((frame, msg.clone()));
        }
    }
    // Cattura silenziosa: accumula le note senza suonare l'arpeggio.
    if p.silent_capture {
        return;
    }
    // Il modo «Trasponi a gate» suona solo mentre un tasto è premuto.
    if p.latch && p.latch_mode == LatchMode::GatedTranspose && slot.keys_down == 0 {
        slot.all_off(out);
        return;
    }
    if slot.held.is_empty() || slot.seq.is_empty() {
        return;
    }
    // Generazione dei passi.
    let step_ticks = p.rate.ticks();
    let grid = p.steps;
    let grid_on = p.grid_on;
    let step_frames = clock.frames_of_ticks(step_ticks).max(1.0);
    let grid_len = (p.grid_len.clamp(1, 16)) as u32;
    let mut guard = 0;
    while slot.t < n && guard < 4096 {
        guard += 1;
        let g = if grid_on { grid[(slot.step_i % grid_len) as usize] } else { crate::mix::ArpStep::default() };
        let t = slot.t;
        let rest = grid_on && (g.rest || !g.on);
        let chord = grid_on && g.chord;
        let gvel = if grid_on { g.velocity as f32 / 100.0 } else { 1.0 };
        // Note Length è una scala globale: in griglia mantiene le differenze fra i passi.
        let nl = (p.note_length.clamp(1.0, 150.0) / 100.0).max(0.01);
        let mut glen = if grid_on { (g.length as f32 / 100.0 * nl).max(0.02) } else { nl.max(0.02) };
        if p.random_len > 0.001 {
            glen *= (1.0 + (slot.rand01() * 2.0 - 1.0) * (p.random_len / 100.0)).clamp(0.02, 4.0);
        }
        let tie = grid_on && g.tie;
        if !rest {
            // Lunghezza del ciclo: «Come griglia»/«Come suonate» usano tutte le note, il resto ne limita il numero.
            let len = match p.cycle {
                crate::mix::ArpCycle::Notes(k) => (k.max(1) as usize).min(slot.seq.len()),
                _ => slot.seq.len(),
            }
            .max(1);
            let idx = slot.idx % len;
            let pitches: Vec<(u8, u8)> = if chord { slot.seq.clone() } else { vec![slot.seq[idx.min(slot.seq.len() - 1)]] };
            let frac = idx as f32 / len as f32;
            let modv = match p.cresc_mode {
                CrescMode::Crescendo => 1.0 + (p.crescendo / 100.0) * frac,
                CrescMode::Random => 1.0 + (slot.rand01() * 2.0 - 1.0) * (p.crescendo / 100.0),
            };
            let base = p.velocity_base.clamp(1, 127) as f32;
            // Swing: sposta le note dispari verso il battere successivo.
            let swing = if idx % 2 == 1 { step_frames * (p.swing as f64 / 100.0) * 0.5 } else { 0.0 };
            let ts = t + swing;
            for (pitch, ivel) in pitches {
                // Velocity: a 100 % valgono le velocity suonate, a 0 % tutte le note escono
                // alla velocity di base.
                let range = (p.velocity / 100.0).clamp(0.0, 1.0);
                let v0 = base + (ivel as f32 - base) * range;
                let vel = (v0 * gvel * modv).clamp(1.0, 127.0);
                let gate = (step_frames * glen as f64).max(1.0);
                emit(slot, out, n, ts, MidiMsg::NoteOn { pitch, velocity: vel.round() as u8 });
                if !tie {
                    emit(slot, out, n, ts + gate, MidiMsg::NoteOff { pitch, velocity: RELEASE_VELOCITY });
                }
            }
            slot.idx = (slot.idx + 1) % len;
            if !grid_on && slot.idx == 0 {
                slot.cycle = slot.cycle.wrapping_add(1);
                slot.seq = arp_sequence(p, &slot.held, p.variation, &mut slot.rng);
            }
        }
        slot.t += step_frames;
        if grid_on {
            slot.step_i = slot.step_i.wrapping_add(1);
            if slot.step_i % grid_len == 0 {
                slot.step_i = 0;
                slot.cycle = slot.cycle.wrapping_add(1);
                slot.seq = arp_sequence(p, &slot.held, p.variation, &mut slot.rng);
            }
        }
    }
    slot.t -= n;
    if slot.t < 0.0 {
        slot.t = 0.0;
    }
}

// ───────────────────────────── Chord Trigger ─────────────────────────────

fn chord_trigger(slot: &mut Slot, p: &ChordTriggerParams, src: &[(usize, MidiMsg)], out: &mut Vec<(usize, MidiMsg)>) {
    for &(frame, ref msg) in src {
        // Apprendimento: le note premute formano l'accordo finché non vengono rilasciate.
        if p.learn {
            match *msg {
                MidiMsg::NoteOn { pitch, velocity } => {
                    if !slot.held.iter().any(|(q, _)| *q == pitch) {
                        slot.held.push((pitch, velocity));
                    }
                    slot.keys_down += 1;
                }
                MidiMsg::NoteOff { .. } => {
                    slot.keys_down = (slot.keys_down - 1).max(0);
                    if slot.keys_down == 0 {
                        if slot.held.len() >= 2 {
                            let base = slot.held[0].0;
                            let iv: Vec<i8> = slot.held.iter().map(|(q, _)| *q as i8 - base as i8).collect();
                            push_learnt(matches!(p.mode, CtMode::Multi), base, iv);
                        }
                        slot.held.clear();
                    }
                }
                other => out.push((frame, other.clone())),
            }
            continue;
        }
        match *msg {
            MidiMsg::NoteOn { pitch, velocity } => {
                if !(p.range_lo..=p.range_hi).contains(&pitch) {
                    out.push((frame, msg.clone()));
                    continue;
                }
                let Some(chord) = p.chord_at(pitch) else {
                    // Tasto senza accordo: zona morta.
                    continue;
                };
                for iv in chord {
                    let q = pitch as i16 + iv as i16 + p.transpose as i16;
                    if (0..=127).contains(&q) {
                        let q = q as u8;
                        out.push((frame, MidiMsg::NoteOn { pitch: q, velocity }));
                        slot.map_push(q, pitch);
                    }
                }
            }
            MidiMsg::NoteOff { pitch, .. } => {
                let src_pitch = pitch;
                let mut released = Vec::new();
                for i in (0..slot.map.len()).rev() {
                    if slot.map[i].1 == src_pitch {
                        released.push(slot.map.remove(i).0);
                    }
                }
                for q in released {
                    slot.sounding.retain(|x| *x != q);
                    out.push((frame, MidiMsg::NoteOff { pitch: q, velocity: RELEASE_VELOCITY }));
                }
            }
            other => out.push((frame, other.clone())),
        }
    }
}

// ───────────────────────────── Modifier ─────────────────────────────

fn modifier(slot: &mut Slot, p: &ModifierParams, src: &[(usize, MidiMsg)], out: &mut Vec<(usize, MidiMsg)>, clock: &FxClock) {
    for &(frame, ref msg) in src {
        let matches = p.input != ModEvent::Off && p.input.value_of(msg).is_some() && p.input.matches_num(msg, p.input_num);
        if !matches {
            out.push((frame, msg.clone()));
            continue;
        }
        let Some(v0) = p.input.value_of(msg) else {
            out.push((frame, msg.clone()));
            continue;
        };
        if p.input_thru {
            out.push((frame, msg.clone()));
        }
        if p.output == ModEvent::Off {
            // Filtro: l'evento non passa.
            continue;
        }
        let scaled = (v0 as f32 * p.scale / 100.0 + p.add as f32).round().clamp(0.0, 127.0) as u8;
        let c = |x: f32| x.round().clamp(0.0, 127.0) as u8;
        match p.output {
            ModEvent::Note => {
                if matches!(msg, MidiMsg::NoteOn { .. }) {
                    emit(slot, out, clock.n as f64, frame as f64, MidiMsg::NoteOn { pitch: c(scaled as f32), velocity: 100 });
                    slot.map_push(scaled, scaled);
                    let off = frame as f64 + clock.n as f64 * 0.05;
                    emit(slot, out, clock.n as f64, off, MidiMsg::NoteOff { pitch: scaled, velocity: RELEASE_VELOCITY });
                } else if matches!(msg, MidiMsg::NoteOff { .. }) {
                    // già programmata la nota-off alla pressione
                }
            }
            ModEvent::Cc => out.push((frame, MidiMsg::Cc { cc: p.output_num, value: scaled })),
            ModEvent::Aftertouch => out.push((frame, MidiMsg::Aftertouch(scaled))),
            ModEvent::PolyAftertouch => out.push((frame, MidiMsg::PolyAftertouch { pitch: p.output_num, value: scaled })),
            ModEvent::PitchBend => out.push((frame, MidiMsg::PitchBend(((scaled as u32) * 129).min(16383) as u16))),
            ModEvent::Program => out.push((frame, MidiMsg::Program(scaled))),
            ModEvent::Off => {}
        }
    }
}

// ───────────────────────────── Modulator ─────────────────────────────

fn lfo_value(wave: ModWave, phase: f32, symmetry: f32, noise: f32) -> f32 {
    let sym = (symmetry / 100.0).clamp(-0.99, 0.99);
    match wave {
        ModWave::Triangle => {
            let t = phase;
            let up = if sym >= 0.0 { 0.5 + sym * 0.5 } else { 0.5 + sym * 0.5 };
            if t < up {
                t / up.max(1e-4) * 2.0 - 1.0
            } else {
                1.0 - (t - up) / (1.0 - up).max(1e-4) * 2.0
            }
        }
        ModWave::Sine => {
            let ph = phase + sym * 0.25;
            (ph * std::f32::consts::TAU).sin()
        }
        ModWave::Square => {
            let pw = 0.5 + sym * 0.5;
            if phase < pw {
                1.0
            } else {
                -1.0
            }
        }
        ModWave::Random => noise,
    }
}

fn modulator(slot: &mut Slot, p: &ModulatorParams, src: &[(usize, MidiMsg)], out: &mut Vec<(usize, MidiMsg)>, clock: &FxClock, n: f64) {
    // Ingresso: gli eventi passano, ma innescano i moduli.
    for &(frame, ref msg) in src {
        match *msg {
            MidiMsg::NoteOn { .. } => {
                slot.held_count += 1;
                if p.lfo.trigger == crate::mix::ModTrigger::Multi || (p.lfo.trigger == crate::mix::ModTrigger::Single && slot.held_count == 1) {
                    slot.lfo_phase = p.lfo.phase / 100.0;
                }
                match p.env.trigger {
                    EnvTrigger::Single => {
                        if slot.env_stage == 0 {
                            slot.env_stage = 1;
                            slot.env_pos = 0.0;
                        }
                    }
                    EnvTrigger::Multi => {
                        slot.env_stage = 1;
                        slot.env_pos = 0.0;
                    }
                    EnvTrigger::Lfo => {}
                }
            }
            MidiMsg::NoteOff { .. } => {
                slot.held_count = (slot.held_count - 1).max(0);
                if slot.held_count == 0 && p.env.on && p.env.trigger != EnvTrigger::Lfo {
                    slot.env_stage = 4;
                    slot.env_pos = 0.0;
                }
            }
            _ => {}
        }
        out.push((frame, msg.clone()));
    }
    let sr = clock.sr.max(1.0) as f64;
    let ms_frames = |ms: f32| (ms / 1000.0) as f64 * sr;
    if p.lfo.on {
        let env_amt = slot.env_level.clamp(0.0, 1.0);
        let base_hz = if p.lfo.sync { p.lfo.div.hz(clock.bpm()) } else { p.lfo.hz.max(0.01) };
        // Env → Rate: l'inviluppo modula la velocità dell'LFO.
        let hz = (base_hz * (1.0 + (p.lfo.env_to_rate / 100.0) * env_amt)).max(0.01);
        let dphase = hz / sr as f32;
        let target = match p.lfo.target {
            ModOut::Cc => MidiMsg::Cc { cc: p.lfo.cc, value: 0 },
            ModOut::Aftertouch => MidiMsg::Aftertouch(0),
            ModOut::PitchBend => MidiMsg::PitchBend(8192),
        };
        // Onda casuale: la somiglianza smorza la differenza fra valori consecutivi.
        let raw = slot.rand01() * 2.0 - 1.0;
        let sim = (p.lfo.similarity / 100.0).clamp(0.0, 1.0);
        slot.lfo_noise = slot.lfo_noise * sim + raw * (1.0 - sim);
        let v = lfo_value(p.lfo.wave, slot.lfo_phase, p.lfo.symmetry, slot.lfo_noise);
        // Innesco dell'inviluppo sul picco positivo dell'LFO.
        if p.env.on && p.env.trigger == EnvTrigger::Lfo && v >= 0.99 && slot.env_stage == 0 {
            slot.env_stage = 1;
            slot.env_pos = 0.0;
        }
        // Env → Amp: l'inviluppo apre o chiude l'uscita dell'LFO.
        let amp = 1.0 + (p.lfo.env_to_amp / 100.0) * env_amt;
        let mut level = p.lfo.level * v * amp + p.lfo.offset;
        if p.lfo.step > 1 {
            let step = p.lfo.step as f32;
            level = (level / (100.0 / step)).round() * (100.0 / step);
        }
        let msg = mod_target_value(&target, level);
        let key = target_key(&msg);
        if p.lfo.smoothing <= 0.001 || key != slot.last_out {
            slot.last_out = key;
            emit(slot, out, n, 0.0, msg);
        }
        slot.lfo_phase = (slot.lfo_phase + dphase * n as f32).fract();
        if slot.lfo_phase < 0.0 {
            slot.lfo_phase += 1.0;
        }
        // Riga di uscita a ogni campione del blocco (per la continuità del grafico).
    }
    if p.env.on {
        let stage_frames = |v: f32| ms_frames(v).max(1.0);
        let delay = stage_frames(p.env.delay * 50.0);
        let attack = stage_frames(p.env.attack * 50.0);
        let hold = stage_frames(p.env.hold * 50.0);
        let release = stage_frames(p.env.release * 50.0);
        let lvl;
        match slot.env_stage {
            0 => lvl = 0.0,
            1 => {
                slot.env_pos += n;
                if slot.env_pos >= delay {
                    slot.env_stage = 2;
                    slot.env_pos = 0.0;
                }
                lvl = 0.0;
            }
            2 => {
                slot.env_pos += n;
                lvl = (slot.env_pos / attack).clamp(0.0, 1.0) as f32;
                if slot.env_pos >= attack {
                    slot.env_stage = 3;
                    slot.env_pos = 0.0;
                }
            }
            3 => {
                slot.env_pos += n;
                lvl = 1.0;
                if slot.env_pos >= hold {
                    if p.env.trigger == EnvTrigger::Lfo || slot.held_count == 0 {
                        slot.env_stage = 4;
                        slot.env_pos = 0.0;
                    }
                }
            }
            _ => {
                slot.env_pos += n;
                lvl = (1.0 - (slot.env_pos / release).clamp(0.0, 1.0)) as f32;
                if slot.env_pos >= release {
                    slot.env_stage = 0;
                    slot.env_pos = 0.0;
                }
            }
        }
        let target = match p.env.target {
            ModOut::Cc => MidiMsg::Cc { cc: p.env.cc, value: 0 },
            ModOut::Aftertouch => MidiMsg::Aftertouch(0),
            ModOut::PitchBend => MidiMsg::PitchBend(8192),
        };
        slot.env_level = lvl;
        let mut level = p.env.level * lvl + p.env.offset;
        if p.env.step > 1 {
            let step = p.env.step as f32;
            level = (level / (100.0 / step)).round() * (100.0 / step);
        }
        emit(slot, out, n, 0.0, mod_target_value(&target, level));
    } else {
        slot.env_level = 0.0;
    }
}

/// Applica un livello (percento, 0 = centro per il pitch bend) a un messaggio.
fn mod_target_value(template: &MidiMsg, level: f32) -> MidiMsg {
    match template {
        MidiMsg::Cc { cc, .. } => MidiMsg::Cc { cc: *cc, value: (level / 100.0 * 127.0).round().clamp(0.0, 127.0) as u8 },
        MidiMsg::Aftertouch(_) => MidiMsg::Aftertouch((level / 100.0 * 127.0).round().clamp(0.0, 127.0) as u8),
        MidiMsg::PitchBend(_) => MidiMsg::PitchBend((8192.0 + level / 100.0 * 8191.0).round().clamp(0.0, 16383.0) as u16),
        other => other.clone(),
    }
}

fn target_key(m: &MidiMsg) -> i16 {
    match m {
        MidiMsg::Cc { value, .. } => *value as i16,
        MidiMsg::Aftertouch(v) => *v as i16,
        MidiMsg::PitchBend(v) => (*v / 64) as i16,
        _ => -1,
    }
}

// ───────────────────────────── Note Repeater ─────────────────────────────

fn note_repeater(slot: &mut Slot, p: &NoteRepeaterParams, src: &[(usize, MidiMsg)], out: &mut Vec<(usize, MidiMsg)>, clock: &FxClock) {
    let delay = if p.sync { clock.frames_of_ticks(p.div.ticks()) } else { (p.delay_ms / 1000.0) as f64 * clock.sr.max(1.0) as f64 };
    let delay = delay.max(1.0);
    // Intervallo di note processate; se invertito (Min > Max) le note esterne sono processate.
    let in_range = |pitch: u8| {
        if p.range_lo <= p.range_hi {
            pitch >= p.range_lo && pitch <= p.range_hi
        } else {
            pitch < p.range_hi || pitch > p.range_lo
        }
    };
    for &(frame, ref msg) in src {
        match *msg {
            MidiMsg::NoteOn { pitch, velocity } => {
                if p.input_thru || !in_range(pitch) {
                    out.push((frame, msg.clone()));
                }
                if !in_range(pitch) {
                    continue;
                }
                // Le ripetizioni sono solo quelle ritardate: la nota originale passa con Input Thru.
                let reps = p.repeats as usize;
                let mut vel = velocity as f32 * p.vel_ramp / 100.0;
                for r in 1..=reps {
                    let t = frame as f64 + delay * r as f64;
                    let tr = pitch as i16 + p.transpose as i16 * r as i16;
                    if !(0..=127).contains(&tr) {
                        continue;
                    }
                    let q = tr as u8;
                    let v = vel.round().clamp(1.0, 127.0) as u8;
                    emit(slot, out, clock.n as f64, t, MidiMsg::NoteOn { pitch: q, velocity: v });
                    slot.map_push(q, pitch);
                    let gate = (delay * 0.5).max(1.0);
                    emit(slot, out, clock.n as f64, t + gate, MidiMsg::NoteOff { pitch: q, velocity: RELEASE_VELOCITY });
                    vel *= p.vel_ramp / 100.0;
                }
            }
            MidiMsg::NoteOff { pitch, .. } => {
                // Le note passate (Input Thru o fuori intervallo) mantengono la loro nota-off.
                if p.input_thru || !in_range(pitch) {
                    out.push((frame, msg.clone()));
                }
            }
            other => out.push((frame, other.clone())),
        }
    }
}

// ───────────────────────────── Randomizer ─────────────────────────────

fn randomizer(slot: &mut Slot, p: &RandomizerParams, src: &[(usize, MidiMsg)], out: &mut Vec<(usize, MidiMsg)>) {
    // Il seme determina la sequenza casuale (riproducibilità fra più passaggi).
    if p.seed != slot.rand_seed {
        slot.rand_seed = p.seed;
        let s = p.seed ^ 0x9e37_79b9;
        slot.rng = if s == 0 { 0x9e37_79b9 } else { s };
    }
    for &(frame, ref msg) in src {
        let val = match p.event {
            RandEvent::NotePitch => match *msg {
                MidiMsg::NoteOn { pitch, .. } | MidiMsg::NoteOff { pitch, .. } => Some(pitch as i16),
                _ => None,
            },
            RandEvent::NoteVelocity => match *msg {
                MidiMsg::NoteOn { velocity, .. } => Some(velocity as i16),
                _ => None,
            },
            RandEvent::Cc => match *msg {
                MidiMsg::Cc { value, .. } => Some(value as i16),
                _ => None,
            },
            RandEvent::Aftertouch => match *msg {
                MidiMsg::Aftertouch(v) => Some(v as i16),
                _ => None,
            },
            RandEvent::PolyAftertouch => match *msg {
                MidiMsg::PolyAftertouch { value, .. } => Some(value as i16),
                _ => None,
            },
            RandEvent::PitchBend => match *msg {
                MidiMsg::PitchBend(v) => Some((v >> 7) as i16),
                _ => None,
            },
        };
        let Some(v) = val else {
            out.push((frame, msg.clone()));
            continue;
        };
        // Altezza casuale: la nota-off deve chiudere la stessa nota prodotta dalla nota-on
        // (prima veniva casualizzata di nuovo e la nota restava appesa).
        if p.event == RandEvent::NotePitch {
            if let MidiMsg::NoteOff { pitch, velocity } = *msg {
                let q = match slot.map.iter().position(|(_, s)| *s == pitch) {
                    Some(i) => {
                        let (o, _) = slot.map.remove(i);
                        slot.sounding.retain(|x| *x != o);
                        o
                    }
                    None => pitch,
                };
                out.push((frame, MidiMsg::NoteOff { pitch: q, velocity }));
                continue;
            }
        }
        let in_range = if p.in_lo <= p.in_hi { v >= p.in_lo as i16 && v <= p.in_hi as i16 } else { v < p.in_hi as i16 || v > p.in_lo as i16 };
        if !in_range {
            out.push((frame, msg.clone()));
            continue;
        }
        // Ampiezza della casualizzazione, sbilanciata dal peso.
        let amount = p.amount.clamp(0.0, 127.0);
        let r = slot.rand01();
        let bias = (p.weight / 100.0 - 0.5) * 2.0;
        let mut delta = (r * 2.0 - 1.0) * amount;
        delta += bias * amount * 0.5;
        let nv = (v as f32 + delta + p.offset as f32).round().clamp(0.0, 127.0) as u8;
        if let (RandEvent::NotePitch, MidiMsg::NoteOn { pitch, .. }) = (p.event, msg) {
            slot.map_push(nv, *pitch);
        }
        out.push((frame, randomize_apply(msg, p.event, nv)));
    }
}

fn randomize_apply(msg: &MidiMsg, ev: RandEvent, v: u8) -> MidiMsg {
    match (ev, msg) {
        (RandEvent::NotePitch, MidiMsg::NoteOn { velocity, .. }) => MidiMsg::NoteOn { pitch: v, velocity: *velocity },
        (RandEvent::NotePitch, MidiMsg::NoteOff { .. }) => MidiMsg::NoteOff { pitch: v, velocity: RELEASE_VELOCITY },
        (RandEvent::NoteVelocity, MidiMsg::NoteOn { pitch, .. }) => MidiMsg::NoteOn { pitch: *pitch, velocity: v },
        (RandEvent::Cc, MidiMsg::Cc { cc, .. }) => MidiMsg::Cc { cc: *cc, value: v },
        (RandEvent::Aftertouch, _) => MidiMsg::Aftertouch(v),
        (RandEvent::PolyAftertouch, MidiMsg::PolyAftertouch { pitch, .. }) => MidiMsg::PolyAftertouch { pitch: *pitch, value: v },
        (RandEvent::PitchBend, _) => MidiMsg::PitchBend((v as u32 * 129).min(16383) as u16),
        _ => msg.clone(),
    }
}

// ───────────────────────────── Scripter ─────────────────────────────

fn scripter(slot: &mut Slot, p: &ScripterParams, src: &[(usize, MidiMsg)], out: &mut Vec<(usize, MidiMsg)>, clock: &FxClock, n: f64) {
    let st = slot.scripter.get_or_insert_with(ScripterState::default);
    st.ensure(&p.script, &p.values);
    st.set_env(clock.sr.max(1.0) as f64, clock.timing(), 0.0);
    let mut produced: Vec<(f64, MidiMsg)> = st.process_midi();
    for &(frame, ref m) in src {
        produced.extend(st.handle_midi(m, frame as f64));
    }
    st.notify_changes();
    for (fr, msg) in produced {
        emit(slot, out, n, fr, msg);
    }
}

// ───────────────────────────── Transposer ─────────────────────────────

fn transposer(slot: &mut Slot, p: &TransposerParams, src: &[(usize, MidiMsg)], out: &mut Vec<(usize, MidiMsg)>) {
    for &(frame, ref msg) in src {
        match *msg {
            MidiMsg::NoteOn { pitch, velocity } => {
                let q = (pitch as i16 + p.semitones as i16).clamp(0, 127) as u8;
                let q = p.correct(q as i16) as u8;
                slot.map_push(q, pitch);
                out.push((frame, MidiMsg::NoteOn { pitch: q, velocity }));
            }
            MidiMsg::NoteOff { pitch, velocity } => {
                let q = (pitch as i16 + p.semitones as i16).clamp(0, 127) as u8;
                let q = p.correct(q as i16) as u8;
                out.push((frame, MidiMsg::NoteOff { pitch: q, velocity }));
            }
            other => out.push((frame, other.clone())),
        }
    }
}

// ───────────────────────────── Velocity Processor ─────────────────────────────

fn velocity_processor(p: &VelocityProcessorParams, src: &[(usize, MidiMsg)], out: &mut Vec<(usize, MidiMsg)>) {
    for &(frame, ref msg) in src {
        let apply = match *msg {
            MidiMsg::NoteOn { .. } => p.on_note_on,
            MidiMsg::NoteOff { .. } => p.on_note_off,
            _ => false,
        };
        let Some(v) = msg_velocity(msg) else {
            out.push((frame, msg.clone()));
            continue;
        };
        if !apply {
            out.push((frame, msg.clone()));
            continue;
        }
        // Intervallo di note processate.
        let pitch = match *msg {
            MidiMsg::NoteOn { pitch, .. } | MidiMsg::NoteOff { pitch, .. } => pitch,
            _ => 0,
        };
        let in_range = if p.note_lo <= p.note_hi { pitch >= p.note_lo && pitch <= p.note_hi } else { pitch < p.note_hi || pitch > p.note_lo };
        if !in_range {
            out.push((frame, msg.clone()));
            continue;
        }
        let nv = match p.mode {
            VpMode::CompressExpand => {
                let mut x = v as f32;
                let th = p.threshold as f32;
                // Manuale: solo le velocity sopra la soglia sono elaborate; rapporto < 1 = espansione.
                let r = p.ratio.clamp(0.1, 10.0);
                if x > th {
                    x = th + (x - th) / r;
                }
                if p.auto {
                    // Il make-up imposta il livello massimo di riferimento.
                    let ref_max = p.makeup.clamp(1, 127) as f32;
                    x = x * (ref_max / 127.0);
                } else {
                    x += p.makeup as f32;
                }
                x
            }
            VpMode::ValueRange => {
                if p.range_mode {
                    // Range: la velocity viene limitata all'intervallo (come un limiter).
                    if p.range_lo > p.range_hi {
                        // cursori incrociati: la finestra non viene elaborata, fuori si
                        // applica il valore fisso
                        if v >= p.range_hi && v <= p.range_lo { v as f32 } else { p.value as f32 }
                    } else {
                        v.clamp(p.range_lo.max(1), p.range_hi.max(1)) as f32
                    }
                } else {
                    // Value: velocity fissa per tutte le note elaborate.
                    p.value as f32
                }
            }
            VpMode::AddScale => v as f32 * p.scale / 100.0 + p.add as f32,
        };
        let nv = nv.round().clamp(1.0, 127.0) as u8;
        out.push((frame, set_velocity(msg, nv)));
    }
}

fn msg_velocity(m: &MidiMsg) -> Option<u8> {
    match m {
        MidiMsg::NoteOn { velocity, .. } => Some(*velocity),
        MidiMsg::NoteOff { velocity, .. } => Some(*velocity),
        _ => None,
    }
}

fn set_velocity(m: &MidiMsg, v: u8) -> MidiMsg {
    match m {
        MidiMsg::NoteOn { pitch, .. } => MidiMsg::NoteOn { pitch: *pitch, velocity: v },
        MidiMsg::NoteOff { pitch, .. } => MidiMsg::NoteOff { pitch: *pitch, velocity: v },
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mix::ArpRate;

    fn clock(segs: &[(usize, usize, f64)]) -> FxClock<'_> {
        FxClock { n: 128, segments: segs, tps: 0.5, sr: 48000.0 }
    }

    /// Elabora più blocchi (l'ingresso solo nel primo) e raccoglie le note premute.
    fn arp_run(p: ArpeggiatorParams, msgs: &[(usize, MidiMsg)], blocks: usize) -> Vec<u8> {
        let mut st = MidiFxState::default();
        let segs = [(0usize, 128usize, 0.0f64)];
        let mut out = Vec::new();
        for b in 0..blocks {
            let mut ev = if b == 0 { msgs.to_vec() } else { Vec::new() };
            st.process(&[MidiFx::Arpeggiator(p.clone())], &mut ev, &clock(&segs));
            out.extend(pitches(&ev));
        }
        out
    }

    fn pitches(v: &[(usize, MidiMsg)]) -> Vec<u8> {
        v.iter().filter_map(|(_, m)| if let MidiMsg::NoteOn { pitch, .. } = m { Some(*pitch) } else { None }).collect()
    }

    #[test]
    fn arpeggiator_suona_le_note_in_ordine() {
        let p = ArpeggiatorParams { rate: ArpRate::Q32, octaves: 1, ..Default::default() };
        let notes = arp_run(p, &[(0, MidiMsg::NoteOn { pitch: 64, velocity: 90 }), (0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })], 3);
        assert_eq!(&notes[..2], &[60, 64]);
    }

    #[test]
    fn arpeggiator_le_ottave_ripetono_la_nota() {
        let p = ArpeggiatorParams { rate: ArpRate::Q32, octaves: 2, ..Default::default() };
        let notes = arp_run(p, &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })], 4);
        assert_eq!(&notes[..2], &[60, 72]);
    }

    #[test]
    fn arpeggiator_modalita_giu() {
        let p = ArpeggiatorParams { rate: ArpRate::Q32, direction: ArpMode::Down, ..Default::default() };
        let notes = arp_run(p, &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 }), (0, MidiMsg::NoteOn { pitch: 64, velocity: 90 }), (0, MidiMsg::NoteOn { pitch: 67, velocity: 90 })], 5);
        assert_eq!(&notes[..3], &[67, 64, 60]);
    }

    #[test]
    fn arpeggiator_griglia_con_pausa() {
        // Tutti i passi in pausa: l'arpeggiatore non produce note.
        let mut p = ArpeggiatorParams { rate: ArpRate::Q32, grid_on: true, ..Default::default() };
        for s in p.steps.iter_mut() {
            s.rest = true;
        }
        let notes = arp_run(p, &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })], 4);
        assert!(notes.is_empty(), "le pause non devono produrre note: {notes:?}");
        // Solo il primo passo attivo: qualche nota, ma non una per ogni passo.
        let mut p = ArpeggiatorParams { rate: ArpRate::Q32, grid_on: true, ..Default::default() };
        for s in p.steps.iter_mut() {
            s.rest = true;
        }
        p.steps[0].rest = false;
        let notes = arp_run(p, &[(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })], 4);
        assert!(!notes.is_empty() && notes.len() <= 4, "note per ciclo: {notes:?}");
    }

    /// Elabora blocchi in sequenza con lo stesso stato; `steps` = (parametri, eventi) per blocco.
    fn arp_seq(steps: &[(ArpeggiatorParams, Vec<(usize, MidiMsg)>)]) -> Vec<Vec<(u8, u8)>> {
        let mut st = MidiFxState::default();
        let segs = [(0usize, 128usize, 0.0f64)];
        steps
            .iter()
            .map(|(p, msgs)| {
                let mut ev = msgs.clone();
                st.process(&[MidiFx::Arpeggiator(p.clone())], &mut ev, &clock(&segs));
                ev.iter().filter_map(|(_, m)| if let MidiMsg::NoteOn { pitch, velocity } = m { Some((*pitch, *velocity)) } else { None }).collect()
            })
            .collect()
    }

    fn on(p: u8) -> (usize, MidiMsg) {
        (0, MidiMsg::NoteOn { pitch: p, velocity: 90 })
    }
    fn off(p: u8) -> (usize, MidiMsg) {
        (0, MidiMsg::NoteOff { pitch: p, velocity: 0 })
    }

    #[test]
    fn arpeggiator_latch_transpose_traspone_con_un_tasto() {
        let p = ArpeggiatorParams { rate: ArpRate::Q32, latch: true, latch_mode: LatchMode::Transpose, ..Default::default() };
        let mut steps = vec![(p.clone(), vec![on(60), on(64)]), (p.clone(), vec![off(60), off(64)])];
        steps.extend((0..6).map(|_| (p.clone(), vec![])));
        // Un solo tasto (62): l'arpeggio sale di due semitoni rispetto alla nota più bassa.
        steps.push((p.clone(), vec![on(62)]));
        steps.push((p.clone(), vec![off(62)]));
        steps.extend((0..8).map(|_| (p.clone(), vec![])));
        let out = arp_seq(&steps);
        let prima: Vec<u8> = out[2..8].iter().flatten().map(|n| n.0).collect();
        assert!(!prima.is_empty() && prima.iter().all(|n| *n == 60 || *n == 64), "il latch tiene l'arpeggio: {prima:?}");
        let dopo: Vec<u8> = out[10..].iter().flatten().map(|n| n.0).collect();
        assert!(!dopo.is_empty() && dopo.iter().all(|n| *n == 62 || *n == 66), "arpeggio trasposto: {dopo:?}");
    }

    #[test]
    fn arpeggiator_clear_e_delete_last() {
        let p = ArpeggiatorParams { rate: ArpRate::Q32, latch: true, latch_mode: LatchMode::Add, ..Default::default() };
        let del = ArpeggiatorParams { delete_last_n: 1, ..p.clone() };
        let clr = ArpeggiatorParams { clear_n: 1, ..del.clone() };
        let out = arp_seq(&[
            (p.clone(), vec![on(60), on(64), on(67)]),
            (p.clone(), vec![off(60), off(64), off(67)]),
            (del.clone(), vec![]),
            (del.clone(), vec![]),
            (del.clone(), vec![]),
            (clr.clone(), vec![]),
            (clr.clone(), vec![]),
        ]);
        let dopo: Vec<u8> = out[3].iter().chain(out[4].iter()).map(|n| n.0).collect();
        assert!(!dopo.is_empty() && !dopo.contains(&67), "Delete Last toglie l'ultima nota: {dopo:?}");
        assert!(out[5].is_empty() && out[6].is_empty(), "Clear ferma l'arpeggio: {:?} {:?}", out[5], out[6]);
    }

    #[test]
    fn arpeggiator_controller_64_pilota_il_latch() {
        // Default: CC 64 (Sustain) → Latch. Con il pedale premuto le note rilasciate restano.
        let p = ArpeggiatorParams { rate: ArpRate::Q32, ..Default::default() };
        assert_eq!(p.ctl[0], crate::mix::ArpCtl { cc: Some(64), dest: crate::mix::ArpDest::Latch });
        let out = arp_seq(&[
            (p.clone(), vec![(0, MidiMsg::Cc { cc: 64, value: 127 }), on(60)]),
            (p.clone(), vec![off(60)]),
            (p.clone(), vec![]),
            (p.clone(), vec![]),
        ]);
        assert!(!out[2].is_empty() || !out[3].is_empty(), "con il sustain l'arpeggio continua");
        let senza = arp_seq(&[(p.clone(), vec![on(60)]), (p.clone(), vec![off(60)]), (p.clone(), vec![]), (p.clone(), vec![])]);
        assert!(senza[2].is_empty() && senza[3].is_empty(), "senza latch l'arpeggio si ferma");
    }

    #[test]
    fn arpeggiator_velocity_zero_usa_la_velocity_di_base() {
        let p = ArpeggiatorParams { rate: ArpRate::Q32, velocity: 0.0, velocity_base: 80, ..Default::default() };
        let out = arp_seq(&[(p.clone(), vec![on(60)]), (p.clone(), vec![])]);
        assert!(out[0].iter().all(|n| n.1 == 80) && !out[0].is_empty(), "{:?}", out[0]);
        let p = ArpeggiatorParams { rate: ArpRate::Q32, velocity: 100.0, ..Default::default() };
        let out = arp_seq(&[(p.clone(), vec![on(60)])]);
        assert!(out[0].iter().all(|n| n.1 == 90), "a 100 % vale la velocity suonata: {:?}", out[0]);
    }

    #[test]
    fn arpeggiator_lunghezza_della_griglia() {
        // Griglia di 2 passi: il primo attivo, il secondo spento → una nota ogni due passi.
        let mut p = ArpeggiatorParams { rate: ArpRate::Q32, grid_on: true, grid_len: 2, ..Default::default() };
        p.steps[1].on = false;
        let a: usize = arp_seq(&(0..8).map(|i| (p.clone(), if i == 0 { vec![on(60)] } else { vec![] })).collect::<Vec<_>>()).iter().map(|v| v.len()).sum();
        p.steps[1].on = true;
        let b: usize = arp_seq(&(0..8).map(|i| (p.clone(), if i == 0 { vec![on(60)] } else { vec![] })).collect::<Vec<_>>()).iter().map(|v| v.len()).sum();
        assert!(a > 0 && b >= a * 2 - 1, "passi attivi {b}, con un passo spento {a}");
    }

    #[test]
    fn transposer_sposta_e_corregge() {
        let p = TransposerParams { semitones: 2, root: 0, scale: 1, custom: [true; 12] };
        let mut st = MidiFxState::default();
        let mut ev = vec![(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })];
        st.process(&[MidiFx::Transposer(p)], &mut ev, &clock(&[(0, 128, 0.0)]));
        assert_eq!(pitches(&ev), vec![62]);
        // Scala maggiore di C: il Do# viene corretto al Re.
        let p = TransposerParams { semitones: 1, root: 0, scale: 1, custom: [true; 12] };
        let mut ev = vec![(0, MidiMsg::NoteOn { pitch: 61, velocity: 90 })];
        st.process(&[MidiFx::Transposer(p)], &mut ev, &clock(&[(0, 128, 0.0)]));
        assert_eq!(pitches(&ev), vec![62]);
    }

    #[test]
    fn velocity_processor_comprime_e_aggiunge() {
        let p = VelocityProcessorParams { mode: VpMode::AddScale, scale: 50.0, add: 10, ..Default::default() };
        let mut st = MidiFxState::default();
        let mut ev = vec![(0, MidiMsg::NoteOn { pitch: 60, velocity: 100 })];
        st.process(&[MidiFx::VelocityProcessor(p)], &mut ev, &clock(&[(0, 128, 0.0)]));
        match ev.iter().find_map(|(_, m)| if let MidiMsg::NoteOn { velocity, .. } = m { Some(*velocity) } else { None }) {
            Some(v) => assert_eq!(v, 60),
            None => panic!("nota assente"),
        }
    }

    #[test]
    fn randomizer_rispetta_l_intervallo() {
        let p = RandomizerParams { event: RandEvent::NoteVelocity, in_lo: 0, in_hi: 10, amount: 20.0, ..Default::default() };
        let mut st = MidiFxState::default();
        let mut ev = vec![(0, MidiMsg::NoteOn { pitch: 60, velocity: 100 })];
        st.process(&[MidiFx::Randomizer(p)], &mut ev, &clock(&[(0, 128, 0.0)]));
        match ev.first().map(|(_, m)| m.clone()) {
            Some(MidiMsg::NoteOn { velocity, .. }) => assert_eq!(velocity, 100, "fuori intervallo non deve cambiare"),
            _ => panic!("nota assente"),
        }
    }

    #[test]
    fn note_repeater_genera_ripetizioni() {
        let p = NoteRepeaterParams { sync: true, div: ArpRate::Q32, repeats: 3, ..Default::default() };
        let mut st = MidiFxState::default();
        let segs = [(0usize, 128usize, 0.0f64)];
        let mut total = 0;
        for b in 0..4 {
            let mut ev = if b == 0 { vec![(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })] } else { Vec::new() };
            st.process(&[MidiFx::NoteRepeater(p)], &mut ev, &clock(&segs));
            total += pitches(&ev).len();
        }
        assert!(total >= 3, "ripetizioni insufficienti: {total}");
    }

    #[test]
    fn modulator_scrive_il_controllore() {
        let mut p = ModulatorParams::default();
        p.lfo.target = ModOut::Cc;
        p.lfo.cc = 1;
        p.lfo.sync = false;
        p.lfo.hz = 1.0;
        p.lfo.level = 100.0;
        let mut st = MidiFxState::default();
        let mut ev = Vec::new();
        st.process(&[MidiFx::Modulator(p)], &mut ev, &clock(&[(0, 128, 0.0)]));
        let cc: Vec<u8> = ev.iter().filter_map(|(_, m)| if let MidiMsg::Cc { cc: 1, value } = m { Some(*value) } else { None }).collect();
        assert!(!cc.is_empty(), "nessun controllore generato");
    }

    #[test]
    fn chord_trigger_suona_l_accordo() {
        let p = ChordTriggerParams { mode: CtMode::Multi, chords: vec![(60, vec![0, 4, 7])], ..Default::default() };
        let mut st = MidiFxState::default();
        let mut ev = vec![(0, MidiMsg::NoteOn { pitch: 60, velocity: 90 })];
        st.process(&[MidiFx::ChordTrigger(p)], &mut ev, &clock(&[(0, 128, 0.0)]));
        assert_eq!(pitches(&ev), vec![60, 64, 67]);
    }

    #[test]
    fn modifier_riassegna_il_controllore() {
        let p = ModifierParams { input: ModEvent::Cc, input_num: 1, output: ModEvent::Cc, output_num: 74, scale: 50.0, add: 0, input_thru: false };
        let mut st = MidiFxState::default();
        let mut ev = vec![(0, MidiMsg::Cc { cc: 1, value: 100 })];
        st.process(&[MidiFx::Modifier(p)], &mut ev, &clock(&[(0, 128, 0.0)]));
        match ev.first().map(|(_, m)| m.clone()) {
            Some(MidiMsg::Cc { cc: 74, value }) => assert_eq!(value, 50),
            other => panic!("atteso CC 74, trovato {other:?}"),
        }
    }
}
