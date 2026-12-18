//! Stem Splitter (Fase 26): pannello e applicazione.
//!
//! Il pannello riprende quello di Logic Pro: menu Preset, una casella per ogni stem, la casella
//! Submix in cui confluiscono gli stem non selezionati (con il pulsante «Altro» per escluderne
//! alcuni) e il pulsante Applica. L'elaborazione gira in un thread in background e, al termine,
//! sotto la traccia della regione si crea uno stack di somma con una sottotraccia per stem; la
//! regione originale viene silenziata.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, RichText};
use engine::lang::tx;
use engine::stems::{self, KIT_COUNT, KIT_PIECES, STEM_COUNT, STEM_PRESETS, Stem, StemOptions};
use engine::{AudioClip, AudioData, InstrumentKind, Region, StackKind};
use std::sync::mpsc::{Receiver, channel};

type StemData = [Option<AudioData>; STEM_COUNT];

/// Stato del pannello Stem Splitter.
pub struct StemState {
    /// Regione audio su cui si sta lavorando.
    pub region: Option<u64>,
    pub preset: usize,
    /// Stem estratti singolarmente.
    pub include: [bool; STEM_COUNT],
    /// Estrai il submix degli stem non selezionati.
    pub submix: bool,
    /// Stem esclusi dal submix con il pulsante «Altro».
    pub sub_skip: [bool; STEM_COUNT],
    pub more: bool,
    /// Logic 13: «Pezzi singoli del kit» (lo stem della batteria si divide nei pezzi del kit) e
    /// pezzi da estrarre.
    pub kit: bool,
    pub kit_on: [bool; KIT_COUNT],
    /// Pezzi del kit dell'elaborazione in corso.
    run_kit: Option<[bool; KIT_COUNT]>,
    /// Esito dell'ultimo caricamento dei pesi di Spleeter.
    pub engine_msg: String,
    /// Download in corso (modello, avanzamento) e richiesta di conferma (indice in `MODELS`).
    dl: Option<(engine::modeldl::ModelInfo, std::sync::Arc<engine::modeldl::Progress>)>,
    dl_confirm: Option<usize>,
    pending: Option<(u64, [bool; STEM_COUNT], bool, [bool; STEM_COUNT], Receiver<StemData>)>,
}

impl Default for StemState {
    fn default() -> Self {
        Self { region: None, preset: 0, include: [true; STEM_COUNT], submix: true, sub_skip: [false; STEM_COUNT], more: false, kit: false, kit_on: [true; KIT_COUNT], run_kit: None, engine_msg: String::new(), dl: None, dl_confirm: None, pending: None }
    }
}

/// Apre il pannello per la regione `rid` con il preset predefinito.
/// Ricarica una volta per sessione il modello Spleeter salvato nelle preferenze.
fn restore_model(app: &mut SonoraApp) {
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if DONE.swap(true, std::sync::atomic::Ordering::Relaxed) || stems::neural_stems() > 0 {
        return;
    }
    if let Some(dir) = app.prefs.spleeter_dir.clone() {
        if let Err(e) = stems::set_neural_model(Some(&dir)) {
            app.stem.engine_msg = format!("{} {e}", tx("Errore:", "Error:"));
        }
        return;
    }
    // Nessuna cartella scelta: si usa il miglior modello già scaricato nella cartella dei modelli.
    for m in engine::modeldl::MODELS.iter() {
        if let Some(dir) = engine::modeldl::installed(m) {
            if stems::set_neural_model(Some(&dir)).is_ok() {
                return;
            }
        }
    }
}

