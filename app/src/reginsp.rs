//! Inspector della regione come in Logic Pro: parametri principali in alto e quelli avanzati
//! sotto "Altro". Con più regioni selezionate i valori diversi mostrano "*": le modifiche sono
//! relative (si conservano le differenze); con Alt+Maiusc diventano assolute.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, RichText, Ui};
use engine::lang::tx;
use engine::{Dynamics, FadeType, Gate, PPQ, Region};

/// Valore del menu Quantizza: etichetta, griglia (tick), swing, seconda griglia.
#[derive(Clone, Copy)]
pub struct QuantValue {
    pub label: &'static str,
    pub grid: u64,
    pub swing: u8,
    pub grid2: u64,
}

const fn q(label: &'static str, grid: u64) -> QuantValue {
    QuantValue { label, grid, swing: 50, grid2: 0 }
}

const fn qs(label: &'static str, grid: u64, swing: u8) -> QuantValue {
    QuantValue { label, grid, swing, grid2: 0 }
}

/// Menu Quantizza di Logic (normali, terzine, swing, irregolari, misti). 1/4 = PPQ.
pub fn quant_values() -> Vec<Vec<QuantValue>> {
    let w = PPQ * 4;
    vec![
        vec![q("off", 0)],
        vec![q("1/1", w), q("1/2", w / 2), q("1/4", w / 4), q("1/8", w / 8), q("1/16", w / 16), q("1/32", w / 32), q("1/64", w / 64)],
        vec![q("1/3 (1/2T)", w / 3), q("1/6 (1/4T)", w / 6), q("1/12 (1/8T)", w / 12), q("1/24 (1/16T)", w / 24), q("1/48 (1/32T)", w / 48), q("1/96 (1/64T)", w / 96)],
        vec![
            qs("1/8 Swing A", w / 8, 50),
            qs("1/8 Swing B", w / 8, 54),
            qs("1/8 Swing C", w / 8, 58),
            qs("1/8 Swing D", w / 8, 62),
            qs("1/8 Swing E", w / 8, 66),
            qs("1/8 Swing F", w / 8, 71),
        ],
        vec![
            qs("1/16 Swing A", w / 16, 50),
            qs("1/16 Swing B", w / 16, 54),
            qs("1/16 Swing C", w / 16, 58),
            qs("1/16 Swing D", w / 16, 62),
            qs("1/16 Swing E", w / 16, 66),
            qs("1/16 Swing F", w / 16, 71),
        ],
        vec![q("5-Tuplet/4", w / 5), q("5-Tuplet/8", w / 10), q("7-Tuplet", w / 7), q("9-Tuplet", w / 9)],
        vec![
            QuantValue { label: "1/8 & 1/12", grid: w / 8, swing: 50, grid2: w / 12 },
            QuantValue { label: "1/16 & 1/12", grid: w / 16, swing: 50, grid2: w / 12 },
            QuantValue { label: "1/16 & 1/24", grid: w / 16, swing: 50, grid2: w / 24 },
        ],
    ]
}

fn quant_label_p(p: &engine::Project, r: &Region) -> String {
    if let Some(g) = r.p.groove {
        return p.grooves.iter().find(|x| x.source == g).map(|x| x.name.clone()).unwrap_or_else(|| tx("Groove", "Groove").into());
    }
    quant_label(r)
}

fn quant_label(r: &Region) -> String {
    if r.quantize == 0 {
        return tx("Non attivo", "Off").to_string();
    }
    let all: Vec<QuantValue> = quant_values().into_iter().flatten().collect();
    let swing_preset = r.p.q_swing.is_some();
    let found = all.iter().find(|v| v.grid == r.quantize && v.grid2 == r.p.quantize2 && v.label.contains("Swing") == swing_preset && (!swing_preset || v.swing == r.p.swing()));
    let found = found.or_else(|| all.iter().find(|v| v.grid == r.quantize && v.grid2 == r.p.quantize2 && !v.label.contains("Swing")));
    found.map(|v| v.label.to_string()).unwrap_or_else(|| format!("{} tick", r.quantize))
}

