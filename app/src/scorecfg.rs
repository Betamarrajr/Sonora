use eframe::egui;
use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{Color32, Pos2, Rect, RichText, Stroke, Ui, pos2, vec2};
use engine::{tx, ChordGrid, ScoreSet, StaffStyleDef};

// ================================================================== Griglie di accordi (Chord Grid Library)

pub fn chord_grid_library(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_chord_grid_lib {
        return;
    }
    let mut open = true;
    egui::Window::new(tx("Libreria griglie di accordi", "Chord Grid Library"))
        .open(&mut open)
        .default_size([460.0, 400.0])
        .resizable(true)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, "+").clicked() {
                    app.project.chord_grids.push(ChordGrid::new_guitar("New"));
                }
                if crate::theme::btn(ui, tx("Elimina", "Delete")).clicked() {
                    if let Some(sel) = app.chord_grid_sel {
                        if sel < app.project.chord_grids.len() {
                            app.project.chord_grids.remove(sel);
                            app.chord_grid_sel = None;
                        }
                    }
                }
            });
            ui.separator();

            let n = app.project.chord_grids.len();
            let cols = ((ui.available_width() / 100.0).floor() as usize).max(1);
            egui::Grid::new("chord_grids").num_columns(cols).spacing([8.0, 8.0]).show(ui, |ui| {
                for (i, cg) in app.project.chord_grids.iter().enumerate() {
                    let sel = app.chord_grid_sel == Some(i);
                    let resp = ui.allocate_response(vec2(90.0, 110.0), egui::Sense::click());
                    let r = resp.rect;
                    let p = ui.painter_at(r);

                    let bg = if sel { theme::LANE_SEL } else { theme::LANE };
                    p.rect_filled(r, 4.0, bg);

                    draw_chord_grid(&p, r.shrink2(vec2(8.0, 18.0)), cg);
                    p.text(
                        pos2(r.center().x, r.bottom() - 4.0),
                        egui::Align2::CENTER_BOTTOM,
                        &cg.name,
                        egui::FontId::proportional(10.0),
                        theme::TEXT,
                    );

                    if resp.clicked() {
                        app.chord_grid_sel = Some(i);
                    }
                    if (i + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });

            // Editor inline.
            if let Some(sel) = app.chord_grid_sel {
                if sel < app.project.chord_grids.len() {
                    ui.separator();
                    let cg = &mut app.project.chord_grids[sel];
                    ui.horizontal(|ui| {
                        ui.label(tx("Nome", "Name"));
                        ui.text_edit_singleline(&mut cg.name);
                    });
                    ui.horizontal(|ui| {
                        ui.label(tx("Corde", "Strings"));
                        ui.add(egui::DragValue::new(&mut cg.strings).range(4..=8));
                        ui.label(tx("Tasti", "Frets"));
                        ui.add(egui::DragValue::new(&mut cg.frets).range(3..=12));
                    });
                    cg.fingers.resize(cg.strings as usize, None);
                    ui.horizontal_wrapped(|ui| {
                        for s in 0..cg.strings as usize {
                            ui.vertical(|ui| {
                                ui.label(format!("{}", s + 1));
                                let mut v = cg.fingers[s].map(|f| f as i32).unwrap_or(-1);
                                if ui.add(egui::DragValue::new(&mut v).range(-1..=cg.frets as i32)).changed() {
                                    cg.fingers[s] = if v < 0 { None } else { Some(v as u8) };
                                }
                            });
                        }
                    });
                }
            }
        });
    app.show_chord_grid_lib = open;
}

