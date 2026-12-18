//! Finestra Channel EQ (8 bande) e curva della miniatura EQ dei canali del mixer.

use crate::theme;
use eframe::egui::{self, Color32, Rect, RichText, Stroke, pos2};
use engine::chaneq::{self, BandKind, ChannelEq};
use engine::lang::tx;

const SR: f32 = 48000.0;
const COLORS: [Color32; 8] = [
    Color32::from_rgb(0xe8, 0x5a, 0x5a),
    Color32::from_rgb(0xe8, 0x9a, 0x3a),
    Color32::from_rgb(0xe8, 0xd0, 0x3a),
    Color32::from_rgb(0x7a, 0xd0, 0x4a),
    Color32::from_rgb(0x3a, 0xc8, 0xb0),
    Color32::from_rgb(0x4a, 0x9e, 0xff),
    Color32::from_rgb(0x9a, 0x6a, 0xf0),
    Color32::from_rgb(0xd0, 0x6a, 0xd0),
];

/// Punti della curva di risposta nel rettangolo (±`range` dB).
pub fn curve(rect: Rect, eq: &ChannelEq, range: f32, n: usize) -> Vec<egui::Pos2> {
    (0..=n)
        .map(|k| {
            let x = k as f32 / n as f32;
            let db = eq.response_db(chaneq::norm_freq(x), SR);
            pos2(rect.left() + x * rect.width(), rect.center().y - db.clamp(-range, range) / range * rect.height() * 0.45)
        })
        .collect()
}

/// Colore della banda `k` (condiviso con le finestre degli Effetti di Sonora).
pub fn band_color(k: usize) -> Color32 {
    COLORS[k % COLORS.len()]
}

/// Curva nella miniatura EQ del channel strip.
pub fn thumb_curve(p: &egui::Painter, rect: Rect, fx: &engine::FxSettings) {    let eq = fx.eq();
    let flat = eq.bands.iter().all(|b| !b.on || (!chaneq::is_cut(b.kind) && b.gain.abs() < 0.01));
    let col = if flat || !fx.eq_on { Color32::from_gray(90) } else { Color32::from_rgb(0x6c, 0xc8, 0xe8) };
    p.add(egui::Shape::line(curve(rect.shrink2(egui::vec2(2.0, 0.0)), &eq, 18.0, 48), Stroke::new(1.3, col)));
}

fn kind_label(k: BandKind) -> &'static str {
    match k {
        BandKind::LowCut => tx("Taglio basso", "Low Cut"),
        BandKind::LowShelf => tx("Shelf basso", "Low Shelf"),
        BandKind::Peak => tx("Campana", "Peak"),
        BandKind::HighShelf => tx("Shelf alto", "High Shelf"),
        BandKind::HighCut => tx("Taglio alto", "High Cut"),
    }
}

