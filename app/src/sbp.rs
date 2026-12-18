//! Selection-Based Processing (User Guide 180–182): effetti applicati alle regioni audio
//! selezionate o a una selezione Marquee, con due set di plug-in (A e B), anteprima e Applica.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, RichText};
use engine::lang::tx;
use engine::render::RenderOpts;
use engine::{FxSettings, InstrumentKind, PluginRef, Project, Region};
use plughost::PluginInstance;

/// Un set di effetti (A o B): plug-in in ordine ed effetti interni.
#[derive(Default)]
pub struct FxSet {
    pub plugins: Vec<(PluginRef, Option<Box<dyn PluginInstance>>)>,
    pub builtin: Option<FxSettings>,
}

pub struct Sbp {
    pub sets: [FxSet; 2],
    pub active: usize,
    pub split: bool,
    pub new_take: bool,
    pub tail: bool,
    /// 0 = nessuna modifica, 1 = compensazione del volume percepito, 2 = protezione dai sovraccarichi, 3 = normalizza.
    pub gain: u8,
    pub preview_vol: f32,
    pub preview_solo: bool,
}

impl Default for Sbp {
    fn default() -> Self {
        Sbp { sets: [FxSet::default(), FxSet::default()], active: 0, split: true, new_take: false, tail: false, gain: 0, preview_vol: 0.8, preview_solo: true }
    }
}

/// Un bersaglio: regione audio e intervallo (assoluto) da elaborare.
struct Target {
    track: u64,
    region: u64,
    start: u64,
    end: u64,
}

impl SonoraApp {
    /// Apre la finestra (Alt+Shift+P).
    pub fn open_sbp(&mut self) {
        if self.sbp.is_none() {
            self.sbp = Some(Sbp::default());
        }
        self.sbp_visible = true;
        if self.sbp_targets().is_empty() {
            self.status = tx("Seleziona regioni audio o una selezione Marquee su tracce audio", "Select audio regions or a marquee selection on audio tracks").into();
        }
    }

    fn sbp_targets(&self) -> Vec<Target> {
        let mut out = Vec::new();
        if let Some(m) = &self.marquee {
            for tid in &m.tracks {
                let Some(t) = self.project.track(*tid) else { continue };
                for r in t.regions.iter().filter(|r| r.audio.is_some() && r.start < m.end && r.end() > m.start) {
                    out.push(Target { track: t.id, region: r.id, start: m.start.max(r.start), end: m.end.min(r.end()) });
                }
            }
            return out;
        }
        for rid in self.selected_region_ids() {
            if let (Some(t), Some(r)) = (self.track_of_region(rid), self.region_ref(rid)) {
                if r.audio.is_some() {
                    out.push(Target { track: t, region: rid, start: r.start, end: r.end() });
                }
            }
        }
        out
    }

    /// Progetto temporaneo con la sola regione sulla traccia, gli effetti del set e il canale neutro.
    fn sbp_project(&self, tg: &Target, set: Option<&FxSet>) -> Option<Project> {
        let src = self.project.track(tg.track)?;
        let region = src.regions.iter().find(|r| r.id == tg.region)?.clone();
        let mut p = self.project.clone();
        p.tracks.clear();
        let id = p.add_track(InstrumentKind::Audio);
        let t = p.track_mut(id)?;
        t.instrument = src.instrument.clone();
        t.regions = vec![region];
        t.fx = FxSettings { eq_on: true, eq_low_db: 0.0, eq_mid_db: 0.0, eq_high_db: 0.0, comp_enabled: false, comp_threshold_db: 0.0, comp_ratio: 1.0, reverb_send: 0.0, ceq: None };
        if let Some(s) = set {
            let mut uid = p.next_id + 1000;
            let inserts: Vec<PluginRef> = s
                .plugins
                .iter()
                .map(|(r, inst)| {
                    let mut r = r.clone();
                    uid += 1;
                    r.uid = uid;
                    // Lo stato attuale dell'interfaccia del plug-in.
                    if let Some(i) = inst {
                        let (a, b) = i.get_state();
                        use base64::Engine as _;
                        r.state = a.map(|x| base64::engine::general_purpose::STANDARD.encode(x));
                        r.controller_state = b.map(|x| base64::engine::general_purpose::STANDARD.encode(x));
                    }
                    r
                })
                .collect();
            let t = p.track_mut(id)?;
            t.inserts = inserts;
            if let Some(fx) = &s.builtin {
                t.fx = fx.clone();
                t.fx.reverb_send = 0.0;
            }
            p.next_id = uid + 1;
        }
        Some(p)
    }