fn draw_chord_grid(p: &egui::Painter, r: Rect, cg: &ChordGrid) {
    let strings = cg.strings.max(2) as f32;
    let frets = cg.frets.max(2) as f32;
    let sw = r.width() / (strings - 1.0);
    let fh = r.height() / frets;
    let col = Color32::from_gray(80);

    // Linee corde.
    for s in 0..cg.strings {
        let x = r.left() + s as f32 * sw;
        p.line_segment([pos2(x, r.top()), pos2(x, r.bottom())], Stroke::new(1.0, col));
    }
    // Tasti.
    for f in 0..=cg.frets {
        let y = r.top() + f as f32 * fh;
        p.line_segment([pos2(r.left(), y), pos2(r.right(), y)], Stroke::new(if f == 0 { 2.5 } else { 1.0 }, col));
    }
    // Dita.
    for (s, fing) in cg.fingers.iter().enumerate() {
        let x = r.left() + s as f32 * sw;
        match fing {
            Some(f) if *f > 0 => {
                let y = r.top() + (*f as f32 - 0.5) * fh;
                p.circle_filled(pos2(x, y), sw.min(fh) * 0.3, Color32::from_rgb(80, 160, 240));
            }
            None => {
                p.text(pos2(x, r.top() - 6.0), egui::Align2::CENTER_BOTTOM, "×", egui::FontId::proportional(9.0), Color32::from_gray(120));
            }
            _ => {
                p.text(pos2(x, r.top() - 6.0), egui::Align2::CENTER_BOTTOM, "○", egui::FontId::proportional(9.0), Color32::from_gray(120));
            }
        }
    }
    // Barrè.
    for &(from, to, fret) in &cg.barres {
        let y = r.top() + (fret as f32 - 0.5) * fh;
        let x0 = r.left() + from as f32 * sw;
        let x1 = r.left() + to as f32 * sw;
        p.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(4.0, Color32::from_rgb(80, 160, 240)));
    }
}

// ================================================================== Impostazioni partitura (Impostazioni Progetto > Partitura)

/// Schede di Impostazioni progetto ▸ Partitura.
pub fn tab_names() -> [&'static str; 8] {
    [
        tx("Globali", "Global"),
        tx("Numeri e nomi", "Numbers & Names"),
        tx("Intavolatura", "Tablature"),
        tx("Accordi e griglie", "Chords & Grids"),
        tx("Chiavi, metri e armature", "Clefs & Signatures"),
        tx("Layout", "Layout"),
        tx("Significato MIDI", "MIDI Meaning"),
        tx("Colori", "Colors"),
    ]
}

fn cm(ui: &mut egui::Ui, v: &mut f32) {
    ui.add(egui::DragValue::new(v).range(0.0..=10.0).speed(0.01).max_decimals(2).suffix(" cm"));
}

