//! "Crea nuova traccia" come in Logic Pro 12.3: foglio 930 × 633 pt centrato nella finestra
//! (`ax/finestre/dialogo_crea_nuova_traccia_*_IT.json`), quattro schede (MIDI, Motivo, Session
//! Player, Audio) con i sottotipi, il riquadro Dettagli diverso per ogni tipo, il numero di
//! tracce, il pulsante ? dell'aiuto, Annulla e Crea. Tutte le misure sono in punti, relative
//! all'angolo del foglio.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Key, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use engine::lang::tx;
use engine::{Instrument, InstrumentKind};

use crate::app::SonoraApp;

/// Schede della finestra.
pub const MIDI: u8 = 0;
pub const PATTERN: u8 = 1;
pub const SESSION: u8 = 2;
pub const AUDIO: u8 = 3;

/// Geometria del foglio (AX): larghezza, altezza con e senza Dettagli.
pub const SHEET_W: f32 = 930.0;
pub const SHEET_H: f32 = 633.0;
/// Altezza del riquadro Dettagli (gruppo 930 × 250 a y 323).
pub const DETAILS_H: f32 = 250.0;

#[derive(Clone)]
pub struct NewTracksDialog {
    /// Scheda: MIDI, Motivo, Session Player, Audio.
    pub kind: u8,
    /// Sottotipo della scheda (MIDI: 0 = strumento software, 1 = MIDI esterno; Session Player:
    /// 0 = Drummer, 1 = Bass Player, 2 = Keyboard Player; Audio: 0 = microfono o linea,
    /// 1 = chitarra o basso).
    pub sub: [u8; 4],
    /// Riquadro Dettagli aperto.
    pub details: bool,
    /// Strumento: 0 = Patch di default (Synth Sonora), 1.. = strumenti VST.
    pub instrument: usize,
    pub multi: bool,
    pub parts: u32,
    /// «Apri libreria» di MIDI e Motivo (acceso nei dump AX).
    pub open_library: bool,
    /// «Apri libreria» della scheda Audio (spento nel dump AX).
    pub audio_library: bool,
    pub open_editor: bool,
    /// Ingresso audio (primo canale) e se stereo.
    pub input: u8,
    pub stereo: bool,
    pub ascending_in: bool,
    pub ascending_out: bool,
    pub load_default_patch: bool,
    pub input_monitor: bool,
    pub record_enable: bool,
    pub count: u32,
    /// Testo del campo «Numero di tracce da creare» mentre si scrive.
    pub count_text: String,
    /// MIDI esterno: plug-in External Instrument, porta di destinazione, canale (0 = Tutti) e
    /// canali crescenti per più tracce.
    pub ext_plugin: bool,
    pub ext_port: String,
    pub ext_channel: u8,
    pub ext_ascending: bool,
    /// Finestra d'aiuto del pulsante ?.
    pub help: bool,
    /// Stile scelto per la nuova traccia Session Player (vuoto = il primo dell'elenco).
    pub sp_style: String,
    /// Session Player: progressione di accordi di default e Libreria (spenta di default, come in Logic).
    pub sp_default_chords: bool,
    pub sp_open_library: bool,
    /// Uscita audio: Output ▸ Surround (Fase 17).
    pub surround_out: bool,
    /// B-101: aperta perché il progetto è rimasto senza tracce: Annulla disattivato.
    pub no_cancel: bool,
}

impl NewTracksDialog {
    pub fn new(kind: u8) -> Self {
        NewTracksDialog {
            kind,
            // AX: nei dump il sottotipo della scheda Motivo e della scheda Session Player
            // ricordano l'ultima scelta; in un'installazione nuova sono il primo.
            sub: [0, 0, 0, 0],
            ext_plugin: false,
            ext_port: String::new(),
            ext_channel: 1,
            sp_style: String::new(),
            sp_default_chords: true,
            sp_open_library: false,
            surround_out: false,
            ext_ascending: true,
            // AX: in tutti e quattro i dump «Dettagli» è aperto.
            details: true,
            instrument: 0,
            multi: false,
            parts: 4,
            open_library: true,
            audio_library: false,
            open_editor: true,
            input: 0,
            stereo: false,
            ascending_in: false,
            ascending_out: false,
            // AX dialogo_crea_nuova_traccia_Audio_IT.json: «Carica patch di default», «Apri
            // libreria», «Monitoraggio ingresso» e «Abilita registrazione» spenti per l'audio.
            load_default_patch: false,
            input_monitor: false,
            record_enable: false,
            count: 1,
            count_text: "1".into(),
            help: false,
            no_cancel: false,
        }
    }

    /// I tipi che Sonora sa già creare (gli altri arrivano con le fasi successive).
    fn supported(&self) -> bool {
        matches!(self.kind, MIDI | PATTERN | SESSION | AUDIO)
    }

    /// Stato da ricordare per la prossima apertura (B-102): tipo, sottotipo e Dettagli, ma una
    /// sola traccia e niente aiuto.
    pub fn remembered(&self) -> Self {
        NewTracksDialog { help: false, count: 1, count_text: "1".into(), no_cancel: false, ..self.clone() }
    }
}

/// Colori delle quattro schede (icona circolare, bordo e sottotipo scelto).
pub fn card_color(k: u8) -> Color32 {
    match k {
        MIDI => Color32::from_rgb(0x1c, 0x9e, 0x45),
        PATTERN => Color32::from_rgb(0x5b, 0x4f, 0xc8),
        SESSION => Color32::from_rgb(0xb8, 0x96, 0x0c),
        _ => Color32::from_rgb(0x1f, 0x7a, 0xe0),
    }
}

/// Colori del foglio: chiaro (macOS chiaro, come gli screenshot dell'audit) o scuro.
#[derive(Clone, Copy)]
pub struct SheetPal {
    pub sheet: Color32,
    pub tile: Color32,
    pub tile_border: Color32,
    pub sub_bg: Color32,
    pub details: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub field: Color32,
    pub field_border: Color32,
    pub button: Color32,
    pub accent: Color32,
}

pub fn sheet_pal(light: bool) -> SheetPal {
    if light {
        SheetPal {
            sheet: Color32::WHITE,
            tile: Color32::from_gray(0xfb),
            tile_border: Color32::from_gray(0xe2),
            sub_bg: Color32::from_gray(0xe9),
            details: Color32::from_rgb(0xda, 0xdd, 0xe0),
            text: Color32::from_gray(0x24),
            dim: Color32::from_gray(0x9a),
            field: Color32::from_rgb(0xc9, 0xcc, 0xcf),
            field_border: Color32::from_gray(0xc8),
            button: Color32::WHITE,
            accent: Color32::from_rgb(0x00, 0x7a, 0xff),
        }
    } else {
        SheetPal {
            sheet: Color32::from_gray(0x2b),
            tile: Color32::from_gray(0x33),
            tile_border: Color32::from_gray(0x46),
            sub_bg: Color32::from_gray(0x48),
            details: Color32::from_gray(0x22),
            text: Color32::from_gray(0xe6),
            dim: Color32::from_gray(0x80),
            field: Color32::from_gray(0x46),
            field_border: Color32::from_gray(0x55),
            button: Color32::from_gray(0x5a),
            accent: Color32::from_rgb(0x0a, 0x84, 0xff),
        }
    }
}

