//! Fase 17 (agente C) — Spatial Audio con Dolby Atmos lato interfaccia: Mix ▸ Dolby Atmos…
//! (abilitazione del progetto e finestra del plug-in Dolby Atmos con il renderer di Sonora:
//! formato di monitoraggio, 3D Object Viewer, letto e oggetti, rendering binaurale, downmix e
//! trim, impostazioni), finestre degli effetti del canale surround master (Guadagno
//! multicanale, Down Mixer, Upmixer, effetti multicanale di `engine::surfx`), File ▸ Esporta ▸
//! Progetto come audio spaziale… e File ▸ Importa ▸ Crea progetto da ADM BWF….

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, RichText, Sense, Stroke, Ui, pos2, vec2};
use engine::lang::tx;
use engine::surfx::{self as sfx, FxChoice, MultiFx, PlugFormat};
use engine::surround::{self as sur, MonitorFormat, Spk, SrcKind, SurFx, SurInsert, SurroundFormat};
use engine::Output;
use std::path::{Path, PathBuf};

const BLUE: Color32 = Color32::from_rgb(0x4a, 0x9e, 0xff);
const RED: Color32 = Color32::from_rgb(0xe8, 0x4a, 0x4a);

/// Tipo di file della finestra "Esporta file audio spaziale come".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    Adm,
    /// Dolby Digital Plus with Dolby Atmos (MP4): profilo Film (448/768 kbit/s) o Musica (768).
    Ddp,
    /// Dolby AC-4 L4 (MP4, 448 kbit/s).
    Ac4,
}

/// Finestra "Esporta file audio spaziale come".
#[derive(Clone, Debug, PartialEq)]
pub struct ExportDlg {
    /// false Progetto, true Selezione.
    pub selection: bool,
    pub kind: ExportKind,
    /// Profilo DD+: false Film, true Musica.
    pub music: bool,
    pub kbps: u32,
    pub also_adm: bool,
}

impl Default for ExportDlg {
    fn default() -> Self {
        ExportDlg { selection: false, kind: ExportKind::Adm, music: true, kbps: 768, also_adm: false }
    }
}

#[derive(Default)]
pub struct SpatialUi {
    pub atmos_open: bool,
    /// Richiesta di abilitare Spatial Audio (Mix ▸ Dolby Atmos… in un progetto non Atmos).
    pub enable_prompt: bool,
    /// Insert del canale surround master aperti (finestre dei plug-in).
    pub fx_open: Vec<usize>,
    pub export: Option<ExportDlg>,
    preset_name: String,
}

// ------------------------------------------------------------------ logica (testata)

/// Abilita Spatial Audio con Dolby Atmos (come Impostazioni progetto ▸ Audio ▸ Spatial Audio).
pub fn enable_atmos(p: &mut engine::Project) {
    sur::set_spatial(p, sur::SpatialAudio::DolbyAtmos);
    ensure_atmos_insert(p);
}

/// Il plug-in Dolby Atmos dev'essere sul canale surround master (non si sceglie dal menu).
pub fn ensure_atmos_insert(p: &mut engine::Project) {
    if p.surround.atmos() && !p.surround.master_inserts.iter().any(|i| i.fx == SurFx::DolbyAtmos) {
        p.surround.master_inserts.push(SurInsert { fx: SurFx::DolbyAtmos, bypass: false });
    }
}

/// Converte le tracce in tracce oggetto (3D Object Panner) o in tracce del letto (Surround).
/// Le tracce surround non possono diventare oggetti. Restituisce quante sono cambiate.
pub fn convert_tracks(p: &mut engine::Project, ids: &[u64], object: bool) -> usize {
    let mut n = 0;
    for &id in ids {
        let Some(t) = p.track(id) else { continue };
        if t.vca || t.folder {
            continue;
        }
        let want = if object { Output::Object } else { Output::Surround };
        if t.output != want && sur::set_output(p, id, want) {
            n += 1;
        }
    }
    n
}

/// Layout del segnale all'ingresso dell'insert `k` del canale surround master.
pub fn layout_at(p: &engine::Project, k: usize) -> Vec<Spk> {
    let mut lay = sur::bed_format(p).speakers().to_vec();
    for ins in p.surround.master_inserts.iter().take(k).filter(|i| !i.bypass) {
        match &ins.fx {
            SurFx::DolbyAtmos if p.surround.atmos() => lay = p.surround.atmos.monitor.layout(),
            SurFx::DownMixer { to, .. } => lay = to.map(|f| f.speakers().to_vec()).unwrap_or_else(|| vec![Spk::L, Spk::R]),
            SurFx::Multi(m) => lay = m.out_layout(&lay),
            _ => {}
        }
    }
    lay
}

/// Formati offerti per un effetto multicanale nello slot `k` (Opzione/Alt-clic: tutti).
pub fn slot_formats(p: &engine::Project, k: usize, c: FxChoice, all: bool) -> Vec<PlugFormat> {
    let lay = layout_at(p, k);
    let strip = match sur::layout_format(&lay) {
        Some(f) => sfx::ChanFmt::Surround(f),
        None if lay.len() == 1 => sfx::ChanFmt::Mono,
        None => sfx::ChanFmt::Stereo,
    };
    let proj = sur::layout_format(&sur::bed_format(p).speakers().to_vec()).unwrap_or(SurroundFormat::F51);
    let proj = if lay.len() > proj.channels() { sur::layout_format(&lay).unwrap_or(proj) } else { proj };
    sfx::formats(c.caps(), strip, proj, true, all)
}

/// Inserisce un effetto multicanale nello slot `k` (o in coda) del canale surround master.
pub fn insert_fx(p: &mut engine::Project, k: Option<usize>, c: FxChoice, fmt: PlugFormat) -> usize {
    let at = k.unwrap_or(p.surround.master_inserts.len()).min(p.surround.master_inserts.len());
    let lay = layout_at(p, at);
    let uid = p.alloc_id();
    let fx = SurFx::Multi(c.make(uid, fmt, &lay));
    if at < p.surround.master_inserts.len() && p.surround.master_inserts[at].fx != SurFx::DolbyAtmos {
        p.surround.master_inserts[at] = SurInsert { fx, bypass: false };
    } else {
        p.surround.master_inserts.insert(at, SurInsert { fx, bypass: false });
    }
    at
}

/// Intervallo dell'esportazione: progetto intero, o la selezione (ciclo, poi dall'inizio della
/// prima regione selezionata alla fine dell'ultima).
pub fn export_range(p: &engine::Project, selection: bool, regions: &[u64]) -> (u64, u64) {
    if selection {
        if p.loop_enabled && p.loop_end > p.loop_start {
            return (p.loop_start, p.loop_end);
        }
        let regs: Vec<(u64, u64)> = p.tracks.iter().flat_map(|t| t.regions.iter().filter(|r| regions.contains(&r.id)).map(move |r| (r.start, p.region_play_end(t, r)))).collect();
        if let (Some(a), Some(b)) = (regs.iter().map(|r| r.0).min(), regs.iter().map(|r| r.1).max()) {
            return (a, b);
        }
    }
    (0, p.song_end.max(p.end_tick()).max(engine::PPQ))
}

/// Esporta il mix Spatial Audio in un master ADM BWF (48 kHz; il formato di monitoraggio non
/// conta: il letto è catturato prima del renderer e gli oggetti restano separati).
pub fn export_adm(p: &engine::Project, path: &Path, start: u64, end: u64, plugins: Vec<(u64, Box<dyn engine::plugin::PluginProcessor>)>, audio: Vec<(u64, std::sync::Arc<engine::AudioData>)>) -> Result<engine::admbwf::AdmFile, String> {
    let sr = 48000;
    let (_, _, cap) = sur::render_surround(p, start, end, false, sr, plugins, audio, true);
    let f = engine::admbwf::from_capture(p, &cap.unwrap_or_default(), sr, start, end);
    engine::admbwf::write(path, &f)?;
    Ok(f)
}

// ------------------------------------------------------------------ agganci

