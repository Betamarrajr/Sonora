//! Vista Controlli dei plug-in con i passi di Logic (`engine::logicpar`): una riga ogni 30 pt
//! con nome a destra («Threshold:»), campo valore con ▾ ▴, cursore orizzontale; menu,
//! pulsanti di opzione e caselle come nel PNG `plugin_<Plugin>_controlli_default.png`.
//!
//! Comportamento come in Logic: ▾/▴ = un passo; trascinare il campo in verticale o il
//! cursore in orizzontale cambia il passo; ⌥-clic = default; doppio clic sul campo = si
//! scrive il valore (va sul passo con il testo più vicino).

use eframe::egui;
use egui::{pos2, vec2, Align2, Color32, FontFamily, FontId, Id, Rect, Sense, Stroke, Ui};
use engine::audiofx::AudioFx;
use engine::logicpar::{self, LKind, LParam};

/// Misure in punti, prese dal PNG (finestra 430 pt, contenuto da y 90).
const ROW: f32 = 30.0;
const TITLE_Y: f32 = 22.0; // centro del titolo (112 − 90)
const FIRST_Y: f32 = 60.0; // centro della prima riga (150 − 90)
const LABEL_R: f32 = 191.0;
const FIELD_X: f32 = 197.0;
const FIELD_W: f32 = 95.0;
const FIELD_H: f32 = 20.0;
const MENU_W: f32 = 206.0; // 197…403
const TRACK_X0: f32 = 316.0;
const TRACK_X1: f32 = 403.0;
const THUMB_R: f32 = 10.0;

const BG: Color32 = Color32::from_gray(0x26);
const LABEL: Color32 = Color32::from_gray(0xba);
const FIELD: Color32 = Color32::from_gray(0x3a);
const FIELD_TOP: Color32 = Color32::from_gray(0x41);
const FIELD_BOT: Color32 = Color32::from_gray(0x1b);
const CHEVRON: Color32 = Color32::from_gray(0x8e);
const VALUE: Color32 = Color32::WHITE;
const DIM: Color32 = Color32::from_gray(0x6e);
const TRACK: Color32 = Color32::from_gray(0x1b);
const THUMB: Color32 = Color32::from_gray(0x92);
const BLUE: Color32 = Color32::from_rgb(0x27, 0x6e, 0xb8);
const RADIO_OFF: Color32 = Color32::from_gray(0x3d);

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

/// Altezza del contenuto per la tabella (righe + titoli di sezione).
pub fn content_height(t: &[LParam]) -> f32 {
    FIRST_Y + ROW * rows(t) as f32 + 59.0 * t.iter().filter(|p| p.header.is_some()).count() as f32 + 20.0
}

/// Vero per la tabella di Tape Delay.
fn is_tape(t: &[LParam]) -> bool {
    std::ptr::eq(t.as_ptr(), logicpar::TAPE_DELAY.as_ptr())
}

/// Righe mostrate: Tape Delay aggiunge Halve Time e Double Time (pulsanti del PNG) e nasconde
/// Spread sull'istanza mono, come Logic.
fn rows(t: &[LParam]) -> usize {
    if is_tape(t) {
        t.len() + 2 - hidden_mono() as usize
    } else {
        t.len()
    }
}

fn hidden_mono() -> bool {
    super::chromaverb::MONO.load(std::sync::atomic::Ordering::Relaxed)
}

/// Altezza massima della vista Controlli di Logic (contenuto sotto i 90 pt di intestazione).
pub fn max_height(kind: u8) -> f32 {
    // Logic 13: vista Controlli del Compressor 430 × 931 con 102 pt d'intestazione
    // (plugin_params/Compressor_circuiti.json; 12.3: 430 × 822 con 90).
    if kind == engine::audiofx::K_TAPE_DELAY {
        762.0 - 90.0
    } else if kind == engine::audiofx::K_COMPRESSOR {
        931.0 - 102.0
    } else {
        822.0 - 90.0
    }
}

