//! Barra dei menu, barra di trasporto con display LCD, barra di stato.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, RichText, Sense, Ui, pos2, vec2};
use engine::lang::tx;
use engine::PPQ;

/// Menu principali: vedi `menubar.rs`.
pub fn menu_bar(app: &mut SonoraApp, ui: &mut Ui) {
    crate::menubar::menu_bar(app, ui);
}

/// Aiuto ▸ Aiuto di Sonora: i comandi principali.
pub fn key_help(app: &mut SonoraApp, ui: &mut Ui) {
    let rows: [(&str, &str, &str); 17] = [
        ("Spazio / Space", "Riproduci / Interrompi", "Play / Stop"),
        ("R", "Registra", "Record"),
        ("Invio / Return", "Vai all'inizio", "Go to Beginning"),
        (", / .", "Indietro / Avanti di una misura", "Rewind / Forward one bar"),
        ("C", "Ciclo", "Cycle"),
        ("K", "Metronomo", "Metronome"),
        ("T", "Menu strumenti", "Tool menu"),
        ("Y / I / G", "Libreria / Inspector / Tracce globali", "Library / Inspector / Global Tracks"),
        ("P / X", "Piano roll / Mixer", "Piano Roll / Mixer"),
        ("Q", "Quantizza", "Quantize"),
        ("L", "Loop", "Loop"),
        ("Ctrl+T", "Dividi alla testina", "Split at Playhead"),
        ("1–9", "Screenset", "Screensets"),
        ("Ctrl+K", "Tastiera musicale", "Musical Typing"),
        ("Shift + rotella", "Scorri a destra/sinistra", "Scroll left/right"),
        ("Ctrl + rotella", "Zoom orizzontale", "Horizontal zoom"),
        ("Alt + trascina righello", "Imposta l'area di punch automatico", "Set Autopunch area"),
    ];
    for (k, it, en) in rows {
        ui.horizontal(|ui| {
            ui.label(RichText::new(k).monospace().color(theme::ACCENT));
            ui.label(tx(it, en));
        });
    }
    ui.separator();
    if crate::theme::btn(ui, tx("Tutti i comandi da tastiera…", "All Key Commands…")).clicked() {
        app.keys.open = true;
        ui.close();
    }
}