/// Mix ▸ Dolby Atmos…: apre il plug-in Dolby Atmos; in un progetto non Spatial Audio chiede
/// prima di abilitarlo.
pub fn open_dolby_atmos(app: &mut SonoraApp) {
    if app.project.surround.atmos() {
        ensure_atmos_insert(&mut app.project);
        app.spatialui.atmos_open = true;
    } else {
        app.spatialui.enable_prompt = true;
    }
}

/// Clic su uno slot del canale surround master: apre la finestra del plug-in.
pub fn open_master_insert(app: &mut SonoraApp, k: usize) {
    match app.project.surround.master_inserts.get(k).map(|i| &i.fx) {
        Some(SurFx::DolbyAtmos) => app.spatialui.atmos_open = true,
        Some(_) => {
            if !app.spatialui.fx_open.contains(&k) {
                app.spatialui.fx_open.push(k);
            }
        }
        None => {}
    }
}

/// Voci degli effetti multicanale per il menu di uno slot del canale surround master
/// (categoria ▸ effetto ▸ formato; rilasciare sul nome usa il primo formato).
pub fn insert_menu(app: &mut SonoraApp, ui: &mut Ui, k: Option<usize>) {
    let all = ui.input(|i| i.modifiers.alt);
    let slot = k.unwrap_or(app.project.surround.master_inserts.len());
    let mut cats: Vec<&str> = Vec::new();
    for c in FxChoice::ALL {
        if !cats.contains(&c.category()) {
            cats.push(c.category());
        }
    }
    for cat in cats {
        crate::theme::menu_btn(ui, cat, |ui| {
            for c in FxChoice::ALL.into_iter().filter(|c| c.category() == cat) {
                let fm = slot_formats(&app.project, slot, c, all);
                if fm.is_empty() {
                    ui.add_enabled(false, crate::theme::btnw(ui, c.name()));
                    continue;
                }
                let r = crate::theme::menu_btn(ui, c.name(), |ui| {
                    for f in &fm {
                        if crate::theme::btn(ui, f.name()).clicked() {
                            let at = insert_fx(&mut app.project, k, c, *f);
                            open_master_insert(app, at);
                            ui.close();
                        }
                    }
                });
                if r.response.clicked() {
                    let at = insert_fx(&mut app.project, k, c, fm[0]);
                    open_master_insert(app, at);
                    ui.close();
                }
            }
        });
    }
    crate::theme::menu_btn(ui, tx("Utilità", "Utility"), |ui| {
        if crate::theme::btn(ui, tx("Guadagno multicanale", "Multichannel Gain")).clicked() {
            app.project.surround.master_inserts.insert(slot.min(app.project.surround.master_inserts.len()), SurInsert { fx: SurFx::new_gain(), bypass: false });
            open_master_insert(app, slot);
            ui.close();
        }
        let lay = layout_at(&app.project, slot);
        // Il Down Mixer non è disponibile per i formati con canali in alto.
        let dm_ok = !lay.iter().any(|s| s.is_top());
        if ui.add_enabled(dm_ok, crate::theme::btnw(ui, "Down Mixer")).clicked() {
            app.project.surround.master_inserts.insert(slot.min(app.project.surround.master_inserts.len()), SurInsert { fx: SurFx::DownMixer { to: None, lfe: false }, bypass: false });
            open_master_insert(app, slot);
            ui.close();
        }
        if crate::theme::btn(ui, "Upmixer").clicked() {
            app.project.surround.master_inserts.insert(slot.min(app.project.surround.master_inserts.len()), SurInsert { fx: SurFx::Upmixer { center: 0.5, surround: 0.5 }, bypass: false });
            open_master_insert(app, slot);
            ui.close();
        }
    });
}

/// Finestre della fase 17 (agente C).
pub fn show(app: &mut SonoraApp, ctx: &egui::Context) {
    enable_prompt(app, ctx);
    atmos_window(app, ctx);
    fx_windows(app, ctx);
    export_dialog(app, ctx);
}

fn enable_prompt(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.spatialui.enable_prompt {
        return;
    }
    let mut close = false;
    egui::Window::new("Dolby Atmos").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        ui.set_max_width(380.0);
        ui.label(tx(
            "Il plug-in Dolby Atmos richiede un progetto Spatial Audio. Abilitare Spatial Audio con Dolby Atmos? Il formato surround diventa 7.1.2, la frequenza fotogrammi 24 fps e le tracce vanno sul letto surround.",
            "The Dolby Atmos plug-in requires a Spatial Audio project. Enable Spatial Audio with Dolby Atmos? The surround format becomes 7.1.2, the frame rate 24 fps, and the tracks are routed to the surround bed.",
        ));
        ui.label(RichText::new(tx("Suggerimento: salva prima una copia o un'alternativa del progetto.", "Tip: save a copy or a project alternative first.")).size(10.0).color(theme::TEXT_DIM));
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                close = true;
            }
            if ui.add(crate::theme::btnw(ui, RichText::new(tx("Abilita", "Enable")).strong()).fill(theme::ACCENT)).clicked() {
                enable_atmos(&mut app.project);
                app.spatialui.atmos_open = true;
                close = true;
            }
        });
    });
    if close {
        app.spatialui.enable_prompt = false;
    }
}

// ------------------------------------------------------------------ plug-in Dolby Atmos

fn atmos_window(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.spatialui.atmos_open {
        return;
    }
    if !app.project.surround.atmos() {
        app.spatialui.atmos_open = false;
        return;
    }
    let mut open = true;
    egui::Window::new("Dolby Atmos").open(&mut open).resizable(false).default_width(740.0).show(ctx, |ui| {
        let mut a = app.project.surround.atmos.clone();
        ui.horizontal(|ui| {
            atmos_settings_menu(app, ui, &mut a);
            ui.separator();
            ui.label(RichText::new(tx("Formato di monitoraggio", "Monitoring Format")).color(theme::TEXT_DIM));
            egui::ComboBox::from_id_salt("atmos_mon").selected_text(a.monitor.name()).width(210.0).show_ui(ui, |ui| {
                ui.label(RichText::new(tx("Binaurale", "Binaural")).size(10.0).color(theme::TEXT_DIM));
                crate::theme::sel_value(ui, &mut a.monitor, MonitorFormat::Binaural, MonitorFormat::Binaural.name());
                ui.separator();
                ui.label(RichText::new(tx("Altoparlanti dedicati", "Dedicated Speakers")).size(10.0).color(theme::TEXT_DIM));
                for m in MonitorFormat::ALL.iter().filter(|m| m.group() == 1) {
                    crate::theme::sel_value(ui, &mut a.monitor, *m, m.name());
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::theme::sel_label(ui, a.list_shown, "☰").on_hover_text(tx("Mostra/nascondi la lista", "Show/hide the list")).clicked() {
                    a.list_shown = !a.list_shown;
                }
            });
        });
        let sr = app.project.settings.sample_rate;
        if sr != 48000 && sr != 96000 {
            ui.label(RichText::new(engine::tf!("Il renderer lavora a 48 o 96 kHz: il progetto a {} Hz viene convertito in tempo reale.", "The renderer works at 48 or 96 kHz: the {} Hz project is converted in real time.", sr)).size(10.0).color(theme::TEXT_DIM));
        }
        ui.separator();
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| object_viewer(app, ui, &mut a));
            if a.list_shown {
                ui.separator();
                ui.vertical(|ui| {
                    ui.set_width(340.0);
                    ui.horizontal(|ui| {
                        crate::theme::sel_value(ui, &mut a.pane, 0, tx("Letto e oggetti", "Bed and Objects"));
                        crate::theme::sel_value(ui, &mut a.pane, 1, tx("Rendering binaurale", "Binaural Render"));
                        crate::theme::sel_value(ui, &mut a.pane, 2, tx("Downmix e trim", "Downmix & Trim"));
                    });
                    ui.separator();
                    match a.pane {
                        0 | 1 => bed_objects(app, ui, &mut a),
                        _ => downmix_trim(ui, &mut a),
                    }
                });
            }
        });
        if a != app.project.surround.atmos {
            app.project.surround.atmos = a;
        }
    });
    if app.playing() {
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
    app.spatialui.atmos_open = open;
}