    fn sbp_render(&self, tg: &Target, set: Option<&FxSet>, tail: bool) -> Option<engine::AudioData> {
        let p = self.sbp_project(tg, set)?;
        let id = p.tracks.first()?.id;
        let sr = self.audio.sample_rate;
        let (procs, _keep) = self.plugins.offline_processors(&p, sr);
        let audio = self.pool.render_list(&p);
        let o = RenderOpts { tracks: vec![id], start: tg.start, end: tg.end, tail, bypass_fx: false, vol_pan: false, multi_out: false, with_sends: false, regions: Vec::new(), master: false };
        Some(engine::render::render_range(&p, &o, sr, procs, audio))
    }

    /// Audio elaborato del bersaglio, con la compensazione di guadagno scelta.
    fn sbp_process(&self, tg: &Target) -> Option<engine::AudioData> {
        let s = self.sbp.as_ref()?;
        let set = &s.sets[s.active];
        let mut out = self.sbp_render(tg, Some(set), s.tail)?;
        match s.gain {
            1 => {
                // Stesso volume percepito (RMS) dell'originale.
                let orig = self.sbp_render(tg, None, false)?;
                let rms = |d: &engine::AudioData| {
                    let n: usize = d.channels.iter().map(|c| c.len()).sum::<usize>().max(1);
                    (d.channels.iter().flat_map(|c| c.iter()).map(|v| (*v as f64).powi(2)).sum::<f64>() / n as f64).sqrt()
                };
                let (a, b) = (rms(&orig), rms(&out));
                if b > 1e-9 {
                    let g = (a / b) as f32;
                    for c in out.channels.iter_mut() {
                        c.iter_mut().for_each(|v| *v *= g);
                    }
                }
            }
            2 => engine::render::normalize(&mut out, 1),
            3 => engine::render::normalize(&mut out, 2),
            _ => {}
        }
        Some(out)
    }

    /// Anteprima: il risultato del primo bersaglio, nel lettore di anteprima.
    fn sbp_preview(&mut self) {
        let Some(tg) = self.sbp_targets().into_iter().next() else { return };
        let Some(mut d) = self.sbp_process(&tg) else { return };
        let v = self.sbp.as_ref().map(|s| s.preview_vol).unwrap_or(0.8) / 0.8;
        for c in d.channels.iter_mut() {
            c.iter_mut().for_each(|x| *x *= v);
        }
        self.audio.send(engine::Command::Preview(Some(std::sync::Arc::new(d))));
    }

    /// Applica gli effetti a tutti i bersagli.
    pub fn sbp_apply(&mut self) {
        let targets = self.sbp_targets();
        if targets.is_empty() || self.sbp.is_none() {
            return;
        }
        self.plugins.store_states(&mut self.project);
        let (split, new_take) = self.sbp.as_ref().map(|s| (s.split, s.new_take)).unwrap_or((true, false));
        let marquee = self.marquee.is_some();
        let mut done = 0;
        for tg in targets {
            let Some(data) = self.sbp_process(&tg) else { continue };
            let frames = data.frames() as u64;
            let name = format!("{} SBP", self.region_ref(tg.region).map(|r| r.name.clone()).unwrap_or_default());
            let Ok(fid) = self.store_rendered(data, &name) else { continue };
            // Con Split at Marquee Borders la parte selezionata diventa una regione a sé.
            let mut rid = tg.region;
            if marquee && split {
                if let Some(r) = self.region_ref(rid).cloned() {
                    if tg.start > r.start {
                        if let Some(right) = self.project.split_region(rid, tg.start) {
                            rid = right;
                        }
                    }
                    if tg.end < self.region_ref(rid).map(|r| r.end()).unwrap_or(tg.end) {
                        self.project.split_region(rid, tg.end);
                    }
                }
            }
            let start = if marquee && !split { tg.start } else { self.region_ref(rid).map(|r| r.start).unwrap_or(tg.start) };
            let clip = engine::AudioClip { file: fid, frames, ..Default::default() };
            if marquee && !split {
                // Bordi originali: la parte elaborata va su una regione sopra quella originale.
                let len = tg.end - tg.start;
                let nid = self.project.alloc_id();
                let mut r = Region::new(nid, name.clone(), start, len, Vec::new());
                r.audio = Some(clip);
                if let Some(t) = self.project.track_mut(tg.track) {
                    t.regions.push(r);
                    t.regions.sort_by_key(|r| r.start);
                }
            } else if let Some(r) = self.region_mut(rid) {
                if new_take {
                    if r.takes.is_empty() {
                        if let Some(c) = r.audio.clone() {
                            r.takes.push(engine::Take::audio(tx("Take 1", "Take 1"), 0, r.length, c));
                        }
                    }
                    r.takes.push(engine::Take::audio(name.clone(), 0, r.length, clip.clone()));
                    let last = r.takes.len() - 1;
                    r.select_take(last);
                } else {
                    r.audio = Some(clip);
                }
            }
            done += 1;
        }
        self.marquee = None;
        self.status = engine::tf!("Elaborazione applicata a {done} regioni", "Processing applied to {done} regions");
    }
}

