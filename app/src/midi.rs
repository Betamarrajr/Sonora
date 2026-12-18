//! Ingresso MIDI da tastiere e controller esterni (WinMM su Windows).
//!
//! Per impostazione predefinita Sonora ascolta tutti gli ingressi disponibili,
//! come fanno le DAW più diffuse. I messaggi vanno direttamente al motore audio
//! senza passare dall'interfaccia (latenza minima), che li instrada come Logic.

use engine::{Command, MidiMsg};
use midir::{MidiInput, MidiInputConnection};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;

pub struct MidiIn {
    connections: Vec<MidiInputConnection<()>>,
    pub port_names: Vec<String>,
    /// Porta scelta: None = tutte.
    pub selected: Option<String>,
    /// Traccia che riceve le note (id), aggiornata dall'interfaccia.
    pub target: Arc<AtomicU64>,
    /// Ultimo messaggio ricevuto (byte impacchettati; 0 = nessuno).
    pub last_in: Arc<AtomicU64>,
    /// Contatore di messaggi ricevuti (per l'indicatore di attività).
    pub activity: Arc<AtomicU64>,
    pub error: Option<String>,
    /// Messaggi di sistema ricevuti (MTC, MIDI Clock, SPP, MMC) con l'istante d'arrivo, per la
    /// sincronizzazione esterna.
    pub sys_in: crate::syncio::SysInbox,
    /// Messaggi per le superfici di controllo e le assegnazioni dei controller (Fase 20).
    pub cs_tap: crate::ctlsurf::Tap,
    /// Step sequencer (Apprendi, registrazione a step e dal vivo): note e controller ricevuti.
    pub ss_tap: Arc<std::sync::Mutex<Vec<(u8, u8, u8)>>>,
    pub ss_listen: Arc<std::sync::atomic::AtomicBool>,
}

impl MidiIn {
    pub fn new() -> Self {
        MidiIn { connections: Vec::new(), port_names: Vec::new(), selected: None, target: Arc::new(AtomicU64::new(0)), last_in: Arc::new(AtomicU64::new(0)), activity: Arc::new(AtomicU64::new(0)), error: None, sys_in: Default::default(), cs_tap: Default::default(), ss_tap: Default::default(), ss_listen: Default::default() }
    }

    pub fn connected_count(&self) -> usize {
        self.connections.len()
    }

    /// Rilegge l'elenco delle porte e si (ri)collega.
    pub fn connect(&mut self, tx: Sender<Command>) {
        for c in self.connections.drain(..) {
            c.close();
        }
        self.error = None;
        let probe = match MidiInput::new("Sonora") {
            Ok(m) => m,
            Err(e) => {
                self.error = Some(e.to_string());
                return;
            }
        };
        let ports = probe.ports();
        self.port_names = ports.iter().filter_map(|p| probe.port_name(p).ok()).collect();
        drop(probe);
        let _ = tx.send(Command::SetMidiPorts(self.port_names.clone()));
        // Impostazioni ▸ MIDI ▸ Ingressi: porte spente (non si registrano più).
        let off = crate::settings::prefs().midi_in_off;
        for (pi, name) in self.port_names.clone().into_iter().enumerate() {
            if self.selected.as_ref().is_some_and(|s| *s != name) || off.contains(&name) {
                continue;
            }
            let Ok(mut input) = MidiInput::new("Sonora") else {
                continue;
            };
            // SysEx e Timing servono alla sincronizzazione (MTC, Full Frame, MMC, MIDI Clock).
            input.ignore(midir::Ignore::ActiveSense);
            let Some(port) = input.ports().into_iter().find(|p| input.port_name(p).ok().as_deref() == Some(name.as_str())) else {
                continue;
            };
            let tx = tx.clone();
            let activity = self.activity.clone();
            let last = self.last_in.clone();
            let sys = self.sys_in.clone();
            let cst = self.cs_tap.clone();
            let sst = self.ss_tap.clone();
            let ssl = self.ss_listen.clone();
            match input.connect(
                &port,
                "sonora-in",
                move |_ts, bytes, _| {
                    if bytes.first().is_some_and(|b| *b >= 0xF0) {
                        crate::ctlsurf::tap_sys(&cst, pi as u8, bytes);
                        crate::syncio::push_sys(&sys, bytes);
                        return;
                    }
                    // Porte delle superfici e messaggi assegnati non arrivano alle tracce.
                    if crate::ctlsurf::tap_push(&cst, pi as u8, bytes) {
                        activity.fetch_add(1, Ordering::Relaxed);
                        return;
                    }
                    if bytes.len() == 3 && ssl.load(Ordering::Relaxed) && matches!(bytes[0] & 0xF0, 0x80 | 0x90 | 0xB0) {
                        if let Ok(mut v) = sst.lock() {
                            v.push((bytes[0], bytes[1], bytes[2]));
                        }
                    }
                    if let Some((channel, msg)) = MidiMsg::parse_ch(bytes) {
                        activity.fetch_add(1, Ordering::Relaxed);
                        // Ultimo messaggio ricevuto (display MIDI Activity dell'LCD).
                        let (b, n) = msg.bytes(channel);
                        last.store(u32::from_le_bytes([b[0], b[1], if n > 2 { b[2] } else { 0 }, 1]) as u64, Ordering::Relaxed);
                        // Il motore la manda alla traccia con il fuoco e alle tracce con R/I attivi,
                        // secondo il loro MIDI Input (porta e canale), come in Logic.
                        let _ = tx.send(Command::MidiIn { port: Some(pi as u8), channel, msg });
                    }
                },
                (),
            ) {
                Ok(c) => self.connections.push(c),
                Err(e) => self.error = Some(format!("{name}: {e}")),
            }
        }
    }
}