fn atmos_settings_menu(app: &mut SonoraApp, ui: &mut Ui, a: &mut sur::AtmosSettings) {
    let r = crate::theme::btn(ui, tx("Impostazioni ▾", "Settings ▾"));
    egui::Popup::menu(&r).show(|ui| {
        if crate::theme::btn(ui, tx("Ripristina impostazione", "Reset Setting")).clicked() {
            // Le preferenze di vista restano; tornano i valori di monitoraggio, downmix e trim.
            let d = sur::AtmosSettings::default();
            *a = sur::AtmosSettings { list_shown: a.list_shown, pane: a.pane, view: a.view, yaw: a.yaw, pitch: a.pitch, selected: a.selected.clone(), ..d };
            ui.close();
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut app.spatialui.preset_name).desired_width(120.0).hint_text(tx("Nome", "Name")));
            if ui.add_enabled(!app.spatialui.preset_name.trim().is_empty(), crate::theme::btnw(ui, tx("Salva come…", "Save As…"))).clicked() {
                let n = app.spatialui.preset_name.trim().to_string();
                app.project.surround.atmos_presets.retain(|p| p.0 != n);
                app.project.surround.atmos_presets.push((n, a.clone()));
                app.spatialui.preset_name.clear();
                ui.close();
            }
        });
        let presets = app.project.surround.atmos_presets.clone();
        if !presets.is_empty() {
            ui.separator();
        }
        for (n, s) in presets {
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, &n).clicked() {
                    *a = s;
                    ui.close();
                }
                if ui.small_button("×").on_hover_text(tx("Elimina", "Delete")).clicked() {
                    app.project.surround.atmos_presets.retain(|p| p.0 != n);
                }
            });
        }
    });
}

/// 3D Object Viewer: stanza tridimensionale con la testa al centro e gli oggetti in riproduzione.
fn object_viewer(app: &mut SonoraApp, ui: &mut Ui, a: &mut sur::AtmosSettings) {
    // Rotazioni predefinite (yaw, pitch): davanti, alto, destra, sinistra, dietro, 3D.
    const VIEWS: [(f32, f32); 6] = [(0.0, 15.0), (0.0, 89.0), (90.0, 10.0), (-90.0, 10.0), (180.0, 15.0), (35.0, 30.0)];
    if (a.view as usize) < 6 {
        let (y, p) = VIEWS[a.view as usize];
        a.yaw = y;
        a.pitch = p;
    }
    let (rect, resp) = ui.allocate_exact_size(vec2(360.0, 300.0), Sense::drag());
    if resp.dragged() {
        // Il trascinamento seleziona Personalizzata.
        a.view = 6;
        a.yaw += resp.drag_delta().x * 0.5;
        a.pitch = (a.pitch + resp.drag_delta().y * 0.5).clamp(-10.0, 89.0);
    }
    let p = ui.painter_at(rect);
    p.rect_filled(rect, CornerRadius::same(4), Color32::from_gray(16));
    let (yaw, pitch) = (a.yaw.to_radians(), a.pitch.to_radians());
    let c = rect.center();
    let scale = 95.0;
    let proj = |v: [f32; 3]| -> (Pos2, f32) { project3(v, yaw, pitch, c, scale) };
    let corners: Vec<[f32; 3]> = (0..8).map(|i| [if i & 1 == 0 { -1.0 } else { 1.0 }, if i & 2 == 0 { -1.0 } else { 1.0 }, if i & 4 == 0 { 0.0 } else { 1.0 }]).collect();
    for i in 0..8usize {
        for b in [1usize, 2, 4] {
            let j = i | b;
            if j != i {
                let col = if i & 4 == 0 && j & 4 == 0 { Color32::from_gray(90) } else { Color32::from_gray(50) };
                p.line_segment([proj(corners[i]).0, proj(corners[j]).0], Stroke::new(1.0, col));
            }
        }
    }
    // Davanti: indicatore dello schermo; al centro la testa dell'ascoltatore (naso in avanti).
    p.line_segment([proj([-0.5, 1.0, 0.0]).0, proj([0.5, 1.0, 0.0]).0], Stroke::new(2.0, Color32::from_gray(140)));
    let (hp, hk) = proj([0.0, 0.0, 0.0]);
    p.circle_stroke(hp, 9.0 * hk, Stroke::new(1.2, theme::TEXT));
    p.circle_filled(proj([0.0, 0.12, 0.0]).0, 2.0 * hk, theme::TEXT);
    // Oggetti (solo le tracce oggetto; il letto non è mostrato). Blu solo se suona; bianco se
    // selezionato (visibile anche in silenzio); alone con Size > 0.
    let sh = app.audio.shared.clone();
    let playing = app.playing();
    for (ti, t) in app.project.tracks.iter().enumerate().filter(|(_, t)| t.output == Output::Object) {
        let stereo = sur::source_kind(t) == SrcKind::Stereo;
        let sel = a.selected.contains(&t.id);
        for k in 0..if stereo { 2 } else { 1 } {
            let (pos, size, lv) = if playing { sh.surround.object(ti, k) } else { (t.surround.object_points(stereo)[k], t.surround.obj.size, 0.0) };
            if lv < 1e-4 && !sel {
                continue;
            }
            let (pp, kk) = proj(pos);
            if size > 0.01 {
                p.circle_filled(pp, (6.0 + size * 30.0) * kk, Color32::from_rgba_unmultiplied(0x4a, 0x9e, 0xff, 50));
            }
            p.circle_filled(pp, 6.0 * kk, if sel { Color32::WHITE } else { BLUE });
        }
    }
    ui.horizontal(|ui| {
        for (k, l) in [tx("Davanti", "Front"), tx("Alto", "Top"), tx("Destra", "Right"), tx("Sinistra", "Left"), tx("Dietro", "Back"), "3D"].iter().enumerate() {
            if crate::theme::sel_label(ui, a.view == k as u8, *l).clicked() {
                a.view = k as u8;
            }
        }
        if crate::theme::sel_label(ui, a.view == 6, tx("Personalizzata", "Custom")).clicked() {
            a.view = 6;
        }
    });
}

/// Proiezione prospettica della stanza (x destra, y avanti, z su 0…1).
pub fn project3(v: [f32; 3], yaw: f32, pitch: f32, c: Pos2, scale: f32) -> (Pos2, f32) {
    let (x, y, z) = (v[0], v[1], v[2] * 1.4 - 0.7);
    let xr = x * yaw.cos() - y * yaw.sin();
    let yr = x * yaw.sin() + y * yaw.cos();
    let zr = z * pitch.cos() + yr * pitch.sin();
    let depth = yr * pitch.cos() - z * pitch.sin();
    let k = 3.2 / (3.2 + depth);
    (pos2(c.x + xr * scale * k, c.y - zr * scale * k), k)
}

fn bin_combo(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, m: &mut sur::BinauralMode, enabled: bool) {
    ui.add_enabled_ui(enabled, |ui| {
        egui::ComboBox::from_id_salt(id).selected_text(m.name()).width(64.0).show_ui(ui, |ui| {
            for b in sur::BinauralMode::ALL {
                crate::theme::sel_value(ui, m, b, b.name());
            }
        });
    });
}

