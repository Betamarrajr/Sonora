//! Sincronizzazione esterna nell'interfaccia: riceve MTC / MIDI Clock / MMC dalle porte MIDI e
//! guida il trasporto (Sonora ricevitore), manda al motore la velocità imposta e trasmette
//! Full Frame MTC e MMC (Play, Stop, Locate, Record) alle destinazioni scelte.

use crate::app::SonoraApp;
use eframe::egui;
use engine::Command;
use engine::sync::{self, EngineSync, Follow, MidiSyncPrefs, SyncFollower};
use engine::timecode::Mmc;
use std::sync::{Arc, Mutex, OnceLock};

/// Coda dei messaggi di sistema in ingresso: (istante in s, byte).
pub type SysInbox = Arc<Mutex<Vec<(f64, Vec<u8>)>>>;

/// Secondi da un istante fisso (orologio comune a ingresso MIDI e interfaccia).
pub fn now() -> f64 {
    static T0: OnceLock<std::time::Instant> = OnceLock::new();
    T0.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}

/// Chiamata dal thread d'ingresso MIDI.
pub fn push_sys(q: &SysInbox, bytes: &[u8]) {
    let t = now();
    if let Ok(mut v) = q.lock() {
        // Coda limitata: se l'interfaccia è ferma non si accumula all'infinito.
        if v.len() > 4096 {
            v.drain(..2048);
        }
        v.push((t, bytes.to_vec()));
    }
}

/// Stato della sincronizzazione nell'app.
pub struct SyncState {
    pub follower: SyncFollower,
    /// Impostazioni ▸ MIDI ▸ Sincronizzazione (dell'app).
    pub prefs: MidiSyncPrefs,
    sent: Option<EngineSync>,
    last_pos: Option<f64>,
    last_playing: bool,
    last_recording: bool,
    /// Prossima localizzazione da non trasmettere (doppio Stop senza «Trasmetti Locate»).
    skip_locate: bool,
    /// LCD: mostra la frequenza dell'MTC in ingresso nel riquadro MIDI.
    pub show_mtc_rate: bool,
    actions: Vec<Follow>,
}

impl Default for SyncState {
    fn default() -> Self {
        SyncState { follower: SyncFollower::default(), prefs: crate::settings::midi_sync_prefs(), sent: None, last_pos: None, last_playing: false, last_recording: false, skip_locate: false, show_mtc_rate: false, actions: Vec::new() }
    }
}

impl SyncState {
    /// Sonora riceve sincronizzazione (pulsante Sync acceso).
    pub fn receiving(&self) -> bool {
        self.follower.source.is_some()
    }
}

/// Doppio Stop (ritorno all'inizio): Locate MMC solo con l'opzione attiva.
pub fn double_stop(app: &mut SonoraApp) {
    if !app.sync.prefs.locate_double_stop {
        app.sync.skip_locate = true;
    }
}

/// Porte MMC: destinazioni con MMC, se «Trasmetti MMC» è attivo.
fn mmc_ports(app: &SonoraApp) -> Vec<u16> {
    if !app.project.sync.transmit_mmc {
        return Vec::new();
    }
    sync::ports_where(&app.project.sync, &app.midi_out_ports, |d| d.mmc)
}

fn send_mmc(app: &SonoraApp, m: Mmc) {
    let ports = mmc_ports(app);
    if ports.is_empty() {
        return;
    }
    let r = sync::rate(&app.project).mtc_base();
    let b = m.bytes(app.sync.prefs.out_id(), r);
    for p in ports {
        app.midi_out.send_sysex(p, b.clone());
    }
}

/// Un passo per fotogramma dell'interfaccia.
pub fn tick(app: &mut SonoraApp, ctx: &egui::Context) {
    let t = now();
    let msgs: Vec<(f64, Vec<u8>)> = app.midi.sys_in.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
    let id = app.sync.prefs.in_id();
    for (ti, b) in &msgs {
        app.sync.follower.input(b, *ti, id);
    }
    let pos = app.position();
    let playing = app.playing();
    let mut acts = std::mem::take(&mut app.sync.actions);
    acts.clear();
    let prefs = app.sync.prefs.clone();
    app.sync.follower.update(&app.project, &prefs, t, pos, playing, &mut acts);
    for a in acts.drain(..) {
        match a {
            Follow::Play(tick) => {
                app.audio.send(Command::Seek(tick.max(0.0) as u64));
                app.audio.send(Command::Play);
            }
            Follow::Locate(tick) => {
                app.audio.send(Command::Seek(tick.max(0.0) as u64));
                app.reveal_playhead = true;
            }
            Follow::Stop => {
                // Impostazioni ▸ MIDI ▸ Generali ▸ «Il messaggio di stop esterno termina la registrazione»:
                // senza, la registrazione resta in pausa e riprende al prossimo avvio esterno.
                if app.prefs.ext_stop_ends_rec {
                    app.stop_recording();
                }
                app.audio.send(Command::Stop);
            }
            Follow::Rate(r) => {
                sync::set_rate(&mut app.project, r);
                app.status = engine::tf!("Frequenza MTC rilevata: {}", "MTC frame rate detected: {}", r.label());
            }
        }
    }
    app.sync.actions = acts;
    // Stato per il motore (velocità e sorgenti ricevute).
    let es = app.sync.follower.engine_state(&prefs);
    if app.sync.sent.as_ref() != Some(&es) {
        app.audio.send(Command::SetSync(es.clone()));
        app.sync.sent = Some(es);
    }
    transmit(app, pos, playing);
    // Con la sincronizzazione attiva l'interfaccia deve girare anche senza input.
    let s = &app.project.sync;
    if app.project.settings.sync_on || s.auto_enable || s.listen_mmc || !msgs.is_empty() {
        ctx.request_repaint_after(std::time::Duration::from_millis(8));
    }
}

