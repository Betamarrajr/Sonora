//! Pannello laterale: parametri di progetto, regione, traccia, strumento ed effetti.

use crate::app::SonoraApp;
use crate::plugins::plugin_ref_from;
use crate::theme;
use eframe::egui::{self, RichText, Ui};
use engine::lang::tx;
use engine::{DrumParams, Instrument, SynthParams, Waveform};

/// Riga d'intestazione dell'Inspector come in Logic (AX base_principale_1440x900_IT.json):
/// alta 38 pt, triangolo di apertura a sinistra (0…29), etichetta grigia (#b5b5b5) a x 30 e
/// valore bianco in semigrassetto, accorciato al centro; linea #3f3f3f in fondo. Chiusa di
/// default (triangolo 0). Restituisce se è aperta.
pub fn logic_header(ui: &mut Ui, key: &str, label: &str, value: &str) -> bool {
    let id = egui::Id::new(("insp_hdr", key));
    let mut open: bool = ui.data_mut(|d| d.get_persisted(id)).unwrap_or(false);
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 38.0), egui::Sense::click());
    if resp.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_persisted(id, open));
    }
    let p = ui.painter();
    p.rect_filled(rect, 0.0, INSP_HEAD_BG);
    p.line_segment([egui::pos2(rect.left(), rect.bottom() - 0.5), egui::pos2(rect.right(), rect.bottom() - 0.5)], egui::Stroke::new(1.0, egui::Color32::from_rgb(0x3f, 0x3f, 0x3f)));
    let c = egui::pos2(rect.left() + 14.0, rect.center().y);
    let g = if open { crate::widgets::Glyph::ChevronDown } else { crate::widgets::Glyph::ChevronRight };
    crate::widgets::paint_glyph(p, c, g, egui::Color32::from_gray(0xda));
    let lf = egui::FontId::proportional(13.0);
    let lg = p.layout_no_wrap(label.to_string(), lf, egui::Color32::from_gray(0xb5));
    let lx = rect.left() + 31.0;
    let y = rect.center().y;
    let lw = lg.size().x;
    p.galley(egui::pos2(lx, y - lg.size().y / 2.0), lg, egui::Color32::from_gray(0xb5));
    let vf = egui::FontId::new(13.0, egui::FontFamily::Name("bold".into()));
    let vx = lx + lw + 4.0;
    let max_w = rect.right() - 9.0 - vx;
    let chars: Vec<char> = value.chars().collect();
    let mut shown = value.to_string();
    let mut keep = chars.len();
    while p.layout_no_wrap(shown.clone(), vf.clone(), egui::Color32::WHITE).size().x > max_w && keep > 2 {
        keep -= 1;
        shown = crate::mixer::middle_ellipsis(&chars, keep);
    }
    p.text(egui::pos2(vx, y), egui::Align2::LEFT_CENTER, shown, vf, egui::Color32::WHITE);
    open
}

/// Fondo delle righe d'intestazione dell'Inspector (#474747) e delle strip (#575757).
pub const INSP_HEAD_BG: egui::Color32 = egui::Color32::from_rgb(0x26, 0x26, 0x26);
pub const INSP_STRIP_BG: egui::Color32 = egui::Color32::from_rgb(0x26, 0x26, 0x26);

fn section(ui: &mut Ui, title: &str, open: bool, add: impl FnOnce(&mut Ui)) {
    // L'id non dipende dal nome mostrato dopo i due punti ("Traccia: Strum. 1").
    let key = title.split(':').next().unwrap_or(title).to_string();
    // In Logic l'intestazione della sezione è una fascia più scura con il
    // triangolino di apertura e il testo chiaro; le righe stanno sul fondo
    // leggermente più chiaro dell'inspector.
    let _ = ui.scope(|ui| {
        let st = ui.style_mut();
        st.visuals.widgets.noninteractive.weak_bg_fill = theme::INSPECTOR_HEAD;
        st.visuals.widgets.noninteractive.bg_fill = theme::INSPECTOR_HEAD;
        st.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::NONE;
        st.visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::ZERO;
        st.visuals.widgets.hovered.weak_bg_fill = theme::mix(theme::INSPECTOR_HEAD, egui::Color32::WHITE, 0.10);
        egui::CollapsingHeader::new(RichText::new(title).size(11.5).strong().color(theme::INSPECTOR_HEAD_TEXT))
            .id_salt(key)
            .default_open(open)
            .show_background(true)
            .show(ui, |ui| {
                ui.spacing_mut().slider_width = (ui.available_width() - 70.0).max(60.0);
                add(ui);
            });
    });
}

fn slider(ui: &mut Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, suffix: &str, log: bool) {
    ui.label(RichText::new(label).size(11.0).color(theme::TEXT_DIM));
    ui.add(egui::Slider::new(v, range).suffix(suffix).logarithmic(log).max_decimals(2));
}

pub fn show(app: &mut SonoraApp, ui: &mut Ui) {
    // Come in Logic tutta la colonna dell'Inspector scorre insieme: righe Regione/Traccia (e i
    // loro parametri) e, sotto, le due channel strip. Con le righe chiuse le strip arrivano fino
    // al fondo; quando il contenuto sopra cresce le strip restano alte almeno quanto il loro
    // contenuto (564 pt, AX) e la colonna intera scorre fino al fondo del mixer.
    // La parte disponibile parte dal cursore: sopra può esserci il pannello Aiuto rapido.
    let full0 = ui.max_rect();
    let full = egui::Rect::from_min_max(egui::pos2(full0.left(), ui.cursor().top()), full0.max);
    let bottom = ui.ctx().content_rect().bottom().min(full.bottom()) - 1.0;
    let view = egui::Rect::from_min_max(full.min, egui::pos2(full.right(), bottom.max(full.top())));
    ui.allocate_rect(full, egui::Sense::hover());
    let mut tu = ui.new_child(egui::UiBuilder::new().max_rect(view).layout(egui::Layout::top_down(egui::Align::Min)));
    tu.set_clip_rect(view.intersect(ui.clip_rect()));
    let view_h = view.height();
    egui::ScrollArea::vertical().id_salt("inspector").auto_shrink([false, false]).show(&mut tu, |ui| {
        let y0 = ui.cursor().top();
        top_sections(app, ui);
        let Some(tid) = app.selected_track else { return };
        ui.spacing_mut().item_spacing.y = 0.0;
        let used = ui.cursor().top() - y0;
        let h = strips_height(view_h, used);
        let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().max(view.width()), h), egui::Sense::hover());
        ui.painter().rect_filled(egui::Rect::from_min_max(r.min, egui::pos2(r.right(), r.bottom() + 1.0)), 0.0, INSP_STRIP_BG);
        // Ombra in cima (PNG: #292929 poi sfumatura verso #575757) e divisorio fra le strip.
        ui.painter().line_segment([r.left_top() + egui::vec2(0.0, 0.5), r.right_top() + egui::vec2(0.0, 0.5)], egui::Stroke::new(1.0, egui::Color32::from_rgb(0x29, 0x29, 0x29)));
        for (k, g) in [0x41u8, 0x4a, 0x53].into_iter().enumerate() {
            let y = r.top() + 1.5 + k as f32;
            ui.painter().line_segment([egui::pos2(r.left(), y), egui::pos2(r.right(), y)], egui::Stroke::new(1.0, egui::Color32::from_gray(g)));
        }
        ui.painter().line_segment([egui::pos2(r.left() + 117.5, r.top() + 4.0), egui::pos2(r.left() + 117.5, r.bottom())], egui::Stroke::new(1.0, egui::Color32::from_rgb(0x40, 0x40, 0x40)));
        let mut su = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::top_down(egui::Align::Min)));
        su.set_clip_rect(r.intersect(ui.clip_rect()));
        channel_strips(app, &mut su, tid, h);
    });
}