fn bed_objects(app: &mut SonoraApp, ui: &mut Ui, a: &mut sur::AtmosSettings) {
    let binaural_pane = a.pane == 1;
    // Le modalità di rendering binaurale valgono solo con il renderer binaurale.
    let bin_on = a.monitor == MonitorFormat::Binaural;
    let fmt = sur::bed_format(&app.project);
    if a.bed_binaural.len() < sur::NSPK {
        a.bed_binaural.resize(sur::NSPK, sur::BinauralMode::Mid);
    }
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(130.0);
            ui.label(RichText::new(tx("Letto surround", "Surround Bed")).strong());
            for s in fmt.speakers() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(s.label()).monospace());
                    if binaural_pane {
                        let mut m = a.bed_mode(*s);
                        // LFE: sempre Off, non modificabile.
                        bin_combo(ui, ("bed_bin", s.idx()), &mut m, bin_on && *s != Spk::Lfe);
                        if *s != Spk::Lfe {
                            a.bed_binaural[s.idx()] = m;
                        }
                    }
                });
            }
        });
        ui.vertical(|ui| {
            ui.label(RichText::new(tx("Oggetti 3D", "3D Objects")).strong());
            egui::ScrollArea::vertical().max_height(250.0).show(ui, |ui| {
                let ids: Vec<(usize, u64, String, bool)> = app.project.tracks.iter().enumerate().filter(|(_, t)| t.output == Output::Object).map(|(i, t)| (i, t.id, t.name.clone(), sur::source_kind(t) == SrcKind::Stereo)).collect();
                for (i, id, name, stereo) in ids {
                    ui.horizontal(|ui| {
                        let sel = a.selected.contains(&id);
                        // Simbolo: cerchio (mono) o doppio cerchio (stereo).
                        let (r, _) = ui.allocate_exact_size(vec2(18.0, 12.0), Sense::hover());
                        let col = if sel { Color32::WHITE } else { theme::TEXT_DIM };
                        if stereo {
                            ui.painter().circle_stroke(r.center() - vec2(3.0, 0.0), 4.0, Stroke::new(1.0, col));
                            ui.painter().circle_stroke(r.center() + vec2(3.0, 0.0), 4.0, Stroke::new(1.0, col));
                        } else {
                            ui.painter().circle_stroke(r.center(), 4.0, Stroke::new(1.0, col));
                        }
                        if ui.add(egui::Label::new(RichText::new(&name).color(col)).sense(Sense::click())).clicked() {
                            if sel {
                                a.selected.retain(|x| *x != id);
                            } else {
                                a.selected.push(id);
                            }
                        }
                        if binaural_pane {
                            let mut m = app.project.tracks[i].surround.binaural;
                            bin_combo(ui, ("obj_bin", id), &mut m, bin_on);
                            if m != app.project.tracks[i].surround.binaural {
                                app.project.tracks[i].surround.binaural = m;
                            }
                        }
                    });
                }
            });
            ui.separator();
            let used = sur::object_count(&app.project);
            let txt = engine::tf!("Canali oggetto in ingresso: {} / {}", "Input Object Channels: {} / {}", used, sur::MAX_OBJECTS);
            ui.label(if used > sur::MAX_OBJECTS { RichText::new(txt).color(RED) } else { RichText::new(txt) });
        });
    });
    if binaural_pane && !bin_on {
        ui.label(RichText::new(tx("Le modalità di rendering binaurale sono attive solo con il formato di monitoraggio binaurale.", "Binaural render modes are active only with the binaural monitoring format.")).size(10.0).color(theme::TEXT_DIM));
    }
    if !binaural_pane {
        // Assegnazione delle tracce selezionate (come dal menu Uscita del channel strip).
        ui.separator();
        let mut ids = app.track_sel.clone();
        if ids.is_empty() {
            ids.extend(app.selected_track);
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(tx("Tracce selezionate:", "Selected tracks:")).color(theme::TEXT_DIM));
            if ui.add_enabled(!ids.is_empty(), crate::theme::btnw(ui, tx("Rendi oggetti", "Make Objects"))).on_hover_text(tx("Uscita ▸ 3D Object Panner", "Output ▸ 3D Object Panner")).clicked() {
                let n = convert_tracks(&mut app.project, &ids, true);
                app.status = engine::tf!("{} tracce convertite in tracce oggetto", "{} tracks changed to object tracks", n);
            }
            if ui.add_enabled(!ids.is_empty(), crate::theme::btnw(ui, tx("Rendi letto", "Make Bed"))).on_hover_text(tx("Uscita ▸ Surround", "Output ▸ Surround")).clicked() {
                let n = convert_tracks(&mut app.project, &ids, false);
                app.status = engine::tf!("{} tracce convertite in tracce del letto", "{} tracks changed to bed tracks", n);
            }
        });
    }
}

fn db_text(v: f64) -> String {
    if v <= sur::MINUS_INF_DB as f64 + 0.01 { "-∞ dB".into() } else { format!("{v:.1} dB") }
}

fn downmix_trim(ui: &mut Ui, a: &mut sur::AtmosSettings) {
    ui.label(RichText::new(tx("Controlli di downmix", "Downmix Controls")).strong());
    egui::Grid::new("dmx").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label(tx("5.1 e 5.1.x", "5.1 and 5.1.x"));
        egui::ComboBox::from_id_salt("dm51").selected_text(a.downmix51.name()).width(210.0).show_ui(ui, |ui| {
            for d in sur::Downmix51::ALL {
                crate::theme::sel_value(ui, &mut a.downmix51, d, d.name());
            }
        });
        ui.end_row();
        ui.label(tx("Da 5.1 a 2.0", "5.1 to 2.0"));
        egui::ComboBox::from_id_salt("dm20").selected_text(a.downmix20.name()).width(210.0).show_ui(ui, |ui| {
            for d in sur::Downmix20::ALL {
                crate::theme::sel_value(ui, &mut a.downmix20, d, d.name());
            }
        });
        ui.end_row();
    });
    ui.separator();
    ui.label(RichText::new(tx("Controlli di trim", "Trim Controls")).strong());
    ui.horizontal(|ui| {
        for (k, n) in sur::trim_layout_names().iter().enumerate() {
            crate::theme::sel_value(ui, &mut a.trim_sel, k as u8, *n);
        }
    });
    let k = a.trim_sel.min(4) as usize;
    let mut t = a.trims[k];
    ui.horizontal(|ui| {
        ui.label(tx("Modalità", "Mode"));
        egui::ComboBox::from_id_salt("trim_mode").selected_text(if t.manual { tx("Manuale", "Manual") } else { tx("Automatico", "Automatic") }).show_ui(ui, |ui| {
            if crate::theme::sel_label(ui, !t.manual, tx("Automatico", "Automatic")).clicked() {
                t.manual = false;
            }
            if crate::theme::sel_label(ui, t.manual, tx("Manuale", "Manual")).clicked() && !t.manual {
                // Si parte dai valori automatici.
                t = sur::auto_trim(k);
                t.manual = true;
            }
        });
    });
    // In automatico i cursori sono disattivati e mostrano i valori predefiniti.
    let mut shown = if t.manual { t } else { sur::auto_trim(k) };
    ui.add_enabled_ui(t.manual, |ui| {
        ui.label(RichText::new(tx("Trim", "Trims")).color(theme::TEXT_DIM));
        ui.add(egui::Slider::new(&mut shown.surround_db, sur::MINUS_INF_DB..=0.0).text(tx("Surround", "Surround")).custom_formatter(|v, _| db_text(v)));
        ui.add(egui::Slider::new(&mut shown.height_db, sur::MINUS_INF_DB..=0.0).text(tx("Altezza", "Height")).custom_formatter(|v, _| db_text(v)));
        ui.label(RichText::new(tx("Bilanciamento davanti/dietro", "Front/Back Balance")).color(theme::TEXT_DIM));
        ui.add(egui::Slider::new(&mut shown.overhead, -100.0..=100.0).text(tx("Sopra la testa", "Overhead")).suffix(" %"));
        ui.add(egui::Slider::new(&mut shown.listener, -100.0..=100.0).text(tx("Piano dell'ascoltatore", "Listener plane")).suffix(" %"));
    });
    if t.manual {
        t = shown;
        t.manual = true;
    }
    a.trims[k] = t;
    ui.label(RichText::new(tx("I trim si applicano prima del downmix e non hanno effetto sui formati binaurali.", "Trims are applied before the downmix and have no effect on binaural formats.")).size(10.0).color(theme::TEXT_DIM));
}

// ------------------------------------------------------------------ effetti del master surround

