//! Finestre del mix: impostazioni dei gruppi ed effetti MIDI.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, RichText};
use engine::lang::tx;
use engine::{
    ArpCycle, ArpMode, ArpOctaveMode, ArpRate, ArpSnap, ArpeggiatorParams, ChordTriggerParams, CrescMode, CtMode,
    EnvTrigger, LatchMode, MidiFx, ModEvent, ModOut, ModTrigger, ModWave, ModifierParams, ModulatorParams,
    NoteRepeaterParams, RandEvent, RandomizerParams, ScripterParams, TransposerParams, VelocityProcessorParams, VpMode,
    ARP_SCALE_NAMES, SCALE_NAMES, SCALE_USER,
};

/// Impostazioni del gruppo (come la finestra Group Settings di Logic).
/// Finestra «Gruppi» (Logic: s4_029–030): Attivi gruppi, menu delle azioni, tabella
/// Num./Attivo/Nome/H e le impostazioni del gruppo selezionato.
pub fn group_settings(app: &mut SonoraApp, ctx: &egui::Context) {
    if app.group_settings.is_none() && !app.groups_win {
        return;
    }
    if app.group_settings.is_some_and(|g| !app.project.groups.iter().any(|x| x.id == g)) {
        app.group_settings = app.project.groups.first().map(|g| g.id);
    }
    let mut open = true;
    let title = format!("{} - {}", app.project.name, tx("Gruppi", "Groups"));
    egui::Window::new(title).id(egui::Id::unique("groups_window")).open(&mut open).collapsible(false).resizable(true).default_width(330.0).show(ctx, |ui| {
        ui.horizontal(|ui| {
            let mut ga = app.project.settings.groups_active;
            if crate::theme::check_box(ui, &mut ga, tx("Attivi gruppi", "Groups Active")).changed() {
                app.project.settings.groups_active = ga;
            }
            crate::theme::menu_btn(ui, "⊖", |ui| groups_action_menu(app, ui));
        });
        ui.separator();
        // Tabella dei gruppi.
        egui::Grid::new("groups_tbl").num_columns(4).striped(true).spacing([10.0, 3.0]).show(ui, |ui| {
            for h in [tx("Num.", "Num."), tx("Attivo", "On"), tx("Nome", "Name"), "H"] {
                ui.label(RichText::new(h).size(10.5).color(theme::TEXT_DIM));
            }
            ui.end_row();
            let sel = app.group_settings;
            for g in app.project.groups.iter_mut() {
                if crate::theme::sel_label(ui, sel == Some(g.id), format!("{}", g.id as u32 + 1)).clicked() {
                    app.group_settings = Some(g.id);
                }
                crate::theme::check_box(ui, &mut g.enabled, "");
                if ui.add(egui::TextEdit::singleline(&mut g.name).desired_width(150.0)).gained_focus() {
                    app.group_settings = Some(g.id);
                }
                crate::theme::check_box(ui, &mut g.hide, "").on_hover_text(tx("Nascondi", "Hide"));
                ui.end_row();
            }
        });
        let Some(gid) = app.group_settings else {
            ui.label(RichText::new(tx("Nessun gruppo selezionato", "No group selected")).color(theme::TEXT_DIM));
            return;
        };
        ui.separator();
        ui.label(RichText::new(tx("Impostazioni", "Settings")).strong());
        let Some(g) = app.project.groups.iter_mut().find(|g| g.id == gid) else { return };
        egui::Grid::new("grp_props").num_columns(2).show(ui, |ui| {
            crate::theme::check_box(ui, &mut g.select, tx("Modifica (selezione)", "Editing (Selection)"));
            crate::theme::check_box(ui, &mut g.quantize_lock, tx("Stessa quantizzazione (automatica)", "Quantize Lock (automatic)"));
            ui.end_row();
            crate::theme::check_box(ui, &mut g.alternatives, tx("Tracce alternative", "Track Alternatives"));
            crate::theme::check_box(ui, &mut g.automation, tx("Modalità di automazione", "Automation Mode"));
            ui.end_row();
            crate::theme::check_box(ui, &mut g.volume, tx("Volume", "Volume"));
            crate::theme::check_box(ui, &mut g.pan, tx("Panning", "Pan"));
            ui.end_row();
            crate::theme::check_box(ui, &mut g.mute, tx("Muto", "Mute"));
            crate::theme::check_box(ui, &mut g.solo, tx("Assolo", "Solo"));
            ui.end_row();
            crate::theme::check_box(ui, &mut g.input, tx("Ingresso", "Input"));
            crate::theme::check_box(ui, &mut g.record, tx("Registra", "Record"));
            ui.end_row();
            crate::theme::check_box(ui, &mut g.sends, tx("Mandate 1–8", "Sends 1–8"));
            crate::theme::check_box(ui, &mut g.color, tx("Colore", "Color"));
            ui.end_row();
            crate::theme::check_box(ui, &mut g.zoom, tx("Zoom traccia", "Track Zoom"));
            crate::theme::check_box(ui, &mut g.hide, tx("Nascondi", "Hide"));
            ui.end_row();
        });
    });
    if !open {
        app.group_settings = None;
        app.groups_win = false;
    }
}

