//! Editor Traccia audio, come in Logic Pro: la traccia audio vista da vicino su una griglia
//! temporale, con tutte le sue regioni. Righello, zoom orizzontale e della forma d'onda,
//! strumenti, selezione, spostamento (la parte sovrapposta di un'altra regione viene tagliata),
//! copia con Alt, ritaglio dagli angoli inferiori, selezione a riquadro nella metà inferiore,
//! Forbici, Unisci, Dissolvenza; Flex Time e Flex Pitch (note con hotspot, strumenti Vibrato e
//! Volume, quantizzazione del tempo e dell'altezza, scala, guadagno), automazione e
//! "Crea traccia MIDI dai dati Flex Pitch".

use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui};
use engine::flex::{FlexMode, PitchNote};
use engine::lang::tx;
use engine::{FlexMarker, FlexNoteEdit, Region, PPQ};

use crate::app::{BottomTab, SonoraApp, Tool};
use crate::flexview::Geo;
use crate::theme;
use crate::timeline::View;

/// Strumenti dell'editor Traccia audio (Vibrato e Volume solo con Flex Pitch).
pub const ATE_TOOLS: [Tool; 9] = [Tool::Pointer, Tool::Eraser, Tool::Scissors, Tool::Glue, Tool::Solo, Tool::Mute, Tool::Zoom, Tool::Fade, Tool::Marquee];

/// Stato dell'editor conservato nell'app.
#[derive(Clone, Debug)]
pub struct AteState {
    /// Pixel per tick e scorrimento orizzontale (pixel).
    pub ppt: f32,
    pub scroll: f32,
    /// Zoom della forma d'onda (ampiezza).
    pub amp: f32,
    /// Mostra Flex nell'editor.
    pub flex: bool,
    /// Mostra automazione (A).
    pub automation: bool,
    pub tool: Tool,
    /// Strumento Flex Pitch: 0 = nessuno, 1 = Vibrato, 2 = Volume.
    pub pitch_tool: u8,
    /// Note Flex Pitch selezionate: (file, inizio della nota).
    pub notes_sel: Vec<(u64, u64)>,
    /// Regione per cui è stato adattato lo zoom.
    pub fitted: Option<u64>,
    /// Domanda "Attivare il Flex sulla traccia?".
    pub ask_flex: Option<u64>,
}

impl Default for AteState {
    fn default() -> Self {
        AteState { ppt: 0.1, scroll: 0.0, amp: 1.0, flex: false, automation: false, tool: Tool::Pointer, pitch_tool: 0, notes_sel: Vec::new(), fitted: None, ask_flex: None }
    }
}

/// Traccia mostrata: quella della regione selezionata, altrimenti la traccia audio selezionata.
pub fn editor_track(app: &SonoraApp) -> Option<u64> {
    if let Some(t) = app.selected_region_raw().filter(|r| r.audio.is_some()).and_then(|r| app.track_of_region(r.id)) {
        return Some(t);
    }
    app.selected_track.filter(|t| app.project.track(*t).is_some_and(|x| x.is_audio()))
}

fn flex_mode(app: &SonoraApp, track: u64) -> Option<FlexMode> {
    match app.project.track(track).map(|t| &t.instrument) {
        Some(engine::Instrument::Audio(ap)) if ap.flex => Some(ap.flex_mode),
        _ => None,
    }
}

/// Note Flex Pitch di un clip (con tagli e unioni dell'utente).
fn pitch_notes(app: &mut SonoraApp, c: &engine::AudioClip) -> Option<(std::sync::Arc<(engine::flex::PitchTrack, Vec<PitchNote>)>, Vec<PitchNote>)> {
    let an = app.pool.request_pitch(c.file)?;
    let notes = engine::flex::resegment(&an.0, &an.1, &c.pitch_cuts, &c.pitch_merges);
    let notes = notes.into_iter().filter(|n| (n.end as u64) > c.offset && (n.start as u64) < c.offset + c.frames).collect();
    Some((an, notes))
}

fn edit_of(c: &engine::AudioClip, n: &PitchNote) -> FlexNoteEdit {
    c.flex_notes.iter().find(|e| e.start == n.start as u64 && e.end == n.end as u64).cloned().unwrap_or(FlexNoteEdit::new(n.start as u64, n.end as u64))
}

/// Altezza mostrata della nota (originale + modifica + trasposizione + correzione).
fn shown(c: &engine::AudioClip, n: &PitchNote, cents: f32) -> f32 {
    let s = n.pitch + (cents + c.pitch_cents) / 100.0;
    s + (engine::flex::scale_snap(s, c.pitch_scale) - s) * c.pitch_correction
}

fn commit_edit(app: &mut SonoraApp, rid: u64, e: FlexNoteEdit) {
    if let Some(g) = app.region_mut(rid) {
        for c in g.clips_mut() {
            c.flex_notes.retain(|x| !(x.start == e.start && x.end == e.end));
            if !e.is_neutral() {
                c.flex_notes.push(e.clone());
            }
        }
    }
}

const RULER: f32 = 18.0;
const EDGE: f32 = 8.0;