/// Vero se il parametro è disattivato nello stato attuale (come in Logic).
pub fn disabled(kind: u8, fx: &AudioFx, p: &LParam) -> bool {
    // Logic 13 (plugin_params/Compressor_circuiti.json): i parametri che il circuito non usa
    // restano nella vista Controlli ma disattivati; Peak/RMS solo in Platinum Digital, Knee non in
    // Studio VCA/Studio FET/Classic VCA, Attack/Release/Auto Release non in Classic VCA.
    if kind == engine::audiofx::K_COMPRESSOR && !super::comp::circuit_uses(fx.get_param(0).unwrap_or(0.0).round() as u8, p.name) {
        return true;
    }
    if kind == engine::audiofx::K_COMPRESSOR && p.name == "Gain" {
        // Gain del filtro: solo con il filtro acceso e i modi con guadagno (Par EQ, Hi Shelf).
        let st = fx.get_param(15).unwrap_or(0.0);
        let mode = fx.get_param(12).unwrap_or(0.0);
        return st < 0.5 || mode < 2.5;
    }
    // ChromaVerb su istanza mono: Width e Mono Maker disattivi (PNG della vista Controlli).
    if kind == engine::audiofx::K_CHROMAVERB && matches!(p.name, "Width" | "Mono Maker" | "Mono Maker Freq") {
        return super::chromaverb::MONO.load(std::sync::atomic::Ordering::Relaxed);
    }
    // Tape Delay: Spread solo su istanza stereo; Delay Time disattivo con Tempo Sync (PNG).
    if kind == engine::audiofx::K_TAPE_DELAY {
        if p.name == "Spread" {
            return super::chromaverb::MONO.load(std::sync::atomic::Ordering::Relaxed);
        }
        if p.name == "Delay Time" {
            return fx.get_param(0).unwrap_or(0.0) >= 0.5;
        }
    }
    p.kind == LKind::Meter
}

/// Passo scelto scrivendo un valore: il testo della tabella con il numero più vicino.
pub fn step_from_text(p: &LParam, s: &str) -> Option<u32> {
    let s = s.trim().replace(',', ".").replace('−', "-");
    if let Some(k) = p.texts.iter().position(|t| t.eq_ignore_ascii_case(&s)) {
        return Some(k as u32);
    }
    let num = |t: &str| -> Option<f32> {
        let t: String = t.chars().skip_while(|c| !(c.is_ascii_digit() || *c == '-' || *c == '+' || *c == '.')).take_while(|c| c.is_ascii_digit() || matches!(c, '-' | '+' | '.')).collect();
        t.parse().ok()
    };
    let mut v = num(&s)?;
    // «2k» = 2000.
    if s.to_ascii_lowercase().trim_end_matches(|c: char| c.is_alphabetic() && c != 'k').ends_with('k') {
        v *= 1000.0;
    }
    let mut best = None;
    let mut d = f32::MAX;
    for (k, t) in p.texts.iter().enumerate() {
        if let Some(x) = num(t) {
            let e = (x - v).abs();
            if e < d {
                d = e;
                best = Some(k as u32);
            }
        }
    }
    best
}

fn chevron(p: &egui::Painter, c: egui::Pos2, up: bool, col: Color32) {
    let (w, h) = (4.0, 2.5);
    let dy = if up { -h } else { h };
    p.line_segment([pos2(c.x - w, c.y - dy * 0.5), pos2(c.x, c.y + dy * 0.5)], Stroke::new(1.2, col));
    p.line_segment([pos2(c.x, c.y + dy * 0.5), pos2(c.x + w, c.y - dy * 0.5)], Stroke::new(1.2, col));
}

fn field_bg(p: &egui::Painter, r: Rect) {
    p.rect_filled(r, 5.0, FIELD_BOT);
    p.rect_filled(Rect::from_min_max(r.min, pos2(r.max.x, r.max.y - 1.0)), 5.0, FIELD_TOP);
    p.rect_filled(Rect::from_min_max(pos2(r.min.x, r.min.y + 1.0), pos2(r.max.x, r.max.y - 1.0)), 5.0, FIELD);
}