/// Tracce selezionate (o la traccia in evidenza).
fn selected_ids(app: &SonoraApp) -> Vec<u64> {
    if app.track_sel.is_empty() { app.selected_track.into_iter().collect() } else { app.track_sel.clone() }
}

/// Menu ⊖ della finestra Gruppi.
fn groups_action_menu(app: &mut SonoraApp, ui: &mut egui::Ui) {
    let sel = app.group_settings;
    if crate::theme::btn(ui, tx("Nuovo", "New")).clicked() {
        app.group_settings = Some(app.new_group());
        ui.close();
    }
    if ui.add_enabled(sel.is_some(), crate::theme::btnw(ui, tx("Elimina", "Delete"))).clicked() {
        if let Some(gid) = sel {
            app.project.groups.retain(|g| g.id != gid);
            app.project.tracks.iter_mut().filter(|t| t.group == Some(gid)).for_each(|t| t.group = None);
            app.group_settings = app.project.groups.first().map(|g| g.id);
        }
        ui.close();
    }
    let used: Vec<u8> = app.project.tracks.iter().filter_map(|t| t.group).collect();
    let unused = app.project.groups.iter().any(|g| !used.contains(&g.id));
    if ui.add_enabled(unused, crate::theme::btnw(ui, tx("Elimina non usate", "Delete Unused"))).clicked() {
        app.project.groups.retain(|g| used.contains(&g.id));
        ui.close();
    }
    ui.separator();
    if ui.add_enabled(sel.is_some(), crate::theme::btnw(ui, tx("Seleziona membri", "Select Members"))).clicked() {
        app.track_sel = app.project.tracks.iter().filter(|t| t.group == sel && sel.is_some()).map(|t| t.id).collect();
        app.selected_track = app.track_sel.first().copied();
        ui.close();
    }
    if ui.add_enabled(sel.is_some(), crate::theme::btnw(ui, tx("Aggiungi channel strip selezionate", "Add Selected Channel Strips"))).clicked() {
        for id in selected_ids(app) {
            if let Some(t) = app.project.track_mut(id) {
                t.group = sel;
            }
        }
        ui.close();
    }
    if ui.add_enabled(sel.is_some(), crate::theme::btnw(ui, tx("Rimuovi channel strip selezionate", "Remove Selected Channel Strips"))).clicked() {
        for id in selected_ids(app) {
            if let Some(t) = app.project.track_mut(id).filter(|t| t.group == sel) {
                t.group = None;
            }
        }
        ui.close();
    }
    ui.separator();
    let cur = sel.and_then(|g| app.project.groups.iter().find(|x| x.id == g).cloned());
    if ui.add_enabled(cur.is_some(), crate::theme::btnw(ui, tx("Copia impostazioni", "Copy Settings"))).clicked() {
        app.group_clip = cur.clone();
        ui.close();
    }
    if ui.add_enabled(cur.is_some() && app.group_clip.is_some(), crate::theme::btnw(ui, tx("Incolla impostazioni", "Paste Settings"))).clicked() {
        if let (Some(c), Some(gid)) = (app.group_clip.clone(), sel) {
            if let Some(g) = app.project.groups.iter_mut().find(|g| g.id == gid) {
                *g = engine::Group { id: g.id, name: g.name.clone(), enabled: g.enabled, ..c };
            }
        }
        ui.close();
    }
    if ui.add_enabled(cur.is_some(), crate::theme::btnw(ui, tx("Rendi impostazioni di default", "Make Default Settings"))).clicked() {
        app.prefs.group_default = cur;
        crate::prefs::save(&app.prefs);
        ui.close();
    }
}

/// Selettore di una divisione ritmica (quarti, ottavi, sedicesimi...).
fn rate_combo(ui: &mut egui::Ui, id: &str, r: &mut ArpRate) {
    egui::ComboBox::from_id_salt(id).selected_text(r.label()).show_ui(ui, |ui| {
        for v in ArpRate::ALL {
            crate::theme::sel_value(ui, r, v, v.label());
        }
    });
}

/// Selettore generico fra i valori di un elenco.
fn opt_combo<T: PartialEq + Copy>(ui: &mut egui::Ui, id: &str, cur: &mut T, all: &[T], label: impl Fn(T) -> &'static str) {
    egui::ComboBox::from_id_salt(id).selected_text(label(*cur)).show_ui(ui, |ui| {
        for &v in all {
            crate::theme::sel_value(ui, cur, v, label(v));
        }
    });
}