pub fn editor(app: &mut SonoraApp, ui: &mut Ui) {
    let Some(track) = editor_track(app) else { return };
    let mode = flex_mode(app, track);
    let pitch = app.ate.flex && mode == Some(FlexMode::Pitch);
    // Barra dei menu dell'editor.
    egui::Frame::new().fill(theme::MENU_LOCAL).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        // Riga 1: schede centrate, come in Logic (§7).
        ui.vertical_centered(|ui| {
            ui.horizontal(|ui| {
                crate::piano::tabs(app, ui, BottomTab::PianoRoll);
                for (m, l) in [(0u8, tx("Traccia", "Track")), (2, tx("File", "File"))] {
                    if crate::piano::tab(ui, l, app.audio_editor_mode == m).clicked() {
                        app.audio_editor_mode = m;
                    }
                }
                // Editor "Ritmo smart": con una fase successiva.
                ui.add_enabled(false, crate::theme::btnw(ui, tx("Ritmo smart", "Smart Tempo")));
            });
        });
        // Riga 2: menu dell'editor.
        ui.horizontal(|ui| {
            if app.audio_editor_mode == 2 {
                // Menu dell'editor file audio, come in Logic: File audio · Modifica · Funzioni · Vista.
                if let Some(clip) = app.selected_region_ref().and_then(|r| r.audio.clone()) {
                    crate::theme::menu_btn(ui, format!("{} ⌄", tx("File audio", "Audio File")), |ui| crate::filemenus::file_menu(app, ui, &clip));
                    crate::theme::menu_btn(ui, format!("{} ⌄", tx("Modifica", "Edit")), |ui| crate::filemenus::edit_menu(app, ui, &clip));
                    crate::theme::menu_btn(ui, format!("{} ⌄", tx("Funzioni", "Functions")), |ui| crate::filemenus::functions_menu(app, ui, &clip));
                    crate::theme::menu_btn(ui, format!("{} ⌄", tx("Vista", "View")), |ui| crate::filemenus::view_menu(app, ui, &clip));
                }
                return;
            }
            // Mostra/nascondi Flex.
            let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 18.0), Sense::click());
            ui.painter().rect_filled(rect, CornerRadius::same(3), if app.ate.flex { theme::ACCENT } else { Color32::from_gray(55) });
            crate::flexview::paint_flex_glyph(ui.painter(), rect.center(), if app.ate.flex { Color32::BLACK } else { Color32::from_gray(210) });
            if resp.on_hover_text(tx("Mostra/nascondi Flex", "Show/Hide Flex")).clicked() {
                app.ate.flex = !app.ate.flex;
                if app.ate.flex && mode.is_none() {
                    app.ate.ask_flex = Some(track);
                }
            }
            if app.ate.flex && mode.is_some() {
                crate::flexview::mode_menu(app, ui, track, 140.0);
            }
            ui.separator();
            crate::timeline::tool_picker(ui, &mut app.ate.tool, &ATE_TOOLS, tx("Strumento clic sinistro", "Left-click Tool"));
            if pitch {
                for (k, l, tip) in [(1u8, "~", tx("Strumento Vibrato", "Vibrato Tool")), (2, "◢", tx("Strumento Volume", "Volume Tool"))] {
                    if crate::theme::sel_label(ui, app.ate.pitch_tool == k, l).on_hover_text(tip).clicked() {
                        app.ate.pitch_tool = if app.ate.pitch_tool == k { 0 } else { k };
                    }
                }
            }
            ui.separator();
            // Zoom della forma d'onda e zoom orizzontale.
            ui.label(RichText::new(tx("Forma d'onda", "Waveform")).size(10.5).color(theme::TEXT_DIM));
            ui.add(egui::Slider::new(&mut app.ate.amp, 0.5..=16.0).logarithmic(true).show_value(false)).on_hover_text(tx("Zoom forma d'onda", "Waveform Zoom"));
            ui.label(RichText::new(tx("Zoom", "Zoom")).size(10.5).color(theme::TEXT_DIM));
            ui.add(egui::Slider::new(&mut app.ate.ppt, 0.005..=4.0).logarithmic(true).show_value(false));
            let a = app.ate.automation;
            if crate::theme::sel_label(ui, a, RichText::new("A").strong()).on_hover_text(tx("Mostra/nascondi automazione (A)", "Show/Hide Automation (A)")).clicked() {
                app.ate.automation = !a;
            }
            crate::theme::menu_btn(ui, tx("Modifica", "Edit"), |ui| edit_menu(app, ui, track));
        });
        if pitch {
            pitch_bar(app, ui, track);
        }
    });
    if let Some(t) = app.ate.ask_flex {
        ask_flex_dialog(app, ui.ctx(), t);
    }
    let full = ui.available_rect_before_wrap().shrink2(vec2(6.0, 4.0));
    let _ = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    if app.audio_editor_mode == 2 {
        if let Some(clip) = app.selected_region_ref().and_then(|r| r.audio.clone()) {
            crate::wave::file_editor(app, ui, &clip, full);
        }
        return;
    }
    track_view(app, ui, track, full);
}

/// Seconda barra con Flex Pitch: Time Quantize, Strength, Pitch Correction, Scale Quantize, Gain.
fn pitch_bar(app: &mut SonoraApp, ui: &mut Ui, track: u64) {
    let sel = app.selected_region_ids();
    let first = sel.first().and_then(|i| app.region_ref(*i)).cloned().or_else(|| app.project.track(track).and_then(|t| t.regions.iter().find(|r| r.audio.is_some()).cloned()));
    let Some(r) = first else { return };
    let ids: Vec<u64> = if sel.is_empty() { vec![r.id] } else { sel };
    let Some(c) = r.audio.clone() else { return };
    ui.horizontal(|ui| {
        let dim = |t: &str| RichText::new(t).size(10.5).color(theme::TEXT_DIM);
        ui.label(dim(tx("Quantizzazione tempo", "Time Quantize")));
        let mut q = r.quantize;
        let label = crate::reginsp::quant_values().into_iter().flatten().find(|v| v.grid == q && v.grid2 == 0 && !v.label.contains("Swing")).map(|v| v.label.to_string()).unwrap_or_else(|| tx("Non attivo", "Off").into());
        egui::ComboBox::from_id_salt("ate_tq").width(70.0).selected_text(label).show_ui(ui, |ui| {
            for v in crate::reginsp::quant_values().into_iter().take(3).flatten() {
                crate::theme::sel_value(ui, &mut q, v.grid, v.label);
            }
        });
        let mut st = r.p.strength() as f32;
        ui.label(dim(tx("Intensità", "Strength")));
        let sc = ui.add(egui::Slider::new(&mut st, 0.0..=100.0).show_value(false)).changed();
        if q != r.quantize || sc {
            for id in &ids {
                if let Some(g) = app.region_mut(*id) {
                    g.quantize = q;
                    g.p.q_strength = (st.round() as u8 != 100).then_some(st.round() as u8);
                }
            }
            crate::flexview::requantize_audio(app, &ids);
        }
        ui.separator();
        ui.label(dim(tx("Correzione intonazione", "Pitch Correction")));
        let mut corr = c.pitch_correction * 100.0;
        if ui.add(egui::Slider::new(&mut corr, 0.0..=100.0).show_value(false)).changed() {
            for id in &ids {
                if let Some(g) = app.region_mut(*id) {
                    for cc in g.clips_mut() {
                        cc.pitch_correction = corr / 100.0;
                    }
                }
            }
        }
        // Scale Quantize: tonica e tipo (spento = cromatica).
        let mut sq = c.pitch_scale;
        let roots = engine::NOTE_NAMES;
        egui::ComboBox::from_id_salt("ate_sq").width(80.0).selected_text(match sq { None => tx("Cromatica", "Chromatic").to_string(), Some((k, m)) => format!("{} {}", roots[k as usize % 12], if m { tx("minore", "minor") } else { tx("maggiore", "major") }) }).show_ui(ui, |ui| {
            crate::theme::sel_value(ui, &mut sq, None, tx("Cromatica", "Chromatic"));
            for minor in [false, true] {
                ui.separator();
                for (k, n) in roots.iter().enumerate() {
                    crate::theme::sel_value(ui, &mut sq, Some((k as u8, minor)), format!("{n} {}", if minor { tx("minore", "minor") } else { tx("maggiore", "major") }));
                }
            }
        })
        .response
        .on_hover_text(tx("Quantizza scala", "Scale Quantize"));
        if sq != c.pitch_scale {
            for id in &ids {
                if let Some(g) = app.region_mut(*id) {
                    for cc in g.clips_mut() {
                        cc.pitch_scale = sq;
                    }
                }
            }
        }
        // Guadagno delle note selezionate.
        if !app.ate.notes_sel.is_empty() {
            ui.separator();
            ui.label(dim(tx("Guadagno", "Gain")));
            let cur = notes_selected(app, track).first().map(|(_, _, e)| e.gain_db).unwrap_or(0.0);
            let mut g = cur;
            if ui.add(egui::Slider::new(&mut g, -30.0..=12.0).suffix(" dB").max_decimals(1)).changed() {
                for (rid, _, mut e) in notes_selected(app, track) {
                    e.gain_db = g;
                    commit_edit(app, rid, e);
                }
            }
        }
    });
}

