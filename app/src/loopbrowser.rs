//! Browser Loop (tasto O), come in Logic Pro: vista a pulsanti o a colonne con le parole chiave,
//! filtri per scala, metro e tipo di loop, ricerca con le ricerche recenti, preferiti, colonne
//! ordinabili, anteprima nel tempo e nella tonalità del progetto, volume e livellamento automatico.

use crate::app::SonoraApp;
use crate::looplib::{GENRES, INSTRUMENT_KW, INSTRUMENTS, LoopEntry, LoopKind, LoopScale, MOODS, PlayKey, key_label, keyword_label};
use crate::theme;
use eframe::egui::{self, Color32, RichText, Sense, Ui, vec2};
use engine::lang::tx;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

/// Colonne dei risultati.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SortCol {
    #[default]
    Name,
    Beats,
    Fav,
    Tempo,
    Key,
}

/// Stato del Browser Loop.
pub struct LoopBrowserState {
    pub columns: bool,
    /// Pacchetto scelto: "" = tutti, "*mine", "*untagged" o il nome della cartella.
    pub pack: String,
    pub kind: Option<LoopKind>,
    pub scale: Option<LoopScale>,
    pub sig: Option<(u32, u32)>,
    /// Categorie aperte nella vista a pulsanti (0 = strumenti, 1 = generi, 2 = descrittori, 3 = preferiti).
    pub cats: Vec<u8>,
    pub keywords: Vec<String>,
    /// Vista a colonne: tipo, categoria.
    pub col_type: u8,
    pub col_cat: usize,
    pub search: String,
    pub sort: SortCol,
    pub desc: bool,
    pub selected: Option<std::path::PathBuf>,
    pub playing: Option<std::path::PathBuf>,
    pub play_key: PlayKey,
    pub volume: f32,
    pub auto_level: bool,
    /// Loop senza tag: anteprima al tempo del progetto (altrimenti originale).
    pub untagged_project_tempo: bool,
    /// Browser 13 ▸ Altro: Mostra forma d'onda, Ripeti accordi (0 mantieni, 1 sostituisci, 2 automatico).
    pub show_waveform: bool,
    pub chords_mode: u8,
    rx: Option<Receiver<Result<Arc<engine::AudioData>, String>>>,
}

impl Default for LoopBrowserState {
    fn default() -> Self {
        LoopBrowserState {
            columns: false,
            pack: String::new(),
            kind: None,
            scale: None,
            sig: None,
            cats: Vec::new(),
            keywords: Vec::new(),
            col_type: 0,
            col_cat: 0,
            search: String::new(),
            sort: SortCol::Name,
            desc: false,
            selected: None,
            playing: None,
            play_key: PlayKey::Project,
            volume: 0.8,
            auto_level: true,
            untagged_project_tempo: true,
            show_waveform: true,
            chords_mode: 2,
            rx: None,
        }
    }
}

fn matches_kw(e: &LoopEntry, kw: &str) -> bool {
    e.genre == kw || e.instrument == kw || e.instrument.starts_with(&format!("{kw}/")) || e.moods.iter().any(|m| m == kw)
}

/// Loop che passano i filtri (senza le parole chiave se `skip_kw`).
fn filtered(app: &SonoraApp, skip_kw: bool) -> Vec<LoopEntry> {
    let s = &app.loopb;
    let q = s.search.to_lowercase();
    app.loops
        .loops
        .iter()
        .filter(|e| match s.pack.as_str() {
            "" => true,
            "*mine" => !e.untagged,
            "*untagged" => e.untagged,
            p => e.pack == p,
        })
        .filter(|e| s.kind.is_none_or(|k| e.kind == k))
        .filter(|e| s.scale.is_none_or(|sc| e.scale == sc || (sc != LoopScale::Neither && e.scale == LoopScale::Both)))
        .filter(|e| s.sig.is_none_or(|g| e.sig == g))
        .filter(|e| q.is_empty() || e.name.to_lowercase().contains(&q) || keyword_label(&e.instrument).to_lowercase().contains(&q) || keyword_label(&e.genre).to_lowercase().contains(&q))
        .filter(|e| skip_kw || s.keywords.iter().all(|k| if k == "*fav" { e.favorite } else { matches_kw(e, k) }))
        .cloned()
        .collect()
}

