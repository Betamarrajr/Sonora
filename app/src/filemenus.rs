//! Menu dell'editor File audio (File audio · Modifica · Funzioni · Vista), come in Logic 12.3.

use eframe::egui::{self, Ui};
use engine::AudioClip;
use engine::lang::tx;

use crate::app::SonoraApp;
use crate::keys::Action as A;
use crate::wave::FileOp;

fn item(ui: &mut Ui, en: bool, label: &str, sc: &str) -> bool {
    let c = ui.add_enabled(en, crate::theme::btnw(ui, label).shortcut_text(sc)).clicked();
    if c {
        ui.close();
    }
    c
}

fn check(ui: &mut Ui, on: bool, label: &str) -> bool {
    let c = ui.add(crate::theme::selb(ui, on, label)).clicked();
    if c {
        ui.close();
    }
    c
}

fn later(ui: &mut Ui, label: &str) {
    ui.add_enabled(false, crate::theme::btnw(ui, label));
}

/// Selezione nel file (campioni), se c'è.
fn selection(app: &SonoraApp, clip: &AudioClip) -> Option<(usize, usize)> {
    app.file_sel.filter(|s| s.0 == clip.file).map(|(_, a, b)| (a.min(b), a.max(b))).filter(|(a, b)| b > a)
}

fn data(app: &SonoraApp, clip: &AudioClip) -> Option<std::sync::Arc<engine::AudioData>> {
    app.pool.files.get(&clip.file).map(|l| l.data.clone())
}

pub fn file_menu(app: &mut SonoraApp, ui: &mut Ui, clip: &AudioClip) {
    if item(ui, true, tx("Crea backup", "Create Backup"), "") {
        // Il file attuale resta nel progetto: le modifiche successive creano file nuovi.
        app.file_backup = Some((clip.file, clip.file));
        app.status = tx("Backup creato", "Backup created").into();
    }
    let has_backup = app.file_backup.is_some_and(|(_, b)| b != clip.file && app.pool.files.contains_key(&b));
    if item(ui, has_backup, tx("Ripristina backup", "Revert to Backup"), "") {
        if let Some((_, b)) = app.file_backup {
            let cur = clip.file;
            for t in &mut app.project.tracks {
                for r in t.regions.iter_mut() {
                    for c in r.clips_mut() {
                        if c.file == cur {
                            c.file = b;
                        }
                    }
                }
            }
            app.file_sel = None;
            app.status = tx("Backup ripristinato", "Backup restored").into();
        }
    }
    ui.separator();
    if item(ui, true, tx("Salva una copia del file audio come…", "Save a Copy of the Audio File As…"), "") {
        save_as(app, clip, false);
    }
    if item(ui, selection(app, clip).is_some(), tx("Salva selezione come…", "Save Selection As…"), "") {
        save_as(app, clip, true);
    }
    ui.separator();
    if item(ui, true, tx("Rileva transienti", "Detect Transients"), "") {
        let _ = app.pool.request_transients(clip.file);
        app.file_transients = true;
    }
    if item(ui, true, tx("Aggiorna informazioni file", "Refresh File Information"), "") {
        if let Some(d) = data(app, clip) {
            app.status = engine::tf!("{} Hz · {} canali · {:.2} s", "{} Hz · {} channels · {:.2} s", d.sample_rate, d.channels.len(), d.frames() as f64 / d.sample_rate.max(1) as f64);
        }
    }
    if item(ui, true, tx("Aggiorna panoramica", "Update Overview"), "") {
        if let Some(d) = data(app, clip) {
            app.pool.insert(clip.file, (*d).clone());
        }
    }
}