/// Note selezionate: (regione, nota, modifica).
fn notes_selected(app: &mut SonoraApp, track: u64) -> Vec<(u64, PitchNote, FlexNoteEdit)> {
    let regs: Vec<Region> = app.project.track(track).map(|t| t.regions.iter().filter(|r| r.audio.is_some()).cloned().collect()).unwrap_or_default();
    let mut out = Vec::new();
    for r in regs {
        let c = r.audio.clone().unwrap();
        let Some((_, notes)) = pitch_notes(app, &c) else { continue };
        for n in notes {
            if app.ate.notes_sel.contains(&(c.file, n.start as u64)) {
                out.push((r.id, n.clone(), edit_of(&c, &n)));
            }
        }
    }
    out
}

fn ask_flex_dialog(app: &mut SonoraApp, ctx: &egui::Context, track: u64) {
    let mut close = false;
    egui::Modal::new(Id::unique("ate_ask_flex")).show(ctx, |ui| {
        ui.set_width(340.0);
        ui.label(tx("Il Flex non è attivo sulla traccia selezionata. Vuoi attivarlo?", "Flex is not turned on for the selected track. Do you want to turn it on?"));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                app.ate.flex = false;
                close = true;
            }
            if crate::theme::btn(ui, tx("Attiva", "Turn On")).clicked() {
                if let Some(engine::Instrument::Audio(ap)) = app.project.track_mut(track).map(|t| &mut t.instrument) {
                    ap.flex = true;
                }
                close = true;
            }
        });
    });
    if close {
        app.ate.ask_flex = None;
    }
}

fn edit_menu(app: &mut SonoraApp, ui: &mut Ui, track: u64) {
    let pitch = flex_mode(app, track) == Some(FlexMode::Pitch);
    if ui.add_enabled(pitch, crate::theme::btnw(ui, tx("Crea traccia MIDI dai dati Flex Pitch", "Create MIDI Track from Flex Pitch Data"))).clicked() {
        create_midi_from_pitch(app, track);
        ui.close();
    }
    ui.separator();
    if ui.add_enabled(pitch, crate::theme::btnw(ui, tx("Imposta su intonazione perfetta", "Set to Perfect Pitch"))).clicked() {
        set_pitch(app, track, true);
        ui.close();
    }
    if ui.add_enabled(pitch, crate::theme::btnw(ui, tx("Imposta su intonazione originale", "Set to Original Pitch"))).clicked() {
        set_pitch(app, track, false);
        ui.close();
    }
}

/// Note selezionate (o tutte quelle delle regioni selezionate) all'intonazione perfetta o originale.
fn set_pitch(app: &mut SonoraApp, track: u64, perfect: bool) {
    let mut targets = notes_selected(app, track);
    if targets.is_empty() {
        for id in app.selected_region_ids() {
            let Some(c) = app.region_ref(id).and_then(|r| r.audio.clone()) else { continue };
            if let Some((_, notes)) = pitch_notes(app, &c) {
                targets.extend(notes.iter().map(|n| (id, n.clone(), edit_of(&c, n))));
            }
        }
    }
    for (rid, n, mut e) in targets {
        let Some(c) = app.region_ref(rid).and_then(|r| r.audio.clone()) else { continue };
        if perfect {
            let cur = n.pitch + (e.cents + c.pitch_cents) / 100.0;
            e.cents += (cur.round() - cur) * 100.0;
            e.drift = 1.0;
            e.drift_end = None;
        } else {
            e = FlexNoteEdit::new(e.start, e.end);
        }
        commit_edit(app, rid, e);
    }
}

/// Edit > Crea traccia MIDI dai dati Flex Pitch: una regione MIDI per ogni regione audio.
pub fn create_midi_from_pitch(app: &mut SonoraApp, track: u64) {
    let regs: Vec<Region> = app.project.track(track).map(|t| t.regions.iter().filter(|r| r.audio.is_some()).cloned().collect()).unwrap_or_default();
    let mut made: Vec<Region> = Vec::new();
    for r in regs {
        let Some(g) = Geo::of(app, &r) else { continue };
        let c = g.clip.clone();
        let Some(data) = app.pool.files.get(&c.file).map(|l| l.data.clone()) else { continue };
        let m = engine::flex::mono(&data);
        let pt = engine::flex::detect_pitch(&m, data.sample_rate);
        let notes = engine::flex::resegment(&pt, &engine::flex::segment_notes(&pt, 70.0, data.sample_rate), &c.pitch_cuts, &c.pitch_merges);
        let mut out = Vec::new();
        for n in notes.iter().filter(|n| (n.start as u64) >= c.offset && (n.start as u64) < c.offset + c.frames) {
            let e = edit_of(&c, n);
            let p = shown(&c, n, e.cents).round().clamp(0.0, 127.0) as u8;
            let a = g.tick_of_src(app, n.start as f64).round() as i64 - r.start as i64;
            let b = g.tick_of_src(app, (n.end as u64).min(c.offset + c.frames) as f64).round() as i64 - r.start as i64;
            if a < 0 || b <= a {
                continue;
            }
            // Velocity dal livello della nota (e dal suo guadagno).
            let hop = pt.hop.max(1);
            let rms = pt.rms[(n.start / hop).min(pt.rms.len().saturating_sub(1))..(n.end / hop).min(pt.rms.len())].iter().fold(0.0f32, |m, v| m.max(*v));
            let db = 20.0 * (rms.max(1e-6)).log10() + e.gain_db;
            let vel = (127.0 + db * 2.0).clamp(20.0, 127.0) as u8;
            out.push(engine::Note::new(p, a as u64, (b - a) as u64, vel));
        }
        let id = app.project.alloc_id();
        made.push(Region::new(id, r.name.clone(), r.start, r.length, out));
    }
    if made.is_empty() {
        app.status = tx("Nessuna nota trovata", "No notes found").into();
        return;
    }
    let nid = app.project.add_track(engine::InstrumentKind::Synth);
    let mut t = app.project.tracks.pop().expect("traccia");
    t.regions = made;
    if let Some(src) = app.project.track(track) {
        t.name = engine::tf!("{} (MIDI)", "{} (MIDI)", src.name);
    }
    let at = app.project.tracks.iter().position(|x| x.id == track).map(|i| i + 1).unwrap_or(app.project.tracks.len());
    app.project.tracks.insert(at, t);
    app.selected_track = Some(nid);
    app.status = tx("Traccia MIDI creata dai dati Flex Pitch: scegli un suono nella Libreria", "MIDI track created from Flex Pitch data: choose a patch in the Library").into();
}

