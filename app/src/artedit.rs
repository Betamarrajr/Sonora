//! Articulation Set Editor (User Guide 171–175): articolazioni, interruttori e uscite.
//! I set si salvano in %APPDATA%\Sonora\Articulation Settings e si scelgono nel Track inspector.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, RichText};
use engine::artic::{ArtMsgKind, ArtOutput, ArtOutputMsg, ArtSwitch, Articulation, ArticulationSet, SwitchMode};
use engine::lang::tx;
use std::path::PathBuf;

pub fn sets_dir() -> PathBuf {
    let base = std::env::var("APPDATA").or_else(|_| std::env::var("HOME").map(|h| format!("{h}/.config"))).unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Sonora").join("Articulation Settings")
}

/// Set salvati: (nome, file).
pub fn saved_sets() -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = std::fs::read_dir(sets_dir())
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).map(|p| (p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), p)).collect())
        .unwrap_or_default();
    v.sort();
    v
}

pub fn load_set(p: &std::path::Path) -> Option<ArticulationSet> {
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok())
}

pub fn save_set(set: &ArticulationSet) -> Result<(), String> {
    std::fs::create_dir_all(sets_dir()).map_err(|e| e.to_string())?;
    let name = crate::bounce::safe(&set.name);
    std::fs::write(sets_dir().join(format!("{name}.json")), serde_json::to_string_pretty(set).unwrap_or_default()).map_err(|e| e.to_string())
}

fn note_name(p: i32) -> String {
    crate::prefs::note_name(p)
}

/// Menu Articulation Set del Track inspector.
pub fn inspector_menu(app: &mut SonoraApp, ui: &mut egui::Ui, track: u64) {
    let cur = app.project.track(track).and_then(|t| t.articulation.as_ref().map(|a| a.name.clone()));
    egui::ComboBox::from_id_salt(("art_set", track)).selected_text(cur.clone().unwrap_or_else(|| tx("Nessuno", "None").into())).show_ui(ui, |ui| {
        if crate::theme::sel_label(ui, cur.is_none(), tx("Nessuno", "None")).clicked() {
            if let Some(t) = app.project.track_mut(track) {
                t.articulation = None;
            }
        }
        for (name, path) in saved_sets() {
            if crate::theme::sel_label(ui, cur.as_deref() == Some(name.as_str()), &name).clicked() {
                if let (Some(set), Some(t)) = (load_set(&path), app.project.track_mut(track)) {
                    t.articulation = Some(set);
                }
            }
        }
        ui.separator();
        if crate::theme::btn(ui, tx("Modifica…", "Edit…")).clicked() {
            if let Some(t) = app.project.track_mut(track) {
                if t.articulation.is_none() {
                    t.articulation = Some(ArticulationSet::default());
                }
            }
            app.art_editor = Some(track);
        }
    });
}

/// Finestra Articulation Set Editor per la traccia `app.art_editor`.
pub fn window(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(tid) = app.art_editor else { return };
    let Some(mut set) = app.project.track(tid).map(|t| t.articulation.clone().unwrap_or_default()) else {
        app.art_editor = None;
        return;
    };
    let original = set.clone();
    let mut open = true;
    let mut revert = false;
    let title = engine::tf!("Articulation Set: {}", "Articulation Set: {}", set.name);
    egui::Window::new(title).id(egui::Id::unique("art_editor")).open(&mut open).default_size([640.0, 420.0]).show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(tx("Nome", "Name"));
            ui.text_edit_singleline(&mut set.name);
            if crate::theme::btn(ui, tx("Salva set…", "Save Set…")).clicked() {
                app.status = match save_set(&set) {
                    Ok(()) => tx("Articulation Set salvato", "Articulation Set saved").into(),
                    Err(e) => e,
                };
            }
            if crate::theme::btn(ui, tx("Ripristina", "Revert")).clicked() {
                revert = true;
            }
        });
        ui.horizontal(|ui| {
            for (k, l) in [(0u8, tx("Articolazioni", "Articulations")), (1, tx("Interruttori", "Switches")), (2, tx("Uscita", "Output"))] {
                if crate::theme::sel_label(ui, app.art_tab == k, RichText::new(l).strong()).clicked() {
                    app.art_tab = k;
                }
            }
        });
        ui.separator();
        match app.art_tab {
            0 => articulations(ui, &mut set),
            1 => switches(ui, &mut set),
            _ => outputs(ui, &mut set),
        }
    });
    if revert {
        // Ripristina l'ultima versione salvata del set (se esiste), altrimenti quella del progetto.
        let saved = saved_sets().into_iter().find(|(n, _)| *n == crate::bounce::safe(&set.name)).and_then(|(_, p)| load_set(&p));
        set = saved.unwrap_or(original.clone());
    }
    if set != original {
        if let Some(t) = app.project.track_mut(tid) {
            t.articulation = Some(set);
        }
    }
    if !open {
        app.art_editor = None;
    }
}