/// Altezza delle channel strip dell'Inspector: riempiono lo spazio sotto le righe, ma mai meno
/// del loro contenuto (564 pt); oltre, scorre tutta la colonna.
pub fn strips_height(view_h: f32, used_above: f32) -> f32 {
    (view_h - used_above).max(STRIP_CONTENT_H)
}

/// Righe Regione e Traccia (con i loro parametri), o gli inspector della Partitura.
fn top_sections(app: &mut SonoraApp, ui: &mut Ui) {
    // Partitura in primo piano: come in Logic l'Inspector mostra Filtro, Regione (parametri
    // di visualizzazione), Evento (valori di inserimento) e Riquadro parti.
    if app.menu_focus() == crate::menubar::Focus::Score {
        crate::score::inspector_pub(app, ui);
        return;
    }
    // Area Filmato in cima (Fase 18).
    crate::movie::inspector_area(app, ui);
    ui.spacing_mut().item_spacing.y = 0.0;
    // Riga Regione: con una regione il suo nome, altrimenti le impostazioni di default della
    // traccia (Logic: «Impostazioni audio di default» / «Impostazioni MIDI di default»).
    // Griglia Live Loops in primo piano con una cella selezionata: riga «Cella:» (AX: «Cella:
    // Cella audio vuota» per una cella vuota di una traccia audio, sezione chiusa).
    let cell = app.ll_selected_cell.filter(|_| app.show_live_loops && app.ll.focus);
    if let Some((s, t)) = cell {
        let c = app.project.live_grid.scenes.get(s).and_then(|x| x.cells.get(&t));
        let exists = c.is_some();
        let value = match c.and_then(|c| c.content.as_ref()) {
            Some(r) => r.name.clone(),
            None if app.project.track(t).is_some_and(|x| x.is_audio()) => tx("Cella audio vuota", "Empty Audio Cell").to_string(),
            None => tx("Cella MIDI vuota", "Empty MIDI Cell").to_string(),
        };
        if logic_header(ui, "cell", tx("Cella:", "Cell:"), &value) && exists {
            ui.spacing_mut().item_spacing.y = 4.0;
            egui::Frame::new().inner_margin(egui::Margin::same(6)).show(ui, |ui| crate::liveloops::inspector(app, ui));
            ui.spacing_mut().item_spacing.y = 0.0;
        }
    } else if let Some(t) = app.selected_track.filter(|_| app.show_live_loops && app.ll.focus && app.ll_multi.is_empty()) {
        // Griglia attiva senza celle selezionate: «Cella: Valori di default audio/MIDI» (manuale 13
        // «Set recording defaults for cells by type»; testo tradotto, l'audit non ha questa vista).
        let audio = app.project.track(t).is_some_and(|x| x.is_audio());
        let value = if audio { tx("Valori di default audio", "Audio Defaults") } else { tx("Valori di default MIDI", "MIDI Defaults") };
        if logic_header(ui, "cell_defaults", tx("Cella:", "Cell:"), value) {
            ui.spacing_mut().item_spacing.y = 4.0;
            egui::Frame::new().inner_margin(egui::Margin::same(6)).show(ui, |ui| crate::liveloops::defaults_inspector(app, ui, audio));
            ui.spacing_mut().item_spacing.y = 0.0;
        }
    } else if app.selected_track.is_some() || app.selected_region_raw().is_some() {
        // Logic 13: «Regione: <nome>» con una regione, altrimenti «Valori di default per la
        // regione: Audio/MIDI»; aperta di default, freccia a destra.
        let n = app.selected_region_ids().len();
        match app.selected_region_raw() {
            Some(r) => {
                let value = if n > 1 { engine::tf!("{} selezionate", "{} selected", n) } else { r.name.clone() };
                if crate::insp13::header(ui, "region", tx("Regione:", "Region:"), &value, true) {
                    crate::inspector::compact_style(ui);
                    crate::reginsp::region_section(app, ui);
                    ui.spacing_mut().item_spacing.y = 0.0;
                }
            }
            None => {
                let tid = app.selected_track.unwrap_or_default();
                let audio = app.project.track(tid).is_some_and(|t| t.is_audio());
                let value = if audio { "Audio" } else { "MIDI" };
                if crate::insp13::header(ui, "region_def", tx("Valori di default per la regione:", "Region Defaults:"), value, true) {
                    crate::insp13::defaults_section(app, ui, tid);
                    ui.spacing_mut().item_spacing.y = 0.0;
                }
            }
        }
    }

    let Some(tid) = app.selected_track else {
        ui.add_space(20.0);
        ui.label(RichText::new(tx("Nessuna traccia selezionata", "No track selected")).color(theme::TEXT_DIM));
        return;
    };
    let in_ch = app.audio.input_channels;
    let ports = app.midi.port_names.clone();
    let out_ports = app.midi_out_ports.clone();
    let channel_label = {
        let p = &app.project;
        let owner = p.channel_owner(tid);
        let kind_n = |id: u64| {
            let t = p.track(id);
            let audio = t.is_some_and(|t| t.is_audio());
            // I canali si numerano al livello principale (anche dentro una cartella).
            let top = p.folder_stack.first().map(|f| &f.outer).unwrap_or(&p.tracks);
            let num = |list: &Vec<engine::Track>| list.iter().filter(|x| x.channel_of.is_none() && !x.channel_only && !x.folder && x.is_audio() == audio).position(|x| x.id == id).map(|i| i + 1);
            let n = num(top).or_else(|| num(&p.tracks)).unwrap_or(0);
            if audio { format!("Audio {n}") } else { format!("Inst {n}") }
        };
        if owner != tid { engine::tf!("{} (condiviso)", "{} (shared)", kind_n(owner)) } else { kind_n(tid) }
    };
    // Tracce MIDI che possono fare da Ingresso MIDI interno.
    let others: Vec<(u64, String)> = app.project.tracks.iter().filter(|o| o.id != tid && !o.is_audio() && !matches!(o.instrument, Instrument::Aux) && !o.folder).map(|o| (o.id, o.name.clone())).collect();
    let custom_styles: Vec<String> = app.project.staff_styles.iter().map(|s| s.name.clone()).collect();
    let Some(t) = app.project.track_mut(tid) else {
        return;
    };

    let tname = t.name.clone();
    // Logic 13: «Traccia:» chiusa di default, freccia a destra.
    if !crate::insp13::header(ui, "track", tx("Traccia:", "Track:"), &tname, false) {
        return;
    }
    ui.spacing_mut().item_spacing.y = 4.0;
    let track_title = String::new();
    let _ = &track_title;
    egui::Frame::new().inner_margin(egui::Margin::same(6)).show(ui, |ui| {
        egui::Grid::new("track_params").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            let dim = |s: &str| RichText::new(s).size(11.0).color(theme::TEXT_DIM);
            // Icona: clic per sceglierne un'altra.
            lab(ui, tx("Icona", "Icon"));
            let (r, resp) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::click());
            crate::icons::paint(ui.painter(), r, crate::icons::icon_of(t), theme::track_color(t.color));
            egui::Popup::menu(&resp).show(|ui| {
                if let Some(n) = crate::icons::palette(ui, t.icon, egui::Color32::from_gray(215)) {
                    t.icon = n;
                    ui.close();
                }
            });
            ui.end_row();
            if !matches!(t.instrument, Instrument::Audio(_) | Instrument::Aux) && t.ext_midi.is_none() {
                lab(ui, tx("Tipo di regione di default", "Default Region Type"));
                egui::ComboBox::from_id_salt("def_region").selected_text(if t.params.default_pattern { tx("Motivo", "Pattern") } else { "MIDI" }).show_ui(ui, |ui| {
                    crate::theme::sel_value(ui, &mut t.params.default_pattern, false, "MIDI");
                    // Le regioni motivo arrivano con lo Step Sequencer.
                    ui.add_enabled(false, crate::theme::btnw(ui, tx("Motivo", "Pattern")));
                });
                ui.end_row();
            }
            lab(ui, tx("Canale", "Channel"));
            ui.label(channel_label);
            ui.end_row();
            if let Instrument::Audio(p) = &mut t.instrument {
                lab(ui, tx("Ingresso", "Input"));
                let n = in_ch.max(2) as u8;
                egui::ComboBox::from_id_salt("track_input").selected_text(p.input_label()).show_ui(ui, |ui| {
                    for c in 0..n {
                        let cand = engine::AudioTrackParams { input: c, stereo: false, ..p.clone() };
                        if crate::theme::sel_label(ui, !p.stereo && p.input == c, cand.input_label()).clicked() {
                            p.input = c;
                            p.stereo = false;
                        }
                    }
                    ui.separator();
                    for c in (0..n.saturating_sub(1)).step_by(2) {
                        let cand = engine::AudioTrackParams { input: c, stereo: true, ..p.clone() };
                        if crate::theme::sel_label(ui, p.stereo && p.input == c, cand.input_label()).clicked() {
                            p.input = c;
                            p.stereo = true;
                        }
                    }
                });
                ui.end_row();
            }
            let is_midi = !matches!(t.instrument, Instrument::Audio(_) | Instrument::Aux);
            let ext = t.ext_midi.is_some();
            if is_midi {
                let pr = &mut t.params;
                lab(ui, tx("Entrata MIDI", "MIDI Input"));
                let cur = match &pr.midi_in {
                    engine::MidiInputSel::All => tx("Tutto", "All").to_string(),
                    engine::MidiInputSel::Off => "Off".to_string(),
                    engine::MidiInputSel::MusicalTyping => tx("Tastiera musicale", "Musical Typing").to_string(),
                    engine::MidiInputSel::Port(p) => p.clone(),
                };
                egui::ComboBox::from_id_salt("midi_in_sel").selected_text(cur).show_ui(ui, |ui| {
                    crate::theme::sel_value(ui, &mut pr.midi_in, engine::MidiInputSel::Off, "Off");
                    crate::theme::sel_value(ui, &mut pr.midi_in, engine::MidiInputSel::All, tx("Tutto", "All"));
                    crate::theme::sel_value(ui, &mut pr.midi_in, engine::MidiInputSel::MusicalTyping, tx("Tastiera musicale", "Musical Typing"));
                    for p in &ports {
                        crate::theme::sel_value(ui, &mut pr.midi_in, engine::MidiInputSel::Port(p.clone()), p);
                    }
                });
                ui.end_row();
                // Ingresso MIDI interno: le note di un'altra traccia suonano anche qui.
                lab(ui, tx("Ingresso MIDI interno", "Internal MIDI In"));
                let src_name = pr.internal_in.and_then(|s| others.iter().find(|o| o.0 == s)).map(|o| o.1.clone()).unwrap_or_else(|| tx("Non attivo", "Off").to_string());
                egui::ComboBox::from_id_salt("int_midi_in").selected_text(src_name).show_ui(ui, |ui| {
                    crate::theme::sel_value(ui, &mut pr.internal_in, None, tx("Non attivo", "Off"));
                    for (oid, name) in &others {
                        crate::theme::sel_value(ui, &mut pr.internal_in, Some(*oid), name);
                    }
                });
                ui.end_row();
                lab(ui, tx("Canale MIDI di ingresso", "MIDI In Channel"));
                egui::ComboBox::from_id_salt("midi_in_ch").selected_text(if pr.midi_in_channel == 0 { tx("Tutto", "All").to_string() } else { pr.midi_in_channel.to_string() }).show_ui(ui, |ui| {
                    crate::theme::sel_value(ui, &mut pr.midi_in_channel, 0, tx("Tutto", "All"));
                    for c in 1..=16u8 {
                        crate::theme::sel_value(ui, &mut pr.midi_in_channel, c, c.to_string());
                    }
                });
                ui.end_row();
                if !ext {
                    lab(ui, tx("Canale MIDI di uscita", "MIDI Out Channel"));
                    egui::ComboBox::from_id_salt("midi_out_ch").selected_text(if pr.midi_out_channel == 0 { tx("Tutto", "All").to_string() } else { pr.midi_out_channel.to_string() }).show_ui(ui, |ui| {
                        crate::theme::sel_value(ui, &mut pr.midi_out_channel, 0, tx("Tutto", "All"));
                        for c in 1..=16u8 {
                            crate::theme::sel_value(ui, &mut pr.midi_out_channel, c, c.to_string());
                        }
                    });
                    ui.end_row();
                }
            }
            if let Some(x) = t.ext_midi.as_mut() {
                // Traccia MIDI esterna: porta, canale, programma (banco), volume e pan.
                lab(ui, tx("Porta", "Port"));
                egui::ComboBox::from_id_salt("ext_port").selected_text(if x.port.is_empty() { tx("Nessuna", "None").to_string() } else { x.port.clone() }).show_ui(ui, |ui| {
                    crate::theme::sel_value(ui, &mut x.port, String::new(), tx("Nessuna", "None"));
                    for p in &out_ports {
                        crate::theme::sel_value(ui, &mut x.port, p.clone(), p);
                    }
                });
                ui.end_row();
                lab(ui, tx("Canale", "Channel"));
                egui::ComboBox::from_id_salt("ext_ch").selected_text(if x.channel == 0 { tx("Tutto", "All").to_string() } else { x.channel.to_string() }).show_ui(ui, |ui| {
                    crate::theme::sel_value(ui, &mut x.channel, 0, tx("Tutto", "All"));
                    for c in 1..=16u8 {
                        crate::theme::sel_value(ui, &mut x.channel, c, c.to_string());
                    }
                });
                ui.end_row();
                let mut opt_row = |ui: &mut Ui, label: &str, v: &mut Option<u8>, def: u8, max: u8| {
                    let mut on = v.is_some();
                    crate::theme::check_box(ui, &mut on, dim(label));
                    let mut val = v.unwrap_or(def);
                    ui.add_enabled(on, egui::DragValue::new(&mut val).range(0..=max));
                    *v = on.then_some(val);
                    ui.end_row();
                };
                opt_row(ui, tx("Programma", "Program"), &mut x.program, 0, 127);
                let mut bank = x.bank.map(|b| b.min(127) as u8);
                opt_row(ui, tx("Banco", "Bank"), &mut bank, 0, 127);
                x.bank = bank.map(u16::from);
                opt_row(ui, tx("Volume", "Volume"), &mut x.volume, 100, 127);
                opt_row(ui, tx("Panning", "Pan"), &mut x.pan, 64, 127);
                if let Some((inp, stereo)) = x.audio_in.as_mut() {
                    ui.label(dim(tx("Ingresso (External Instrument)", "Input (External Instrument)")));
                    let label = engine::AudioTrackParams { input: *inp, stereo: *stereo, ..Default::default() }.input_label();
                    egui::ComboBox::from_id_salt("ext_ai").selected_text(label).show_ui(ui, |ui| {
                        for c in 0..16u8 {
                            let cand = engine::AudioTrackParams { input: c, stereo: false, ..Default::default() };
                            if crate::theme::sel_label(ui, !*stereo && *inp == c, cand.input_label()).clicked() {
                                *inp = c;
                                *stereo = false;
                            }
                        }
                        ui.separator();
                        for c in (0..15u8).step_by(2) {
                            let cand = engine::AudioTrackParams { input: c, stereo: true, ..Default::default() };
                            if crate::theme::sel_label(ui, *stereo && *inp == c, cand.input_label()).clicked() {
                                *inp = c;
                                *stereo = true;
                            }
                        }
                    });
                    ui.end_row();
                }
            }
            if !matches!(t.instrument, Instrument::Aux) {
                lab(ui, tx("Modalità congelamento", "Freeze Mode"));
                egui::ComboBox::from_id_salt("freeze_mode")
                    .selected_text(match t.params.freeze_mode {
                        engine::FreezeMode::SourceOnly => tx("Solo sorgente", "Source Only"),
                        engine::FreezeMode::PreFader => tx("Pre-fader", "Pre Fader"),
                    })
                    .show_ui(ui, |ui| {
                        crate::theme::sel_value(ui, &mut t.params.freeze_mode, engine::FreezeMode::SourceOnly, tx("Solo sorgente", "Source Only"));
                        crate::theme::sel_value(ui, &mut t.params.freeze_mode, engine::FreezeMode::PreFader, tx("Pre-fader", "Pre Fader"));
                    });
                ui.end_row();
            }
            if matches!(t.instrument, Instrument::Audio(_)) {
                lab(ui, tx("Riferimento Q", "Q-Reference"));
                crate::theme::check_box(ui, &mut t.params.q_reference, "");
                ui.end_row();
            }
            if is_midi {
                let pr = &mut t.params;
                lab(ui, tx("Trasponi", "Transpose"));
                egui::ComboBox::from_id_salt("tr_oct").selected_text(if pr.transpose_oct == 0 { "0".to_string() } else { engine::tf!("{:+} ottave", "{:+} octaves", pr.transpose_oct) }).show_ui(ui, |ui| {
                    for o in -4..=4i8 {
                        crate::theme::sel_value(ui, &mut pr.transpose_oct, o, if o == 0 { "0".to_string() } else { format!("{o:+}") });
                    }
                });
                ui.end_row();
                lab(ui, tx("Scarto velocity", "Velocity Offset"));
                ui.add(egui::DragValue::new(&mut pr.velocity_offset).range(-99..=99));
                ui.end_row();
                let nn = |v: f64| format!("{}{}", engine::NOTE_NAMES[(v as i32).rem_euclid(12) as usize], (v as i32) / 12 - crate::prefs::oct_base());
                lab(ui, tx("Limite tonalità", "Key Limit"));
                ui.horizontal(|ui| {
                    let hi = pr.key_hi;
                    ui.add(egui::DragValue::new(&mut pr.key_lo).range(0..=hi).custom_formatter(|v, _| nn(v)));
                    let lo = pr.key_lo;
                    ui.add(egui::DragValue::new(&mut pr.key_hi).range(lo..=127).custom_formatter(|v, _| nn(v)));
                });
                ui.end_row();
                lab(ui, tx("Limite velocity", "Velocity Limit"));
                ui.horizontal(|ui| {
                    let hi = pr.vel_hi;
                    ui.add(egui::DragValue::new(&mut pr.vel_lo).range(1..=hi));
                    let lo = pr.vel_lo;
                    ui.add(egui::DragValue::new(&mut pr.vel_hi).range(lo..=127));
                });
                ui.end_row();
                egui::ComboBox::from_id_salt("delay_unit").width(70.0).selected_text(if pr.delay_in_ms { tx("Ritardo (ms)", "Delay (ms)") } else { tx("Ritardo", "Delay") }).show_ui(ui, |ui| {
                    crate::theme::sel_value(ui, &mut pr.delay_in_ms, false, tx("in tick", "in Ticks"));
                    crate::theme::sel_value(ui, &mut pr.delay_in_ms, true, tx("in millisecondi", "in Milliseconds"));
                });
                if pr.delay_in_ms {
                    ui.add(egui::DragValue::new(&mut pr.delay_ms).range(-500.0..=500.0).speed(0.1).suffix(" ms"));
                } else {
                    ui.add(egui::DragValue::new(&mut pr.delay_ticks).range(-1920..=1920));
                }
                ui.end_row();
            }
        });
        if !matches!(t.instrument, Instrument::Audio(_) | Instrument::Aux) {
            crate::theme::check_box(ui, &mut t.no_transpose, tx("Non trasporre", "No Transpose"));
            crate::theme::check_box(ui, &mut t.params.no_reset, tx("Nessuna reimpostazione", "No Reset"));
            ui.horizontal(|ui| {
                ui.label(RichText::new(tx("Stile pentagramma", "Staff Style")).size(11.0).color(theme::TEXT_DIM));
                let styles = [tx("Automatico", "Auto"), tx("Pianoforte", "Piano"), tx("Chiave di violino", "Treble"), tx("Chiave di basso", "Bass"), tx("Percussioni", "Drums")];
                let custom: Vec<String> = custom_styles.clone();
                let cur = match t.params.staff_style as usize {
                    k @ 0..=4 => styles[k].to_string(),
                    k => custom.get(k - 5).cloned().unwrap_or_else(|| styles[0].to_string()),
                };
                egui::ComboBox::from_id_salt("staff_style").selected_text(cur).show_ui(ui, |ui| {
                    for (k, l) in styles.iter().enumerate() {
                        crate::theme::sel_value(ui, &mut t.params.staff_style, k as u8, *l);
                    }
                    if !custom.is_empty() {
                        ui.separator();
                    }
                    for (k, l) in custom.iter().enumerate().take(250) {
                        crate::theme::sel_value(ui, &mut t.params.staff_style, (k + 5) as u8, l);
                    }
                });
            });
        }
    });
    // Flex della traccia audio: interruttore, modalità e parametri dell'algoritmo.
    if app.project.track(tid).is_some_and(|t| t.is_audio()) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tx("Flex", "Flex")).size(11.0).color(theme::TEXT_DIM));
            crate::flexview::track_flex_button(app, ui, tid, 20.0);
        });
        if crate::flexview::track_flex(app, tid) {
            crate::flexview::track_params_ui(app, ui, tid);
        }
    }
    if app.project.track(tid).is_some_and(|t| !matches!(t.instrument, Instrument::Audio(_) | Instrument::Aux)) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tx("Set di articolazioni", "Articulation Set")).size(11.0).color(theme::TEXT_DIM));
            crate::artedit::inspector_menu(app, ui, tid);
        });
    }

    instrument_section(app, ui, tid);
    inserts_section(app, ui, tid);
    let Some(t) = app.project.track_mut(tid) else {
        return;
    };

    match &t.instrument {
        _ if t.ext_midi.is_some() => {}
        Instrument::Synth(_) => section(ui, tx("Synth Sonora", "Sonora Synth"), false, |ui| builtin_params(ui, &mut t.instrument)),
        Instrument::Drums(_) => section(ui, tx("Drum machine Sonora", "Sonora Drum Machine"), false, |ui| builtin_params(ui, &mut t.instrument)),
        Instrument::Plugin(_) | Instrument::Audio(_) | Instrument::Aux | Instrument::SessionPlayer(_) => {}
    }

    let fx = &mut t.fx;
    section(ui, tx("Equalizzatore", "Channel EQ"), false, |ui| {
        slider(ui, tx("Bassi (120 Hz)", "Low (120 Hz)"), &mut fx.eq_low_db, -18.0..=18.0, " dB", false);
        slider(ui, tx("Medi (1 kHz)", "Mid (1 kHz)"), &mut fx.eq_mid_db, -18.0..=18.0, " dB", false);
        slider(ui, tx("Alti (7 kHz)", "High (7 kHz)"), &mut fx.eq_high_db, -18.0..=18.0, " dB", false);
        if ui.small_button(tx("Azzera", "Reset")).clicked() {
            fx.eq_low_db = 0.0;
            fx.eq_mid_db = 0.0;
            fx.eq_high_db = 0.0;
        }
    });
    section(ui, tx("Compressore", "Compressor"), false, |ui| {
        crate::theme::check_box(ui, &mut fx.comp_enabled, tx("Attivo", "On"));
        ui.add_enabled_ui(fx.comp_enabled, |ui| {
            slider(ui, tx("Soglia", "Threshold"), &mut fx.comp_threshold_db, -50.0..=0.0, " dB", false);
            slider(ui, tx("Rapporto", "Ratio"), &mut fx.comp_ratio, 1.0..=20.0, ":1", true);
        });
    });
    section(ui, tx("Mandata riverbero", "Reverb Send"), false, |ui| {
        slider(ui, tx("Quantità", "Amount"), &mut fx.reverb_send, 0.0..=1.0, "", false);
    });
}

