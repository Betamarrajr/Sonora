//! Parità del Piano roll e della Partitura con Logic Pro (audit del 20/11): tabelle misurate e
//! test che confrontano menu locali, colori e geometria con i dati AX.

use eframe::egui::Key;

/// Stati dei menu locali e della barra di Piano roll e Partitura (default = dump AX del 20/11).
#[derive(Clone, Debug)]
pub struct EdState {
    /// Piano roll ▸ Vista ▸ Trasposizione regione (le note si vedono trasposte come suonano).
    pub pr_region_transpose: bool,
    /// Vista ▸ Righello secondario / Mostra Tracce globali (piano roll).
    pub pr_sec_ruler: bool,
    pub pr_globals: bool,
    /// Pulsante «Modalità contratta» (solo tracce con nomi delle percussioni).
    pub pr_collapse: bool,
    /// Uscita MIDI (anteprima nota): ascolto delle note cliccate o spostate.
    pub midi_out: bool,
    /// Segui testina di riproduzione nel piano roll e nella partitura (acceso, AX True).
    pub pr_follow: bool,
    pub sc_follow: bool,
    /// Zoom orizzontale automatico del piano roll (acceso): la regione riempie la vista.
    pub pr_auto_zoom: bool,
    /// Stato dello zoom automatico al fotogramma prima, zoom (pt per battito, scorrimento) da
    /// ripristinare spegnendolo e valore impostato dallo zoom automatico (se cambia altrove lo
    /// zoom è manuale e lo zoom automatico si spegne).
    pub pr_auto_was: bool,
    pub pr_zoom_saved: Option<(f32, f32)>,
    pub pr_auto_set: Option<f32>,
    /// Zoom verticale del piano roll (cursore 0…1, AX 0,667 = righe da 16 pt).
    pub pr_vzoom: f32,
    /// Partitura ▸ Vista ▸ Link: 0 non attivo, 1 stesso livello, 2 contenuto.
    pub sc_link: u8,
    /// Partitura ▸ Vista ▸ Colori: 0 normale, 1 tono, 2 velocity, 3 voce, 4 bianco e nero.
    pub sc_colors: u8,
    pub sc_margins: bool,
    pub sc_page_pairs: bool,
    pub sc_page_rulers: bool,
    /// Barre di durata: 0 non attivo, 1 note selezionate, 2 tutte.
    pub sc_dur_bars: u8,
    /// Guide: 0 non attivo, 1 oggetti trascinati, 2 selezionati, 3 tutti.
    pub sc_guides: u8,
    pub sc_expand_folders: bool,
    pub sc_expand_poly: bool,
    pub sc_sec_ruler: bool,
    pub sc_globals: bool,
    pub sc_auto_zoom_v: bool,
    /// Attributi testo ▸ Allinea: 0…2 locale sinistra/centro/destra, 3…5 pagina.
    pub sc_text_align: u8,
    /// Editor «Ritmo smart» delle regioni MIDI: modalità Suggerimento (altrimenti Marcatori),
    /// Aggancia (la vista segue la testina), sovrapposizione della curva del tempo, zoom (pt per
    /// battito), scorrimento, marcatore trascinato, applicazione automatica delle modifiche.
    pub st_hint_mode: bool,
    pub st_catch: bool,
    pub st_curve: bool,
    pub st_ppb: f32,
    pub st_scroll: f32,
    pub st_drag: Option<usize>,
    pub st_auto_apply: bool,
}

impl Default for EdState {
    fn default() -> Self {
        EdState {
            pr_region_transpose: true,
            pr_sec_ruler: false,
            pr_globals: false,
            pr_collapse: false,
            midi_out: true,
            pr_follow: true,
            sc_follow: true,
            pr_auto_zoom: true,
            pr_auto_was: false,
            pr_zoom_saved: None,
            pr_auto_set: None,
            pr_vzoom: 0.6667,
            sc_link: 2,
            sc_colors: 0,
            sc_margins: false,
            sc_page_pairs: false,
            sc_page_rulers: false,
            sc_dur_bars: 0,
            sc_guides: 1,
            sc_expand_folders: true,
            sc_expand_poly: false,
            sc_sec_ruler: false,
            sc_globals: false,
            sc_auto_zoom_v: false,
            sc_text_align: 0,
            st_hint_mode: true,
            st_catch: true,
            st_curve: false,
            st_ppb: 60.0,
            st_scroll: 0.0,
            st_drag: None,
            st_auto_apply: true,
        }
    }
}

/// Scorciatoia di Windows per un tasto di Logic senza comando di Sonora (⌘ → Ctrl, ⌥ → Alt,
/// ⌃ → Ctrl+Alt, come kcatalog.rs).
pub fn sc(key: Key, cmd: bool, shift: bool, opt: bool, ctl: bool) -> String {
    crate::keys::Binding::new(key, cmd || ctl, shift, opt || ctl).text()
}

/// Altezza della riga di un semitono nel Piano roll in funzione del cursore Zoom verticale
/// (AX: 0,667 → 16 pt; estremi 6 e 32 pt).
pub fn pr_row_h(f: f32) -> f32 {
    let f = f.clamp(0.0, 1.0);
    if f <= 0.6667 { 6.0 + (16.0 - 6.0) * f / 0.6667 } else { 16.0 + (32.0 - 16.0) * (f - 0.6667) / 0.3333 }
}