/// Vista della traccia con righello e regioni.
fn track_view(app: &mut SonoraApp, ui: &mut Ui, track: u64, full: Rect) {
    let ruler = Rect::from_min_size(full.min, vec2(full.width(), RULER));
    let lane = Rect::from_min_max(pos2(full.left(), ruler.bottom() + 1.0), full.max);
    // Adatta lo zoom alla regione appena aperta.
    let sel_region = app.selected_region_raw().filter(|r| r.audio.is_some()).cloned();
    if let Some(r) = &sel_region {
        if app.ate.fitted != Some(r.id) {
            app.ate.fitted = Some(r.id);
            let span = (r.length as f32 * 1.15).max(PPQ as f32);
            app.ate.ppt = (lane.width() / span).clamp(0.005, 4.0);
            app.ate.scroll = (r.start as f32 * app.ate.ppt - lane.width() * 0.06).max(0.0);
        }
    }
    // Rotella: scorrimento orizzontale; Ctrl+rotella: zoom attorno al puntatore.
    if ui.rect_contains_pointer(full) {
        let (scroll, zoom, ptr) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.pointer.hover_pos()));
        if (zoom - 1.0).abs() > 1e-3 {
            if let Some(p) = ptr {
                let t = (p.x - lane.left() + app.ate.scroll) / app.ate.ppt;
                app.ate.ppt = (app.ate.ppt * zoom).clamp(0.005, 4.0);
                app.ate.scroll = (t * app.ate.ppt - (p.x - lane.left())).max(0.0);
            }
        } else if scroll.x.abs() + scroll.y.abs() > 0.0 {
            app.ate.scroll = (app.ate.scroll - scroll.x - scroll.y).max(0.0);
        }
    }
    let view = View { left: lane.left(), ppt: app.ate.ppt, scroll: app.ate.scroll };
    let p = ui.painter().with_clip_rect(full);
    p.rect_filled(ruler, 0.0, theme::PANEL);
    p.rect_filled(lane, 0.0, theme::LANE);
    crate::timeline::draw_grid(&p, lane, view, &app.project);
    // Sessione 27 (manuale 13, «Use the cycle area»): area del ciclo nella parte alta del
    // righello (11 pt), modificabile come nell'area tracce; la parte bassa posiziona la testina.
    let cycle_zone = Rect::from_min_max(ruler.min, pos2(ruler.right(), ruler.top() + 11.0));
    let cyc = crate::cycleruler::paint(&p, cycle_zone, view, &app.project);
    let seek_zone = Rect::from_min_max(pos2(ruler.left(), cycle_zone.bottom()), ruler.max);
    // Righello: numeri di battuta; clic = cursore di riproduzione.
    for b in app.project.bars_between(view.tick(ruler.left()).max(0.0) as u64, view.tick(ruler.right()) as u64 + 1) {
        let x = view.x(b.start as f64);
        let on = app.project.loop_enabled && x >= cyc.0 && x < cyc.1;
        p.line_segment([pos2(x, ruler.top() + 8.0), pos2(x, ruler.bottom())], Stroke::new(1.0, theme::TEXT_DIM));
        if b.len as f32 * view.ppt > 24.0 || b.index % 4 == 0 {
            p.text(pos2(x + 3.0, ruler.top() + 1.0), Align2::LEFT_TOP, format!("{}", b.index + 1), FontId::proportional(10.0), if on { Color32::BLACK } else { theme::TEXT_DIM });
        }
    }
    let step = app.tstep(view.ppt);
    crate::cycleruler::interact(app, ui, cycle_zone, view, step, Id::unique("ate_cycle"));
    let rr = ui.interact(seek_zone, Id::unique("ate_ruler"), Sense::click_and_drag());
    if rr.clicked() || rr.dragged() {
        if let Some(h) = rr.interact_pointer_pos() {
            app.seek(view.tick(h.x).max(0.0) as u64);
        }
    }
    // Sfondo: clic deseleziona; trascinamento nella metà inferiore = riquadro.
    let bg = ui.interact(lane, Id::unique("ate_bg"), Sense::click_and_drag());
    if bg.clicked() {
        app.clear_region_selection();
        app.ate.notes_sel.clear();
    }
    marquee_drag(app, ui, &bg, lane, view, track);

    let color = app.project.track(track).map(|t| theme::track_color(t.color)).unwrap_or(theme::ACCENT);
    let regions: Vec<Region> = app.project.track(track).map(|t| t.regions.clone()).unwrap_or_default();
    let mode = flex_mode(app, track);
    for r in &regions {
        let rect = Rect::from_min_max(pos2(view.x(r.start as f64), lane.top() + 2.0), pos2(view.x(r.end() as f64), lane.bottom() - 2.0));
        if rect.right() < lane.left() || rect.left() > lane.right() {
            continue;
        }
        let sel = app.is_region_selected(r.id);
        crate::timeline::paint_region(&p, r, rect, color, sel, false);
        let wave_area = Rect::from_min_max(pos2(rect.left(), rect.top() + 16.0), pos2(rect.right(), rect.bottom() - 2.0));
        let pitch_view = app.ate.flex && mode == Some(FlexMode::Pitch) && r.audio.is_some();
        let amp = app.ate.amp;
        let wa = Rect::from_center_size(wave_area.center(), vec2(wave_area.width(), wave_area.height() * amp));
        crate::wave::paint_wave(&p.with_clip_rect(wave_area.intersect(lane)), &app.project, &app.pool, r, wa, lane, |x| view.tick(x), Color32::from_white_alpha(if pitch_view { 45 } else if r.muted { 70 } else { 175 }));
        let resp = ui.interact(rect.intersect(lane), Id::unique(("ate_region", r.id)), Sense::click_and_drag());
        if pitch_view {
            if pitch_region(app, ui, &resp, r, rect, view, track) {
                continue;
            }
        } else if app.ate.flex && mode.is_some() && r.audio.is_some() {
            crate::flexview::paint(app, &p, r, rect, view);
            if app.ate.tool == Tool::Pointer || app.ate.tool == Tool::Eraser {
                let body = Rect::from_min_max(pos2(rect.left(), rect.top() + 14.0), rect.max);
                let press = ui.input(|i| i.pointer.press_origin()).or(resp.hover_pos());
                if press.is_some_and(|q| body.contains(q)) && crate::flexview::interact(app, ui, &resp, r, rect, view, track, app.ate.tool) {
                    continue;
                }
            }
        }
        region_interact(app, ui, &resp, r, rect, view, track);
    }
    // Automazione sulla forma d'onda.
    if app.ate.automation {
        if let Some(i) = app.project.tracks.iter().position(|t| t.id == track) {
            let lr = Rect::from_min_max(pos2(lane.left(), lane.top() + lane.height() * 0.35), lane.max);
            crate::automation::lane(app, ui, i, lr, view);
        }
    }
    // Riquadro.
    if let Some(m) = app.marquee.clone().filter(|m| m.tracks.contains(&track)) {
        let r = Rect::from_x_y_ranges(view.x(m.start as f64)..=view.x(m.end as f64), lane.y_range());
        p.rect_filled(r, 0.0, theme::ACCENT.gamma_multiply(0.15));
        p.rect_stroke(r, 0.0, Stroke::new(1.0, theme::ACCENT), StrokeKind::Inside);
    }
    let pos = app.position();
    let x = view.x(pos);
    if x >= lane.left() && x <= lane.right() {
        p.line_segment([pos2(x, full.top()), pos2(x, full.bottom())], Stroke::new(crate::prefs::playhead_width(1.2), theme::PLAYHEAD));
    }
    if app.pool.flex_busy() > 0 {
        p.text(lane.right_top() + vec2(-8.0, 4.0), Align2::RIGHT_TOP, tx("Elaborazione…", "Processing…"), FontId::proportional(11.0), theme::ACCENT);
        ui.ctx().request_repaint();
    }
}