pub fn poll(app: &mut SonoraApp) {
    app.loops.poll();
    if let Some(rx) = &app.loopb.rx {
        if let Ok(r) = rx.try_recv() {
            app.loopb.rx = None;
            match r {
                Ok(d) => app.audio.send(engine::Command::Preview(Some(d))),
                Err(e) => {
                    app.status = e;
                    app.loopb.playing = None;
                }
            }
        }
    }
}

pub fn play(app: &mut SonoraApp, e: &LoopEntry) {
    if app.loopb.playing.as_ref() == Some(&e.path) {
        app.audio.send(engine::Command::Preview(None));
        app.loopb.playing = None;
        return;
    }
    let tempo = !e.untagged || app.loopb.untagged_project_tempo;
    let mut vol = app.loopb.volume;
    if app.loopb.auto_level && e.kind == LoopKind::Audio {
        vol *= 1.0;
    }
    app.loopb.rx = Some(app.loop_preview(e, app.loopb.play_key, vol, tempo));
    app.loopb.playing = Some(e.path.clone());
}

/// Il Browser Loop.
pub fn show(app: &mut SonoraApp, ui: &mut Ui) {
    if !app.loops.loaded {
        let extra = app.browser.loop_dirs.clone();
        app.loops.reload(&extra);
    }
    // Riga in alto (s4_039): viste a pulsanti / a colonne e «Pacchetti di suoni: Mostra tutti ⇕».
    ui.horizontal(|ui| {
        for cols in [false, true] {
            let (r, resp) = ui.allocate_exact_size(vec2(22.0, 16.0), Sense::click());
            let on = app.loopb.columns == cols;
            let p = ui.painter();
            if on {
                p.rect_filled(r, 3.0, theme::ACCENT);
            }
            let col = if on { egui::Color32::WHITE } else { theme::TEXT_DIM };
            let st = egui::Stroke::new(1.0, col);
            let inner = r.shrink2(vec2(5.0, 4.0));
            p.rect_stroke(inner, 1.5, st, egui::StrokeKind::Middle);
            if cols {
                p.line_segment([egui::pos2(inner.center().x, inner.top()), egui::pos2(inner.center().x, inner.bottom())], st);
            } else {
                for x in [inner.left() + inner.width() / 3.0, inner.left() + inner.width() * 2.0 / 3.0] {
                    p.line_segment([egui::pos2(x, inner.top()), egui::pos2(x, inner.bottom())], st);
                }
            }
            if resp.on_hover_text(if cols { tx("Vista a colonne", "Column View") } else { tx("Vista a pulsanti", "Button View") }).clicked() {
                app.loopb.columns = cols;
            }
        }
        let packs: Vec<String> = {
            let mut v: Vec<String> = app.loops.loops.iter().filter(|l| l.untagged).map(|l| l.pack.clone()).collect();
            v.sort();
            v.dedup();
            v
        };
        let cur = match app.loopb.pack.as_str() {
            "" => tx("Mostra tutti", "Show All").to_string(),
            "*mine" => tx("I miei loop", "My Loops").to_string(),
            "*untagged" => tx("Loop senza tag", "Untagged Loops").to_string(),
            p => p.to_string(),
        };
        ui.add_space(((ui.available_width() - 200.0) / 2.0).max(4.0));
        ui.label(RichText::new(tx("Pacchetti di suoni:", "Sound Packs:")).color(theme::TEXT_DIM));
        egui::ComboBox::from_id_salt("lb_pack").width(110.0).selected_text(RichText::new(cur).strong()).show_ui(ui, |ui| {
            crate::theme::sel_value(ui, &mut app.loopb.pack, String::new(), tx("Mostra tutti", "Show All"));
            crate::theme::sel_value(ui, &mut app.loopb.pack, "*mine".into(), tx("I miei loop", "My Loops"));
            if app.loops.loops.iter().any(|l| l.untagged) {
                crate::theme::sel_value(ui, &mut app.loopb.pack, "*untagged".into(), tx("Loop senza tag", "Untagged Loops"));
            }
            if !packs.is_empty() {
                ui.separator();
            }
            for p in packs {
                crate::theme::sel_value(ui, &mut app.loopb.pack, p.clone(), p);
            }
            ui.separator();
            if crate::theme::btn(ui, tx("Aggiungi cartella ai loop senza tag…", "Add Folder to Untagged Loops…")).clicked() {
                if let Some(p) = crate::ctlsurf::file_dialog().pick_folder() {
                    if !app.loops.untagged_folders.contains(&p) {
                        app.loops.untagged_folders.push(p);
                        app.loops.save();
                        let extra = app.browser.loop_dirs.clone();
                        app.loops.reload(&extra);
                    }
                }
            }
            if crate::theme::btn(ui, tx("Reindicizza tutti i loop", "Reindex All Loops")).clicked() {
                let extra = app.browser.loop_dirs.clone();
                app.loops.reload(&extra);
            }
        });
    });
    let base = filtered(app, true);
    if app.loopb.columns { column_view(app, ui, &base) } else { button_view(app, ui, &base) }
    // Scala · Metro · Cerca loop sulla stessa riga (s4_039, s4_043).
    ui.horizontal(|ui| {
        ui.label(tx("Scala:", "Scale:"));
        let sl = app.loopb.scale.map(|s| s.label()).unwrap_or(tx("Qualsiasi", "Any"));
        egui::ComboBox::from_id_salt("lb_scale").width(72.0).selected_text(sl).show_ui(ui, |ui| {
            crate::theme::sel_value(ui, &mut app.loopb.scale, None, tx("Qualsiasi", "Any"));
            for s in [LoopScale::Minor, LoopScale::Major, LoopScale::Neither, LoopScale::Both] {
                crate::theme::sel_value(ui, &mut app.loopb.scale, Some(s), s.label());
            }
        });
        ui.label(tx("Metro:", "Signature:"));
        let sigs = [(4u32, 4u32), (3, 4), (2, 4), (5, 4), (6, 8), (7, 8), (12, 8)];
        let cur = app.loopb.sig.map(|g| format!("{}/{}", g.0, g.1)).unwrap_or_else(|| tx("Qualsiasi", "Any").into());
        egui::ComboBox::from_id_salt("lb_sig").width(72.0).selected_text(cur).show_ui(ui, |ui| {
            crate::theme::sel_value(ui, &mut app.loopb.sig, None, tx("Qualsiasi", "Any"));
            for g in sigs {
                crate::theme::sel_value(ui, &mut app.loopb.sig, Some(g), format!("{}/{}", g.0, g.1));
            }
        });
        // Lente con il menu delle ricerche recenti, poi il campo.
        let (lr, lresp) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::click());
        let st = egui::Stroke::new(1.2, theme::TEXT_DIM);
        ui.painter().circle_stroke(lr.center() - vec2(1.5, 1.5), 4.0, st);
        ui.painter().line_segment([lr.center() + vec2(1.5, 1.5), lr.center() + vec2(5.0, 5.0)], st);
        egui::Popup::menu(&lresp.on_hover_text(tx("Ricerche recenti", "Recent searches"))).show(|ui| {
            for s in app.loops.recent_searches.clone() {
                if crate::theme::btn(ui, &s).clicked() {
                    app.loopb.search = s;
                }
            }
            ui.separator();
            if crate::theme::btn(ui, tx("Cancella cronologia ricerche", "Clear Search History")).clicked() {
                app.loops.recent_searches.clear();
                app.loops.save();
            }
        });
        let r = ui.add(egui::TextEdit::singleline(&mut app.loopb.search).hint_text(tx("Cerca loop", "Search Loops")).desired_width(ui.available_width() - 22.0));
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !app.loopb.search.is_empty() {
            let q = app.loopb.search.clone();
            app.loops.recent_searches.retain(|s| *s != q);
            app.loops.recent_searches.insert(0, q);
            app.loops.recent_searches.truncate(10);
            app.loops.save();
        }
        if !app.loopb.search.is_empty() && ui.small_button("x").clicked() {
            app.loopb.search.clear();
        }
    });
    results(app, ui);
    bottom(app, ui);
}