const NOTE_NAMES: [&str; 12] = ["Do", "Do#", "Re", "Re#", "Mi", "Fa", "Fa#", "Sol", "Sol#", "La", "La#", "Si"];

/// Scala iniziale del pannello dell'Arpeggiator (la finestra si può ridimensionare).
const ARP_ZOOM: f32 = crate::plugui::UI_SCALE;

/// Finestra dell'effetto MIDI aperto da uno slot MIDI FX (finestra di sistema separata).
pub fn midi_fx_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some((tid, k)) = app.midi_fx_window else { return };
    let info = app.project.track(tid).and_then(|t| t.midi_fx.get(k).map(|fx| (t.name.clone(), fx.name().to_string())));
    let Some((tname, fx_name)) = info else {
        app.midi_fx_window = None;
        return;
    };
    let id = egui::ViewportId::from_hash_of(("midifx_win", tid, k));
    // Arpeggiator: pannello disegnato (vista Editor) con l'intestazione comune; dal menu Vista
    // resta disponibile la vista Controlli generica.
    let is_arp = matches!(app.project.track(tid).and_then(|t| t.midi_fx.get(k)), Some(MidiFx::Arpeggiator(_)));
    let view_id = egui::Id::unique(("midifx_view", tid, k));
    let mut view = ctx.data(|d| d.get_temp::<crate::pluginwin::View>(view_id)).unwrap_or(if app.prefs.plugin_controls_view {
        crate::pluginwin::View::Controls
    } else {
        crate::pluginwin::View::Editor
    });
    let mut st = crate::pluginwin::HeaderState::new();
    st.preset = tx("Preset di default", "Factory Default").to_string();
    st.view = Some(view);
    let editor = is_arp && view == crate::pluginwin::View::Editor;
    let size = if editor { [crate::plugui::arp::W * ARP_ZOOM, crate::plugui::arp::H * ARP_ZOOM + 62.0] } else { [380.0, 520.0] };
    let out = crate::oswin::plugin_window(ctx, id, &format!("{fx_name} — {tname}"), size, None, true, if is_arp { Some(&mut st) } else { None }, |ui| {
        let Some(t) = app.project.track_mut(tid) else { return true };
        let Some(fx) = t.midi_fx.get_mut(k) else { return true };
        match fx {
            MidiFx::Arpeggiator(p) if editor => crate::plugui::arp::body(ui, p, egui::Id::unique(("arp_ui", tid, k))),
            MidiFx::Arpeggiator(p) => arp_body(ui, p),
            MidiFx::ChordTrigger(p) => chord_body(ui, p),
            MidiFx::Modifier(p) => modifier_body(ui, p),
            MidiFx::Modulator(p) => modulator_body(ui, p),
            MidiFx::NoteRepeater(p) => repeater_body(ui, p),
            MidiFx::Randomizer(p) => randomizer_body(ui, p),
            MidiFx::Scripter(p) => scripter_body(ui, p),
            MidiFx::Transposer(p) => transposer_body(ui, p),
            MidiFx::VelocityProcessor(p) => velocity_body(ui, p),
            MidiFx::RecordMidi => {
                ui.label(RichText::new(tx(
                    "Registra l'uscita degli effetti MIDI su una regione della traccia.",
                    "Records the MIDI FX output to a track region.",
                )).size(11.0));
            }
        }
        false
    });
    if let Some(v) = out.header.as_ref().and_then(|a| a.view) {
        view = v;
    }
    ctx.data_mut(|d| d.insert_temp(view_id, view));
    if out.close {
        app.midi_fx_window = None;
    }
}