fn fx_windows(app: &mut SonoraApp, ctx: &egui::Context) {
    let list = app.spatialui.fx_open.clone();
    let mut keep = Vec::new();
    for k in list {
        let Some(ins) = app.project.surround.master_inserts.get(k).cloned() else { continue };
        if ins.fx == SurFx::DolbyAtmos {
            app.spatialui.atmos_open = true;
            continue;
        }
        let lay = layout_at(&app.project, k);
        let mut fx = ins.fx.clone();
        let fx_name = fx.name().to_string();
        let mut bypass = ins.bypass;
        let mut remove = false;
        let id = egui::ViewportId::from_hash_of(("surfx_win", k));
        let out = crate::oswin::plugin_window(ctx, id, &fx_name, [360.0, 460.0], None, false, None, |ui| {
            ui.horizontal(|ui| {
                let mut on = !bypass;
                if ui.toggle_value(&mut on, "●").on_hover_text(tx("Attiva/bypass", "On/Bypass")).changed() {
                    bypass = !on;
                }
                ui.label(RichText::new(layout_name(&lay)).color(theme::TEXT_DIM));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(tx("Nessun plug-in", "No Plug-in")).clicked() {
                        remove = true;
                    }
                });
            });
            ui.separator();
            fx_body(ui, &mut fx, &lay, k);
            remove
        });
        if remove {
            app.project.surround.master_inserts.remove(k);
            // Gli indici degli altri insert aperti scalano.
            keep.retain(|x| *x != k);
            for x in keep.iter_mut().chain(app.spatialui.fx_open.iter_mut()) {
                if *x > k {
                    *x -= 1;
                }
            }
            continue;
        }
        let slot = &mut app.project.surround.master_inserts[k];
        if fx != slot.fx {
            slot.fx = fx;
        }
        slot.bypass = bypass;
        if !out.close {
            keep.push(k);
        }
    }
    if !keep.is_empty() {
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }
    app.spatialui.fx_open = keep;
}

fn layout_name(lay: &[Spk]) -> String {
    match sur::layout_format(lay) {
        Some(f) => f.short().into(),
        None if lay.len() == 2 => "Stereo".into(),
        None if lay.len() == 1 => "Mono".into(),
        None => format!("{} ch", lay.len()),
    }
}

fn ordered(lay: &[Spk]) -> Vec<Spk> {
    match sur::layout_format(lay) {
        Some(f) => f.table_order(),
        None => lay.to_vec(),
    }
}

fn fx_body(ui: &mut Ui, fx: &mut SurFx, lay: &[Spk], k: usize) {
    match fx {
        SurFx::Gain { db, mute, invert, master_db } => {
            if db.len() < sur::NSPK {
                db.resize(sur::NSPK, 0.0);
            }
            egui::Grid::new(("mcg", k)).num_columns(4).spacing([8.0, 4.0]).show(ui, |ui| {
                for s in ordered(lay) {
                    let i = s.idx();
                    ui.label(RichText::new(s.label()).monospace());
                    ui.add(egui::Slider::new(&mut db[i], -30.0..=30.0).suffix(" dB"));
                    let mut m = *mute & (1 << i) != 0;
                    if ui.toggle_value(&mut m, "M").on_hover_text(tx("Muto", "Mute")).changed() {
                        *mute ^= 1 << i;
                    }
                    let mut ph = *invert & (1 << i) != 0;
                    if ui.toggle_value(&mut ph, "Ø").on_hover_text(tx("Inverti fase", "Phase Invert")).changed() {
                        *invert ^= 1 << i;
                    }
                    ui.end_row();
                }
                ui.label(RichText::new("Master").strong());
                ui.add(egui::Slider::new(master_db, -30.0..=30.0).suffix(" dB"));
                ui.end_row();
            });
        }
        SurFx::DownMixer { to, lfe } => {
            egui::ComboBox::from_label(tx("Formato d'uscita", "Output Format")).selected_text(to.map(|f| f.short()).unwrap_or("Stereo")).show_ui(ui, |ui| {
                crate::theme::sel_value(ui, to, None, "Stereo");
                for f in SurroundFormat::ALL.iter().filter(|f| !f.has_height() && f.channels() < lay.len()) {
                    crate::theme::sel_value(ui, to, Some(*f), f.short());
                }
            });
            crate::theme::check_box(ui, lfe, tx("Mantieni LFE", "Keep LFE"));
        }
        SurFx::Upmixer { center, surround } => {
            ui.add(egui::Slider::new(center, 0.0..=1.0).text(tx("Centrale", "Center")));
            ui.add(egui::Slider::new(surround, 0.0..=1.0).text(tx("Surround", "Surround")));
        }
        SurFx::DolbyAtmos => {}
        SurFx::Multi(m) => multi_body(ui, m, lay, k),
    }
}

fn group_combo(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, g: u8, letters: usize) -> Option<u8> {
    let mut v = g;
    egui::ComboBox::from_id_salt(id).selected_text(sfx::GROUPS[g as usize % sfx::GROUPS.len()]).width(36.0).show_ui(ui, |ui| {
        for (i, l) in sfx::GROUPS.iter().take(letters + 1).enumerate() {
            crate::theme::sel_value(ui, &mut v, i as u8, *l);
        }
    });
    (v != g).then_some(v)
}