/// Contenuto della finestra Channel EQ (vista Editor): grafico e parametri delle bande.
pub fn body(ui: &mut egui::Ui, eq: &mut ChannelEq, on: &mut bool) {
        ui.horizontal(|ui| {
            crate::theme::check_box(ui, on, tx("Attivo", "On"));
            if crate::theme::btn(ui, tx("Reimposta", "Reset")).clicked() {
                *eq = ChannelEq::default();
                for b in eq.bands.iter_mut() {
                    b.gain = if chaneq::is_cut(b.kind) { b.gain } else { 0.0 };
                }
            }
        });
        // Grafico: griglia, curve delle bande e curva totale; i punti si trascinano (frequenza e guadagno).
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 200.0), egui::Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 3.0, theme::LCD_BG);
        for f in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0] {
            let x = rect.left() + chaneq::freq_norm(f) * rect.width();
            p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, theme::GRID));
            p.text(pos2(x + 2.0, rect.bottom() - 10.0), egui::Align2::LEFT_CENTER, if f >= 1000.0 { format!("{}k", f / 1000.0) } else { format!("{f}") }, egui::FontId::proportional(9.0), theme::TEXT_DIM);
        }
        for db in [-12.0f32, 0.0, 12.0] {
            let y = rect.center().y - db / 24.0 * rect.height() * 0.45;
            p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0, if db == 0.0 { theme::GRID_BAR } else { theme::GRID }));
        }
        for (k, b) in eq.bands.iter().enumerate() {
            if !b.on {
                continue;
            }
            let single = ChannelEq { bands: vec![b.clone()], master_db: 0.0, ..Default::default() };
            p.add(egui::Shape::line(curve(rect, &single, 24.0, 96), Stroke::new(1.0, COLORS[k].gamma_multiply(0.5))));
        }
        p.add(egui::Shape::line(curve(rect, &eq, 24.0, 160), Stroke::new(2.0, if *on { Color32::WHITE } else { Color32::GRAY })));
        for k in 0..eq.bands.len() {
            let b = eq.bands[k].clone();
            let x = rect.left() + chaneq::freq_norm(b.freq) * rect.width();
            let y = if chaneq::is_cut(b.kind) { rect.center().y } else { rect.center().y - b.gain.clamp(-24.0, 24.0) / 24.0 * rect.height() * 0.45 };
            let pt = egui::Rect::from_center_size(pos2(x, y), egui::vec2(12.0, 12.0));
            let r = ui.interact(pt, ui.scope_id().with(("eqpt", k)), egui::Sense::drag());
            p.circle_filled(pt.center(), 5.0, if b.on { COLORS[k] } else { Color32::DARK_GRAY });
            if r.dragged() {
                let d = r.drag_delta();
                let bm = &mut eq.bands[k];
                bm.freq = chaneq::norm_freq(chaneq::freq_norm(bm.freq) + d.x / rect.width());
                if !chaneq::is_cut(bm.kind) {
                    bm.gain = (bm.gain - d.y / (rect.height() * 0.45) * 24.0).clamp(-24.0, 24.0);
                }
                bm.on = true;
            }
        }
        // Parametri delle bande.
        egui::Grid::new("ceqgrid").num_columns(9).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label("");
            for k in 0..8 {
                ui.label(RichText::new(format!("{}", k + 1)).color(COLORS[k]).strong());
            }
            ui.end_row();
            ui.label(tx("Attiva", "On"));
            for b in eq.bands.iter_mut() {
                crate::theme::check_box(ui, &mut b.on, "");
            }
            ui.end_row();
            ui.label(tx("Tipo", "Type"));
            for (k, b) in eq.bands.iter_mut().enumerate() {
                egui::ComboBox::from_id_salt(("ceqk", k)).width(72.0).selected_text(kind_label(b.kind)).show_ui(ui, |ui| {
                    for kind in [BandKind::LowCut, BandKind::LowShelf, BandKind::Peak, BandKind::HighShelf, BandKind::HighCut] {
                        if crate::theme::sel_value(ui, &mut b.kind, kind, kind_label(kind)).changed() && chaneq::is_cut(kind) {
                            b.gain = 12.0;
                        }
                    }
                });
            }
            ui.end_row();
            ui.label(tx("Frequenza", "Frequency"));
            for b in eq.bands.iter_mut() {
                ui.add(egui::DragValue::new(&mut b.freq).range(20.0..=20000.0).speed(5.0).suffix(" Hz").max_decimals(0));
            }
            ui.end_row();
            ui.label(tx("Guadagno/Pendenza", "Gain/Slope"));
            for (k, b) in eq.bands.iter_mut().enumerate() {
                if chaneq::is_cut(b.kind) {
                    egui::ComboBox::from_id_salt(("ceqs", k)).width(72.0).selected_text(format!("{:.0} dB/Oct", b.gain)).show_ui(ui, |ui| {
                        for s in chaneq::SLOPES {
                            crate::theme::sel_value(ui, &mut b.gain, s, format!("{s:.0} dB/Oct"));
                        }
                    });
                } else {
                    ui.add(egui::DragValue::new(&mut b.gain).range(-24.0..=24.0).speed(0.1).suffix(" dB").max_decimals(1));
                }
            }
            ui.end_row();
            ui.label("Q");
            for b in eq.bands.iter_mut() {
                ui.add(egui::DragValue::new(&mut b.q).range(0.1..=100.0).speed(0.01).max_decimals(2));
            }
            ui.end_row();
        });
}

/// Vista Controlli del Channel EQ: elenco delle bande con i valori, come la vista
/// generica dei plug-in di Logic.
pub fn controls(ui: &mut egui::Ui, eq: &mut ChannelEq, on: &mut bool) {
    ui.horizontal(|ui| {
        crate::theme::check_box(ui, on, tx("Attivo", "On"));
    });
    ui.separator();
    egui::Grid::new("ceqctl").num_columns(5).spacing([12.0, 5.0]).show(ui, |ui| {
        for h in [tx("Banda", "Band"), tx("Attiva", "On"), tx("Frequenza", "Frequency"), tx("Guadagno/Pendenza", "Gain/Slope"), "Q"] {
            ui.label(RichText::new(h).size(10.0).color(theme::TEXT_DIM));
        }
        ui.end_row();
        for (k, b) in eq.bands.iter_mut().enumerate() {
            ui.label(RichText::new(format!("{}", k + 1)).color(COLORS[k]).strong());
            crate::theme::check_box(ui, &mut b.on, "");
            ui.add(egui::DragValue::new(&mut b.freq).range(20.0..=20000.0).speed(5.0).suffix(" Hz").max_decimals(0));
            if chaneq::is_cut(b.kind) {
                ui.add(egui::DragValue::new(&mut b.gain).range(6.0..=48.0).speed(1.0).suffix(" dB/Oct").max_decimals(0));
            } else {
                ui.add(egui::DragValue::new(&mut b.gain).range(-24.0..=24.0).speed(0.1).suffix(" dB").max_decimals(1));
            }
            ui.add(egui::DragValue::new(&mut b.q).range(0.1..=100.0).speed(0.01).max_decimals(2));
            ui.end_row();
        }
    });
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(tx("Guadagno generale", "Master Gain"));
        ui.add(egui::DragValue::new(&mut eq.master_db).range(-24.0..=24.0).speed(0.1).suffix(" dB").max_decimals(1));
    });
}