fn arp_body(ui: &mut egui::Ui, p: &mut ArpeggiatorParams) {
    crate::theme::check_box(ui, &mut p.play, tx("Attivo", "Play"));
    ui.horizontal(|ui| {
        ui.label(tx("Modo", "Mode"));
        opt_combo(ui, "arp_dir", &mut p.direction, &ArpMode::ALL, |m| m.label());
        ui.label(tx("Griglia", "Rate"));
        rate_combo(ui, "arp_rate", &mut p.rate);
    });
    ui.horizontal(|ui| {
        crate::theme::check_box(ui, &mut p.direction_lock, tx("Blocca direzione", "Direction Lock"));
        crate::theme::check_box(ui, &mut p.latch, tx("Latch", "Latch"));
        if p.latch {
            opt_combo(ui, "arp_latch", &mut p.latch_mode, &LatchMode::ALL, |m| m.label());
        }
    });
    ui.horizontal(|ui| {
        opt_combo(ui, "arp_octmode", &mut p.octave_mode, &ArpOctaveMode::ALL, |m| m.label());
        match p.octave_mode {
            ArpOctaveMode::Range => {
                ui.add(egui::Slider::new(&mut p.octaves, 1..=4).text(tx("Ottave", "Octaves")));
            }
            ArpOctaveMode::Inversions => {
                ui.add(egui::Slider::new(&mut p.inversions, 1..=4).text(tx("Inversioni", "Inversions")));
            }
        }
    });
    ui.add(egui::Slider::new(&mut p.variation, 1..=4).text(tx("Variazione", "Variation")));
    ui.add(egui::Slider::new(&mut p.velocity, 1.0..=200.0).text(tx("Velocity (%)", "Velocity (%)")));
    ui.add(egui::Slider::new(&mut p.velocity_base, 1..=127).text(tx("Velocity base", "Velocity Base")));
    ui.add(egui::Slider::new(&mut p.note_length, 1.0..=200.0).text(tx("Lunghezza note (%)", "Note Length (%)")));
    ui.add(egui::Slider::new(&mut p.random_len, 0.0..=100.0).text(tx("Lunghezza casuale (%)", "Random Length (%)")));
    ui.horizontal(|ui| {
        opt_combo(ui, "arp_crescmode", &mut p.cresc_mode, &CrescMode::ALL, |m| m.label());
        match p.cresc_mode {
            CrescMode::Crescendo => {
                ui.add(egui::Slider::new(&mut p.crescendo, -100.0..=100.0).text(tx("Crescendo (%)", "Crescendo (%)")));
            }
            CrescMode::Random => {
                ui.add(egui::Slider::new(&mut p.crescendo, 0.0..=100.0).text(tx("Casuale (%)", "Random (%)")));
            }
        }
    });
    ui.add(egui::Slider::new(&mut p.swing, 0.0..=100.0).text(tx("Swing (%)", "Swing (%)")));
    ui.horizontal(|ui| {
        ui.label(tx("Ciclo", "Cycle"));
        let by_grid = matches!(p.cycle, ArpCycle::ByGrid);
        if crate::theme::sel_label(ui, by_grid, tx("Griglia", "Grid")).clicked() {
            p.cycle = ArpCycle::ByGrid;
        }
        let as_played = matches!(p.cycle, ArpCycle::AsPlayed);
        if crate::theme::sel_label(ui, as_played, tx("Come suonate", "As Played")).clicked() {
            p.cycle = ArpCycle::AsPlayed;
        }
        let mut n = match p.cycle {
            ArpCycle::Notes(k) => k as i32,
            _ => 0,
        };
        if ui.add(egui::DragValue::new(&mut n).range(0..=32).speed(0.2)).changed() {
            p.cycle = if n <= 0 { ArpCycle::ByGrid } else { ArpCycle::Notes(n.clamp(1, 32) as u8) };
        }
        ui.label(tx("note", "notes"));
    });
    ui.horizontal(|ui| {
        ui.label(tx("Snap ingresso", "Input Snap"));
        opt_combo(ui, "arp_snap", &mut p.input_snap, &ArpSnap::ALL, |m| m.label());
    });
    ui.horizontal(|ui| {
        ui.label(tx("Fondamentale", "Root"));
        egui::ComboBox::from_id_salt("arp_root")
            .width(46.0)
            .selected_text(NOTE_NAMES[(p.scale_root % 12) as usize])
            .show_ui(ui, |ui| {
                for i in 0..12u8 {
                    crate::theme::sel_value(ui, &mut p.scale_root, i, NOTE_NAMES[i as usize]);
                }
            });
        ui.label(tx("Scala", "Scale"));
        egui::ComboBox::from_id_salt("arp_scale")
            .width(120.0)
            .selected_text(ARP_SCALE_NAMES[(p.scale as usize).min(ARP_SCALE_NAMES.len() - 1)])
            .show_ui(ui, |ui| {
                for (i, n) in ARP_SCALE_NAMES.iter().enumerate() {
                    crate::theme::sel_value(ui, &mut p.scale, i as u8, *n);
                }
            });
    });
    ui.horizontal(|ui| {
        crate::theme::check_box(ui, &mut p.silent_capture, tx("Cattura silenziosa", "Silent Capture"));
        crate::theme::check_box(ui, &mut p.split_on, tx("Split", "Split"));
        if p.split_on {
            ui.add(egui::Slider::new(&mut p.split_note, 0..=127).text(tx("Nota di split", "Split Note")));
        }
        crate::theme::check_box(ui, &mut p.key_split, tx("Zone tastiera", "Keyboard Split"));
    });
    if p.key_split {
        ui.horizontal(|ui| {
            ui.add(egui::Slider::new(&mut p.arp_lo, 0..=127).text(tx("Arpeggio da", "Arp Low")));
            ui.add(egui::Slider::new(&mut p.arp_hi, 0..=127).text(tx("Arpeggio a", "Arp High")));
        });
        ui.horizontal(|ui| {
            ui.add(egui::Slider::new(&mut p.remote_lo, 0..=127).text(tx("Remota da", "Remote Low")));
            ui.add(egui::Slider::new(&mut p.remote_hi, 0..=127).text(tx("Remota a", "Remote High")));
        });
    }
    ui.separator();
    crate::theme::check_box(ui, &mut p.grid_on, tx("Griglia a 16 passi", "16-Step Grid"));
    if p.grid_on {
        let sel_id = ui.scope_id().with("arp_sel");
        let mut sel: usize = ui.memory(|m| m.data.get_temp::<usize>(sel_id)).unwrap_or(0).min(15);
        ui.horizontal(|ui| {
            for i in 0..16 {
                let rest = p.steps[i].rest;
                let txt = if rest { "·".to_string() } else { (i + 1).to_string() };
                let color = if sel == i {
                    theme::ACCENT
                } else if rest {
                    egui::Color32::from_gray(70)
                } else {
                    egui::Color32::from_rgb(0x4a, 0x6a, 0x4a)
                };
                if ui.add_sized([18.0, 18.0], crate::theme::btnw(ui, RichText::new(txt).size(9.0)).fill(color)).clicked() {
                    sel = i;
                }
            }
        });
        ui.memory_mut(|m| m.data.insert_temp(sel_id, sel));
        let s = &mut p.steps[sel];
        ui.horizontal(|ui| {
            crate::theme::check_box(ui, &mut s.rest, tx("Pausa", "Rest"));
            crate::theme::check_box(ui, &mut s.tie, tx("Legatura", "Tie"));
            crate::theme::check_box(ui, &mut s.chord, tx("Accordo", "Chord"));
        });
        ui.add(egui::Slider::new(&mut s.velocity, 0..=200).text(tx("Velocity del passo (%)", "Step Velocity (%)")));
        ui.add(egui::Slider::new(&mut s.length, 1..=200).text(tx("Lunghezza del passo (%)", "Step Length (%)")));
    }
}