fn set_ui(app: &mut SonoraApp, ui: &mut egui::Ui, k: usize) {
    let effects: Vec<vst3host::PluginInfo> = app.plugins.effects().into_iter().cloned().collect();
    let sr = app.audio.sample_rate as f64;
    let Some(s) = app.sbp.as_mut() else { return };
    let set = &mut s.sets[k];
    let mut remove = None;
    for (i, (r, inst)) in set.plugins.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            let open = inst.as_ref().is_some_and(|x| x.editor_open());
            if crate::theme::sel_label(ui, open, &r.name).on_hover_text(tx("Apri la finestra del plug-in", "Open the plug-in window")).clicked() {
                if let Some(x) = inst.as_mut() {
                    if open {
                        x.close_editor();
                    } else {
                        let _ = x.open_editor(&r.name);
                    }
                }
            }
            if ui.small_button("×").clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        let (_, inst) = set.plugins.remove(i);
        if let Some(mut x) = inst {
            x.close_editor();
        }
    }
    crate::theme::menu_btn(ui, tx("+ Aggiungi plug-in", "+ Add Plug-in"), |ui| {
        let mut builtin = set.builtin.is_some();
        if crate::theme::check_box(ui, &mut builtin, tx("EQ e compressore di Sonora", "Sonora EQ and Compressor")).changed() {
            set.builtin = builtin.then(|| FxSettings { eq_on: true, eq_low_db: 0.0, eq_mid_db: 0.0, eq_high_db: 0.0, comp_enabled: true, comp_threshold_db: -18.0, comp_ratio: 3.0, reverb_send: 0.0, ceq: None });
        }
        ui.separator();
        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
            for info in &effects {
                if crate::theme::btn(ui, crate::plugins::display_name(info)).clicked() {
                    let r = crate::plugins::plugin_ref_from(info);
                    // L'istanza serve per la finestra del plug-in; si apre subito, come in Logic.
                    let inst = plughost::load(&r, sr, engine::BLOCK, true).ok().map(|(mut i, _p)| {
                        let _ = i.open_editor(&r.name);
                        i
                    });
                    set.plugins.push((r, inst));
                    ui.close();
                }
            }
        });
    });
    if let Some(fx) = set.builtin.as_mut() {
        ui.label(RichText::new(tx("EQ e compressore", "EQ and Compressor")).color(theme::TEXT_DIM));
        ui.add(egui::Slider::new(&mut fx.eq_low_db, -18.0..=18.0).text(tx("Bassi dB", "Low dB")));
        ui.add(egui::Slider::new(&mut fx.eq_mid_db, -18.0..=18.0).text(tx("Medi dB", "Mid dB")));
        ui.add(egui::Slider::new(&mut fx.eq_high_db, -18.0..=18.0).text(tx("Alti dB", "High dB")));
        crate::theme::check_box(ui, &mut fx.comp_enabled, tx("Compressore", "Compressor"));
        ui.add(egui::Slider::new(&mut fx.comp_threshold_db, -60.0..=0.0).text(tx("Soglia dB", "Threshold dB")));
        ui.add(egui::Slider::new(&mut fx.comp_ratio, 1.0..=20.0).text(tx("Rapporto", "Ratio")));
    }
}