pub fn score_settings_window(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_score_settings {
        return;
    }
    let mut open = true;
    let mut tab = app.score_cfg_tab;
    egui::Window::new(tx("Impostazioni progetto ▸ Partitura", "Project Settings ▸ Score")).open(&mut open).default_width(560.0).show(ctx, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (k, l) in tab_names().iter().enumerate() {
                if crate::theme::sel_label(ui, tab == k as u8, *l).clicked() {
                    tab = k as u8;
                }
            }
        });
        ui.separator();
        let s = &mut app.project.score_settings;
        match tab {
            0 => {
                egui::Grid::new("sg_glob").num_columns(2).spacing([12.0, 5.0]).show(ui, |ui| {
                    for (k, l) in [tx("Margine superiore", "Top Margin"), tx("Margine inferiore", "Bottom Margin"), tx("Margine sinistro", "Left Margin"), tx("Margine destro", "Right Margin")].iter().enumerate() {
                        ui.label(*l);
                        cm(ui, &mut s.margins_cm[k]);
                        ui.end_row();
                    }
                    ui.label(tx("Spazio intestazione", "Header Space"));
                    cm(ui, &mut s.header_cm);
                    ui.end_row();
                    ui.label(tx("Distanza linee", "Line Distance"));
                    cm(ui, &mut s.line_distance_cm);
                    ui.end_row();
                    ui.label(tx("Max misure/riga", "Max. Bars/Line"));
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut s.max_bars_line).range(0..=32));
                        if s.max_bars_line == 0 {
                            ui.label(RichText::new(tx("Nessun limite", "No Limit")).color(theme::TEXT_DIM));
                        }
                    });
                    ui.end_row();
                    for (l, v) in [
                        (tx("Spaziatura costante", "Constant Spacing"), &mut s.spacing_const),
                        (tx("Spaziatura proporzionale", "Proportional Spacing"), &mut s.spacing_prop),
                        (tx("Spaziatura barre", "Bar Spacing"), &mut s.spacing_bars),
                        (tx("Fattore inclinazione tratti d'unione", "Beam Slant Factor"), &mut s.beam_slant),
                        (tx("Inclinazione minima", "Minimum Slant"), &mut s.slant_min),
                        (tx("Inclinazione massima", "Maximum Slant"), &mut s.slant_max),
                        (tx("Posizione pedale di default", "Default Pedal Position"), &mut s.pedal_pos),
                    ] {
                        ui.label(l);
                        ui.add(egui::DragValue::new(v).range(0..=300));
                        ui.end_row();
                    }
                });
                ui.label(RichText::new(tx("Posizione pedale 0 = Nascondi", "Pedal Position 0 = Hide")).size(10.0).color(theme::TEXT_DIM));
                crate::theme::check_box(ui, &mut s.slur_space, tx("Aggiungi spazio per le legature", "Add Space for Slurs"));
                crate::theme::check_box(ui, &mut s.alt_margins, tx("Margini alternati", "Alternating Margins"));
                crate::theme::check_box(ui, &mut s.open_single, tx("Apri pentagrammi singoli", "Open Single Staffs"));
                crate::theme::check_box(ui, &mut s.justify_last, tx("Giustifica ultimo pentagramma", "Justify Last Staff"));
                crate::theme::check_box(ui, &mut s.alt_repeats, tx("Simboli di ripetizione alternativi", "Alternative Repeat Symbols"));
                crate::theme::check_box(ui, &mut s.hide_muted_notes, tx("Nascondi le note mute", "Hide Muted Notes"));
                crate::theme::check_box(ui, &mut s.hide_muted_regions, tx("Nascondi le regioni mute", "Hide Muted Regions"));
                crate::theme::check_box(ui, &mut s.hide_muted_tracks, tx("Nascondi le tracce mute", "Hide Muted Tracks"));
                crate::theme::check_box(ui, &mut s.allow_alias_edit, tx("Consenti modifica alias/loop", "Allow Alias/Loop Editing"));
                crate::theme::check_box(ui, &mut s.fill_gaps, tx("Riempi spazi", "Fill Gaps"));
            }
            1 => {
                ui.horizontal(|ui| {
                    ui.label(tx("Titolo", "Title"));
                    ui.text_edit_singleline(&mut s.title);
                });
                ui.horizontal(|ui| {
                    ui.label(tx("Compositore", "Composer"));
                    ui.text_edit_singleline(&mut s.composer);
                });
                ui.horizontal(|ui| {
                    ui.label("Copyright");
                    ui.text_edit_singleline(&mut s.copyright);
                });
                ui.separator();
                crate::theme::check_box(ui, &mut s.show_page_numbers, tx("Numeri di pagina", "Page Numbers"));
                crate::theme::check_box(ui, &mut s.show_bar_numbers, tx("Numeri di battuta", "Bar Numbers"));
                ui.horizontal(|ui| {
                    ui.label(tx("Numera ogni", "Number every"));
                    ui.add(egui::DragValue::new(&mut s.bar_number_every).range(1..=16));
                    ui.label(tx("battute", "bars"));
                });
                crate::theme::check_box(ui, &mut s.show_instrument_names, tx("Nomi degli strumenti", "Instrument Names"));
            }
            2 => {
                ui.horizontal(|ui| {
                    ui.label(tx("Corde", "Strings"));
                    ui.add(egui::DragValue::new(&mut s.tab_strings).range(4..=8));
                });
            }
            3 => {
                egui::Grid::new("sg_chords").num_columns(2).spacing([12.0, 5.0]).show(ui, |ui| {
                    ui.label(tx("Lingua", "Language"));
                    let langs = [tx("Internazionale (B, Bb, F#…)", "International (B, Bb, F#…)"), tx("Italiano (Do, Re, Mi…)", "Italian (Do, Re, Mi…)"), tx("Tedesco (H, B, Fis…)", "German (H, B, Fis…)")];
                    egui::ComboBox::from_id_salt("sg_lang").selected_text(langs[s.chord_language as usize % 3]).show_ui(ui, |ui| {
                        for (k, l) in langs.iter().enumerate() {
                            crate::theme::sel_value(ui, &mut s.chord_language, k as u8, *l);
                        }
                    });
                    ui.end_row();
                    let sc = [tx("Ridotta 75", "Reduced 75"), tx("Normale 100", "Normal 100"), tx("Ingrandita 125", "Enlarged 125")];
                    ui.label(tx("Scala griglie", "Grid Scaling"));
                    egui::ComboBox::from_id_salt("sg_gs").selected_text(sc[s.grid_scaling as usize % 3]).show_ui(ui, |ui| {
                        for (k, l) in sc.iter().enumerate() {
                            crate::theme::sel_value(ui, &mut s.grid_scaling, k as u8, *l);
                        }
                    });
                    ui.end_row();
                    ui.label(tx("Scala accordi", "Chord Scaling"));
                    egui::ComboBox::from_id_salt("sg_cs").selected_text(sc[s.chord_scaling as usize % 3]).show_ui(ui, |ui| {
                        for (k, l) in sc.iter().enumerate() {
                            crate::theme::sel_value(ui, &mut s.chord_scaling, k as u8, *l);
                        }
                    });
                    ui.end_row();
                    ui.label(tx("Numero minimo di tasti", "Minimum Number of Frets"));
                    ui.add(egui::DragValue::new(&mut s.min_frets).range(3..=8));
                    ui.end_row();
                });
                crate::theme::check_box(ui, &mut s.show_fingering, tx("Mostra diteggiatura", "Show Fingering"));
                crate::theme::check_box(ui, &mut s.left_handed, tx("Mancino", "Left-Handed"));
                if crate::theme::btn(ui, tx("Libreria griglie di accordi…", "Chord Grid Library…")).clicked() {
                    app.show_chord_grid_lib = true;
                }
            }
            4 => {
                let clefs = [tx("Automatico", "Auto"), tx("Violino", "Treble"), tx("Basso", "Bass"), tx("Contralto", "Alto"), tx("Tenore", "Tenor")];
                ui.horizontal(|ui| {
                    ui.label(tx("Chiave predefinita", "Default Clef"));
                    egui::ComboBox::from_id_salt("def_clef").selected_text(clefs[s.default_clef as usize % clefs.len()]).show_ui(ui, |ui| {
                        for (k, l) in clefs.iter().enumerate() {
                            crate::theme::sel_value(ui, &mut s.default_clef, k as u8, *l);
                        }
                    });
                });
                crate::theme::check_box(ui, &mut s.clef_every_line, tx("Chiave su ogni riga", "Clef on Every Line"));
                crate::theme::check_box(ui, &mut s.show_key_signature, tx("Armatura di chiave", "Key Signature"));
                crate::theme::check_box(ui, &mut s.show_time_signature, tx("Indicazione di tempo", "Time Signature"));
                crate::theme::check_box(ui, &mut s.courtesy_accidentals, tx("Alterazioni di cortesia", "Courtesy Accidentals"));
            }
            5 => {
                ui.horizontal(|ui| {
                    ui.label(tx("Dimensione carattere", "Font Size"));
                    ui.add(egui::DragValue::new(&mut s.font_size).range(6..=36));
                });
                ui.horizontal(|ui| {
                    ui.label(tx("Margine pagina (mm)", "Page Margin (mm)"));
                    ui.add(egui::DragValue::new(&mut s.page_margin_mm).range(5.0..=50.0).speed(0.5));
                });
            }
            6 => {
                crate::theme::check_box(ui, &mut s.midi_meaning_velocity, tx("Gli accenti cambiano la velocity in riproduzione", "Accents change velocity on playback"));
            }
            _ => {
                let modes = [tx("Nero", "Black"), tx("Per velocity", "By Velocity"), tx("Per altezza", "By Pitch")];
                ui.horizontal(|ui| {
                    ui.label(tx("Colori delle note", "Note Colors"));
                    egui::ComboBox::from_id_salt("sg_col").selected_text(modes[s.color_mode as usize % 3]).show_ui(ui, |ui| {
                        for (k, l) in modes.iter().enumerate() {
                            crate::theme::sel_value(ui, &mut s.color_mode, k as u8, *l);
                        }
                    });
                });
            }
        }
    });
    app.score_cfg_tab = tab;
    app.show_score_settings = open;
}

