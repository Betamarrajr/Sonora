//! Finestra Impostazioni → Audio: dispositivi di uscita e ingresso, buffer di I/O.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, RichText};
use engine::lang::tx;

pub struct DeviceLists {
    pub outputs: Vec<String>,
    pub inputs: Vec<String>,
    pub asio: Vec<String>,
}

/// Impostazioni ▸ Audio ▸ Dispositivi (s4_056): disposizione di Logic con etichette a destra.
pub fn devices_ui(app: &mut SonoraApp, ui: &mut egui::Ui, lists: &mut Option<DeviceLists>) {
    use crate::prefsui::{self as pu, check, row, row_dim};
    let l = lists.get_or_insert_with(|| DeviceLists { outputs: crate::audio::output_devices(), inputs: crate::audio::input_devices(), asio: asiohost::list_drivers().into_iter().map(|d| d.name).collect() });
    let mut apply = false;
    let mut prefs = app.audio_prefs.clone();
    let lw = 228.0;
    let pw = 375.0;
    // «Audio attivo» (Core Audio ✓ Abilitato in Logic): spento, nessun dispositivo e niente plug-in.
    let mut on = app.prefs.audio_enabled;
    if row(ui, lw, "Audio:", |ui| check(ui, &mut on, tx("Abilitato", "Enabled"))).changed() {
        app.prefs.audio_enabled = on;
        crate::prefs::save(&app.prefs);
        apply = true;
    }
    let en = app.prefs.audio_enabled;
    // Su Windows si sceglie anche il driver (WASAPI o ASIO): non esiste in Logic.
    row_dim(ui, lw, tx("Driver:", "Driver:"), en, |ui| {
        let cur = match &prefs.asio {
            Some(n) => format!("ASIO: {n}"),
            None => tx("Windows (WASAPI)", "Windows (WASAPI)").to_string(),
        };
        pu::popup_with(ui, "driver", pw, &cur, |ui| {
            crate::theme::sel_value(ui, &mut prefs.asio, None, tx("Windows (WASAPI)", "Windows (WASAPI)"));
            for d in &l.asio {
                crate::theme::sel_value(ui, &mut prefs.asio, Some(d.clone()), format!("ASIO: {d}"));
            }
            if l.asio.is_empty() {
                ui.label(RichText::new(tx("Nessun driver ASIO installato", "No ASIO drivers installed")).size(10.5).color(theme::TEXT_DIM));
            }
        });
    });
    if prefs.asio.is_some() {
        row_dim(ui, lw, tx("Dispositivo di uscita:", "Output Device:"), en, |ui| {
            let names = &app.audio.output_names;
            let n = names.len().max(2);
            let pair = |i: usize| -> String {
                match (names.get(i), names.get(i + 1)) {
                    (Some(a), Some(b)) => format!("{a} / {b}"),
                    _ => engine::tf!("Uscite {}-{}", "Outputs {}-{}", i + 1, i + 2),
                }
            };
            pu::popup_with(ui, "asio_out", pw, &pair(prefs.asio_out as usize), |ui| {
                for i in (0..n.saturating_sub(1)).step_by(2) {
                    crate::theme::sel_value(ui, &mut prefs.asio_out, i as u8, pair(i));
                }
            });
        });
        row_dim(ui, lw, tx("Dispositivo di ingresso:", "Input Device:"), en, |ui| {
            let mut on = !prefs.input_off;
            check(ui, &mut on, tx("Usa gli ingressi del driver ASIO", "Use the ASIO driver inputs"));
            prefs.input_off = !on;
        });
    } else {
        row_dim(ui, lw, tx("Dispositivo di uscita:", "Output Device:"), en, |ui| {
            let cur = prefs.output.clone().unwrap_or_else(|| tx("Impostazione di sistema", "System Setting").into());
            pu::popup_with(ui, "out_dev", pw, &cur, |ui| {
                crate::theme::sel_value(ui, &mut prefs.output, None, tx("Impostazione di sistema", "System Setting"));
                for d in &l.outputs {
                    crate::theme::sel_value(ui, &mut prefs.output, Some(d.clone()), d);
                }
            });
        });
        row_dim(ui, lw, tx("Dispositivo di ingresso:", "Input Device:"), en, |ui| {
            let cur = if prefs.input_off { tx("Nessuno", "None").to_string() } else { prefs.input.clone().unwrap_or_else(|| tx("Impostazione di sistema", "System Setting").into()) };
            pu::popup_with(ui, "in_dev", pw, &cur, |ui| {
                if crate::theme::sel_label(ui, prefs.input_off, tx("Nessuno", "None")).clicked() {
                    prefs.input_off = true;
                }
                if crate::theme::sel_label(ui, !prefs.input_off && prefs.input.is_none(), tx("Impostazione di sistema", "System Setting")).clicked() {
                    prefs.input_off = false;
                    prefs.input = None;
                }
                for d in &l.inputs {
                    if crate::theme::sel_label(ui, !prefs.input_off && prefs.input.as_deref() == Some(d), d).clicked() {
                        prefs.input_off = false;
                        prefs.input = Some(d.clone());
                    }
                }
            });
        });
    }
    row_dim(ui, lw, tx("Dimensioni buffer I/O:", "I/O Buffer Size:"), en, |ui| {
        let label = |b: Option<u32>| match b {
            None => tx("Predefinita del driver", "Driver Default").to_string(),
            Some(n) => n.to_string(),
        };
        pu::popup_with(ui, "buf", pw, &label(prefs.buffer), |ui| {
            for b in [None, Some(32), Some(64), Some(128), Some(256), Some(512), Some(1024)] {
                crate::theme::sel_value(ui, &mut prefs.buffer, b, label(b));
            }
        });
        ui.label(tx("Campioni", "Samples"));
    });
    // Latenza risultante: andata e ritorno (uscita + ingresso + ritardo) e sola uscita.
    let sr = app.audio.sample_rate.max(1) as f32;
    let buf = prefs.buffer.unwrap_or(app.audio.latency_frames.max(1) as u32) as f32;
    let out = buf / sr * 1000.0;
    let rt = out * 2.0 + prefs.rec_delay as f32 / sr * 1000.0;
    let fmt = |v: f32| { let s = format!("{v:.1}"); if engine::lang::english() { s } else { s.replace('.', ",") } };
    row_dim(ui, lw, tx("Latenza risultante:", "Resulting Latency:"), en, |ui| ui.label(engine::tf!("{} ms andata e ritorno ({} ms uscita)", "{} ms Roundtrip ({} ms Output)", fmt(rt), fmt(out))));
    row_dim(ui, lw, tx("Ritardo registrazione:", "Recording Delay:"), en, |ui| pu::slider_step(ui, &mut prefs.rec_delay, -4096.0, 4096.0, 1.0, 0, 260.0, tx("Campioni", "Samples"), false));
    // Opzioni del motore di Logic che il motore di Sonora non ha (disattivate).
    for (lab, val) in [
        (tx("Thread di elaborazione:", "Processing Threads:"), tx("Automatico", "Automatic")),
        (tx("Intervallo buffer processo:", "Process Buffer Range:"), tx("Medio", "Medium")),
        (tx("Multithreading:", "Multithreading:"), tx("Riproduzione e tracce Live", "Playback & Live Tracks")),
        (tx("Somma:", "Summing:"), tx("Precisione alta (64 bit)", "High Precision (64 bit)")),
        (tx("Comportamento ReWire:", "ReWire Behavior:"), tx("Non attivo", "Off")),
    ] {
        row_dim(ui, lw, lab, false, |ui| pu::popup_with(ui, lab, pw, val, |_| {}));
    }
    match (&app.audio.input_error, &app.audio.error) {
        (_, Some(e)) => {
            ui.label(RichText::new(engine::tf!("Uscita non disponibile: {e}", "Output not available: {e}")).color(theme::METER_RED));
        }
        (Some(e), None) => {
            ui.label(RichText::new(engine::tf!("Ingresso non disponibile: {e}", "Input not available: {e}")).color(theme::METER_RED));
        }
        _ => {}
    }
    ui.add_space(10.0);
    // Il ritardo di registrazione si salva subito, senza confermare gli altri cambi.
    if prefs.rec_delay != app.audio_prefs.rec_delay {
        let mut saved = crate::settings::audio_prefs();
        saved.rec_delay = prefs.rec_delay;
        crate::settings::set_audio_prefs(&saved);
    }
    // Applica: attivo solo con modifiche da applicare (come in Logic).
    let pending = prefs != crate::settings::audio_prefs();
    ui.horizontal(|ui| {
        if app.audio.is_asio() && crate::theme::btn(ui, tx("Pannello di controllo ASIO", "ASIO Control Panel")).clicked() {
            app.audio.asio_control_panel();
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add_enabled(pending, crate::theme::btnw(ui, tx("Applica", "Apply")).min_size(egui::vec2(125.0, 18.0))).clicked() {
                apply = true;
            }
        });
    });
    app.audio_prefs = prefs;
    if apply {
        app.restart_audio();
    }
}