/// Colori della velocity misurati in Logic (ax/misure/velocity_colori_nota_selezionata_raw.json):
/// (base, riempimento della nota selezionata) per le velocity 1…127.
#[rustfmt::skip]
pub const VELOCITY_COLORS: [(u32, u32); 127] = [
    (0x733eb3, 0xdcbfff), (0x733eb3, 0xdcbfff), (0x6d3eb3, 0xd9bfff), (0x673eb3, 0xd6bfff), (0x613eb3, 0xd2bfff), (0x5b3eb3, 0xcfbfff),
    (0x583eb3, 0xcdbfff), (0x523eb3, 0xcabfff), (0x4c3eb3, 0xc7bfff), (0x463eb3, 0xc3bfff), (0x403eb3, 0xc0bfff), (0x3e40b3, 0xbfc0ff),
    (0x3e46b3, 0xbfc3ff), (0x3e4cb3, 0xbfc7ff), (0x3e52b3, 0xbfcaff), (0x3e58b3, 0xbfcdff), (0x3f5bb3, 0xbfcfff), (0x3f5fb3, 0xbfd1ff),
    (0x3f63b3, 0xbfd3ff), (0x3f67b3, 0xbfd6ff), (0x3f6bb3, 0xbfd8ff), (0x3f6fb3, 0xbfdaff), (0x3f73b3, 0xbfdcff), (0x3f77b3, 0xbfdeff),
    (0x3f78b3, 0xbfdfff), (0x3f7cb3, 0xbfe1ff), (0x3f80b3, 0xbfe3ff), (0x3f84b3, 0xbfe5ff), (0x3f88b3, 0xbfe8ff), (0x3f8cb3, 0xbfeaff),
    (0x3f90b3, 0xbfecff), (0x3f94b3, 0xbfeeff), (0x3f96b3, 0xbfefff), (0x3f99b3, 0xbff1ff), (0x3f9db3, 0xbff3ff), (0x3fa1b3, 0xbff5ff),
    (0x3fa5b3, 0xbff8ff), (0x3fa9b3, 0xbffaff), (0x3fadb3, 0xbffcff), (0x3fb1b3, 0xbffeff), (0x3fb3b3, 0xbfffff), (0x3fb3af, 0xbffffd),
    (0x3fb3ab, 0xbffffb), (0x3fb3a7, 0xbffff9), (0x3fb3a3, 0xbffff7), (0x3fb39f, 0xbffff4), (0x3fb39b, 0xbffff2), (0x3fb396, 0xbfffef),
    (0x3fb392, 0xbfffed), (0x3fb38e, 0xbfffeb), (0x3fb38a, 0xbfffe9), (0x3fb388, 0xbfffe8), (0x3fb384, 0xbfffe5), (0x3fb380, 0xbfffe3),
    (0x3fb37c, 0xbfffe1), (0x3fb37a, 0xbfffe0), (0x3fb377, 0xbfffde), (0x3fb373, 0xbfffdc), (0x3fb36f, 0xbfffda), (0x3fb36d, 0xbfffd9),
    (0x3fb369, 0xbfffd7), (0x3fb365, 0xbfffd5), (0x3fb363, 0xbfffd3), (0x3fb35f, 0xbfffd1), (0x3fb35b, 0xbfffcf), (0x3fb358, 0xbfffcd),
    (0x3fb356, 0xbfffcc), (0x3fb352, 0xbfffca), (0x3fb34e, 0xbfffc8), (0x3fb34a, 0xbfffc6), (0x3fb348, 0xbfffc5), (0x3fb344, 0xbfffc2),
    (0x3fb340, 0xbfffc0), (0x3fb33e, 0xbfffbf), (0x46b33e, 0xc3ffbf), (0x4eb33e, 0xc8ffbf), (0x56b33e, 0xccffbf), (0x5cb33e, 0xcfffbf),
    (0x63b33e, 0xd3ffbf), (0x6bb33e, 0xd8ffbf), (0x73b33e, 0xdcffbf), (0x79b33e, 0xdfffbf), (0x80b33e, 0xe3ffbf), (0x88b33e, 0xe8ffbf),
    (0x90b33e, 0xecffbf), (0x96b33e, 0xefffbf), (0x9db33e, 0xf3ffbf), (0xa5b33e, 0xf8ffbf), (0xadb33e, 0xfcffbf), (0xb3b33e, 0xffffbf),
    (0xb3af3e, 0xfffdbf), (0xb3ab3e, 0xfffbbf), (0xb3a73e, 0xfff9bf), (0xb3a33e, 0xfff7bf), (0xb39f3e, 0xfff4bf), (0xb39b3e, 0xfff2bf),
    (0xb3973e, 0xfff0bf), (0xb3943e, 0xffeebf), (0xb3903e, 0xffecbf), (0xb38c3e, 0xffeabf), (0xb3883e, 0xffe8bf), (0xb3843e, 0xffe5bf),
    (0xb3803e, 0xffe3bf), (0xb37c3e, 0xffe1bf), (0xb3783e, 0xffdfbf), (0xb3753e, 0xffddbf), (0xb3733e, 0xffdcbf), (0xb36f3e, 0xffdabf),
    (0xb36d3e, 0xffd9bf), (0xb3693e, 0xffd7bf), (0xb3673e, 0xffd6bf), (0xb3633e, 0xffd3bf), (0xb3613e, 0xffd2bf), (0xb35d3e, 0xffd0bf),
    (0xb35c3e, 0xffcfbf), (0xb5593f, 0xffcdbf), (0xb5573f, 0xffccbf), (0xb5553f, 0xffcbbf), (0xb5513e, 0xffcabf), (0xb84f3e, 0xffc8bf),
    (0xba4e3f, 0xffc7bf), (0xbd4b3e, 0xffc6bf), (0xc2493e, 0xffc5bf), (0xd1423b, 0xffc2bf), (0xe03e38, 0xffc1bf), (0xf23430, 0xffc0bf),
    (0xff2e2e, 0xffbfbf),
];

/// Nomi dei pezzi della batteria sulla tastiera delle tracce Drummer (mappa dell'audit,
/// pianoroll_mappa_batteria_SoCal.json; nomi generici in inglese come in Logic italiano).
pub fn drum_map_name(p: u8) -> Option<&'static str> {
    Some(match p {
        28 => "Crash Left Stop",
        29 => "Crash Right Stop",
        31 => "Hi-Hat Foot Splash",
        32 => "Snare Rimshot Edge",
        33 => "Hi-Hat Foot Close",
        34 => "Snare Edge",
        35 | 36 => "Kick",
        37 => "Snare Sidestick",
        38 => "Snare Center",
        39 => "Hand Claps",
        40 => "Snare Rimshot",
        41 | 43 => "Tom Low",
        42 => "Hi-Hat Closed",
        44 => "Hi-Hat Foot Close",
        45 | 47 => "Tom Mid",
        46 => "Hi-Hat Open",
        48 | 50 => "Tom High",
        49 => "Crash Left",
        51 => "Ride Out",
        52 => "Ride Edge",
        53 => "Ride Bell",
        54 => "Tambourine",
        56 => "Cowbell",
        57 => "Crash Right",
        59 => "Ride In",
        _ => return None,
    })
}

