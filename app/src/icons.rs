//! Icone delle tracce: disegni vettoriali originali di Sonora (nessuna immagine di Apple).
//! L'icona 0 è automatica (dipende dal tipo di traccia).

use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use engine::lang::tx;

/// Nomi delle icone, nello stesso ordine degli indici (1 = prima).
pub fn names() -> [&'static str; 24] {
    [
        tx("Tastiera", "Keyboard"),
        tx("Sintetizzatore", "Synthesizer"),
        tx("Organo", "Organ"),
        tx("Batteria", "Drum Kit"),
        tx("Drum machine", "Drum Machine"),
        tx("Basso", "Bass"),
        tx("Chitarra elettrica", "Electric Guitar"),
        tx("Chitarra acustica", "Acoustic Guitar"),
        tx("Voce", "Vocals"),
        tx("Archi", "Strings"),
        tx("Ottoni", "Brass"),
        tx("Legni", "Woodwinds"),
        tx("Percussioni", "Percussion"),
        tx("Forma d'onda", "Waveform"),
        tx("Altoparlante", "Speaker"),
        tx("Cuffie", "Headphones"),
        tx("MIDI", "MIDI"),
        tx("Cartella", "Folder"),
        tx("Nota", "Note"),
        tx("Orchestra", "Orchestra"),
        tx("Campane", "Bells"),
        tx("Effetti", "Effects"),
        tx("Loop", "Loop"),
        tx("Campionatore", "Sampler"),
    ]
}

pub const COUNT: u16 = 24;

/// Icona da mostrare per una traccia (l'automatica secondo il tipo).
pub fn icon_of(t: &engine::Track) -> u16 {
    if t.icon > 0 {
        return t.icon;
    }
    if t.stack.is_some() || t.folder {
        return 18;
    }
    match &t.instrument {
        engine::Instrument::Synth(_) => 2,
        engine::Instrument::Drums(_) => 4,
        engine::Instrument::Plugin(_) => 1,
        engine::Instrument::Audio(_) => 14,
        engine::Instrument::Aux => 15,
        engine::Instrument::SessionPlayer(_) => 4,
    }
}

/// Icona nell'intestazione della traccia. Forma d'onda (traccia audio) come in Logic: riquadro
/// blu 28×22 con angoli r 4 e forma d'onda scura al centro (PNG base_finestra_principale:
/// #1362ba con la traccia selezionata; 3tracce_regione_drummer_selezionata_focus_tracce:
/// #59a8ff con la traccia non selezionata). Le altre icone restano quelle di Sonora.
pub fn paint_track(p: &Painter, r: Rect, icon: u16, fg: Color32, selected: bool, off: bool) {
    if icon != 14 {
        paint(p, r, icon, fg);
        return;
    }
    let tile = Rect::from_center_size(r.center(), vec2(28.0, 22.0));
    let (fill, wave) = if off {
        (Color32::from_rgb(0x3b, 0x4d, 0x63), Color32::from_gray(0x5a))
    } else if selected {
        // Logic 13: l'icona resta #59a8ff anche sulla traccia selezionata (PNG 2560x1396).
        (Color32::from_rgb(0x59, 0xa8, 0xff), Color32::from_rgb(0x46, 0x5a, 0x70))
    } else {
        (Color32::from_rgb(0x59, 0xa8, 0xff), Color32::from_rgb(0x57, 0x5b, 0x5e))
    };
    paint_tile(p, tile.center(), fill, wave);
}

/// Riquadro 28×22 r 4 con la forma d'onda: icona della traccia audio e dei canali Stereo Out e
/// Master nel mixer (PNG base_mixer_1440x900: #1362ba, #ff52da, #b078ff a x 375/442/509, y 561).
pub fn paint_tile(p: &Painter, center: Pos2, fill: Color32, wave: Color32) {
    let tile = Rect::from_center_size(center, vec2(28.0, 22.0));
    let tile = Rect::from_min_size(tile.min.round(), tile.size());
    p.rect_filled(tile, egui::CornerRadius::same(4), fill);
    // Bordo inferiore leggermente più scuro (PNG: #3568a0 sotto #1362ba).
    p.line_segment([pos2(tile.left() + 3.0, tile.bottom() - 0.5), pos2(tile.right() - 3.0, tile.bottom() - 0.5)], Stroke::new(1.0, fill.gamma_multiply(0.8)));
    wave_glyph(p, tile.min, wave);
}

