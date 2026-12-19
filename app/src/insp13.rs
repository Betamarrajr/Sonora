//! Inspector unificato di Logic 13 (sessione 24): intestazioni «Regione:»/«Valori di default per la
//! regione:»/«Traccia:» con la freccia a destra, riquadri arrotondati #1c1c1c con i sottogruppi
//! Generali, Quantizza, Altro, Dissolvenze e Dettagli apribili e chiudibili, righe da 29–30 pt con
//! il divisorio #292929.
//!
//! Misure dall'AX `inspector_regione_MIDI_2560x1396_IT.json` e `base_principale_2560x1396_IT.json`
//! e dai PNG: intestazione alta 40 (testo a x 12, freccia nel pulsante 193…235), riquadro 8…226
//! (raggio 10), titoli dei sottogruppi alti 18 a x 15 (annidati a x 26) in grigio #a3a3a3, righe a x
//! 15…220 (annidate 26…220) con etichetta #dcdcdc e valore allineato a destra.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, Ui, pos2, vec2};

pub const HEAD_H: f32 = 40.0;
pub const BOX_BG: Color32 = Color32::from_rgb(0x1c, 0x1c, 0x1c);
pub const ROW_SEP: Color32 = Color32::from_rgb(0x29, 0x29, 0x29);
pub const GROUP_SEP: Color32 = Color32::from_rgb(0x33, 0x32, 0x32);
pub const LABEL: Color32 = Color32::from_rgb(0xdc, 0xdc, 0xdc);
pub const GROUP_TITLE: Color32 = Color32::from_rgb(0xa3, 0xa3, 0xa3);
pub const ROW_H: f32 = 29.5;

fn bold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("bold".into()))
}

/// Intestazione di Logic 13: «Etichetta:» in grassetto bianco, valore normale #d0d0d0 accorciato,
/// freccia a destra (⌄ aperta, › chiusa). Restituisce se è aperta.
pub fn header(ui: &mut Ui, key: &str, label: &str, value: &str, default_open: bool) -> bool {
    let id = egui::Id::unique(("insp13_hdr", key));
    let mut open: bool = ui.data_mut(|d| d.get_persisted(id)).unwrap_or(default_open);
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, HEAD_H), Sense::click());
    if resp.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_persisted(id, open));
    }
    let p = ui.painter();
    p.rect_filled(rect, 0.0, crate::theme::PANEL);
    let y = rect.top() + 20.0;
    // Etichetta lunga («Valori di default per la regione:»): si accorcia con «…» e il valore resta
    // visibile (PNG: «Valori di default per la reg… A»).
    let lchars: Vec<char> = label.chars().collect();
    let mut lshown = label.to_string();
    let mut lk = lchars.len();
    while p.layout_no_wrap(lshown.clone(), bold(13.0), Color32::WHITE).size().x > 168.0 && lk > 3 {
        lk -= 1;
        lshown = format!("{}…", lchars[..lk].iter().collect::<String>().trim_end());
    }
    let lg = p.layout_no_wrap(lshown, bold(13.0), Color32::WHITE);
    let lw = lg.size().x;
    p.galley(pos2(rect.left() + 12.0, y - lg.size().y / 2.0), lg, Color32::WHITE);
    let vx = rect.left() + 12.0 + lw + 4.0;
    let max_w = rect.left() + 193.0 - vx;
    let vf = FontId::proportional(13.0);
    let chars: Vec<char> = value.chars().collect();
    let mut shown = value.to_string();
    let mut keep = chars.len();
    while p.layout_no_wrap(shown.clone(), vf.clone(), Color32::WHITE).size().x > max_w && keep > 2 {
        keep -= 1;
        shown = format!("{}…", chars[..keep].iter().collect::<String>());
    }
    p.text(pos2(vx, y), Align2::LEFT_CENTER, shown, vf, Color32::from_gray(0xd0));
    let g = if open { crate::widgets::Glyph::ChevronDown } else { crate::widgets::Glyph::ChevronRight };
    crate::widgets::paint_glyph(p, pos2(rect.left() + 213.0, y), g, Color32::from_gray(0xd0));
    open
}