pub(crate) fn lcd(app: &mut SonoraApp, ui: &mut Ui) {
    let pos = app.position().max(0.0) as u64;
    let pos_text = app.project.format_position(pos);
    let secs = app.project.tick_to_seconds(pos as f64);
    // Modo «Battute e progetto»: geometria esatta dell'AX (base_principale_1440x900_IT.json):
    // LCD 264×48 pt; posizione 119, Ritmo 63, Metro/Armatura 63, menu 16, separatori da 1 pt.
    if app.lcd_mode == 0 {
        lcd_base(app, ui);
        return;
    }
    // ui_01: LCD 148×25 px × 1,41 ≈ 209×35 pt.
    let frame = egui::Frame::new().fill(theme::LCD_BG).corner_radius(CornerRadius::same(5)).inner_margin(egui::Margin::symmetric(6, 2));
    frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            // Segmenti affiancati senza spazio (le linee di separazione bastano).
            ui.spacing_mut().item_spacing.x = 0.0;
            // Modi dell'LCD come in Logic (menu ⌄ a destra): Battute e progetto, Battute e tempo,
            // Battiti, Tempo, Personalizzato e le varianti grandi.
            let mode = app.lcd_mode;
            let big = matches!(mode, 1 | 3);
            let w = match mode {
                0 => 92.0,
                1 => 120.0,
                2 | 3 => 260.0,
                6 => custom_lcd_width(&app.bar_prefs.lcd),
                _ => 200.0,
            };
            let (rect, resp) = ui.allocate_exact_size(vec2(w, 31.0), Sense::click_and_drag());
            let p = ui.painter();
            let m = (secs / 60.0) as u64;
            let s = secs % 60.0;
            let counting = app.audio.shared.count_in_remaining();
            let b = app.project.bar_at(pos);
            let beat = (pos - b.start) / b.beat_len().max(1) + 1;
            // Tempo SMPTE con lo scarto del progetto (e la vista separata, se attiva).
            let _ = (m, s);
            let smpte = crate::syncui::smpte_text(&app.project, app.position(), false);
            let lab = |p: &egui::Painter, x: f32, t: &str, align: Align2| {
                p.text(pos2(x, rect.bottom() - 1.0), align, t, FontId::monospace(8.5), theme::TEXT_DIM);
            };
            let fs = if big { 22.0 } else { 16.0 };
            match mode {
                0 => {
                    // ui_01: «003 1» con gli zeri iniziali spenti, etichette piccole sotto.
                    let (z, d) = lcd_bar_digits(b.index + 1);
                    let f = FontId::proportional(25.0);
                    let y = rect.center().y - 3.0;
                    let gd = p.layout_no_wrap(d, f.clone(), theme::LCD_TEXT);
                    let x_end = rect.left() + w * 0.58;
                    let x_d = x_end - gd.size().x;
                    p.text(pos2(x_d, y), Align2::RIGHT_CENTER, z, f.clone(), theme::LCD_TEXT.gamma_multiply(0.25));
                    p.galley(pos2(x_d, y - gd.size().y / 2.0), gd, theme::LCD_TEXT);
                    p.text(pos2(rect.right() - 6.0, y), Align2::RIGHT_CENTER, format!("{beat}"), f, theme::LCD_TEXT);
                    // Etichette minuscole come in ui_01 (5 px × 1,41).
                    let lf = FontId::proportional(7.5);
                    p.text(pos2(rect.left() + w * 0.32, rect.bottom()), Align2::CENTER_BOTTOM, tx("MISURA", "BAR"), lf.clone(), theme::TEXT_DIM);
                    p.text(pos2(rect.left() + w * 0.80, rect.bottom()), Align2::CENTER_BOTTOM, tx("BATTITO", "BEAT"), lf, theme::TEXT_DIM);
                }
                1 => {
                    p.text(pos2(rect.left() + w * 0.35, rect.center().y - 4.0), Align2::RIGHT_CENTER, format!("{}", b.index + 1), FontId::monospace(fs), theme::LCD_TEXT);
                    p.text(pos2(rect.left() + w * 0.75, rect.center().y - 4.0), Align2::RIGHT_CENTER, format!("{beat}"), FontId::monospace(fs), theme::LCD_TEXT);
                    if !big {
                        lab(p, rect.left() + w * 0.25, tx("MISURA", "BAR"), Align2::CENTER_BOTTOM);
                        lab(p, rect.left() + w * 0.68, tx("BATTITO", "BEAT"), Align2::CENTER_BOTTOM);
                    }
                }
                2 | 3 => {
                    p.text(rect.left_top() + vec2(0.0, 1.0), Align2::LEFT_TOP, pos_text.clone(), FontId::monospace(if big { 20.0 } else { 16.0 }), theme::LCD_TEXT);
                    p.text(rect.right_top() + vec2(0.0, 1.0), Align2::RIGHT_TOP, smpte.clone(), FontId::monospace(if big { 20.0 } else { 16.0 }), theme::LCD_TEXT);
                    if !big {
                        lab(p, rect.left(), tx("MISURA BATT DIV TICK", "BAR BEAT DIV TICK"), Align2::LEFT_BOTTOM);
                        lab(p, rect.right(), tx("ORA MIN SEC FOT", "HR MIN SEC FR"), Align2::RIGHT_BOTTOM);
                    }
                }
                4 => {
                    p.text(rect.center() - vec2(0.0, 3.0), Align2::CENTER_CENTER, pos_text.clone(), FontId::monospace(18.0), theme::LCD_TEXT);
                    lab(p, rect.center().x, tx("MISURA BATT DIV TICK", "BAR BEAT DIV TICK"), Align2::CENTER_BOTTOM);
                }
                5 => {
                    let full = crate::syncui::smpte_text(&app.project, app.position(), true);
                    p.text(rect.center() - vec2(0.0, 3.0), Align2::CENTER_CENTER, full, FontId::monospace(16.0), theme::LCD_TEXT);
                    lab(p, rect.center().x, tx("ORA MIN SEC FOT SUB", "HR MIN SEC FR SUB"), Align2::CENTER_BOTTOM);
                }
                _ => {
                    // Personalizzato: i segmenti scelti in "Personalizza barra di controllo e schermo".
                    let c = app.bar_prefs.lcd.clone();
                    let mut x = rect.left();
                    let top = rect.top() + 1.0;
                    let small = FontId::monospace(9.0);
                    let sep = |p: &egui::Painter, x: f32| p.line_segment([pos2(x - 5.0, rect.top() + 2.0), pos2(x - 5.0, rect.bottom() - 2.0)], egui::Stroke::new(1.0, theme::TEXT_DIM.gamma_multiply(0.4)));
                    if c.positions {
                        p.text(pos2(x, top), Align2::LEFT_TOP, smpte.clone(), FontId::monospace(11.0), theme::LCD_TEXT);
                        p.text(pos2(x, top + 13.0), Align2::LEFT_TOP, pos_text.clone(), FontId::monospace(11.0), theme::LCD_TEXT);
                        x += SEG_POS + 10.0;
                    }
                    if c.locators > 0 {
                        sep(p, x);
                        // Con il punch automatico attivo si vedono i localizzatori del punch.
                        let (a, b) = if app.project.punch_enabled { (app.project.punch_start, app.project.punch_end) } else { (app.project.loop_start, app.project.loop_end) };
                        let second = if c.locators == 2 { app.project.format_length(a, b.saturating_sub(a)) } else { app.project.format_position(b) };
                        p.text(pos2(x, top), Align2::LEFT_TOP, app.project.format_position(a), small.clone(), theme::LCD_TEXT);
                        p.text(pos2(x, top + 13.0), Align2::LEFT_TOP, second, small.clone(), theme::LCD_TEXT);
                        x += SEG_LOC + 10.0;
                    }
                    if c.rate {
                        sep(p, x);
                        p.text(pos2(x, top), Align2::LEFT_TOP, format!("{} kHz", app.audio.sample_rate as f32 / 1000.0), small.clone(), theme::LCD_TEXT);
                        let buf = app.audio_prefs.buffer.map(|b| b.to_string()).unwrap_or_else(|| tx("auto", "auto").into());
                        p.text(pos2(x, top + 13.0), Align2::LEFT_TOP, engine::tf!("{buf} camp.", "{buf} smp"), small.clone(), theme::LCD_TEXT);
                        x += SEG_RATE + 10.0;
                    }
                    if c.midi {
                        sep(p, x);
                        let fmt = |v: u64| if v == 0 { "-- -- --".to_string() } else { format!("{:02X} {:02X} {:02X}", v & 0xff, (v >> 8) & 0xff, (v >> 16) & 0xff) };
                        let vin = app.midi.last_in.load(std::sync::atomic::Ordering::Relaxed);
                        let vout = app.midi_out.last_out.load(std::sync::atomic::Ordering::Relaxed);
                        // Clic sulla metà superiore (MIDI In): frequenza dell'MTC in ingresso.
                        let upper = egui::Rect::from_min_size(pos2(x, top), vec2(SEG_MIDI, 13.0));
                        if resp.clicked() && resp.interact_pointer_pos().is_some_and(|q| upper.contains(q)) {
                            app.sync.show_mtc_rate = !app.sync.show_mtc_rate;
                        }
                        let in_text = match app.sync.follower.in_rate {
                            Some(r) if app.sync.show_mtc_rate => format!("MTC {}", r.label()),
                            _ => fmt(vin),
                        };
                        p.text(pos2(x, top), Align2::LEFT_TOP, format!("▸ {in_text}"), small.clone(), theme::LCD_TEXT);
                        p.text(pos2(x, top + 13.0), Align2::LEFT_TOP, format!("◂ {}", fmt(vout)), small.clone(), theme::LCD_TEXT);
                        x += SEG_MIDI + 10.0;
                    }
                    if c.load {
                        sep(p, x);
                        let cpu = app.audio.shared.cpu_load().clamp(0.0, 1.0);
                        for (k, (lbl, v)) in [("CPU", cpu), ("HD", 0.0f32)].into_iter().enumerate() {
                            let y = top + 3.0 + k as f32 * 15.0;
                            p.text(pos2(x, y + 3.0), Align2::LEFT_CENTER, lbl, FontId::monospace(7.5), theme::TEXT_DIM);
                            let bar = egui::Rect::from_min_size(pos2(x + 18.0, y), vec2(SEG_LOAD - 18.0, 6.0));
                            p.rect_filled(bar, 1.0, Color32::from_gray(40));
                            let col = if v > 0.9 { theme::METER_RED } else if v > 0.6 { Color32::from_rgb(0xe8, 0xc5, 0x2a) } else { theme::METER_GREEN };
                            p.rect_filled(egui::Rect::from_min_size(bar.min, vec2(bar.width() * v, 6.0)), 1.0, col);
                        }
                    }
                }
            }
            if counting > 0.0 {
                let beats = (counting / PPQ as f64).ceil();
                p.rect_filled(rect, 3.0, theme::LCD_BG.gamma_multiply(0.85));
                p.text(rect.center(), Align2::CENTER_CENTER, engine::tf!("PRE-CONTEGGIO  {beats:.0}", "COUNT-IN  {beats:.0}"), FontId::monospace(15.0), Color32::from_rgb(255, 110, 110));
            }
            app.qh_item(&resp, "lcd");
            app.qh_area(rect, "lcd");
            // Trascina sul display per spostare il cursore.
            if resp.dragged() {
                let d = resp.drag_delta().x as f64 * PPQ as f64 / 8.0;
                let target = (app.position() + d).max(0.0) as u64;
                app.seek(target);
            }
            if resp.double_clicked() {
                app.run_action_ext(&ui.ctx().clone(), crate::keys::Action::GoToPosition);
            }
            resp.context_menu(|ui| lcd_menu(app, ui));
            if mode == 6 && app.bar_prefs.varispeed {
                ui.separator();
                varispeed_display(app, ui);
            }
            let custom = (mode == 6).then(|| app.bar_prefs.lcd.clone());
            if custom.as_ref().is_none_or(|c| c.tempo) {
                lcd_sep(ui);
                tempo_segment(app, ui, pos);
            }
            if custom.as_ref().is_none_or(|c| c.signature || c.key) {
                lcd_sep(ui);
                sig_segment(app, ui, pos, custom.as_ref());
            }
            let (gr, r) = ui.allocate_exact_size(vec2(14.0, 31.0), Sense::click());
            crate::widgets::paint_glyph(ui.painter(), gr.center(), crate::widgets::Glyph::ChevronDown, theme::TEXT_DIM);
            let r = r.on_hover_text(tx("Modo di visualizzazione dell'LCD", "LCD display mode"));
            egui::Popup::menu(&r).show(|ui| lcd_menu(app, ui));
        });
    });
}