/// Forma d'onda dell'icona audio, ridisegnata dalle misure del PNG (base_finestra_principale,
/// intestazione a x 270, y 183): sei barre sottili (alte 5/10/15/9/11/5 pt) su colonne intere del
/// riquadro, con la copertura misurata colonna per colonna (le colonne a metà fanno da bordo).
/// `tl` = angolo in alto a sinistra del riquadro 28×22 (arrotondato al pixel).
fn wave_glyph(p: &Painter, tl: Pos2, col: Color32) {
    // (colonna, prima riga, ultima riga, copertura)
    const C: [(f32, f32, f32, f32); 14] = [
        (7.0, 9.0, 12.0, 0.41), (8.0, 8.0, 12.0, 0.89), (9.0, 9.0, 12.0, 0.37),
        (10.0, 6.0, 15.0, 0.9), (11.0, 6.0, 14.0, 0.49),
        (12.0, 3.0, 17.0, 0.75), (13.0, 3.0, 17.0, 0.73),
        (14.0, 7.0, 13.0, 0.41), (15.0, 6.0, 14.0, 0.94), (16.0, 7.0, 13.0, 0.3),
        (17.0, 5.0, 15.0, 0.97), (18.0, 5.0, 15.0, 0.46),
        (19.0, 8.0, 12.0, 0.75), (20.0, 8.0, 12.0, 0.73),
    ];
    for (x, y0, y1, a) in C {
        p.rect_filled(Rect::from_min_max(tl + vec2(x, y0), tl + vec2(x + 1.0, y1 + 1.0)), 0.0, col.gamma_multiply(a));
    }
}