fn marquee_drag(app: &mut SonoraApp, ui: &mut Ui, resp: &egui::Response, lane: Rect, view: View, track: u64) {
    let g = app.tstep(view.ppt);
    let key = Id::unique("ate_marquee");
    if resp.drag_started() {
        if let Some(o) = ui.input(|i| i.pointer.press_origin()) {
            ui.data_mut(|d| d.insert_temp(key, view.tick(o.x)));
        }
    }
    if resp.dragged() {
        if let (Some(a), Some(h)) = (ui.data(|d| d.get_temp::<f64>(key)), resp.interact_pointer_pos()) {
            let b = view.tick(h.x.clamp(lane.left(), lane.right()));
            let (s, e) = (crate::snap::round(&app.project, g, a.min(b)), crate::snap::round(&app.project, g, a.max(b)));
            app.marquee = (e > s).then(|| crate::app::MarqueeSel { start: s, end: e, tracks: vec![track] });
        }
    }
    if resp.drag_stopped() {
        ui.data_mut(|d| d.remove::<f64>(key));
    }
}

/// Clic, spostamento, copia, ritaglio e strumenti su una regione dell'editor.
fn region_interact(app: &mut SonoraApp, ui: &mut Ui, resp: &egui::Response, r: &Region, rect: Rect, view: View, track: u64) {
    let rid = r.id;
    let tool = app.ate.tool;
    let g = app.tstep(view.ppt);
    let lower = |p: Pos2| p.y > rect.center().y;
    let corner = |p: Pos2| -> u8 {
        if !lower(p) {
            0
        } else if p.x < rect.left() + EDGE {
            1
        } else if p.x > rect.right() - EDGE {
            2
        } else {
            0
        }
    };
    let key = Id::unique(("ate_drag", rid));
    // Cursore: ritaglio negli angoli inferiori, riquadro nel resto della metà inferiore.
    if tool == Tool::Pointer {
        if let Some(h) = resp.hover_pos() {
            ui.ctx().set_cursor_icon(if corner(h) > 0 { CursorIcon::ResizeHorizontal } else if lower(h) { CursorIcon::Crosshair } else { CursorIcon::Grab });
        }
    }
    resp.context_menu(|ui| {
        if !app.is_region_selected(rid) {
            app.select_region(track, rid);
        }
        if crate::theme::btn(ui, tx("Elimina", "Delete")).clicked() {
            app.delete_selection();
            ui.close();
        }
        if r.audio.is_some() {
            crate::flexview::slice_items(app, ui, rid);
        }
    });
    match tool {
        Tool::Fade => {
            crate::timeline::fade_tool(app, ui, resp, rect, r, view, track);
            return;
        }
        Tool::Eraser => {
            if resp.clicked() {
                app.select_region(track, rid);
                app.delete_selection();
            }
            return;
        }
        Tool::Scissors => {
            if let Some(h) = resp.hover_pos() {
                let x = view.x(crate::snap::round(&app.project, g, view.tick(h.x)) as f64);
                ui.painter().line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, Color32::WHITE));
            }
            if resp.clicked() {
                if let Some(h) = resp.interact_pointer_pos() {
                    let at = crate::snap::round(&app.project, g, view.tick(h.x));
                    app.split_region(rid, at);
                }
            }
            return;
        }
        Tool::Glue => {
            if resp.clicked() {
                if !app.is_region_selected(rid) {
                    app.toggle_region_selection(track, rid);
                }
                app.glue_regions(rid);
            }
            return;
        }
        Tool::Mute => {
            if resp.clicked() {
                if let Some(x) = app.region_mut(rid) {
                    x.muted = !x.muted;
                }
            }
            return;
        }
        Tool::Solo => {
            if resp.is_pointer_button_down_on() && app.solo_tool.is_none() {
                if let Some(p) = resp.interact_pointer_pos() {
                    app.solo_tool = Some(rid);
                    app.audio.send(engine::Command::SoloRegions(vec![rid]));
                    app.seek(view.tick(p.x) as u64);
                    if !app.playing() {
                        app.toggle_play();
                    }
                }
            }
            return;
        }
        Tool::Zoom => {
            if resp.clicked() {
                let alt = ui.input(|i| i.modifiers.alt);
                let f = if alt { 0.5 } else { 2.0 };
                if let Some(h) = resp.interact_pointer_pos() {
                    let t = view.tick(h.x) as f32;
                    app.ate.ppt = (app.ate.ppt * f).clamp(0.005, 4.0);
                    app.ate.scroll = (t * app.ate.ppt - (h.x - view.left)).max(0.0);
                }
            }
            return;
        }
        Tool::Marquee => {
            marquee_drag(app, ui, resp, rect, view, track);
            return;
        }
        _ => {}
    }
    // Puntatore.
    if resp.clicked() {
        if ui.input(|i| i.modifiers.shift) {
            app.toggle_region_selection(track, rid);
        } else {
            app.select_region(track, rid);
        }
    }
    if resp.drag_started() {
        let Some(o) = ui.input(|i| i.pointer.press_origin()) else { return };
        let c = corner(o);
        if c == 0 && lower(o) {
            // Metà inferiore: selezione a riquadro.
            ui.data_mut(|d| d.insert_temp(key, (9u8, 0.0f32, r.start, r.length)));
            marquee_drag(app, ui, resp, rect, view, track);
            return;
        }
        if !app.is_region_selected(rid) {
            app.select_region(track, rid);
        }
        let alt = ui.input(|i| i.modifiers.alt);
        let mut target = rid;
        if c == 0 && alt {
            // Alt: si trascina una copia.
            let id = app.project.alloc_id();
            let mut copy = r.clone();
            copy.id = id;
            if let Some(t) = app.project.track_mut(track) {
                t.regions.push(copy);
            }
            app.select_region(track, id);
            target = id;
        }
        ui.data_mut(|d| d.insert_temp(Id::unique(("ate_target", rid)), target));
        ui.data_mut(|d| d.insert_temp(key, (c, 0.0f32, r.start, r.length)));
    }
    let Some((kind, mut acc, s0, l0)) = ui.data(|d| d.get_temp::<(u8, f32, u64, u64)>(key)) else { return };
    if kind == 9 {
        marquee_drag(app, ui, resp, rect, view, track);
        if resp.drag_stopped() {
            ui.data_mut(|d| d.remove::<(u8, f32, u64, u64)>(key));
        }
        return;
    }
    let target: u64 = ui.data(|d| d.get_temp(Id::unique(("ate_target", rid)))).unwrap_or(rid);
    if resp.dragged() {
        acc += resp.drag_delta().x;
        ui.data_mut(|d| d.insert_temp(key, (kind, acc, s0, l0)));
        let dt = (acc / view.ppt) as f64;
        match kind {
            0 => {
                let ns = crate::snap::moved(&app.project, g, app.snap.relative, s0, s0 as f64 + dt);
                if let Some(x) = app.region_mut(target) {
                    x.start = ns;
                }
                crate::piano::help_tag(ui, resp.interact_pointer_pos().unwrap_or_default(), &[(tx("Posizione", "Position"), app.project.format_position(ns))]);
            }
            1 => {
                let ns = crate::snap::round(&app.project, g, s0 as f64 + dt).min(s0 + l0 - 1);
                if let Some(orig) = app.region_ref(rid).cloned() {
                    crate::timeline::trim_region_start(app, &orig, ns);
                }
                let now = app.region_ref(rid).map(|x| (x.start, x.length)).unwrap_or((s0, l0));
                crate::piano::help_tag(ui, resp.interact_pointer_pos().unwrap_or_default(), &[(tx("Durata", "Length"), app.project.format_length(now.0, now.1)), (tx("Ritaglio", "Trim"), engine::tf!("{:+} tick", "{:+} ticks", now.0 as i64 - s0 as i64))]);
            }
            2 => {
                let end = crate::snap::round(&app.project, g, (s0 + l0) as f64 + dt).max(s0 + 1);
                resize_audio_end(app, rid, end);
                let now = app.region_ref(rid).map(|x| x.length).unwrap_or(l0);
                crate::piano::help_tag(ui, resp.interact_pointer_pos().unwrap_or_default(), &[(tx("Durata", "Length"), app.project.format_length(s0, now)), (tx("Ritaglio", "Trim"), engine::tf!("{:+} tick", "{:+} ticks", now as i64 - l0 as i64))]);
            }
            _ => {}
        }
    }
    if resp.drag_stopped() {
        ui.data_mut(|d| d.remove::<(u8, f32, u64, u64)>(key));
        // Come in Logic: la parte di un'altra regione coperta da quella spostata viene tagliata.
        crate::dragmode::resolve_overlaps(app, track, false);
    }
}