fn multi_body(ui: &mut Ui, m: &mut MultiFx, lay: &[Spk], k: usize) {
    match m {
        MultiFx::MultiMono { kind, cfg, .. } => {
            let d = kind.defaults();
            let panes = cfg.panes(lay);
            // Intestazione estesa: pulsanti di canale, Couple, Configurazione.
            ui.horizontal_wrapped(|ui| {
                for (i, p) in panes.iter().enumerate() {
                    if crate::theme::sel_label(ui, !cfg.config && cfg.pane as usize == i, cfg.pane_label(p, lay)).clicked() {
                        cfg.pane = i as u8;
                        cfg.config = false;
                    }
                }
                ui.separator();
                ui.toggle_value(&mut cfg.couple, "Couple").on_hover_text(tx("Le modifiche valgono per tutte le istanze", "Changes apply to all instances"));
                ui.toggle_value(&mut cfg.config, "⚙").on_hover_text(tx("Configurazione", "Configuration"));
            });
            ui.separator();
            if cfg.config {
                ui.label(RichText::new(tx("Collega le istanze ai gruppi A–E; ● grigio esclude il canale (e il suo gruppo).", "Link instances to groups A–E; a gray ● exempts the channel (and its group).")).size(10.0).color(theme::TEXT_DIM));
                egui::Grid::new(("mm_cfg", k)).num_columns(3).spacing([8.0, 4.0]).show(ui, |ui| {
                    for s in ordered(lay) {
                        ui.label(RichText::new(s.label()).monospace());
                        if let Some(g) = group_combo(ui, ("mm_link", k, s.idx()), cfg.link[s.idx()], 5) {
                            cfg.set_link(s, g, lay, d);
                        }
                        let on = cfg.is_on(s);
                        if ui.add(crate::theme::btnw(ui, RichText::new("●").color(if on { BLUE } else { theme::TEXT_DIM }))).clicked() {
                            cfg.toggle_on(s, lay);
                        }
                        ui.end_row();
                    }
                });
            } else if let Some(pane) = panes.get(cfg.pane as usize).or(panes.first()).cloned() {
                let old = cfg.pane_values(&pane, d);
                let mut new = old;
                let pd = kind.params();
                for (j, p) in pd.iter().enumerate() {
                    let label = if engine::lang::english() { p.1 } else { p.0 };
                    if p.2 == 0.0 && p.3 == 1.0 && p.5.is_empty() && (label.contains("pass") || label.contains("Pass")) {
                        let mut b = new[j] >= 0.5;
                        if crate::theme::check_box(ui, &mut b, label).changed() {
                            new[j] = if b { 1.0 } else { 0.0 };
                        }
                    } else {
                        let mut sl = egui::Slider::new(&mut new[j], p.2..=p.3).text(label).suffix(format!(" {}", p.5));
                        if p.5 == "Hz" || p.5 == "ms" {
                            sl = sl.logarithmic(true);
                        }
                        ui.add(sl);
                    }
                }
                if new != old {
                    cfg.edit(&pane, lay, old, new, d);
                }
            }
        }
        MultiFx::SurroundCompressor { uid, p, fmt } => {
            let uid = *uid;
            let rd = sfx::reading(uid);
            if let Some(f) = fmt {
                ui.label(RichText::new(engine::tf!("Formato del plug-in {} (down/upmix automatico)", "Plug-in format {} (automatic down/upmix)", f.short())).size(10.0).color(theme::TEXT_DIM));
            }
            let plug: Vec<Spk> = fmt.map(|f| f.speakers().to_vec()).unwrap_or_else(|| lay.to_vec());
            // Link: circuito, gruppi, bypass, rilevamento.
            ui.horizontal(|ui| {
                ui.label(tx("Tipo di circuito", "Circuit Type"));
                egui::ComboBox::from_id_salt(("sc_circ", uid)).selected_text(sfx::CIRCUITS[p.circuit as usize % 6]).show_ui(ui, |ui| {
                    for (i, c) in sfx::CIRCUITS.iter().enumerate() {
                        crate::theme::sel_value(ui, &mut p.circuit, i as u8, *c);
                    }
                });
                ui.label(tx("Rilevamento", "Detection"));
                egui::ComboBox::from_id_salt(("sc_det", uid)).selected_text(if p.sum { "Sum" } else { "Max" }).show_ui(ui, |ui| {
                    crate::theme::sel_value(ui, &mut p.sum, false, "Max");
                    crate::theme::sel_value(ui, &mut p.sum, true, "Sum");
                });
            });
            let unlink = ui.input(|i| i.modifiers.command && i.modifiers.alt);
            egui::Grid::new(("sc_ch", uid)).num_columns(6).spacing([6.0, 3.0]).show(ui, |ui| {
                ui.label("");
                ui.label(RichText::new(tx("Gruppo", "Group")).size(10.0).color(theme::TEXT_DIM));
                ui.label("");
                ui.label(RichText::new(tx("Soglia", "Threshold")).size(10.0).color(theme::TEXT_DIM));
                ui.label(RichText::new(tx("Uscita", "Output")).size(10.0).color(theme::TEXT_DIM));
                ui.label(RichText::new("GR").size(10.0).color(theme::TEXT_DIM));
                ui.end_row();
                for s in ordered(&plug) {
                    let i = s.idx();
                    ui.label(RichText::new(s.label()).monospace());
                    if let Some(g) = group_combo(ui, ("sc_g", uid, i), p.group[i], 3) {
                        p.group[i] = g;
                    }
                    let by = p.bypassed(s);
                    if ui.add(crate::theme::btnw(ui, RichText::new("●").color(if by { theme::TEXT_DIM } else { BLUE }))).on_hover_text(tx("Bypass del canale (o del gruppo)", "Bypass channel (or group)")).clicked() {
                        p.toggle_bypass(s);
                    }
                    let mut t = p.thr[i];
                    if ui.add(egui::Slider::new(&mut t, -60.0..=0.0).suffix(" dB")).changed() {
                        p.set_thr(s, t, unlink);
                    }
                    let mut o = p.out[i];
                    if ui.add(egui::Slider::new(&mut o, -30.0..=30.0).suffix(" dB")).changed() {
                        p.set_out(s, o, unlink);
                    }
                    let gr = rd.as_ref().map(|r| r.gr[i]).unwrap_or(0.0);
                    ui.label(RichText::new(format!("{gr:.1}")).monospace());
                    ui.end_row();
                }
            });
            ui.separator();
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(tx("Principale", "Main")).strong());
                    comp_section(ui, &mut p.main, ("sc_main", uid));
                });
                if plug.contains(&Spk::Lfe) {
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.label(RichText::new("LFE").strong());
                        comp_section(ui, &mut p.lfe, ("sc_lfe", uid));
                    });
                }
            });
        }
        MultiFx::LevelMeter { uid } => {
            let uid = *uid;
            let r = sfx::reading(uid).unwrap_or_default();
            let lay2 = if r.layout.is_empty() { lay.to_vec() } else { r.layout.clone() };
            let resp = level_bars(ui, &lay2, &r);
            if resp.clicked() {
                sfx::reset(uid);
            }
            ui.label(RichText::new(tx("Clic sui misuratori per azzerare. Nessun canale deve superare −1 dBTP.", "Click the meters to reset. No channel should exceed −1 dBTP.")).size(10.0).color(theme::TEXT_DIM));
        }
        MultiFx::LoudnessMeter { uid } => {
            let uid = *uid;
            let r = sfx::reading(uid).unwrap_or_default();
            let f = |v: f32| if v <= -70.0 { "--".to_string() } else { format!("{v:.1}") };
            egui::Grid::new(("lm", uid)).num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                ui.label("M (LUFS)");
                ui.label(RichText::new(f(r.momentary)).monospace().size(16.0));
                ui.end_row();
                ui.label("S (LUFS)");
                ui.label(RichText::new(f(r.short_term)).monospace().size(16.0));
                ui.end_row();
                ui.label("I (LUFS)");
                let hot = r.integrated > -18.0;
                ui.label(RichText::new(f(r.integrated)).monospace().size(20.0).color(if hot { RED } else { theme::TEXT }));
                ui.end_row();
                ui.label("LRA (LU)");
                ui.label(RichText::new(format!("{:.1}", r.range)).monospace());
                ui.end_row();
                let tp = r.max_tp.iter().fold(0f32, |a, v| a.max(*v));
                ui.label(tx("True peak max", "True Peak Max"));
                ui.label(RichText::new(if tp > 0.0 { format!("{:.1} dBTP", 20.0 * tp.log10()) } else { "--".into() }).monospace().color(if tp > engine::db_to_gain(-1.0) { RED } else { theme::TEXT }));
                ui.end_row();
            });
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Azzera", "Reset")).clicked() {
                    sfx::reset(uid);
                }
            });
            ui.label(RichText::new(tx("Un mix Dolby Atmos non deve superare −18 LUFS integrati (misura con il formato di monitoraggio 5.1).", "A Dolby Atmos mix should not exceed −18 LUFS integrated (measure with the 5.1 monitoring format).")).size(10.0).color(theme::TEXT_DIM));
        }
        MultiFx::SpatialMonitor { mode, .. } => {
            ui.label(tx("Formato di monitoraggio", "Monitoring Format"));
            ui.horizontal(|ui| {
                crate::theme::sel_value(ui, mode, 0, tx("Binaurale – Musica", "Binaural – Music"));
                crate::theme::sel_value(ui, mode, 1, tx("Binaurale – Film", "Binaural – Movie"));
            });
            ui.label(RichText::new(tx("Ascolta il mix surround in cuffia con il renderer binaurale di Sonora. Inseriscilo nell'ultimo slot del canale surround master.", "Listen to the surround mix on headphones with the Sonora binaural renderer. Insert it in the last slot of the surround master channel strip.")).size(10.0).color(theme::TEXT_DIM));
        }
    }
}

fn comp_section(ui: &mut Ui, s: &mut sfx::CompSection, id: (&str, u64)) {
    ui.push_id(id, |ui| {
        ui.add(egui::Slider::new(&mut s.ratio, 1.0..=20.0).text(tx("Rapporto", "Ratio")).suffix(":1"));
        ui.add(egui::Slider::new(&mut s.knee, 0.0..=1.0).text("Knee"));
        ui.add(egui::Slider::new(&mut s.attack, 0.1..=200.0).logarithmic(true).text(tx("Attacco", "Attack")).suffix(" ms"));
        ui.add(egui::Slider::new(&mut s.release, 5.0..=2000.0).logarithmic(true).text(tx("Rilascio", "Release")).suffix(" ms"));
        ui.horizontal(|ui| {
            ui.toggle_value(&mut s.auto, "Auto");
            ui.toggle_value(&mut s.limiter, tx("Limitatore", "Limiter"));
        });
        ui.add_enabled(s.limiter, egui::Slider::new(&mut s.lim_db, -30.0..=0.0).text(tx("Soglia", "Threshold")).suffix(" dB"));
    });
}