/// Etichette dell'LCD (MISURA, BATTITO, RITMO): #576779 nel PNG di Logic.
const LCD_LABEL: Color32 = Color32::from_rgb(0x4e, 0x61, 0x73);
/// Cifre e testi dell'LCD: #c7d9ea; zeri iniziali spenti #343840; separatori #2b2f37.
/// Logic 13 (PNG 2560x1396): cifre #c1daeb, zeri spenti #212425, separatori #1b2026, fondo #101010
/// con il bordo #0d0d0d e raggio 8.
const LCD_FG: Color32 = Color32::from_rgb(0xc1, 0xda, 0xeb);
const LCD_ZERO: Color32 = Color32::from_rgb(0x21, 0x24, 0x25);
const LCD_SEP: Color32 = Color32::from_rgb(0x1b, 0x20, 0x26);
const LCD_RIM: Color32 = Color32::from_rgb(0x0d, 0x0d, 0x0d);
/// Larghezza dell'LCD «Battute e progetto» (AX: 588…852).
pub const LCD_BASE_W: f32 = 264.0;
pub const LCD_BASE_H: f32 = 48.0;

/// LCD «Battute e progetto» con la geometria di Logic, nel rettangolo `ui.max_rect()`
/// (264×48 pt). Posizione: «001» a destra fino a x 65, battito fino a x 95, cifre da 28 pt.
fn lcd_base(app: &mut SonoraApp, ui: &mut Ui) {
    let pos = app.position().max(0.0) as u64;
    let full = egui::Rect::from_min_size(ui.cursor().min, vec2(LCD_BASE_W, LCD_BASE_H));
    ui.painter().rect_filled(full, CornerRadius::same(8), theme::LCD_BG);
    ui.painter().rect_stroke(full, CornerRadius::same(8), egui::Stroke::new(1.0, LCD_RIM), egui::StrokeKind::Inside);
    for x in [119.0, 183.0, 247.0] {
        ui.painter().line_segment([pos2(full.left() + x + 0.5, full.top() + 1.0), pos2(full.left() + x + 0.5, full.bottom() - 1.0)], egui::Stroke::new(1.0, LCD_SEP));
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let (rect, resp) = ui.allocate_exact_size(vec2(119.0, LCD_BASE_H), Sense::click_and_drag());
        let p = ui.painter();
        let b = app.project.bar_at(pos);
        let beat = (pos - b.start) / b.beat_len().max(1) + 1;
        let (z, d) = lcd_bar_digits(b.index + 1);
        let f = FontId::proportional(28.0);
        let y = rect.top() + 21.0;
        let gd = p.layout_no_wrap(d, f.clone(), LCD_FG);
        let x_d = rect.left() + 66.0 - gd.size().x;
        p.text(pos2(x_d, y), Align2::RIGHT_CENTER, z, f.clone(), LCD_ZERO);
        p.galley(pos2(x_d, y - gd.size().y / 2.0), gd, LCD_FG);
        p.text(pos2(rect.left() + 96.0, y), Align2::RIGHT_CENTER, format!("{beat}"), f, LCD_FG);
        let lf = lcd_font(8.0, true);
        p.text(pos2(rect.left() + 52.0, rect.top() + 41.0), Align2::CENTER_CENTER, tx("MISURA", "BAR"), lf.clone(), LCD_LABEL);
        p.text(pos2(rect.left() + 91.5, rect.top() + 41.0), Align2::CENTER_CENTER, tx("BATTITO", "BEAT"), lf, LCD_LABEL);
        let counting = app.audio.shared.count_in_remaining();
        if counting > 0.0 {
            let beats = (counting / PPQ as f64).ceil();
            p.rect_filled(rect, 3.0, theme::LCD_BG);
            p.text(rect.center(), Align2::CENTER_CENTER, engine::tf!("PRE-CONT. {beats:.0}", "COUNT-IN {beats:.0}"), FontId::monospace(13.0), Color32::from_rgb(255, 110, 110));
        }
        app.qh_item(&resp, "lcd");
        app.qh_area(full, "lcd");
        if resp.dragged() {
            let dd = resp.drag_delta().x as f64 * PPQ as f64 / 8.0;
            let target = (app.position() + dd).max(0.0) as u64;
            app.seek(target);
        }
        if resp.double_clicked() {
            app.run_action_ext(&ui.ctx().clone(), crate::keys::Action::GoToPosition);
        }
        resp.context_menu(|ui| lcd_menu(app, ui));
        ui.add_space(1.0);
        tempo_segment_g(app, ui, pos, &SEG_BASE);
        ui.add_space(1.0);
        sig_segment_g(app, ui, pos, None, &SegGeom { y_mid: 33.0, mid_font: 12.0, ..SEG_BASE });
        ui.add_space(1.0);
        let (gr, r) = ui.allocate_exact_size(vec2(16.0, LCD_BASE_H), Sense::click());
        crate::widgets::paint_glyph(ui.painter(), gr.center(), crate::widgets::Glyph::ChevronDown, LCD_FG);
        let r = r.on_hover_text(tx("Modalità di visualizzazione", "Display Mode"));
        egui::Popup::menu(&r).show(|ui| lcd_menu(app, ui));
    });
}