// ================================================================== Stili di rigo

pub fn staff_styles_window(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_staff_styles {
        return;
    }
    let mut open = true;
    egui::Window::new(tx("Stili di rigo", "Staff Styles"))
        .open(&mut open)
        .default_size([400.0, 350.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, "+").clicked() {
                    let id = app.project.alloc_id();
                    app.project.staff_styles.push(StaffStyleDef {
                        id,
                        name: tx("Nuovo stile", "New Style").into(),
                        ..Default::default()
                    });
                }
                if crate::theme::btn(ui, tx("Elimina", "Delete")).clicked() {
                    if let Some(sel) = app.staff_style_sel {
                        if sel < app.project.staff_styles.len() {
                            app.project.staff_styles.remove(sel);
                            app.staff_style_sel = None;
                        }
                    }
                }
            });
            ui.separator();

            // Lista.
            egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                for (i, ss) in app.project.staff_styles.iter().enumerate() {
                    if crate::theme::sel_label(ui, app.staff_style_sel == Some(i), &ss.name).clicked() {
                        app.staff_style_sel = Some(i);
                    }
                }
            });

            // Editor.
            if let Some(sel) = app.staff_style_sel {
                if sel < app.project.staff_styles.len() {
                    ui.separator();
                    let ss = &mut app.project.staff_styles[sel];
                    ui.horizontal(|ui| {
                        ui.label(tx("Nome", "Name"));
                        ui.text_edit_singleline(&mut ss.name);
                    });
                    let clefs = [tx("Violino", "Treble"), tx("Basso", "Bass"), tx("Contralto", "Alto"), tx("Tenore", "Tenor"), tx("Percussioni", "Drums")];
                    ui.horizontal(|ui| {
                        ui.label(tx("Chiave", "Clef"));
                        egui::ComboBox::from_id_salt("ss_clef").selected_text(clefs[ss.clef as usize % clefs.len()]).show_ui(ui, |ui| {
                            for (k, l) in clefs.iter().enumerate() {
                                crate::theme::sel_value(ui, &mut ss.clef, k as u8, *l);
                            }
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.label(tx("Trasposizione", "Transpose"));
                        ui.add(egui::DragValue::new(&mut ss.transpose).range(-24..=24));
                    });
                    ui.horizontal(|ui| {
                        ui.label(tx("Righe", "Lines"));
                        ui.add(egui::DragValue::new(&mut ss.line_count).range(1..=6));
                    });
                    crate::theme::check_box(ui, &mut ss.small, tx("Rigo piccolo", "Small Staff"));
                }
            }
        });
    app.show_staff_styles = open;
}