fn level_bars(ui: &mut Ui, lay: &[Spk], r: &sfx::Reading) -> egui::Response {
    let chans = ordered(lay);
    let w = (chans.len() as f32 * 26.0).max(120.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 190.0), Sense::click());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, CornerRadius::same(3), Color32::from_gray(14));
    let to_y = |db: f32| {
        let t = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
        rect.bottom() - 30.0 - t * (rect.height() - 46.0)
    };
    for (j, s) in chans.iter().enumerate() {
        let x0 = rect.left() + 4.0 + j as f32 * 26.0;
        let i = s.idx();
        let lv = 20.0 * r.peak[i].max(1e-6).log10();
        let tp = 20.0 * r.max_tp[i].max(1e-6).log10();
        let col = if lv > -1.0 { RED } else if lv > -12.0 { Color32::from_rgb(0xe0, 0xc0, 0x40) } else { Color32::from_rgb(0x52, 0xd2, 0x6a) };
        p.rect_filled(egui::Rect::from_min_max(pos2(x0, to_y(lv)), pos2(x0 + 18.0, to_y(-60.0))), CornerRadius::ZERO, col);
        p.line_segment([pos2(x0, to_y(tp)), pos2(x0 + 18.0, to_y(tp))], Stroke::new(1.5, Color32::WHITE));
        p.text(pos2(x0 + 9.0, rect.bottom() - 22.0), Align2::CENTER_CENTER, s.label(), egui::FontId::monospace(9.0), theme::TEXT_DIM);
        let tps = if r.max_tp[i] > 0.0 { format!("{tp:.1}") } else { "--".into() };
        p.text(pos2(x0 + 9.0, rect.bottom() - 9.0), Align2::CENTER_CENTER, tps, egui::FontId::monospace(8.0), if tp > -1.0 { RED } else { theme::TEXT_DIM });
    }
    resp
}

// ------------------------------------------------------------------ esportazione / importazione

fn kind_name(k: ExportKind) -> &'static str {
    match k {
        ExportKind::Adm => "Dolby Atmos ADM BWF",
        ExportKind::Ddp => "Dolby Digital Plus with Dolby Atmos (MP4)",
        ExportKind::Ac4 => "Dolby AC-4 L4 (MP4)",
    }
}

fn export_dialog(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(mut d) = app.spatialui.export.take() else { return };
    let mut keep = true;
    let mut go = false;
    egui::Window::new(tx("Esporta file audio spaziale come", "Export Spatial Audio File as")).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.radio_value(&mut d.selection, false, tx("Progetto", "Project"));
            ui.radio_value(&mut d.selection, true, tx("Selezione", "Selection"));
        });
        egui::ComboBox::from_id_salt("sa_kind").selected_text(kind_name(d.kind)).width(300.0).show_ui(ui, |ui| {
            crate::theme::sel_value(ui, &mut d.kind, ExportKind::Adm, kind_name(ExportKind::Adm));
            crate::theme::sel_value(ui, &mut d.kind, ExportKind::Ddp, kind_name(ExportKind::Ddp));
            crate::theme::sel_value(ui, &mut d.kind, ExportKind::Ac4, kind_name(ExportKind::Ac4));
        });
        if d.kind == ExportKind::Ddp {
            ui.horizontal(|ui| {
                ui.label(tx("Profilo", "Profile"));
                if ui.radio_value(&mut d.music, false, "Film").clicked() && d.kbps != 448 && d.kbps != 768 {
                    d.kbps = 768;
                }
                if ui.radio_value(&mut d.music, true, tx("Musica", "Music")).clicked() {
                    d.kbps = 768;
                }
                ui.add_enabled_ui(!d.music, |ui| {
                    egui::ComboBox::from_id_salt("sa_kbps").selected_text(format!("{} kbit/s", d.kbps)).show_ui(ui, |ui| {
                        crate::theme::sel_value(ui, &mut d.kbps, 448, "448 kbit/s");
                        crate::theme::sel_value(ui, &mut d.kbps, 768, "768 kbit/s");
                    });
                });
            });
        }
        if d.kind != ExportKind::Adm {
            crate::theme::check_box(ui, &mut d.also_adm, tx("Esporta anche un master Dolby Atmos ADM BWF non compresso", "Also export an uncompressed Dolby Atmos ADM BWF master"));
            ui.label(RichText::new(tx("Il codificatore Dolby per gli MP4 è proprietario e non è incluso in Sonora: viene scritto solo il master ADM BWF (se selezionato), da codificare con uno strumento esterno.", "The Dolby MP4 encoder is proprietary and not included in Sonora: only the ADM BWF master is written (if selected), to be encoded with an external tool.")).size(10.0).color(RED));
        }
        ui.label(RichText::new(tx("Il formato di monitoraggio del plug-in Dolby Atmos non influisce sull'esportazione.", "The monitoring format of the Dolby Atmos plug-in has no effect on the export.")).size(10.0).color(theme::TEXT_DIM));
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                keep = false;
            }
            let can = d.kind == ExportKind::Adm || d.also_adm;
            if ui.add_enabled(can, crate::theme::btnw(ui, RichText::new(tx("Salva…", "Save…")).strong()).fill(theme::ACCENT)).clicked() {
                go = true;
            }
        });
    });
    if go {
        let name = format!("{}.wav", crate::bounce::safe(&app.project.name));
        let Some(path) = crate::ctlsurf::file_dialog().set_title(tx("Esporta file audio spaziale come", "Export Spatial Audio File as")).add_filter("ADM BWF", &["wav"]).set_file_name(name).save_file() else {
            app.spatialui.export = Some(d);
            return;
        };
        let (start, end) = export_range(&app.project, d.selection, &app.selected_region_ids());
        app.plugins.store_states(&mut app.project);
        let (procs, _keep) = app.plugins.offline_processors(&app.project, 48000);
        let audio = app.pool.render_list(&app.project);
        match export_adm(&app.project, &path, start, end, procs, audio) {
            Ok(f) => app.status = engine::tf!("Esportato {} ({} canali del letto, {} oggetti)", "Exported {} ({} bed channels, {} objects)", path.display(), f.bed.len(), f.objects.len()),
            Err(e) => app.status = engine::tf!("Operazione non riuscita: {}", "Operation failed: {}", e),
        }
        return;
    }
    if keep {
        app.spatialui.export = Some(d);
    }
}

impl SonoraApp {
    /// File ▸ Esporta ▸ Progetto come audio spaziale… (anche dal pulsante della finestra Bounce).
    pub fn open_spatial_export(&mut self) {
        if !self.project.surround.atmos() {
            self.status = tx("Imposta Spatial Audio su Dolby Atmos in Impostazioni progetto ▸ Audio.", "Set Spatial Audio to Dolby Atmos in Project Settings ▸ Audio.").into();
            return;
        }
        self.spatialui.export = Some(ExportDlg::default());
    }

    /// File ▸ Importa ▸ Crea progetto da ADM BWF…
    pub fn create_project_from_adm(&mut self) {
        let Some(src) = crate::ctlsurf::file_dialog().add_filter("ADM BWF", &["wav", "bwf"]).pick_file() else { return };
        match self.build_adm_project(&src) {
            Ok(()) => self.status = engine::tf!("Progetto creato da {}", "Project created from {}", src.display()),
            Err(e) => self.status = engine::tf!("Operazione non riuscita: {}", "Operation failed: {}", e),
        }
    }

    fn build_adm_project(&mut self, src: &Path) -> Result<(), String> {
        let f = engine::admbwf::read(src)?;
        let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let dir = src.with_file_name(format!("{stem} Audio"));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let mut p = crate::projmgmt::default_project();
        p.tracks.clear();
        p.name = stem;
        let plan = engine::admbwf::import_plan(&mut p, &f);
        for (n, t) in plan.into_iter().enumerate() {
            let path: PathBuf = dir.join(format!("{:03} {}.wav", n + 1, crate::bounce::safe(&t.name)));
            engine::render::write_audio(&path, &engine::AudioData { sample_rate: f.sample_rate.max(1), channels: vec![t.samples.clone()] }, engine::render::FileFormat::Wav, 24)?;
            let id = p.add_track(engine::InstrumentKind::Audio);
            let r = self.pool.import(&mut p, &path)?;
            put_region(&mut p, id, &r);
            if let Some(tr) = p.track_mut(id) {
                tr.name = t.name;
                tr.output = t.output;
                tr.surround = t.surround;
                tr.volume_db = 0.0;
                tr.automation.extend(t.automation);
            }
        }
        self.replace_project(p, None);
        Ok(())
    }
}