fn chord_body(ui: &mut egui::Ui, p: &mut ChordTriggerParams) {
    ui.horizontal(|ui| {
        opt_combo(ui, "ct_mode", &mut p.mode, &CtMode::ALL, |m| m.label());
        crate::theme::check_box(ui, &mut p.learn, tx("Apprendi", "Learn"));
    });
    if p.learn {
        ui.label(RichText::new(tx(
            "Suona le note dell'accordo, poi rilasciale: l'accordo viene assegnato alla nota di trigger (la prima premuta).",
            "Play the chord notes, then release: the chord is assigned to the trigger note (the first played).",
        )).size(10.0));
    }
    ui.add(egui::Slider::new(&mut p.transpose, -24..=24).text(tx("Trasposizione", "Transpose")));
    ui.horizontal(|ui| {
        ui.add(egui::Slider::new(&mut p.range_lo, 0..=127).text(tx("Da", "Low")));
        ui.add(egui::Slider::new(&mut p.range_hi, 0..=127).text(tx("A", "High")));
    });
    match p.mode {
        CtMode::Single => {
            ui.label(RichText::new(tx("Intervalli dell'accordo, in semitoni dalla nota suonata:", "Chord intervals, in semitones from the played note:")).size(10.0));
            ui.horizontal_wrapped(|ui| {
                for (name, iv) in [
                    (tx("Maggiore", "Major"), vec![0i8, 4, 7]),
                    (tx("Minore", "Minor"), vec![0, 3, 7]),
                    (tx("Settima", "7th"), vec![0, 4, 7, 10]),
                    (tx("Maj7", "Maj7"), vec![0, 4, 7, 11]),
                    (tx("Min7", "Min7"), vec![0, 3, 7, 10]),
                    (tx("Quinta", "Power"), vec![0, 7, 12]),
                    (tx("Ottave", "Octaves"), vec![0, 12]),
                ] {
                    if crate::theme::sel_label(ui, p.single == iv, name).clicked() {
                        p.single = iv;
                    }
                }
            });
            let mut text = p.single.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(" ");
            if ui.text_edit_singleline(&mut text).changed() {
                let v: Vec<i8> = text.split(|c: char| c == ' ' || c == ',').filter_map(|x| x.trim().parse().ok()).collect();
                if !v.is_empty() {
                    p.single = v;
                }
            }
        }
        CtMode::Multi => {
            ui.label(RichText::new(tx("Accordi per tasto (modalità Multiplo):", "Chords per key (Multi mode):")).size(10.0));
            let mut remove = None;
            for (i, (key, iv)) in p.chords.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("{key}:"));
                    let mut text = iv.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ");
                    if ui.text_edit_singleline(&mut text).changed() {
                        let v: Vec<i8> = text.split(|c: char| c == ' ' || c == ',').filter_map(|x| x.trim().parse().ok()).collect();
                        if !v.is_empty() {
                            *iv = v;
                        }
                    }
                    if crate::theme::btn(ui, tx("Rimuovi", "Remove")).clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                p.chords.remove(i);
            }
        }
    }
}