// ================================================================== Score Set

pub fn score_sets_window(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_score_sets {
        return;
    }
    let mut open = true;
    egui::Window::new(tx("Score Set", "Score Sets"))
        .open(&mut open)
        .default_size([420.0, 380.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, "+").clicked() {
                    let id = app.project.alloc_id();
                    app.project.score_sets.push(ScoreSet {
                        id,
                        name: tx("Nuovo set", "New Set").into(),
                        track_ids: Vec::new(),
                    });
                }
                if crate::theme::btn(ui, tx("Elimina", "Delete")).clicked() {
                    if let Some(sel) = app.score_set_sel {
                        if sel < app.project.score_sets.len() {
                            app.project.score_sets.remove(sel);
                            app.score_set_sel = None;
                        }
                    }
                }
            });
            ui.separator();

            // Lista set.
            for (i, ss) in app.project.score_sets.iter().enumerate() {
                if crate::theme::sel_label(ui, app.score_set_sel == Some(i), &ss.name).clicked() {
                    app.score_set_sel = Some(i);
                }
            }

            // Editor del set selezionato.
            if let Some(sel) = app.score_set_sel {
                if sel < app.project.score_sets.len() {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(tx("Nome", "Name"));
                        ui.text_edit_singleline(&mut app.project.score_sets[sel].name);
                    });
                    ui.label(RichText::new(tx("Tracce incluse", "Included Tracks")).strong());
                    egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                        let track_ids: Vec<(u64, String)> = app.project.tracks.iter().map(|t| (t.id, t.name.clone())).collect();
                        for (tid, name) in &track_ids {
                            let included = app.project.score_sets[sel].track_ids.contains(tid);
                            let mut checked = included;
                            if crate::theme::check_box(ui, &mut checked, name.as_str()).changed() {
                                if checked {
                                    app.project.score_sets[sel].track_ids.push(*tid);
                                } else {
                                    app.project.score_sets[sel].track_ids.retain(|&id| id != *tid);
                                }
                            }
                        }
                    });
                }
            }
        });
    app.show_score_sets = open;
}