fn save_as(app: &mut SonoraApp, clip: &AudioClip, only_sel: bool) {
    let Some(d) = data(app, clip) else { return };
    let name = app.project.audio_file(clip.file).map(|f| f.name.clone()).unwrap_or_else(|| "audio".into());
    let Some(mut path) = crate::ctlsurf::file_dialog().add_filter("WAV", &["wav"]).set_file_name(format!("{name}.wav")).save_file() else { return };
    if path.extension().is_none() {
        path.set_extension("wav");
    }
    let mut out = (*d).clone();
    if only_sel {
        if let Some((a, b)) = selection(app, clip) {
            for ch in &mut out.channels {
                *ch = ch[a.min(ch.len())..b.min(ch.len())].to_vec();
            }
        }
    }
    app.status = match engine::audiofile::write_wav_f32(&path, &out) {
        Ok(()) => engine::tf!("Salvato in {}", "Saved to {}", path.display()),
        Err(e) => e,
    };
}

pub fn edit_menu(app: &mut SonoraApp, ui: &mut Ui, clip: &AudioClip) {
    let undo = app.keys.text(A::Undo);
    if item(ui, app.can_undo(), tx("Annulla", "Undo"), &undo) {
        app.undo();
    }
    let redo = app.keys.text(A::Redo);
    if item(ui, app.can_redo(), tx("Ripristina", "Redo"), &redo) {
        app.redo();
    }
    ui.separator();
    if item(ui, true, tx("Seleziona tutto", "Select All"), "") {
        if let Some(d) = data(app, clip) {
            app.file_sel = Some((clip.file, 0, d.frames()));
        }
    }
    if item(ui, true, tx("Seleziona la parte usata dalla regione", "Select Region Area"), "") {
        app.file_sel = Some((clip.file, clip.offset as usize, (clip.offset + clip.frames) as usize));
    }
    if item(ui, selection(app, clip).is_some(), tx("Deseleziona tutto", "Deselect All"), "") {
        app.file_sel = None;
    }
}

pub fn functions_menu(app: &mut SonoraApp, ui: &mut Ui, clip: &AudioClip) {
    let ops: [(FileOp, &str, &str); 9] = [
        (FileOp::Normalize, tx("Normalizza", "Normalize"), ""),
        (FileOp::FadeIn, tx("Dissolvenza in entrata", "Fade In"), ""),
        (FileOp::FadeOut, tx("Dissolvenza in uscita", "Fade Out"), ""),
        (FileOp::Silence, tx("Silenzia", "Silence"), ""),
        (FileOp::Invert, tx("Inverti (fase)", "Invert"), ""),
        (FileOp::Reverse, tx("Inverti (retrogrado)", "Reverse"), ""),
        (FileOp::Trim, tx("Taglia", "Trim"), ""),
        (FileOp::RemoveDc, tx("Rimuovi DC offset", "Remove DC Offset"), ""),
        (FileOp::Gain(0.0), tx("Modifica guadagno…", "Change Gain…"), ""),
    ];
    for (op, l, sc) in ops {
        if let FileOp::Gain(_) = op {
            crate::theme::menu_btn(ui, l, |ui| {
                for db in [-6.0f32, -3.0, -1.0, 1.0, 3.0, 6.0] {
                    if crate::theme::btn(ui, format!("{db:+} dB")).clicked() {
                        app.file_op = Some(FileOp::Gain(db));
                        ui.close();
                    }
                }
            });
            continue;
        }
        let en = !matches!(op, FileOp::Trim) || selection(app, clip).is_some();
        if item(ui, en, l, sc) {
            app.file_op = Some(op);
        }
    }
    ui.separator();
    later(ui, tx("Impostazioni funzione…", "Function Settings…"));
    ui.separator();
    later(ui, tx("Modifica durata e tono…", "Time and Pitch Machine…"));
    if item(ui, selection(app, clip).is_some(), tx("Regola ritmo in base alla selezione e ai localizzatori", "Adjust Tempo using Selection Length and Locators"), "") {
        if let (Some((a, b)), Some(d)) = (selection(app, clip), data(app, clip)) {
            let secs = (b - a) as f64 / d.sample_rate.max(1) as f64;
            let beats = app.project.loop_end.saturating_sub(app.project.loop_start) as f64 / engine::PPQ as f64;
            if secs > 0.0 && beats > 0.0 {
                app.project.bpm = (beats * 60.0 / secs).clamp(5.0, 990.0);
                app.project.refresh_audio_lengths();
            }
        }
    }
    if item(ui, true, tx("Cerca picco", "Search Peak"), "") {
        if let Some(d) = data(app, clip) {
            let (a, b) = selection(app, clip).unwrap_or((0, d.frames()));
            let mut best = (a, 0f32);
            for ch in &d.channels {
                for (i, v) in ch[a.min(ch.len())..b.min(ch.len())].iter().enumerate() {
                    if v.abs() > best.1 {
                        best = (a + i, v.abs());
                    }
                }
            }
            app.file_sel = Some((clip.file, best.0, best.0 + 1));
            app.status = engine::tf!("Picco: {:.1} dBFS a {:.3} s", "Peak: {:.1} dBFS at {:.3} s", 20.0 * best.1.max(1e-9).log10(), best.0 as f64 / d.sample_rate.max(1) as f64);
        }
    }
    if item(ui, true, tx("Cerca silenzio", "Search Silence"), "") {
        if let Some(d) = data(app, clip) {
            // Primo tratto di almeno 50 ms sotto −60 dB.
            let thr = engine::db_to_gain(-60.0);
            let min = (d.sample_rate as usize / 20).max(1);
            let start = selection(app, clip).map(|s| s.0).unwrap_or(0);
            let n = d.frames();
            let quiet = |i: usize| d.channels.iter().all(|c| c.get(i).is_none_or(|v| v.abs() < thr));
            let mut i = start;
            let mut found = None;
            while i < n {
                if quiet(i) {
                    let s0 = i;
                    while i < n && quiet(i) {
                        i += 1;
                    }
                    if i - s0 >= min {
                        found = Some((s0, i));
                        break;
                    }
                }
                i += 1;
            }
            match found {
                Some((a, b)) => app.file_sel = Some((clip.file, a, b)),
                None => app.status = tx("Nessun silenzio trovato", "No silence found").into(),
            }
        }
    }
}

