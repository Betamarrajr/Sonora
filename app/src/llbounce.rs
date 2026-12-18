//! Esegui il bounce delle celle in posizione (manuale di Logic «Bounce Live Loops cells»):
//! finestra con Nome, Destinazione, Sorgente, Includi uscite multiple, Bypassa plug-in,
//! Esegui il bounce del secondo passaggio del loop, code audio, automazione volume/pan,
//! Normalizza e Ripristina predefiniti; le impostazioni vengono richiamate al bounce seguente.

use crate::app::SonoraApp;
use crate::liveloops::{self as ll, cell, cell_content};
use eframe::egui::{self, RichText};
use engine::lang::tx;
use engine::{CellType, LiveCell, Region};

#[derive(Clone, Debug, PartialEq)]
pub struct BounceOpts {
    pub name: String,
    /// Destinazione: true Nuova traccia, false Traccia selezionata (solo con una traccia audio).
    pub new_track: bool,
    /// Sorgente: 0 Lascia, 1 Muto, 2 Elimina.
    pub source: u8,
    pub multi_out: bool,
    pub bypass: bool,
    /// Esegui il bounce del secondo passaggio del loop.
    pub second_pass: bool,
    pub tail_file: bool,
    pub tail_region: bool,
    pub vol_pan: bool,
    /// Normalizza: 0 Non attivo, 1 Solo protezione dai sovraccarichi, 2 Attivo.
    pub normalize: u8,
}

impl Default for BounceOpts {
    fn default() -> Self {
        BounceOpts { name: String::new(), new_track: true, source: 0, multi_out: true, bypass: false, second_pass: false, tail_file: true, tail_region: false, vol_pan: true, normalize: 1 }
    }
}