// ================================================================== Stampa

/// Apre un file con l'applicazione predefinita del sistema.
fn open_with_system(path: &std::path::Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        std::process::Command::new("cmd").args(["/C", "start", ""]).arg(path).spawn().map(|_| ())
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("xdg-open").arg(path).spawn().map(|_| ())
    }
}

fn score_name(app: &SonoraApp) -> String {
    let t = &app.project.score_settings.title;
    let base = if t.is_empty() { app.project.name.clone() } else { t.clone() };
    base.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c }).collect()
}

pub fn print_dialog(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_print {
        return;
    }
    let tracks = crate::score::shown_tracks(app);
    let (from, to) = crate::score::shown_range(app, &tracks);
    let mut open = true;
    egui::Window::new(tx("Stampa partitura", "Print Score")).open(&mut open).default_width(340.0).show(ctx, |ui| {
        let s = &app.project.score_settings;
        ui.label(format!("{}: {}", tx("Titolo", "Title"), if s.title.is_empty() { &app.project.name } else { &s.title }));
        if !s.composer.is_empty() {
            ui.label(format!("{}: {}", tx("Compositore", "Composer"), s.composer));
        }
        let names: Vec<String> = tracks.iter().filter_map(|t| app.project.track(*t)).map(|t| t.name.clone()).collect();
        ui.label(format!("{}: {}", tx("Tracce", "Tracks"), if names.is_empty() { tx("nessuna", "none").to_string() } else { names.join(", ") }));
        ui.label(format!("{} {} – {}", tx("Battute", "Bars"), app.project.bar_at(from).index + 1, app.project.bar_at(to.saturating_sub(1)).index + 1));
        ui.label(RichText::new(tx("La partitura impaginata si apre nel browser o nel visualizzatore predefinito, da cui si stampa (anche in PDF).", "The laid-out score opens in your default browser or viewer, where you can print it (also to PDF).")).size(10.5).color(theme::TEXT_DIM));
        ui.separator();
        let lead = app.score_view == engine::ScoreViewMode::LeadSheet;
        ui.horizontal(|ui| {
            if ui.add_enabled(!tracks.is_empty(), crate::theme::btnw(ui, RichText::new(tx("Stampa…", "Print…")).strong())).clicked() {
                let svg = crate::notation::score_svg(&app.project, &tracks, from, to, lead);
                let path = std::env::temp_dir().join(format!("{} - {}.svg", score_name(app), tx("partitura", "score")));
                app.status = match std::fs::write(&path, svg).and_then(|_| open_with_system(&path)) {
                    Ok(()) => tx("Partitura aperta per la stampa", "Score opened for printing").into(),
                    Err(e) => engine::tf!("Stampa non riuscita: {e}", "Printing failed: {e}"),
                };
                app.show_print = false;
            }
            if ui.add_enabled(!tracks.is_empty(), crate::theme::btnw(ui, tx("Salva come SVG…", "Save as SVG…"))).clicked() {
                if let Some(path) = crate::ctlsurf::file_dialog().add_filter("SVG", &["svg"]).set_file_name(format!("{}.svg", score_name(app))).save_file() {
                    let svg = crate::notation::score_svg(&app.project, &tracks, from, to, lead);
                    app.status = match std::fs::write(&path, svg) {
                        Ok(()) => engine::tf!("Partitura salvata in {}", "Score saved to {}", path.display()),
                        Err(e) => e.to_string(),
                    };
                }
            }
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                app.show_print = false;
            }
        });
    });
    if !open {
        app.show_print = false;
    }
}