const SEG_POS: f32 = 112.0;
const SEG_LOC: f32 = 96.0;
const SEG_RATE: f32 = 70.0;
const SEG_MIDI: f32 = 76.0;
const SEG_LOAD: f32 = 52.0;

/// Larghezza dell'LCD personalizzato secondo i segmenti scelti.
pub fn custom_lcd_width(c: &crate::controlbar::LcdCustom) -> f32 {
    let mut w = 0.0;
    for (on, sw) in [(c.positions, SEG_POS), (c.locators > 0, SEG_LOC), (c.rate, SEG_RATE), (c.midi, SEG_MIDI), (c.load, SEG_LOAD)] {
        if on {
            w += sw + 10.0;
        }
    }
    (w - 10.0f32).max(60.0)
}

/// Menu dell'LCD (⌄ o clic destro sul display).
fn lcd_menu(app: &mut SonoraApp, ui: &mut Ui) {
    for (k, l) in [
        (0u8, tx("Battute e progetto", "Beats & Project")),
        (1, tx("Battute e progetto (grande)", "Beats & Project (Large)")),
        (2, tx("Battute e tempo", "Beats & Time")),
        (3, tx("Battute e tempo (grande)", "Beats & Time (Large)")),
        (4, tx("Battiti", "Beats")),
        (5, tx("Tempo", "Time")),
        (6, tx("Personalizzato", "Custom")),
    ] {
        if crate::theme::sel_label(ui, app.lcd_mode == k, l).clicked() {
            app.lcd_mode = k;
            ui.close();
        }
    }
    ui.separator();
    if crate::theme::btn(ui, tx("Apri visore battiti grande", "Open Giant Beats Display")).clicked() {
        app.win.giant_beats = true;
        ui.close();
    }
    if crate::theme::btn(ui, tx("Apri visore tempo grande", "Open Giant Time Display")).clicked() {
        app.win.giant_time = true;
        ui.close();
    }
    ui.separator();
    // Logic 13: disattivato finché non c'è uno scarto di vista SMPTE diverso da zero.
    let sy = &app.project.sync;
    let has_offset = sy.separate_view;
    ui.add_enabled_ui(has_offset, |ui| {
        if crate::theme::check_box(ui, &mut app.project.sync.separate_view, tx("Usa scarto vista SMPTE", "Use SMPTE View Offset")).clicked() {
            ui.close();
        }
    });
    ui.separator();
    // Testo del menu dell'LCD di Logic.
    // Testo esatto della 13 (popup_IT_barra_di_controllo_display_LCD.json).
    if crate::theme::btn(ui, tx("Personalizza le barra di controllo e lo schermo…", "Customize Control Bar and Display…")).clicked() {
        app.bar_prefs.open = true;
        ui.close();
    }
    if crate::theme::btn(ui, tx("Applica default", "Apply Defaults")).clicked() {
        app.lcd_mode = 0;
        ui.close();
    }
    if crate::theme::btn(ui, tx("Salva come default", "Save As Defaults")).clicked() {
        ui.close();
    }
}