/// Parole chiave di una scheda della vista a pulsanti, nell'ordine della griglia di Logic.
pub fn tab_keywords(tab: u8) -> Vec<(String, String)> {
    match tab {
        0 => INSTRUMENT_KW.iter().map(|k| (k.0.to_string(), tx(k.1, k.2).to_string())).collect(),
        1 => GENRES.iter().map(|g| (g.0.to_string(), tx(g.1, g.2).to_string())).collect(),
        _ => MOODS.iter().flatten().map(|m| (m.0.to_string(), tx(m.1, m.2).to_string())).collect(),
    }
}

/// Vista a pulsanti (s4_039–042): ⊗ azzera · schede Strumento / Genere / Descrittori (Maiusc+clic
/// per più schede) · ♥ preferiti, poi la griglia di parole chiave a quattro colonne.
fn button_view(app: &mut SonoraApp, ui: &mut Ui, base: &[LoopEntry]) {
    ui.horizontal(|ui| {
        // ⊗: azzera tutte le parole chiave scelte.
        let (r, resp) = ui.allocate_exact_size(vec2(20.0, 24.0), Sense::click());
        let c = r.center();
        let col = if app.loopb.keywords.is_empty() { theme::TEXT_DIM } else { theme::TEXT };
        ui.painter().circle_filled(c, 6.5, col);
        let st = egui::Stroke::new(1.4, theme::PANEL);
        ui.painter().line_segment([c + vec2(-2.5, -2.5), c + vec2(2.5, 2.5)], st);
        ui.painter().line_segment([c + vec2(-2.5, 2.5), c + vec2(2.5, -2.5)], st);
        if resp.on_hover_text(tx("Reimposta", "Reset")).clicked() {
            app.loopb.keywords.clear();
        }
        let w = ((ui.available_width() - 34.0) / 3.0 - 4.0).max(50.0);
        for (k, l) in [(0u8, tx("Strumento", "Instrument")), (1, tx("Genere", "Genre")), (2, tx("Descrittori", "Descriptors"))] {
            let on = app.loopb.cats.contains(&k);
            let b = egui::Button::new(RichText::new(l).color(egui::Color32::WHITE)).fill(if on { theme::ACCENT } else { egui::Color32::from_gray(70) }).min_size(vec2(w, 24.0));
            if ui.add(b).clicked() {
                if ui.input(|i| i.modifiers.shift) {
                    if on {
                        app.loopb.cats.retain(|c| *c != k);
                    } else {
                        app.loopb.cats.push(k);
                    }
                } else if on && app.loopb.cats.len() == 1 {
                    app.loopb.cats.clear();
                } else {
                    app.loopb.cats = vec![k];
                }
            }
        }
        // ♥: solo i preferiti.
        let fav = "*fav".to_string();
        let on = app.loopb.keywords.contains(&fav);
        if ui.add(crate::theme::btnw(ui, RichText::new("♥").color(if on { theme::ACCENT } else { theme::TEXT_DIM })).frame(false)).on_hover_text(tx("Preferiti", "Favorites")).clicked() {
            if on {
                app.loopb.keywords.retain(|x| *x != fav);
            } else {
                app.loopb.keywords.push(fav);
            }
        }
    });
    let cats = app.loopb.cats.clone();
    if cats.is_empty() {
        return;
    }
    let kws: Vec<(String, String)> = cats.iter().flat_map(|c| tab_keywords(*c)).collect();
    let cw = (ui.available_width() / 4.0).floor();
    egui::Frame::new().fill(egui::Color32::from_gray(48)).inner_margin(egui::Margin::symmetric(0, 4)).show(ui, |ui| {
        egui::ScrollArea::vertical().id_salt("lb_kw").max_height(130.0).show(ui, |ui| {
            for row in kws.chunks(4) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (id, label) in row {
                        let on = app.loopb.keywords.contains(id);
                        let any = base.iter().any(|e| matches_kw(e, id));
                        let (r, resp) = ui.allocate_exact_size(vec2(cw, 17.0), if any || on { Sense::click() } else { Sense::hover() });
                        if on {
                            ui.painter().rect_filled(r.shrink(1.0), 3.0, theme::ACCENT);
                        }
                        // Senza loop corrispondenti la parola chiave è disattivata, come in Logic.
                        let col = if on { egui::Color32::WHITE } else if any { theme::TEXT } else { theme::TEXT_DIM.gamma_multiply(0.55) };
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(11.0), col);
                        if resp.clicked() {
                            if on {
                                app.loopb.keywords.retain(|k| k != id);
                            } else {
                                app.loopb.keywords.push(id.clone());
                            }
                        }
                    }
                });
            }
        });
    });
}