/// Sezione «Scarica…»: dimensione mostrata prima, conferma, barra di avanzamento, Annulla.
fn download_ui(app: &mut SonoraApp, ui: &mut egui::Ui, busy: bool) {
    use engine::modeldl::{self, MODELS};
    use std::sync::atomic::Ordering;
    let mb = |b: u64| format!("{:.0} MB", b as f64 / 1_000_000.0);
    if let Some((info, p)) = app.stem.dl.clone() {
        let res = p.result.lock().unwrap().take();
        match res {
            None => {
                ui.horizontal(|ui| {
                    ui.add(egui::ProgressBar::new(p.fraction()).desired_width(260.0).text(format!(
                        "{} / {}",
                        mb(p.done.load(Ordering::Relaxed)),
                        mb(info.size)
                    )));
                    if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                        p.cancel.store(true, Ordering::Relaxed);
                    }
                });
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            }
            Some(r) => {
                app.stem.dl = None;
                app.stem.engine_msg = match r.and_then(|dir| stems::set_neural_model(Some(&dir)).map(|n| (dir, n))) {
                    Ok((dir, n)) => {
                        app.prefs.spleeter_dir = Some(dir);
                        crate::prefs::save(&app.prefs);
                        format!("{} {n} stem", tx("Modello scaricato e verificato:", "Model downloaded and verified:"))
                    }
                    Err(e) => format!("{} {e}", tx("Download:", "Download:")),
                };
            }
        }
        return;
    }
    if let Some(i) = app.stem.dl_confirm {
        let m = MODELS[i];
        ui.label(format!(
            "{} {} ({}, {}) {} github.com?",
            tx("Scaricare", "Download"),
            m.name,
            mb(m.size),
            m.license,
            tx("da", "from")
        ));
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Scarica", "Download")).clicked() {
                app.stem.dl = Some((m, modeldl::start(m)));
                app.stem.dl_confirm = None;
            }
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                app.stem.dl_confirm = None;
            }
        });
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for (i, m) in MODELS.iter().enumerate() {
            if modeldl::installed(m).is_some() {
                continue;
            }
            let label = format!("{} {} ({})", tx("Scarica", "Download"), m.id.trim_start_matches("spleeter-"), mb(m.size));
            if ui.add_enabled(!busy, crate::theme::btnw(ui, label)).on_hover_text(m.name).clicked() {
                app.stem.dl_confirm = Some(i);
            }
        }
    });
}

pub fn open(app: &mut SonoraApp, rid: u64) {
    app.stem.region = Some(rid);
    set_preset(app, 0);
    app.stem.more = false;
}

/// Imposta le caselle dal preset `i` (0…7 = preset 1…8 di Logic 13).
pub fn set_preset(app: &mut SonoraApp, i: usize) {
    let p = &STEM_PRESETS[i.min(STEM_PRESETS.len() - 1)];
    app.stem.preset = i;
    app.stem.include = p.include;
    app.stem.submix = p.submix;
    app.stem.sub_skip = p.skip;
    app.stem.kit = p.kit;
    app.stem.kit_on = [true; KIT_COUNT];
}

/// «Separatore stem preset N» da tastiera: applica il preset alla regione audio selezionata senza
/// aprire la finestra (manuale 13). Restituisce falso se non c'è una sola regione audio selezionata.
pub fn apply_preset(app: &mut SonoraApp, i: usize) -> bool {
    let ids = app.selected_region_ids();
    let [rid] = ids.as_slice() else { return false };
    if app.region_ref(*rid).and_then(|r| r.audio.as_ref()).is_none() || app.stem.pending.is_some() {
        return false;
    }
    app.stem.region = Some(*rid);
    set_preset(app, i);
    spawn(app, *rid);
    true
}

/// Apre la finestra per la regione audio selezionata (comando «Separatore stem…»).
pub fn open_selected(app: &mut SonoraApp) {
    let ids = app.selected_region_ids();
    if let [rid] = ids.as_slice() {
        if app.region_ref(*rid).and_then(|r| r.audio.as_ref()).is_some() {
            open(app, *rid);
        }
    }
}