/// Vista Controlli completa. `gr`: riduzione di guadagno attuale (indicatori). Se le righe non
/// entrano nella finestra (Channel EQ: 46 parametri), la vista scorre come in Logic.
pub fn body(ui: &mut Ui, kind: u8, fx: &mut AudioFx, name: &str, gr: f32) {
    let Some(table) = logicpar::table(kind) else { return };
    if content_height(table) > ui.available_height() + 1.0 {
        // Come in Logic il titolo resta fermo e scorrono solo le righe (PNG «scorso in basso»).
        let w = ui.available_width().max(430.0);
        // Spaziatura nulla prima di allocare il titolo: egui aggiunge la spaziatura subito dopo
        // l'allocazione, e 4 pt in più spostavano tutte le righe rispetto al PNG.
        ui.spacing_mut().item_spacing.y = 0.0;
        let (hr, _) = ui.allocate_exact_size(vec2(w, SCROLL_TOP), Sense::hover());
        let pt = ui.painter_at(hr);
        pt.rect_filled(hr, 0.0, BG);
        pt.text(pos2(hr.left() + 215.0, hr.top() + TITLE_Y), Align2::CENTER_CENTER, name, FontId::proportional(19.0), Color32::from_gray(0xf2));
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt(("logic_controls_scroll", kind)).auto_shrink([false, false]).show(ui, |ui| body_rows(ui, kind, fx, name, gr, SCROLL_TOP));
    } else {
        body_rows(ui, kind, fx, name, gr, 0.0);
    }
}

/// Altezza della parte fissa (titolo) quando le righe scorrono.
const SCROLL_TOP: f32 = 44.0;