/// Icone originali disegnate nel cerchio colorato di 54 pt: nota, griglia di passi, il musicista
/// del Session Player scelto (batteria, basso, tastiera) e forma d'onda.
fn paint_card_icon(p: &egui::Painter, c: Pos2, k: u8, sub: u8) {
    p.circle_filled(c, 27.0, card_color(k));
    let w = Color32::WHITE;
    match k {
        MIDI => {
            // Due crome legate.
            p.circle_filled(c + vec2(-8.0, 9.0), 5.2, w);
            p.circle_filled(c + vec2(8.5, 6.0), 5.2, w);
            p.line_segment([c + vec2(-3.3, 9.0), c + vec2(-3.3, -11.0)], Stroke::new(2.4, w));
            p.line_segment([c + vec2(13.2, 6.0), c + vec2(13.2, -14.0)], Stroke::new(2.4, w));
            p.add(egui::Shape::convex_polygon(vec![c + vec2(-4.5, -11.5), c + vec2(14.4, -15.5), c + vec2(14.4, -10.5), c + vec2(-4.5, -6.5)], w, Stroke::NONE));
        }
        PATTERN => {
            let r = Rect::from_center_size(c, vec2(26.0, 26.0));
            p.rect_stroke(r, CornerRadius::same(5), Stroke::new(2.0, w), StrokeKind::Middle);
            for i in 0..4 {
                for j in 0..4 {
                    p.rect_filled(Rect::from_center_size(c + vec2((i as f32 - 1.5) * 5.6, (j as f32 - 1.5) * 5.6), vec2(3.8, 3.8)), 0.8, w);
                }
            }
        }
        SESSION => match sub {
            0 => {
                // Batteria: cassa vista di fronte, due tom e un piatto.
                p.circle_stroke(c + vec2(0.0, 6.0), 9.0, Stroke::new(2.0, w));
                p.circle_filled(c + vec2(0.0, 6.0), 2.4, w);
                p.rect_filled(Rect::from_center_size(c + vec2(-9.0, -8.0), vec2(9.0, 6.0)), 1.5, w);
                p.rect_filled(Rect::from_center_size(c + vec2(9.0, -8.0), vec2(9.0, 6.0)), 1.5, w);
                p.line_segment([c + vec2(-19.0, -14.0), c + vec2(-8.0, -17.0)], Stroke::new(2.0, w));
                p.line_segment([c + vec2(-14.0, -15.0), c + vec2(-14.0, 16.0)], Stroke::new(1.2, w));
            }
            1 => {
                // Basso: corpo e manico in diagonale.
                p.add(egui::Shape::convex_polygon(vec![c + vec2(-15.0, 9.0), c + vec2(-6.0, 0.0), c + vec2(2.0, 7.0), c + vec2(-5.0, 17.0), c + vec2(-13.0, 17.0)], w, Stroke::NONE));
                p.line_segment([c + vec2(-6.0, 7.0), c + vec2(13.0, -12.0)], Stroke::new(3.0, w));
                p.rect_filled(Rect::from_center_size(c + vec2(15.0, -15.0), vec2(6.0, 8.0)), 1.5, w);
            }
            _ => {
                // Tastiera: corpo e tasti.
                let r = Rect::from_center_size(c, vec2(30.0, 16.0));
                p.rect_filled(r, CornerRadius::same(2), w);
                for i in 1..7 {
                    let x = r.left() + i as f32 * r.width() / 7.0;
                    p.line_segment([pos2(x, r.top() + 4.0), pos2(x, r.bottom())], Stroke::new(0.9, card_color(SESSION)));
                }
                for i in [1, 2, 4, 5, 6] {
                    let x = r.left() + i as f32 * r.width() / 7.0;
                    p.rect_filled(Rect::from_center_size(pos2(x, r.top() + 7.5), vec2(2.6, 7.0)), 0.0, card_color(SESSION));
                }
                p.rect_filled(Rect::from_min_max(r.left_top(), pos2(r.right(), r.top() + 3.5)), 0.0, card_color(SESSION).gamma_multiply(0.6));
            }
        },
        _ => {
            for (i, h) in [5.0, 11.0, 19.0, 27.0, 16.0, 9.0, 21.0, 12.0, 6.0].iter().enumerate() {
                let x = c.x - 13.0 + i as f32 * 3.25;
                p.line_segment([pos2(x, c.y - h / 2.0), pos2(x, c.y + h / 2.0)], Stroke::new(2.0, w));
            }
        }
    }
}

fn card_title(k: u8) -> &'static str {
    match k {
        MIDI => "MIDI",
        PATTERN => tx("Motivo", "Pattern"),
        SESSION => "Session Player",
        _ => "Audio",
    }
}

fn card_subs(k: u8) -> Vec<&'static str> {
    match k {
        MIDI | PATTERN => vec![tx("Strumento software", "Software Instrument"), tx("MIDI esterno", "External MIDI")],
        SESSION => vec!["Drummer", "Bass Player", "Keyboard Player"],
        _ => vec![tx("Microfono o linea", "Mic or Line"), tx("Chitarra o basso", "Guitar or Bass")],
    }
}

/// Rettangolo di una scheda (AX: gruppi a x 30 + 225·i, pulsanti di scelta 179 × 28 da y 160;
/// cornice ricavata da s4_001: 215 × 227 da y 46).
pub fn tile_rect(o: Pos2, k: u8) -> Rect {
    Rect::from_min_size(o + vec2(20.0 + k as f32 * 225.0, 46.0), vec2(215.0, 227.0))
}

/// Pulsante di scelta `i` della scheda `k` (AX: 179 × 28, passo 34, da x 38 e y 160).
pub fn sub_rect(o: Pos2, k: u8, i: usize) -> Rect {
    Rect::from_min_size(o + vec2(38.0 + k as f32 * 225.0, 160.0 + i as f32 * 34.0), vec2(179.0, 28.0))
}

/// Testo dell'aiuto (pulsante ?) per la scheda scelta.
fn help_text(d: &NewTracksDialog) -> &'static str {
    match (d.kind, d.sub[d.kind as usize]) {
        (MIDI, 0) => tx(
            "Strumento software: crea una traccia che suona uno strumento (il Synth di Sonora o un plug-in VST3/VST2/CLAP come Kontakt o Omnisphere) con una tastiera MIDI, la tastiera musicale o le regioni MIDI. Con Multi-timbrico più tracce condividono lo stesso strumento su canali MIDI diversi.",
            "Software Instrument: creates a track that plays an instrument (the Sonora Synth or a VST3/VST2/CLAP plug-in such as Kontakt or Omnisphere) from a MIDI keyboard, Musical Typing or MIDI regions. With Multi-timbral, several tracks share one instrument on different MIDI channels.",
        ),
        (MIDI, _) => tx(
            "MIDI esterno: una traccia che invia le note a uno strumento hardware o a un'altra applicazione tramite una porta MIDI. Con «Usa plugin strumento esterno» il suono dello strumento torna nella traccia da un ingresso dell'interfaccia audio. Per mandare il MIDI a un altro programma su Windows serve una porta MIDI virtuale (per esempio loopMIDI).",
            "External MIDI: a track that sends notes to a hardware instrument or another application through a MIDI port. With “Use External Instrument plug-in” the instrument's sound comes back into the track from an audio interface input. To send MIDI to another program on Windows you need a virtual MIDI port (for example loopMIDI).",
        ),
        (PATTERN, _) => tx(
            "Motivo: una traccia per creare regioni motivo con lo step sequencer. Usa righe per nota con velocity, tie, chance, rotazione e loop per riga.",
            "Pattern: a track for creating pattern regions with the Step Sequencer. Uses per-note rows with velocity, tie, chance, rotation and per-row loops.",
        ),
        (SESSION, 0) => tx(
            "Drummer: un batterista virtuale che genera pattern di batteria secondo lo stile scelto, la complessità e il volume. Segue gli accordi e il ritmo del progetto.",
            "Drummer: a virtual drummer that generates drum patterns based on style, complexity and loudness. Follows the project's chords and tempo.",
        ),
        (SESSION, 1) => tx(
            "Bass Player: un bassista virtuale che genera linee di basso seguendo gli accordi del progetto. Scegli lo stile e la complessità.",
            "Bass Player: a virtual bassist that generates bass lines following the project's chords. Choose style and complexity.",
        ),
        (SESSION, _) => tx(
            "Keyboard Player: un tastierista virtuale che genera accompagnamenti (accordi, arpeggi, pad) seguendo gli accordi del progetto.",
            "Keyboard Player: a virtual keyboardist that generates accompaniments (chords, arpeggios, pads) following the project's chords.",
        ),
        (_, 0) => tx(
            "Microfono o linea: una traccia audio per registrare voce, strumenti acustici o qualunque sorgente collegata a un ingresso dell'interfaccia audio, o per importare file audio.",
            "Microphone or Line: an audio track for recording vocals, acoustic instruments or any source connected to an audio interface input, or for importing audio files.",
        ),
        _ => tx(
            "Chitarra o basso: una traccia audio per registrare una chitarra o un basso collegati all'interfaccia audio, con il monitoraggio dell'ingresso attivo.",
            "Guitar or Bass: an audio track for recording a guitar or bass connected to the audio interface, with input monitoring on.",
        ),
    }
}