/// In fondo all'inspector, come in Logic: il channel strip della traccia e quello della sua uscita.
/// Altezza del contenuto delle strip dell'Inspector (AX: dal guadagno d'ingresso a 335 al fondo
/// del nome a 899).
pub const STRIP_CONTENT_H: f32 = 564.0;

fn channel_strips(app: &mut SonoraApp, ui: &mut Ui, tid: u64, h: f32) {
    // Una traccia che usa il channel strip di un'altra mostra quello.
    let tid = app.project.channel_owner(tid);
    let Some(i) = app.project.tracks.iter().position(|t| t.id == tid) else { return };
    let t = &app.project.tracks[i];
    // Destinazione: l'aux del bus d'uscita (o della prima mandata), altrimenti lo Stereo Out.
    let dest = match t.output {
        engine::Output::Bus(b) => app.project.tracks.iter().position(|x| x.aux_input == Some(b)).map(crate::mixer::Strip::Track),
        engine::Output::Master | engine::Output::None | engine::Output::Surround | engine::Output::Object => t.sends.first().and_then(|s| app.project.tracks.iter().position(|x| x.aux_input == Some(s.bus))).map(crate::mixer::Strip::Track),
    }
    .unwrap_or(crate::mixer::Strip::Master);
    {
        let saved = (app.mixer_align, app.mixer_align_next);
        app.mixer_align = app.inspector_align;
        app.mixer_align_next = 0.0;
        let saved_sec = (app.mixer_sec_align, app.mixer_sec_next);
        app.mixer_sec_align = app.inspector_sec;
        app.mixer_sec_next = [f32::NAN; crate::mixer::SEC_COUNT];
        // Strip larghe e piatte (senza fondo proprio), con le etichette negli slot vuoti.
        crate::mixer::set_style(false, true);
        // Riga Impostazione a 537 pt dal fondo (AX: 362 con il fondo a 899), contenuto della strip
        // da 4 pt sotto la cima.
        // Logic 13: Impostazione a 578 pt dal fondo (AX 818 con il fondo a 1396).
        crate::mixer::set_setting_top(Some((h - 578.0 - 4.0).max(0.0)));
        crate::mixer::begin_align();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            crate::mixer::strip(app, ui, crate::mixer::Strip::Track(i), h);
            crate::mixer::strip(app, ui, dest, h);
        });
        crate::mixer::set_setting_top(None);
        crate::mixer::set_style(false, false);
        // Quote comuni calcolate in un colpo solo; se cambiano (riga Regione/Traccia aperta o
        // chiusa, altra traccia, finestra ridimensionata) il fotogramma appena disegnato aveva
        // quelle vecchie: lo si scarta e lo si ridisegna subito, così le strisce non sfarfallano.
        if crate::mixer::end_align(app) {
            if std::env::var_os("SONORA_DEBUG_ALIGN").is_some() {
                eprintln!("inspector align: {} -> {} (h {h})", app.mixer_align, app.mixer_align_next);
            }
            ui.ctx().request_discard("allineamento delle strisce dell'Inspector");
        }
        app.inspector_align = app.mixer_align_next;
        app.inspector_sec = app.mixer_sec_next;
        (app.mixer_align, app.mixer_align_next) = saved;
        (app.mixer_sec_align, app.mixer_sec_next) = saved_sec;
    }
}