/// Riquadro arrotondato (8…226) che contiene i sottogruppi.
pub fn boxed<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(BOX_BG)
        .corner_radius(CornerRadius::same(10))
        .outer_margin(egui::Margin { left: 8, right: 9, top: 0, bottom: 10 })
        .inner_margin(egui::Margin { left: 7, right: 6, top: 3, bottom: 4 })
        .show(ui, |ui| {
            ui.set_width(205.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui)
        })
        .inner
}

/// Titolo di un sottogruppo (Generali, Quantizza, Altro, Dissolvenze, Dettagli): grigio, freccia
/// a destra; `nested` = sottogruppo «Altro» rientrato di 11 pt. Divisorio sopra se non è il primo.
pub fn group(ui: &mut Ui, key: &str, title: &str, default_open: bool, nested: bool, first: bool) -> bool {
    let id = egui::Id::unique(("insp13_grp", key));
    let mut open: bool = ui.data_mut(|d| d.get_persisted(id)).unwrap_or(default_open);
    let w = ui.available_width();
    let top_gap = if first { 4.0 } else { 6.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 18.0 + top_gap + 6.0), Sense::click());
    if resp.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_persisted(id, open));
    }
    let p = ui.painter();
    let x0 = rect.left() + if nested { 11.0 } else { 0.0 };
    if !first {
        p.line_segment([pos2(x0, rect.top() + 0.5), pos2(rect.right(), rect.top() + 0.5)], Stroke::new(1.0, GROUP_SEP));
    }
    let y = rect.top() + top_gap + 9.0;
    p.text(pos2(x0, y), Align2::LEFT_CENTER, title, FontId::proportional(11.0), GROUP_TITLE);
    let g = if open { crate::widgets::Glyph::ChevronDown } else { crate::widgets::Glyph::ChevronRight };
    crate::widgets::paint_glyph(p, pos2(rect.right() - 6.0, y), g, GROUP_TITLE);
    open
}

/// Riga: etichetta a sinistra (cliccabile, per i menu delle etichette di Logic) e valore allineato
/// a destra; divisorio #292929 sopra. Restituisce la risposta dell'etichetta e il valore di `add`.
pub fn row<R>(ui: &mut Ui, label: &str, nested: bool, add: impl FnOnce(&mut Ui) -> R) -> (egui::Response, R) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, ROW_H), Sense::hover());
    let x0 = rect.left() + if nested { 11.0 } else { 0.0 };
    ui.painter().line_segment([pos2(x0, rect.top() + 0.5), pos2(rect.right(), rect.top() + 0.5)], Stroke::new(1.0, ROW_SEP));
    let font = FontId::proportional(11.5);
    let lw = ui.painter().layout_no_wrap(label.to_string(), font.clone(), LABEL).size().x;
    let lr = Rect::from_min_size(pos2(x0, rect.top()), vec2(lw.min(rect.width() * 0.6), rect.height()));
    let lresp = ui.interact(lr, ui.scope_id().with(("insp13_lab", label, rect.top() as i32)), Sense::click());
    ui.painter().with_clip_rect(lr).text(pos2(x0, rect.center().y), Align2::LEFT_CENTER, label, font, LABEL);
    let vr = Rect::from_min_max(pos2(lr.right() + 4.0, rect.top() + 4.0), pos2(rect.right(), rect.bottom() - 4.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(vr).layout(egui::Layout::right_to_left(egui::Align::Center)));
    crate::inspector::compact_style(&mut child);
    let r = add(&mut child);
    (lresp, r)
}

/// Valore di un menu a comparsa: testo con le frecce su/giù (Logic 13: «Attivo ⌃⌄»); «Non attivo»
/// in grigio.
pub fn value_text(ui: &mut Ui, text: &str) -> egui::Response {
    let off = text == engine::lang::tx("Non attivo", "Off");
    let col = if off { Color32::from_gray(0x8a) } else { LABEL };
    let font = FontId::proportional(11.0);
    let w = ui.painter().layout_no_wrap(text.to_string(), font.clone(), col).size().x + if off { 0.0 } else { 12.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(w, 16.0), Sense::click());
    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, text, font, col);
    if !off {
        crate::widgets::paint_glyph(ui.painter(), pos2(r.right() - 4.0, r.center().y), crate::widgets::Glyph::UpDown, col);
    }
    resp
}