fn put_region(p: &mut engine::Project, id: u64, r: &engine::AudioFileRef) {
    let rid = p.alloc_id();
    let clip = engine::AudioClip { file: r.id, frames: r.frames, ..Default::default() };
    let len = p.clip_len_ticks(0, &clip).unwrap_or(engine::PPQ);
    let mut reg = engine::Region::new(rid, r.name.clone(), 0, len, Vec::new());
    reg.audio = Some(clip);
    if let Some(t) = p.track_mut(id) {
        t.regions.push(reg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proj() -> (engine::Project, u64, u64) {
        let mut p = engine::Project::default();
        let a = p.add_track(engine::InstrumentKind::Audio);
        let b = p.add_track(engine::InstrumentKind::Audio);
        (p, a, b)
    }

    #[test]
    fn abilitazione_e_conversione_tracce() {
        let (mut p, a, b) = proj();
        // Senza Spatial Audio nessuna traccia può diventare un oggetto.
        assert_eq!(convert_tracks(&mut p, &[a], true), 0);
        enable_atmos(&mut p);
        assert!(p.surround.atmos());
        assert_eq!(p.surround.master_inserts.iter().filter(|i| i.fx == SurFx::DolbyAtmos).count(), 1);
        // Ogni nuova traccia è una traccia del letto.
        assert_eq!(p.track(a).unwrap().output, Output::Surround);
        assert_eq!(convert_tracks(&mut p, &[a, b], true), 2);
        assert_eq!(p.track(b).unwrap().output, Output::Object);
        assert_eq!(sur::object_count(&p), 2);
        assert_eq!(convert_tracks(&mut p, &[b], false), 1);
        assert_eq!(p.track(b).unwrap().output, Output::Surround);
        // Il plug-in non viene duplicato.
        ensure_atmos_insert(&mut p);
        assert_eq!(p.surround.master_inserts.len(), 1);
    }

    #[test]
    fn layout_degli_slot_e_inserimento() {
        let (mut p, _, _) = proj();
        enable_atmos(&mut p);
        // Prima del Dolby Atmos: letto 7.1.2; dopo: formato di monitoraggio.
        assert_eq!(layout_at(&p, 0), SurroundFormat::F712.speakers().to_vec());
        assert_eq!(layout_at(&p, 1), SurroundFormat::F714.speakers().to_vec());
        p.surround.atmos.monitor = MonitorFormat::F51;
        assert_eq!(layout_at(&p, 1).len(), 6);
        p.surround.atmos.monitor = MonitorFormat::F714;
        // Surround Compressor (fino a 7.1): niente formato nativo nel 7.1.2, sì con Alt.
        assert!(slot_formats(&p, 0, FxChoice::SurroundCompressor, false).is_empty());
        assert!(slot_formats(&p, 0, FxChoice::SurroundCompressor, true).contains(&PlugFormat::Surround(SurroundFormat::F71)));
        // Un effetto mono/stereo diventa multi-mono.
        let f = slot_formats(&p, 0, FxChoice::MultiMono(sfx::MonoKind::Filter), false);
        assert_eq!(f, vec![PlugFormat::MultiMono(SurroundFormat::F712)]);
        // Inserimento prima del Dolby Atmos (solo letto) e dopo (Level Meter sull'uscita renderizzata).
        let at = insert_fx(&mut p, Some(0), FxChoice::MultiMono(sfx::MonoKind::Filter), f[0]);
        assert_eq!(at, 0);
        assert_eq!(p.surround.master_inserts[1].fx, SurFx::DolbyAtmos);
        let lm = insert_fx(&mut p, None, FxChoice::LevelMeter, PlugFormat::Surround(SurroundFormat::F714));
        assert_eq!(lm, 2);
        // Il monitoraggio binaurale riduce a due canali gli slot successivi.
        insert_fx(&mut p, None, FxChoice::SpatialMonitor, PlugFormat::Surround(SurroundFormat::F714));
        assert_eq!(layout_at(&p, 4), vec![Spk::L, Spk::R]);
        assert_eq!(sur::output_layout(&p), vec![Spk::L, Spk::R]);
        // Lo slot del Dolby Atmos non viene sostituito.
        insert_fx(&mut p, Some(1), FxChoice::LoudnessMeter, PlugFormat::Surround(SurroundFormat::F712));
        assert!(p.surround.master_inserts.iter().any(|i| i.fx == SurFx::DolbyAtmos));
    }

    #[test]
    fn intervallo_di_esportazione() {
        let (mut p, a, _) = proj();
        let rid = p.alloc_id();
        let r = engine::Region::new(rid, "x", engine::PPQ * 4, engine::PPQ * 8, Vec::new());
        p.track_mut(a).unwrap().regions.push(r);
        let full = export_range(&p, false, &[]);
        assert_eq!(full.0, 0);
        assert!(full.1 >= engine::PPQ * 12);
        assert_eq!(export_range(&p, true, &[rid]), (engine::PPQ * 4, engine::PPQ * 12));
        p.loop_enabled = true;
        p.loop_start = engine::PPQ;
        p.loop_end = engine::PPQ * 2;
        assert_eq!(export_range(&p, true, &[rid]), (engine::PPQ, engine::PPQ * 2));
        // Senza selezione: progetto intero.
        p.loop_enabled = false;
        assert_eq!(export_range(&p, true, &[]), full);
    }

    #[test]
    fn esportazione_adm_e_reimportazione() {
        let (mut p, _, b) = proj();
        enable_atmos(&mut p);
        convert_tracks(&mut p, &[b], true);
        p.track_mut(b).unwrap().surround.obj.x = -0.75;
        p.surround.atmos.downmix51 = sur::Downmix51::ProLogicIIx;
        let dir = std::env::temp_dir().join(format!("sonora_spatialui_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("mix.wav");
        let f = export_adm(&p, &path, 0, engine::PPQ * 4, Vec::new(), Vec::new()).unwrap();
        assert_eq!(f.bed.len(), 10);
        assert_eq!(f.objects.len(), 1);
        let back = engine::admbwf::read(&path).unwrap();
        assert_eq!(back.sample_rate, 48000);
        let mut q = engine::Project::default();
        let plan = engine::admbwf::import_plan(&mut q, &back);
        assert!(q.surround.atmos() && q.surround.format == SurroundFormat::F712);
        assert_eq!(q.surround.atmos.downmix51, sur::Downmix51::ProLogicIIx);
        assert_eq!(plan.iter().filter(|t| t.output == Output::Object).count(), 1);
        let o = plan.iter().find(|t| t.output == Output::Object).unwrap();
        assert!((o.surround.obj.x + 0.75).abs() < 0.01);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn proiezione_del_viewer() {
        let c = pos2(100.0, 100.0);
        // Vista dall'alto: un oggetto a destra appare a destra, uno davanti appare in alto.
        let (r, _) = project3([1.0, 0.0, 0.5], 0.0, 89f32.to_radians(), c, 50.0);
        let (f, _) = project3([0.0, 1.0, 0.5], 0.0, 89f32.to_radians(), c, 50.0);
        assert!(r.x > c.x + 20.0);
        assert!(f.y < c.y - 20.0);
        // Vista frontale: più in alto = più su.
        let (lo, _) = project3([0.0, 0.0, 0.0], 0.0, 0.0, c, 50.0);
        let (hi, _) = project3([0.0, 0.0, 1.0], 0.0, 0.0, c, 50.0);
        assert!(hi.y < lo.y);
    }
}