fn modifier_body(ui: &mut egui::Ui, p: &mut ModifierParams) {
    crate::theme::check_box(ui, &mut p.input_thru, tx("Ingresso passa", "Input Thru"));
    ui.horizontal(|ui| {
        ui.label(tx("Evento in ingresso", "Input Event"));
        opt_combo(ui, "mod_in", &mut p.input, &ModEvent::ALL, |m| m.label());
    });
    if matches!(p.input, ModEvent::Cc | ModEvent::PolyAftertouch) {
        let t = if p.input == ModEvent::Cc { tx("Numero CC", "CC Number") } else { tx("Altezza", "Pitch") };
        ui.add(egui::Slider::new(&mut p.input_num, 0..=127).text(t));
    }
    ui.horizontal(|ui| {
        ui.label(tx("Riassegna a", "Re-Assign To"));
        opt_combo(ui, "mod_out", &mut p.output, &ModEvent::ALL, |m| m.label());
    });
    if !matches!(p.output, ModEvent::Off) {
        if matches!(p.output, ModEvent::Cc | ModEvent::PolyAftertouch) {
            let t = if p.output == ModEvent::Cc { tx("Numero CC", "CC Number") } else { tx("Altezza", "Pitch") };
            ui.add(egui::Slider::new(&mut p.output_num, 0..=127).text(t));
        }
        ui.add(egui::Slider::new(&mut p.scale, 0.0..=200.0).text(tx("Scala (%)", "Scale (%)")));
        ui.add(egui::Slider::new(&mut p.add, -127..=127).text(tx("Somma", "Add")));
    }
}

fn modulator_body(ui: &mut egui::Ui, p: &mut ModulatorParams) {
    ui.label(RichText::new("LFO").strong());
    crate::theme::check_box(ui, &mut p.lfo.on, tx("Attivo", "On"));
    ui.horizontal(|ui| {
        ui.label(tx("Forma d'onda", "Waveform"));
        opt_combo(ui, "mod_wave", &mut p.lfo.wave, &ModWave::ALL, |m| m.label());
        ui.label(tx("Innesco", "Trigger"));
        opt_combo(ui, "mod_trig", &mut p.lfo.trigger, &ModTrigger::ALL, |m| m.label());
    });
    ui.add(egui::Slider::new(&mut p.lfo.symmetry, -100.0..=100.0).text(tx("Simmetria", "Symmetry")));
    if matches!(p.lfo.wave, ModWave::Random) {
        ui.add(egui::Slider::new(&mut p.lfo.similarity, 0.0..=100.0).text(tx("Somiglianza", "Similarity")));
    }
    ui.add(egui::Slider::new(&mut p.lfo.phase, 0.0..=100.0).text(tx("Fase", "Phase")));
    ui.horizontal(|ui| {
        crate::theme::check_box(ui, &mut p.lfo.sync, tx("Sincrono", "Sync"));
        if p.lfo.sync {
            rate_combo(ui, "mod_div", &mut p.lfo.div);
        } else {
            ui.add(egui::Slider::new(&mut p.lfo.hz, 0.01..=20.0).text("Hz"));
        }
    });
    ui.add(egui::Slider::new(&mut p.lfo.smoothing, 0.0..=100.0).text(tx("Lisciatura", "Smoothing")));
    ui.horizontal(|ui| {
        ui.label(tx("Destinazione", "Target"));
        opt_combo(ui, "mod_out", &mut p.lfo.target, &ModOut::ALL, |m| m.label());
        if matches!(p.lfo.target, ModOut::Cc) {
            ui.add(egui::Slider::new(&mut p.lfo.cc, 0..=127).text("CC"));
        }
    });
    ui.add(egui::Slider::new(&mut p.lfo.step, 1..=128).text(tx("Passi", "Steps")));
    ui.add(egui::Slider::new(&mut p.lfo.level, 0.0..=200.0).text(tx("Livello (%)", "Level (%)")));
    ui.add(egui::Slider::new(&mut p.lfo.offset, -100.0..=100.0).text(tx("Offset (%)", "Offset (%)")));
    ui.horizontal(|ui| {
        ui.add(egui::Slider::new(&mut p.lfo.env_to_rate, -100.0..=100.0).text(tx("Inv.→Rate (%)", "Env→Rate (%)")));
        ui.add(egui::Slider::new(&mut p.lfo.env_to_amp, -100.0..=100.0).text(tx("Inv.→Amp (%)", "Env→Amp (%)")));
    });
    ui.separator();
    ui.label(RichText::new(tx("Inviluppo", "Envelope")).strong());
    crate::theme::check_box(ui, &mut p.env.on, tx("Attivo", "On"));
    ui.horizontal(|ui| {
        ui.label(tx("Innesco", "Trigger"));
        opt_combo(ui, "env_trig", &mut p.env.trigger, &EnvTrigger::ALL, |m| m.label());
    });
    ui.horizontal(|ui| {
        ui.add(egui::Slider::new(&mut p.env.delay, 0.0..=100.0).text(tx("Ritardo", "Delay")));
        ui.add(egui::Slider::new(&mut p.env.attack, 0.0..=100.0).text(tx("Attacco", "Attack")));
        ui.add(egui::Slider::new(&mut p.env.hold, 0.0..=100.0).text(tx("Tenuta", "Hold")));
        ui.add(egui::Slider::new(&mut p.env.release, 0.0..=100.0).text(tx("Rilascio", "Release")));
    });
    ui.horizontal(|ui| {
        ui.label(tx("Destinazione", "Target"));
        opt_combo(ui, "env_out", &mut p.env.target, &ModOut::ALL, |m| m.label());
        if matches!(p.env.target, ModOut::Cc) {
            ui.add(egui::Slider::new(&mut p.env.cc, 0..=127).text("CC"));
        }
    });
    ui.add(egui::Slider::new(&mut p.env.step, 1..=128).text(tx("Passi", "Steps")));
    ui.add(egui::Slider::new(&mut p.env.level, 0.0..=200.0).text(tx("Livello (%)", "Level (%)")));
    ui.add(egui::Slider::new(&mut p.env.offset, -100.0..=100.0).text(tx("Offset (%)", "Offset (%)")));
}