/// Menu dello slot strumento (S4 §3): campo Cerca, poi gli strumenti per categoria/produttore;
/// mentre si scrive diventa un elenco piatto dei risultati.
pub fn instrument_menu(app: &mut SonoraApp, ui: &mut Ui, tid: u64) {
    ui.set_min_width(190.0);
    let current = match app.project.track(tid).map(|t| &t.instrument) {
        Some(Instrument::Synth(_)) => tx("Synth Sonora", "Sonora Synth").to_string(),
        Some(Instrument::Drums(_)) => tx("Drum machine Sonora", "Sonora Drum Machine").to_string(),
        Some(Instrument::Plugin(p)) => p.name.clone(),
        _ => String::new(),
    };
    let instruments: Vec<_> = app.plugins.instruments().into_iter().cloned().collect();
    let qid = egui::Id::new(("inst_slot_search", tid));
    let mut q: String = ui.data(|d| d.get_temp(qid)).unwrap_or_default();
    ui.add(egui::TextEdit::singleline(&mut q).hint_text(tx("Cerca", "Search")).desired_width(170.0));
    ui.data_mut(|d| d.insert_temp(qid, q.clone()));
    let ql = q.trim().to_lowercase();
    let mut choice: Option<Instrument> = None;
    let builtin = [(tx("Synth Sonora", "Sonora Synth"), 0u8), (tx("Drum machine Sonora", "Sonora Drum Machine"), 1)];
    let make = |k: u8| if k == 0 { Instrument::Synth(SynthParams::default()) } else { Instrument::Drums(DrumParams::default()) };
    if !ql.is_empty() {
        for (n, k) in builtin {
            if n.to_lowercase().contains(&ql) && crate::theme::sel_label(ui, current == n, n).clicked() {
                choice = Some(make(k));
            }
        }
        for info in instruments.iter().filter(|i| crate::plugins::display_name(i).to_lowercase().contains(&ql)) {
            if crate::theme::sel_label(ui, current == info.name, crate::plugins::display_name(info)).clicked() {
                choice = Some(Instrument::Plugin(plugin_ref_from(info)));
            }
        }
    } else {
        ui.separator();
        crate::theme::menu_btn(ui, "Sonora", |ui| {
            for (n, k) in builtin {
                if crate::theme::sel_label(ui, current == n, n).clicked() {
                    choice = Some(make(k));
                }
            }
        });
        let mut vendors: Vec<String> = instruments.iter().map(|i| i.vendor.clone()).collect();
        vendors.dedup();
        for v in vendors {
            crate::theme::menu_btn(ui, if v.is_empty() { "VST3".to_string() } else { v.clone() }, |ui| {
                for info in instruments.iter().filter(|i| i.vendor == v) {
                    if crate::theme::sel_label(ui, current == info.name, crate::plugins::display_name(info)).clicked() {
                        choice = Some(Instrument::Plugin(plugin_ref_from(info)));
                    }
                }
            });
        }
    }
    if let Some(inst) = choice {
        ui.data_mut(|d| d.remove::<String>(qid));
        app.set_instrument(tid, inst);
        ui.close();
    }
}