fn dim(t: &str) -> RichText {
    RichText::new(t).size(11.0).color(theme::TEXT_DIM)
}

/// Contrassegno "*" se il valore differisce tra le regioni selezionate.
fn star(differs: bool) -> &'static str {
    if differs { " *" } else { "" }
}

pub fn region_section(app: &mut SonoraApp, ui: &mut Ui) {
    let Some(r) = app.selected_region_raw().cloned() else {
        ui.label(dim(tx("Nessuna regione selezionata", "No region selected")));
        return;
    };
    let ids = app.selected_region_ids();
    let all: Vec<Region> = ids.iter().filter_map(|i| app.region_ref(*i).cloned()).collect();
    let differs = |f: &dyn Fn(&Region) -> String| all.iter().any(|x| f(x) != f(&r));
    let absolute = ui.input(|i| i.modifiers.alt && i.modifiers.shift);
    let mut e = r.clone();
    let mut take_choice: Option<usize> = None;
    let mut locate: Option<u64> = None;
    let more_id = egui::Id::unique("region_inspector_more");
    let mut more: bool = ui.data(|d| d.get_temp(more_id)).unwrap_or(false);
    let is_audio = r.audio.is_some();
    let mut make_groove = false;
    let mut remove_groove: Option<u64> = None;

    if r.is_take_folder() && ids.len() == 1 {
        ui.horizontal(|ui| {
            crate::inspector::lab(ui, tx("Take", "Take"));
            let cur = if r.comp.is_empty() { r.takes.get(r.active_take).map(|t| t.name.clone()).unwrap_or_default() } else { tx("Comp", "Comp").to_string() };
            egui::ComboBox::from_id_salt("take_sel").selected_text(cur).show_ui(ui, |ui| {
                for (i, t) in r.takes.iter().enumerate() {
                    if crate::theme::sel_label(ui, r.comp.is_empty() && r.active_take == i, &t.name).clicked() {
                        take_choice = Some(i);
                    }
                }
            });
        });
    }
    // Logic 13: riquadro con i sottogruppi Generali (con Altro), Quantizza (con Altro),
    // Dissolvenze (audio) e Dettagli (Posizione, Durata, Blocca posizione temporale).
    use crate::insp13::{boxed, check, group, row, value_text};
    let lab = |t: &str, d: bool| format!("{t}{}", star(d));
    let mut new_start: Option<u64> = None;
    let mut new_len: Option<u64> = None;
    let mut lock = r.smpte_locked;
    boxed(ui, |ui| {
    if group(ui, "reg_gen", tx("Generali", "General"), true, false, true) {
        if !is_audio {
            // Colore della regione (pulsante pieno nel colore, come nel PNG).
            row(ui, tx("Colore", "Color"), false, |ui| {
                let c = r.p.color.map(|c| egui::Color32::from_rgb(c[0], c[1], c[2])).unwrap_or_else(|| app.track_of_region(r.id).and_then(|t| app.project.track(t)).map(|t| theme::track_color(t.color)).unwrap_or(theme::ACCENT));
                let (rr, resp) = ui.allocate_exact_size(egui::vec2(64.0, 18.0), egui::Sense::click());
                ui.painter().rect_filled(rr, 4.0, c);
                if resp.clicked() {
                    app.win_color = true;
                }
            });
        }
        row(ui, &lab(tx("Muto", "Mute"), differs(&|x| x.muted.to_string())), false, |ui| check(ui, &mut e.muted));
        row(ui, &lab(tx("Ripeti", "Loop"), differs(&|x| x.looped.to_string())), false, |ui| check(ui, &mut e.looped));
        if let Some(clip) = e.audio.as_mut() {
            let mut semis = (clip.pitch_cents / 100.0).round() as i32;
            let mut fine = clip.pitch_cents - semis as f32 * 100.0;
            let (_, a) = row(ui, &lab(tx("Trasponi", "Transpose"), differs(&|x| x.audio.as_ref().map(|c| (c.pitch_cents / 100.0).round() as i32).unwrap_or(0).to_string())), false, |ui| transpose_field(ui, &mut semis));
            let (_, b) = row(ui, tx("Regola altezza", "Fine Tune"), false, |ui| ui.add(egui::DragValue::new(&mut fine).range(-50.0..=50.0).speed(0.5).max_decimals(0).suffix(" ct")).changed());
            if a || b {
                clip.pitch_cents = semis as f32 * 100.0 + fine;
            }
            row(ui, tx("Flex", "Flex"), false, |ui| {
                let mut follow = clip.follow_tempo.is_some();
                if check(ui, &mut follow).on_hover_text(tx("La regione segue il ritmo del progetto", "The region follows the project tempo")).changed() {
                    let detected = app.pool.tempo.get(&clip.file).copied().flatten().map(|t| t.bpm);
                    clip.follow_tempo = follow.then(|| detected.unwrap_or_else(|| app.project.bpm_at(r.start)));
                    if !follow {
                        clip.set_stretch(1.0);
                    }
                }
            });
            if group(ui, "reg_gen_altro_a", tx("Altro", "More"), true, true, false) {
                let detected = app.pool.tempo.get(&clip.file).copied();
                row(ui, tx("Ritmo smart", "Smart Tempo"), true, |ui| {
                    let rr = value_text(ui, engine::smart_tempo_label(clip.smart_tempo));
                    egui::Popup::menu(&rr).show(|ui| {
                        for m in engine::SmartTempo::ALL {
                            if crate::theme::sel_value(ui, &mut clip.smart_tempo, m, engine::smart_tempo_label(m)).changed() {
                                if m != engine::SmartTempo::Off && detected.is_none() {
                                    app.pool.request_tempo(clip.file);
                                }
                                app.smart_tempo_pending = ids.clone();
                            }
                        }
                    });
                });
                row(ui, tx("Sorgente tonalità", "Pitch Source"), true, |ui| {
                    let rr = value_text(ui, clip.pitch_source.label());
                    egui::Popup::menu(&rr).show(|ui| {
                        for m in engine::PitchSource::ALL {
                            crate::theme::sel_value(ui, &mut clip.pitch_source, m, m.label());
                        }
                    });
                });
                row(ui, tx("Ritmo file", "File Tempo"), true, |ui| match (clip.follow_tempo, detected) {
                    (Some(_), _) => {
                        let src = clip.follow_tempo.as_mut().unwrap();
                        ui.add(egui::DragValue::new(src).range(30.0..=300.0).speed(0.1).max_decimals(4).suffix(" bpm"));
                    }
                    (None, Some(Some(t))) => {
                        value_text(ui, &format!("{:.4} bpm", t.bpm));
                    }
                    (None, Some(None)) => {
                        value_text(ui, "—");
                    }
                    (None, None) => {
                        if ui.small_button(tx("Analizza", "Analyze")).on_hover_text(tx("Ritmo smart: rileva il ritmo del file", "Smart Tempo: detect the file tempo")).clicked() {
                            app.pool.request_tempo(clip.file);
                        }
                    }
                });
                row(ui, &lab(tx("Guadagno", "Gain"), differs(&|x| x.audio.as_ref().map(|c| format!("{:.1}", c.gain_db)).unwrap_or_default())), true, |ui| ui.add(egui::DragValue::new(&mut clip.gain_db).range(-96.0..=30.0).speed(0.1).max_decimals(1).suffix(" dB")));
            }
        } else {
            row(ui, &lab(tx("Scarto velocity", "Velocity Offset"), differs(&|x| x.velocity_offset.to_string())), false, |ui| ui.add(egui::DragValue::new(&mut e.velocity_offset).range(-99..=99)));
        }
        // Ritardo (in tick o in millisecondi: clic sull'etichetta).
        let (dl, _) = row(ui, &lab(tx("Ritardo", "Delay"), differs(&|x| format!("{}{}", x.p.delay_ticks, x.p.delay_ms))), false, |ui| {
            if e.p.delay_in_ms {
                ui.add(egui::DragValue::new(&mut e.p.delay_ms).range(-1000.0..=1000.0).speed(0.1).max_decimals(1).suffix(" ms"));
            } else {
                ui.add(egui::DragValue::new(&mut e.p.delay_ticks).range(-(PPQ as i32) * 4..=PPQ as i32 * 4).suffix(" tk"));
            }
        });
        egui::Popup::menu(&dl).show(|ui| {
            if crate::theme::sel_label(ui, !e.p.delay_in_ms, tx("in tick", "in Ticks")).clicked() {
                e.p.delay_in_ms = false;
            }
            if crate::theme::sel_label(ui, e.p.delay_in_ms, tx("in millisecondi", "in Milliseconds")).clicked() {
                e.p.delay_in_ms = true;
            }
        });
        if !is_audio {
            row(ui, &lab(tx("Trasponi", "Transpose"), differs(&|x| x.transpose.to_string())), false, |ui| {
                let mut t = e.transpose as i32;
                if transpose_field(ui, &mut t) {
                    e.transpose = t.clamp(-96, 96) as i8;
                }
            });
            // Logic 13: «Sorgente tonalità» anche sulle regioni MIDI (segue la traccia Accordo).
            // Manuale 13: per le regioni Session Player «Traccia Accordo» o «Accordi della regione»;
            // per le altre regioni MIDI «Non attivo» (senza scelte).
            let sp = e.session_player.is_some();
            row(ui, tx("Sorgente tonalità", "Pitch Source"), false, |ui| {
                let cur = if !sp { tx("Non attivo", "Off") } else if e.p.follow_global_chords { tx("Traccia Accordo", "Chord Track") } else { tx("Accordi della regione", "Region Chords") };
                let rr = value_text(ui, cur);
                if sp {
                    egui::Popup::menu(&rr).show(|ui| {
                        crate::theme::sel_value(ui, &mut e.p.follow_global_chords, true, tx("Traccia Accordo", "Chord Track"));
                        crate::theme::sel_value(ui, &mut e.p.follow_global_chords, false, tx("Accordi della regione", "Region Chords"));
                    });
                }
            });
            if group(ui, "reg_gen_altro_m", tx("Altro", "More"), true, true, false) {
                row(ui, &lab(tx("Dinamico", "Dynamics"), differs(&|x| x.p.dynamics.label())), true, |ui| {
                    let rr = value_text(ui, &e.p.dynamics.label());
                    egui::Popup::menu(&rr).show(|ui| {
                        for d in Dynamics::MENU {
                            crate::theme::sel_value(ui, &mut e.p.dynamics, d, d.label());
                        }
                    });
                });
                row(ui, &lab(tx("Durata gate", "Gate Time"), differs(&|x| x.p.gate.label())), true, |ui| {
                    let rr = value_text(ui, &e.p.gate.label());
                    egui::Popup::menu(&rr).show(|ui| {
                        for g in Gate::MENU {
                            crate::theme::sel_value(ui, &mut e.p.gate, g, g.label());
                        }
                    });
                });
                row(ui, tx("Lunghezza clip", "Clip Length"), true, |ui| check(ui, &mut e.p.clip_length));
                row(ui, tx("Partitura", "Score"), true, |ui| {
                    let rr = value_text(ui, if e.p.score_hide { tx("Nascondi", "Hide") } else { tx("Mostra", "Show") });
                    egui::Popup::menu(&rr).show(|ui| {
                        if crate::theme::sel_label(ui, !e.p.score_hide, tx("Mostra", "Show")).clicked() {
                            e.p.score_hide = false;
                        }
                        if crate::theme::sel_label(ui, e.p.score_hide, tx("Nascondi", "Hide")).clicked() {
                            e.p.score_hide = true;
                        }
                    });
                });
            }
        }
    }
    if group(ui, "reg_q", tx("Quantizza", "Quantize"), true, false, false) {
        let grooves: Vec<(u64, String)> = app.project.grooves.iter().map(|g| (g.source, g.name.clone())).collect();
        let (ql, _) = row(ui, &lab(tx("Quantizza", "Quantize"), differs(&|x| format!("{}{:?}", quant_label(x), x.p.groove))), false, |ui| {
            let rr = value_text(ui, &quant_label_p(&app.project, &e));
            egui::Popup::menu(&rr).show(|ui| {
                for (gi, g) in quant_values().into_iter().enumerate() {
                    if gi > 0 {
                        ui.separator();
                    }
                    for v in g {
                        let cur = e.p.groove.is_none() && v.label == quant_label(&e);
                        let beats = e.audio.as_ref().is_some_and(|c| c.smart_tempo == engine::SmartTempo::AlignBarsBeats);
                        if ui.add_enabled(!(beats && v.grid >= PPQ), crate::theme::selb(ui, cur, v.label)).clicked() {
                            e.quantize = v.grid;
                            e.p.quantize2 = v.grid2;
                            e.p.groove = None;
                            e.p.q_swing = if v.label.contains("Swing") { Some(v.swing) } else { e.p.q_swing.filter(|_| v.grid > 0) };
                        }
                    }
                }
                if !grooves.is_empty() {
                    ui.separator();
                    for (src, name) in &grooves {
                        if crate::theme::sel_label(ui, e.p.groove == Some(*src), name).clicked() {
                            e.p.groove = Some(*src);
                            e.quantize = 0;
                            e.p.quantize2 = 0;
                        }
                    }
                }
                ui.separator();
                if crate::theme::sel_label(ui, false, tx("Crea template groove", "Make Groove Template")).clicked() {
                    make_groove = true;
                }
                if let Some(g) = e.p.groove {
                    if crate::theme::sel_label(ui, false, tx("Rimuovi template groove dall'elenco", "Remove Groove Template from List")).clicked() {
                        remove_groove = Some(g);
                    }
                }
            });
        });
        // Clic sull'etichetta: tipo di quantizzazione (Classica o Smart, solo MIDI).
        if !is_audio {
            egui::Popup::menu(&ql).show(|ui| {
                if crate::theme::sel_label(ui, !e.p.smart_quantize, tx("Quantizzazione classica", "Classic Quantize")).clicked() {
                    e.p.smart_quantize = false;
                }
                if crate::theme::sel_label(ui, e.p.smart_quantize, tx("Quantizzazione Smart", "Smart Quantize")).clicked() {
                    e.p.smart_quantize = true;
                }
            });
        }
        row(ui, &lab(tx("Swing Q", "Q-Swing"), differs(&|x| x.p.swing().to_string())), false, |ui| {
            let mut sw = e.p.swing();
            if ui.add_enabled(e.quantize > 0, egui::DragValue::new(&mut sw).range(0..=100).suffix(" %")).changed() {
                e.p.q_swing = (sw != 50).then_some(sw);
            }
        });
        if group(ui, "reg_q_altro", tx("Altro", "More"), !is_audio, true, false) {
            row(ui, tx("Potenza Q", "Q-Strength"), true, |ui| {
                let mut st = e.p.strength();
                if ui.add_enabled(e.quantize > 0, egui::DragValue::new(&mut st).range(0..=100).suffix(" %")).changed() {
                    e.p.q_strength = (st != 100).then_some(st);
                }
            });
            row(ui, tx("Intervallo Q", "Q-Range"), true, |ui| ui.add_enabled(e.quantize > 0, egui::DragValue::new(&mut e.p.q_range).range(-(PPQ as i32)..=PPQ as i32)));
            if !is_audio {
                row(ui, tx("Flam Q", "Q-Flam"), true, |ui| ui.add(egui::DragValue::new(&mut e.p.q_flam).range(-(PPQ as i32)..=PPQ as i32)));
                row(ui, tx("Velocity Q", "Q-Velocity"), true, |ui| ui.add_enabled(e.quantize > 0, egui::DragValue::new(&mut e.p.q_velocity).range(-99..=99).suffix(" %")));
                row(ui, tx("Lunghezza Q", "Q-Length"), true, |ui| ui.add_enabled(e.quantize > 0, egui::DragValue::new(&mut e.p.q_length).range(-99..=99).suffix(" %")));
            }
        }
    }
    if let Some(clip) = e.audio.as_mut() {
        if group(ui, "reg_fade", tx("Dissolvenze", "Fades"), false, false, false) {
            let (fl, _) = row(ui, if clip.fade_in_speed { tx("Velocizza", "Speed Up") } else { tx("Dissolvenza in entrata", "Fade In") }, false, |ui| ui.add(egui::DragValue::new(&mut clip.fade_in_ms).range(0.0..=60000.0).speed(2.0).max_decimals(0).suffix(" ms")));
            egui::Popup::menu(&fl).show(|ui| {
                if crate::theme::sel_label(ui, !clip.fade_in_speed, tx("Dissolvenza in entrata", "Fade In")).clicked() {
                    clip.fade_in_speed = false;
                }
                if crate::theme::sel_label(ui, clip.fade_in_speed, tx("Velocizza", "Speed Up")).clicked() {
                    clip.fade_in_speed = true;
                }
            });
            row(ui, tx("Curva", "Curve"), false, |ui| curve_field(ui, &mut clip.fade_in_curve));
            let (fl, _) = row(ui, if clip.fade_out_speed { tx("Rallenta", "Slow Down") } else { tx("Dissolvenza in uscita", "Fade Out") }, false, |ui| ui.add(egui::DragValue::new(&mut clip.fade_out_ms).range(0.0..=60000.0).speed(2.0).max_decimals(0).suffix(" ms")));
            egui::Popup::menu(&fl).show(|ui| {
                if crate::theme::sel_label(ui, !clip.fade_out_speed, tx("Dissolvenza in uscita", "Fade Out")).clicked() {
                    clip.fade_out_speed = false;
                }
                if crate::theme::sel_label(ui, clip.fade_out_speed, tx("Rallenta", "Slow Down")).clicked() {
                    clip.fade_out_speed = true;
                }
            });
            row(ui, tx("Curva", "Curve"), false, |ui| curve_field(ui, &mut clip.fade_out_curve));
            row(ui, tx("Tipo", "Type"), false, |ui| {
                let rr = value_text(ui, clip.fade_out_type.label());
                egui::Popup::menu(&rr).show(|ui| {
                    for t in FadeType::ALL {
                        crate::theme::sel_value(ui, &mut clip.fade_out_type, t, t.long_label());
                    }
                });
            });
            let flexed = clip.follow_tempo.is_some() || !clip.flex_markers.is_empty();
            row(ui, tx("Al contrario", "Reverse"), false, |ui| {
                ui.add_enabled_ui(!flexed, |ui| check(ui, &mut clip.reverse));
            });
        }
    }
    // Dettagli (nuovi nella 13): Posizione e Durata della regione, Blocca posizione temporale.
    if group(ui, "reg_det", tx("Dettagli", "Details"), true, false, false) {
        row(ui, tx("Posizione", "Position"), false, |ui| {
            let mut t = r.start as f64;
            let p = &app.project;
            if ui.add(egui::DragValue::new(&mut t).speed(PPQ as f64 / 16.0).range(0.0..=f64::MAX).custom_formatter(|t, _| p.format_position(t.max(0.0) as u64).split_whitespace().collect::<Vec<_>>().join("    ")).custom_parser(|s| crate::windows::parse_position(p, s).map(|t| t as f64))).changed() {
                new_start = Some(t.max(0.0) as u64);
            }
        });
        row(ui, tx("Durata", "Length"), false, |ui| {
            let mut l = r.length as f64;
            let p = &app.project;
            let st = r.start;
            if ui.add(egui::DragValue::new(&mut l).speed(PPQ as f64 / 16.0).range(1.0..=f64::MAX).custom_formatter(|l, _| p.format_length(st, l.max(1.0) as u64).split_whitespace().collect::<Vec<_>>().join("    ")).custom_parser(|s| p.parse_length(st, s).map(|t| t as f64))).changed() {
                new_len = Some((l.max(1.0)) as u64);
            }
        });
        row(ui, tx("Blocca posizione temporale", "Lock Time Position"), false, |ui| check(ui, &mut lock));
    }
    });
    if let Some(clip) = &r.audio {
        if let Some(f) = app.project.audio_file(clip.file).cloned() {
            if let Some(err) = app.pool.errors.get(&f.id) {
                ui.label(RichText::new(engine::tf!("File mancante: {err}", "Missing file: {err}")).size(10.5).color(theme::METER_RED));
                if ui.small_button(tx("Individua file…", "Locate File…")).clicked() {
                    locate = Some(f.id);
                }
            }
        }
    }
    // Posizione/Durata: spostano o allungano le regioni selezionate (di quanto cambia la prima).
    if let Some(s0) = new_start {
        let d = s0 as i64 - r.start as i64;
        for &id in &ids {
            if let Some(g) = app.region_mut(id) {
                g.start = (g.start as i64 + d).max(0) as u64;
            }
        }
        return;
    }
    if let Some(l) = new_len {
        for &id in &ids {
            if let Some(g) = app.region_mut(id) {
                g.length = l;
            }
        }
        app.project.refresh_audio_lengths();
        return;
    }
    if lock != r.smpte_locked {
        for &id in &ids {
            if let Some(g) = app.region_mut(id) {
                g.smpte_locked = lock;
            }
        }
        return;
    }
    let _ = (&mut more, more_id);

    if let Some(i) = take_choice {
        if let Some(g) = app.region_mut(r.id) {
            g.select_take(i);
        }
        return;
    }
    if let Some(fid) = locate {
        if let Some(p) = crate::ctlsurf::file_dialog().add_filter(tx("File audio", "Audio Files"), crate::audiopool::EXTENSIONS).pick_file() {
            if let Some(f) = app.project.audio_files.iter_mut().find(|f| f.id == fid) {
                f.path = p.to_string_lossy().into_owned();
            }
            app.pool.retry_missing();
        }
    }
    if make_groove {
        app.make_groove(&ids);
    }
    if let Some(g) = remove_groove {
        // Il template sparisce dal menu; la regione torna su "Non attivo".
        app.project.grooves.retain(|x| x.source != g);
        e.p.groove = None;
        e.quantize = 0;
    }
    if e == r {
        return;
    }
    let requant = is_audio && (e.quantize != r.quantize || e.p.groove != r.p.groove || e.p.quantize2 != r.p.quantize2 || e.p.q_swing != r.p.q_swing || e.p.q_strength != r.p.q_strength || e.p.q_range != r.p.q_range);
    apply_edit(app, &r, &e, &ids, absolute);
    if requant {
        // Quantizzazione audio: se il Flex è spento sulla traccia si accende (come in Logic).
        let tracks: Vec<u64> = ids.iter().filter_map(|i| app.track_of_region(*i)).collect();
        for t in tracks {
            if let Some(engine::Instrument::Audio(ap)) = app.project.track_mut(t).map(|t| &mut t.instrument) {
                ap.flex = true;
            }
        }
        crate::flexview::requantize_audio(app, &ids);
    }
}