/// Uscita MIDI verso porte esterne (sintetizzatori hardware, altri programmi, clic MIDI).
/// Il motore accoda i messaggi in un buffer senza blocchi; un thread li manda alle porte
/// rispettando il ritardo nel blocco. Le porte si aprono solo quando servono (in WinMM
/// una porta aperta può essere esclusiva).
pub struct MidiOut {
    pub port_names: Vec<String>,
    /// Ultimo messaggio inviato (byte impacchettati; 0 = nessuno), per l'LCD.
    pub last_out: Arc<AtomicU64>,
    stop: Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
    pub error: Option<String>,
    /// SysEx da inviare subito (Full Frame MTC, MMC): porta e byte.
    pub sysex: Arc<std::sync::Mutex<Vec<(u16, Vec<u8>)>>>,
}

impl MidiOut {
    pub fn new() -> Self {
        MidiOut { port_names: Vec::new(), last_out: Arc::new(AtomicU64::new(0)), stop: Arc::new(std::sync::atomic::AtomicBool::new(false)), thread: None, error: None, sysex: Default::default() }
    }

    /// Accoda un SysEx per la porta `port`.
    pub fn send_sysex(&self, port: u16, bytes: Vec<u8>) {
        if let Ok(mut q) = self.sysex.lock() {
            q.push((port, bytes));
        }
    }

    /// Rilegge le porte di uscita e riavvia il thread di invio.
    pub fn connect(&mut self, tx: Sender<Command>) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        self.error = None;
        let probe = match midir::MidiOutput::new("Sonora") {
            Ok(m) => m,
            Err(e) => {
                self.error = Some(e.to_string());
                return;
            }
        };
        self.port_names = probe.ports().iter().filter_map(|p| probe.port_name(p).ok()).collect();
        drop(probe);
        let (prod, mut cons) = rtrb::RingBuffer::<engine::MidiOutEvent>::new(4096);
        let _ = tx.send(Command::SetMidiOut(Some(prod)));
        let _ = tx.send(Command::SetMidiOutPorts(self.port_names.clone()));
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.stop = stop.clone();
        let names = self.port_names.clone();
        let last_out = self.last_out.clone();
        let sysex = self.sysex.clone();
        self.thread = std::thread::Builder::new()
            .name("sonora-midi-out".into())
            .spawn(move || {
                let mut conns: Vec<Option<midir::MidiOutputConnection>> = (0..names.len()).map(|_| None).collect();
                let mut failed = vec![false; names.len()];
                let mut pending: Vec<(std::time::Instant, engine::MidiOutEvent)> = Vec::new();
                while !stop.load(Ordering::Relaxed) {
                    let now = std::time::Instant::now();
                    while let Ok(ev) = cons.pop() {
                        pending.push((now + std::time::Duration::from_secs_f32(ev.delay.max(0.0)), ev));
                    }
                    pending.sort_by_key(|(t, _)| *t);
                    // SysEx dall'interfaccia: messaggi interi, inviati subito.
                    let sx: Vec<(u16, Vec<u8>)> = sysex.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
                    let due = pending.iter().take_while(|(t, _)| *t <= now).count();
                    for (_, ev) in pending.drain(..due) {
                        let k = ev.port as usize;
                        if k >= names.len() || failed[k] {
                            continue;
                        }
                        if conns[k].is_none() {
                            let opened = midir::MidiOutput::new("Sonora").ok().and_then(|out| {
                                let port = out.ports().into_iter().find(|p| out.port_name(p).ok().as_deref() == Some(names[k].as_str()))?;
                                out.connect(&port, "sonora-out").ok()
                            });
                            failed[k] = opened.is_none();
                            conns[k] = opened;
                        }
                        if let Some(c) = conns[k].as_mut() {
                            let _ = c.send(&ev.bytes[..(ev.len as usize).clamp(1, 3)]);
                            last_out.store(u32::from_le_bytes([ev.bytes[0], ev.bytes[1], if ev.len > 2 { ev.bytes[2] } else { 0 }, 1]) as u64, Ordering::Relaxed);
                        }
                    }
                    for (port, b) in sx {
                        let k = port as usize;
                        if k >= names.len() || failed[k] {
                            continue;
                        }
                        if conns[k].is_none() {
                            let opened = midir::MidiOutput::new("Sonora").ok().and_then(|out| {
                                let p = out.ports().into_iter().find(|p| out.port_name(p).ok().as_deref() == Some(names[k].as_str()))?;
                                out.connect(&p, "sonora-out").ok()
                            });
                            failed[k] = opened.is_none();
                            conns[k] = opened;
                        }
                        if let Some(c) = conns[k].as_mut() {
                            let _ = c.send(&b);
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                // Chiusura: note spente su tutte le porte aperte.
                for c in conns.iter_mut().flatten() {
                    for ch in 0..16u8 {
                        let _ = c.send(&[0xB0 | ch, 123, 0]);
                    }
                }
            })
            .ok();
    }
}

impl Drop for MidiOut {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