fn instrument_section(app: &mut SonoraApp, ui: &mut Ui, tid: u64) {
    let Some(t) = app.project.track(tid) else {
        return;
    };
    if t.is_audio() || matches!(t.instrument, Instrument::Aux) || t.ext_midi.is_some() {
        return; // le tracce audio, gli stack e le tracce MIDI esterne non hanno strumento
    }
    let current = match &t.instrument {
        Instrument::Audio(_) | Instrument::Aux => String::new(),
        Instrument::Synth(_) => tx("Synth Sonora", "Sonora Synth").to_string(),
        Instrument::Drums(_) => tx("Drum machine Sonora", "Sonora Drum Machine").to_string(),
        Instrument::Plugin(p) => p.name.clone(),
        Instrument::SessionPlayer(_) => "Session Player".to_string(),
    };
    let plugin = match &t.instrument {
        Instrument::Plugin(p) => Some((p.uid, p.bypass)),
        _ => None,
    };
    let instruments: Vec<_> = app.plugins.instruments().into_iter().cloned().collect();
    let mut choice: Option<Instrument> = None;
    section(ui, tx("Strumento", "Instrument"), false, |ui| {
        egui::ComboBox::from_id_salt("instr").width(ui.available_width() - 8.0).selected_text(&current).height(420.0).show_ui(ui, |ui| {
            ui.label(RichText::new("Sonora").size(10.5).color(theme::TEXT_DIM));
            if crate::theme::sel_label(ui, current == tx("Synth Sonora", "Sonora Synth"), tx("Synth Sonora", "Sonora Synth")).clicked() {
                choice = Some(Instrument::Synth(SynthParams::default()));
            }
            if crate::theme::sel_label(ui, current == tx("Drum machine Sonora", "Sonora Drum Machine"), tx("Drum machine Sonora", "Sonora Drum Machine")).clicked() {
                choice = Some(Instrument::Drums(DrumParams::default()));
            }
            let mut vendor = String::new();
            for info in &instruments {
                if info.vendor != vendor {
                    vendor = info.vendor.clone();
                    ui.separator();
                    ui.label(RichText::new(if vendor.is_empty() { "VST3" } else { vendor.as_str() }).size(10.5).color(theme::TEXT_DIM));
                }
                if crate::theme::sel_label(ui, current == info.name, crate::plugins::display_name(info)).clicked() {
                    choice = Some(Instrument::Plugin(plugin_ref_from(info)));
                }
            }
            if instruments.is_empty() {
                ui.separator();
                ui.label(RichText::new(tx("Nessun plug-in: usa Impostazioni → Gestore plugin", "No plug-ins: use Settings → Plug-in Manager")).size(10.5).color(theme::TEXT_DIM));
            }
        });
        if let Some((uid, bypass)) = plugin {
            ui.horizontal(|ui| {
                let open = app.plugin_editor_shown(uid);
                if ui.add_enabled(app.plugins.is_loaded(uid), crate::theme::btnw(ui, if open { tx("Chiudi interfaccia", "Close Plug-in Window") } else { tx("Apri interfaccia", "Open Plug-in Window") })).clicked() {
                    app.toggle_plugin_editor(uid);
                }
                let mut b = bypass;
                if crate::theme::check_box(ui, &mut b, tx("Bypass", "Bypass")).changed() {
                    if let Some(p) = app.project.plugin_ref_mut(uid) {
                        p.bypass = b;
                    }
                }
            });
            if let Some(err) = app.plugins.errors.get(&uid).cloned() {
                ui.label(RichText::new(engine::tf!("Errore: {err}", "Error: {err}")).size(10.5).color(theme::METER_RED));
                if ui.small_button(tx("Riprova", "Retry")).clicked() {
                    app.plugins.retry(uid);
                }
            } else if !app.plugins.is_loaded(uid) {
                ui.label(RichText::new(tx("Caricamento…", "Loading…")).size(10.5).color(theme::TEXT_DIM));
            }
        }
    });
    if let Some(inst) = choice {
        app.set_instrument(tid, inst);
    }
}