fn articulations(ui: &mut egui::Ui, set: &mut ArticulationSet) {
    let mut remove = None;
    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
        egui::Grid::new("art_arts").striped(true).num_columns(5).show(ui, |ui| {
            for h in [tx("Nome", "Name"), tx("ID", "Articulation ID"), tx("Canale", "Channel"), tx("Simbolo", "Symbol"), ""] {
                ui.label(RichText::new(h).color(theme::TEXT_DIM).size(11.0));
            }
            ui.end_row();
            for (k, a) in set.articulations.iter_mut().enumerate() {
                ui.text_edit_singleline(&mut a.name);
                ui.add(egui::DragValue::new(&mut a.id).range(1..=254));
                egui::ComboBox::from_id_salt(("art_ch", k)).width(50.0).selected_text(if a.channel == 0 { "-".to_string() } else { a.channel.to_string() }).show_ui(ui, |ui| {
                    crate::theme::sel_value(ui, &mut a.channel, 0, "-");
                    for c in 1..=16u8 {
                        crate::theme::sel_value(ui, &mut a.channel, c, c.to_string());
                    }
                });
                const SYMBOLS: [&str; 8] = ["-", "staccato", "tenuto", "accent", "marcato", "staccatissimo", "fermata", "trill"];
                egui::ComboBox::from_id_salt(("art_sym", k)).width(90.0).selected_text(SYMBOLS[(a.symbol as usize).min(7)]).show_ui(ui, |ui| {
                    for (i, s) in SYMBOLS.iter().enumerate() {
                        crate::theme::sel_value(ui, &mut a.symbol, i as u8, *s);
                    }
                });
                if ui.small_button("−").clicked() {
                    remove = Some(k);
                }
                ui.end_row();
            }
        });
    });
    if let Some(k) = remove {
        let id = set.articulations.remove(k).id;
        set.switches.retain(|s| s.art != id);
        set.outputs.retain(|o| o.art != id);
    }
    if crate::theme::btn(ui, "+").on_hover_text(tx("Nuova articolazione", "New articulation")).clicked() {
        let id = set.next_id();
        set.articulations.push(Articulation { id, name: engine::tf!("Articolazione {id}", "Articulation {id}"), channel: 0, symbol: 0 });
    }
}

fn art_combo(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, set_arts: &[Articulation], art: &mut u8) {
    let label = set_arts.iter().find(|a| a.id == *art).map(|a| a.name.clone()).unwrap_or_else(|| "-".into());
    egui::ComboBox::from_id_salt(id).width(110.0).selected_text(label).show_ui(ui, |ui| {
        for a in set_arts {
            crate::theme::sel_value(ui, art, a.id, &a.name);
        }
    });
}

fn kind_combo(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, kinds: &[ArtMsgKind], k: &mut ArtMsgKind) {
    egui::ComboBox::from_id_salt(id).width(110.0).selected_text(k.label()).show_ui(ui, |ui| {
        for x in kinds {
            crate::theme::sel_value(ui, k, *x, x.label());
        }
    });
}

fn selector(ui: &mut egui::Ui, kind: ArtMsgKind, v: &mut u8) {
    if !kind.has_selector() {
        ui.label("-");
        return;
    }
    let mut x = *v as i32;
    let note = matches!(kind, ArtMsgKind::NoteOn | ArtMsgKind::NoteOff | ArtMsgKind::PolyAftertouch);
    let r = if note { ui.add(egui::DragValue::new(&mut x).range(0..=127).custom_formatter(|v, _| note_name(v as i32))) } else { ui.add(egui::DragValue::new(&mut x).range(0..=127)) };
    if r.changed() {
        *v = x as u8;
    }
}

fn switches(ui: &mut egui::Ui, set: &mut ArticulationSet) {
    ui.horizontal(|ui| {
        crate::theme::check_box(ui, &mut set.switch_remote, tx("MIDI Remote", "MIDI Remote"));
        ui.label(tx("Canale", "MIDI Channel"));
        egui::ComboBox::from_id_salt("sw_ch").width(50.0).selected_text(if set.switch_channel == 0 { tx("Tutti", "All").to_string() } else { set.switch_channel.to_string() }).show_ui(ui, |ui| {
            crate::theme::sel_value(ui, &mut set.switch_channel, 0, tx("Tutti", "All"));
            for c in 1..=16u8 {
                crate::theme::sel_value(ui, &mut set.switch_channel, c, c.to_string());
            }
        });
        ui.label(tx("Ottava", "Octave Offset"));
        ui.add(egui::DragValue::new(&mut set.octave_offset).range(-10..=10));
    });
    let arts = set.articulations.clone();
    let mut remove = None;
    egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
        egui::Grid::new("art_sw").striped(true).num_columns(7).show(ui, |ui| {
            for h in [tx("Tipo", "Type"), tx("Selettore", "Selector"), tx("Da", "Value Start"), tx("A", "Value End"), tx("Modo", "Mode"), tx("Articolazione", "Articulation"), ""] {
                ui.label(RichText::new(h).color(theme::TEXT_DIM).size(11.0));
            }
            ui.end_row();
            for (k, s) in set.switches.iter_mut().enumerate() {
                kind_combo(ui, ("sw_kind", k), &ArtMsgKind::SWITCH, &mut s.kind);
                selector(ui, s.kind, &mut s.selector);
                ui.add(egui::DragValue::new(&mut s.lo).range(0..=127));
                ui.add(egui::DragValue::new(&mut s.hi).range(0..=127));
                egui::ComboBox::from_id_salt(("sw_mode", k)).width(150.0).selected_text(s.mode.label()).show_ui(ui, |ui| {
                    for m in SwitchMode::ALL {
                        crate::theme::sel_value(ui, &mut s.mode, m, m.label());
                    }
                });
                art_combo(ui, ("sw_art", k), &arts, &mut s.art);
                if ui.small_button("−").clicked() {
                    remove = Some(k);
                }
                ui.end_row();
            }
        });
    });
    if let Some(k) = remove {
        set.switches.remove(k);
    }
    if ui.add_enabled(!arts.is_empty(), crate::theme::btnw(ui, "+")).on_hover_text(tx("Nuovo interruttore", "New switch")).clicked() {
        // Keyswitch successivo a partire da Do0 (24), come proposta.
        let next = set.switches.iter().filter(|s| s.kind == ArtMsgKind::NoteOn).map(|s| s.selector + 1).max().unwrap_or(24);
        let art = arts.get(set.switches.len().min(arts.len() - 1)).map(|a| a.id).unwrap_or(1);
        set.switches.push(ArtSwitch { art, kind: ArtMsgKind::NoteOn, selector: next.min(127), lo: 1, hi: 127, mode: SwitchMode::Permanent });
    }
}