// ------------------------------------------------------------------ controlli disegnati del foglio

pub(crate) fn bold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("bold".into()))
}

/// Testo con l'angolo in alto a sinistra di una riga alta 18 pt (StaticText dell'AX).
pub(crate) fn label_at(p: &egui::Painter, at: Pos2, s: &str, col: Color32) {
    p.text(at + vec2(0.0, 9.0), Align2::LEFT_CENTER, s, FontId::proportional(13.0), col);
}

/// Casella di macOS (riga di 18 pt: quadratino 14 × 14 e testo a 20 pt dal bordo). Restituisce
/// true se è cambiata.
pub(crate) fn chk(ui: &mut egui::Ui, id: &str, at: Pos2, v: &mut bool, text: &str, enabled: bool, pal: SheetPal) -> bool {
    let tw = ui.fonts_mut(|f| f.layout_no_wrap(text.to_string(), FontId::proportional(13.0), Color32::WHITE).size().x);
    let r = Rect::from_min_size(at, vec2(20.0 + tw, 18.0));
    let resp = ui.interact(r, egui::Id::unique(("nt_chk", id)), if enabled { Sense::click() } else { Sense::hover() });
    let fade = |c: Color32| if enabled { c } else { c.gamma_multiply(0.45) };
    let b = Rect::from_min_size(at + vec2(0.0, 2.0), vec2(14.0, 14.0));
    let p = ui.painter();
    if *v {
        p.rect_filled(b, CornerRadius::same(4), fade(pal.accent));
        p.add(egui::Shape::line(vec![b.left_top() + vec2(3.3, 7.2), b.left_top() + vec2(6.0, 10.0), b.left_top() + vec2(10.8, 3.8)], Stroke::new(2.0, fade(Color32::WHITE))));
    } else {
        p.rect_filled(b, CornerRadius::same(4), fade(pal.button));
        p.rect_stroke(b, CornerRadius::same(4), Stroke::new(1.0, fade(pal.field_border)), StrokeKind::Inside);
    }
    label_at(p, at + vec2(20.0, 0.0), text, fade(pal.text));
    if resp.clicked() {
        *v = !*v;
        return true;
    }
    false
}

/// Menu a comparsa largo dei Dettagli (AX: 432 × 30): capsula grigia con il testo e il
/// riquadro blu con le due frecce a destra.
pub(crate) fn popup_field(ui: &mut egui::Ui, id: &str, r: Rect, text: &str, enabled: bool, pal: SheetPal) -> egui::Response {
    let resp = ui.interact(r, egui::Id::unique(("nt_pop", id)), if enabled { Sense::click() } else { Sense::hover() });
    let body = if r.height() > 24.0 { r.shrink2(vec2(0.0, 3.0)) } else { r };
    let p = ui.painter();
    let fade = |c: Color32| if enabled { c } else { c.gamma_multiply(0.5) };
    p.rect_filled(body, CornerRadius::same(6), fade(if resp.hovered() && enabled { pal.field.gamma_multiply(0.95) } else { pal.field }));
    if pal.field == pal.button {
        p.rect_stroke(body, CornerRadius::same(6), Stroke::new(1.0, fade(pal.field_border)), StrokeKind::Inside);
    }
    p.text(body.left_center() + vec2(9.0, 0.0), Align2::LEFT_CENTER, text, FontId::proportional(13.0), fade(pal.text));
    let bs = if body.height() > 22.0 { 17.0 } else { 16.0 };
    let bx = Rect::from_center_size(pos2(body.right() - 3.0 - bs / 2.0, body.center().y), vec2(bs, bs));
    p.rect_filled(bx, CornerRadius::same(4), fade(pal.accent));
    let c = bx.center();
    p.add(egui::Shape::line(vec![c + vec2(-3.0, -1.4), c + vec2(0.0, -4.4), c + vec2(3.0, -1.4)], Stroke::new(1.5, Color32::WHITE)));
    p.add(egui::Shape::line(vec![c + vec2(-3.0, 1.4), c + vec2(0.0, 4.4), c + vec2(3.0, 1.4)], Stroke::new(1.5, Color32::WHITE)));
    resp
}

/// Pulsante di macOS 74 × 22 (Annulla, Crea): il pulsante predefinito è blu.
pub(crate) fn push_btn(ui: &mut egui::Ui, id: &str, r: Rect, text: &str, default: bool, enabled: bool, pal: SheetPal) -> egui::Response {
    let resp = ui.interact(r, egui::Id::unique(("nt_btn", id)), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let (fill, fg) = match (default, enabled) {
        (true, true) => (pal.accent, Color32::WHITE),
        (_, false) => (pal.button, pal.dim),
        _ => (pal.button, pal.text),
    };
    p.rect_filled(r, CornerRadius::same(6), if resp.is_pointer_button_down_on() { fill.gamma_multiply(0.85) } else { fill });
    if !(default && enabled) {
        p.rect_stroke(r, CornerRadius::same(6), Stroke::new(1.0, pal.field_border), StrokeKind::Inside);
    }
    p.text(r.center(), Align2::CENTER_CENTER, text, FontId::proportional(13.0), fg);
    resp
}

/// Collegamento «Dispositivo: …» (AX: «segui link» alto 18) con la freccia nel cerchio che porta
/// alle impostazioni dei dispositivi audio.
fn device_link(ui: &mut egui::Ui, id: &str, at: Pos2, text: &str, pal: SheetPal) -> bool {
    let font = bold(13.0);
    let tw = ui.fonts_mut(|f| f.layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE).size().x);
    let r = Rect::from_min_size(at, vec2(tw + 18.0, 18.0));
    let resp = ui.interact(r, egui::Id::unique(("nt_link", id)), Sense::click()).on_hover_text(tx("Impostazioni audio", "Audio Settings"));
    let p = ui.painter();
    p.text(at + vec2(0.0, 9.0), Align2::LEFT_CENTER, text, font, pal.text);
    let c = pos2(at.x + tw + 9.0, at.y + 9.0);
    p.circle_stroke(c, 5.5, Stroke::new(1.0, pal.dim));
    p.add(egui::Shape::line(vec![c + vec2(-1.2, -2.6), c + vec2(1.6, 0.0), c + vec2(-1.2, 2.6)], Stroke::new(1.2, pal.dim)));
    resp.clicked()
}