/// Casella di Logic 13: 14×14 grigia #3a3a3a, blu #0882ff con il segno se attiva.
pub fn check(ui: &mut Ui, v: &mut bool) -> egui::Response {
    let (r, mut resp) = ui.allocate_exact_size(vec2(15.0, 15.0), Sense::click());
    if resp.clicked() {
        *v = !*v;
        resp.mark_changed();
    }
    let p = ui.painter();
    if *v {
        p.rect_filled(r, CornerRadius::same(4), Color32::from_rgb(0x08, 0x82, 0xff));
        crate::theme::paint_check(p, r.center() + vec2(0.0, 0.5), Color32::WHITE);
    } else {
        p.rect_filled(r, CornerRadius::same(4), Color32::from_rgb(0x3a, 0x3a, 0x3a));
    }
    resp
}

/// Sezione «Valori di default per la regione:» (nessuna regione selezionata): Generali (Ripeti,
/// Flex per l'audio, Altro ▸ Ritmo smart), Quantizza (valore, Swing Q), Dissolvenze (entrata,
/// uscita). I valori vanno alle regioni nuove della traccia (`Project::region_defaults`).
pub fn defaults_section(app: &mut crate::app::SonoraApp, ui: &mut Ui, track: u64) {
    use engine::lang::tx;
    let audio = app.project.track(track).is_some_and(|t| t.is_audio());
    let mut d = app.project.region_defaults.get(&track).cloned().unwrap_or_default();
    let before = d.clone();
    boxed(ui, |ui| {
        if group(ui, "def_gen", tx("Generali", "General"), true, false, true) {
            row(ui, tx("Ripeti", "Loop"), false, |ui| check(ui, &mut d.looped));
            if audio {
                row(ui, tx("Flex", "Flex"), false, |ui| check(ui, &mut d.flex));
                if group(ui, "def_gen_altro", tx("Altro", "More"), true, true, false) {
                    row(ui, tx("Ritmo smart", "Smart Tempo"), true, |ui| {
                        let r = value_text(ui, engine::smart_tempo_label(d.smart_tempo));
                        egui::Popup::menu(&r).show(|ui| {
                            for m in engine::SmartTempo::ALL {
                                crate::theme::sel_value(ui, &mut d.smart_tempo, m, engine::smart_tempo_label(m));
                            }
                        });
                    });
                }
            }
        }
        if group(ui, "def_q", tx("Quantizza", "Quantize"), true, false, false) {
            let ql = if d.quantize == 0 { tx("Non attivo", "Off") } else { crate::reginsp::quant_values().into_iter().flatten().find(|v| v.grid == d.quantize && v.swing == 50).map(|v| v.label).unwrap_or(tx("Non attivo", "Off")) };
            row(ui, tx("Quantizza", "Quantize"), false, |ui| {
                let r = value_text(ui, ql);
                egui::Popup::menu(&r).show(|ui| {
                    for (gi, g) in crate::reginsp::quant_values().into_iter().enumerate() {
                        if gi > 0 {
                            ui.separator();
                        }
                        for v in g {
                            if crate::theme::sel_label(ui, v.grid == d.quantize && v.swing == 50 && v.grid2 == 0, v.label).clicked() {
                                d.quantize = v.grid;
                            }
                        }
                    }
                });
            });
            row(ui, tx("Swing Q", "Q-Swing"), false, |ui| {
                let mut sw = d.swing as i32;
                if ui.add(egui::DragValue::new(&mut sw).range(0..=100).suffix(" %")).changed() {
                    d.swing = sw as u8;
                }
            });
        }
        if group(ui, "def_fade", tx("Dissolvenze", "Fades"), false, false, false) {
            row(ui, tx("Dissolvenza in entrata", "Fade In"), false, |ui| ui.add(egui::DragValue::new(&mut d.fade_in_ms).range(0.0..=60000.0).speed(2.0).max_decimals(0).suffix(" ms")));
            row(ui, tx("Dissolvenza in uscita", "Fade Out"), false, |ui| ui.add(egui::DragValue::new(&mut d.fade_out_ms).range(0.0..=60000.0).speed(2.0).max_decimals(0).suffix(" ms")));
        }
    });
    if d != before {
        app.project.region_defaults.insert(track, d);
    }
}
