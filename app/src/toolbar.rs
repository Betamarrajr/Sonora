//! Barra strumenti di Logic (Vista > Mostra barra strumenti): una fila di pulsanti con icona e
//! nome sotto la barra di controllo, con i comandi di modifica più usati.

use eframe::egui::{self, Align2, Color32, FontId, Rect, Sense, Stroke, pos2, vec2};
use engine::lang::tx;

use crate::app::SonoraApp;
use crate::keys::Action;
use crate::theme;
use crate::widgets::Glyph;

/// Pulsante con un glifo sopra e il nome sotto.
fn tool(ui: &mut egui::Ui, glyph: Glyph, label: &str, enabled: bool, tip: &str) -> bool {
    let w = (ui.fonts_mut(|f| f.layout_no_wrap(label.to_string(), FontId::proportional(10.0), Color32::WHITE).size().x) + 14.0).max(46.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 40.0), if enabled { Sense::click() } else { Sense::hover() });
    let col = if !enabled { Color32::from_gray(95) } else if resp.hovered() { Color32::WHITE } else { theme::TEXT };
    if resp.hovered() && enabled {
        ui.painter().rect_filled(rect, 4.0, Color32::from_gray(58));
    }
    crate::widgets::paint_glyph(ui.painter(), pos2(rect.center().x, rect.top() + 13.0), glyph, col);
    ui.painter().text(pos2(rect.center().x, rect.bottom() - 8.0), Align2::CENTER_CENTER, label, FontId::proportional(10.0), col);
    let resp = if enabled { resp.on_hover_text(tip) } else { resp.on_hover_text(engine::tf!("{tip} — in una fase successiva", "{tip} — in a later phase")) };
    enabled && resp.clicked()
}

/// Pulsanti della barra strumenti, nell'ordine del set predefinito di Logic.
/// (id, nome IT, nome EN). L'id 100 è il gruppo "Valore spostamento", 200 uno spazio.
pub const ITEMS: [(u8, &str, &str); 17] = [
    (0, "Articolazione", "Articulation"),
    (1, "Zoom traccia", "Track Zoom"),
    (2, "Ripetizione nota", "Note Repeat"),
    (3, "Suddividi alla testina di riproduzione", "Split at Playhead"),
    (4, "Suddividi per localizzatori", "Split by Locators"),
    (5, "Unisci", "Merge"),
    (6, "Esegui il bounce delle regioni", "Bounce Regions"),
    (7, "Sposta in corrispondenza della testina di riproduzione", "Move to Playhead"),
    (100, "Valore spostamento", "Nudge Value"),
    (8, "Ripeti sezione", "Repeat Section"),
    (9, "Taglia sezione", "Cut Section"),
    (10, "Inserisci sezione", "Insert Section"),
    (11, "Inserisci silenzio", "Insert Silence"),
    (12, "Imposta localizzatori", "Set Locators"),
    (13, "Zoom", "Zoom"),
    (14, "Colori", "Colors"),
    (15, "Mostra/nascondi automazione", "Show/Hide Automation"),
];

/// Spazi del set predefinito: dopo questi pulsanti.
const GAP_AFTER: [u8; 4] = [2, 6, 100, 11];