pub fn view_menu(app: &mut SonoraApp, ui: &mut Ui, clip: &AudioClip) {
    for (k, l) in [(0u8, tx("Campioni", "Samples")), (1, tx("Min:Sec:Ms", "Min:Sec:Ms")), (2, tx("Tempo SMPTE", "SMPTE Time")), (3, tx("Misure/battiti", "Bars/Beats"))] {
        if check(ui, app.file_units == k, l) {
            app.file_units = k;
        }
    }
    ui.separator();
    if check(ui, app.file_transients, tx("Modalità di modifica dei transienti", "Transient Editing Mode")) {
        app.file_transients = !app.file_transients;
        if app.file_transients {
            let _ = app.pool.request_transients(clip.file);
        }
    }
    ui.separator();
    if check(ui, !app.file_amp_values, tx("Percentuale ampiezza", "Amplitude Percentage")) {
        app.file_amp_values = false;
    }
    if check(ui, app.file_amp_values, tx("Valore ampiezza del campione", "Sample Amplitude Value")) {
        app.file_amp_values = true;
    }
    ui.separator();
    later(ui, tx("Mostra come sample and hold", "Show as Sample & Hold"));
    if check(ui, app.win.scroll_in_play, tx("Riproduzione con scorrimento", "Scroll in Play")) {
        app.win.scroll_in_play = !app.win.scroll_in_play;
    }
    ui.separator();
    if item(ui, true, tx("Mostra file in Esplora file", "Show File in File Explorer"), "") {
        if let Some(f) = app.project.audio_file(clip.file).cloned() {
            let p = crate::audiopool::resolve(&f.path, app.path.as_deref());
            #[cfg(windows)]
            {
                let _ = std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn();
            }
            #[cfg(not(windows))]
            {
                app.status = p.display().to_string();
            }
        }
    }
}