/// Effetti plug-in in insert (in ordine di elaborazione).
fn inserts_section(app: &mut SonoraApp, ui: &mut Ui, tid: u64) {
    let Some(t) = app.project.track(tid) else {
        return;
    };
    let inserts: Vec<(u64, String, bool)> = t.inserts.iter().map(|p| (p.uid, p.name.clone(), p.bypass)).collect();
    let sfx: Vec<(usize, u8, String, bool)> = t.sfx.iter().enumerate().map(|(slot, f)| (slot, f.kind(), f.label(), f.enabled())).collect();
    let effects: Vec<_> = app.plugins.effects().into_iter().cloned().collect();
    let mut add = None;
    let mut remove = None;
    let mut toggle = None;
    let mut bypass_change = None;
    let mut move_up = None;
    let mut add_sfx = None;
    let mut open_sfx = None;
    let mut sfx_toggle = None;
    let mut sfx_remove = None;
    section(ui, tx("Effetto audio", "Audio FX"), false, |ui| {
        // Effetti di Sonora: gli stessi slot del mixer (elaborati prima degli insert).
        for (slot, kind, label, on) in &sfx {
            ui.horizontal(|ui| {
                let mut en = *on;
                if crate::theme::check_box(ui, &mut en, "").on_hover_text(tx("Attivo", "On")).changed() {
                    sfx_toggle = Some((*slot, en));
                }
                // Ignorato: slot grigio con il nome in grigio, come in Logic.
                let fill = if *on { crate::mixer::sfx_color(*kind) } else { crate::mixer::bypassed_fill() };
                let txt = label.clone();
                if ui.add(crate::theme::btnw(ui, RichText::new(txt).color(crate::mixer::slot_text_color(Some(*on)))).fill(fill).truncate()).on_hover_text(tx("Apri la finestra", "Open window")).clicked() {
                    open_sfx = Some(*slot);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("x").on_hover_text(tx("Rimuovi", "Remove")).clicked() {
                        sfx_remove = Some(*slot);
                    }
                });
            });
        }
        if inserts.is_empty() && sfx.is_empty() {
            ui.label(RichText::new(tx("Nessun effetto", "No effects")).size(11.0).color(theme::TEXT_DIM));
        }
        for (i, (uid, name, bypass)) in inserts.iter().enumerate() {
            ui.horizontal(|ui| {
                let mut b = !*bypass;
                if crate::theme::check_box(ui, &mut b, "").on_hover_text(tx("Attivo", "On")).changed() {
                    bypass_change = Some((*uid, !b));
                }
                let err = app.plugins.errors.contains_key(uid);
                let label = RichText::new(name).color(if err {
                    theme::METER_RED
                } else if *bypass {
                    theme::TEXT_DIM
                } else {
                    theme::TEXT
                });
                if ui.add(crate::theme::btnw(ui, label).truncate()).on_hover_text(tx("Apri l'interfaccia", "Open plug-in window")).clicked() {
                    toggle = Some(*uid);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("x").on_hover_text(tx("Rimuovi", "Remove")).clicked() {
                        remove = Some(*uid);
                    }
                    if i > 0 && ui.small_button("Su").on_hover_text(tx("Sposta su", "Move up")).clicked() {
                        move_up = Some(i);
                    }
                });
            });
        }
        egui::ComboBox::from_id_salt("addfx").width(ui.available_width() - 8.0).selected_text(tx("+ Aggiungi effetto", "+ Add Audio FX")).height(420.0).show_ui(ui, |ui| {
            ui.label(RichText::new(tx("Effetti di Sonora", "Sonora effects")).size(10.5).color(theme::TEXT_DIM));
            for (cat, name) in [
                (0u8, tx("EQ", "EQ")),
                (1, tx("Dinamica", "Dynamics")),
                (2, tx("Misurazione", "Metering")),
                (3, tx("Utilità", "Utility")),
                (4, tx("Delay", "Delay")),
                (5, tx("Riverberi", "Reverb")),
                (6, tx("Modulazione", "Modulation")),
                (7, tx("Intonazione", "Pitch")),
                (8, tx("Distorsione", "Distortion")),
                (9, tx("Specializzati", "Specialized")),
                (10, tx("Filtro", "Filter")),
                (11, tx("Imaging", "Imaging")),
                (12, tx("Legacy", "Legacy")),
                (13, tx("Amplificatori", "Amps")),
                (14, tx("Multi-effetti", "Multi-Effects")),
                (15, tx("Mastering", "Mastering")),
            ] {
                crate::theme::menu_btn(ui, name, |ui| {
                    for k in 0..engine::audiofx::KINDS {
                        if engine::audiofx::AudioFx::category_of(k) != cat {
                            continue;
                        }
                        // Sottomenu dei formati, come nel menu dello slot del mixer.
                        if let Some(d) = crate::mixer::format_item(ui, &engine::audiofx::AudioFx::label_of(k)) {
                            add_sfx = Some((k, d));
                        }
                    }
                });
            }
            ui.separator();
            if effects.is_empty() {
                ui.label(RichText::new(tx("Nessun effetto plug-in trovato", "No plug-in effects found")).size(10.5).color(theme::TEXT_DIM));
            }
            let mut vendor = String::new();
            for info in &effects {
                if info.vendor != vendor {
                    vendor = info.vendor.clone();
                    ui.label(RichText::new(&vendor).size(10.5).color(theme::TEXT_DIM));
                }
                if crate::theme::sel_label(ui, false, crate::plugins::display_name(info)).clicked() {
                    add = Some(info.clone());
                }
            }
        });
    });
    if let Some(info) = add {
        app.add_insert(tid, &info);
    }
    if let Some((k, dual)) = add_sfx {
        let slot = app.project.track_mut(tid).map(|t| {
            t.sfx.push(engine::audiofx::AudioFx::default_of(k));
            let slot = t.sfx.len() - 1;
            t.set_sfx_dual(slot, dual);
            slot
        });
        // B-063: la finestra si apre subito («Apri finestra del plugin all'inserimento»).
        if let Some(slot) = slot.filter(|_| app.prefs.open_plugin_on_insert) {
            crate::pluginwin::open(app, crate::pluginwin::PluginWin::Fx(tid, slot as u8));
        }
    }
    if let Some(slot) = open_sfx {
        crate::pluginwin::open(app, crate::pluginwin::PluginWin::Fx(tid, slot as u8));
    }
    if let Some((slot, en)) = sfx_toggle {
        if let Some(t) = app.project.track_mut(tid) {
            if let Some(f) = t.sfx.get_mut(slot) {
                f.set_enabled(en);
            }
        }
    }
    if let Some(slot) = sfx_remove {
        if let Some(t) = app.project.track_mut(tid) {
            t.remove_sfx(slot);
        }
    }
    if let Some(uid) = remove {
        app.remove_plugin(uid);
    }
    if let Some(uid) = toggle {
        app.toggle_plugin_editor(uid);
    }
    if let Some((uid, b)) = bypass_change {
        if let Some(p) = app.project.plugin_ref_mut(uid) {
            p.bypass = b;
        }
    }
    if let Some(i) = move_up {
        if let Some(t) = app.project.track_mut(tid) {
            t.inserts.swap(i, i - 1);
        }
    }
}