pub fn show(app: &mut SonoraApp, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let has_sel = !app.selected_region_ids().is_empty();
    let hidden = app.editing.toolbar_hidden.clone();
    egui::ScrollArea::horizontal().id_salt("toolbar_scroll").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (id, it, en) in ITEMS {
                if hidden.contains(&id) {
                    continue;
                }
                let label = tx(it, en);
                match id {
                    0 => {
                        if tool(ui, Glyph::Articulation, label, app.selected_track.is_some(), tx("Set di articolazioni della traccia", "Track Articulation Set")) {
                            app.run_action(&ctx, Action::ArticulationEditor);
                        }
                    }
                    1 => {
                        if tool(ui, Glyph::TrackZoom, label, app.selected_track.is_some(), tx("Ingrandisce la traccia con il fuoco", "Zoom the focused track")) {
                            app.run_action(&ctx, Action::ZoomFocusedTrack);
                        }
                    }
                    2 => {
                        if tool(ui, Glyph::NoteRepeat, label, true, label) {
                            app.run_action(&ctx, Action::NoteRepeat);
                        }
                    }
                    3 => {
                        if tool(ui, Glyph::Split, label, true, tx("Divide le regioni selezionate alla testina", "Split the selected regions at the playhead")) {
                            app.run_action(&ctx, Action::SplitAtPlayhead);
                        }
                    }
                    4 => {
                        if tool(ui, Glyph::SplitLocators, label, has_sel, tx("Divide le regioni selezionate ai localizzatori", "Split the selected regions at the locators")) {
                            app.split_by_locators();
                        }
                    }
                    5 => {
                        if tool(ui, Glyph::Join, label, has_sel, tx("Unisce le regioni selezionate", "Join the selected regions")) {
                            app.run_action(&ctx, Action::Join);
                        }
                    }
                    6 => {
                        if tool(ui, Glyph::Bounce, label, has_sel, tx("Esegui il bounce delle regioni in posizione", "Bounce Regions in Place")) {
                            app.open_bounce_dialog(crate::bounce::BounceKind::RegionsInPlace);
                        }
                    }
                    7 => {
                        if tool(ui, Glyph::MoveToPlayhead, label, has_sel, tx("Sposta le regioni selezionate alla testina", "Move the selected regions to the playhead")) {
                            app.move_selection_to_playhead();
                        }
                    }
                    100 => nudge(app, ui, &ctx),
                    8 => {
                        if tool(ui, Glyph::RepeatSection, label, true, tx("Ripeti sezione tra i localizzatori", "Repeat Section Between Locators")) {
                            app.run_action(&ctx, Action::RepeatSection);
                        }
                    }
                    9 => {
                        if tool(ui, Glyph::CutSection, label, true, tx("Taglia sezione tra i localizzatori", "Cut Section Between Locators")) {
                            app.run_action(&ctx, Action::CutSection);
                        }
                    }
                    10 => {
                        if tool(ui, Glyph::InsertSection, label, true, tx("Inserisci sezione in corrispondenza della testina di riproduzione", "Insert Section at Playhead")) {
                            app.run_action(&ctx, Action::InsertSection);
                        }
                    }
                    11 => {
                        if tool(ui, Glyph::InsertSilence, label, true, tx("Inserisci silenzio in corrispondenza dei localizzatori", "Insert Silence at Locators")) {
                            app.run_action(&ctx, Action::InsertSilence);
                        }
                    }
                    12 => {
                        if tool(ui, Glyph::SetLocators, label, has_sel, tx("Imposta i localizzatori sulle regioni selezionate", "Set the locators to the selected regions")) {
                            app.run_action(&ctx, Action::LocatorsByRegions);
                        }
                    }
                    13 => {
                        if tool(ui, Glyph::Zoom, label, true, tx("Ingrandisci", "Zoom In")) {
                            app.run_action(&ctx, Action::ZoomIn);
                        }
                    }
                    14 => {
                        if tool(ui, Glyph::Colors, label, true, tx("Mostra colori", "Show Colors")) {
                            app.run_action(&ctx, Action::AssignTrackColor);
                        }
                    }
                    _ => {
                        if tool(ui, Glyph::Automation, label, true, label) {
                            app.run_action(&ctx, Action::ShowAutomation);
                        }
                    }
                }
                if GAP_AFTER.contains(&id) {
                    ui.add_space(14.0);
                }
            }
        });
    });
}

