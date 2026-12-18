//! Finestre dei plug-in come finestre di sistema separate.
//!
//! Le normali `egui::Window` sono limitate al riquadro della finestra principale; per far
//! spostare i pannelli di effetti e strumenti su un altro monitor (come in Logic Pro) si usa una
//! *viewport* separata di eframe. Ogni chiamata disegna la finestra; quando non viene più chiamata
//! la viewport si chiude.

use eframe::egui;

/// Risultato del disegno di una finestra di plug-in.
pub struct Output {
    /// L'utente ha chiesto la chiusura (pulsante di sistema o contenuto).
    pub close: bool,
    /// Azioni richieste dall'intestazione (solo se la finestra ne ha una).
    pub header: Option<crate::pluginwin::HeaderActions>,
    /// Posizione e dimensione esterna della finestra, per riaprirla dov'era.
    pub rect: Option<egui::Rect>,
}

/// Mostra il contenuto di una finestra di plug-in in una viewport separata.
///
/// `id` deve essere stabile per la stessa finestra. `header`, se presente, disegna
/// l'intestazione Logic sopra il contenuto. `add` disegna il contenuto e restituisce
/// `true` se la finestra deve essere chiusa.
pub fn plugin_window(
    ctx: &egui::Context,
    id: egui::ViewportId,
    title: &str,
    size: [f32; 2],
    pos: Option<[f32; 2]>,
    resizable: bool,
    header: Option<&mut crate::pluginwin::HeaderState>,
    add: impl FnOnce(&mut egui::Ui) -> bool,
) -> Output {
    let mut add = Some(add);
    let mut header = header;
    let mut builder = egui::ViewportBuilder::default().with_icon(crate::splash::window_icon())
        .with_title(title)
        .with_inner_size(size)
        .with_min_inner_size([220.0, 120.0])
        .with_resizable(resizable);
    if let Some(p) = pos {
        builder = builder.with_position(p);
    }
    ctx.show_viewport_immediate(id, builder, |ui, _class| {
        let mut close = false;
        let mut actions = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(crate::theme::PANEL))
            .show(ui, |ui| {
                if let Some(h) = header.take() {
                    actions = Some(crate::pluginwin::header(ui, h));
                }
                egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                    if let Some(add) = add.take() {
                        if add(ui) {
                            close = true;
                        }
                    }
                });
            });
        if ui.input(|i| i.viewport().close_requested()) {
            close = true;
        }
        let rect = ui.input(|i| i.viewport().outer_rect);
        Output { close, header: actions, rect }
    })
}