/// Finestra di gestione dei plug-in: scansione e catalogo.
pub fn plugin_manager(app: &mut SonoraApp, ctx: &egui::Context) {
    let mut open = app.show_plugin_manager;
    let mut new_track = None;
    egui::Window::new(tx("Gestore plugin", "Plug-in Manager")).open(&mut open).default_size([560.0, 460.0]).collapsible(false).show(ctx, |ui| {
        ui.horizontal(|ui| {
            let scanning = app.plugins.scanning();
            if ui.add_enabled(!scanning, crate::theme::btnw(ui, tx("Cerca plug-in (VST3, VST2, CLAP)", "Scan Plug-ins (VST3, VST2, CLAP)"))).clicked() {
                app.plugins.start_scan(Vec::new());
            }
            if let Some((d, t, cur)) = &app.plugins.scan_progress {
                ui.spinner();
                ui.label(format!("{}/{} · {}", d + 1, t, cur));
            } else {
                ui.label(RichText::new(engine::tf!("{} strumenti · {} effetti", "{} instruments · {} effects", app.plugins.instruments().len(), app.plugins.effects().len())).color(theme::TEXT_DIM));
            }
        });
        let dirs: Vec<String> = plughost::all_default_dirs().iter().map(|(f, d)| format!("{} {}", f.label(), d.display())).collect();
        ui.label(RichText::new(engine::tf!("Cartelle: {}", "Folders: {}", dirs.join(" · "))).size(10.5).color(theme::TEXT_DIM));
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("plugins").striped(true).num_columns(4).show(ui, |ui| {
                ui.label(RichText::new(tx("Nome", "Name")).strong());
                ui.label(RichText::new(tx("Produttore", "Manufacturer")).strong());
                ui.label(RichText::new(tx("Tipo", "Type")).strong());
                ui.label("");
                ui.end_row();
                for p in app.plugins.catalog.clone() {
                    ui.label(&p.name);
                    ui.label(RichText::new(&p.vendor).color(theme::TEXT_DIM));
                    ui.label(format!("{} · {}", if p.is_instrument { tx("Strumento", "Instrument") } else { tx("Effetto", "Effect") }, p.format.label()));
                    if p.is_instrument {
                        if ui.small_button(tx("Nuova traccia", "New Track")).clicked() {
                            new_track = Some(p.clone());
                        }
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
            if !app.plugins.failed_scans.is_empty() {
                ui.separator();
                ui.label(RichText::new(tx("Non caricati", "Not loaded")).strong().color(theme::METER_RED));
                for (p, e) in &app.plugins.failed_scans {
                    ui.label(RichText::new(format!("{p}: {e}")).size(10.5).color(theme::TEXT_DIM));
                }
            }
        });
    });
    app.show_plugin_manager = open;
    if let Some(info) = new_track {
        app.add_plugin_track(&info);
    }
}

/// Inspector della regione: proprietà di riproduzione non distruttive.
/// Le modifiche valgono per tutte le regioni selezionate.
pub(crate) fn region_section(app: &mut SonoraApp, ui: &mut Ui) {
    if app.show_live_loops && app.ll_selected_cell.is_some() && app.selected_region.is_some_and(|(_, r)| app.project.cell_region(r).is_some()) {
        crate::liveloops::inspector(app, ui);
        return;
    }
    let Some(r) = app.selected_region_raw().cloned() else {
        return;
    };
    let n = app.selected_region_ids().len();
    let title = if n > 1 { engine::tf!("Regione: {} selezionate", "Region: {} selected", n) } else { engine::tf!("Regione: {}", "Region: {}", r.name) };
    section(ui, &title, true, |ui| crate::reginsp::region_section(app, ui));
}

/// Parametri degli strumenti interni (inspector e finestra dello strumento).
pub fn builtin_params(ui: &mut Ui, inst: &mut Instrument) {
    match inst {
        Instrument::Synth(p) => {
            ui.label(RichText::new(tx("Forma d'onda", "Waveform")).size(11.0).color(theme::TEXT_DIM));
            egui::ComboBox::from_id_salt("wave").selected_text(p.waveform.label()).show_ui(ui, |ui| {
                for w in Waveform::ALL {
                    crate::theme::sel_value(ui, &mut p.waveform, w, w.label());
                }
            });
            slider(ui, tx("Desintonia osc. 2", "Osc 2 Detune"), &mut p.detune_cents, 0.0..=50.0, " ct", false);
            ui.separator();
            slider(ui, tx("Taglio filtro", "Cutoff"), &mut p.cutoff, 40.0..=16000.0, " Hz", true);
            slider(ui, tx("Risonanza", "Resonance"), &mut p.resonance, 0.0..=0.95, "", false);
            slider(ui, tx("Inviluppo filtro", "Filter Envelope"), &mut p.filter_env, 0.0..=5.0, tx(" ott", " oct"), false);
            ui.separator();
            slider(ui, tx("Attacco", "Attack"), &mut p.attack, 0.001..=3.0, " s", true);
            slider(ui, tx("Decadimento", "Decay"), &mut p.decay, 0.005..=3.0, " s", true);
            slider(ui, tx("Sostegno", "Sustain"), &mut p.sustain, 0.0..=1.0, "", false);
            slider(ui, tx("Rilascio", "Release"), &mut p.release, 0.005..=5.0, " s", true);
            ui.separator();
            slider(ui, tx("Guadagno", "Gain"), &mut p.gain_db, -36.0..=6.0, " dB", false);
        }
        Instrument::Drums(p) => {
            slider(ui, tx("Accordatura", "Tuning"), &mut p.tune, 0.5..=2.0, "×", false);
            slider(ui, tx("Decadimento", "Decay"), &mut p.decay, 0.25..=3.0, "×", false);
            slider(ui, tx("Guadagno", "Gain"), &mut p.gain_db, -36.0..=6.0, " dB", false);
            ui.label(
                RichText::new(tx(
                    "Note: 36 cassa · 38 rullante · 39 clap · 42/46 charleston · 45/47/50 tom · 49 crash · 51 ride",
                    "Notes: 36 kick · 38 snare · 39 clap · 42/46 hi-hat · 45/47/50 tom · 49 crash · 51 ride",
                ))
                .size(10.5)
                .color(theme::TEXT_DIM),
            );
        }
        Instrument::Plugin(_) | Instrument::Audio(_) | Instrument::Aux | Instrument::SessionPlayer(_) => {}
    }
}

/// Finestra > Apri Inspector della regione mobile (Alt+Maiusc+R): i parametri della regione
/// selezionata in una finestra separata.
pub fn region_float_window(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.win.region_float {
        return;
    }
    let mut open = true;
    egui::Window::new(tx("Inspector della regione", "Region Inspector")).id(egui::Id::unique("region_float_win")).open(&mut open).default_width(300.0).default_pos([300.0, 140.0]).resizable(false).collapsible(true).show(ctx, |ui| {
        if app.selected_region_ref().is_none() {
            ui.label(RichText::new(tx("Nessuna regione selezionata", "No region selected")).color(theme::TEXT_DIM));
        } else {
            region_section(app, ui);
        }
    });
    if !open {
        app.win.region_float = false;
    }
}

/// Larghezza della colonna delle etichette dell'Inspector (Logic: ≈ metà dei 134 pt).
/// Colonna etichette (66 px × 1,41 ridotti per stare nei 190 pt del pannello).
pub const LABEL_W: f32 = 88.0;

/// Etichetta dell'Inspector come in Logic: colonna fissa, testo piccolo allineato a destra
/// (troncato, con il nome completo nel fumetto).
pub fn lab(ui: &mut egui::Ui, text: &str) {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(LABEL_W, 14.0), egui::Sense::hover());
    let font = egui::FontId::proportional(10.0);
    // In Logic le etichette dei parametri finiscono con i due punti («Muto:», «Canale:»).
    let colon = format!("{text}:");
    let full = ui.painter().layout_no_wrap(colon.clone(), font.clone(), theme::TEXT_DIM);
    let shown = if full.size().x > LABEL_W {
        let mut t: String = text.chars().collect();
        while !t.is_empty() && ui.painter().layout_no_wrap(format!("{t}…"), font.clone(), theme::TEXT_DIM).size().x > LABEL_W {
            t.pop();
        }
        format!("{}…", t.trim_end())
    } else {
        colon
    };
    ui.painter().text(rect.right_center(), egui::Align2::RIGHT_CENTER, &shown, font, theme::TEXT_DIM);
    if shown.ends_with('…') {
        resp.on_hover_text(text);
    }
}

/// Stile compatto dell'Inspector: corpo 10 pt, righe basse, menu e campi stretti.
pub fn compact_style(ui: &mut egui::Ui) {
    let st = ui.style_mut();
    for (k, f) in st.text_styles.iter_mut() {
        match k {
            egui::TextStyle::Body | egui::TextStyle::Button => f.size = 11.0,
            egui::TextStyle::Small => f.size = 9.5,
            _ => {}
        }
    }
    // Colonna valori 66 px × 1,41 meno le frecce.
    st.spacing.combo_width = 82.0;
    st.spacing.interact_size = egui::vec2(28.0, 15.0);
    st.spacing.item_spacing = egui::vec2(4.0, 2.0);
    st.spacing.button_padding = egui::vec2(3.0, 0.0);
    st.spacing.text_edit_width = 110.0;
    st.spacing.slider_width = 60.0;
}

#[cfg(test)]
mod scroll_tests {
    use super::*;

    #[test]
    fn colonna_inspector_scorre_tutta() {
        // Righe chiuse a 1440×900 (vista 812, righe 76): le strip arrivano fino in fondo.
        assert_eq!(strips_height(812.0, 76.0), 736.0);
        // Righe aperte o Aiuto rapido: le strip restano alte quanto il contenuto e la colonna
        // intera (strip comprese) diventa più alta della vista, quindi scorre.
        let used = 76.0 + 300.0;
        let h = strips_height(812.0, used);
        assert_eq!(h, STRIP_CONTENT_H);
        assert!(used + h > 812.0);
    }
}