/// Messaggio di stato temporaneo (4 s) in basso a sinistra, sopra il contenuto: Logic non ha
/// una barra di stato, quindi non si toglie spazio alla finestra.
pub fn status_toast(app: &mut SonoraApp, ctx: &egui::Context) {
    let id = egui::Id::new("sonora_status_toast");
    let now = ctx.input(|i| i.time);
    let (last, t): (String, f64) = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    if last != app.status {
        ctx.data_mut(|d| d.insert_temp(id, (app.status.clone(), now)));
        if last.is_empty() && t == 0.0 && !app.status.is_empty() {
            // Primo fotogramma: il messaggio iniziale (audio, MIDI) non si mostra.
            ctx.data_mut(|d| d.insert_temp(id, (app.status.clone(), -100.0)));
        }
        return;
    }
    let scan = app.plugins.scan_progress.as_ref().map(|(d, t, _)| engine::tf!("Scansione plug-in {}/{}", "Scanning plug-ins {}/{}", d + 1, t));
    let text = if let Some(s) = scan { s } else if !app.status.is_empty() && now - t < 4.0 { app.status.clone() } else { return };
    let screen = ctx.content_rect();
    egui::Area::new(id.with("area")).order(egui::Order::Tooltip).interactable(false).fixed_pos(pos2(screen.left() + 245.0, screen.bottom() - 34.0)).show(ctx, |ui| {
        egui::Frame::new().fill(Color32::from_rgba_unmultiplied(30, 30, 30, 230)).corner_radius(CornerRadius::same(5)).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
            ui.label(RichText::new(text).color(theme::TEXT).size(11.0));
        });
    });
    ctx.request_repaint_after(std::time::Duration::from_millis(250));
}

#[allow(dead_code)]
pub fn status_bar(app: &mut SonoraApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        // Il messaggio si tronca per lasciare spazio alle informazioni a destra.
        let w = (ui.available_width() - 360.0).max(40.0);
        ui.allocate_ui(egui::vec2(w, ui.available_height()), |ui| {
            ui.set_max_width(w);
            ui.add(egui::Label::new(RichText::new(&app.status).color(theme::TEXT_DIM).size(11.0)).truncate());
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(format!("{} · {} Hz", app.audio.device_name, app.audio.sample_rate)).color(theme::TEXT_DIM).size(11.0));
            let act = app.midi.activity.load(std::sync::atomic::Ordering::Relaxed);
            let id = egui::Id::unique("midi_act");
            let (last, t): (u64, f64) = ui.data(|d| d.get_temp(id)).unwrap_or((0, 0.0));
            let now = ui.input(|i| i.time);
            let lit = act != last || now - t < 0.15;
            if act != last {
                ui.data_mut(|d| d.insert_temp(id, (act, now)));
            }
            let midi_label = if app.midi.connected_count() == 0 { tx("MIDI: nessun ingresso", "MIDI: no inputs").to_string() } else { engine::tf!("MIDI: {} ingressi", "MIDI: {} inputs", app.midi.connected_count()) };
            ui.label(RichText::new(midi_label).color(if lit { theme::METER_GREEN } else { theme::TEXT_DIM }).size(11.0));
            let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
            if lit {
                ui.painter().circle_filled(r.center(), 3.5, theme::METER_GREEN);
            } else {
                ui.painter().circle_stroke(r.center(), 3.0, egui::Stroke::new(1.0, theme::TEXT_DIM));
            }
            if let Some((d, t, _)) = &app.plugins.scan_progress {
                ui.label(RichText::new(engine::tf!("Scansione plug-in {}/{}", "Scanning plug-ins {}/{}", d + 1, t)).color(theme::ACCENT).size(11.0));
            }
            if app.musical_typing {
                ui.label(RichText::new(engine::tf!("Tastiera musicale attiva · ottava {}", "Musical Typing on · octave {}", app.typing_octave)).color(theme::ACCENT).size(11.0));
            }
        });
    });
}

/// Tonalità abbreviata come nell'LCD di Logic 13: "C mag", "A min" (la 13 usa le lettere anche in
/// italiano: AX «Armatura C Maggiore»; in inglese "C maj").
pub fn short_key(root: u8, minor: bool) -> String {
    const IT: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
    const EN: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
    let r = (root % 12) as usize;
    engine::tf!("{} {}", "{} {}", tx(IT[r], EN[r]), if minor { tx("min", "min") } else { tx("mag", "maj") })
}