/// Vista a colonne: Tutti, Preferiti, Generi, Strumenti, Stati d'animo → categoria → parola chiave.
fn column_view(app: &mut SonoraApp, ui: &mut Ui, _base: &[LoopEntry]) {
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(90.0);
            for (k, l) in [(0u8, tx("Tutti", "All")), (1, tx("Preferiti", "Favorites")), (2, tx("Generi", "Genres")), (3, tx("Strumenti", "Instruments")), (4, tx("Stati d'animo", "Moods"))] {
                if crate::theme::sel_label(ui, app.loopb.col_type == k, l).clicked() {
                    app.loopb.col_type = k;
                    app.loopb.col_cat = 0;
                    app.loopb.keywords.clear();
                    if k == 1 {
                        app.loopb.keywords.push("*fav".into());
                    }
                }
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().id_salt("lb_col2").max_height(110.0).max_width(120.0).show(ui, |ui| match app.loopb.col_type {
            2 => {
                for (id, it, en) in GENRES {
                    let on = app.loopb.keywords.iter().any(|k| k == id);
                    if crate::theme::sel_label(ui, on, tx(it, en)).clicked() {
                        app.loopb.keywords = vec![id.to_string()];
                    }
                }
            }
            3 => {
                for (k, (it, en, _)) in INSTRUMENTS.iter().enumerate() {
                    if crate::theme::sel_label(ui, app.loopb.col_cat == k, tx(it, en)).clicked() {
                        app.loopb.col_cat = k;
                    }
                }
            }
            4 => {
                for (k, pair) in MOODS.iter().enumerate() {
                    let l = format!("{}/{}", tx(pair[0].1, pair[0].2), tx(pair[1].1, pair[1].2));
                    if crate::theme::sel_label(ui, app.loopb.col_cat == k, l).clicked() {
                        app.loopb.col_cat = k;
                    }
                }
            }
            _ => {}
        });
        if matches!(app.loopb.col_type, 3 | 4) {
            ui.separator();
            egui::ScrollArea::vertical().id_salt("lb_col3").max_height(110.0).show(ui, |ui| {
                let items: Vec<(String, String)> = if app.loopb.col_type == 3 {
                    INSTRUMENTS[app.loopb.col_cat.min(INSTRUMENTS.len() - 1)].2.iter().map(|(id, it, en)| (id.to_string(), tx(it, en).to_string())).collect()
                } else {
                    MOODS[app.loopb.col_cat.min(MOODS.len() - 1)].iter().map(|(id, it, en)| (id.to_string(), tx(it, en).to_string())).collect()
                };
                for (id, l) in items {
                    let on = app.loopb.keywords.contains(&id);
                    if crate::theme::sel_label(ui, on, l).clicked() {
                        app.loopb.keywords = vec![id];
                    }
                }
            });
        }
    });
}