/// Nuova fine di una regione audio (fino alla fine del file).
fn resize_audio_end(app: &mut SonoraApp, rid: u64, end: u64) {
    let Some(r) = app.region_ref(rid).cloned() else { return };
    let Some(c) = r.audio.clone() else {
        if let Some(g) = app.region_mut(rid) {
            g.length = end - r.start;
        }
        return;
    };
    let Some(f) = app.project.audio_file(c.file).cloned() else { return };
    let secs = app.project.tick_to_seconds(end as f64) - app.project.tick_to_seconds(r.start as f64);
    let src_end = c.to_src(c.to_play(c.offset as f64) + secs * f.sample_rate as f64);
    let frames = ((src_end - c.offset as f64).round().max(1.0) as u64).min(f.frames.saturating_sub(c.offset).max(1));
    let mut c2 = c.clone();
    c2.frames = frames;
    let len = app.project.audio_len_ticks(r.start, c2.play_frames(), f.sample_rate);
    if let Some(g) = app.region_mut(rid) {
        g.length = len;
        if let Some(gc) = g.audio.as_mut() {
            gc.frames = frames;
        }
    }
}

/// Note Flex Pitch disegnate sulla regione, con hotspot e strumenti. `true` = evento gestito.
fn pitch_region(app: &mut SonoraApp, ui: &mut Ui, resp: &egui::Response, r: &Region, rect: Rect, view: View, track: u64) -> bool {
    let Some(g) = Geo::of(app, r) else { return false };
    let c = g.clip.clone();
    let body = Rect::from_min_max(pos2(rect.left(), rect.top() + 14.0), rect.max);
    let p = ui.painter().with_clip_rect(body.intersect(ui.clip_rect()));
    let Some((an, notes)) = pitch_notes(app, &c) else {
        p.text(body.center(), Align2::CENTER_CENTER, tx("Analisi delle note…", "Analyzing notes…"), FontId::proportional(11.0), theme::TEXT_DIM);
        ui.ctx().request_repaint();
        return false;
    };
    if notes.is_empty() {
        return false;
    }
    let track_an = &an.0;
    let lo = notes.iter().map(|n| shown(&c, n, edit_of(&c, n).cents)).fold(f32::MAX, f32::min).floor() - 2.0;
    let hi = notes.iter().map(|n| shown(&c, n, edit_of(&c, n).cents)).fold(f32::MIN, f32::max).ceil() + 2.0;
    let row_h = body.height() / (hi - lo).max(1.0);
    let y_of = |pitch: f32| body.bottom() - (pitch - lo + 0.5) * row_h;
    let x_src = |s: f64| view.x(g.tick_of_src(app, s));
    // Righe dei semitoni.
    for k in lo.ceil() as i32..=hi as i32 {
        let black = matches!(k.rem_euclid(12), 1 | 3 | 6 | 8 | 10);
        if !black {
            p.line_segment([pos2(body.left(), y_of(k as f32)), pos2(body.right(), y_of(k as f32))], Stroke::new(1.0, theme::GRID.gamma_multiply(0.7)));
        }
    }
    let drag_key = Id::unique(("ate_pitch_drag", r.id));
    // (indice nota, tipo, accumulo x, accumulo y): tipo 0 = sposta, 1 = bordo sx, 2 = bordo dx,
    // 3..8 = hotspot (deriva inizio, vibrato, deriva fine, guadagno, altezza fine, formanti),
    // 10 = strumento Vibrato, 11 = strumento Volume, 20 = riquadro.
    let mut drag: Option<(usize, u8, f32, f32)> = ui.data(|d| d.get_temp(drag_key));
    let mut rects: Vec<(usize, Rect)> = Vec::new();
    let color = app.project.track(track).map(|t| theme::track_color(t.color)).unwrap_or(theme::ACCENT);
    for (ni, n) in notes.iter().enumerate() {
        let e = edit_of(&c, n);
        let mut cents = e.cents;
        let mut dx = 0.0;
        if let Some((di, kind, ax, ay)) = drag {
            if di == ni && kind == 0 {
                let raw = -ay / row_h * 100.0;
                cents += if ui.input(|i| i.modifiers.shift) { raw.round() } else { (raw / 100.0).round() * 100.0 };
                dx = ax;
            }
        }
        let pitch = shown(&c, n, cents);
        let x0 = x_src(n.start as f64) + dx;
        let x1 = x_src((n.end as u64).min(c.offset + c.frames) as f64) + dx;
        let y = y_of(pitch);
        let nr = Rect::from_min_max(pos2(x0, y - row_h * 0.45), pos2(x1.max(x0 + 3.0), y + row_h * 0.45));
        rects.push((ni, nr));
        let selected = app.ate.notes_sel.contains(&(c.file, n.start as u64));
        let edited = !e.is_neutral();
        p.rect_filled(nr, CornerRadius::same(3), if edited { theme::ACCENT.gamma_multiply(0.85) } else { color.gamma_multiply(0.8) });
        if selected {
            p.rect_stroke(nr, CornerRadius::same(3), Stroke::new(1.5, Color32::WHITE), StrokeKind::Inside);
        }
        // Curva dell'intonazione con deriva e vibrato.
        let hop = track_an.hop.max(1);
        let (fa, fb) = (n.start / hop, (n.end / hop).min(track_an.f0.len()));
        let mut prev: Option<Pos2> = None;
        for kk in fa..fb {
            let f0 = track_an.f0[kk];
            if f0 <= 0.0 {
                prev = None;
                continue;
            }
            let m = engine::flex::hz_to_midi(f0);
            let u = if fb > fa + 1 { (kk - fa) as f32 / (fb - fa - 1) as f32 } else { 0.0 };
            let dk = e.drift * (1.0 - u) + e.end_drift() * u;
            let dev = (m - n.pitch) * (1.0 - dk) * e.vibrato.min(2.0).max(0.0).max(1.0 - dk);
            let pt = pos2(x_src((kk * hop) as f64) + dx, y_of(pitch + dev));
            if let Some(q) = prev {
                p.line_segment([q, pt], Stroke::new(1.0, Color32::from_white_alpha(190)));
            }
            prev = Some(pt);
        }
        // Hotspot della nota selezionata.
        if selected && nr.width() > 24.0 {
            for (k, hp) in hotspots(nr).iter().enumerate() {
                p.circle_filled(*hp, 3.0, Color32::WHITE);
                let _ = k;
            }
        }
    }
    let shift = ui.input(|i| i.modifiers.shift);
    let hover = resp.hover_pos();
    let hit = |pt: Pos2| rects.iter().find(|(_, r)| r.expand(2.0).contains(pt)).map(|(i, r)| (*i, *r));
    if let Some(h) = hover {
        if let Some((_, nr)) = hit(h) {
            let edge = h.x < nr.left() + 5.0 || h.x > nr.right() - 5.0;
            ui.ctx().set_cursor_icon(if edge { CursorIcon::ResizeHorizontal } else { CursorIcon::Grab });
        }
    }
    let tool = app.ate.tool;
    // Menu contestuale della nota.
    if resp.secondary_clicked() {
        if let Some((ni, _)) = resp.interact_pointer_pos().and_then(hit) {
            let key = (c.file, notes[ni].start as u64);
            if !app.ate.notes_sel.contains(&key) {
                app.ate.notes_sel = vec![key];
            }
        }
    }
    let mut menu_used = false;
    resp.context_menu(|ui| {
        menu_used = true;
        if crate::theme::btn(ui, tx("Imposta su intonazione perfetta", "Set to Perfect Pitch")).clicked() {
            set_pitch(app, track, true);
            ui.close();
        }
        if crate::theme::btn(ui, tx("Imposta su intonazione originale", "Set to Original Pitch")).clicked() {
            set_pitch(app, track, false);
            ui.close();
        }
    });
    if menu_used {
        return true;
    }
    // Forbici: taglia la nota; Unisci: unisce le note selezionate.
    if tool == Tool::Scissors && resp.clicked() {
        if let Some(h) = resp.interact_pointer_pos() {
            if hit(h).is_some() {
                let s = c.to_src(g.play_of_tick(app, view.tick(h.x))).round() as u64;
                if let Some(x) = app.region_mut(r.id) {
                    for cc in x.clips_mut() {
                        cc.pitch_cuts.push(s);
                    }
                }
                return true;
            }
        }
    }
    if tool == Tool::Glue && resp.clicked() {
        let sel: Vec<u64> = notes.iter().filter(|n| app.ate.notes_sel.contains(&(c.file, n.start as u64))).map(|n| n.start as u64).collect();
        if sel.len() >= 2 {
            let merges: Vec<u64> = sel[1..].to_vec();
            if let Some(x) = app.region_mut(r.id) {
                for cc in x.clips_mut() {
                    cc.pitch_merges.extend(merges.iter().copied());
                }
            }
            app.ate.notes_sel.retain(|s| !merges.contains(&s.1));
        }
        return true;
    }
    if resp.drag_started() {
        let Some(o) = ui.input(|i| i.pointer.press_origin()) else { return true };
        match hit(o) {
            Some((ni, nr)) => {
                let key = (c.file, notes[ni].start as u64);
                if !app.ate.notes_sel.contains(&key) {
                    if !shift {
                        app.ate.notes_sel.clear();
                    }
                    app.ate.notes_sel.push(key);
                }
                let hs = hotspots(nr);
                let kind = if app.ate.pitch_tool == 1 {
                    10
                } else if app.ate.pitch_tool == 2 {
                    11
                } else if let Some(k) = hs.iter().position(|h| h.distance(o) < 6.0).filter(|_| nr.width() > 24.0) {
                    3 + k as u8
                } else if o.x < nr.left() + 5.0 {
                    1
                } else if o.x > nr.right() - 5.0 {
                    2
                } else {
                    0
                };
                drag = Some((ni, kind, 0.0, 0.0));
            }
            None => {
                if !shift {
                    app.ate.notes_sel.clear();
                }
                drag = Some((usize::MAX, 20, 0.0, 0.0));
            }
        }
    } else if resp.clicked() {
        match resp.interact_pointer_pos().and_then(hit) {
            Some((ni, _)) => {
                let key = (c.file, notes[ni].start as u64);
                if shift {
                    if let Some(i) = app.ate.notes_sel.iter().position(|k| *k == key) {
                        app.ate.notes_sel.remove(i);
                    } else {
                        app.ate.notes_sel.push(key);
                    }
                } else {
                    app.ate.notes_sel = vec![key];
                }
                app.select_region(track, r.id);
            }
            None => {
                app.ate.notes_sel.clear();
                app.select_region(track, r.id);
            }
        }
        return true;
    }
    if let Some((ni, kind, ax, ay)) = drag.as_mut() {
        if resp.dragged() {
            let d = resp.drag_delta();
            *ax += d.x;
            *ay += d.y;
            // Asse dominante per lo spostamento della nota.
            if *kind == 0 && ax.abs() < 4.0 && ay.abs() < 4.0 {
            } else if *kind == 0 {
                if ax.abs() > ay.abs() * 1.5 {
                    *ay = 0.0;
                } else {
                    *ax = 0.0;
                }
            }
            let dyv = -d.y;
            if (3..=8).contains(kind) || *kind == 10 || *kind == 11 {
                let n = &notes[*ni];
                let mut e = edit_of(&c, n);
                match *kind {
                    3 => e.drift = (e.drift + dyv / 60.0).clamp(0.0, 1.0),
                    4 | 10 => e.vibrato = (e.vibrato + dyv / 60.0).clamp(0.0, 2.0),
                    5 => e.drift_end = Some((e.end_drift() + dyv / 60.0).clamp(0.0, 1.0)),
                    6 | 11 => e.gain_db = (e.gain_db + dyv / 4.0).clamp(-30.0, 12.0),
                    7 => e.cents = (e.cents + dyv).clamp(-2400.0, 2400.0),
                    8 => e.formant = (e.formant + dyv * 2.0).clamp(-1200.0, 1200.0),
                    _ => {}
                }
                commit_edit(app, r.id, e);
            }
            if *kind == 20 {
                if let (Some(o), Some(h)) = (ui.input(|i| i.pointer.press_origin()), resp.interact_pointer_pos()) {
                    let band = Rect::from_two_pos(o, h);
                    p.rect_stroke(band, 0.0, Stroke::new(1.0, theme::ACCENT), StrokeKind::Inside);
                    for (i, nr) in &rects {
                        let k = (c.file, notes[*i].start as u64);
                        if nr.intersects(band) && !app.ate.notes_sel.contains(&k) {
                            app.ate.notes_sel.push(k);
                        }
                    }
                }
            }
        }
        if resp.drag_stopped() {
            let (ni, kind, ax, ay) = (*ni, *kind, *ax, *ay);
            drag = None;
            if kind == 0 && ni < notes.len() {
                let n = notes[ni].clone();
                if ay.abs() > 0.0 {
                    let mut e = edit_of(&c, &n);
                    let raw = -ay / row_h * 100.0;
                    e.cents += if shift { raw.round() } else { (raw / 100.0).round() * 100.0 };
                    commit_edit(app, r.id, e);
                }
                if ax.abs() > 0.0 {
                    move_note(app, r, &g, &notes, ni, ax / view.ppt, true, true);
                }
            }
            if kind == 1 || kind == 2 {
                move_note(app, r, &g, &notes, ni, ax / view.ppt, kind == 1, kind == 2);
            }
        }
    }
    ui.data_mut(|d| match drag {
        Some(v) => {
            d.insert_temp(drag_key, v);
        }
        None => d.remove::<(usize, u8, f32, f32)>(drag_key),
    });
    if drag.is_some() || hover.and_then(hit).is_some() {
        return true;
    }
    // Clic sullo sfondo della regione (metà superiore): selezione e spostamento normali.
    false
}

