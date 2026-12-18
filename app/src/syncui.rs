//! Interfaccia della sincronizzazione: Impostazioni progetto ▸ Sincronizzazione (Generali, Audio,
//! MIDI), Impostazioni MIDI ▸ Sincronizzazione, menu del pulsante Sync e campi SMPTE.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, RichText, Ui};
use engine::sync::{self, AudioSyncMode, ClockMode, SyncMode, ALL_PORTS};
use engine::timecode::{FrameRate, Timecode};
use engine::{tx, Project};

/// Etichetta del modo di sincronizzazione.
pub fn mode_label(m: SyncMode) -> &'static str {
    match m {
        SyncMode::Internal => tx("Interna", "Internal"),
        SyncMode::AbletonLink => "Ableton Link",
        SyncMode::Mtc => "MTC",
        SyncMode::Manual => tx("Manuale", "Manual"),
    }
}

fn clock_mode_label(m: ClockMode) -> &'static str {
    match m {
        ClockMode::Pattern => tx("Pattern - Avvio del clock quantizzato in base alla lunghezza del pattern", "Pattern - Quantized Clock Start Based on Pattern Length"),
        ClockMode::SongStopSppContinue => tx("Song - SPP all'avvio e Stop/SPP/Continue al salto del ciclo", "Song - SPP at Play Start and Stop/SPP/Continue at Cycle Jump"),
        ClockMode::SongSppCycle => tx("Song - SPP all'avvio e al salto del ciclo", "Song - SPP at Play Start and Cycle Jump"),
        ClockMode::SongSppStart => tx("Song - SPP solo all'avvio", "Song - SPP at Play Start Only"),
    }
}

fn audio_mode_label(m: AudioSyncMode) -> &'static str {
    match m {
        AudioSyncMode::MtcContinuous => tx("Timecode MIDI continuo", "MTC Continuous"),
        AudioSyncMode::MtcTriggerAuto => tx("Trigger MTC + Rilevamento automatico della velocità", "MTC Trigger + Auto Speed Detection"),
        AudioSyncMode::MtcTrigger => tx("Trigger MTC", "MTC Trigger"),
        AudioSyncMode::ExternalFree => tx("Esterna o libera", "External or Free"),
    }
}

fn validate_label(v: u32) -> String {
    if v == 0 { tx("Sempre", "Always").into() } else { engine::tf!("Ogni {v} fotogrammi", "Every {v} frames") }
}

/// Campo SMPTE modificabile («01:00:00:00»): il testo si applica all'invio o all'uscita.
pub fn smpte_field(ui: &mut Ui, id: &str, tc: &mut Timecode, rate: FrameRate) -> bool {
    let key = egui::Id::unique(("smpte_field", id));
    let mut text: String = ui.data(|d| d.get_temp(key)).unwrap_or_else(|| tc.format(rate, false));
    let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(96.0).font(egui::TextStyle::Monospace));
    let mut changed = false;
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(key, text.clone()));
    } else {
        ui.data_mut(|d| d.remove::<String>(key));
    }
    if r.lost_focus() {
        if let Some(t) = Timecode::parse(&text, rate) {
            if t != *tc {
                *tc = t;
                changed = true;
            }
        }
        ui.data_mut(|d| d.remove::<String>(key));
    }
    changed
}