// ================================================================== Esportazione MusicXML

pub fn musicxml_export(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_musicxml_export {
        return;
    }
    // Tutte le tracce MIDI con note, oppure quelle dello Score Set scelto.
    let tracks: Vec<u64> = match app.score_set_sel.and_then(|k| app.project.score_sets.get(k)) {
        Some(set) if !set.track_ids.is_empty() => set.track_ids.clone(),
        _ => app.project.tracks.iter().filter(|t| t.regions.iter().any(|r| r.audio.is_none() && !r.notes.is_empty())).map(|t| t.id).collect(),
    };
    let mut open = true;
    egui::Window::new(tx("Esporta partitura come MusicXML", "Export Score as MusicXML")).open(&mut open).default_width(340.0).show(ctx, |ui| {
        let n_notes: usize = tracks.iter().filter_map(|t| app.project.track(*t)).flat_map(|t| t.regions.iter()).map(|r| r.notes.len()).sum();
        ui.label(format!("{}: {}", tx("Tracce", "Tracks"), tracks.len()));
        ui.label(format!("{}: {n_notes}", tx("Note", "Notes")));
        ui.separator();
        ui.horizontal(|ui| {
            if ui.add_enabled(!tracks.is_empty(), crate::theme::btnw(ui, RichText::new(tx("Esporta…", "Export…")).strong())).clicked() {
                if let Some(path) = crate::ctlsurf::file_dialog().add_filter("MusicXML", &["musicxml", "xml"]).set_file_name(format!("{}.musicxml", score_name(app))).save_file() {
                    let (mut a, mut b) = (u64::MAX, 0u64);
                    for r in tracks.iter().filter_map(|t| app.project.track(*t)).flat_map(|t| t.regions.iter()).filter(|r| r.audio.is_none()) {
                        a = a.min(r.start);
                        b = b.max(r.end());
                    }
                    let from = app.project.bar_at(if a == u64::MAX { 0 } else { a }).start;
                    let xml = crate::notation::musicxml(&app.project, &tracks, from, b.max(from + 1));
                    app.status = match std::fs::write(&path, xml) {
                        Ok(()) => engine::tf!("MusicXML esportato in {}", "MusicXML exported to {}", path.display()),
                        Err(e) => e.to_string(),
                    };
                    app.show_musicxml_export = false;
                }
            }
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                app.show_musicxml_export = false;
            }
        });
    });
    if !open {
        app.show_musicxml_export = false;
    }
}