/// Campo Trasponi: trascinamento in semitoni e menu delle ottave.
fn transpose_field(ui: &mut Ui, semis: &mut i32) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        changed |= ui.add(egui::DragValue::new(semis).range(-96..=96)).changed();
        crate::theme::menu_btn(ui, "↕", |ui| {
            for o in (-4..=4).rev() {
                let v = o * 12;
                if crate::theme::sel_label(ui, *semis == v, if o == 0 { "0".to_string() } else { engine::tf!("{:+} ottave", "{:+} octaves", o) }).clicked() {
                    *semis = v;
                    changed = true;
                    ui.close();
                }
            }
        });
    });
    changed
}

fn curve_field(ui: &mut Ui, c: &mut f32) {
    let mut v = (*c * 100.0).round() as i32;
    if ui.add(egui::DragValue::new(&mut v).range(-100..=100)).changed() {
        *c = v as f32 / 100.0;
    }
}

/// Applica le modifiche alle regioni selezionate: valori numerici in modo relativo (salvo
/// Alt+Maiusc), gli altri in modo assoluto; il nome solo alla regione principale.
fn apply_edit(app: &mut SonoraApp, r: &Region, e: &Region, ids: &[u64], absolute: bool) {
    let d_tr = e.transpose as i32 - r.transpose as i32;
    let d_vel = e.velocity_offset as i32 - r.velocity_offset as i32;
    let d_delay = e.p.delay_ticks - r.p.delay_ticks;
    let d_delay_ms = e.p.delay_ms - r.p.delay_ms;
    for &id in ids {
        let primary = id == r.id;
        let Some(g) = app.region_mut(id) else { continue };
        if primary {
            g.name = e.name.clone();
        }
        macro_rules! abs {
            ($($f:tt)+) => {
                if e.$($f)+ != r.$($f)+ {
                    g.$($f)+ = e.$($f)+.clone();
                }
            };
        }
        abs!(muted);
        abs!(looped);
        abs!(quantize);
        abs!(p.quantize2);
        abs!(p.groove);
        abs!(p.q_swing);
        abs!(p.smart_quantize);
        abs!(p.delay_in_ms);
        abs!(p.dynamics);
        abs!(p.gate);
        abs!(p.clip_length);
        abs!(p.score_hide);
        abs!(p.follow_global_chords);
        abs!(p.q_velocity);
        abs!(p.q_length);
        abs!(p.q_flam);
        abs!(p.q_range);
        abs!(p.q_strength);
        if absolute || primary {
            abs!(transpose);
            abs!(velocity_offset);
            abs!(p.delay_ticks);
            abs!(p.delay_ms);
        } else {
            g.transpose = (g.transpose as i32 + d_tr).clamp(-96, 96) as i8;
            g.velocity_offset = (g.velocity_offset as i32 + d_vel).clamp(-99, 99) as i8;
            g.p.delay_ticks += d_delay;
            g.p.delay_ms += d_delay_ms;
        }
        if let (Some(ec), Some(oc)) = (&e.audio, &r.audio) {
            // Nelle cartelle take i parametri del clip valgono per tutte le take.
            for c in g.clips_mut() {
                macro_rules! cabs {
                    ($f:ident) => {
                        if ec.$f != oc.$f {
                            c.$f = ec.$f.clone();
                        }
                    };
                }
                if ec.gain_db != oc.gain_db {
                    c.gain_db = if absolute || primary { ec.gain_db } else { c.gain_db + ec.gain_db - oc.gain_db };
                }
                if ec.pitch_cents != oc.pitch_cents {
                    c.pitch_cents = if absolute || primary { ec.pitch_cents } else { c.pitch_cents + ec.pitch_cents - oc.pitch_cents };
                }
                if ec.stretch != oc.stretch {
                    c.set_stretch(ec.stretch);
                }
                cabs!(follow_tempo);
                cabs!(smart_tempo);
                cabs!(pitch_source);
                cabs!(flex_mode);
                cabs!(fade_in_ms);
                cabs!(fade_out_ms);
                cabs!(fade_in_curve);
                cabs!(fade_out_curve);
                cabs!(fade_in_speed);
                cabs!(fade_out_speed);
                cabs!(fade_out_type);
                cabs!(reverse);
            }
        }
    }
}