/// Disegna il pannello (finestra di sistema separata) e gestisce Applica/Chiusura.
pub fn window(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(rid) = app.stem.region else { return };
    if app.region_ref(rid).and_then(|r| r.audio.as_ref()).is_none() {
        app.stem.region = None;
        return;
    }
    let name = app.region_ref(rid).map(|r| r.name.clone()).unwrap_or_default();
    let busy = app.stem.pending.is_some();
    let mut apply = false;
    let id = egui::ViewportId::from_hash_of(("stem_splitter", rid));
    let title = format!("{} — {}", tx("Separatore stem", "Stem Splitter"), name);
    let out = crate::oswin::plugin_window(ctx, id, &title, [440.0, 520.0], None, true, None, |ui| {
        ui.horizontal(|ui| {
            ui.label(tx("Preset", "Preset"));
            egui::ComboBox::from_id_salt("stem_preset").width(240.0).selected_text(stems::preset_name(app.stem.preset)).show_ui(ui, |ui| {
                for i in 0..STEM_PRESETS.len() {
                    if crate::theme::sel_label(ui, app.stem.preset == i, stems::preset_name(i)).clicked() {
                        set_preset(app, i);
                    }
                }
            });
        });
        ui.separator();
        ui.label(RichText::new(tx("Stem estratti singolarmente", "Stems extracted individually")).strong());
        for (i, s) in Stem::ALL.iter().enumerate() {
            crate::theme::check_box(ui, &mut app.stem.include[i], s.label());
        }
        // Logic 13: pezzi singoli del kit dallo stem della batteria.
        ui.add_enabled_ui(app.stem.include[Stem::Drums.index()], |ui| {
            crate::theme::check_box(ui, &mut app.stem.kit, tx("Pezzi singoli del kit", "Individual Kit Pieces"));
            if app.stem.kit {
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(18.0);
                    for k in 0..KIT_COUNT {
                        crate::theme::check_box(ui, &mut app.stem.kit_on[k], tx(KIT_PIECES[k].0, KIT_PIECES[k].1));
                    }
                });
            }
        });
        ui.separator();
        // Submix: gli stem non selezionati si combinano qui.
        let unsel: Vec<usize> = (0..STEM_COUNT).filter(|&i| !app.stem.include[i]).collect();
        let in_sub: Vec<usize> = unsel.iter().copied().filter(|&i| !app.stem.sub_skip[i]).collect();
        ui.horizontal(|ui| {
            crate::theme::check_box(ui, &mut app.stem.submix, tx("Submix", "Submix"));
            if in_sub.is_empty() {
                ui.label(RichText::new(tx("nessuno", "none")).color(theme::TEXT_DIM));
            } else {
                let names: Vec<String> = in_sub.iter().map(|&i| Stem::ALL[i].label()).collect();
                ui.label(RichText::new(names.join(", ")).color(theme::TEXT_DIM));
            }
            if !unsel.is_empty() {
                if crate::theme::btn(ui, tx("Altro", "More")).clicked() {
                    app.stem.more = !app.stem.more;
                }
            }
        });
        if app.stem.more {
            for &i in &unsel {
                crate::theme::check_box(ui, &mut app.stem.sub_skip[i], tx("Escludi dal submix: ", "Exclude from submix: ").to_string() + &Stem::ALL[i].label());
            }
        }
        ui.separator();
        // Motore: DSP integrato oppure pesi pubblici di Spleeter (MIT) scelti dall'utente.
        restore_model(app);
        let nn = stems::neural_stems();
        ui.horizontal(|ui| {
            ui.label(tx("Motore", "Engine"));
            let _ = nn;
            let cur = stems::engine().name();
            ui.label(RichText::new(cur).strong());
            if ui.add_enabled(!busy, crate::theme::btnw(ui, tx("Pesi Spleeter…", "Spleeter Weights…"))).clicked() {
                if let Some(dir) = crate::ctlsurf::file_dialog()
                    .set_title(tx("Cartella del modello Spleeter (2stems, 4stems o 5stems)", "Spleeter model folder (2stems, 4stems or 5stems)"))
                    .pick_folder()
                {
                    app.stem.engine_msg = match stems::set_neural_model(Some(&dir)) {
                        Ok(n) => {
                            // La cartella si ricorda tra le sessioni.
                            app.prefs.spleeter_dir = Some(dir.clone());
                            crate::prefs::save(&app.prefs);
                            format!("{} {n} stem", tx("Modello caricato:", "Model loaded:"))
                        }
                        Err(e) => format!("{} {e}", tx("Errore:", "Error:")),
                    };
                }
            }
            if nn > 0 && ui.add_enabled(!busy, crate::theme::btnw(ui, tx("Usa DSP", "Use DSP"))).clicked() {
                let _ = stems::set_neural_model(None);
                app.stem.engine_msg.clear();
                app.prefs.spleeter_dir = None;
                crate::prefs::save(&app.prefs);
            }
        });
        download_ui(app, ui, busy);
        if !app.stem.engine_msg.is_empty() {
            ui.label(RichText::new(&app.stem.engine_msg).size(10.0).color(theme::TEXT_DIM));
        }
        ui.label(RichText::new(tx(
            "Fuori linea. Il DSP integrato è un algoritmo deterministico; con i pesi di Spleeter (MIT, scaricati su richiesta) voce, batteria, basso e, col modello a 5, piano vengono da una rete neurale; la chitarra dal DSP.",
            "Offline. The built-in DSP is a deterministic algorithm; with the Spleeter weights (MIT, downloaded on request) vocals, drums, bass and, with the 5-stem model, piano come from a neural network; guitar from the DSP.",
        )).size(10.0).color(theme::TEXT_DIM));
        ui.separator();
        ui.horizontal(|ui| {
            if ui.add_enabled(!busy, crate::theme::btnw(ui, tx("Applica", "Apply"))).clicked() {
                apply = true;
            }
            if busy {
                ui.spinner();
                ui.label(tx("Elaborazione...", "Processing..."));
            }
        });
        if busy {
            ui.ctx().request_repaint();
        }
        false
    });
    if apply {
        spawn(app, rid);
    } else if out.close && app.stem.pending.is_none() {
        app.stem.region = None;
    }
}

