//! Finestra Channel EQ (8 bande) e curva della miniatura EQ dei canali del mixer.

use eframe::egui::{self, Color32, Rect, Stroke, pos2};
use engine::chaneq::{self, ChannelEq};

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