/// Elenco dei risultati con le colonne ordinabili.
fn results(app: &mut SonoraApp, ui: &mut Ui) {
    let mut list = filtered(app, false);
    let (sort, desc) = (app.loopb.sort, app.loopb.desc);
    list.sort_by(|a, b| {
        let o = match sort {
            SortCol::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortCol::Beats => a.beats.cmp(&b.beats),
            SortCol::Fav => b.favorite.cmp(&a.favorite),
            SortCol::Tempo => a.tempo.partial_cmp(&b.tempo).unwrap_or(std::cmp::Ordering::Equal),
            SortCol::Key => a.key.cmp(&b.key),
        };
        if desc { o.reverse() } else { o }
    });
    let widths = [0.0f32, 46.0, 24.0, 52.0, 52.0];
    ui.horizontal(|ui| {
        // Icona colorata della prima colonna: menu del tipo di loop (audio, MIDI, pattern, Session Player).
        let (ir, iresp) = ui.allocate_exact_size(vec2(14.0, 16.0), Sense::click());
        for (n, c) in [(0, egui::Color32::from_rgb(0x3a, 0x8f, 0xf0)), (1, egui::Color32::from_rgb(0x4c, 0xc2, 0x4c)), (2, egui::Color32::from_rgb(0xf0, 0xc0, 0x30)), (3, egui::Color32::from_rgb(0xa0, 0x60, 0xe0))] {
            let o = vec2((n % 2) as f32 * 5.0, (n / 2) as f32 * 5.0);
            ui.painter().rect_filled(egui::Rect::from_min_size(ir.min + vec2(2.0, 3.0) + o, vec2(4.0, 4.0)), 1.0, c);
        }
        egui::Popup::menu(&iresp.on_hover_text(app.loopb.kind.map(|k| k.label()).unwrap_or(tx("Tutti i loop", "All Loops")))).show(|ui| {
            crate::theme::sel_value(ui, &mut app.loopb.kind, None, tx("Tutti i loop", "All Loops"));
            for k in [LoopKind::Audio, LoopKind::Midi, LoopKind::Pattern, LoopKind::SessionPlayer] {
                crate::theme::sel_value(ui, &mut app.loopb.kind, Some(k), k.label());
            }
        });
        let name_w = (ui.available_width() - widths[1..].iter().sum::<f32>() - 16.0).max(80.0);
        for (k, (col, l)) in [(SortCol::Name, tx("Nome", "Name")), (SortCol::Beats, tx("Battute", "Beats")), (SortCol::Fav, "♥"), (SortCol::Tempo, tx("Ritmo", "Tempo")), (SortCol::Key, tx("Tonalità", "Key"))].into_iter().enumerate() {
            let w = if k == 0 { name_w } else { widths[k] };
            let arrow = if app.loopb.sort == col { if app.loopb.desc { " ▾" } else { " ▴" } } else { "" };
            let (r, resp) = ui.allocate_exact_size(vec2(w, 16.0), Sense::click());
            ui.painter().text(r.left_center(), egui::Align2::LEFT_CENTER, format!("{l}{arrow}"), egui::FontId::proportional(10.5), theme::TEXT_DIM);
            if resp.clicked() {
                if app.loopb.sort == col {
                    app.loopb.desc = !app.loopb.desc;
                } else {
                    app.loopb.sort = col;
                    app.loopb.desc = false;
                }
            }
        }
    });
    if app.loops.scanning {
        ui.label(RichText::new(engine::tf!("Indicizzazione dei loop… {}", "Indexing loops… {}", app.loops.loops.len())).size(10.5).color(theme::ACCENT));
        ui.ctx().request_repaint();
    }
    // Frecce su e giù: loop precedente o successivo (e lo ascolta).
    let (up, down) = ui.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown)));
    if (up || down) && ui.ui_contains_pointer() {
        if let Some(cur) = app.loopb.selected.clone().and_then(|p| list.iter().position(|e| e.path == p)) {
            let n = if down { (cur + 1).min(list.len() - 1) } else { cur.saturating_sub(1) };
            let e = list[n].clone();
            app.loopb.selected = Some(e.path.clone());
            app.loopb.playing = None;
            play(app, &e);
        }
    }
    let h = (ui.available_height() - 40.0).max(80.0);
    egui::ScrollArea::vertical().id_salt("lb_res").max_height(h).auto_shrink([false, false]).show(ui, |ui| {
        if list.is_empty() && !app.loops.scanning {
            ui.label(
                RichText::new(tx(
                    "Nessun loop. Crea i tuoi loop con File > Esporta > Regione nella libreria loop, o aggiungi una cartella ai loop senza tag (menu in alto). I loop di Sonora arriveranno con la parte Extra.",
                    "No loops. Create your own with File > Export > Region to Loop Library, or add a folder to the untagged loops (menu above). Sonora's loops will come with the Extra part.",
                ))
                .size(11.0)
                .color(theme::TEXT_DIM),
            );
        }
        for e in list {
            let name_w = (ui.available_width() - widths[1..].iter().sum::<f32>() - 16.0).max(80.0);
            let sel = app.loopb.selected.as_ref() == Some(&e.path);
            let playing = app.loopb.playing.as_ref() == Some(&e.path);
            let row = ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(name_w, 18.0), Sense::hover());
                let p = ui.painter();
                if sel {
                    p.rect_filled(r.expand2(vec2(0.0, 1.0)), 2.0, theme::ACCENT.gamma_multiply(0.35));
                }
                p.circle_filled(r.left_center() + vec2(5.0, 0.0), 4.0, e.kind.color());
                let name = if playing { format!("▶ {}", e.name) } else { e.name.clone() };
                p.with_clip_rect(r).text(r.left_center() + vec2(13.0, 0.0), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(11.5), if playing { theme::ACCENT } else { theme::TEXT });
                ui.add_sized(vec2(widths[1], 18.0), egui::Label::new(RichText::new(if e.one_shot { "—".into() } else { e.beats.to_string() }).size(11.0)));
                let mut fav = e.favorite;
                if ui.add_sized(vec2(widths[2], 18.0), egui::Checkbox::without_text(&mut fav)).changed() {
                    if let Some(x) = app.loops.loops.iter_mut().find(|x| x.path == e.path) {
                        x.favorite = fav;
                    }
                    app.loops.save();
                }
                ui.add_sized(vec2(widths[3], 18.0), egui::Label::new(RichText::new(if e.tempo > 0.0 && !e.one_shot { format!("{:.0}", e.tempo) } else { "—".into() }).size(11.0)));
                let key = match e.key {
                    Some(k) => format!("{}{}", key_label(k), if e.scale == LoopScale::Minor { "m" } else { "" }),
                    None => "—".into(),
                };
                ui.add_sized(vec2(widths[4], 18.0), egui::Label::new(RichText::new(key).size(11.0)));
            });
            let resp = ui.interact(row.response.rect, egui::Id::unique(("lb_row", e.path.to_string_lossy().to_string())), Sense::click_and_drag());
            let resp = resp.on_hover_text(tx("Clic: ascolta · Doppio clic: aggiungi al cursore · Trascina nell'area delle tracce", "Click: preview · Double-click: add at playhead · Drag into the Tracks area"));
            if resp.drag_started() {
                egui::DragAndDrop::set_payload(ui.ctx(), crate::browser::BrowserDrop { path: e.path.clone(), bpm: (!e.one_shot && e.tempo > 0.0).then_some(e.tempo), entry: Some(e.clone()) });
            }
            if resp.double_clicked() {
                let at = app.project.snap_bar_floor(app.position().max(0.0) as u64);
                let track = app.selected_track;
                let (pk, al) = (app.loopb.play_key, app.loopb.auto_level);
                app.add_loop(&e, track, at, pk, al);
            } else if resp.clicked() {
                app.loopb.selected = Some(e.path.clone());
                play(app, &e);
            }
            resp.context_menu(|ui| {
                if e.untagged {
                    crate::theme::menu_btn(ui, tx("Anteprima", "Preview"), |ui| {
                        if crate::theme::sel_label(ui, app.loopb.untagged_project_tempo, tx("Al ritmo del progetto", "At Project Tempo")).clicked() {
                            app.loopb.untagged_project_tempo = true;
                        }
                        if crate::theme::sel_label(ui, !app.loopb.untagged_project_tempo, tx("Al ritmo originale", "At Original Tempo")).clicked() {
                            app.loopb.untagged_project_tempo = false;
                        }
                    });
                }
                if crate::theme::btn(ui, tx("Mostra nella cartella", "Show in Folder")).clicked() {
                    if let Some(d) = e.path.parent() {
                        #[cfg(windows)]
                        let _ = std::process::Command::new("explorer").arg(d).spawn();
                        #[cfg(not(windows))]
                        let _ = std::process::Command::new("xdg-open").arg(d).spawn();
                    }
                    ui.close();
                }
            });
        }
    });
}