/// Avvia l'elaborazione in background per la regione `rid`.
fn spawn(app: &mut SonoraApp, rid: u64) {
    let Some(file) = app.region_ref(rid).and_then(|r| r.audio.as_ref()).map(|c| c.file) else { return };
    let Some(data) = app.pool.files.get(&file).map(|l| l.data.clone()) else { return };
    let include = app.stem.include;
    let skip = app.stem.sub_skip;
    // Servono gli stem estratti individualmente e quelli esclusi dal submix (per sottrazione),
    // dato che il submix è `originale − inclusi − (non selezionati esclusi)`.
    let mut want = [false; STEM_COUNT];
    for i in 0..STEM_COUNT {
        want[i] = include[i] || skip[i];
    }
    let opts = StemOptions { want, preset: app.stem.preset, detail: 0.5 };
    app.stem.run_kit = (app.stem.kit && include[Stem::Drums.index()]).then_some(app.stem.kit_on);
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(stems::split_stems(&data, &opts));
    });
    app.stem.pending = Some((rid, include, app.stem.submix, skip, rx));
}

/// Chiamata a ogni fotogramma: completa l'elaborazione quando il thread ha finito.
pub fn poll(app: &mut SonoraApp) {
    let Some((rid, include, submix, skip, rx)) = app.stem.pending.take() else { return };
    match rx.try_recv() {
        Ok(stems) => finish(app, rid, &include, submix, &skip, stems),
        Err(std::sync::mpsc::TryRecvError::Empty) => {
            app.stem.pending = Some((rid, include, submix, skip, rx));
            app.status = tx("Separatore stem: elaborazione in corso...", "Stem Splitter: processing...").into();
        }
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
    }
}