/// Scheda Sincronizzazione delle Impostazioni progetto.
pub fn project_tab(app: &mut SonoraApp, ui: &mut Ui) {
    let id = egui::Id::unique("sync_settings_sub");
    let mut sub: u8 = ui.data(|d| d.get_temp(id)).unwrap_or(0);
    ui.horizontal(|ui| {
        for (k, l) in [(0u8, tx("Generali", "General")), (1, "Audio"), (2, "MIDI")] {
            if crate::theme::sel_label(ui, sub == k, l).clicked() {
                sub = k;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(id, sub));
    ui.separator();
    let mut p = app.project.clone();
    match sub {
        0 => general(ui, &mut p),
        1 => audio(app, ui, &mut p),
        _ => {
            if midi(app, ui, &mut p) {
                open_midi_sync_prefs(app, ui.ctx());
            }
        }
    }
    if p != app.project {
        app.project = p;
    }
}

fn general(ui: &mut Ui, p: &mut Project) {
    let rate = sync::rate(p);
    ui.label(RichText::new(tx("Sincronizzazione", "Synchronization")).strong());
    egui::Grid::new("sync_gen").num_columns(2).show(ui, |ui| {
        ui.label(tx("Modo sincronizzazione:", "Sync Mode:"));
        egui::ComboBox::from_id_salt("sync_mode").selected_text(mode_label(p.sync.mode)).show_ui(ui, |ui| {
            for m in [SyncMode::Internal, SyncMode::Mtc, SyncMode::Manual] {
                crate::theme::sel_value(ui, &mut p.sync.mode, m, mode_label(m));
            }
            // Ableton Link è un protocollo di rete non ancora supportato.
            ui.add_enabled(false, crate::theme::selb(ui, false, mode_label(SyncMode::AbletonLink)));
        });
        ui.end_row();
    });
    ui.add_enabled(p.sync.mode == SyncMode::AbletonLink, egui::Checkbox::new(&mut p.sync.link_start_stop, tx("Trasmetti e ricevi Start/Stop", "Transmit and Receive Start/Stop")));
    crate::theme::check_box(ui, &mut p.sync.auto_enable, tx("Abilita automaticamente la sincronizzazione esterna e Tap Tempo", "Auto-enable external sync and Tap Tempo"));
    ui.separator();
    ui.label(RichText::new(tx("Frequenza fotogrammi", "Frame Rate")).strong());
    egui::Grid::new("sync_fps").num_columns(2).show(ui, |ui| {
        ui.label(tx("Frequenza fotogrammi:", "Frame Rate:"));
        let mut r = rate;
        egui::ComboBox::from_id_salt("sync_rate").selected_text(r.label()).show_ui(ui, |ui| {
            for f in FrameRate::ALL {
                crate::theme::sel_value(ui, &mut r, f, f.label());
            }
        });
        if r != rate {
            sync::set_rate(p, r);
        }
        ui.end_row();
        ui.label("");
        crate::theme::check_box(ui, &mut p.sync.auto_detect_mtc, tx("Rileva automaticamente il formato dell'MTC", "Auto detect format of MTC"));
        ui.end_row();
        ui.label(tx("Convalida MTC:", "Validate MTC:"));
        egui::ComboBox::from_id_salt("sync_validate").selected_text(validate_label(p.sync.validate_mtc)).show_ui(ui, |ui| {
            for v in [0u32, 2, 4, 8, 16, 32] {
                crate::theme::sel_value(ui, &mut p.sync.validate_mtc, v, validate_label(v));
            }
        });
        ui.end_row();
    });
    ui.separator();
    ui.label(RichText::new(tx("Posizione misura e tempo SMPTE", "Bar Position vs. SMPTE Time")).strong());
    let rate = sync::rate(p);
    let pc = p.clone();
    ui.horizontal(|ui| {
        ui.label(tx("Posizione misura", "Bar Position"));
        crate::windows::tick_drag(ui, &pc, &mut p.sync.bar_tick);
        ui.label(tx("suona a SMPTE", "plays at SMPTE"));
        smpte_field(ui, "start", &mut p.sync.smpte_start, rate);
    });
    crate::theme::check_box(ui, &mut p.sync.separate_view, tx("Abilita scarto vista SMPTE separato", "Enable separate SMPTE view offset"));
    ui.add_enabled_ui(p.sync.separate_view, |ui| {
        ui.horizontal(|ui| {
            ui.label(tx("Posizione misura", "Bar Position"));
            crate::windows::tick_drag(ui, &pc, &mut p.sync.view_bar_tick);
            ui.label(tx("visualizzata come SMPTE", "displayed as SMPTE"));
            smpte_field(ui, "view", &mut p.sync.view_smpte, rate);
        });
    });
}

/// Indicatore a cursore centrato (deviazione −max…+max).
fn deviation_bar(ui: &mut Ui, label: &str, v: f64, max: f64, text: String) {
    ui.horizontal(|ui| {
        ui.add_sized([120.0, 16.0], egui::Label::new(label));
        let (r, _) = ui.allocate_exact_size(egui::vec2(220.0, 12.0), egui::Sense::hover());
        let pnt = ui.painter();
        pnt.rect_filled(r, 2.0, egui::Color32::from_gray(35));
        pnt.line_segment([r.center_top(), r.center_bottom()], egui::Stroke::new(1.0, theme::TEXT_DIM));
        let x = r.center().x + (v / max).clamp(-1.0, 1.0) as f32 * r.width() * 0.5;
        pnt.rect_filled(egui::Rect::from_center_size(egui::pos2(x, r.center().y), egui::vec2(5.0, 12.0)), 1.0, theme::ACCENT);
        ui.label(RichText::new(text).monospace().size(11.0));
    });
}

fn audio(app: &SonoraApp, ui: &mut Ui, p: &mut Project) {
    let f = &app.sync.follower;
    let mtc = f.mtc_ratio - 1.0;
    deviation_bar(ui, "MTC", mtc, 0.02, format!("{:+.2} %", mtc * 100.0));
    let sr = f.engine_state(&app.sync.prefs).speed - 1.0;
    deviation_bar(ui, tx("Frequenza di campionamento", "Sample Rate"), sr, 0.02, format!("{:+.2} %", sr * 100.0));
    deviation_bar(ui, tx("Deviazione", "Deviation"), f.drift, 0.05, format!("{:+.1} ms", f.drift * 1000.0));
    ui.separator();
    egui::Grid::new("sync_audio").num_columns(2).show(ui, |ui| {
        ui.label(tx("Audio:", "Core Audio:"));
        egui::ComboBox::from_id_salt("sync_audio_mode").selected_text(audio_mode_label(p.sync.audio_mode)).show_ui(ui, |ui| {
            for m in [AudioSyncMode::MtcContinuous, AudioSyncMode::MtcTriggerAuto, AudioSyncMode::MtcTrigger, AudioSyncMode::ExternalFree] {
                crate::theme::sel_value(ui, &mut p.sync.audio_mode, m, audio_mode_label(m));
            }
        });
        ui.end_row();
    });
}

fn port_label(port: &str) -> String {
    match port {
        "" => tx("Nessuna", "None").into(),
        ALL_PORTS => tx("Tutte", "All").into(),
        _ => port.into(),
    }
}

/// Scheda MIDI; restituisce true se si chiede di aprire Impostazioni MIDI ▸ Sincronizzazione.
fn midi(app: &SonoraApp, ui: &mut Ui, p: &mut Project) -> bool {
    let ports = app.midi_out_ports.clone();
    egui::Grid::new("sync_dests").striped(true).num_columns(6).show(ui, |ui| {
        for h in [tx("Destinazione", "Destination"), "Clock", tx("Ritardo [ms]", "Delay [ms]"), "PDC", "MTC", "MMC"] {
            ui.label(RichText::new(h).color(theme::TEXT_DIM).size(11.0));
        }
        ui.end_row();
        for (k, d) in p.sync.dests.iter_mut().enumerate() {
            egui::ComboBox::from_id_salt(("sync_dest", k)).width(150.0).selected_text(port_label(&d.port)).show_ui(ui, |ui| {
                crate::theme::sel_value(ui, &mut d.port, String::new(), port_label(""));
                crate::theme::sel_value(ui, &mut d.port, ALL_PORTS.to_string(), port_label(ALL_PORTS));
                for n in &ports {
                    crate::theme::sel_value(ui, &mut d.port, n.clone(), n);
                }
            });
            crate::theme::check_box(ui, &mut d.clock, "");
            ui.add(egui::DragValue::new(&mut d.delay_ms).range(-500.0..=500.0).speed(0.1).max_decimals(1));
            crate::theme::check_box(ui, &mut d.pdc, "");
            crate::theme::check_box(ui, &mut d.mtc, "");
            crate::theme::check_box(ui, &mut d.mmc, "");
            ui.end_row();
        }
    });
    ui.separator();
    egui::Grid::new("sync_clock").num_columns(2).show(ui, |ui| {
        ui.label(tx("Modo clock:", "Clock Mode:"));
        egui::ComboBox::from_id_salt("sync_clock_mode").width(380.0).selected_text(clock_mode_label(p.sync.clock_mode)).show_ui(ui, |ui| {
            for m in [ClockMode::Pattern, ClockMode::SongStopSppContinue, ClockMode::SongSppCycle, ClockMode::SongSppStart] {
                crate::theme::sel_value(ui, &mut p.sync.clock_mode, m, clock_mode_label(m));
            }
        });
        ui.end_row();
        ui.label(tx("Avvio clock:", "Clock Start:"));
        let pc = p.clone();
        ui.horizontal(|ui| {
            ui.label(tx("alla posizione", "at position"));
            crate::windows::tick_drag(ui, &pc, &mut p.sync.clock_start);
        });
        ui.end_row();
        ui.label("");
        ui.add_enabled_ui(p.sync.clock_mode == ClockMode::Pattern, |ui| {
            ui.horizontal(|ui| {
                ui.label(tx("con una lunghezza del pattern di", "with a pattern length of"));
                ui.add(egui::DragValue::new(&mut p.sync.pattern_bars).range(1..=999));
                ui.label(tx("misure", "bar(s)"));
            });
        });
        ui.end_row();
    });
    crate::theme::check_box(ui, &mut p.sync.transmit_mmc, tx("Trasmetti MIDI Machine Control (MMC)", "Transmit MIDI Machine Control (MMC)"));
    crate::theme::check_box(ui, &mut p.sync.listen_mmc, tx("Ascolta ingresso MIDI Machine Control (MMC)", "Listen to MIDI Machine Control (MMC) input"));
    crate::theme::btn(ui, tx("Impostazioni MIDI Sync…", "MIDI Sync Settings…")).clicked()
}

/// Apre Impostazioni MIDI sulla scheda Sincronizzazione.
pub fn open_midi_sync_prefs(app: &mut SonoraApp, ctx: &egui::Context) {
    let _ = ctx;
    app.prefswin.open_at(crate::prefswin::Tab::Midi, 2);
}

/// Impostazioni MIDI ▸ Sincronizzazione (dell'app).
pub fn midi_prefs_tab(app: &mut SonoraApp, ui: &mut Ui) {
    let mut q = app.sync.prefs.clone();
    egui::Grid::new("midi_sync_prefs").num_columns(2).show(ui, |ui| {
        ui.label(tx("Tutte le uscite MIDI: ritardo", "All MIDI Output: Delay"));
        ui.add(egui::Slider::new(&mut q.out_delay_ms, -200.0..=200.0).suffix(" ms").fixed_decimals(1));
        ui.end_row();
        ui.label(tx("Ritardo di aggancio MTC", "MTC Pickup Delay"));
        ui.add(egui::Slider::new(&mut q.mtc_pickup_frames, 0..=120).suffix(tx(" fotogrammi", " frames")));
        ui.end_row();
        ui.label(tx("Ritarda trasmissione MTC di", "Delay MTC Transmission By"));
        ui.add(egui::Slider::new(&mut q.mtc_delay_ms, -200.0..=200.0).suffix(" ms").fixed_decimals(1));
        ui.end_row();
        for (label, v) in [(tx("ID uscita (trasporto)", "Output ID (Transport)"), &mut q.mmc_out_id), (tx("ID ingresso (trasporto)", "Input ID (Transport)"), &mut q.mmc_in_id)] {
            ui.label(label);
            ui.horizontal(|ui| {
                let mut all = v.is_none();
                if crate::theme::check_box(ui, &mut all, tx("Tutti", "All")).changed() {
                    *v = if all { None } else { Some(0) };
                }
                if let Some(id) = v.as_mut() {
                    ui.add(egui::DragValue::new(id).range(0..=126));
                }
            });
            ui.end_row();
        }
    });
    crate::theme::check_box(ui, &mut q.locate_double_stop, tx("Trasmetti comandi Locate premendo Stop due volte", "Transmit Locate Commands When: Pressing Stop twice"));
    if crate::theme::btn(ui, tx("Impostazioni progetto MIDI Sync…", "MIDI Sync Project Settings…")).clicked() {
        app.pm.settings = true;
        app.pm.settings_tab = 5;
        ui.data_mut(|d| d.insert_temp(egui::Id::unique("sync_settings_sub"), 2u8));
    }
    if q != app.sync.prefs {
        crate::settings::set_midi_sync_prefs(&q);
        app.sync.prefs = q;
    }
}

/// Menu (clic destro) del pulsante Sync della barra di controllo.
pub fn sync_button_menu(app: &mut SonoraApp, ui: &mut Ui) {
    let s = app.project.sync.clone();
    let items = [
        (Some(SyncMode::Internal), tx("Sincronizzazione interna", "Internal Sync")),
        (None, "Ableton Link"),
        (Some(SyncMode::Mtc), tx("Sincronizzazione SMPTE (MTC)", "SMPTE Sync (MTC)")),
        (Some(SyncMode::Manual), tx("Sincronizzazione manuale (Tempo Interpreter)", "Manual Sync (Tempo Interpreter)")),
    ];
    for (m, l) in items {
        match m {
            Some(m) => {
                if ui.radio(s.mode == m && !s.auto_enable, l).clicked() {
                    app.project.sync.mode = m;
                    app.project.sync.auto_enable = false;
                    ui.close();
                }
            }
            None => {
                ui.add_enabled(false, egui::RadioButton::new(false, l));
            }
        }
    }
    if ui.radio(s.auto_enable, tx("Sincronizzazione automatica in ingresso", "Auto Sync In")).clicked() {
        app.project.sync.auto_enable = !s.auto_enable;
        ui.close();
    }
    ui.separator();
    if crate::theme::check_box(ui, &mut app.project.sync.transmit_mmc, tx("MIDI Machine Control (MMC)", "MIDI Machine Control (MMC)")).clicked() {
        ui.close();
    }
    ui.separator();
    if crate::theme::btn(ui, tx("Impostazioni di sincronizzazione…", "Synchronization Settings…")).clicked() {
        app.pm.settings = true;
        app.pm.settings_tab = 5;
        ui.close();
    }
    if crate::theme::btn(ui, tx("Apri editor del ritmo…", "Open Tempo Editors…")).clicked() {
        app.win.list_editors = true;
        app.win.list_tab = 2;
        ui.close();
    }
}

/// Pulsante Sync acceso: sincronizzazione esterna attiva o sorgente agganciata.
pub fn sync_lit(app: &SonoraApp) -> bool {
    app.project.settings.sync_on || app.sync.receiving()
}

/// Testo SMPTE da mostrare (LCD, righello) per la posizione `tick`.
pub fn smpte_text(p: &Project, tick: f64, sub: bool) -> String {
    sync::display_text(p, tick, sub)
}