// ------------------------------------------------------------------ foglio

impl SonoraApp {
    pub fn new_tracks_ui(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.new_tracks.clone() else { return };
        let mut done = None;
        let instruments: Vec<vst3host::PluginInfo> = self.plugins.instruments().into_iter().cloned().collect();
        let in_ch = self.audio.input_channels.max(2);
        let in_dev = self.audio.input_name.clone().unwrap_or_else(|| tx("nessuno", "none").into());
        let out_dev = crate::projmgmt::out_device_label(self);
        // B-060: senza dispositivo di uscita l'Uscita è «Nessuna uscita», 0 tracce e Crea disattivato.
        let no_out = !self.audio.has_output();
        let out_ports = self.midi_out_ports.clone();
        let pal = sheet_pal(crate::prefswin::light(self, ctx));
        let mut open_audio_prefs = false;
        let h = if d.details { SHEET_H } else { SHEET_H - DETAILS_H };
        let screen = ctx.content_rect();
        // Il foglio è centrato nella finestra (AX: 815,373 in una finestra 2560 × 1320 a y 30).
        let origin = pos2((screen.center().x - SHEET_W / 2.0).round(), (screen.center().y - h / 2.0).round().max(screen.top()));
        let area = egui::Area::new(egui::Id::unique("new_tracks_sheet")).fixed_pos(origin).order(egui::Order::Foreground);
        egui::Modal::new(egui::Id::unique("new_tracks_modal")).area(area).frame(egui::Frame::NONE).backdrop_color(Color32::TRANSPARENT).show(ctx, |ui| {
            let (sheet, _) = ui.allocate_exact_size(vec2(SHEET_W, h), Sense::hover());
            let o = sheet.min;
            let p = ui.painter().clone();
            p.rect_filled(sheet, CornerRadius::same(12), pal.sheet);
            p.rect_stroke(sheet, CornerRadius::same(12), Stroke::new(1.0, Color32::from_black_alpha(60)), StrokeKind::Outside);
            // Titolo (AX: 404,5 123 × 18, centrato).
            p.text(o + vec2(SHEET_W / 2.0, 14.0), Align2::CENTER_CENTER, tx("Crea nuova traccia", "Create New Track"), bold(13.0), pal.text);

            // --- Schede ------------------------------------------------------------------
            for k in [MIDI, PATTERN, SESSION, AUDIO] {
                let rect = tile_rect(o, k);
                let sel = d.kind == k;
                let resp = ui.interact(rect, egui::Id::unique(("nt_tile", k)), Sense::click());
                p.rect_filled(rect, CornerRadius::same(10), if sel { pal.tile.lerp_to_gamma(card_color(k), 0.05) } else { pal.tile });
                p.rect_stroke(rect, CornerRadius::same(10), if sel { Stroke::new(1.5, card_color(k)) } else { Stroke::new(1.0, pal.tile_border) }, StrokeKind::Inside);
                paint_card_icon(&p, pos2(rect.center().x, o.y + 89.5), k, d.sub[k as usize]);
                p.text(pos2(rect.center().x, o.y + 137.0), Align2::CENTER_CENTER, card_title(k), bold(15.0), pal.text);
                if resp.clicked() {
                    d.kind = k;
                }
                if resp.double_clicked() {
                    d.kind = k;
                    done = Some(true);
                }
                for (i, s) in card_subs(k).iter().enumerate() {
                    let br = sub_rect(o, k, i);
                    let r = ui.interact(br, egui::Id::unique(("nt_sub", k, i)), Sense::click());
                    let chosen = d.sub[k as usize] == i as u8;
                    let on = sel && chosen;
                    if on {
                        p.rect_filled(br, CornerRadius::same(6), card_color(k));
                    } else if chosen {
                        p.rect_filled(br, CornerRadius::same(6), pal.sub_bg);
                    } else if r.hovered() {
                        p.rect_filled(br, CornerRadius::same(6), pal.sub_bg.gamma_multiply(0.5));
                    }
                    p.text(br.center(), Align2::CENTER_CENTER, *s, FontId::proportional(13.0), if on { Color32::WHITE } else { pal.text });
                    if r.clicked() {
                        d.kind = k;
                        d.sub[k as usize] = i as u8;
                    }
                    if r.double_clicked() {
                        d.kind = k;
                        d.sub[k as usize] = i as u8;
                        done = Some(true);
                    }
                }
            }

            // --- Dettagli (AX: triangolo 19,304 15 × 15, testo 37,303) ----------------------
            let tri = Rect::from_min_size(o + vec2(19.0, 304.0), vec2(15.0, 15.0));
            let dresp = ui.interact(Rect::from_min_size(tri.min, vec2(90.0, 18.0)), egui::Id::unique("nt_details"), Sense::click());
            crate::widgets::paint_glyph(&p, tri.center(), if d.details { crate::widgets::Glyph::ChevronDown } else { crate::widgets::Glyph::ChevronRight }, pal.dim);
            label_at(&p, o + vec2(37.0, 303.0), tx("Dettagli", "Details"), pal.text);
            if dresp.clicked() {
                d.details = !d.details;
            }
            if d.details {
                let box_r = Rect::from_min_size(o + vec2(0.0, 323.0), vec2(SHEET_W, DETAILS_H));
                p.rect_filled(box_r, CornerRadius::ZERO, pal.details);
                let l = o + vec2(19.0, 337.0);
                let rgt = o + vec2(479.0, 337.0);
                let pop = |at: Pos2| Rect::from_min_size(at + vec2(0.0, 23.0), vec2(432.0, 30.0));
                let sub = d.sub[d.kind as usize];
                // Colonna destra comune (uscita audio): etichetta, menu, Crescente, dispositivo.
                let out_label = if no_out { tx("Nessuna uscita", "No Output") } else if d.surround_out { "Surround" } else { tx("Uscita stereo", "Stereo Output") };
                let out_col = |ui: &mut egui::Ui, d: &mut NewTracksDialog, at: Pos2, ascending: bool, extra: &[(&str, u8)]| -> bool {
                    label_at(ui.painter(), at, tx("Uscita audio:", "Audio Output:"), pal.text);
                    let r = popup_field(ui, "out", pop(at), out_label, !no_out, pal);
                    egui::Popup::menu(&r).show(|ui| out_menu(ui, &mut d.surround_out));
                    let mut y = 58.0;
                    if ascending {
                        chk(ui, "out_asc", at + vec2(0.0, y), &mut d.ascending_out, tx("Crescente", "Ascending"), !no_out, pal);
                        y += 22.0;
                    }
                    for (text, which) in extra {
                        let v = if *which == 0 { &mut d.input_monitor } else { &mut d.record_enable };
                        chk(ui, text, at + vec2(0.0, y), v, text, true, pal);
                        y += 22.0;
                    }
                    device_link(ui, "out_dev", at + vec2(0.0, y + if extra.is_empty() { 0.0 } else { 1.0 }), &engine::tf!("Dispositivo: {out_dev} ", "Device: {out_dev} "), pal)
                };
                match (d.kind, sub) {
                    (MIDI, 0) | (PATTERN, 0) => {
                        label_at(&p, l, tx("Strumento:", "Instrument:"), pal.text);
                        let cur = if d.instrument == 0 { tx("Patch di default", "Default Patch").to_string() } else { instruments.get(d.instrument - 1).map(|i| crate::plugins::display_name(i)).unwrap_or_default() };
                        let r = popup_field(ui, "inst", pop(l), &cur, true, pal);
                        egui::Popup::menu(&r).show(|ui| {
                            crate::theme::sel_value(ui, &mut d.instrument, 0, tx("Patch di default", "Default Patch"));
                            if !instruments.is_empty() {
                                ui.separator();
                            }
                            for (i, info) in instruments.iter().enumerate() {
                                crate::theme::sel_value(ui, &mut d.instrument, i + 1, format!("{} — {}", crate::plugins::display_name(info), info.vendor));
                            }
                        });
                        // Multi-timbrico: con la Patch di default è attivo ma le parti restano
                        // disattivate finché la casella è spenta (AX: campo e «parti» disattivati).
                        chk(ui, "multi", l + vec2(0.0, 58.0), &mut d.multi, tx("Multi-timbrico", "Multi-timbral"), true, pal);
                        let pr = Rect::from_min_size(l + vec2(114.0, 57.0), vec2(38.0, 21.0));
                        let en = d.multi;
                        let fade = |c: Color32| if en { c } else { c.gamma_multiply(0.45) };
                        p.rect_filled(pr, CornerRadius::same(4), fade(pal.button));
                        p.rect_stroke(pr, CornerRadius::same(4), Stroke::new(1.0, fade(pal.field_border)), StrokeKind::Inside);
                        p.text(pr.center(), Align2::CENTER_CENTER, d.parts.to_string(), FontId::proportional(13.0), fade(pal.text));
                        label_at(&p, l + vec2(158.0, 58.0), tx("parti", "parts"), fade(pal.text));
                        if en {
                            let pr_resp = ui.interact(pr, egui::Id::unique("nt_parts"), Sense::click_and_drag());
                            if pr_resp.dragged() {
                                let dy = -pr_resp.drag_delta().y;
                                ui.data_mut(|m| {
                                    let acc: &mut f32 = m.get_temp_mut_or_default(egui::Id::unique("nt_parts_acc"));
                                    *acc += dy / 6.0;
                                    while *acc >= 1.0 {
                                        d.parts = (d.parts + 1).min(16);
                                        *acc -= 1.0;
                                    }
                                    while *acc <= -1.0 {
                                        d.parts = d.parts.saturating_sub(1).max(2);
                                        *acc += 1.0;
                                    }
                                });
                            }
                            if pr_resp.clicked() {
                                d.parts = if d.parts >= 16 { 2 } else { d.parts + 1 };
                            }
                            if pr_resp.secondary_clicked() {
                                d.parts = if d.parts <= 2 { 16 } else { d.parts - 1 };
                            }
                        }
                        chk(ui, "lib", l + vec2(0.0, 80.0), &mut d.open_library, tx("Apri libreria", "Open Library"), true, pal);
                        // «Apri editor» c'è solo per Motivo e Session Player (AX, manuale).
                        if d.kind == PATTERN {
                            chk(ui, "editor", l + vec2(0.0, 102.0), &mut d.open_editor, tx("Apri editor", "Open Editor"), true, pal);
                        }
                        open_audio_prefs |= out_col(ui, &mut d, rgt, true, &[]);
                    }
                    (MIDI, _) | (PATTERN, _) => {
                        // MIDI esterno (nessun dump AX: ordine dei controlli dal manuale).
                        if d.kind == PATTERN {
                            d.ext_plugin = true;
                        }
                        chk(ui, "ext_plugin", l, &mut d.ext_plugin, tx("Usa plugin strumento esterno", "Use External Instrument plug-in"), d.kind == MIDI, pal);
                        if d.ext_plugin {
                            let at = l + vec2(0.0, 24.0);
                            label_at(&p, at, tx("Ingresso audio:", "Audio Input:"), pal.text);
                            let r = popup_field(ui, "ext_in", pop(at), &input_label(&d), true, pal);
                            egui::Popup::menu(&r).show(|ui| in_menu(ui, &mut d, in_ch));
                            chk(ui, "ext_in_asc", at + vec2(0.0, 58.0), &mut d.ascending_in, tx("Crescente", "Ascending"), true, pal);
                            if device_link(ui, "ext_in_dev", at + vec2(0.0, 80.0), &engine::tf!("Dispositivo: {in_dev} ", "Device: {in_dev} "), pal) {
                                open_audio_prefs = true;
                            }
                        }
                        label_at(&p, rgt, tx("Destinazione MIDI:", "MIDI Destination:"), pal.text);
                        let cur = if d.ext_port.is_empty() {
                            tx("Nessuna", "None").to_string()
                        } else if d.ext_channel == 0 {
                            engine::tf!("{} (tutti i canali)", "{} (all channels)", d.ext_port)
                        } else {
                            format!("{} — {} {}", d.ext_port, tx("Canale", "Channel"), d.ext_channel)
                        };
                        let r = popup_field(ui, "ext_dest", pop(rgt), &cur, true, pal);
                        egui::Popup::menu(&r).show(|ui| {
                            if crate::theme::sel_label(ui, d.ext_port.is_empty(), tx("Nessuna", "None")).clicked() {
                                d.ext_port.clear();
                            }
                            if out_ports.is_empty() {
                                ui.label(egui::RichText::new(tx("Nessuna porta MIDI di uscita", "No MIDI output ports")).color(crate::theme::TEXT_DIM));
                            }
                            for port in &out_ports {
                                crate::theme::menu_btn(ui, port.as_str(), |ui| {
                                    for ch in 1..=16u8 {
                                        if crate::theme::sel_label(ui, d.ext_port == *port && d.ext_channel == ch, engine::tf!("Canale {ch}", "Channel {ch}")).clicked() {
                                            d.ext_port = port.clone();
                                            d.ext_channel = ch;
                                            ui.close();
                                        }
                                    }
                                });
                            }
                        });
                        chk(ui, "ext_asc", rgt + vec2(0.0, 58.0), &mut d.ext_ascending, tx("Crescente", "Ascending"), true, pal);
                        if d.ext_plugin {
                            open_audio_prefs |= out_col(ui, &mut d, rgt + vec2(0.0, 82.0), true, &[]);
                        }
                    }
                    (SESSION, _) => {
                        let kind = sp_kind(sub);
                        if crate::sessionplayer::style_of(kind, &d.sp_style).is_none() {
                            d.sp_style = crate::sessionplayer::default_style(kind).into();
                        }
                        label_at(&p, l, match sub {
                            0 => tx("Stile Drummer:", "Drummer Style:"),
                            1 => tx("Stile Bass Player:", "Bass Player Style:"),
                            _ => tx("Stile Keyboard Player:", "Keyboard Player Style:"),
                        }, pal.text);
                        let label = crate::sessionplayer::style_label(kind, &d.sp_style);
                        let r = popup_field(ui, "sp_style", pop(l), &label, true, pal);
                        egui::Popup::menu(&r).show(|ui| {
                            crate::sessionplayer::style_menu(ui, kind, &mut d.sp_style);
                        });
                        // AX (Drummer): Apri libreria 768, Apri editor 790; s4_001 (Keyboard
                        // Player): prima la progressione di accordi di default.
                        let mut y = 58.0;
                        if sub != 0 {
                            chk(ui, "sp_chords", l + vec2(0.0, y), &mut d.sp_default_chords, tx("Usa progressione di accordi di default per le nuove regioni", "Use Default Chord Progression for New Regions"), true, pal);
                            y += 22.0;
                        }
                        chk(ui, "sp_lib", l + vec2(0.0, y), &mut d.sp_open_library, tx("Apri libreria", "Open Library"), true, pal);
                        chk(ui, "sp_editor", l + vec2(0.0, y + 22.0), &mut d.open_editor, tx("Apri editor", "Open Editor"), true, pal);
                        open_audio_prefs |= out_col(ui, &mut d, rgt, false, &[]);
                    }
                    _ => {
                        label_at(&p, l, tx("Ingresso audio:", "Audio Input:"), pal.text);
                        let r = popup_field(ui, "in", pop(l), &input_label(&d), true, pal);
                        egui::Popup::menu(&r).show(|ui| in_menu(ui, &mut d, in_ch));
                        chk(ui, "in_asc", l + vec2(0.0, 58.0), &mut d.ascending_in, tx("Crescente", "Ascending"), true, pal);
                        chk(ui, "load_patch", l + vec2(0.0, 80.0), &mut d.load_default_patch, tx("Carica patch di default", "Load Default Patch"), true, pal);
                        chk(ui, "a_lib", l + vec2(0.0, 102.0), &mut d.audio_library, tx("Apri libreria", "Open Library"), true, pal);
                        if device_link(ui, "in_dev", l + vec2(0.0, 125.0), &engine::tf!("Dispositivo: {in_dev} ", "Device: {in_dev} "), pal) {
                            open_audio_prefs = true;
                        }
                        open_audio_prefs |= out_col(ui, &mut d, rgt, true, &[(tx("Monitoraggio ingresso", "Input Monitoring"), 0), (tx("Abilita registrazione", "Record Enable"), 1)]);
                    }
                }
            }

            // --- Piede (AX: Aiuto 19,592; campo 443,591 45 × 23; Annulla 755,592; Crea 837,592) ---
            let fy = h - SHEET_H;
            let help_r = Rect::from_min_size(o + vec2(19.0, 592.0 + fy), vec2(22.0, 22.0));
            let hr = ui.interact(help_r, egui::Id::unique("nt_help"), Sense::click()).on_hover_text(tx("Aiuto", "Help"));
            p.circle_filled(help_r.center(), 11.0, pal.button);
            p.circle_stroke(help_r.center(), 10.5, Stroke::new(1.0, pal.field_border));
            p.text(help_r.center(), Align2::CENTER_CENTER, "?", bold(13.0), pal.text);
            if hr.clicked() {
                d.help = !d.help;
            }
            p.text(o + vec2(440.0, 593.0 + fy + 9.0), Align2::RIGHT_CENTER, tx("Numero di tracce da creare:", "Number of tracks to create:"), FontId::proportional(13.0), pal.text);
            let fr = Rect::from_min_size(o + vec2(443.0, 591.0 + fy), vec2(45.0, 23.0));
            if no_out {
                d.count_text = "0".into();
            }
            p.rect_filled(fr, CornerRadius::same(3), pal.button);
            let te = ui.put(
                fr.shrink2(vec2(4.0, 3.0)),
                egui::TextEdit::singleline(&mut d.count_text).id(egui::Id::unique("nt_count")).frame(egui::Frame::NONE).align(egui::Align2::CENTER_TOP).text_color(pal.text).font(FontId::proportional(13.0)).interactive(!no_out),
            );
            p.rect_stroke(fr.expand(if te.has_focus() { 1.5 } else { 0.0 }), CornerRadius::same(4), if te.has_focus() { Stroke::new(3.0, pal.accent.gamma_multiply(0.7)) } else { Stroke::new(1.0, pal.field_border) }, StrokeKind::Outside);
            if te.changed() {
                d.count_text.retain(|c| c.is_ascii_digit());
                d.count_text.truncate(3);
                if let Ok(n) = d.count_text.parse::<u32>() {
                    d.count = n.clamp(1, 255);
                }
            }
            if te.lost_focus() && !no_out {
                d.count_text = d.count.to_string();
            }
            let ok = d.supported() && !no_out;
            if push_btn(ui, "cancel", Rect::from_min_size(o + vec2(755.0, 592.0 + fy), vec2(74.0, 22.0)), tx("Annulla", "Cancel"), false, !d.no_cancel, pal).clicked() {
                done = Some(false);
            }
            if push_btn(ui, "create", Rect::from_min_size(o + vec2(837.0, 592.0 + fy), vec2(74.0, 22.0)), tx("Crea", "Create"), true, ok, pal).clicked() {
                done = Some(true);
            }
            if ok && ui.input(|i| i.key_pressed(Key::Enter)) {
                done = Some(true);
            }
            if !d.no_cancel && ui.input(|i| i.key_pressed(Key::Escape)) {
                done = Some(false);
            }
            if d.help {
                // Aiuto: fumetto giallo sopra il piede (testo di Sonora).
                let w = 520.0;
                let galley = ui.fonts_mut(|f| f.layout(format!("{}\n{}", card_title(d.kind), help_text(&d)), FontId::proportional(12.5), Color32::BLACK, w - 20.0));
                let hr = Rect::from_min_size(o + vec2(19.0, 586.0 + fy - galley.size().y - 20.0), vec2(w, galley.size().y + 16.0));
                p.rect_filled(hr, CornerRadius::same(6), Color32::from_rgb(0xf6, 0xe0, 0x6e));
                p.galley(hr.min + vec2(10.0, 8.0), galley, Color32::BLACK);
            }
        });
        if open_audio_prefs {
            self.show_audio_settings = true;
        }
        if done == Some(true) && (!d.supported() || no_out) {
            done = None;
        }
        if done == Some(false) && d.no_cancel {
            done = None;
        }
        match done {
            Some(true) => {
                self.new_tracks = None;
                self.create_tracks(&d, &instruments);
                self.new_tracks_last = Some(d.remembered());
            }
            Some(false) => {
                self.new_tracks = None;
                self.new_tracks_last = Some(d.remembered());
                // B-100: Annulla in un progetto nuovo senza tracce chiude il progetto e torna a
                // "Scegli un progetto".
                if self.project.tracks.is_empty() && self.path.is_none() {
                    self.saved = self.project.clone();
                    self.replace_project(engine::Project::default(), None);
                    self.open_chooser();
                }
            }
            None => self.new_tracks = Some(d),
        }
    }