/// Crea lo stack di somma con le sottotracce degli stem e silenzia la regione originale.
fn finish(app: &mut SonoraApp, rid: u64, include: &[bool; STEM_COUNT], want_submix: bool, skip: &[bool; STEM_COUNT], stems: StemData) {
    let Some(src) = app.region_ref(rid).cloned() else { return };
    let Some(src_clip) = src.audio.clone() else { return };
    let Some(file) = app.pool.files.get(&src_clip.file).map(|l| l.data.clone()) else { return };
    let Some(src_name) = app.project.tracks.iter().find(|t| t.regions.iter().any(|r| r.id == rid)).map(|t| t.name.clone()) else { return };

    // Stem non selezionati che restano nel submix.
    let sub_stems: Vec<usize> = (0..STEM_COUNT).filter(|&i| !include[i] && !skip[i]).collect();
    // Submix = originale − inclusi − esclusi.
    let make_submix = want_submix && sub_stems.len() >= 2;
    let mut sub = (*file).clone();
    if make_submix {
        for i in 0..STEM_COUNT {
            if include[i] || skip[i] {
                if let Some(s) = stems[i].as_ref() {
                    stems::subtract(&mut sub, s);
                }
            }
        }
    }

    let clip_for = |fid: u64| AudioClip {
        file: fid,
        offset: src_clip.offset,
        frames: src_clip.frames,
        gain_db: src_clip.gain_db,
        stretch: src_clip.stretch,
        follow_tempo: src_clip.follow_tempo,
        smart_tempo: src_clip.smart_tempo,
        ..Default::default()
    };

    let mut new_ids: Vec<u64> = Vec::new();
    // Stem individuali (con «Pezzi singoli del kit» la batteria diventa un traccia per pezzo).
    let kit = app.stem.run_kit.take();
    for i in 0..STEM_COUNT {
        if !include[i] {
            continue;
        }
        let Some(s) = stems[i].as_ref() else { continue };
        if let (Some(on), Stem::Drums) = (kit, Stem::ALL[i]) {
            let pieces = stems::split_kit(s);
            let mut rest: Option<AudioData> = None;
            for (k, piece) in pieces.into_iter().enumerate() {
                if on[k] {
                    let fname = format!("{} - {}", src_name, tx(KIT_PIECES[k].0, KIT_PIECES[k].1));
                    if let Some(fid) = write_and_import(app, piece, &fname) {
                        let tid = new_stem_track(app, &fname, &src, clip_for(fid));
                        new_ids.push(tid);
                    }
                } else {
                    match rest.as_mut() {
                        Some(r) => stems::add(r, &piece),
                        None => rest = Some(piece),
                    }
                }
            }
            // I pezzi deselezionati restano insieme in una traccia «Batteria».
            if let Some(r) = rest {
                let fname = format!("{} - {}", src_name, Stem::ALL[i].label());
                if let Some(fid) = write_and_import(app, r, &fname) {
                    let tid = new_stem_track(app, &fname, &src, clip_for(fid));
                    new_ids.push(tid);
                }
            }
            continue;
        }
        let fname = format!("{} - {}", src_name, Stem::ALL[i].label());
        if let Some(fid) = write_and_import(app, s.clone(), &fname) {
            let tid = new_stem_track(app, &fname, &src, clip_for(fid));
            new_ids.push(tid);
        }
    }
    // Submix.
    if make_submix {
        let fname = format!("{} - {}", src_name, tx("Submix", "Submix"));
        if let Some(fid) = write_and_import(app, sub, &fname) {
            let tid = new_stem_track(app, &fname, &src, clip_for(fid));
            new_ids.push(tid);
        }
    } else if want_submix && sub_stems.len() == 1 {
        // Un solo stem non selezionato: viene estratto con il proprio nome.
        let i = sub_stems[0];
        if let Some(s) = stems[i].as_ref() {
            let fname = format!("{} - {}", src_name, Stem::ALL[i].label());
            if let Some(fid) = write_and_import(app, s.clone(), &fname) {
                let tid = new_stem_track(app, &fname, &src, clip_for(fid));
                new_ids.push(tid);
            }
        }
    }

    // La regione originale viene silenziata.
    if let Some(r) = app.region_mut(rid) {
        r.muted = true;
    }

    // Stack di somma sotto la traccia originale.
    if !new_ids.is_empty() {
        if let Some(main) = app.project.create_stack(&new_ids, StackKind::Summing) {
            if let Some(t) = app.project.track_mut(main) {
                t.name = format!("{} {}", src_name, tx("Stem", "Stems"));
            }
        }
        app.status = engine::tf!("Stem estratti: {} sottotracce", "Extracted stems: {} subtracks", new_ids.len());
    }
    app.stem.region = None;
}

/// Crea una traccia audio con la regione dello stem.
fn new_stem_track(app: &mut SonoraApp, name: &str, src: &Region, clip: AudioClip) -> u64 {
    let tid = app.project.add_track(InstrumentKind::Audio);
    if let Some(t) = app.project.track_mut(tid) {
        t.name = name.to_string();
    }
    let rid_new = app.project.alloc_id();
    let mut r = Region::new(rid_new, name.to_string(), src.start, src.length, Vec::new());
    r.audio = Some(clip);
    if let Some(t) = app.project.track_mut(tid) {
        t.regions.push(r);
    }
    tid
}

/// Scrive lo stem in un file WAV e lo importa; restituisce l'id del file.
fn write_and_import(app: &mut SonoraApp, data: AudioData, name: &str) -> Option<u64> {
    let dir = app
        .project
        .settings
        .recording
        .path
        .clone()
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| crate::audiopool::record_dir(app.path.as_deref()));
    std::fs::create_dir_all(&dir).ok()?;
    let safe: String = name.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
    let mut path = dir.join(format!("{safe}.wav"));
    let mut k = 1;
    while path.exists() {
        path = dir.join(format!("{safe}_{k}.wav"));
        k += 1;
    }
    engine::audiofile::write_audio(&path, &data, engine::RecFileType::Wave, 24, 0).ok()?;
    app.pool.import(&mut app.project, &path).ok().map(|f| f.id)
}