/// Finestra Selection-Based Processing.
pub fn window(app: &mut SonoraApp, ctx: &egui::Context) {
    if app.sbp.is_none() || !app.sbp_visible {
        return;
    }
    for s in app.sbp.iter_mut().flat_map(|s| s.sets.iter_mut()) {
        for (_, i) in s.plugins.iter_mut() {
            if let Some(x) = i {
                x.poll();
            }
        }
    }
    let mut open = true;
    let mut apply = false;
    let mut preview = false;
    let n = app.sbp_targets().len();
    egui::Window::new(tx("Elaborazione basata sulla selezione", "Selection-Based Processing")).open(&mut open).default_width(520.0).show(ctx, |ui| {
        ui.label(RichText::new(engine::tf!("{n} regioni o selezioni da elaborare", "{n} regions or selections to process")).color(theme::TEXT_DIM));
        ui.columns(2, |cols| {
            for k in 0..2 {
                let ui = &mut cols[k];
                let active = app.sbp.as_ref().is_some_and(|s| s.active == k);
                ui.horizontal(|ui| {
                    if ui.radio(active, RichText::new(if k == 0 { "Set A" } else { "Set B" }).strong()).clicked() {
                        if let Some(s) = app.sbp.as_mut() {
                            s.active = k;
                        }
                    }
                });
                ui.add_enabled_ui(active, |ui| set_ui(app, ui, k));
            }
        });
        ui.separator();
        if let Some(s) = app.sbp.as_mut() {
            ui.add_enabled(app.marquee.is_some(), egui::Checkbox::new(&mut s.split, tx("Dividi ai bordi della selezione", "Split at Marquee Borders")));
            crate::theme::check_box(ui, &mut s.new_take, tx("Crea una nuova take", "Create New Take"));
            crate::theme::check_box(ui, &mut s.tail, tx("Aggiungi la coda degli effetti", "Add Effect Tail"));
            ui.horizontal(|ui| {
                ui.label(tx("Guadagno", "Gain"));
                egui::ComboBox::from_id_salt("sbp_gain")
                    .selected_text(match s.gain {
                        0 => tx("Nessuna modifica", "No Change"),
                        1 => tx("Compensazione del volume", "Loudness Compensation"),
                        2 => tx("Protezione dai sovraccarichi", "Overload Protection"),
                        _ => tx("Normalizza", "Normalize"),
                    })
                    .show_ui(ui, |ui| {
                        crate::theme::sel_value(ui, &mut s.gain, 0, tx("Nessuna modifica", "No Change"));
                        crate::theme::sel_value(ui, &mut s.gain, 1, tx("Compensazione del volume", "Loudness Compensation"));
                        crate::theme::sel_value(ui, &mut s.gain, 2, tx("Protezione dai sovraccarichi", "Overload Protection"));
                        crate::theme::sel_value(ui, &mut s.gain, 3, tx("Normalizza", "Normalize"));
                    });
            });
            ui.horizontal(|ui| {
                if ui.add_enabled(n > 0, crate::theme::btnw(ui, tx("Anteprima", "Preview"))).clicked() {
                    preview = true;
                }
                ui.add(egui::Slider::new(&mut s.preview_vol, 0.0..=1.0).show_value(false)).on_hover_text(tx("Volume dell'anteprima", "Preview volume"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled(n > 0, crate::theme::btnw(ui, RichText::new(tx("Applica", "Apply")).strong())).clicked() {
                        apply = true;
                    }
                });
            });
        }
    });
    if preview {
        app.sbp_preview();
    }
    if apply {
        app.sbp_apply();
    }
    if !open {
        app.audio.send(engine::Command::Preview(None));
        if let Some(s) = app.sbp.as_mut() {
            for set in s.sets.iter_mut() {
                for (_, i) in set.plugins.iter_mut() {
                    if let Some(x) = i {
                        x.close_editor();
                    }
                }
            }
        }
        // Le impostazioni restano per "Applica di nuovo"; si chiude solo la finestra.
        app.sbp_visible = false;
    }
}