    /// Crea le tracce scelte nella finestra.
    pub(crate) fn create_tracks(&mut self, d: &NewTracksDialog, instruments: &[vst3host::PluginInfo]) {
        let mut made: Vec<u64> = Vec::new();
        let n = d.count.max(1);
        match d.kind {
            AUDIO => {
                for k in 0..n {
                    self.add_track(InstrumentKind::Audio);
                    let Some(id) = self.selected_track else { continue };
                    let step = if d.stereo { 2 } else { 1 };
                    let input = if d.ascending_in { d.input as u32 + k * step } else { d.input as u32 };
                    if let Some(t) = self.project.track_mut(id) {
                        if let Instrument::Audio(p) = &mut t.instrument {
                            p.input = input.min(255) as u8;
                            p.stereo = d.stereo;
                            p.monitor = d.input_monitor;
                            p.armed = d.record_enable;
                        }
                        // «Carica patch di default» (manuale: senza, la traccia nasce senza
                        // plug-in): la patch audio di Sonora è Channel EQ + Compressor.
                        if d.load_default_patch && t.sfx.is_empty() && crate::browser13::default_patch(true).is_none() {
                            t.sfx.push(engine::audiofx::AudioFx::default_of(engine::audiofx::K_CHANNEL_EQ));
                            t.sfx.push(engine::audiofx::AudioFx::default_of(engine::audiofx::K_COMPRESSOR));
                        }
                    }
                    // Logic 13: «Usa come patch di default» per le tracce audio.
                    if d.load_default_patch {
                        if let Some(p) = crate::browser13::default_patch(true) {
                            crate::library::apply_patch(self, id, &p);
                        }
                    }
                    made.push(id);
                }
                // AX: nel dialogo del progetto nuovo Precount è spento, dopo aver creato la
                // traccia audio (base_principale_1440x900_IT.json) è acceso.
                self.project.count_in_on = true;
            }
            MIDI | PATTERN if d.sub[d.kind as usize] == 1 => {
                for k in 0..n {
                    self.add_track(InstrumentKind::Synth);
                    let Some(id) = self.selected_track else { continue };
                    let ch = if d.ext_channel == 0 { 0 } else if d.ext_ascending { ((d.ext_channel as u32 - 1 + k) % 16 + 1) as u8 } else { d.ext_channel };
                    let step = if d.stereo { 2 } else { 1 };
                    let input = if d.ascending_in { d.input as u32 + k * step } else { d.input as u32 };
                    if let Some(t) = self.project.track_mut(id) {
                        let mut x = engine::ExtMidi::new(&d.ext_port, ch);
                        if d.ext_plugin {
                            x.audio_in = Some((input.min(255) as u8, d.stereo));
                        }
                        t.name = if d.ext_port.is_empty() {
                            engine::tf!("MIDI esterno {}", "External MIDI {}", k + 1)
                        } else if ch == 0 {
                            d.ext_port.clone()
                        } else {
                            format!("{} {}", d.ext_port, ch)
                        };
                        t.ext_midi = Some(x);
                    }
                    made.push(id);
                }
            }
            SESSION => {
                for _ in 0..n {
                    let kind = match d.sub[SESSION as usize] {
                        0 => engine::model::SessionPlayerKind::Drummer,
                        1 => engine::model::SessionPlayerKind::BassPlayer,
                        _ => engine::model::SessionPlayerKind::KeyboardPlayer,
                    };
                    let style = (!d.sp_style.is_empty()).then_some(d.sp_style.as_str());
                    let id = self.add_session_player_track(kind, style, d.sp_default_chords);
                    made.push(id);
                }
            }
            _ => {
                let plugin = instruments.get(d.instrument.wrapping_sub(1)).filter(|_| d.instrument > 0);
                for _ in 0..n {
                    match plugin {
                        Some(info) => self.add_plugin_track(info),
                        // La traccia Motivo parte con la batteria, come il Drum Kit di Logic.
                        None => self.add_track(if d.kind == PATTERN { InstrumentKind::Drums } else { InstrumentKind::Synth }),
                    }
                    let Some(owner) = self.selected_track else { continue };
                    made.push(owner);
                    // Logic 13: patch di default dello strumento software (con «Patch di default»).
                    if plugin.is_none() && d.kind != PATTERN {
                        if let Some(p) = crate::browser13::default_patch(false) {
                            crate::library::apply_patch(self, owner, &p);
                        }
                    }
                    if d.kind == PATTERN {
                        crate::stepeditor::create_pattern_region(self);
                    }
                    // Multi-timbrico: le altre parti usano lo stesso channel strip sui canali successivi.
                    if plugin.is_some() && d.multi {
                        let src = self.project.track(owner).cloned();
                        if let Some(src) = src {
                            for ch in 2..=d.parts.clamp(2, 16) {
                                let id = self.make_shared_track(owner, &src, ch as u8);
                                made.push(id);
                            }
                        }
                    }
                }
                // Con uno strumento plug-in scelto se ne apre la finestra.
                if plugin.is_some() {
                    if let Some(uid) = made.first().and_then(|t| self.project.track(*t)).and_then(|t| if let Instrument::Plugin(p) = &t.instrument { Some(p.uid) } else { None }) {
                        self.toggle_plugin_editor(uid);
                    }
                }
            }
        }
        if let Some(&first) = made.first() {
            self.selected_track = Some(first);
            self.track_sel = made.clone();
        }
        if d.surround_out {
            crate::surpan::apply_output(&mut self.project, &made, engine::Output::Surround);
        }
        let external = matches!(d.kind, MIDI | PATTERN) && d.sub[d.kind as usize] == 1;
        let lib = match d.kind {
            SESSION => d.sp_open_library,
            AUDIO => d.audio_library,
            _ => d.open_library,
        };
        if lib && !external {
            self.show_library = true;
        }
        // Session Player e Motivo con «Apri editor»: l'editor in basso si apre sulla scheda
        // giusta e prende il fuoco (B-104).
        if d.kind == SESSION && d.open_editor {
            self.bottom = Some(crate::app::BottomTab::PianoRoll);
            self.pr_editor_tab = 2;
            self.kfocus = "piano";
        }
        if d.kind == PATTERN && d.sub[PATTERN as usize] == 0 && d.open_editor {
            self.bottom = Some(crate::app::BottomTab::PianoRoll);
            self.pr_editor_tab = 1;
            self.kfocus = "piano";
        }
    }
}


