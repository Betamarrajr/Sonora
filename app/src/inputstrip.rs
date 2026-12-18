//! Strisce d'ingresso del mixer (vista Tutto, filtro Ingresso): una per coppia di ingressi
//! dell'interfaccia audio, con misuratore, fader, pan, mute e monitoraggio verso lo Stereo Out.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, Color32, Ui};
use engine::lang::tx;

pub fn strip_ui(app: &mut SonoraApp, ui: &mut Ui, k: usize, height: f32, top: f32) {
    let mut s = crate::ctlsurf::input_strip(app, k);
    let ch = app.audio.input_channels.min(engine::MAX_INPUTS);
    let a = k * 2;
    let b = if s.stereo { (a + 1).min(ch.saturating_sub(1)) } else { a };
    let meter = (app.audio.shared.input_meter(a), app.audio.shared.input_meter(b));
    crate::mixer::sec_mark(app, ui, crate::mixer::SEC_INPUT);
    let fmt = if s.stereo { tx("Stereo", "Stereo") } else { "Mono" };
    if ui.add_sized([crate::mixer::inner_w(), 12.0], crate::theme::btnw(ui, egui::RichText::new(fmt).size(10.0))).on_hover_text(tx("Formato d'ingresso (clic per cambiare)", "Input format (click to change)")).clicked() {
        s.stereo = !s.stereo;
    }
    crate::mixer::sec_mark(app, ui, crate::mixer::SEC_PAN);
    crate::widgets::knob(ui, &mut s.pan, -1.0, 1.0, 0.0, 20.0, theme::ACCENT, true);
    let used = crate::mixer::align_fader(app, ui, top);
    let fh = crate::mixer::fader_h(height, used);
    crate::mixer::fader(ui, &mut s.volume_db, meter, fh, false);
    crate::mixer::blank_row(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        crate::mixer::strip_toggle(ui, &mut s.mute, "M", theme::MUTE, tx("Muto", "Mute"));
        crate::mixer::strip_toggle(ui, &mut s.monitor, "I", Color32::from_rgb(0xe8, 0xa8, 0x3a), tx("Monitoraggio dell'ingresso", "Input Monitoring"));
    });
    crate::mixer::name_label(ui, &engine::inputs::name(k, s.stereo), Color32::from_rgb(0xb8, 0xb8, 0xc8));
    if s != crate::ctlsurf::input_strip(app, k) {
        *crate::ctlsurf::input_strip_mut(app, k) = s;
    }
}
