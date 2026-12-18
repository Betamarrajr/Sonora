//! Finestra I/O Labels (Mix → I/O Labels): etichette personalizzate degli ingressi, uscite e bus.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, RichText};
use engine::lang::tx;

pub fn window(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_io_labels {
        return;
    }
    let mut open = true;
    egui::Window::new(tx("Etichette I/O", "I/O Labels"))
        .open(&mut open)
        .default_width(420.0)
        .default_height(360.0)
        .show(ctx, |ui| {
            egui::Panel::top("io_labels_tabs").show(ui, |ui| {
                ui.horizontal(|ui| {
                    crate::theme::sel_value(ui, &mut app.io_labels_tab, 0, tx("Ingressi", "Inputs"));
                    crate::theme::sel_value(ui, &mut app.io_labels_tab, 1, tx("Uscite", "Outputs"));
                    crate::theme::sel_value(ui, &mut app.io_labels_tab, 2, tx("Bus", "Buses"));
                });
            });
            egui::ScrollArea::vertical().show(ui, |ui| {
                match app.io_labels_tab {
                    0 => edit_labels(ui, &mut app.project.io_labels.inputs, 8, tx("Ingresso", "Input")),
                    1 => edit_labels(ui, &mut app.project.io_labels.outputs, 8, tx("Uscita", "Output")),
                    _ => edit_labels(ui, &mut app.project.io_labels.buses, engine::BUSES as u8, tx("Bus", "Bus")),
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Ripristina", "Reset")).clicked() {
                    match app.io_labels_tab {
                        0 => app.project.io_labels.inputs.clear(),
                        1 => app.project.io_labels.outputs.clear(),
                        _ => app.project.io_labels.buses.clear(),
                    }
                }
            });
        });
    if !open {
        app.show_io_labels = false;
    }
}

fn edit_labels(ui: &mut egui::Ui, labels: &mut Vec<(u8, String)>, count: u8, prefix: &str) {
    egui::Grid::new("io_label_grid").num_columns(3).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(RichText::new(tx("Canale", "Channel")).size(10.0).color(theme::TEXT_DIM));
        ui.label(RichText::new(tx("Nome predefinito", "Default Name")).size(10.0).color(theme::TEXT_DIM));
        ui.label(RichText::new(tx("Etichetta utente", "User Label")).size(10.0).color(theme::TEXT_DIM));
        ui.end_row();
        for i in 0..count {
            let default_name = format!("{} {}", prefix, i as u32 + 1);
            ui.label(RichText::new(format!("{}", i as u32 + 1)).monospace());
            ui.label(&default_name);
            let current = labels.iter().find(|(k, _)| *k == i).map(|(_, n)| n.clone()).unwrap_or_default();
            let mut text = current.clone();
            let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(140.0).hint_text(&default_name));
            if r.changed() {
                if text.is_empty() {
                    labels.retain(|(k, _)| *k != i);
                } else if let Some(entry) = labels.iter_mut().find(|(k, _)| *k == i) {
                    entry.1 = text;
                } else {
                    labels.push((i, text));
                }
            }
            ui.end_row();
        }
    });
}