/// Posizioni dei sei hotspot di una nota: in alto deriva iniziale, vibrato, deriva finale; in
/// basso guadagno, altezza fine, formanti.
fn hotspots(nr: Rect) -> [Pos2; 6] {
    let (l, c, rr) = (nr.left() + 4.0, nr.center().x, nr.right() - 4.0);
    let (t, b) = (nr.top() + 2.0, nr.bottom() - 2.0);
    [pos2(l, t), pos2(c, t), pos2(rr, t), pos2(l, b), pos2(c, b), pos2(rr, b)]
}

/// Sposta nel tempo una nota Flex Pitch (o solo un suo bordo) con marcatori Flex: i bordi delle
/// note vicine restano fermi, il materiale in mezzo viene compresso o allungato.
#[allow(clippy::too_many_arguments)]
fn move_note(app: &mut SonoraApp, r: &Region, g: &Geo, notes: &[PitchNote], ni: usize, dticks: f32, left: bool, right: bool) {
    let c = &g.clip;
    let n = &notes[ni];
    let tick_shift = |src: u64| -> f64 {
        let t = g.tick_of_src(app, src as f64) + dticks as f64;
        g.play_of_tick(app, t)
    };
    let mut v: Vec<FlexMarker> = c.flex_markers.clone();
    let mut put = |src: u64, dst: f64| {
        v.retain(|m| m.src != src);
        v.push(FlexMarker::new(src, dst));
    };
    let a = n.start as u64;
    let b = (n.end as u64).min(c.offset + c.frames - 1);
    // Ancore: fine della nota precedente e inizio della successiva (o i bordi della regione).
    let prev = if ni > 0 { notes[ni - 1].end as u64 } else { c.offset + 1 };
    let next = notes.get(ni + 1).map(|x| x.start as u64).unwrap_or(c.offset + c.frames - 1);
    if prev < a {
        put(prev, c.to_play(prev as f64));
    }
    if next > b {
        put(next, c.to_play(next as f64));
    }
    if left {
        put(a, tick_shift(a));
    } else {
        put(a, c.to_play(a as f64));
    }
    if right {
        put(b, tick_shift(b));
    } else {
        put(b, c.to_play(b as f64));
    }
    v.sort_by_key(|m| m.src);
    // La mappa deve restare crescente.
    if v.windows(2).any(|w| w[1].dst <= w[0].dst + 1.0) {
        app.status = tx("Spostamento troppo ampio per la nota", "Note move too large").into();
        return;
    }
    if let Some(x) = app.region_mut(r.id).and_then(|x| x.audio.as_mut()) {
        x.flex_markers = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotspots_layout() {
        let h = hotspots(Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 20.0)));
        assert!(h[0].x < h[1].x && h[1].x < h[2].x);
        assert!(h[0].y < h[3].y);
    }
}