fn rgb(c: u32) -> eframe::egui::Color32 {
    eframe::egui::Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// Colore base della velocity (riempimento della nota non selezionata, bordo e barra della selezionata).
pub fn vel_base(v: u8) -> eframe::egui::Color32 {
    rgb(VELOCITY_COLORS[(v.clamp(1, 127) - 1) as usize].0)
}

/// Riempimento della nota selezionata.
pub fn vel_selected(v: u8) -> eframe::egui::Color32 {
    rgb(VELOCITY_COLORS[(v.clamp(1, 127) - 1) as usize].1)
}

/// Barra della velocity nella nota non selezionata: colore base schiarito verso #ffffbb (v80:
/// #6bb33e → #ebf2aa del PNG, misurato solo a v80).
pub fn vel_bar_light(v: u8) -> eframe::egui::Color32 {
    let b = vel_base(v);
    let mix = |a: u8, t: u8| (a as f32 + (t as f32 - a as f32) * 0.86).round() as u8;
    eframe::egui::Color32::from_rgb(mix(b.r(), 0xff), mix(b.g(), 0xff), mix(b.b(), 0xbb))
}

/// Prima riga (luce) della nota: base schiarita di circa 10 (v80: #6bb33e → #78b94f).
pub fn vel_light_row(c: eframe::egui::Color32) -> eframe::egui::Color32 {
    let l = |a: u8| a.saturating_add(((255 - a as u16) / 11) as u8);
    eframe::egui::Color32::from_rgb(l(c.r()), l(c.g()), l(c.b()))
}

// ------------------------------------------------------------------ cornice degli editor

/// Scorciatoie dei menu locali di Piano roll e Partitura (⌃T Maniglie tempo, ⌃M Silenzia note,
/// ⌥⇧I inspector locale, ⌃⌥⌘R Righello secondario, quelle di Layout…): con l'editor in primo
/// piano la voce che mostra la scorciatoia premuta esegue il suo comando, come in Logic. Le voci
/// legate a un comando di Sonora passano invece dalla mappa dei tasti (Comandi da tastiera).
pub fn local_menu_keys(app: &mut crate::app::SonoraApp, ctx: &eframe::egui::Context) {
    use crate::menubar::Focus;
    match app.menu_focus() {
        Focus::PianoRoll => {
            crate::menumodel::key_fired(app, ctx, &[crate::menubar::edit_piano, crate::pianomenus::functions_mb, crate::pianomenus::view_mb]);
        }
        Focus::Score => {
            let before = app.selected_notes.clone();
            crate::menumodel::key_fired(app, ctx, &[crate::scoremenus::layout_mb, crate::scoremenus::edit_mb, crate::scoremenus::functions_mb, crate::scoremenus::view_mb]);
            if app.selected_notes != before {
                if let Some((t, rg)) = app.selected_region {
                    app.score_sel = app.selected_notes.iter().map(|&i| crate::notation::NoteRef { track: t, region: rg, index: i }).collect();
                }
            }
        }
        Focus::StepSeq => {
            if crate::menumodel::key_fired(app, ctx, &[crate::stepseq::edit_mb, crate::stepseq::functions_mb, crate::stepseq::view_mb]) {
                ctx.input_mut(|i| i.events.retain(|e| !matches!(e, eframe::egui::Event::Key { pressed: true, .. })));
            }
            crate::stepseq::keys(app, ctx);
        }
        Focus::LiveLoops => {
            // Le scorciatoie di Logic che su Windows coincidono con un comando di Sonora (⌃ e ⌥
            // diventano entrambi Alt) restano al comando: la voce mostra solo il tasto.
            let pressed = crate::menumodel::pressed_shortcuts(ctx);
            let taken = pressed.iter().any(|sc| app.keys.map.values().any(|b| b.as_ref().is_some_and(|b| b.text() == *sc)));
            if !taken {
                crate::menumodel::key_fired(app, ctx, &[crate::llmenus::functions_mb, crate::llmenus::view_mb]);
            }
        }
        _ => {}
    }
}

pub mod chrome {
    //! Cornice di Piano roll e Partitura con la geometria dell'AX (finestra principale 1440×900,
    //! editor da y 571: schede a +7, barra a +37…+74, legenda/righello +74…+118).
    use crate::app::{SonoraApp, Tool};
    use crate::menumodel::Mb;
    use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Id, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
    use engine::tx;

    /// Bordo dell'area con il fuoco: Logic 13 #476a8b (2 pt) con una riga interna #171717 (12.3: #82befd).
    pub const FOCUS: Color32 = Color32::from_rgb(0x47, 0x6a, 0x8b);
    /// Logic 13 (PNG pianoroll_regione_vuota_focus_editor_2560x1396): fondo #262626, pillole
    /// #363636 (spente e disattivate #2e2e2e), acceso blu #0667b4, Uscita MIDI verde #067f2d,
    /// Link oro #a08106.
    pub const BAR: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
    pub const SEG_ON: Color32 = Color32::from_rgb(0x06, 0x67, 0xb4);
    pub const LINK_ON: Color32 = Color32::from_rgb(0xa0, 0x81, 0x06);
    pub const OUT_ON: Color32 = Color32::from_rgb(0x06, 0x7f, 0x2d);
    pub const PILL: Color32 = Color32::from_rgb(0x36, 0x36, 0x36);
    pub const PILL_OFF: Color32 = Color32::from_rgb(0x2e, 0x2e, 0x2e);
    /// Altezze (AX 13 `pianoroll_regione_vuota_2560x1396_IT.json`): schede 38 (872…910), barra
    /// 40 (910…950), legenda/righello 45 (950…995: zona del ciclo 24 + striscia della regione 21).
    /// 12.3: 37, 37, 44 e 23.
    pub const HEADER_H: f32 = 38.0;
    pub const BAR_H: f32 = 40.0;
    pub const LEGEND_H: f32 = 45.0;
    pub const RULER_TOP_H: f32 = 24.0;
    /// Larghezze: inspector del piano roll 294 nella 13 (AX: 237…531; 12.3: 238), finestra separata
    /// 290, tastiera 38, colonna della partitura 100, barre di scorrimento 16.
    pub const PR_INSP_W: f32 = 294.0;
    pub const PR_INSP_W_WIN: f32 = 290.0;
    /// Inspector del Piano roll con i nomi della batteria (PNG pianoroll_finestra_default_regione_vuota:
    /// 0…187, tastiera 187…209, nomi fino a 329).
    pub const PR_INSP_W_DRUMS: f32 = 187.0;
    pub const KEYS_W: f32 = 38.0;
    pub const SC_HEAD_W: f32 = 100.0;
    pub const SCROLL: f32 = 16.0;

    /// Bordo azzurro di 2 pt dell'area con il fuoco (PNG: #82befd).
    pub fn focus_frame(ui: &Ui, r: Rect) {
        ui.painter().rect_stroke(r, 0.0, Stroke::new(2.0, FOCUS), StrokeKind::Inside);
        ui.painter().rect_stroke(r.shrink(2.0), 0.0, Stroke::new(1.0, Color32::from_rgb(0x17, 0x17, 0x17)), StrokeKind::Inside);
    }

    /// Riga delle schede (Piano roll · Partitura · Ritmo smart), controllo segmentato 128/127/127
    /// centrato, alto 22 a +7 (PNG: attiva #276eb8, spente #3c3c3c, divisori #303030).
    pub fn header(app: &mut SonoraApp, ui: &mut Ui, r: Rect) {
        // Logic 13: gruppo 384×26 centrato a +5 (#363636, raggio 7), pulsanti 126×24 a +6, scelto
        // blu #0667b4, divisori #4a4a4a; nessuna linea fra schede e barra.
        let p = ui.painter();
        p.rect_filled(r, 0.0, BAR);
        let w = [126.0, 126.0, 126.0];
        let x0 = (r.center().x - 190.5).round();
        let all = Rect::from_min_size(pos2(x0, r.top() + 5.0), vec2(384.0, 26.0));
        p.rect_filled(all, CornerRadius::same(7), PILL);
        let y = r.top() + 6.0;
        let labels = [tx("Piano roll", "Piano Roll"), tx("Partitura", "Score"), tx("Ritmo smart", "Smart Tempo")];
        let cur = match app.pr_editor_tab {
            3 => 1,
            4 => 2,
            _ => 0,
        };
        let mut x = x0 + 2.0;
        for (k, (wk, l)) in w.iter().zip(labels).enumerate() {
            let sr = Rect::from_min_size(pos2(x, y), vec2(*wk, 24.0));
            if k == cur {
                p.rect_filled(sr, CornerRadius::same(6), SEG_ON);
            } else if k > 0 && k != cur + 1 {
                p.line_segment([pos2(x - 0.5, y + 5.0), pos2(x - 0.5, y + 19.0)], Stroke::new(1.0, Color32::from_rgb(0x4a, 0x4a, 0x4a)));
            }
            p.text(sr.center(), Align2::CENTER_CENTER, l, FontId::proportional(13.0), Color32::WHITE);
            let resp = ui.interact(sr, Id::unique(("ed_tab", k)), Sense::click());
            if resp.clicked() {
                match k {
                    0 => app.pr_editor_tab = 0,
                    1 => app.pr_editor_tab = 3,
                    // Ritmo smart: editor «Ritmo smart» della regione MIDI (stmidi.rs).
                    _ => app.pr_editor_tab = 4,
                }
            }
            x += wk + 1.0;
        }
    }

    /// Pulsante a interruttore della barra (37×26 nella 13): pillola #363636 raggio 7 (#2e2e2e se
    /// disattivato), acceso nel colore dato.
    pub fn toggle(ui: &mut Ui, r: Rect, on: bool, on_col: Color32, en: bool, id: &str, tip: &str, icon: impl FnOnce(&egui::Painter, egui::Pos2, Color32)) -> bool {
        let p = ui.painter();
        p.rect_filled(r, CornerRadius::same(7), if on { on_col } else if en { PILL } else { PILL_OFF });
        icon(p, r.center(), if en { Color32::WHITE } else { Color32::from_gray(0x6a) });
        let resp = ui.interact(r, Id::unique(id), if en { Sense::click() } else { Sense::hover() }).on_hover_text(tip);
        en && resp.clicked()
    }

    /// Due segmenti affiancati (33 + 32) con accensioni indipendenti.
    pub fn pair(ui: &mut Ui, r: [Rect; 2], on: [bool; 2], cols: [Color32; 2]) {
        let all = r[0].union(r[1]);
        let p = ui.painter();
        p.rect_filled(all, CornerRadius::same(7), PILL);
        for k in 0..2 {
            if on[k] {
                p.rect_filled(r[k], CornerRadius::same(7), cols[k]);
            }
        }
        if !on[0] && !on[1] {
            p.line_segment([pos2(r[1].left() + 0.5, r[1].top() + 5.0), pos2(r[1].left() + 0.5, r[1].bottom() - 5.0)], Stroke::new(1.0, Color32::from_rgb(0x4a, 0x4a, 0x4a)));
        }
    }

    /// Menu locali segmentati (Modifica · Funzioni · Vista …) con il costruttore `Mb`.
    pub fn menus(app: &mut SonoraApp, ui: &mut Ui, items: &[(Rect, &str)], f: &mut dyn FnMut(&mut SonoraApp, usize, &mut Mb)) {
        crate::timeline::seg_group(ui, &items.iter().map(|m| m.0).collect::<Vec<_>>(), &vec![false; items.len()]);
        for (k, (rect, label)) in items.iter().enumerate() {
            let resp = crate::timeline::seg_menu_button(ui, *rect, label, 40 + k);
            egui::Popup::menu(&resp).show(|ui| {
                // Logic 13: icone nel menu locale Modifica (il primo).
                let _icons = crate::theme::MenuIconsOn::new(k == 0);
                let mut m = Mb::ui(ui);
                f(app, k, &mut m);
            });
        }
    }

    /// Strumenti «Clic sinistro» e «Comando-clic» (44 + 43).
    pub fn tools(ui: &mut Ui, r: [Rect; 2], left: &mut Tool, cmd: &mut Tool) -> bool {
        crate::timeline::seg_group(ui, &r, &[false, false]);
        ui.scope_builder(egui::UiBuilder::new().max_rect(r[0]), |ui| {
            crate::timeline::tool_picker(ui, left, &Tool::PIANO, tx("Strumento “Clic sinistro”", "Left-click Tool"));
        });
        let mut ch = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(r[1]), |ui| {
            ch = crate::timeline::tool_picker(ui, cmd, &Tool::PIANO, tx("Strumento “Comando-clic”", "Command-click Tool"));
        });
        ch
    }

    // --- icone disegnate (niente glifi dei font) ---------------------------------------------

    /// Modalità contratta: riga centrale con due frecce che vi puntano.
    pub fn ic_collapse(p: &egui::Painter, c: egui::Pos2, col: Color32) {
        let s = Stroke::new(1.3, col);
        p.line_segment([c + vec2(-6.0, 0.0), c + vec2(6.0, 0.0)], s);
        for d in [-1.0f32, 1.0] {
            p.line_segment([c + vec2(0.0, 7.0 * d), c + vec2(0.0, 2.5 * d)], s);
            p.line_segment([c + vec2(-2.5, 5.0 * d), c + vec2(0.0, 2.5 * d)], s);
            p.line_segment([c + vec2(2.5, 5.0 * d), c + vec2(0.0, 2.5 * d)], s);
        }
    }

    /// Automazione del piano roll: linea spezzata con due nodi.
    pub fn ic_auto(p: &egui::Painter, c: egui::Pos2, col: Color32) {
        crate::widgets::paint_glyph(p, c, crate::widgets::Glyph::AutoLane, col);
    }

    /// Presa MIDI (5 poli) con freccia entrante (`out` falso) o uscente.
    pub fn ic_midi(p: &egui::Painter, c: egui::Pos2, col: Color32, out: bool) {
        let s = Stroke::new(1.3, col);
        let cc = c + vec2(if out { -2.0 } else { 2.0 }, 0.0);
        p.circle_stroke(cc, 6.0, s);
        for a in [-150.0f32, -90.0, -30.0, 30.0, 150.0] {
            let r = a.to_radians();
            p.circle_filled(cc + vec2(r.cos(), r.sin()) * 3.4, 0.8, col);
        }
        let x = if out { cc.x + 7.5 } else { cc.x - 11.0 };
        p.line_segment([pos2(x, c.y - 3.0), pos2(x + 3.5, c.y)], s);
        p.line_segment([pos2(x, c.y + 3.0), pos2(x + 3.5, c.y)], s);
    }

    pub fn ic_follow(p: &egui::Painter, c: egui::Pos2, col: Color32) {
        crate::widgets::paint_glyph(p, c, crate::widgets::Glyph::FollowPlayhead, col);
    }

    /// Link: due anelli di catena in diagonale.
    pub fn ic_link(p: &egui::Painter, c: egui::Pos2, col: Color32) {
        let s = Stroke::new(1.6, col);
        for d in [-1.0f32, 1.0] {
            let o = c + vec2(2.6 * d, -2.6 * d);
            let pts: Vec<egui::Pos2> = (0..=24)
                .map(|i| {
                    let t = i as f32 / 24.0 * std::f32::consts::TAU;
                    let (x, y) = (5.2 * t.cos(), 2.6 * t.sin());
                    let a = -std::f32::consts::FRAC_PI_4;
                    o + vec2(x * a.cos() - y * a.sin(), x * a.sin() + y * a.cos())
                })
                .collect();
            p.add(Shape::line(pts, s));
        }
    }

    pub fn ic_autozoom_h(p: &egui::Painter, c: egui::Pos2, col: Color32) {
        crate::widgets::paint_glyph(p, c, crate::widgets::Glyph::AutoZoomH, col);
    }

    pub fn ic_autozoom_v(p: &egui::Painter, c: egui::Pos2, col: Color32) {
        crate::widgets::paint_glyph(p, c, crate::widgets::Glyph::AutoZoomV, col);
    }

    /// Vista della partitura: 0 lineare (rigo lungo), 1 a più righe, 2 pagine.
    pub fn ic_view(p: &egui::Painter, c: egui::Pos2, col: Color32, k: u8) {
        let s = Stroke::new(1.2, col);
        match k {
            0 => {
                p.rect_stroke(Rect::from_center_size(c, vec2(14.0, 9.0)), 1.0, s, StrokeKind::Inside);
                p.line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 0.0)], s);
            }
            1 => {
                for y in [-4.0, -1.3, 1.3, 4.0] {
                    p.line_segment([c + vec2(-6.5, y), c + vec2(6.5, y)], s);
                }
            }
            _ => {
                p.rect_stroke(Rect::from_center_size(c, vec2(10.0, 13.0)), 1.0, s, StrokeKind::Inside);
                for y in [-3.0, 0.0, 3.0] {
                    p.line_segment([c + vec2(-3.0, y), c + vec2(3.0, y)], s);
                }
            }
        }
    }

    /// Pulsante a comparsa (Allinea: Smart) 237×23: fondo #585858, testo 13 pt, frecce su/giù.
    pub fn popup_button(ui: &mut Ui, r: Rect, text: &str, id: &str) -> egui::Response {
        let resp = ui.interact(r, Id::unique(id), Sense::click());
        let p = ui.painter();
        // Logic 13: pillola #363636 raggio 7, testo a +12.
        p.rect_filled(r, CornerRadius::same(7), PILL);
        p.text(pos2(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, text, FontId::proportional(13.0), Color32::WHITE);
        let s = Stroke::new(1.2, Color32::from_gray(0xd0));
        let x = r.right() - 12.0;
        let cy = r.center().y;
        for d in [-1.0f32, 1.0] {
            p.line_segment([pos2(x - 3.0, cy + 1.5 * d), pos2(x, cy + 4.5 * d)], s);
            p.line_segment([pos2(x + 3.0, cy + 1.5 * d), pos2(x, cy + 4.5 * d)], s);
        }
        resp
    }

    /// Voci del menu Allinea del piano roll e della partitura.
    pub fn snap_items(ui: &mut Ui, snap: &mut crate::snap::Snap) {
        let mut vals: Vec<crate::snap::SnapValue> = crate::snap::SnapValue::TRACKS[..6].to_vec();
        vals.extend_from_slice(&crate::snap::SnapValue::NOTES);
        if ui.add(crate::theme::selb(ui, snap.on, tx("Allinea alla griglia", "Snap to Grid")).shortcut_text("Ctrl+G")).clicked() {
            snap.on = !snap.on;
            ui.close();
        }
        ui.separator();
        for (k, v) in vals.iter().enumerate() {
            if k == 6 {
                ui.separator();
            }
            if ui.add(crate::theme::selb(ui, snap.value == *v, v.label())).clicked() {
                snap.value = *v;
                ui.close();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::menumodel::parity::{base_app, diff_local, none};
    use crate::menumodel::{Mb, Node};
    use crate::app::SonoraApp;

    /// Condizione dei dump: traccia di strumento con una regione MIDI vuota creata con la Matita
    /// (passo «Inserisci»), regione selezionata, fuoco sull'editor.
    fn editor_app(tab: u8) -> SonoraApp {
        let mut app = base_app();
        app.project = engine::Project::default();
        app.undo.clear();
        app.new_track_below(engine::InstrumentKind::Synth);
        let t = app.selected_track.unwrap();
        let before = app.project.clone();
        app.create_region(t, engine::PPQ * 3 + 640, app.project.ticks_per_bar());
        app.undo.push(before);
        let r = app.project.track(t).unwrap().regions[0].id;
        app.select_region(t, r);
        app.bottom = Some(crate::app::BottomTab::PianoRoll);
        app.pr_editor_tab = tab;
        app.kfocus = "piano";
        app
    }

    fn rec(app: &mut SonoraApp, f: impl FnOnce(&mut SonoraApp, &mut Mb)) -> Vec<Node> {
        let mut m = Mb::rec();
        f(app, &mut m);
        m.rec
    }

    fn check(name: &str, d: Vec<String>) {
        for l in &d {
            eprintln!("{name}: {l}");
        }
        assert!(d.is_empty(), "{name}: {} differenze", d.len());
    }

    #[test]
    fn menu_locali_piano_roll_come_logic() {
        let mut app = editor_app(0);
        let n = rec(&mut app, |a, m| crate::menubar::edit_piano(a, m));
        let mut ex = none();
        // Seconda «Taglia ⌘X» del dump = sottomenu Taglia (Trim), letto dall'AX come voce senza figli.
        ex.extra.push(" > Taglia");
        check("Modifica", diff_local("pianoroll_Modifica", &n, &ex));
        let n = rec(&mut app, crate::pianomenus::functions_mb);
        // Logic 13 non mostra ⌥⌘Q su Dequantizza, ma il comando da tastiera c'è ancora.
        let mut exf = none();
        exf.sc.push(" > Dequantizza");
        check("Funzioni", diff_local("pianoroll_Funzioni", &n, &exf));
        let n = rec(&mut app, crate::pianomenus::view_mb);
        check("Vista", diff_local("pianoroll_Vista", &n, &none()));
        // Strumento «Clic sinistro»: stesso elenco e stesso ordine, Puntatore spuntato.
        let n: Vec<Node> = crate::app::Tool::PIANO.iter().map(|t| Node { title: t.label().into(), enabled: true, mark: *t == app.pr_tool, ..Default::default() }).collect();
        check("Strumenti", diff_local("pianoroll_strumento_clic_sinistro", &n, &none()));
    }

    #[test]
    fn menu_locali_partitura_come_logic() {
        let mut app = editor_app(3);
        // Dump della 13: nota inserita con la Matita e selezionata (passo «Inserisci eventi»).
        let before = app.project.clone();
        if let Some(r) = app.selected_region_mut() {
            r.notes.push(engine::Note::new(60, 0, engine::PPQ, 80));
        }
        app.undo.push(before);
        app.selected_notes = vec![0];
        let n = rec(&mut app, crate::scoremenus::layout_mb);
        check("Layout", diff_local("partitura_Layout", &n, &none()));
        let n = rec(&mut app, crate::scoremenus::edit_mb);
        let mut ex = none();
        ex.extra.push(" > Taglia");
        check("Modifica", diff_local("partitura_Modifica", &n, &ex));
        let n = rec(&mut app, crate::scoremenus::functions_mb);
        check("Funzioni", diff_local("partitura_Funzioni", &n, &none()));
        let n = rec(&mut app, crate::scoremenus::view_mb);
        check("Vista", diff_local("partitura_Vista", &n, &none()));
    }

    /// Colori della velocity: tabella completa dell'audit (127 valori), v80 = verde del PNG.
    #[test]
    fn colori_velocity_come_logic() {
        let s = std::fs::read_to_string("/home/claude/audit26/audit/ax/misure/velocity_colori_nota_selezionata_raw.json").unwrap();
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        for row in v.as_array().unwrap() {
            let vel = row[0].as_u64().unwrap() as u8;
            let hex = |c: eframe::egui::Color32| format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b());
            assert_eq!(hex(super::vel_base(vel)), row[1].as_str().unwrap(), "base v{vel}");
            assert_eq!(hex(super::vel_selected(vel)), row[2].as_str().unwrap(), "selezionata v{vel}");
        }
        let c = super::vel_bar_light(80);
        assert!((c.r() as i32 - 0xeb).abs() <= 2 && (c.g() as i32 - 0xf2).abs() <= 2 && (c.b() as i32 - 0xaa).abs() <= 2, "{c:?}");
        let l = super::vel_light_row(super::vel_base(80));
        assert!((l.r() as i32 - 0x78).abs() <= 3 && (l.g() as i32 - 0xb9).abs() <= 3 && (l.b() as i32 - 0x4f).abs() <= 3, "{l:?}");
        assert_eq!(super::pr_row_h(0.6667), 16.0);
    }

    /// Progetto delle prove a schermo (stesse condizioni di
    /// `pianoroll_regione_vuota_focus_editor_1440x900.png`): Audio 1, traccia di strumento con
    /// una regione MIDI vuota di 1 battuta che parte a 1.4.3 circa, traccia Drummer con regione.
    /// Scrive il file solo con `SONORA_FIXTURE=percorso`.
    #[test]
    fn fixture_pianoroll() {
        let Ok(path) = std::env::var("SONORA_FIXTURE") else { return };
        let mut app = base_app();
        app.new_track_below(engine::InstrumentKind::Synth);
        let t = app.selected_track.unwrap();
        // AX: «Inizio regione: 1 misura 4 battiti 3 divisioni 161 tick».
        let start = engine::PPQ * 3 + 640;
        app.create_region(t, start, app.project.ticks_per_bar());
        app.add_session_player_track(engine::model::SessionPlayerKind::Drummer, None, true);
        // Con SONORA_FIXTURE_SENDS: mandate al Bus 1 (Audio 1 −10 dB, strumento −20 dB) per la
        // prova a schermo di Mandate sui fader.
        if std::env::var("SONORA_FIXTURE_SENDS").is_ok() {
            app.project.ensure_aux(0);
            app.project.tracks[0].sends.push(engine::mix::BusSend { bus: 0, level_db: -10.0, pre: false, post_pan: false, on: true, ..Default::default() });
            app.project.tracks[1].sends.push(engine::mix::BusSend { bus: 0, level_db: -20.0, pre: false, post_pan: false, on: true, ..Default::default() });
        }
        // Con SONORA_FIXTURE_AUDIO=file: il file audio come regione di Audio 1 dalla battuta 1
        // (prova a schermo dello Zoom forma d'onda).
        if let Ok(wav) = std::env::var("SONORA_FIXTURE_AUDIO") {
            let a1 = app.project.tracks[0].id;
            app.import_audio_files(&[std::path::PathBuf::from(wav)], Some(a1), 0);
        }
        std::fs::write(path, app.project.to_json()).unwrap();
    }

    /// Progetto delle prove a schermo di Live Loops (stesse condizioni di
    /// `liveloops_griglia_cella_vuota_selezionata_1440x900.png`): Audio 1, strumento con una
    /// regione di 1 battuta alla misura 2, Drummer con 4 misure, batteria con 2 misure.
    /// Scrive il file solo con `SONORA_FIXTURE_LL=percorso`.
    #[test]
    fn fixture_liveloops() {
        let Ok(path) = std::env::var("SONORA_FIXTURE_LL") else { return };
        let mut app = base_app();
        let bar = app.project.ticks_per_bar();
        app.new_track_below(engine::InstrumentKind::Synth);
        let t = app.selected_track.unwrap();
        app.create_region(t, bar, bar / 2);
        app.add_session_player_track(engine::model::SessionPlayerKind::Drummer, None, true);
        app.new_track_below(engine::InstrumentKind::Drums);
        let t = app.selected_track.unwrap();
        app.create_region(t, 0, bar * 2);
        std::fs::write(path, app.project.to_json()).unwrap();
    }

    /// Pressione simulata di un tasto per `local_menu_keys`.
    fn press(app: &mut SonoraApp, key: eframe::egui::Key, m: eframe::egui::Modifiers) -> bool {
        let ctx = eframe::egui::Context::default();
        let mut raw = eframe::egui::RawInput::default();
        raw.events.push(eframe::egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: m });
        ctx.begin_pass(raw);
        let before = ctx.input(|i| i.events.len());
        super::local_menu_keys(app, &ctx);
        let after = ctx.input(|i| i.events.len());
        let mut out = ctx.end_pass();
        out.textures_delta.clear();
        after < before
    }

    fn pr_app() -> SonoraApp {
        let mut app = base_app();
        app.new_track_below(engine::InstrumentKind::Synth);
        let t = app.selected_track.unwrap();
        let start = engine::PPQ * 3 + 640;
        app.create_region(t, start, app.project.ticks_per_bar());
        app.kfocus = "piano";
        app.bottom = Some(crate::app::BottomTab::PianoRoll);
        app
    }

    #[test]
    fn scorciatoie_dei_menu_locali_eseguono_il_comando() {
        use eframe::egui::{Key, Modifiers};
        let ctl = Modifiers { alt: true, ctrl: true, command: true, ..Default::default() };
        let mut app = pr_app();
        app.pr_editor_tab = 0;
        // ⌃T Maniglie tempo.
        let th = app.pr_time_handles;
        assert!(press(&mut app, Key::T, ctl));
        assert_ne!(app.pr_time_handles, th);
        // ⌃⌥⌘R Righello secondario.
        let sr = app.ed.pr_sec_ruler;
        assert!(press(&mut app, Key::R, ctl));
        assert_ne!(app.ed.pr_sec_ruler, sr);
        // ⌥⇧I inspector locale.
        let hi = app.pr_hide_inspector;
        assert!(press(&mut app, Key::I, Modifiers { alt: true, shift: true, ..Default::default() }));
        assert_ne!(app.pr_hide_inspector, hi);
        // G Mostra tracce globali (Piano roll in primo piano).
        let g = app.ed.pr_globals;
        assert!(press(&mut app, Key::G, Modifiers::NONE));
        assert_ne!(app.ed.pr_globals, g);
        // ⌃M Silenzia note sulla nota selezionata.
        let r = app.selected_region_mut().unwrap();
        r.notes.push(engine::Note { pitch: 60, start: 0, length: 240, velocity: 80, art: 0, muted: false, orig: None, locked: false, sattr: 0, channel: 0 });
        app.selected_notes = vec![0];
        assert!(press(&mut app, Key::M, ctl));
        assert!(app.selected_region_ref().unwrap().notes[0].muted);
        // Partitura: ⌃⇧F Layout ▸ Formato globale.
        app.pr_editor_tab = 3;
        app.show_score_settings = false;
        assert!(press(&mut app, Key::F, Modifiers { alt: true, ctrl: true, command: true, shift: true, ..Default::default() }));
        assert!(app.show_score_settings);
        // Un tasto senza voce non si consuma.
        assert!(!press(&mut app, Key::Q, ctl));
    }

    #[test]
    fn partitura_lineare_come_logic() {
        let app = pr_app();
        let t = app.selected_track.unwrap();
        let (from, _) = crate::score::shown_range(&app, &[t]);
        let mut parts = crate::notation::build_parts(&app.project, &[t], from, from + app.project.ticks_per_bar() * 6);
        // Traccia di strumento predefinita: doppio rigo del pianoforte (stile automatico).
        assert_eq!(parts[0].staves.len(), 2);
        crate::notation::apply_logic_rests(&mut parts);
        let ppq = engine::PPQ;
        let ev = |b: usize| parts[0].measures[0][b].voices.iter().flat_map(|v| v.events.iter()).map(|e| (e.base, e.dotted)).collect::<Vec<_>>();
        // PNG: biscroma + semicroma, poi minima, semiminima, croma puntata; dopo la regione niente.
        assert_eq!(ev(0), vec![(ppq / 8, false), (ppq / 4, false)]);
        assert_eq!(ev(1), vec![(ppq * 2, false), (ppq, false), (ppq / 2, true)]);
        assert!(ev(2).is_empty());
        let o = crate::notation::Opts { zoom: 11.0 / 7.0, wrap: None, lead_sheet: false, selected: &[], title: None, ink: crate::notation::INK, marks: &[], sel_marks: &[], logic: true };
        let lay = crate::notation::render(&app.project, &parts, &o, &mut crate::notation::Svg::default());
        // Coordinate dell'editor (PNG: colonna 238…338, regione 366…543, stanghetta 448, righello
        // misura 2 a 455, battiti 472/488/513, misura 3 a 561, poi 178 pt per misura).
        let x = |t: u64| 238.0 + lay.x_of(t).unwrap();
        let near = |a: f32, b: f32| assert!((a - b).abs() <= 1.5, "{a} invece di {b}");
        let bar = app.project.ticks_per_bar();
        let (s0, s1) = crate::notation::logic_span(ppq * 3 + 640, ppq * 3 + 640 + bar);
        near(x(s0), 366.0);
        near(x(s1), 543.0);
        near(238.0 + lay.bars[1].x0, 448.0);
        near(x(bar), 455.0);
        near(x(bar + ppq), 472.0);
        near(x(bar + 2 * ppq), 488.0);
        near(x(bar + 3 * ppq), 513.0);
        near(x(2 * bar), 561.0);
        near(x(3 * bar) - x(2 * bar), 178.0);
        // Righi: riga superiore del violino a 41 pt dal contenuto, basso 6 spazi sotto.
        near(lay.staves[0].bottom - 4.0 * 11.0, 41.0);
        near(lay.staves[1].bottom - 4.0 * 11.0 - lay.staves[0].bottom, 66.0);
        assert_eq!(lay.staves[1].clef, crate::notation::Clef::Bass);
    }

    /// Riquadro parti: i sei gruppi che mancavano (alterazioni, metri, abbellimenti, teste delle
    /// note, chiavi, pause) sono attivi e il rilascio sul rigo ha l'effetto del manuale.
    #[test]
    fn riquadro_parti_simboli_nuovi() {
        use crate::notation as nt;
        use engine::ScoreSymbol as S;
        assert!(crate::score::PALETTE.iter().all(|g| g.2.is_some_and(|v| !v.is_empty())), "tutti i gruppi attivi");
        let mut app = pr_app();
        let t = app.selected_track.unwrap();
        let bar = app.project.ticks_per_bar();
        let ppq = engine::PPQ;
        let rid = app.project.track(t).unwrap().regions[0].id;
        let rs = app.project.region_by_id(rid).unwrap().start;
        {
            let g = app.project.region_mut(rid).unwrap();
            g.notes.push(engine::Note::new(64, bar - rs, ppq, 80));
            g.notes.push(engine::Note::new(64, bar + 2 * ppq - rs, ppq, 80));
        }
        let lay_of = |app: &SonoraApp| {
            let (from, _) = crate::score::shown_range(app, &[t]);
            let mut parts = nt::build_parts(&app.project, &[t], from, from + bar * 6);
            nt::apply_logic_rests(&mut parts);
            let marks = app.project.score_marks.clone();
            let o = nt::Opts { zoom: 11.0 / 7.0, wrap: None, lead_sheet: false, selected: &[], title: None, ink: nt::INK, marks: &marks, sel_marks: &[], logic: true };
            (nt::render(&app.project, &parts, &o, &mut nt::Svg::default()), parts)
        };
        let head = |lay: &nt::Layout, i: usize| lay.heads.iter().find(|h| h.1.region == rid && h.1.index == i).map(|h| ((h.0 .0 + h.0 .2) / 2.0, (h.0 .1 + h.0 .3) / 2.0)).unwrap();
        let note = |app: &SonoraApp, i: usize| app.project.region_by_id(rid).unwrap().notes[i];
        let ev = |parts: &[nt::Part]| parts[0].measures[0][1].voices[0].events.iter().find(|e| !e.is_rest()).unwrap().notes[0].0;
        // Alterazioni: la nota resta sul suo grado (Mi) e cambia altezza; la grafia la mostra.
        for (sym, pitch, alter) in [(S::AccSharp, 65, 1), (S::AccFlat, 63, -1), (S::AccDoubleFlat, 62, -2), (S::AccDoubleSharp, 66, 2), (S::AccNatural, 64, 0)] {
            let (lay, _) = lay_of(&app);
            let (x, y) = head(&lay, 0);
            crate::score::insert_symbol(&mut app, &lay, x, y, sym);
            assert_eq!(note(&app, 0).pitch, pitch, "{sym:?}");
            let (_, parts) = lay_of(&app);
            let sp = ev(&parts);
            assert_eq!((sp.step, sp.alter), (30, alter), "{sym:?}: Mi scritto");
        }
        // Teste delle note: solo grafiche.
        let (lay, _) = lay_of(&app);
        let (x, y) = head(&lay, 0);
        crate::score::insert_symbol(&mut app, &lay, x, y, S::HeadDiamond);
        assert_eq!(engine::sattr::get(note(&app, 0).sattr, engine::sattr::HEAD), 2);
        assert_eq!(note(&app, 0).pitch, 64);
        assert_eq!(ev(&lay_of(&app).1).head, 2);
        // Chiave: un cambio in chiave di basso prima della seconda nota la alza di 6 spazi.
        let (lay, _) = lay_of(&app);
        let (x2, y2) = head(&lay, 1);
        let y1 = head(&lay, 0).1;
        assert!((y1 - y2).abs() < 0.5);
        crate::score::insert_symbol(&mut app, &lay, x2 - 3.0, lay.staves[0].bottom - 22.0, S::ClefBass);
        assert_eq!(app.project.score_marks.iter().filter(|m| m.symbol == S::ClefBass && m.staff == 0).count(), 1);
        let (lay, _) = lay_of(&app);
        assert!((head(&lay, 1).1 - (y2 - 66.0)).abs() < 0.5, "{} invece di {}", head(&lay, 1).1, y2 - 66.0);
        assert!((head(&lay, 0).1 - y1).abs() < 0.5, "la prima nota non cambia");
        // La nota inserita dopo il cambio di chiave segue la chiave nuova.
        assert_eq!(nt::clef_at(nt::Clef::Treble, &lay.staves[0].clefs, bar + 3 * ppq), nt::Clef::Bass);
        // Abbellimento: nota indipendente breve che finisce sulla seconda nota e suona.
        let (x2, _) = head(&lay, 1);
        crate::score::insert_symbol(&mut app, &lay, x2, lay.staves[0].bottom - 5.5 * 11.0, S::Grace16);
        let g = app.project.region_by_id(rid).unwrap();
        let gn = g.notes.iter().find(|n| engine::sattr::get(n.sattr, engine::sattr::INDEP) == 1).copied().unwrap();
        assert_eq!(engine::sattr::get(gn.sattr, engine::sattr::GRACE), 2);
        assert_eq!(gn.length, ppq / 16);
        assert!((g.start + gn.start + gn.length).abs_diff(bar + 2 * ppq) <= notation_q(), "fine sulla seconda nota");
        let (lay, parts) = lay_of(&app);
        assert_eq!(parts[0].graces.len(), 1);
        assert_eq!(parts[0].measures[0][1].voices[0].events.iter().filter(|e| !e.is_rest()).count(), 2, "fuori dal ritmo");
        assert!(lay.heads.iter().any(|h| h.1 == parts[0].graces[0].r));
        // Metri: 3/4 dalla misura 3 (globale), C all'inizio.
        crate::score::insert_symbol(&mut app, &lay, lay.x_of(2 * bar + ppq).unwrap(), lay.staves[0].bottom - 22.0, S::Time34);
        assert_eq!(app.project.bar_at(2 * bar).beats, 3);
        assert_eq!(app.project.bar_at(bar).beats, 4);
        let (lay, _) = lay_of(&app);
        crate::score::insert_symbol(&mut app, &lay, lay.x_of(ppq).unwrap(), lay.staves[0].bottom - 22.0, S::TimeC);
        assert_eq!((app.project.sig_sym0, app.project.sig_sym_at(0), app.project.sig_sym_at(2 * bar)), (1, 1, 0));
        let (lay, _) = lay_of(&app);
        crate::score::insert_symbol(&mut app, &lay, lay.x_of(ppq).unwrap(), lay.staves[0].bottom - 22.0, S::TimeAB);
        assert!(app.sig_dialog.is_some_and(|d| !d.key && d.tick == 0));
        // Pause: semiminima nella seconda misura sul rigo di basso, pausa di più misure dopo la
        // regione (misure vuote fino alla fine).
        let (lay, _) = lay_of(&app);
        crate::score::insert_symbol(&mut app, &lay, lay.x_of(bar + ppq).unwrap() + 2.0, lay.staves[1].bottom - 22.0, S::Rest);
        let m = app.project.score_marks.iter().find(|m| m.symbol == S::Rest).unwrap();
        assert_eq!((m.tick, m.staff), (bar + ppq, 1));
        let x3 = lay.x_of(2 * bar + 10).unwrap();
        crate::score::insert_symbol(&mut app, &lay, x3, lay.staves[1].bottom - 22.0, S::RestMulti);
        let (lay, parts) = lay_of(&app);
        let ctx = nt::staff_ctx(&app.project.score_marks, &parts[0], 1);
        assert!(ctx.covered.contains(&(bar + ppq, bar + 2 * ppq)));
        let multi = ctx.rests.iter().find(|r| r.3 > 0).unwrap();
        // Fuori dalla regione il rigo finisce: la lunghezza automatica conta solo le misure
        // vuote dentro le regioni (qui la misura stessa).
        assert_eq!(multi.3, 1);
        assert!(lay.marks.iter().any(|mk| mk.1 == multi.0));
        // Tutto si salva nel progetto.
        let q = engine::Project::from_json(&app.project.to_json()).unwrap();
        assert_eq!(q.score_marks, app.project.score_marks);
        assert_eq!(q.sig_sym0, 1);
        assert_eq!(q.region_by_id(rid).unwrap().notes, app.project.region_by_id(rid).unwrap().notes);
    }

    fn notation_q() -> u64 {
        crate::notation::Q
    }

    #[test]
    fn mandate_sui_fader() {
        let mut app = base_app();
        let t = app.project.tracks[0].id;
        app.project.ensure_aux(2);
        app.project.track_mut(t).unwrap().sends.push(engine::mix::BusSend { bus: 2, level_db: -10.0, pre: false, post_pan: false, on: true, ..Default::default() });
        assert_eq!(crate::mixer::sof_buses(&app), vec![2]);
        crate::mixer::sof_toggle(&mut app);
        assert_eq!(app.sof, Some(2));
        crate::mixer::sof_toggle(&mut app);
        assert_eq!(app.sof, None);
        crate::mixer::sof_step(&mut app, 1);
        assert_eq!(app.sof, Some(2));
    }

}