pub fn sp_kind(sub: u8) -> engine::model::SessionPlayerKind {
    match sub {
        0 => engine::model::SessionPlayerKind::Drummer,
        1 => engine::model::SessionPlayerKind::BassPlayer,
        _ => engine::model::SessionPlayerKind::KeyboardPlayer,
    }
}

/// Testo del menu Ingresso audio («Ingresso 1», «Ingresso 1-2»).
fn input_label(d: &NewTracksDialog) -> String {
    engine::AudioTrackParams { input: d.input, stereo: d.stereo, ..Default::default() }.input_label()
}

/// Voci del menu Ingresso audio (mono e coppie stereo).
fn in_menu(ui: &mut egui::Ui, d: &mut NewTracksDialog, in_ch: usize) {
    for c in 0..in_ch {
        let p = engine::AudioTrackParams { input: c as u8, stereo: false, ..Default::default() };
        if crate::theme::sel_label(ui, !d.stereo && d.input == c as u8, p.input_label()).clicked() {
            d.input = c as u8;
            d.stereo = false;
            ui.close();
        }
    }
    ui.separator();
    for c in (0..in_ch.saturating_sub(1)).step_by(2) {
        let p = engine::AudioTrackParams { input: c as u8, stereo: true, ..Default::default() };
        if crate::theme::sel_label(ui, d.stereo && d.input == c as u8, p.input_label()).clicked() {
            d.input = c as u8;
            d.stereo = true;
            ui.close();
        }
    }
}