/// Disegna l'icona `icon` nel riquadro (quadrato) con il colore indicato.
pub fn paint(p: &Painter, r: Rect, icon: u16, fg: Color32) {
    let s = r.width().min(r.height());
    let r = Rect::from_center_size(r.center(), vec2(s, s));
    p.rect_filled(r, egui::CornerRadius::same((s * 0.18) as u8), Color32::from_rgb(0x2a, 0x2b, 0x30));
    let c = r.center();
    let u = s / 24.0;
    let st = Stroke::new((1.4 * u).max(1.0), fg);
    let thin = Stroke::new((1.0 * u).max(0.8), fg);
    let at = |x: f32, y: f32| -> Pos2 { pos2(c.x + x * u, c.y + y * u) };
    let rr = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(at(x0, y0), at(x1, y1));
    match icon {
        1 => {
            // Tastiera: tasti bianchi e neri.
            p.rect_stroke(rr(-9.0, -5.0, 9.0, 6.0), 1.0, st, egui::StrokeKind::Middle);
            for k in 1..6 {
                let x = -9.0 + k as f32 * 3.0;
                p.line_segment([at(x, -5.0), at(x, 6.0)], thin);
            }
            for k in [1.0, 2.0, 4.0, 5.0] {
                let x = -9.0 + k * 3.0;
                p.rect_filled(rr(x - 0.9, -5.0, x + 0.9, 1.0), 0.0, fg);
            }
        }
        2 => {
            // Sintetizzatore: onda a dente di sega e manopole.
            p.rect_stroke(rr(-9.0, -6.0, 9.0, 7.0), 1.5, st, egui::StrokeKind::Middle);
            p.add(Shape::line(vec![at(-7.0, 1.0), at(-3.0, -4.0), at(-3.0, 1.0), at(1.0, -4.0), at(1.0, 1.0), at(5.0, -4.0), at(5.0, 1.0)], thin));
            for x in [-5.0, 0.0, 5.0] {
                p.circle_filled(at(x, 4.5), 1.2 * u, fg);
            }
        }
        3 => {
            // Organo: canne.
            for (k, h) in [9.0, 6.0, 8.0, 5.0, 7.0].iter().enumerate() {
                let x = -7.0 + k as f32 * 3.5;
                p.rect_stroke(rr(x - 1.1, 7.0 - h - 2.0, x + 1.1, 7.0), 0.5, thin, egui::StrokeKind::Middle);
            }
            p.line_segment([at(-9.0, 7.5), at(9.0, 7.5)], st);
        }
        4 => {
            // Batteria: cassa, rullante e piatto.
            p.circle_stroke(at(0.0, 3.0), 5.0 * u, st);
            p.circle_stroke(at(0.0, 3.0), 1.5 * u, thin);
            p.rect_stroke(rr(-10.0, -3.0, -5.5, 0.0), 1.0, thin, egui::StrokeKind::Middle);
            p.line_segment([at(5.0, -6.5), at(10.0, -5.0)], st);
            p.line_segment([at(7.5, -5.7), at(7.5, 0.0)], thin);
        }
        5 => {
            // Drum machine: griglia di pad.
            for row in 0..3 {
                for col in 0..3 {
                    let x = -7.5 + col as f32 * 5.5;
                    let y = -7.5 + row as f32 * 5.5;
                    let f = if (row + col) % 2 == 0 { fg } else { fg.gamma_multiply(0.45) };
                    p.rect_filled(rr(x, y, x + 4.0, y + 4.0), 1.0, f);
                }
            }
        }
        6 | 7 | 8 => {
            // Chitarre e basso: corpo, manico e paletta.
            let body = if icon == 8 { 5.0 } else { 4.2 };
            p.circle_stroke(at(-3.5, 4.0), body * u, st);
            if icon == 8 {
                p.circle_stroke(at(-3.5, 4.0), 1.5 * u, thin);
            } else {
                p.circle_filled(at(-3.5, 4.0), 1.0 * u, fg);
            }
            p.line_segment([at(-1.0, 1.0), at(7.5, -7.5)], st);
            let n = if icon == 6 { 4 } else { 6 };
            for k in 0..n {
                let t = k as f32 / (n - 1) as f32;
                p.line_segment([at(6.5 + t * 2.0, -9.0 + t * 1.0), at(7.0 + t * 2.0, -8.0 + t * 1.0)], thin);
            }
        }
        9 => {
            // Microfono.
            p.rect_stroke(rr(-3.0, -9.0, 3.0, 2.0), 3.0 * u, st, egui::StrokeKind::Middle);
            p.add(Shape::line(vec![at(-5.5, -1.0), at(-5.0, 2.5), at(-2.5, 4.5), at(2.5, 4.5), at(5.0, 2.5), at(5.5, -1.0)], thin));
            p.line_segment([at(0.0, 4.5), at(0.0, 8.0)], st);
            p.line_segment([at(-3.5, 8.5), at(3.5, 8.5)], st);
        }
        10 => {
            // Archi: violino con archetto.
            p.add(Shape::closed_line(
                vec![at(-2.0, -8.0), at(2.0, -8.0), at(2.0, -6.0), at(4.0, -3.0), at(2.5, 0.0), at(4.5, 4.0), at(2.0, 8.0), at(-2.0, 8.0), at(-4.5, 4.0), at(-2.5, 0.0), at(-4.0, -3.0), at(-2.0, -6.0)],
                st,
            ));
            p.line_segment([at(-8.0, 7.0), at(8.0, -7.0)], thin);
        }
        11 => {
            // Ottoni: tromba.
            p.line_segment([at(-9.0, 0.0), at(3.0, 0.0)], st);
            p.add(Shape::convex_polygon(vec![at(3.0, -1.0), at(9.0, -5.0), at(9.0, 5.0), at(3.0, 1.0)], Color32::TRANSPARENT, st));
            for x in [-4.0, -1.5, 1.0] {
                p.line_segment([at(x, 0.0), at(x, -3.5)], thin);
            }
        }
        12 => {
            // Legni: clarinetto con fori.
            p.line_segment([at(-8.0, 8.0), at(6.0, -6.0)], Stroke::new(3.0 * u, fg));
            p.add(Shape::convex_polygon(vec![at(-8.5, 5.0), at(-5.0, 8.5), at(-9.5, 9.5)], fg, Stroke::NONE));
            for k in 0..4 {
                let t = k as f32 * 2.8;
                p.circle_filled(at(-3.0 + t, 3.0 - t), 0.8 * u, Color32::from_rgb(0x2a, 0x2b, 0x30));
            }
        }
        13 => {
            // Percussioni: tamburello.
            p.circle_stroke(at(0.0, 0.0), 7.0 * u, st);
            for k in 0..6 {
                let a = k as f32 * std::f32::consts::TAU / 6.0;
                p.circle_filled(at(a.cos() * 7.0, a.sin() * 7.0), 1.4 * u, fg);
            }
        }
        14 => {
            // Forma d'onda.
            let pts: Vec<Pos2> = (0..=36)
                .map(|k| {
                    let x = -9.0 + k as f32 * 0.5;
                    let env = (1.0 - ((x + 2.0) / 9.0).powi(2)).max(0.1);
                    at(x, (k as f32 * 1.7).sin() * 7.0 * env)
                })
                .collect();
            p.add(Shape::line(pts, thin));
        }
        15 => {
            // Altoparlante.
            p.rect_stroke(rr(-7.0, -9.0, 7.0, 9.0), 1.5, st, egui::StrokeKind::Middle);
            p.circle_stroke(at(0.0, 3.0), 4.0 * u, st);
            p.circle_stroke(at(0.0, -5.0), 1.6 * u, thin);
        }
        16 => {
            // Cuffie.
            p.add(Shape::line(
                (0..=16)
                    .map(|k| {
                        let a = std::f32::consts::PI + k as f32 / 16.0 * std::f32::consts::PI;
                        at(a.cos() * 7.5, a.sin() * 7.5 + 2.0)
                    })
                    .collect(),
                st,
            ));
            p.rect_filled(rr(-9.5, 1.0, -5.5, 8.0), 1.5, fg);
            p.rect_filled(rr(5.5, 1.0, 9.5, 8.0), 1.5, fg);
        }
        17 => {
            // Connettore MIDI (5 poli).
            p.circle_stroke(at(0.0, 0.0), 8.0 * u, st);
            for k in 0..5 {
                let a = std::f32::consts::PI + k as f32 * std::f32::consts::PI / 4.0;
                p.circle_filled(at(a.cos() * 4.5, -a.sin() * 4.5), 1.1 * u, fg);
            }
            p.rect_filled(rr(-1.5, 6.0, 1.5, 8.0), 0.0, fg);
        }
        18 => {
            // Cartella.
            p.add(Shape::convex_polygon(vec![at(-9.0, -6.0), at(-3.0, -6.0), at(-1.5, -4.0), at(9.0, -4.0), at(9.0, 7.0), at(-9.0, 7.0)], Color32::TRANSPARENT, st));
            p.line_segment([at(-9.0, -2.0), at(9.0, -2.0)], thin);
        }
        19 => {
            // Nota musicale.
            p.circle_filled(at(-3.0, 5.0), 3.0 * u, fg);
            p.line_segment([at(-0.3, 5.0), at(-0.3, -8.0)], st);
            p.add(Shape::line(vec![at(-0.3, -8.0), at(4.0, -5.0), at(5.0, -1.5)], st));
        }
        20 => {
            // Orchestra: leggii in file.
            for (k, y) in [-5.0, 0.0, 5.0].iter().enumerate() {
                let w = 4.0 + k as f32 * 2.5;
                p.add(Shape::line(
                    (0..=10)
                        .map(|j| {
                            let x = -w + j as f32 * (2.0 * w / 10.0);
                            at(x, y + (x / w).powi(2) * 2.0)
                        })
                        .collect(),
                    st,
                ));
            }
        }
        21 => {
            // Campane / mallets: barre di lunghezza decrescente.
            for k in 0..5 {
                let x = -8.0 + k as f32 * 4.0;
                let h = 7.0 - k as f32 * 1.2;
                p.rect_filled(rr(x - 1.2, -h, x + 1.2, h), 0.8, fg);
            }
        }
        22 => {
            // Effetti: scintilla.
            p.add(Shape::convex_polygon(vec![at(0.0, -9.0), at(2.0, -2.0), at(9.0, 0.0), at(2.0, 2.0), at(0.0, 9.0), at(-2.0, 2.0), at(-9.0, 0.0), at(-2.0, -2.0)], fg, Stroke::NONE));
        }
        23 => {
            // Loop: frecce circolari.
            p.add(Shape::line(
                (0..=20)
                    .map(|k| {
                        let a = 0.3 + k as f32 / 20.0 * 5.5;
                        at(a.cos() * 7.0, a.sin() * 7.0)
                    })
                    .collect(),
                st,
            ));
            p.add(Shape::convex_polygon(vec![at(7.5, -3.5), at(4.0, 0.0), at(9.5, 1.0)], fg, Stroke::NONE));
        }
        _ => {
            // Campionatore: forma d'onda in un riquadro con tasti.
            p.rect_stroke(rr(-9.0, -7.0, 9.0, 7.0), 1.5, st, egui::StrokeKind::Middle);
            p.add(Shape::line(
                (0..=24)
                    .map(|k| {
                        let x = -7.0 + k as f32 * 0.58;
                        at(x, -2.0 + (k as f32 * 1.9).sin() * 2.5)
                    })
                    .collect(),
                thin,
            ));
            for k in 0..5 {
                let x = -7.0 + k as f32 * 3.5;
                p.rect_stroke(rr(x, 3.0, x + 3.0, 6.0), 0.0, thin, egui::StrokeKind::Middle);
            }
        }
    }
}

/// Tavolozza delle icone: restituisce l'icona scelta (0 = automatica).
pub fn palette(ui: &mut egui::Ui, current: u16, fg: Color32) -> Option<u16> {
    let mut out = None;
    if crate::theme::sel_label(ui, current == 0, tx("Automatica", "Automatic")).clicked() {
        out = Some(0);
    }
    let names = names();
    egui::Grid::new("icon_palette").spacing(vec2(4.0, 4.0)).show(ui, |ui| {
        for i in 1..=COUNT {
            let (r, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), egui::Sense::click());
            if current == i {
                ui.painter().rect_stroke(r.expand(1.0), 4.0, Stroke::new(2.0, crate::theme::ACCENT), egui::StrokeKind::Outside);
            }
            paint(ui.painter(), r, i, if resp.hovered() { Color32::WHITE } else { fg });
            if resp.on_hover_text(names[(i - 1) as usize]).clicked() {
                out = Some(i);
            }
            if i % 6 == 0 {
                ui.end_row();
            }
        }
    });
    out
}