/// Gruppo "Valore spostamento" con le frecce.
fn nudge(app: &mut SonoraApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    let (rect, _) = ui.allocate_exact_size(vec2(118.0, 40.0), Sense::hover());
    let row = Rect::from_center_size(pos2(rect.center().x, rect.top() + 13.0), vec2(112.0, 18.0));
    ui.painter().rect_stroke(row, 4.0, Stroke::new(1.0, Color32::from_gray(80)), egui::StrokeKind::Inside);
    let l = ui.interact(Rect::from_min_size(row.min, vec2(18.0, 18.0)), egui::Id::unique("nudge_l"), Sense::click());
    let r = ui.interact(Rect::from_min_size(row.right_top() - vec2(18.0, 0.0), vec2(18.0, 18.0)), egui::Id::unique("nudge_r"), Sense::click());
    ui.painter().text(l.rect.center(), Align2::CENTER_CENTER, "<", FontId::proportional(13.0), theme::TEXT);
    ui.painter().text(r.rect.center(), Align2::CENTER_CENTER, ">", FontId::proportional(13.0), theme::TEXT);
    ui.painter().text(row.center(), Align2::CENTER_CENTER, app.arr.nudge.label(), FontId::proportional(11.0), theme::TEXT);
    ui.painter().text(pos2(rect.center().x, rect.bottom() - 8.0), Align2::CENTER_CENTER, tx("Valore spostamento", "Nudge Value"), FontId::proportional(10.0), theme::TEXT);
    if l.clicked() {
        app.run_action(ctx, Action::NudgeLeft);
    }
    if r.clicked() {
        app.run_action(ctx, Action::NudgeRight);
    }
}

/// Vista ▸ Personalizza barra strumenti…: quali pulsanti mostrare.
pub fn customize_window(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.toolbar_custom {
        return;
    }
    let mut open = true;
    let mut changed = false;
    egui::Window::new(tx("Personalizza barra strumenti", "Customize Toolbar")).open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
        ui.label(tx("Scegli i pulsanti da mostrare nella barra strumenti.", "Choose the buttons to show in the toolbar."));
        ui.separator();
        for (id, it, en) in ITEMS {
            let mut on = !app.editing.toolbar_hidden.contains(&id);
            if crate::theme::check_box(ui, &mut on, tx(it, en)).changed() {
                if on {
                    app.editing.toolbar_hidden.retain(|x| *x != id);
                } else {
                    app.editing.toolbar_hidden.push(id);
                }
                changed = true;
            }
        }
        ui.separator();
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Set predefinito", "Default Set")).clicked() {
                app.editing.toolbar_hidden = vec![15];
                changed = true;
            }
            if crate::theme::btn(ui, tx("Fine", "Done")).clicked() {
                app.toolbar_custom = false;
            }
        });
    });
    if !open {
        app.toolbar_custom = false;
    }
    if changed {
        crate::settings::set_editing(&app.editing);
    }
}

impl SonoraApp {
    /// Suddividi per localizzatori: le regioni selezionate vengono divise ai due localizzatori.
    pub fn split_by_locators(&mut self) {
        let (a, b) = (self.project.loop_start, self.project.loop_end);
        let ids = self.selected_region_ids();
        let mut inner = Vec::new();
        for id in ids {
            let mut cur = id;
            if let Some(n) = self.project.split_region(cur, a) {
                cur = n;
            }
            let t = self.track_of_region(cur);
            self.project.split_region(cur, b);
            if let Some(t) = t {
                inner.push((t, cur));
            }
        }
        self.clear_region_selection();
        if let Some(&(t, r)) = inner.first() {
            self.select_region(t, r);
            self.region_sel = inner.iter().map(|x| x.1).collect();
        }
    }

    /// Sposta in corrispondenza della testina: la prima regione selezionata inizia alla testina.
    pub fn move_selection_to_playhead(&mut self) {
        let ids = self.selected_region_ids();
        let Some(first) = ids.iter().filter_map(|&r| self.region_ref(r).map(|g| g.start)).min() else { return };
        let pos = self.position().max(0.0) as u64;
        let d = pos as i64 - first as i64;
        for id in ids {
            if let Some(g) = self.region_mut(id) {
                g.start = (g.start as i64 + d).max(0) as u64;
            }
        }
    }
}