/// Voci del menu Uscita audio: Uscita stereo oppure Uscita ▸ Surround.
fn out_menu(ui: &mut egui::Ui, surround: &mut bool) {
    if crate::theme::sel_label(ui, !*surround, tx("Uscita stereo", "Stereo Output")).clicked() {
        *surround = false;
        ui.close();
    }
    crate::theme::menu_btn(ui, tx("Uscita", "Output"), |ui| {
        if crate::theme::sel_label(ui, !*surround, tx("Uscita 1-2", "Output 1-2")).clicked() {
            *surround = false;
            ui.close();
        }
        if crate::theme::sel_label(ui, *surround, "Surround").clicked() {
            *surround = true;
            ui.close();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::audiofx::{K_CHANNEL_EQ, K_COMPRESSOR, K_LIMITER};

    fn app() -> SonoraApp {
        crate::menumodel::parity::base_app()
    }

    /// Posizioni e misure in punti dei dump AX (foglio a 815,373 sullo schermo).
    #[test]
    fn geometria_come_ax() {
        assert_eq!((SHEET_W, SHEET_H, DETAILS_H), (930.0, 633.0, 250.0));
        let o = pos2(815.0, 373.0);
        for k in 0..4u8 {
            for i in 0..card_subs(k).len() {
                let r = sub_rect(o, k, i);
                assert_eq!((r.left(), r.top(), r.width(), r.height()), (853.0 + 225.0 * k as f32, 533.0 + 34.0 * i as f32, 179.0, 28.0));
            }
        }
        // Le schede contengono i loro gruppi di pulsanti (AX: x 845 + 225·k, 187 di larghezza).
        for k in 0..4u8 {
            let t = tile_rect(o, k);
            assert!(t.left() <= 845.0 + 225.0 * k as f32 && t.right() >= 845.0 + 225.0 * k as f32 + 187.0);
            assert!(t.top() < 533.0 && t.bottom() > 533.0 + 96.0);
        }
    }

    /// Valori di default dei quattro dump AX.
    #[test]
    fn valori_di_default_come_ax() {
        let d = NewTracksDialog::new(MIDI);
        assert!(d.details, "Dettagli aperto");
        // MIDI e Motivo: Multi-timbrico spento con 4 parti, Apri libreria acceso, Apri editor acceso.
        assert!(!d.multi && d.parts == 4 && d.open_library && d.open_editor);
        // Audio: Crescente, Carica patch, Apri libreria, Monitoraggio, Abilita registrazione spenti.
        assert!(!d.ascending_in && !d.load_default_patch && !d.audio_library && !d.input_monitor && !d.record_enable);
        // Session Player: Apri libreria spento, Apri editor acceso, stile Pop rock.
        assert!(!d.sp_open_library);
        assert_eq!(crate::sessionplayer::style_label(sp_kind(0), crate::sessionplayer::default_style(sp_kind(0))), "Pop rock");
        assert_eq!(d.count, 1);
        assert_eq!(d.count_text, "1");
    }

    /// B-030 / B-104: Drummer «Pop rock» → ritmo 110, regione di 8 battute, Channel EQ +
    /// Limiter, editor Session Player aperto col fuoco, Libreria chiusa.
    #[test]
    fn crea_drummer_come_logic() {
        let mut a = app();
        let mut d = NewTracksDialog::new(SESSION);
        d.sub[SESSION as usize] = 0;
        a.create_tracks(&d, &[]);
        let t = a.project.track(a.selected_track.unwrap()).unwrap();
        assert_eq!(t.regions.len(), 1);
        assert_eq!(t.regions[0].name, "Drummer - Pop rock");
        assert_eq!(t.regions[0].length, a.project.ticks_per_bar() * 8);
        assert_eq!(a.project.bpm, 110.0);
        let kinds: Vec<u8> = t.sfx.iter().map(|f| f.kind()).collect();
        assert_eq!(kinds, [K_CHANNEL_EQ, K_LIMITER]);
        assert!(a.bottom == Some(crate::app::BottomTab::PianoRoll));
        assert_eq!(a.pr_editor_tab, 2);
        assert_eq!(a.kfocus, "piano");
        assert!(!a.show_library);
    }

    /// Motivo con «Apri editor»: regione motivo e step sequencer in basso; Libreria aperta.
    #[test]
    fn crea_motivo_apre_lo_step_sequencer() {
        let mut a = app();
        let d = NewTracksDialog::new(PATTERN);
        a.create_tracks(&d, &[]);
        let t = a.project.track(a.selected_track.unwrap()).unwrap();
        assert!(t.regions.iter().any(|r| r.pattern.is_some()));
        assert_eq!(a.pr_editor_tab, 1);
        assert!(a.show_library);
    }

    /// Audio: «Carica patch di default» decide se la traccia nasce con i plug-in; Monitoraggio,
    /// Abilita registrazione, ingressi crescenti.
    #[test]
    fn audio_patch_e_ingressi() {
        let mut a = app();
        let mut d = NewTracksDialog::new(AUDIO);
        d.count = 3;
        d.ascending_in = true;
        d.input_monitor = true;
        d.record_enable = true;
        a.create_tracks(&d, &[]);
        let made = a.track_sel.clone();
        let ins: Vec<u8> = made.iter().map(|id| a.project.track(*id).unwrap()).map(|t| if let Instrument::Audio(p) = &t.instrument { assert!(p.monitor && p.armed); p.input } else { 99 }).collect();
        assert_eq!(ins, [0, 1, 2]);
        assert!(a.project.track(made[2]).unwrap().sfx.is_empty(), "senza patch di default nessun plug-in");
        assert!(!a.show_library);
        d.count = 1;
        d.load_default_patch = true;
        d.audio_library = true;
        a.create_tracks(&d, &[]);
        let kinds: Vec<u8> = a.project.track(a.selected_track.unwrap()).unwrap().sfx.iter().map(|f| f.kind()).collect();
        assert_eq!(kinds, [K_CHANNEL_EQ, K_COMPRESSOR]);
        assert!(a.show_library);
    }

    /// B-101: eliminata l'ultima traccia si riapre la finestra con Annulla disattivato, ed Esc
    /// non la chiude. B-102: la finestra ricorda tipo e sottotipo.
    #[test]
    fn ultima_traccia_e_ultimo_tipo() {
        let mut a = app();
        a.track_sel = a.project.tracks.iter().map(|t| t.id).collect();
        a.delete_selected_track();
        a.apply_pending_delete_for_test();
        assert!(a.project.tracks.is_empty());
        assert!(a.new_tracks.as_ref().is_some_and(|d| d.no_cancel));
        let ctx = egui::Context::default();
        let mut raw = egui::RawInput::default();
        raw.events.push(egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() });
        ctx.run_ui(raw, |ui| a.new_tracks_ui(ui.ctx())).textures_delta.clear();
        assert!(a.new_tracks.is_some(), "Esc non chiude con Annulla disattivato");
        let mut d = NewTracksDialog::new(AUDIO);
        d.sub[AUDIO as usize] = 1;
        d.count = 5;
        d.help = true;
        let r = d.remembered();
        assert_eq!((r.kind, r.sub[3], r.count, r.help, r.no_cancel), (AUDIO, 1, 1, false, false));
    }

    /// Il foglio si disegna centrato nella finestra (1440 × 900: 255,134) e Invio crea.
    #[test]
    fn foglio_centrato_e_invio_crea() {
        let mut a = app();
        a.new_tracks = Some(NewTracksDialog::new(MIDI));
        let n = a.project.tracks.len();
        let ctx = egui::Context::default();
        let raw = || egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0))), ..Default::default() };
        ctx.run_ui(raw(), |ui| a.new_tracks_ui(ui.ctx())).textures_delta.clear();
        let r = ctx.memory(|m| m.area_rect(egui::Id::unique("new_tracks_sheet"))).unwrap();
        assert_eq!((r.left(), r.top(), r.width(), r.height()), (255.0, 134.0, 930.0, 633.0));
        let mut ev = raw();
        ev.events.push(egui::Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() });
        ctx.run_ui(ev, |ui| a.new_tracks_ui(ui.ctx())).textures_delta.clear();
        assert!(a.new_tracks.is_none());
        assert_eq!(a.project.tracks.len(), n + 1);
    }
}