fn outputs(ui: &mut egui::Ui, set: &mut ArticulationSet) {
    ui.label(
        RichText::new(tx(
            "Messaggi mandati allo strumento prima delle note di ogni articolazione (keyswitch della libreria).",
            "Messages sent to the instrument before the notes of each articulation (the library's keyswitches).",
        ))
        .color(theme::TEXT_DIM),
    );
    let arts = set.articulations.clone();
    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
        egui::Grid::new("art_out").striped(true).num_columns(7).show(ui, |ui| {
            for h in [tx("Articolazione", "Name"), tx("Tipo", "Type"), tx("Canale", "Channel"), tx("Selettore", "Selector"), tx("Valore", "Value"), tx("Più uscite", "Activate Multiple Outputs"), ""] {
                ui.label(RichText::new(h).color(theme::TEXT_DIM).size(11.0));
            }
            ui.end_row();
            for a in &arts {
                if !set.outputs.iter().any(|o| o.art == a.id) {
                    set.outputs.push(ArtOutput { art: a.id, msgs: Vec::new() });
                }
                let o = set.outputs.iter_mut().find(|o| o.art == a.id).unwrap();
                let mut multi = o.msgs.len() > 1;
                let rows = o.msgs.len().max(1);
                for i in 0..rows {
                    ui.label(if i == 0 { a.name.clone() } else { String::new() });
                    if o.msgs.len() <= i {
                        // Riga vuota: nessuna uscita (l'articolazione usa il suo ID).
                        if ui.small_button(tx("+ Uscita", "+ Output")).clicked() {
                            o.msgs.push(ArtOutputMsg { kind: ArtMsgKind::NoteOn, channel: 0, selector: 24, value: 100 });
                        }
                        ui.label("");
                        ui.label("");
                        ui.label("");
                        ui.label("");
                        ui.label("");
                        ui.end_row();
                        continue;
                    }
                    let m = &mut o.msgs[i];
                    kind_combo(ui, ("out_kind", a.id, i), &ArtMsgKind::OUTPUT, &mut m.kind);
                    egui::ComboBox::from_id_salt(("out_ch", a.id, i)).width(50.0).selected_text(if m.channel == 0 { "-".to_string() } else { m.channel.to_string() }).show_ui(ui, |ui| {
                        crate::theme::sel_value(ui, &mut m.channel, 0, "-");
                        for c in 1..=16u8 {
                            crate::theme::sel_value(ui, &mut m.channel, c, c.to_string());
                        }
                    });
                    selector(ui, m.kind, &mut m.selector);
                    ui.add(egui::DragValue::new(&mut m.value).range(0..=127));
                    if i == 0 {
                        if crate::theme::check_box(ui, &mut multi, "").changed() {
                            if multi && o.msgs.len() < 2 {
                                o.msgs.push(ArtOutputMsg { kind: ArtMsgKind::Controller, channel: 0, selector: 32, value: 0 });
                            } else if !multi {
                                o.msgs.truncate(1);
                            }
                        }
                    } else {
                        ui.label("");
                    }
                    let mut del = false;
                    ui.horizontal(|ui| {
                        if multi && i == o.msgs.len() - 1 && o.msgs.len() < 3 && ui.small_button("+").clicked() {
                            o.msgs.push(ArtOutputMsg { kind: ArtMsgKind::Controller, channel: 0, selector: 32, value: 0 });
                        }
                        if ui.small_button("−").clicked() {
                            del = true;
                        }
                    });
                    ui.end_row();
                    if del {
                        o.msgs.remove(i);
                        break;
                    }
                }
            }
        });
    });
    set.outputs.retain(|o| arts.iter().any(|a| a.id == o.art));
}