fn repeater_body(ui: &mut egui::Ui, p: &mut NoteRepeaterParams) {
    crate::theme::check_box(ui, &mut p.input_thru, tx("Ingresso passa", "Input Thru"));
    ui.horizontal(|ui| {
        crate::theme::check_box(ui, &mut p.sync, tx("Sincrono", "Sync"));
        if p.sync {
            rate_combo(ui, "rep_div", &mut p.div);
        } else {
            ui.add(egui::Slider::new(&mut p.delay_ms, 1.0..=2000.0).text("ms"));
        }
    });
    ui.add(egui::Slider::new(&mut p.repeats, 1..=16).text(tx("Ripetizioni", "Repeats")));
    ui.add(egui::Slider::new(&mut p.transpose, -12..=12).text(tx("Trasposizione per ripetizione", "Transpose per Repeat")));
    ui.add(egui::Slider::new(&mut p.vel_ramp, 0.0..=200.0).text(tx("Velocity per ripetizione (%)", "Velocity per Repeat (%)")));
    ui.horizontal(|ui| {
        ui.add(egui::Slider::new(&mut p.range_lo, 0..=127).text(tx("Nota min", "Low Note")));
        ui.add(egui::Slider::new(&mut p.range_hi, 0..=127).text(tx("Nota max", "High Note")));
    });
}

fn randomizer_body(ui: &mut egui::Ui, p: &mut RandomizerParams) {
    ui.horizontal(|ui| {
        ui.label(tx("Evento", "Event"));
        opt_combo(ui, "rnd_ev", &mut p.event, &RandEvent::ALL, |m| m.label());
    });
    ui.horizontal(|ui| {
        ui.add(egui::Slider::new(&mut p.in_lo, 0..=127).text(tx("Ingresso da", "Input Low")));
        ui.add(egui::Slider::new(&mut p.in_hi, 0..=127).text(tx("a", "High")));
    });
    ui.add(egui::Slider::new(&mut p.amount, 0.0..=127.0).text(tx("Intensità", "Amount")));
    ui.add(egui::Slider::new(&mut p.offset, -127..=127).text(tx("Offset", "Offset")));
    ui.add(egui::Slider::new(&mut p.weight, 0.0..=100.0).text(tx("Peso (bassi ↔ alti)", "Weight (Low ↔ High)")));
    ui.horizontal(|ui| {
        ui.label(tx("Seme", "Seed"));
        ui.add(egui::DragValue::new(&mut p.seed));
    });
}

fn scripter_body(ui: &mut egui::Ui, p: &mut ScripterParams) {
    ui.label(RichText::new(tx(
        "Script JavaScript (API Scripter): HandleMIDI, ProcessMIDI, ParameterChanged, Reset, GetParameter, SetParameter...",
        "JavaScript script (Scripter API): HandleMIDI, ProcessMIDI, ParameterChanged, Reset, GetParameter, SetParameter...",
    )).size(10.0));
    ui.add(egui::TextEdit::multiline(&mut p.script).code_editor().desired_rows(12).desired_width(440.0));
    match engine::scripter::compile(&p.script) {
        Ok(prog) => {
            if p.values.len() != prog.params.len() {
                p.values = prog.params.iter().map(|x| x.default).collect();
            }
            if prog.params.is_empty() {
                ui.label(RichText::new(tx("Nessun parametro dichiarato (PluginParameters).", "No declared parameters (PluginParameters).")).size(10.0));
            }
            for (i, par) in prog.params.iter().enumerate() {
                if i >= p.values.len() {
                    break;
                }
                let v = &mut p.values[i];
                match par.kind {
                    engine::scripter::ParamKind::Menu if !par.options.is_empty() => {
                        let idx = (*v).round().clamp(0.0, par.options.len() as f32 - 1.0) as usize;
                        egui::ComboBox::from_id_salt(ui.scope_id().with(&par.name)).selected_text(par.options[idx].clone()).show_ui(ui, |ui| {
                            for (j, opt) in par.options.iter().enumerate() {
                                if crate::theme::sel_label(ui, idx == j, opt).clicked() {
                                    *v = j as f32;
                                }
                            }
                        });
                    }
                    _ => {
                        ui.add(egui::Slider::new(v, par.min..=par.max).text(&par.name));
                    }
                }
            }
            for e in &prog.errors {
                ui.colored_label(egui::Color32::from_rgb(0xe0, 0x60, 0x60), e);
            }
        }
        Err(e) => {
            ui.colored_label(egui::Color32::from_rgb(0xe0, 0x60, 0x60), e);
        }
    }
}