/// In basso (s4_039): menu ⊖ (Riproduci in tonalità…), altoparlante, volume e numero di elementi.
fn bottom(app: &mut SonoraApp, ui: &mut Ui) {
    let count = filtered(app, false).len();
    ui.horizontal(|ui| {
        let r = ui.add(crate::theme::btnw(ui, "        ")).on_hover_text(tx("Riproduci in tonalità", "Play in Key"));
        crate::library::action_glyph(ui.painter(), r.rect, theme::TEXT);
        egui::Popup::menu(&r).show(|ui| {
            if crate::theme::sel_label(ui, app.loopb.play_key == PlayKey::Project, tx("Riproduci nella tonalità del progetto", "Play in Project Key")).clicked() {
                app.loopb.play_key = PlayKey::Project;
            }
            if crate::theme::sel_label(ui, app.loopb.play_key == PlayKey::Original, tx("Riproduci nella tonalità originale", "Play in Original Key")).clicked() {
                app.loopb.play_key = PlayKey::Original;
            }
            ui.separator();
            for k in 0..12u8 {
                if crate::theme::sel_label(ui, app.loopb.play_key == PlayKey::Key(k), key_label(k)).clicked() {
                    app.loopb.play_key = PlayKey::Key(k);
                }
            }
            ui.separator();
            if crate::theme::sel_label(ui, app.loopb.auto_level, tx("Livellamento automatico", "Auto Leveling")).clicked() {
                app.loopb.auto_level = !app.loopb.auto_level;
            }
        });
        // Altoparlante: ascolta/ferma il loop selezionato.
        let (sr, sresp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
        let col = if app.loopb.playing.is_some() { theme::ACCENT } else { theme::TEXT };
        let c = sr.center();
        let p = ui.painter();
        p.rect_filled(egui::Rect::from_center_size(c - vec2(3.0, 0.0), vec2(3.0, 5.0)), 0.0, col);
        p.add(egui::Shape::convex_polygon(vec![c + vec2(-2.0, -2.5), c + vec2(2.0, -5.5), c + vec2(2.0, 5.5), c + vec2(-2.0, 2.5)], col, egui::Stroke::NONE));
        if sresp.on_hover_text(tx("Ascolta il loop selezionato", "Preview the selected loop")).clicked() {
            if let Some(path) = app.loopb.playing.clone().or_else(|| app.loopb.selected.clone()) {
                if let Some(e) = app.loops.loops.iter().find(|l| l.path == path).cloned() {
                    play(app, &e);
                }
            }
        }
        ui.spacing_mut().slider_width = 90.0;
        ui.add(egui::Slider::new(&mut app.loopb.volume, 0.0..=1.5).show_value(false)).on_hover_text(tx("Volume dell'anteprima", "Preview volume"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(engine::tf!("{count} elementi", "{count} items")).color(theme::TEXT_DIM));
        });
    });
}