/// Righe della vista Controlli; `top` > 0: il titolo è fuori (parte fissa) e le righe salgono di `top`.
fn body_rows(ui: &mut Ui, kind: u8, fx: &mut AudioFx, name: &str, gr: f32, top: f32) {
    let Some(table) = logicpar::table(kind) else { return };
    let w = ui.available_width().max(430.0);
    let h = content_height(table) - top;
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let o = rect.min - vec2(0.0, top);
    let pt = ui.painter_at(rect);
    pt.rect_filled(rect, 0.0, BG);
    if top == 0.0 {
        pt.text(pos2(o.x + 215.0, o.y + TITLE_Y), Align2::CENTER_CENTER, name, FontId::proportional(19.0), Color32::from_gray(0xf2));
    }
    let mut y = FIRST_Y;
    let salt = Id::unique(("logic_controls", kind));
    for (k, p) in table.iter().enumerate() {
        if is_tape(table) && p.name == "Spread" && hidden_mono() {
            continue;
        }
        if is_tape(table) && p.name == "Sync Time" {
            // Halve Time / Double Time: pulsanti larghi 107 pt (PNG), come :2 e x2 dell'Editor.
            for (j, (lbl, t)) in [("Halve Time", "Halve"), ("Double Time", "Double")].iter().enumerate() {
                let cy = o.y + y;
                pt.text(pos2(o.x + LABEL_R, cy), Align2::RIGHT_CENTER, format!("{lbl}:"), FontId::proportional(13.0), LABEL);
                let fr = Rect::from_min_size(pos2(o.x + FIELD_X, cy - FIELD_H / 2.0), vec2(107.0, FIELD_H));
                field_bg(&pt, fr);
                pt.text(fr.center(), Align2::CENTER_CENTER, *t, bold(13.0), VALUE);
                if ui.interact(fr, salt.with(("hd", j)), Sense::click()).clicked() {
                    super::tapedelay::halve_double(fx, if j == 0 { 0.5 } else { 2.0 });
                }
                y += ROW;
            }
        }
        if let Some(hd) = p.header {
            // PNG: titolo 56 pt sotto la riga precedente, riga seguente 33 pt sotto il titolo.
            y += 56.0 - ROW;
            pt.text(pos2(o.x + 255.0, o.y + y), Align2::CENTER_CENTER, hd, bold(13.0), Color32::from_gray(0xe6));
            y += 33.0;
        }
        let id = salt.with(k);
        let off = disabled(kind, fx, p);
        let cy = o.y + y;
        pt.text(pos2(o.x + LABEL_R, cy), Align2::RIGHT_CENTER, format!("{}:", p.name), FontId::proportional(13.0), LABEL);
        let cur = logicpar::step(fx, p);
        let mut new = cur;
        // Compressor: fuori da Platinum Digital Peak/RMS è un campo disattivato fisso «RMS» (il
        // valore memorizzato non cambia).
        if off && kind == engine::audiofx::K_COMPRESSOR && p.name == "Peak/RMS" {
            // PNG controlli_StudioVCA: campo largo quanto i menu.
            let fr = Rect::from_min_size(pos2(o.x + FIELD_X, cy - FIELD_H / 2.0), vec2(MENU_W, FIELD_H));
            field_bg(&pt, fr);
            pt.text(fr.center(), Align2::CENTER_CENTER, "RMS", bold(13.0), DIM);
            y += ROW;
            continue;
        }
        match p.kind {
            // Cursore a due stati (Mono Maker «Off»/«On»): campo largo come nel PNG, clic = cambia.
            LKind::Slider if p.steps() == 2 => {
                let fr = Rect::from_min_size(pos2(o.x + FIELD_X, cy - FIELD_H / 2.0), vec2(191.0, FIELD_H));
                field_bg(&pt, fr);
                pt.text(fr.center(), Align2::CENTER_CENTER, p.text(cur), FontId::proportional(13.0), if off { DIM } else { VALUE });
                if !off {
                    let r = ui.interact(fr, id, Sense::click());
                    if r.clicked() {
                        new = if ui.input(|i| i.modifiers.alt) { p.def } else { 1 - cur };
                    }
                }
            }
            LKind::Slider | LKind::Meter => {
                let fr = Rect::from_min_size(pos2(o.x + FIELD_X, cy - FIELD_H / 2.0), vec2(FIELD_W, FIELD_H));
                let text = if p.kind == LKind::Meter { format!("{:.1} dB", -gr.max(0.0)).replace("-0.0", "0.0") } else { p.text(cur).to_string() };
                field_bg(&pt, fr);
                let edit_id = id.with("edit");
                let editing = ui.data(|d| d.get_temp::<String>(edit_id));
                if let Some(mut s) = editing {
                    let fresh = ui.data(|d| d.get_temp::<bool>(edit_id.with("new"))).unwrap_or(false);
                    let te = ui.put(fr.shrink2(vec2(14.0, 1.0)), egui::TextEdit::singleline(&mut s).id(edit_id.with("te")).font(bold(13.0)).align(egui::Align2::CENTER_TOP).frame(egui::Frame::NONE).text_color(VALUE));
                    te.request_focus();
                    if fresh {
                        super::comp::select_all(ui, edit_id.with("te"), &s);
                        ui.data_mut(|d| d.remove::<bool>(edit_id.with("new")));
                    }
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        if let Some(st) = step_from_text(p, &s) {
                            new = st;
                        }
                        ui.data_mut(|d| d.remove::<String>(edit_id));
                    } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) || te.lost_focus() {
                        ui.data_mut(|d| d.remove::<String>(edit_id));
                    } else {
                        ui.data_mut(|d| d.insert_temp(edit_id, s));
                    }
                } else {
                    // Come in Logic: se il testo non entra nel campo l'unità non si mostra («7040.0»).
                    let mut text = text;
                    if pt.layout_no_wrap(text.clone(), bold(13.0), VALUE).size().x > FIELD_W - 34.0 {
                        if let Some(k) = text.rfind(' ') {
                            text.truncate(k);
                        }
                    }
                    pt.text(fr.center(), Align2::CENTER_CENTER, &text, bold(13.0), if off { DIM } else { VALUE });
                }
                if !off {
                    chevron(&pt, pos2(fr.left() + 10.0, cy), false, CHEVRON);
                    chevron(&pt, pos2(fr.right() - 10.0, cy), true, CHEVRON);
                    let down = ui.interact(Rect::from_min_size(fr.min, vec2(20.0, FIELD_H)), id.with("dn"), Sense::click());
                    let up = ui.interact(Rect::from_min_size(pos2(fr.right() - 20.0, fr.top()), vec2(20.0, FIELD_H)), id.with("up"), Sense::click());
                    let mid = ui.interact(Rect::from_min_max(pos2(fr.left() + 20.0, fr.top()), pos2(fr.right() - 20.0, fr.bottom())), id.with("mid"), Sense::click_and_drag());
                    let alt = ui.input(|i| i.modifiers.alt);
                    if (down.clicked() || up.clicked() || mid.clicked()) && alt {
                        new = p.def;
                    } else if down.clicked() {
                        new = cur.saturating_sub(1);
                    } else if up.clicked() {
                        new = (cur + 1).min(p.steps() - 1);
                    } else if mid.double_clicked() {
                        ui.data_mut(|d| {
                            d.insert_temp(edit_id, p.text(cur).to_string());
                            d.insert_temp(edit_id.with("new"), true);
                        });
                    }
                    // Trascinamento verticale sul campo: un passo ogni 3 pt (Maiusc: ogni 12).
                    if mid.dragged() {
                        let acc_id = id.with("acc");
                        let fine = ui.input(|i| i.modifiers.shift);
                        let mut acc = ui.data(|d| d.get_temp::<f32>(acc_id)).unwrap_or(0.0) - mid.drag_delta().y / if fine { 12.0 } else { 3.0 };
                        let n = acc.trunc();
                        acc -= n;
                        ui.data_mut(|d| d.insert_temp(acc_id, acc));
                        new = (cur as i64 + n as i64).clamp(0, p.steps() as i64 - 1) as u32;
                    }
                    // Cursore orizzontale.
                    let tr = Rect::from_min_max(pos2(o.x + TRACK_X0, cy - 10.0), pos2(o.x + TRACK_X1, cy + 10.0));
                    pt.line_segment([pos2(tr.left() + 1.5, cy), pos2(tr.right() - 1.5, cy)], Stroke::new(3.0, TRACK));
                    let x0 = tr.left() + THUMB_R;
                    let span = tr.width() - 2.0 * THUMB_R;
                    let tx = x0 + span * p.frac(cur);
                    pt.circle_filled(pos2(tx, cy), THUMB_R, THUMB);
                    let sr = ui.interact(tr, id.with("slider"), Sense::click_and_drag());
                    if (sr.clicked() || sr.drag_started()) && alt {
                        new = p.def;
                    } else if sr.dragged() || sr.clicked() {
                        if let Some(m) = sr.interact_pointer_pos() {
                            new = p.step_at((m.x - x0) / span);
                        }
                    }
                }
            }
            LKind::Menu => {
                let fr = Rect::from_min_size(pos2(o.x + FIELD_X, cy - FIELD_H / 2.0), vec2(MENU_W, FIELD_H));
                field_bg(&pt, fr);
                pt.text(pos2(fr.left() + 10.0, cy), Align2::LEFT_CENTER, p.text(cur), bold(13.0), VALUE);
                // Doppia freccia del menu a comparsa.
                let ax = fr.right() - 11.0;
                chevron(&pt, pos2(ax, cy - 3.0), true, Color32::from_gray(0xd0));
                chevron(&pt, pos2(ax, cy + 3.0), false, Color32::from_gray(0xd0));
                let r = ui.interact(fr, id, Sense::click());
                if r.clicked() && ui.input(|i| i.modifiers.alt) {
                    new = p.def;
                } else {
                    egui::Popup::menu(&r).show(|ui| {
                        for (j, t) in p.texts.iter().enumerate() {
                            if crate::theme::sel_label(ui, j as u32 == cur, *t).clicked() {
                                new = j as u32;
                            }
                        }
                    });
                }
            }
            LKind::Radio => {
                let mut x = o.x + FIELD_X + 9.0;
                for (j, t) in p.texts.iter().enumerate() {
                    let on = j as u32 == cur;
                    let c = pos2(x, cy);
                    if on {
                        pt.circle_filled(c, 7.0, BLUE);
                        pt.circle_filled(c, 2.8, Color32::WHITE);
                    } else {
                        pt.circle_filled(c, 7.0, RADIO_OFF);
                        pt.circle_stroke(c, 6.5, Stroke::new(0.8, Color32::from_gray(0x4a)));
                    }
                    let g = pt.layout_no_wrap(t.to_string(), bold(13.0), VALUE);
                    let tw = g.size().x;
                    pt.galley(pos2(x + 14.0, cy - g.size().y / 2.0), g, VALUE);
                    let r = ui.interact(Rect::from_min_max(pos2(x - 8.0, cy - 9.0), pos2(x + 16.0 + tw, cy + 9.0)), id.with(j), Sense::click());
                    if r.clicked() {
                        new = if ui.input(|i| i.modifiers.alt) { p.def } else { j as u32 };
                    }
                    x += 84.0;
                }
            }
            LKind::Check => {
                let br = Rect::from_center_size(pos2(o.x + FIELD_X + 9.0, cy), vec2(14.0, 14.0));
                if cur == 1 {
                    pt.rect_filled(br, 3.0, BLUE);
                    pt.line_segment([pos2(br.left() + 3.5, br.center().y), pos2(br.left() + 6.0, br.bottom() - 3.5)], Stroke::new(1.6, Color32::WHITE));
                    pt.line_segment([pos2(br.left() + 6.0, br.bottom() - 3.5), pos2(br.right() - 3.0, br.top() + 3.0)], Stroke::new(1.6, Color32::WHITE));
                } else {
                    pt.rect_filled(br, 3.0, RADIO_OFF);
                    pt.rect_stroke(br, 3.0, Stroke::new(0.8, Color32::from_gray(0x4a)), egui::StrokeKind::Inside);
                }
                let r = ui.interact(br.expand(3.0), id, Sense::click());
                if r.clicked() {
                    new = if ui.input(|i| i.modifiers.alt) { p.def } else { 1 - cur };
                }
            }
        }
        if new != cur {
            logicpar::set_step(fx, p, new);
        }
        y += ROW;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrivere_un_valore_va_sul_passo_giusto() {
        let t = &logicpar::COMPRESSOR;
        let p = |n: &str| t.iter().find(|p| p.name == n).unwrap();
        assert_eq!(p("Threshold").text(step_from_text(p("Threshold"), "-12").unwrap()), "-12.0 dB");
        assert_eq!(p("Ratio").text(step_from_text(p("Ratio"), "4.1").unwrap()), "4.1:1");
        assert_eq!(p("Release").text(step_from_text(p("Release"), "5000 ms").unwrap()), "5000.0 ms");
        assert_eq!(p("Mix").text(step_from_text(p("Mix"), "50").unwrap()), "50.0 %");
        assert_eq!(p("Frequency").text(step_from_text(p("Frequency"), "440").unwrap()), "440.00 Hz");
        assert_eq!(p("Input Gain").text(step_from_text(p("Input Gain"), "+3").unwrap()), "+3.0 dB");
    }

    #[test]
    fn controlli_scrivono_il_motore() {
        let mut fx = AudioFx::default_of(engine::audiofx::K_COMPRESSOR);
        // Gain disattivo con State Off (default), attivo con On e Par EQ.
        let gain = logicpar::COMPRESSOR.iter().find(|p| p.name == "Gain").unwrap();
        assert!(disabled(engine::audiofx::K_COMPRESSOR, &fx, gain));
        fx.set_param(15, 2.0);
        fx.set_param(12, 3.0);
        assert!(!disabled(engine::audiofx::K_COMPRESSOR, &fx, gain));
    }
}