/// Tratti del bounce: (lunghezza dell'introduzione Inizio → fine loop, lunghezza del loop,
/// durata totale). Più celle: si va finché tutte arrivano insieme alla fine del loop.
pub fn bounce_range(cells: &[LiveCell], second_pass: bool) -> (u64, u64, u64) {
    let mut intro = 0u64;
    let mut lp = 1u64;
    let mut any_loop = false;
    for c in cells {
        let (ls, len) = ll::loop_bounds(c);
        if c.opts.looped {
            any_loop = true;
            let st = c.opts.start.min(ls);
            // Senza introduzione il primo passaggio è già il loop.
            intro = intro.max(ls.saturating_sub(st));
            lp = lcm(lp, len).min(len.max(lp) * 64);
        } else {
            intro = intro.max(ll::cell_period(c).saturating_sub(c.opts.start));
        }
    }
    if !any_loop {
        return (intro, 0, intro.max(1));
    }
    let passes = if second_pass { 2 } else { 1 };
    (intro, lp, intro + lp * passes)
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

fn lcm(a: u64, b: u64) -> u64 {
    if a == 0 || b == 0 { a.max(b) } else { a / gcd(a, b) * b }
}

/// Normalizza: 1 solo verso il basso sopra 0 dB, 2 sempre al picco di 0 dB.
pub fn normalize(data: &mut engine::AudioData, mode: u8) {
    let peak = data.channels.iter().flat_map(|c| c.iter()).fold(0.0f32, |m, x| m.max(x.abs()));
    let g = match mode {
        1 if peak > 1.0 => 1.0 / peak,
        2 if peak > 1e-9 => 1.0 / peak,
        _ => return,
    };
    for c in data.channels.iter_mut() {
        for x in c.iter_mut() {
            *x *= g;
        }
    }
}

/// Esegue il bounce delle celle con le impostazioni `o`. Ritorna la cella creata.
pub fn run(app: &mut SonoraApp, cells: &[(usize, u64)], o: &BounceOpts) -> Option<(usize, u64)> {
    let cells: Vec<(usize, u64)> = cells.iter().copied().filter(|(s, t)| cell_content(&app.project, *s, *t).is_some()).collect();
    let &(scene, first) = cells.first()?;
    let srcs: Vec<LiveCell> = cells.iter().filter_map(|(s, t)| cell(&app.project, *s, *t).cloned()).map(|mut c| {
        c.opts.mute = false;
        c
    }).collect();
    let (intro, lp, total) = bounce_range(&srcs, o.second_pass);
    let mut tmp = app.project.clone();
    for t in tmp.tracks.iter_mut() {
        t.regions.clear();
    }
    for ((_, t), c) in cells.iter().zip(&srcs) {
        let regs = ll::segment_regions(c, 0, c.opts.start, Some(total), total);
        if let Some(tr) = tmp.track_mut(*t) {
            tr.regions.extend(regs);
        }
    }
    let tracks: Vec<u64> = {
        let mut v: Vec<u64> = cells.iter().map(|x| x.1).collect();
        v.dedup();
        v
    };
    let ro = engine::render::RenderOpts { tracks, start: 0, end: total, tail: o.tail_file, bypass_fx: o.bypass, vol_pan: o.vol_pan, multi_out: o.multi_out, with_sends: false, regions: Vec::new(), master: false };
    let saved = std::mem::replace(&mut app.project, tmp);
    let sr = app.audio.sample_rate;
    let mut data = app.render_opts_sr(&ro, sr);
    app.project = saved;
    normalize(&mut data, o.normalize);
    let name = if o.name.trim().is_empty() { format!("{} Bnc", cell_content(&app.project, scene, first).map(|r| r.name.clone()).unwrap_or_default()) } else { o.name.clone() };
    let frames = data.frames() as u64;
    let fid = match app.store_rendered(data, &name) {
        Ok(f) => f,
        Err(e) => {
            app.status = e;
            return None;
        }
    };
    let sel_audio = app.selected_track.filter(|t| app.project.track(*t).is_some_and(|x| x.is_audio()));
    let dest = match (o.new_track, sel_audio) {
        (false, Some(t)) => t,
        _ => {
            let id = app.project.add_track(engine::InstrumentKind::Audio);
            let (color, tname) = app.project.track(first).map(|x| (x.color, x.name.clone())).unwrap_or(([120; 3], String::new()));
            if let Some(nt) = app.project.tracks.pop() {
                let at = app.project.tracks.iter().position(|x| x.id == first).map(|i| i + 1).unwrap_or(app.project.tracks.len());
                app.project.tracks.insert(at, nt);
            }
            if let Some(x) = app.project.track_mut(id) {
                x.name = format!("{tname} Bnc");
                x.color = color;
            }
            id
        }
    };
    let rid = app.project.alloc_id();
    // Con la coda nella regione la regione dura quanto il file, altrimenti quanto il bounce.
    let len = if o.tail_region && o.tail_file { app.project.audio_len_ticks(0, frames, sr).max(total) } else { total };
    let mut r = Region::new(rid, name, 0, len, Vec::new());
    let tail_frames = if o.tail_file && !o.tail_region { app.project.tick_to_seconds(total as f64) * sr as f64 } else { frames as f64 };
    r.audio = Some(engine::AudioClip { file: fid, frames: (tail_frames.round() as u64).min(frames), ..Default::default() });
    let mut nc = LiveCell { cell_type: CellType::Audio, region_id: None, queued: false, playing: false, recording: false, content: Some(Box::new(r)), opts: Default::default(), takes: Vec::new() };
    let looped = srcs.iter().any(|c| c.opts.looped);
    nc.opts.looped = looped;
    nc.opts.trigger = srcs[0].opts.trigger;
    nc.opts.q_start = srcs[0].opts.q_start;
    if looped {
        // Il loop della cella creata è l'ultimo passaggio (il secondo, se richiesto: le code del
        // primo passaggio si sentono all'inizio del loop).
        nc.opts.start = 0;
        nc.opts.loop_start = total - lp;
        nc.opts.loop_len = lp;
        nc.opts.cell_len = total;
        let _ = intro;
    }
    app.project.live_grid.scenes[scene].cells.insert(dest, nc);
    match o.source {
        1 => {
            for (s, t) in &cells {
                if let Some(c) = app.project.live_grid.scenes.get_mut(*s).and_then(|x| x.cells.get_mut(t)) {
                    c.opts.mute = true;
                }
            }
        }
        2 => {
            for (s, t) in &cells {
                if *t != dest || *s != scene {
                    ll::delete_cell(app, *s, *t);
                }
            }
        }
        _ => {}
    }
    app.ll_multi = vec![(scene, dest)];
    ll::select_cell(app, scene, dest);
    app.status = tx("Bounce delle celle in posizione completato", "Cells bounced in place").into();
    Some((scene, dest))
}

/// Apre la finestra (Ctrl+B o menu della cella) con le impostazioni dell'ultima volta.
pub fn open(app: &mut SonoraApp, cells: &[(usize, u64)]) {
    if cells.is_empty() {
        return;
    }
    let first = cells[0];
    app.ll.bounce.name = cell_content(&app.project, first.0, first.1).map(|r| format!("{} Bnc", r.name)).unwrap_or_default();
    app.ll.bounce_open = Some(cells.to_vec());
}

pub fn dialog(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(cells) = app.ll.bounce_open.clone() else { return };
    let sel_audio = app.selected_track.and_then(|t| app.project.track(t)).is_some_and(|t| t.is_audio());
    let mut o = app.ll.bounce.clone();
    let (mut go, mut close) = (false, false);
    egui::Window::new(tx("Esegui il bounce delle celle in posizione", "Bounce Cells in Place")).collapsible(false).resizable(false).default_width(440.0).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        egui::Grid::new("llb_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label(tx("Nome", "Name"));
            ui.text_edit_singleline(&mut o.name);
            ui.end_row();
            ui.label(tx("Destinazione", "Destination"));
            ui.horizontal(|ui| {
                if !sel_audio {
                    o.new_track = true;
                }
                ui.radio_value(&mut o.new_track, true, tx("Nuova traccia", "New Track"));
                ui.add_enabled_ui(sel_audio, |ui| ui.radio_value(&mut o.new_track, false, tx("Traccia selezionata", "Selected Track")));
            });
            ui.end_row();
            ui.label(tx("Sorgente", "Source"));
            ui.horizontal(|ui| {
                for (k, l) in [tx("Lascia", "Leave"), tx("Muto", "Mute"), tx("Elimina", "Delete")].iter().enumerate() {
                    ui.radio_value(&mut o.source, k as u8, *l);
                }
            });
            ui.end_row();
        });
        ui.separator();
        crate::theme::check_box(ui, &mut o.multi_out, tx("Includi le uscite multiple dello strumento", "Include Instrument Multi-Outputs"));
        crate::theme::check_box(ui, &mut o.bypass, tx("Bypassa i plug-in di effetto", "Bypass Effect Plug-ins"));
        crate::theme::check_box(ui, &mut o.second_pass, tx("Esegui il bounce del secondo passaggio del loop", "Bounce Second Loop Pass"));
        crate::theme::check_box(ui, &mut o.tail_file, tx("Includi la coda dell'audio nel file", "Include Audio Tail in File"));
        ui.add_enabled(o.tail_file, egui::Checkbox::new(&mut o.tail_region, tx("Includi la coda dell'audio nella regione", "Include Audio Tail in Region")));
        crate::theme::check_box(ui, &mut o.vol_pan, tx("Includi l'automazione di volume e pan", "Include Volume/Pan Automation"));
        ui.horizontal(|ui| {
            ui.label(tx("Normalizza", "Normalize"));
            let l = [tx("Non attivo", "Off"), tx("Solo protezione dai sovraccarichi", "Overload Protection Only"), tx("Attivo", "On")];
            egui::ComboBox::from_id_salt("llb_norm").selected_text(l[o.normalize as usize % 3]).show_ui(ui, |ui| {
                for (k, t) in l.iter().enumerate() {
                    crate::theme::sel_value(ui, &mut o.normalize, k as u8, *t);
                }
            });
        });
        ui.separator();
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Ripristina predefiniti", "Restore Defaults")).clicked() {
                let name = std::mem::take(&mut o.name);
                o = BounceOpts { name, ..Default::default() };
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::theme::btn(ui, RichText::new("OK").strong()).clicked() {
                    go = true;
                }
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    close = true;
                }
            });
        });
    });
    app.ll.bounce = o.clone();
    if go {
        app.ll.bounce_open = None;
        let before = app.project.clone();
        if run(app, &cells, &o).is_some() {
            app.undo.push(before);
        }
    } else if close {
        app.ll.bounce_open = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::PPQ;

    fn c(start: u64, ls: u64, ll_: u64, looped: bool) -> LiveCell {
        let mut r = Region::new(1, "x".to_string(), 0, PPQ * 16, Vec::new());
        r.notes.clear();
        let mut c = LiveCell { cell_type: CellType::Midi, region_id: None, queued: false, playing: false, recording: false, content: Some(Box::new(r)), opts: Default::default(), takes: Vec::new() };
        c.opts.start = start;
        c.opts.loop_start = ls;
        c.opts.loop_len = ll_;
        c.opts.looped = looped;
        c
    }

    #[test]
    fn intervallo_del_bounce_come_il_manuale() {
        // Inizio ≠ inizio loop: un passaggio da Inizio a fine loop più il loop.
        assert_eq!(bounce_range(&[c(0, PPQ * 4, PPQ * 4, true)], false), (PPQ * 4, PPQ * 4, PPQ * 8));
        // Secondo passaggio del loop.
        assert_eq!(bounce_range(&[c(0, PPQ * 4, PPQ * 4, true)], true), (PPQ * 4, PPQ * 4, PPQ * 12));
        // Senza loop: da Inizio alla fine della cella.
        assert_eq!(bounce_range(&[c(PPQ * 2, 0, 0, false)], false).2, PPQ * 14);
        // Più celle: fino a quando arrivano insieme alla fine del loop (mcm 3 e 4 battiti).
        assert_eq!(bounce_range(&[c(0, 0, PPQ * 3, true), c(0, 0, PPQ * 4, true)], false).2, PPQ * 12);
    }

    #[test]
    fn normalizza_tre_stati() {
        let mut d = engine::AudioData { sample_rate: 48000, channels: vec![vec![0.5, -2.0]] };
        normalize(&mut d, 0);
        assert_eq!(d.channels[0][1], -2.0);
        normalize(&mut d, 1);
        assert!((d.channels[0][1] + 1.0).abs() < 1e-6);
        let mut q = engine::AudioData { sample_rate: 48000, channels: vec![vec![0.25]] };
        normalize(&mut q, 1);
        assert_eq!(q.channels[0][0], 0.25, "solo verso il basso");
        normalize(&mut q, 2);
        assert!((q.channels[0][0] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn bounce_con_sorgente_muta_e_impostazioni_richiamate() {
        let mut app = crate::menumodel::parity::base_app();
        let m = app.project.add_track(engine::InstrumentKind::Synth);
        ll::ensure_scenes(&mut app);
        app.ll_selected_cell = Some((0, m));
        ll::create_selected(&mut app, CellType::Midi);
        let n = app.project.tracks.len();
        let o = BounceOpts { source: 1, second_pass: true, ..Default::default() };
        let (s, t) = run(&mut app, &[(0, m)], &o).unwrap();
        assert_eq!(s, 0);
        assert_eq!(app.project.tracks.len(), n + 1);
        assert!(cell(&app.project, 0, m).unwrap().opts.mute, "sorgente mutata");
        let bc = cell(&app.project, 0, t).unwrap();
        assert!(bc.content.as_ref().unwrap().audio.is_some());
        assert_eq!(bc.opts.loop_len * 2, bc.opts.cell_len, "secondo passaggio: il loop è l'ultimo dei due");
        // Elimina: la sorgente sparisce.
        let o = BounceOpts { source: 2, ..Default::default() };
        run(&mut app, &[(0, m)], &o);
        assert!(cell_content(&app.project, 0, m).is_none());
        // La finestra richiama le impostazioni.
        app.ll.bounce = BounceOpts { bypass: true, ..Default::default() };
        open(&mut app, &[(0, t)]);
        assert!(app.ll.bounce.bypass && app.ll.bounce_open.is_some());
    }
}