/// Frecce della famiglia di loop nell'angolo della regione (come in Logic).
pub fn family_button(app: &mut SonoraApp, ui: &mut Ui, r: &engine::Region, rect: egui::Rect) -> bool {
    let Some(src) = r.loop_src.clone() else { return false };
    if rect.width() < 24.0 {
        return false;
    }
    let fam = {
        let name = app.loops.loops.iter().find(|l| l.path.to_string_lossy() == src).map(|l| l.name.clone()).unwrap_or_else(|| r.name.clone());
        app.loops.family(&name)
    };
    if fam.len() < 2 {
        return false;
    }
    let b = egui::Rect::from_min_size(rect.min + vec2(2.0, 1.0), vec2(12.0, 12.0));
    let p = ui.painter();
    let c = b.center();
    let dark = Color32::from_rgb(0x15, 0x16, 0x18);
    p.add(egui::Shape::convex_polygon(vec![c + vec2(-3.0, -1.0), c + vec2(3.0, -1.0), c + vec2(0.0, -5.0)], dark, egui::Stroke::NONE));
    p.add(egui::Shape::convex_polygon(vec![c + vec2(-3.0, 1.0), c + vec2(0.0, 5.0), c + vec2(3.0, 1.0)], dark, egui::Stroke::NONE));
    let resp = ui.interact(b, egui::Id::unique(("loop_fam", r.id)), Sense::click()).on_hover_text(tx("Altri loop della stessa famiglia", "Other loops in the same family"));
    let rid = r.id;
    egui::Popup::menu(&resp).show(|ui| {
        for e in fam {
            let on = e.path.to_string_lossy() == src;
            if crate::theme::sel_label(ui, on, &e.name).clicked() && !on {
                app.replace_loop(rid, &e);
            }
        }
    });
    resp.hovered()
}