fn transposer_body(ui: &mut egui::Ui, p: &mut TransposerParams) {
    ui.add(egui::Slider::new(&mut p.semitones, -24..=24).text(tx("Trasposizione (semitoni)", "Transpose (semitones)")));
    ui.horizontal(|ui| {
        ui.label(tx("Fondamentale", "Root"));
        egui::ComboBox::from_id_salt("tr_root").selected_text(NOTE_NAMES[p.root as usize % 12]).show_ui(ui, |ui| {
            for (i, n) in NOTE_NAMES.iter().enumerate() {
                crate::theme::sel_value(ui, &mut p.root, i as u8, *n);
            }
        });
        ui.label(tx("Scala", "Scale"));
        egui::ComboBox::from_id_salt("tr_scale").selected_text(SCALE_NAMES[(p.scale as usize).min(SCALE_NAMES.len() - 1)]).show_ui(ui, |ui| {
            for (i, n) in SCALE_NAMES.iter().enumerate() {
                crate::theme::sel_value(ui, &mut p.scale, i as u8, *n);
            }
        });
    });
    if p.scale as usize == SCALE_USER as usize {
        ui.label(RichText::new(tx("Gradi della scala utente:", "User scale degrees:")).size(10.0));
        ui.horizontal_wrapped(|ui| {
            for i in 0..12 {
                crate::theme::check_box(ui, &mut p.custom[i], NOTE_NAMES[i]);
            }
        });
    }
}

fn velocity_body(ui: &mut egui::Ui, p: &mut VelocityProcessorParams) {
    ui.horizontal(|ui| {
        crate::theme::check_box(ui, &mut p.on_note_on, tx("Note on", "Note On"));
        crate::theme::check_box(ui, &mut p.on_note_off, tx("Note off", "Note Off"));
    });
    opt_combo(ui, "vp_mode", &mut p.mode, &VpMode::ALL, |m| m.label());
    match p.mode {
        VpMode::CompressExpand => {
            ui.add(egui::Slider::new(&mut p.threshold, 1..=127).text(tx("Soglia", "Threshold")));
            ui.add(egui::Slider::new(&mut p.ratio, 0.1..=10.0).logarithmic(true).text(tx("Rapporto", "Ratio")));
            crate::theme::check_box(ui, &mut p.auto, tx("Auto (gain)", "Auto (Gain)"));
            let t = if p.auto { tx("Livello di riferimento", "Target Level") } else { tx("Make-up", "Makeup") };
            ui.add(egui::Slider::new(&mut p.makeup, -64..=64).text(t));
        }
        VpMode::ValueRange => {
            ui.horizontal(|ui| {
                crate::theme::sel_value(ui, &mut p.range_mode, false, tx("Valore", "Value"));
                crate::theme::sel_value(ui, &mut p.range_mode, true, tx("Intervallo", "Range"));
            });
            if p.range_mode {
                ui.horizontal(|ui| {
                    ui.add(egui::Slider::new(&mut p.range_lo, 1..=127).text(tx("Min", "Min")));
                    ui.add(egui::Slider::new(&mut p.range_hi, 1..=127).text(tx("Max", "Max")));
                });
            } else {
                ui.add(egui::Slider::new(&mut p.value, 1..=127).text(tx("Valore", "Value")));
            }
        }
        VpMode::AddScale => {
            ui.add(egui::Slider::new(&mut p.scale, 0.0..=200.0).text(tx("Scala (%)", "Scale (%)")));
            ui.add(egui::Slider::new(&mut p.add, -127..=127).text(tx("Somma", "Add")));
        }
    }
    ui.horizontal(|ui| {
        ui.add(egui::Slider::new(&mut p.note_lo, 0..=127).text(tx("Nota min", "Low Note")));
        ui.add(egui::Slider::new(&mut p.note_hi, 0..=127).text(tx("Nota max", "High Note")));
    });
}