/// Varispeed nell'LCD personalizzato: pulsante, modalità (parte alta) e valore con unità
/// (parte bassa), come in Logic.
fn varispeed_display(app: &mut SonoraApp, ui: &mut Ui) {
    use engine::varispeed::{VarispeedMode as M, VarispeedUnit as U};
    let bpm = app.project.bpm_at(app.position().max(0.0) as u64);
    let mut v = app.project.varispeed;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.horizontal(|ui| {
            if crate::theme::sel_label(ui, v.on, RichText::new(tx("Cambio velocità e tono", "Varispeed")).font(FontId::monospace(9.5))).on_hover_text(tx("Varispeed attivo/disattivo", "Varispeed On/Off")).clicked() {
                v.on = !v.on;
            }
            let ml = |m: M| match m {
                M::SpeedOnly => tx("Solo velocità", "Speed Only"),
                M::Varispeed => tx("Varispeed (velocità e intonazione)", "Varispeed (Speed and Pitch)"),
                M::VarispeedMidi => tx("Varispeed e MIDI", "Varispeed and MIDI"),
            };
            let short = match v.mode {
                M::SpeedOnly => tx("VELOCITÀ", "SPEED"),
                M::Varispeed => "VARISPEED",
                M::VarispeedMidi => tx("VARI+MIDI", "VARI+MIDI"),
            };
            let r = ui.add(egui::Label::new(RichText::new(short).font(FontId::monospace(9.0)).color(theme::TEXT_DIM)).sense(Sense::click()));
            egui::Popup::menu(&r).show(|ui| {
                for m in [M::SpeedOnly, M::Varispeed, M::VarispeedMidi] {
                    if crate::theme::sel_label(ui, v.mode == m, ml(m)).clicked() {
                        v.mode = m;
                        ui.close();
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            // Valore: trascina in verticale o doppio clic per scrivere.
            let mut val = v.value_in(v.unit, bpm);
            let (range, speed, dec) = match v.unit {
                U::Percent => (-50.0..=100.0, 0.2, 1),
                U::Bpm => (bpm * 0.5..=bpm * 2.0, 0.2, 1),
                U::Detune => (-12.0..=12.0, 0.01, 2),
                U::Tuning => (220.0..=880.0, 0.2, 1),
            };
            let r = ui.add(egui::DragValue::new(&mut val).range(range).speed(speed).fixed_decimals(dec).custom_formatter(|_, _| v.text(bpm)));
            if r.changed() {
                v.set_from(v.unit, val, bpm);
            }
            let ul = |u: U| match u {
                U::Percent => tx("Percentuale (%)", "Percentage (%)"),
                U::Bpm => tx("Ritmo risultante (bpm)", "Resulting Tempo (bpm)"),
                U::Detune => tx("Scordatura (st)", "Detune (st)"),
                U::Tuning => tx("Riferimento di accordatura (Hz)", "Tuning Reference (Hz)"),
            };
            let (gr, r) = ui.allocate_exact_size(vec2(12.0, 14.0), Sense::click());
            crate::widgets::paint_glyph(ui.painter(), gr.center(), crate::widgets::Glyph::ChevronDown, theme::TEXT_DIM);
            let r = r.on_hover_text(tx("Unità di misura", "Unit of measurement"));
            egui::Popup::menu(&r).show(|ui| {
                for u in [U::Percent, U::Bpm, U::Detune, U::Tuning] {
                    if crate::theme::sel_label(ui, v.unit == u, ul(u)).clicked() {
                        v.unit = u;
                        ui.close();
                    }
                }
            });
        });
    });
    if v != app.project.varispeed {
        app.project.varispeed = v;
    }
}

/// Numero di misura dell'LCD come in Logic: tre cifre, gli zeri iniziali a parte (spenti).
pub fn lcd_bar_digits(bar: u64) -> (String, String) {
    let d = bar.to_string();
    let z = "0".repeat(3usize.saturating_sub(d.len()));
    (z, d)
}

/// Ritmo mostrato nell'LCD: intero se non ha decimali («120»), altrimenti con un decimale.
pub fn lcd_bpm_text(bpm: f64) -> String {
    if (bpm - bpm.round()).abs() < 0.05 { format!("{:.0}", bpm) } else { format!("{:.1}", bpm) }
}

/// Valore scritto nel campo Ritmo dell'LCD: accetta la virgola o il punto decimale, limita a
/// 5…990 BPM come Logic; testo non numerico = nessun cambio.
pub fn parse_lcd_bpm(txt: &str) -> Option<f64> {
    let v = txt.replace(',', ".").trim().parse::<f64>().ok()?;
    if !v.is_finite() {
        return None;
    }
    Some(((v.clamp(5.0, 990.0)) * 10_000.0).round() / 10_000.0)
}

/// Separatore verticale fra i segmenti dell'LCD.
fn lcd_sep(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(1.0, 31.0), Sense::hover());
    ui.painter().line_segment([r.center_top() + vec2(0.0, 3.0), r.center_bottom() - vec2(0.0, 3.0)], egui::Stroke::new(1.0, Color32::from_gray(58)));
}

/// Segmento Ritmo: valore senza riquadro (trascina in verticale, doppio clic per scrivere),
/// modalità Smart Tempo sotto (clic: menu) ed etichetta RITMO.
fn tempo_segment(app: &mut SonoraApp, ui: &mut Ui, pos: u64) {
    tempo_segment_g(app, ui, pos, &SEG_SMALL)
}

/// Geometria di un segmento dell'LCD: dimensione e quote dei testi (dal bordo superiore).
struct SegGeom {
    size: egui::Vec2,
    /// Quota (centro) del valore, della riga intermedia e dell'etichetta in basso.
    y_value: f32,
    y_mid: f32,
    y_label: f32,
    value_font: f32,
    mid_font: f32,
    label_font: f32,
    /// Valore e riga intermedia in semigrassetto (LCD di Logic).
    bold: bool,
}
const SEG_SMALL: SegGeom = SegGeom { size: egui::Vec2::new(48.0, 31.0), y_value: 8.0, y_mid: 17.5, y_label: 26.5, value_font: 14.0, mid_font: 7.5, label_font: 7.5, bold: false };
/// Logic, LCD «Battute e progetto» (PNG base_finestra_principale: «120» centro y 41, «MANTIENI» 55,5,
/// «RITMO» 68,5; «4/4» 41,5, «Do mag» 60; LCD da y 28).
const SEG_BASE: SegGeom = SegGeom { size: egui::Vec2::new(63.0, 48.0), y_value: 13.5, y_mid: 28.0, y_label: 41.0, value_font: 14.0, mid_font: 8.0, label_font: 8.0, bold: true };

fn lcd_font(size: f32, bold: bool) -> FontId {
    if bold { FontId::new(size, egui::FontFamily::Name("bold".into())) } else { FontId::proportional(size) }
}

fn tempo_segment_g(app: &mut SonoraApp, ui: &mut Ui, pos: u64, g: &SegGeom) {
    let (rect, resp) = ui.allocate_exact_size(g.size, Sense::click_and_drag());
    let id = ui.id().with("lcd_bpm_edit");
    let mut editing: Option<String> = ui.data(|d| d.get_temp(id));
    let now = app.project.bpm_at(pos);
    if resp.double_clicked() {
        editing = Some(lcd_bpm_text(app.project.bpm));
    }
    if let Some(txt) = editing.as_mut() {
        // Campo di modifica leggibile: fondo scuro un po' più chiaro dell'LCD, testo dell'LCD con
        // il carattere del valore. Invio applica, Esc annulla, clic altrove applica (come Logic).
        let enter = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        let esc = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let fr = egui::Rect::from_center_size(pos2(rect.center().x, rect.top() + g.y_value), vec2(rect.width() - 4.0, g.value_font + 6.0));
        ui.painter().rect_filled(fr, 3.0, Color32::from_rgb(0x3a, 0x40, 0x4c));
        let te = ui.put(
            fr,
            egui::TextEdit::singleline(txt)
                .frame(egui::Frame::NONE)
                .horizontal_align(egui::Align::Center)
                .vertical_align(egui::Align::Center)
                .text_color(theme::LCD_TEXT)
                .font(lcd_font(g.value_font, g.bold))
                .margin(vec2(0.0, 0.0))
                .desired_width(fr.width()),
        );
        let start_id = id.with("started");
        if !ui.data(|d| d.get_temp::<bool>(start_id).unwrap_or(false)) {
            te.request_focus();
            // Come Logic: all'apertura il valore è tutto selezionato, si scrive sopra.
            if let Some(mut st) = egui::text_edit::TextEditState::load(ui.ctx(), te.id) {
                st.cursor.set_char_range(Some(egui::text_selection::CCursorRange::select_all_str(txt)));
                st.store(ui.ctx(), te.id);
            } else {
                let mut st = egui::text_edit::TextEditState::default();
                st.cursor.set_char_range(Some(egui::text_selection::CCursorRange::select_all_str(txt)));
                st.store(ui.ctx(), te.id);
            }
            ui.data_mut(|d| d.insert_temp(start_id, true));
        }
        if esc {
            editing = None;
        } else if enter || te.lost_focus() {
            if let Some(v) = parse_lcd_bpm(txt) {
                app.project.bpm = v;
            }
            editing = None;
        }
        if editing.is_none() {
            ui.data_mut(|d| d.remove::<bool>(start_id));
        }
    } else {
        if resp.dragged() {
            app.project.bpm = ((app.project.bpm - resp.drag_delta().y as f64 * 0.2) * 10.0).round().clamp(50.0, 9900.0) / 10.0;
        }
        ui.painter().text(pos2(rect.center().x, rect.top() + g.y_value), Align2::CENTER_CENTER, lcd_bpm_text(now), lcd_font(g.value_font, g.bold), theme::LCD_TEXT);
    }
    ui.data_mut(|d| match &editing {
        Some(t) => {
            d.insert_temp(id, t.clone());
        }
        None => d.remove::<String>(id),
    });
    let mode = match app.project.smart_tempo_mode {
        engine::SmartTempoMode::KeepProject => tx("MANTIENI", "KEEP"),
        _ => tx("ADATTA", "ADAPT"),
    };
    let mr = egui::Rect::from_center_size(pos2(rect.center().x, rect.top() + g.y_mid), vec2(rect.width(), 9.0));
    ui.painter().text(mr.center(), Align2::CENTER_CENTER, mode, lcd_font(g.mid_font, g.bold), theme::LCD_TEXT);
    let mresp = ui.interact(mr, id.with("mode"), Sense::click()).on_hover_text(tx("Modalità Smart Tempo", "Smart Tempo mode"));
    egui::Popup::menu(&mresp).show(|ui| {
        for m in engine::SmartTempoMode::ALL {
            if crate::theme::sel_label(ui, app.project.smart_tempo_mode == m, m.label()).clicked() {
                app.project.smart_tempo_mode = m;
                ui.close();
            }
        }
    });
    ui.painter().text(pos2(rect.center().x, rect.top() + g.y_label), Align2::CENTER_CENTER, tx("RITMO", "TEMPO"), lcd_font(g.label_font, g.bold), if g.bold { LCD_LABEL } else { theme::TEXT_DIM });
    let _ = resp.on_hover_text(tx("Ritmo (BPM): trascina o fai doppio clic per scrivere", "Tempo (BPM): drag or double-click to type"));
}

/// Segmento Metro e tonalità: «4/4» (clic: menu del metro) e «Do mag» sotto.
fn sig_segment(app: &mut SonoraApp, ui: &mut Ui, pos: u64, custom: Option<&crate::controlbar::LcdCustom>) {
    sig_segment_g(app, ui, pos, custom, &SegGeom { size: vec2(50.0, 31.0), y_mid: 22.0, mid_font: 12.0, ..SEG_SMALL })
}

fn sig_segment_g(app: &mut SonoraApp, ui: &mut Ui, pos: u64, custom: Option<&crate::controlbar::LcdCustom>, g: &SegGeom) {
    let (rect, resp) = ui.allocate_exact_size(g.size, Sense::click());
    let cur = app.project.sig_at(pos);
    ui.painter().text(pos2(rect.center().x, rect.top() + g.y_value), Align2::CENTER_CENTER, format!("{}/{}", cur.0, cur.1), lcd_font(g.value_font, g.bold), theme::LCD_TEXT);
    let k = app.project.key_at(pos);
    let mut key = short_key(k.root, k.minor);
    if custom.is_some_and(|c| c.key) {
        let end = app.project.bar_at(app.project.song_end.max(app.project.end_tick())).index + 1;
        key = format!("{key} · {end}");
    }
    if custom.is_none_or(|c| c.key) {
        ui.painter().text(pos2(rect.center().x, rect.top() + g.y_mid), Align2::CENTER_CENTER, key, lcd_font(g.mid_font, g.bold), theme::LCD_TEXT);
    }
    let mut sig = (app.project.beats_per_bar, app.project.beat_unit);
    egui::Popup::menu(&resp).show(|ui| {
        ui.label(RichText::new(tx("Metro iniziale", "Initial time signature")).size(10.5).color(theme::TEXT_DIM));
        for (b, u) in [(2u32, 4u32), (3, 4), (4, 4), (5, 4), (6, 4), (7, 4), (3, 8), (5, 8), (6, 8), (7, 8), (9, 8), (12, 8)] {
            if crate::theme::sel_value(ui, &mut sig, (b, u), format!("{b}/{u}")).clicked() {
                ui.close();
            }
        }
    });
    if sig != (app.project.beats_per_bar, app.project.beat_unit) {
        app.project.beats_per_bar = sig.0;
        app.project.beat_unit = sig.1;
        app.project.normalize_signatures();
    }
}

#[cfg(test)]
mod lcd_tests {
    #[test]
    fn cifre_e_ritmo_dell_lcd() {
        assert_eq!(super::lcd_bar_digits(3), ("00".to_string(), "3".to_string()));
        assert_eq!(super::lcd_bar_digits(128), (String::new(), "128".to_string()));
        assert_eq!(super::lcd_bpm_text(120.0), "120");
        assert_eq!(super::lcd_bpm_text(97.5), "97.5");
    }
}

#[cfg(test)]
mod lcd_tempo_tests {
    use super::*;

    #[test]
    fn parse_lcd_bpm_come_logic() {
        assert_eq!(parse_lcd_bpm("98"), Some(98.0));
        assert_eq!(parse_lcd_bpm(" 97,5 "), Some(97.5));
        assert_eq!(parse_lcd_bpm("2000"), Some(990.0));
        assert_eq!(parse_lcd_bpm("1"), Some(5.0));
        assert_eq!(parse_lcd_bpm("abc"), None);
    }

    /// Ritmo scritto nell'LCD: Invio applica, Esc annulla (campo chiuso in entrambi i casi).
    #[test]
    fn ritmo_lcd_invio_applica_esc_annulla() {
        let mut app = SonoraApp::new(None);
        app.project.bpm = 120.0;
        let ctx = egui::Context::default();
        let key = |k| egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        let mut frame = |app: &mut SonoraApp, start: Option<&str>, ev: Vec<egui::Event>| -> bool {
            let ri = egui::RawInput { events: ev, screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() };
            let mut open = false;
            let mut out = ctx.run_ui(ri, |ui| {
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    let id = ui.id().with("lcd_bpm_edit");
                    if let Some(s) = start {
                        ui.data_mut(|d| d.insert_temp(id, s.to_string()));
                    }
                    tempo_segment_g(app, ui, 0, &SEG_BASE);
                    open = ui.data(|d| d.get_temp::<String>(id)).is_some();
                });
            });
            out.textures_delta.clear();
            open
        };
        assert!(frame(&mut app, Some("98"), vec![]));
        assert!(frame(&mut app, None, vec![]));
        assert_eq!(app.project.bpm, 120.0, "senza Invio il valore non cambia");
        assert!(!frame(&mut app, None, vec![key(egui::Key::Enter)]), "Invio chiude il campo");
        assert_eq!(app.project.bpm, 98.0, "Invio applica il ritmo scritto");
        assert!(frame(&mut app, Some("150"), vec![]));
        assert!(!frame(&mut app, None, vec![key(egui::Key::Escape)]), "Esc chiude il campo");
        assert_eq!(app.project.bpm, 98.0, "Esc annulla");
    }
}