/// Trasmissione lato interfaccia: Full Frame e Locate MMC alle localizzazioni a trasporto
/// fermo, Play/Stop/Record MMC ai cambi di stato del trasporto.
fn transmit(app: &mut SonoraApp, pos: f64, playing: bool) {
    let recording = app.recording();
    if playing != app.sync.last_playing {
        if playing {
            send_mmc(app, if recording { Mmc::RecordStrobe } else { Mmc::Play });
        } else {
            send_mmc(app, Mmc::Stop);
        }
    } else if playing && recording != app.sync.last_recording {
        send_mmc(app, if recording { Mmc::RecordStrobe } else { Mmc::RecordExit });
    }
    app.sync.last_playing = playing;
    app.sync.last_recording = recording;
    if playing {
        app.sync.last_pos = None;
        return;
    }
    let moved = app.sync.last_pos.is_none_or(|q| (q - pos).abs() > 0.5);
    let first = app.sync.last_pos.is_none();
    app.sync.last_pos = Some(pos);
    if !moved || first && pos == 0.0 {
        return;
    }
    // Ricevendo MTC non si trasmette.
    if app.sync.follower.source != Some(sync::SyncSource::Mtc) {
        let ff = sync::full_frame_at(&app.project, pos).to_vec();
        for p in sync::ports_where(&app.project.sync, &app.midi_out_ports, |d| d.mtc) {
            app.midi_out.send_sysex(p, ff.clone());
        }
    }
    if std::mem::take(&mut app.sync.skip_locate) {
        return;
    }
    let ports = mmc_ports(app);
    if !ports.is_empty() {
        let b = sync::mmc_locate(&app.project, pos, app.sync.prefs.out_id());
        for p in ports {
            app.midi_out.send_sysex(p, b.clone());
        }
    }
}

// ---------------------------------------------------------------- comandi da tastiera

/// Comandi della Fase 18 (tempo assoluto).
pub fn handles(a: crate::keys::Action) -> bool {
    use crate::keys::Action as A;
    matches!(a, A::RewindFrame | A::ForwardFrame | A::PickupClock | A::PickupClockNext)
}

pub fn run_action(app: &mut SonoraApp, a: crate::keys::Action) {
    use crate::keys::Action as A;
    match a {
        A::RewindFrame | A::ForwardFrame => {
            let k = if a == A::RewindFrame { -1 } else { 1 };
            let t = sync::step_frames(&app.project, app.position().max(0.0), k);
            app.seek(t.round() as u64);
        }
        A::PickupClock | A::PickupClockNext => {
            let ids = app.selected_region_ids();
            if ids.is_empty() {
                app.status = engine::tx("Nessuna regione selezionata", "No region selected").into();
                return;
            }
            let at = app.position().max(0.0).round() as u64;
            pickup(&mut app.project, &ids, at);
            if a == A::PickupClockNext {
                if let Some((t, r)) = next_region(&app.project, ids[0]) {
                    app.select_region(t, r);
                }
            }
        }
        _ => {}
    }
}

/// Pickup Clock: la prima regione selezionata va alla posizione `at`, le altre la seguono
/// mantenendo le distanze.
pub fn pickup(p: &mut engine::Project, ids: &[u64], at: u64) {
    let Some(first) = p.tracks.iter().flat_map(|t| t.regions.iter()).filter(|r| ids.contains(&r.id)).map(|r| r.start).min() else { return };
    let d = at as i64 - first as i64;
    for r in p.tracks.iter_mut().flat_map(|t| t.regions.iter_mut()).filter(|r| ids.contains(&r.id)) {
        r.start = (r.start as i64 + d).max(0) as u64;
    }
}

/// Regione successiva (per inizio) sulla stessa traccia.
pub fn next_region(p: &engine::Project, id: u64) -> Option<(u64, u64)> {
    let t = p.tracks.iter().find(|t| t.regions.iter().any(|r| r.id == id))?;
    let cur = t.regions.iter().find(|r| r.id == id)?;
    t.regions.iter().filter(|r| r.id != id && (r.start, r.id) > (cur.start, cur.id)).min_by_key(|r| (r.start, r.id)).map(|r| (t.id, r.id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pickup_clock_moves_selection() {
        let mut p = engine::Project::default();
        p.tracks.clear();
        let tid = p.add_track(engine::InstrumentKind::Synth);
        let t = p.tracks.iter_mut().find(|t| t.id == tid).unwrap();
        t.regions.clear();
        for (id, st) in [(10u64, 960u64), (11, 1920), (12, 9600)] {
            t.regions.push(engine::Region::new(id, "R", st, 480, Vec::new()));
        }
        let ti = p.tracks.iter().position(|t| t.id == tid).unwrap();
        pickup(&mut p, &[10, 11], 3840);
        let st: Vec<u64> = p.tracks[ti].regions.iter().map(|r| r.start).collect();
        assert_eq!(st, vec![3840, 4800, 9600]);
        assert_eq!(next_region(&p, 11), Some((tid, 12)));
        assert_eq!(next_region(&p, 12), None);
    }

    #[test]
    fn inbox_is_bounded() {
        let q: SysInbox = Default::default();
        for _ in 0..5000 {
            push_sys(&q, &[0xF8]);
        }
        assert!(q.lock().unwrap().len() <= 4097);
    }
}
