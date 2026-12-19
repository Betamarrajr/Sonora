//! Superficie sonora di Logic 13 (Finestra ▸ Mostra Superficie sonora, ⌘K; manuale 13 «Use the Play
//! Surface»): sostituisce la vecchia «tastiera grafica».
//!
//! Misure dall'AX `superficie_sonora_Keyboard_strisce_accordi_1115x500_IT.json` (finestra 1115×500
//! con la barra del titolo di 28 pt): in alto Sustain 101×26 a (9,31), tipo d'accordo 5/7/Sus/Dim
//! (4 segmenti 57×24 da x 118), panoramica della tastiera 374×30 a (370,32), Arpeggiatore 36+28 a
//! (795,32), «Tono polifonico» 119×26 a (869,31), Registra sulla traccia Accordo 38×26 a (996,31),
//! Altro 64×26 a (1042,31); a sinistra Velocity, Mod e Tono (56×137 da x 6, y 66/…); Chord Strips
//! 12 colonne 83×81 da (64,66), minori sopra e maggiori sotto (passo 87); sotto la tastiera.
//! Menu Altro: `locale_IT_superficie_sonora_Altro.json`.
//!
//! Comportamento (manuale 13): clic sui tasti = nota con velocity del cursore; trascinamento
//! verticale = Asse Y (modulazione, pressione, aftertouch polifonico o velocity); Sustain (Tab);
//! Z/X ottave; clic su una Chord Strip = accordo (5, 7, Sus, Dim lo cambiano); Registra sulla
//! traccia Accordo = gli accordi suonati vanno nella traccia globale Accordo alla testina.
//! Non replicato: Sidecar/iPad e lo strisciare sulle Chord Strips (solo clic); «Tono polifonico»
//! invia il pitch bend di canale trascinando in orizzontale.

use crate::app::SonoraApp;
use crate::menumodel::Mb;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, Ui, pos2, vec2};
use engine::lang::tx;
use engine::{Command, MidiMsg};

pub const SIZE: [f32; 2] = [1115.0, 472.0];

#[derive(Clone, Debug)]
pub struct PsState {
    pub sustain: bool,
    /// Tipo d'accordo: 5, 7, Sus, Dim (si possono combinare 7 con Sus o Dim).
    pub five: bool,
    pub seven: bool,
    pub sus: bool,
    pub dim: bool,
    pub arp: bool,
    pub poly_pitch: bool,
    pub rec_chords: bool,
    pub velocity: u8,
    pub modwheel: u8,
    pub bend: f32,
    /// Nota più bassa visibile (36 = C1 come nel PNG).
    pub low: u8,
    /// Superficie: 0 traccia attuale (automatica), 1 tasti e accordi, 2 pad percussioni.
    pub surface: u8,
    /// Tastiera musicale: 0 note, 1 accordi, 2 percussioni.
    pub typing: u8,
    pub show_letters: bool,
    pub show_keys: bool,
    pub show_chords: bool,
    pub show_custom: bool,
    /// Asse Y: 0 non attivo, 1 modulazione, 2 pressione canale, 3 aftertouch polifonico, 4 velocity.
    pub y_axis: u8,
    /// Dimensioni: 0 automatico, 1 XS … 6 XXL.
    pub size: u8,
    /// Righe di accordi: 2, 3, 4, 6.
    pub rows: u8,
    /// Layout: 0 circolo delle quinte, 1 cromatica.
    pub layout: u8,
    /// Root: 0 automatico, 1…12 Do…Si.
    pub root: u8,
    /// Bass: 0 non attivo, 1 −12, 2 −24.
    pub bass: u8,
    /// Tipo d'accordo Alt (con 3 righe o più al posto di «5»): qualità alternative.
    pub alt: bool,
    /// Riga di accordi personalizzati: (nome, note) al massimo 12; apprendimento acceso, ultimo
    /// accordo personalizzato premuto.
    pub custom: Vec<(String, Vec<u8>)>,
    pub learn: bool,
    pub last_custom: Option<usize>,
    /// Pad percussioni: pagina (0…3), modo del clic (Altro: 0 Pad percussioni, 1 Velocity = altezza
    /// del clic, 2 Ripeti = posizione orizzontale), Frequenza della ripetizione (0 spenta, 1…6 =
    /// 1/32, 1/16T, 1/16, 1/8T, 1/8, 1/4) e Gate.
    pub page: u8,
    pub pad_mode: u8,
    pub rate: u8,
    pub gate: f32,
    /// Ripetizione in corso: nota, prossimo colpo (s), intervallo (s), velocity.
    repeat: Option<(u8, f64, f64, u8)>,
    /// Note da spegnere (nota, istante in s) per il Gate dei pad.
    pad_off: Vec<(u8, f64)>,
    /// Note suonate dal puntatore (per spegnerle al rilascio).
    held: Vec<u8>,
    last_y: Option<f32>,
}

impl Default for PsState {
    fn default() -> Self {
        PsState { sustain: false, five: false, seven: false, sus: false, dim: false, arp: false, poly_pitch: false, rec_chords: false, velocity: 90, modwheel: 0, bend: 0.0, low: 36, surface: 0, typing: 0, show_letters: true, show_keys: true, show_chords: true, show_custom: false, y_axis: 3, size: 0, rows: 3, layout: 1, root: 0, bass: 0, alt: false, custom: Vec::new(), learn: true, last_custom: None, page: 0, pad_mode: 0, rate: 0, gate: 0.5, repeat: None, pad_off: Vec::new(), held: Vec::new(), last_y: None }
    }
}

const NAMES: [&str; 12] = ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];
/// Nomi delle note come nelle Chord Strips della 13 in italiano (PNG: «Do♯m», «Mi♭5»).
const NAMES_IT: [&str; 12] = ["Do", "Do♯", "Re", "Mi♭", "Mi", "Fa", "Fa♯", "Sol", "La♭", "La", "Si♭", "Si"];

pub fn note_label(pc: u8) -> &'static str {
    if engine::lang::english() { NAMES[pc as usize % 12] } else { NAMES_IT[pc as usize % 12] }
}

/// Tipi di riga delle Chord Strips: 0 power (5), 1 minore, 2 maggiore, 3 sus, 4 diminuito.
/// Con 2 righe minori e maggiori (PNG 1115×500), con 3 power/minori/maggiori (PNG della riga
/// personalizzata, 1400×600); 4 e 6 righe aggiungono sus e diminuiti (ipotesi: l'audit non le mostra).
pub fn row_kinds(rows: u8) -> Vec<u8> {
    match rows {
        0..=2 => vec![1, 2],
        3 => vec![0, 1, 2],
        4 => vec![0, 1, 2, 3],
        _ => vec![0, 1, 2, 3, 4, 4],
    }
}

/// Pulsanti del tipo d'accordo: «5» c'è solo senza la riga power (PNG: con 3 righe 7/Sus/Dim/Alt).
pub fn kind_buttons(rows: u8) -> [&'static str; 4] {
    if rows >= 3 { ["7", "Sus", "Dim", "Alt"] } else { ["5", "7", "Sus", "Dim"] }
}

/// Note dell'accordo di una riga `kind` (vedi `row_kinds`).
pub fn chord_notes_kind(st: &PsState, pc: u8, kind: u8) -> Vec<u8> {
    let base = 48 + pc;
    let mut iv: Vec<u8> = match kind {
        0 => vec![0, 7, 12],
        3 => vec![0, 5, 7],
        4 => vec![0, 3, 6],
        _ if st.five => vec![0, 7, 12],
        _ if st.dim => vec![0, 3, 6],
        _ if st.sus => vec![0, 5, 7],
        // Alt: qualità alternative (manuale: aumentato sulle maggiori, sesta sulle minori; ipotesi).
        2 if st.alt => vec![0, 4, 8],
        1 if st.alt => vec![0, 3, 7, 9],
        1 => vec![0, 3, 7],
        _ => vec![0, 4, 7],
    };
    if st.seven && kind != 0 && !st.five {
        iv.push(if st.dim || kind == 4 { 9 } else { 10 });
    }
    let mut out: Vec<u8> = iv.into_iter().map(|i| base + i).collect();
    match st.bass {
        1 => out.insert(0, base - 12),
        2 => out.insert(0, base - 24),
        _ => {}
    }
    out
}

/// Nome mostrato sulla Chord Strip (PNG 13: «Do5», «Dom», «Do»).
pub fn strip_label(pc: u8, kind: u8) -> String {
    let n = note_label(pc);
    match kind {
        0 => format!("{n}5"),
        1 => format!("{n}m"),
        3 => format!("{n}sus4"),
        4 => format!("{n}dim"),
        _ => n.to_string(),
    }
}

/// Ordine delle colonne: cromatico (C…B) o circolo delle quinte (C, G, D…).
pub fn columns(layout: u8) -> [u8; 12] {
    let mut c = [0u8; 12];
    for (i, x) in c.iter_mut().enumerate() {
        *x = if layout == 0 { ((i * 7) % 12) as u8 } else { i as u8 };
    }
    c
}

/// Note dell'accordo con radice `pc` (0 = Do), minore o maggiore, con i modificatori 5/7/Sus/Dim.
#[cfg(test)]
pub fn chord_notes(st: &PsState, pc: u8, minor: bool) -> Vec<u8> {
    chord_notes_kind(st, pc, if minor { 1 } else { 2 })
}

/// Nome dell'accordo per la traccia Accordo (es. «C♯m7»).
#[cfg(test)]
pub fn chord_name(st: &PsState, pc: u8, minor: bool) -> String {
    chord_name_kind(st, pc, if minor { 1 } else { 2 })
}

pub fn chord_name_kind(st: &PsState, pc: u8, kind: u8) -> String {
    let minor = kind == 1;
    let mut s = NAMES[pc as usize % 12].to_string();
    if kind == 0 {
        s += "5";
        return s;
    }
    if kind == 3 {
        s += "sus4";
        return s;
    }
    if kind == 4 {
        s += "dim";
        return s;
    }
    if st.alt {
        s += if minor { "m6" } else { "aug" };
        return s;
    }
    if st.five {
        s += "5";
        return s;
    }
    if st.dim {
        s += "dim";
    } else if st.sus {
        s += "sus4";
    } else if minor {
        s += "m";
    }
    if st.seven {
        s += "7";
    }
    s
}

// ------------------------------------------------------------------ riga accordi personalizzata

/// Aggiunge un accordo alla riga personalizzata (al massimo 12, manuale «Create custom Chord Strips»).
pub fn add_custom(st: &mut PsState, name: String, notes: Vec<u8>) -> bool {
    if st.custom.len() >= 12 || notes.is_empty() {
        return false;
    }
    st.custom.push((name, notes));
    true
}

/// Note di un accordo dal nome della traccia Accordo («Am7», «F/C»), a partire da Do3 (48).
pub fn spec_notes(name: &str) -> Vec<u8> {
    let pcs = engine::chords::chord_pitch_classes(name);
    let Some(&root) = pcs.first() else { return Vec::new() };
    let mut out = Vec::new();
    let mut last = 0u8;
    for pc in pcs {
        let mut n = 48 + root + (pc + 12 - root) % 12;
        while n <= last {
            n += 12;
        }
        out.push(n);
        last = n;
    }
    out
}

/// Altro ▸ Definisci accordi dalla traccia accordi: un accordo per ogni tipo presente.
pub fn define_from_chord_track(app: &mut SonoraApp) {
    let mut names: Vec<String> = Vec::new();
    let mut chords = app.project.chords.clone();
    chords.sort_by_key(|c| c.tick);
    for c in chords {
        if !names.contains(&c.name) {
            names.push(c.name.clone());
        }
    }
    app.ps.custom.clear();
    for n in names {
        let notes = spec_notes(&n);
        add_custom(&mut app.ps, n, notes);
    }
}

/// Altro ▸ Definisci accordi da tonalità: gli accordi della tonalità del progetto in ordine di
/// circolo delle quinte (IV, I, V, ii, vi, iii, vii°; in minore iv, i, v, VI, III, VII, ii°).
pub fn define_from_key(app: &mut SonoraApp) {
    let key = app.project.key_at(app.position().max(0.0) as u64);
    let romans: [&str; 7] = if key.minor { ["iv", "i", "v", "VI", "III", "VII", "ii°"] } else { ["IV", "I", "V", "ii", "vi", "iii", "vii°"] };
    app.ps.custom.clear();
    for r in romans {
        if let Some(n) = engine::chords::roman_to_chord(r, key) {
            let notes = spec_notes(&n);
            add_custom(&mut app.ps, n, notes);
        }
    }
}

pub fn delete_custom(st: &mut PsState, i: usize) {
    if i < st.custom.len() {
        st.custom.remove(i);
        st.last_custom = None;
    }
}

// ------------------------------------------------------------------ pad percussioni

/// Frequenze della ripetizione delle note (manuale «Values for note repeat»): etichetta e battiti.
pub const RATES: [(&str, f64); 6] = [("1/32", 0.125), ("1/16T", 1.0 / 6.0), ("1/16", 0.25), ("1/8T", 1.0 / 3.0), ("1/8", 0.5), ("1/4", 1.0)];

/// Lettere della tastiera musicale dei pad, dal pad in basso a sinistra (PNG: Z X C V, A S D F,
/// Q W E R, 1 2 3 4).
pub const PAD_LETTERS: [&str; 16] = ["Z", "X", "C", "V", "A", "S", "D", "F", "Q", "W", "E", "R", "1", "2", "3", "4"];

/// Nota del pad `k` (0 = in basso a sinistra) della pagina: la pagina 1 parte da Do1 (36, PNG);
/// le pagine seguenti proseguono di 16 note (ipotesi: l'audit mostra solo la pagina 1).
pub fn pad_note(page: u8, k: usize) -> u8 {
    (36 + page as usize * 16 + k).min(127) as u8
}

/// Nome del pezzo della batteria (nomi generici GM, non quelli dei kit di Logic).
pub fn pad_name(n: u8) -> &'static str {
    const GM: [&str; 47] = [
        "Kick 2", "Kick 1", "Side Stick", "Snare 1", "Clap", "Snare 2", "Low Floor Tom", "Closed HiHat", "High Floor Tom", "Pedal HiHat", "Low Tom", "Open HiHat", "Low Mid Tom", "High Mid Tom", "Crash 1", "High Tom", "Ride 1", "China", "Ride Bell", "Tambourine", "Splash", "Cowbell", "Crash 2", "Vibraslap", "Ride 2", "High Bongo", "Low Bongo", "Mute Conga", "Open Conga", "Low Conga", "High Timbale", "Low Timbale", "High Agogo", "Low Agogo", "Cabasa", "Maracas", "Short Whistle", "Long Whistle", "Short Guiro", "Long Guiro", "Claves", "High Block", "Low Block", "Mute Cuica", "Open Cuica", "Mute Triangle", "Open Triangle",
    ];
    if (35..=81).contains(&n) { GM[(n - 35) as usize] } else { "Perc" }
}

/// Famiglia del pezzo per l'icona e il colore: 0 cassa, 1 rullante, 2 piatti e charleston, 3 tom e
/// percussioni, 4 battimani.
pub fn pad_family(n: u8) -> u8 {
    match n {
        35 | 36 => 0,
        37 | 38 | 40 => 1,
        42 | 44 | 46 | 49 | 51 | 52 | 53 | 55 | 57 | 59 => 2,
        39 => 4,
        _ => 3,
    }
}

/// Velocity dalla posizione verticale nel pad (modo Velocity: in alto 127, in basso 1).
pub fn pad_velocity_at(fy: f32) -> u8 {
    (127.0 - fy.clamp(0.0, 1.0) * 126.0).round() as u8
}

/// Frequenza dalla posizione orizzontale nel pad (modo Ripeti: da sinistra 1/4 a destra 1/32).
pub fn pad_rate_at(fx: f32) -> u8 {
    6 - ((fx.clamp(0.0, 0.999) * 6.0) as u8)
}

/// Superficie con i pad: Pad percussioni scelto, o automatica su una traccia di batteria.
pub fn drum_surface(app: &SonoraApp) -> bool {
    app.ps.surface == 2 || (app.ps.surface == 0 && app.selected_track.and_then(|t| app.project.track(t)).is_some_and(|t| matches!(t.instrument, engine::Instrument::Drums(_))))
}

/// Colpo su un pad: nota con velocity e, con una frequenza, ripetizione finché il pad è premuto.
pub fn pad_hit(app: &mut SonoraApp, note: u8, vel: u8, rate: u8, now: f64) {
    release(app);
    notes_on(app, &[note], vel);
    let bpm = app.project.bpm_at(app.position().max(0.0) as u64).max(1.0);
    app.ps.repeat = (rate > 0).then(|| {
        let iv = 60.0 / bpm * RATES[(rate - 1) as usize % 6].1;
        (note, now + iv, iv, vel)
    });
    if let Some((_, _, iv, _)) = app.ps.repeat {
        app.ps.pad_off.push((note, now + iv * app.ps.gate.clamp(0.05, 1.0) as f64));
    }
}

/// Ripetizioni e Gate dei pad (chiamato a ogni fotogramma).
pub fn pad_tick(app: &mut SonoraApp, now: f64) {
    let due: Vec<u8> = app.ps.pad_off.iter().filter(|x| x.1 <= now).map(|x| x.0).collect();
    app.ps.pad_off.retain(|x| x.1 > now);
    for n in due {
        send(app, MidiMsg::NoteOff { pitch: n, velocity: engine::RELEASE_VELOCITY });
    }
    if let Some((n, next, iv, vel)) = app.ps.repeat {
        if now >= next {
            send(app, MidiMsg::NoteOn { pitch: n, velocity: vel.max(1) });
            app.ps.pad_off.push((n, now + iv * app.ps.gate.clamp(0.05, 1.0) as f64));
            app.ps.repeat = Some((n, next + iv, iv, vel));
        }
    }
}

fn send(app: &mut SonoraApp, msg: MidiMsg) {
    app.sync_engine_pub();
    app.audio.send(Command::MidiIn { port: None, channel: 0, msg });
}

fn notes_on(app: &mut SonoraApp, notes: &[u8], vel: u8) {
    for &n in notes {
        send(app, MidiMsg::NoteOn { pitch: n, velocity: vel.max(1) });
        app.ps.held.push(n);
    }
}

fn release(app: &mut SonoraApp) {
    let held = std::mem::take(&mut app.ps.held);
    for n in held {
        send(app, MidiMsg::NoteOff { pitch: n, velocity: engine::RELEASE_VELOCITY });
    }
    app.ps.last_y = None;
}

/// Registra sulla traccia Accordo: l'accordo suonato va nella traccia globale alla testina.
pub fn record_chord(app: &mut SonoraApp, name: &str) {
    let at = app.position().max(0.0) as u64;
    let bar = app.project.ticks_per_bar().max(1);
    let at = at / bar * bar;
    app.project.chords.retain(|c| c.tick != at);
    app.project.add_chord(at, name);
}

/// Inserisce o toglie l'Arpeggiatore come primo effetto MIDI della traccia selezionata.
pub fn toggle_arp(app: &mut SonoraApp) {
    let Some(t) = app.selected_track else { return };
    let on = !app.ps.arp;
    if let Some(tr) = app.project.track_mut(t) {
        if on {
            if !tr.midi_fx.iter().any(|f| matches!(f, engine::MidiFx::Arpeggiator(_))) {
                tr.midi_fx.insert(0, engine::MidiFx::Arpeggiator(Default::default()));
            }
        } else {
            tr.midi_fx.retain(|f| !matches!(f, engine::MidiFx::Arpeggiator(_)));
        }
    }
    app.ps.arp = on;
}

fn seg(p: &egui::Painter, r: Rect, label: &str, on: bool) {
    p.rect_filled(r, CornerRadius::same(6), if on { crate::theme::BLUE_ON } else { Color32::from_rgb(0x2c, 0x2c, 0x2c) });
    p.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(13.0), Color32::from_gray(0xe6));
}

fn is_black(p: u8) -> bool {
    matches!(p % 12, 1 | 3 | 6 | 8 | 10)
}

/// Lettere della tastiera musicale (A = Do della seconda ottava visibile, come nel PNG).
fn letter(pc_from_c: i32) -> Option<&'static str> {
    Some(match pc_from_c {
        0 => "A",
        1 => "W",
        2 => "S",
        3 => "E",
        4 => "D",
        5 => "F",
        6 => "T",
        7 => "G",
        8 => "Y",
        9 => "H",
        10 => "U",
        11 => "J",
        12 => "K",
        13 => "O",
        14 => "L",
        15 => "P",
        16 => ";",
        17 => "'",
        _ => return None,
    })
}

/// La finestra.
pub fn window(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.show_keyboard {
        if !app.ps.held.is_empty() {
            release(app);
        }
        return;
    }
    let track = app.selected_track.and_then(|t| app.project.track(t)).map(|t| t.name.clone()).unwrap_or_default();
    let title = format!("{} - {} - {}", app.project.name, if drum_surface(app) { "Drums" } else { "Keyboard" }, track);
    let mut open = true;
    egui::Window::new(title)
        .id(egui::Id::unique("play_surface"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_size(SIZE)
        .min_size([700.0, 300.0])
        .frame(egui::Frame::window(&ctx.global_style()).fill(Color32::from_rgb(0x1e, 0x1e, 0x1e)))
        .show(ctx, |ui| body(app, ui));
    if !open {
        release(app);
        app.show_keyboard = false;
    }
}

fn body(app: &mut SonoraApp, ui: &mut Ui) {
    let full = ui.available_rect_before_wrap();
    let full = Rect::from_min_size(full.min, vec2(full.width().max(700.0), full.height().max(300.0)));
    ui.allocate_rect(full, Sense::hover());
    let p = ui.painter().clone();
    let (l, t) = (full.left() - 4.0, full.top() - 3.0);
    let sx = (full.width() + 8.0) / SIZE[0];
    let x = |v: f32| l + v * sx;
    let now = ui.input(|i| i.time);
    pad_tick(app, now);
    if app.ps.repeat.is_some() || !app.ps.pad_off.is_empty() {
        ui.ctx().request_repaint();
    }
    if drum_surface(app) {
        pads_body(app, ui, full, now);
        return;
    }
    // ---- Barra superiore.
    let sus_r = Rect::from_min_size(pos2(x(9.0), t), vec2(101.0 * sx, 26.0));
    seg(&p, sus_r, "Sustain", app.ps.sustain);
    if ui.interact(sus_r, egui::Id::unique("ps_sus"), Sense::click()).on_hover_text(tx("Mantieni le note con il pedale sustain (CC64). Tasti: Tab", "Hold notes with the sustain pedal (CC64). Keys: Tab")).clicked() {
        toggle_sustain(app);
    }
    // Righe mostrate: con la finestra bassa (Dimensioni automatiche) al massimo 2 (PNG 1115×500),
    // più alta tutte quelle scelte (PNG 1400×600 con 3 righe); soglia di Sonora.
    let shown_rows = if full.height() < 540.0 { app.ps.rows.min(2) } else { app.ps.rows };
    let kinds = kind_buttons(shown_rows);
    for (k, lab) in kinds.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x(118.0 + k as f32 * 57.5), t + 1.0), vec2(56.0 * sx, 24.0));
        let on = match *lab {
            "5" => app.ps.five,
            "7" => app.ps.seven,
            "Sus" => app.ps.sus,
            "Dim" => app.ps.dim,
            _ => app.ps.alt,
        };
        seg(&p, r, lab, on);
        if ui.interact(r, egui::Id::unique(("ps_kind", k)), Sense::click()).on_hover_text(tx("Cambia tipo di accordo", "Change chord type")).clicked() {
            match *lab {
                "5" => app.ps.five = !app.ps.five,
                "7" => app.ps.seven = !app.ps.seven,
                "Sus" => {
                    app.ps.sus = !app.ps.sus;
                    app.ps.dim = false;
                    app.ps.alt = false;
                }
                "Dim" => {
                    app.ps.dim = !app.ps.dim;
                    app.ps.sus = false;
                    app.ps.alt = false;
                }
                _ => {
                    app.ps.alt = !app.ps.alt;
                    app.ps.sus = false;
                    app.ps.dim = false;
                }
            }
        }
    }
    // Panoramica: tutta l'estensione con il riquadro blu sulla parte visibile.
    let ov = Rect::from_min_size(pos2(x(370.0), t + 1.0), vec2(374.0 * sx, 30.0));
    let span = 50u8;
    crate::keyboards::mini_keyboard(&p, ov);
    let fx = |n: f32| ov.left() + n / 128.0 * ov.width();
    let blue = Rect::from_min_max(pos2(fx(app.ps.low as f32), ov.top()), pos2(fx((app.ps.low as f32 + span as f32).min(128.0)), ov.top() + 3.0));
    p.rect_filled(blue, 1.0, Color32::from_rgb(0x2a, 0x8c, 0xff));
    let ovr = ui.interact(ov, egui::Id::unique("ps_overview"), Sense::click_and_drag()).on_hover_text(tx("Trascina per scorrere, fai doppio clic per ripristinare, fai clic all’esterno per le ottave. Tasti: Z X", "Drag to scroll, double-click to reset, click outside for octaves. Keys: Z X"));
    if ovr.double_clicked() {
        app.ps.low = 36;
    } else if let Some(q) = ovr.interact_pointer_pos().filter(|_| ovr.dragged() || ovr.clicked()) {
        let n = ((q.x - ov.left()) / ov.width() * 128.0) as i32;
        if ovr.dragged() {
            app.ps.low = (n - span as i32 / 2).clamp(0, 127 - span as i32) as u8;
        } else if n < app.ps.low as i32 {
            app.ps.low = app.ps.low.saturating_sub(12);
        } else if n > (app.ps.low + span) as i32 {
            app.ps.low = (app.ps.low + 12).min(127 - span);
        }
    }
    // Arpeggiatore + preset.
    let arp_r = Rect::from_min_size(pos2(x(795.0), t + 1.0), vec2(36.0 * sx, 24.0));
    seg(&p, arp_r, "", app.ps.arp);
    for (k, dy) in [(0.0f32, 2.0f32), (4.0, -2.0), (8.0, 0.0), (12.0, -3.0)] {
        p.circle_filled(arp_r.center() + vec2(-6.0 + k, dy), 1.6, Color32::from_gray(0xe6));
    }
    if ui.interact(arp_r, egui::Id::unique("ps_arp"), Sense::click()).on_hover_text(tx("Inserisci un arpeggiatore, quindi ignoralo", "Insert an Arpeggiator, then bypass it")).clicked() {
        toggle_arp(app);
    }
    let arpm = Rect::from_min_size(pos2(x(832.0), t + 1.0), vec2(28.0 * sx, 24.0));
    seg(&p, arpm, "⌄", false);
    let arpr = ui.interact(arpm, egui::Id::unique("ps_arp_menu"), Sense::click());
    egui::Popup::menu(&arpr).show(|ui| {
        crate::theme::mac_menu_visuals(ui.visuals_mut());
        if crate::theme::btn(ui, tx("Apri plug-in", "Open Plug-in")).clicked() {
            app.status = tx("Apri l'Arpeggiatore dallo slot MIDI FX della traccia", "Open the Arpeggiator from the track's MIDI FX slot").into();
            ui.close();
        }
        if crate::theme::btn(ui, tx("Registra MIDI sulla traccia", "Record MIDI to Track")).clicked() {
            app.status = tx("Registra MIDI sulla traccia: attivalo nella finestra dell'Arpeggiatore", "Record MIDI to Track: turn it on in the Arpeggiator window").into();
            ui.close();
        }
    });
    let poly = Rect::from_min_size(pos2(x(869.0), t), vec2(119.0 * sx, 26.0));
    seg(&p, poly, tx("Tono polifonico", "Poly Pitch"), app.ps.poly_pitch);
    if ui.interact(poly, egui::Id::unique("ps_poly"), Sense::click()).on_hover_text(tx("Fai scorrere un tasto verticalmente per il controllo e orizzontalmente per il tono", "Slide a key vertically for control and horizontally for pitch")).clicked() {
        app.ps.poly_pitch = !app.ps.poly_pitch;
    }
    let rc = Rect::from_min_size(pos2(x(996.0), t), vec2(38.0 * sx, 26.0));
    seg(&p, rc, "", app.ps.rec_chords);
    p.rect_filled(Rect::from_center_size(rc.center(), vec2(3.0, 14.0)), 1.0, Color32::from_rgb(0xe8, 0x3b, 0x3b));
    for dy in [-4.0f32, 0.0, 4.0] {
        p.line_segment([rc.center() + vec2(-6.0, dy), rc.center() + vec2(-2.0, dy)], Stroke::new(1.0, Color32::from_gray(0xe6)));
    }
    if ui.interact(rc, egui::Id::unique("ps_rec_chords"), Sense::click()).on_hover_text(tx("Registra accordi nella traccia globale Accordo", "Record chords to the global Chord track")).clicked() {
        app.ps.rec_chords = !app.ps.rec_chords;
    }
    let more = Rect::from_min_size(pos2(x(1042.0), t), vec2(64.0 * sx, 26.0));
    seg(&p, more, "···  ⌄", false);
    let mr = ui.interact(more, egui::Id::unique("ps_more"), Sense::click()).on_hover_text(tx("Apri le impostazioni per la tastiera, gli accordi, i pad di percussioni e la tastiera musicale", "Open settings for the keyboard, chords, drum pads and musical typing"));
    egui::Popup::menu(&mr).show(|ui| {
        crate::theme::mac_menu_visuals(ui.visuals_mut());
        let mut m = Mb::ui(ui);
        more_mb(app, &mut m);
    });
    // ---- Controlli laterali.
    // PNG: etichetta in alto (Velocity a y 76, Mod 220, Tono 363 nella finestra) e pozzetto sotto.
    let side = |k: usize| Rect::from_min_size(pos2(x(6.0), t + 37.0 + k as f32 * 143.5), vec2(56.0 * sx, (full.bottom() - t - 40.0) / 3.0 - 6.0));
    for (k, lab) in [tx("Velocity", "Velocity"), "Mod", tx("Tono", "Pitch")].iter().enumerate() {
        let r = side(k);
        p.text(r.center_top() + vec2(0.0, 6.0), Align2::CENTER_CENTER, *lab, FontId::proportional(11.0), Color32::from_gray(0xc0));
        let well = Rect::from_min_max(r.min + vec2(2.0, 16.0), r.max);
        p.rect_filled(well, CornerRadius::same(8), Color32::from_rgb(0x0e, 0x0e, 0x0e));
        let f = match k {
            0 => app.ps.velocity as f32 / 127.0,
            1 => app.ps.modwheel as f32 / 127.0,
            _ => 0.5 + app.ps.bend * 0.5,
        };
        let yy = well.bottom() - 8.0 - f * (well.height() - 16.0);
        let col = match k {
            1 => Color32::from_rgb(0xf0, 0x8c, 0x2c),
            _ => Color32::from_rgb(0x2a, 0x8c, 0xff),
        };
        p.line_segment([pos2(well.left() + 12.0, yy), pos2(well.right() - 12.0, yy)], Stroke::new(3.0, col));
        if k == 0 {
            p.text(pos2(well.center().x, yy + 12.0), Align2::CENTER_CENTER, format!("{}", app.ps.velocity), FontId::proportional(10.0), Color32::from_gray(0xc0));
        }
        let resp = ui.interact(well, egui::Id::unique(("ps_side", k)), Sense::click_and_drag());
        if let Some(q) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
            let v = ((well.bottom() - 8.0 - q.y) / (well.height() - 16.0)).clamp(0.0, 1.0);
            match k {
                0 => app.ps.velocity = (v * 127.0).round().max(1.0) as u8,
                1 => {
                    app.ps.modwheel = (v * 127.0).round() as u8;
                    let mv = app.ps.modwheel;
                    send(app, MidiMsg::Cc { cc: 1, value: mv });
                }
                _ => {
                    app.ps.bend = v * 2.0 - 1.0;
                    let b = ((app.ps.bend + 1.0) * 8191.5).round().clamp(0.0, 16383.0) as u16;
                    send(app, MidiMsg::PitchBend(b));
                }
            }
        }
        // Il pitch bend torna al centro al rilascio (molla).
        if k == 2 && resp.drag_stopped() {
            app.ps.bend = 0.0;
            send(app, MidiMsg::PitchBend(8192));
        }
    }
    // ---- Chord Strips (righe secondo il numero scelto: power, minori, maggiori…) e riga
    // personalizzata.
    let mut top = t + 35.0;
    let mut pressed_any = ui.input(|i| i.pointer.primary_down());
    let alt_down = ui.input(|i| i.modifiers.alt);
    let n_rows = if app.ps.show_chords { row_kinds(shown_rows).len() } else { 0 } + usize::from(app.ps.show_custom);
    let row_h = if n_rows <= 2 { 81.0 } else { 69.0 };
    if app.ps.show_chords {
        for (ri, kind) in row_kinds(shown_rows).into_iter().enumerate() {
            for (ci, pc) in columns(app.ps.layout).iter().enumerate() {
                let r = Rect::from_min_size(pos2(x(64.0 + ci as f32 * 86.7), top + ri as f32 * row_h), vec2(83.0 * sx - 4.0, row_h - 4.0));
                let black = is_black(*pc);
                let resp = ui.interact(r, egui::Id::unique(("ps_chord", ri, ci)), Sense::click_and_drag());
                let on = resp.is_pointer_button_down_on();
                let base = if black { 0xa8 } else { 0xd8 };
                p.rect_filled(r, CornerRadius::same(5), Color32::from_gray(if on { base - 40 } else { base }));
                for k in 1..3 {
                    let xx = r.left() + r.width() * k as f32 / 3.0;
                    p.line_segment([pos2(xx, r.top() + 8.0), pos2(xx, r.bottom() - 8.0)], Stroke::new(1.0, Color32::from_gray(base - 20)));
                }
                p.text(r.center(), Align2::CENTER_CENTER, strip_label(*pc, kind), FontId::proportional(12.0), Color32::from_gray(0x60));
                if resp.drag_started() || (resp.clicked() && app.ps.held.is_empty()) {
                    release(app);
                    let notes = chord_notes_kind(&app.ps, *pc, kind);
                    let v = app.ps.velocity;
                    notes_on(app, &notes, v);
                    let name = chord_name_kind(&app.ps, *pc, kind);
                    if app.ps.rec_chords {
                        record_chord(app, &name);
                    }
                    // Apprendi accordi (riga personalizzata visibile) o Alt+clic: l'accordo entra
                    // nella riga personalizzata (manuale «Create custom Chord Strips»).
                    if (app.ps.show_custom && app.ps.learn) || alt_down {
                        let label = format!("{}{}", strip_label(*pc, kind), if app.ps.seven && kind != 0 { "7" } else { "" });
                        add_custom(&mut app.ps, label, notes);
                    }
                    pressed_any = true;
                }
            }
        }
        top += row_kinds(shown_rows).len() as f32 * row_h;
    }
    if app.ps.show_custom {
        let next = app.ps.custom.len();
        for ci in 0..12 {
            let r = Rect::from_min_size(pos2(x(64.0 + ci as f32 * 86.7), top), vec2(83.0 * sx - 4.0, row_h - 4.0));
            let resp = ui.interact(r, egui::Id::unique(("ps_custom", ci)), Sense::click_and_drag());
            let item = app.ps.custom.get(ci).cloned();
            match &item {
                Some((name, _)) => {
                    let on = resp.is_pointer_button_down_on();
                    p.rect_filled(r, CornerRadius::same(5), Color32::from_gray(if on { 0xb0 } else { 0xd8 }));
                    p.text(r.center(), Align2::CENTER_CENTER, name, FontId::proportional(12.0), Color32::from_gray(0x60));
                }
                None => {
                    p.rect_filled(r, CornerRadius::same(5), Color32::from_rgb(0x2a, 0x2a, 0x2a));
                }
            }
            // Posizione del prossimo accordo appreso: bordo rosso (PNG).
            if app.ps.learn && ci == next {
                p.rect_stroke(r, CornerRadius::same(5), Stroke::new(1.5, Color32::from_rgb(0xe8, 0x45, 0x45)), egui::StrokeKind::Inside);
            }
            if let Some((_, notes)) = &item {
                if resp.drag_started() || (resp.clicked() && app.ps.held.is_empty()) {
                    release(app);
                    let v = app.ps.velocity;
                    notes_on(app, notes, v);
                    app.ps.last_custom = Some(ci);
                    pressed_any = true;
                }
            }
            resp.context_menu(|ui| {
                crate::theme::mac_menu_visuals(ui.visuals_mut());
                let mut m = Mb::ui(ui);
                custom_mb(app, &mut m, item.is_some().then_some(ci));
            });
        }
        top += row_h;
    }
    if n_rows > 0 {
        top += 5.0;
    }
    // ---- Tastiera.
    if app.ps.show_keys {
        let kr = Rect::from_min_max(pos2(x(64.0), top), pos2(full.right() + 4.0, full.bottom()));
        let hi = (app.ps.low as u16 + 50).min(127) as u8;
        let whites: Vec<u8> = (app.ps.low..=hi).filter(|n| !is_black(*n)).collect();
        let ww = kr.width() / whites.len().max(1) as f32;
        let mut rects: Vec<(u8, Rect)> = Vec::new();
        for (i, &n) in whites.iter().enumerate() {
            let r = Rect::from_min_size(pos2(kr.left() + i as f32 * ww, kr.top()), vec2(ww - 1.5, kr.height()));
            let lit = app.ps.held.contains(&n);
            p.rect_filled(r, CornerRadius { nw: 0, ne: 0, sw: 5, se: 5 }, if lit { Color32::from_rgb(0x6a, 0xa8, 0xff) } else { Color32::from_gray(0xe2) });
            if n % 12 == 0 {
                p.text(r.left_bottom() + vec2(14.0, -12.0), Align2::LEFT_BOTTOM, format!("C{}", n as i32 / 12 - 2), FontId::proportional(12.0), Color32::from_gray(0x70));
            }
            rects.push((n, r));
        }
        let bh = kr.height() * 0.64;
        let mut blacks: Vec<(u8, Rect)> = Vec::new();
        for (n, r) in &rects {
            let b = n + 1;
            if b <= hi && is_black(b) {
                let br = Rect::from_min_size(pos2(r.right() - ww * 0.3, kr.top()), vec2(ww * 0.6, bh));
                let lit = app.ps.held.contains(&b);
                p.rect_filled(br, CornerRadius { nw: 0, ne: 0, sw: 3, se: 3 }, if lit { Color32::from_rgb(0x3a, 0x78, 0xd8) } else { Color32::from_gray(0x22) });
                blacks.push((b, br));
            }
        }
        // Lettere della tastiera musicale: A = Do della seconda ottava visibile.
        if app.ps.show_letters {
            let c0 = app.ps.low as i32 + 12 - (app.ps.low as i32 % 12);
            for (n, r) in rects.iter().chain(blacks.iter()) {
                if let Some(lt) = letter(*n as i32 - c0) {
                    let y = if is_black(*n) { r.bottom() - 10.0 } else { r.bottom() - 70.0 };
                    p.text(pos2(r.center().x, y), Align2::CENTER_CENTER, lt, FontId::proportional(12.0), Color32::from_gray(if is_black(*n) { 0xd0 } else { 0x80 }));
                }
            }
        }
        let resp = ui.interact(kr, egui::Id::unique("ps_keys"), Sense::click_and_drag());
        if resp.is_pointer_button_down_on() {
            if let Some(q) = ui.ctx().pointer_latest_pos() {
                let hit = blacks.iter().find(|(_, r)| r.contains(q)).or_else(|| rects.iter().find(|(_, r)| r.contains(q))).map(|(n, r)| (*n, ((q.y - r.top()) / r.height()).clamp(0.0, 1.0)));
                if let Some((n, fy)) = hit {
                    let vel = if app.ps.y_axis == 4 { (20.0 + fy * 107.0) as u8 } else { app.ps.velocity };
                    if !app.ps.held.contains(&n) {
                        release(app);
                        notes_on(app, &[n], vel);
                        app.ps.last_y = Some(q.y);
                    } else if let Some(y0) = app.ps.last_y {
                        // Asse Y: trascinamento verticale sul tasto.
                        let v = ((y0 - q.y) / 80.0 * 127.0).clamp(0.0, 127.0) as u8;
                        match app.ps.y_axis {
                            1 => send(app, MidiMsg::Cc { cc: 1, value: v }),
                            2 => send(app, MidiMsg::Aftertouch(v)),
                            3 => send(app, MidiMsg::PolyAftertouch { pitch: n, value: v }),
                            _ => {}
                        }
                    }
                }
            }
            pressed_any = true;
        }
    }
    if !pressed_any && !app.ps.held.is_empty() && !ui.input(|i| i.pointer.primary_down()) {
        release(app);
    }
    // Tab = Sustain, Z/X = ottave (con la finestra in primo piano e senza campi di testo attivi).
    if ui.ctx().memory(|m| m.focused().is_none()) && !app.musical_typing {
        let (tab, z, xk) = ui.input(|i| (i.key_pressed(egui::Key::Tab), i.key_pressed(egui::Key::Z) && i.modifiers.is_none(), i.key_pressed(egui::Key::X) && i.modifiers.is_none()));
        if tab && ui.ui_contains_pointer() {
            toggle_sustain(app);
        }
        if z && ui.ui_contains_pointer() {
            app.ps.low = app.ps.low.saturating_sub(12);
        }
        if xk && ui.ui_contains_pointer() {
            app.ps.low = (app.ps.low + 12).min(77);
        }
    }
}

/// Menu del clic destro su una Chord Strip personalizzata (o su una vuota): Apprendi accordi,
/// Elimina accordo personalizzato, Elimina tutti gli accordi personalizzati (manuale).
pub fn custom_mb(app: &mut SonoraApp, m: &mut Mb, slot: Option<usize>) {
    if m.check(true, app.ps.learn, tx("Apprendi accordi", "Learn Chords"), "") {
        app.ps.learn = !app.ps.learn;
    }
    if let Some(i) = slot {
        if m.item(true, tx("Elimina accordo personalizzato", "Delete Custom Chord"), "") {
            delete_custom(&mut app.ps, i);
        }
    }
    if m.item(!app.ps.custom.is_empty(), tx("Elimina tutti gli accordi personalizzati", "Delete All Custom Chords"), "") {
        app.ps.custom.clear();
        app.ps.last_custom = None;
    }
}

/// Pad percussioni (AX `superficie_sonora_Pad_percussioni_IT.json`, finestra 1400×600): pagine 1–4
/// (4×64×24 al centro in alto), Altro a destra; a sinistra Frequenza (40×524), Velocity e Gate
/// (56×259); 16 pad 310×124 a passo 318×132 da (122,66), Do1 in basso a sinistra.
fn pads_body(app: &mut SonoraApp, ui: &mut Ui, full: Rect, now: f64) {
    let p = ui.painter().clone();
    let (l, t) = (full.left() - 4.0, full.top() - 3.0);
    let w = full.width() + 8.0;
    let sx = w / 1400.0;
    let x = |v: f32| l + v * sx;
    // Pagine.
    for k in 0..4u8 {
        let r = Rect::from_min_size(pos2(l + w / 2.0 - 131.0 + k as f32 * 65.5, t + 1.0), vec2(64.0, 24.0));
        seg(&p, r, &(k + 1).to_string(), app.ps.page == k);
        if ui.interact(r, egui::Id::unique(("ps_page", k)), Sense::click()).on_hover_text(tx("Cambia pagina di pad", "Change pad page")).clicked() {
            app.ps.page = k;
        }
    }
    let more = Rect::from_min_size(pos2(l + w - 73.0, t), vec2(64.0, 26.0));
    seg(&p, more, "···  ⌄", false);
    let mr = ui.interact(more, egui::Id::unique("ps_more"), Sense::click()).on_hover_text(tx("Apri le impostazioni per la tastiera, gli accordi, i pad di percussioni e la tastiera musicale", "Open settings for the keyboard, chords, drum pads and musical typing"));
    egui::Popup::menu(&mr).show(|ui| {
        crate::theme::mac_menu_visuals(ui.visuals_mut());
        let mut m = Mb::ui(ui);
        more_mb(app, &mut m);
    });
    let body_top = t + 35.0;
    let body_h = (full.bottom() - body_top).max(200.0);
    // Cursori laterali sotto le etichette (PNG: etichette a +10, cursori da +22).
    let side_top = body_top + 16.0;
    let side_h = body_h - 16.0;
    // Frequenza: dall'alto 1/32 … 1/4; attiva la ripetizione finché è premuta.
    let fr = Rect::from_min_size(pos2(x(14.0), side_top), vec2(40.0, side_h));
    p.text(fr.center_top() + vec2(-2.0, -3.0), Align2::CENTER_BOTTOM, tx("Frequenza", "Rate"), FontId::proportional(10.0), Color32::from_gray(0xc0));
    p.rect_filled(fr, CornerRadius::same(8), Color32::from_rgb(0x0e, 0x0e, 0x0e));
    for (k, (lab, _)) in RATES.iter().enumerate() {
        let y = fr.top() + (k as f32 + 0.5) * fr.height() / 6.0;
        let lit = app.ps.rate == k as u8 + 1;
        p.text(pos2(fr.center().x, y), Align2::CENTER_CENTER, *lab, FontId::proportional(10.0), Color32::from_gray(if lit { 0xff } else { 0x80 }));
        if k > 0 {
            let yl = fr.top() + k as f32 * fr.height() / 6.0;
            p.hline(fr.left() + 8.0..=fr.right() - 8.0, yl, Stroke::new(1.0, Color32::from_gray(0x40)));
        }
    }
    let frr = ui.interact(fr, egui::Id::unique("ps_rate"), Sense::click_and_drag()).on_hover_text(tx("Ripetizione delle note mentre suoni", "Note repeat while playing"));
    if frr.is_pointer_button_down_on() {
        if let Some(q) = ui.ctx().pointer_latest_pos() {
            app.ps.rate = (((q.y - fr.top()) / fr.height() * 6.0).floor().clamp(0.0, 5.0)) as u8 + 1;
        }
    } else if app.ps.rate > 0 && !ui.input(|i| i.pointer.primary_down()) {
        app.ps.rate = 0;
    }
    // Velocity e Gate.
    let half = (side_h - 22.0) / 2.0;
    for (k, lab) in [tx("Velocity", "Velocity"), "Gate"].iter().enumerate() {
        let r = Rect::from_min_size(pos2(x(60.0) + 4.0, side_top + k as f32 * (half + 22.0)), vec2(52.0, half));
        p.text(r.center_top() + vec2(0.0, -3.0), Align2::CENTER_BOTTOM, *lab, FontId::proportional(10.0), Color32::from_gray(0xc0));
        p.rect_filled(r, CornerRadius::same(8), Color32::from_rgb(0x0e, 0x0e, 0x0e));
        let f = if k == 0 { app.ps.velocity as f32 / 127.0 } else { app.ps.gate };
        let yy = r.bottom() - 8.0 - f * (r.height() - 16.0);
        let col = if k == 0 { Color32::from_rgb(0x2a, 0x8c, 0xff) } else { Color32::from_rgb(0xf0, 0x8c, 0x2c) };
        p.line_segment([pos2(r.left() + 12.0, yy), pos2(r.right() - 12.0, yy)], Stroke::new(3.0, col));
        let txt = if k == 0 { app.ps.velocity.to_string() } else { format!("{}%", (app.ps.gate * 100.0).round()) };
        p.text(pos2(r.center().x, yy + 12.0), Align2::CENTER_CENTER, txt, FontId::proportional(10.0), Color32::from_gray(0xc0));
        let resp = ui.interact(r, egui::Id::unique(("ps_pad_side", k)), Sense::click_and_drag());
        if let Some(q) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
            let v = ((r.bottom() - 8.0 - q.y) / (r.height() - 16.0)).clamp(0.0, 1.0);
            if k == 0 {
                app.ps.velocity = (v * 127.0).round().max(1.0) as u8;
            } else {
                app.ps.gate = v.max(0.05);
            }
        }
    }
    // Pad: 4×4, Do1 in basso a sinistra.
    let gl = x(122.0);
    let pw = (full.right() + 4.0 - gl - 10.0) / 4.0;
    let ph = body_h / 4.0;
    let mut pressed = false;
    for k in 0..16usize {
        let (col, row) = (k % 4, 3 - k / 4);
        let r = Rect::from_min_size(pos2(gl + col as f32 * pw, body_top + row as f32 * ph), vec2(pw - 8.0, ph - 8.0));
        let n = pad_note(app.ps.page, k);
        let resp = ui.interact(r, egui::Id::unique(("ps_pad", k)), Sense::click_and_drag());
        let on = resp.is_pointer_button_down_on() || app.ps.held.contains(&n);
        p.rect_filled(r, CornerRadius::same(8), Color32::from_gray(if on { 0x4a } else { 0x2e }));
        let dim = Color32::from_gray(0xa0);
        let pc = n % 12;
        p.text(r.left_top() + vec2(8.0, 6.0), Align2::LEFT_TOP, format!("{}{}", note_label(pc), n as i32 / 12 - 2), FontId::proportional(10.5), dim);
        if app.ps.show_letters {
            p.text(r.right_top() + vec2(-8.0, 6.0), Align2::RIGHT_TOP, PAD_LETTERS[k], FontId::proportional(10.5), dim);
        }
        paint_pad_icon(&p, r.center() + vec2(0.0, -10.0), pad_family(n));
        p.text(pos2(r.center().x, r.bottom() - 24.0), Align2::CENTER_CENTER, pad_name(n), FontId::proportional(14.0), Color32::from_gray(0xd8));
        // Modi Velocity / Ripeti: la scala lungo il bordo destro o in basso.
        if app.ps.pad_mode == 2 {
            for (j, (lab, _)) in RATES.iter().rev().enumerate() {
                let xx = r.left() + (j as f32 + 0.5) * r.width() / 6.0;
                p.text(pos2(xx, r.bottom() - 7.0), Align2::CENTER_CENTER, *lab, FontId::proportional(8.5), Color32::from_gray(0x70));
            }
        }
        if resp.is_pointer_button_down_on() {
            pressed = true;
            if let Some(q) = ui.ctx().pointer_latest_pos() {
                let fx = (q.x - r.left()) / r.width();
                let fy = (q.y - r.top()) / r.height();
                let vel = if app.ps.pad_mode == 1 { pad_velocity_at(fy) } else { app.ps.velocity };
                let rate = if app.ps.pad_mode == 2 { pad_rate_at(fx) } else { app.ps.rate };
                let cur = app.ps.repeat.map(|x| x.0);
                if !app.ps.held.contains(&n) {
                    pad_hit(app, n, vel, rate, now);
                } else if rate > 0 && cur != Some(n) || app.ps.repeat.is_some_and(|x| rate == 0 && x.0 == n) {
                    // Frequenza cambiata trascinando nel pad o sulla Frequenza.
                    pad_hit(app, n, vel, rate, now);
                }
            }
        }
    }
    // Tastiera musicale dei pad (Riproduci percussioni) con il puntatore sulla finestra.
    if ui.ctx().memory(|m| m.focused().is_none()) && ui.ui_contains_pointer() {
        let keys = [egui::Key::Z, egui::Key::X, egui::Key::C, egui::Key::V, egui::Key::A, egui::Key::S, egui::Key::D, egui::Key::F, egui::Key::Q, egui::Key::W, egui::Key::E, egui::Key::R, egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4];
        for (k, key) in keys.iter().enumerate() {
            let (down, up) = ui.input(|i| (i.key_pressed(*key) && i.modifiers.is_none(), i.key_released(*key)));
            let n = pad_note(app.ps.page, k);
            if down {
                let (v, r) = (app.ps.velocity, app.ps.rate);
                pad_hit(app, n, v, r, now);
            }
            if up {
                release(app);
                app.ps.repeat = None;
            }
        }
        if ui.input(|i| i.keys_down.iter().any(|k| keys.contains(k))) {
            pressed = true;
        }
    }
    if !pressed && (!app.ps.held.is_empty() || app.ps.repeat.is_some()) && !ui.input(|i| i.pointer.primary_down()) {
        release(app);
        app.ps.repeat = None;
    }
}

/// Icona del pezzo, disegnata (cassa, rullante, piatto, tom, mano) con il colore della famiglia.
fn paint_pad_icon(p: &egui::Painter, c: egui::Pos2, fam: u8) {
    let col = match fam {
        0 => Color32::from_rgb(0xe0, 0x6a, 0xd8),
        1 => Color32::from_rgb(0xf2, 0xa8, 0x4a),
        2 => Color32::from_rgb(0x52, 0xdc, 0xf0),
        4 => Color32::from_rgb(0xf2, 0xa8, 0x4a),
        _ => Color32::from_rgb(0x5a, 0xd8, 0x6a),
    };
    let s = Stroke::new(1.6, col);
    match fam {
        0 => {
            p.circle_stroke(c, 12.0, s);
            p.circle_stroke(c, 7.0, s);
            p.line_segment([c + vec2(-8.0, 16.0), c + vec2(-4.0, 10.0)], s);
            p.line_segment([c + vec2(8.0, 16.0), c + vec2(4.0, 10.0)], s);
        }
        2 => {
            p.add(egui::Shape::ellipse_filled(c, vec2(16.0, 5.0), col));
            p.vline(c.x, c.y - 9.0..=c.y - 3.0, s);
        }
        4 => {
            let r = Rect::from_center_size(c, vec2(16.0, 20.0));
            p.rect_filled(r, CornerRadius::same(7), col);
        }
        _ => {
            let r = Rect::from_center_size(c, vec2(if fam == 1 { 30.0 } else { 22.0 }, if fam == 1 { 18.0 } else { 26.0 }));
            p.rect_filled(r, CornerRadius::same(5), col);
            for k in 1..4 {
                let xx = r.left() + r.width() * k as f32 / 4.0;
                p.vline(xx, r.top() + 3.0..=r.bottom() - 3.0, Stroke::new(1.0, Color32::from_black_alpha(90)));
            }
        }
    }
}

fn toggle_sustain(app: &mut SonoraApp) {
    app.ps.sustain = !app.ps.sustain;
    let v = if app.ps.sustain { 127 } else { 0 };
    send(app, MidiMsg::Cc { cc: 64, value: v });
}

/// Menu Altro (locale_IT_superficie_sonora_Altro.json).
pub fn more_mb(app: &mut SonoraApp, m: &mut Mb) {
    m.item(false, tx("Superficie", "Surface"), "");
    for (k, l) in [(0u8, tx("Traccia attuale (automatica)", "Current Track (Auto)")), (1, tx("Tasti e accordi", "Keys & Chords")), (2, tx("Pad percussioni", "Drum Pads"))] {
        if m.check(true, app.ps.surface == k, l, "") {
            app.ps.surface = k;
        }
    }
    m.sep();
    if m.item(true, tx("Apri un’altra finestra di superficie sonora", "Open Another Play Surface Window"), "") {
        app.status = tx("Sonora mostra una sola Superficie sonora per progetto", "Sonora shows one Play Surface per project").into();
    }
    m.sep();
    m.item(false, tx("Tastiera musicale", "Musical Typing"), "");
    let drums = drum_surface(app);
    for (k, l) in [(0u8, tx("Riproduci note", "Play Notes")), (1, tx("Riproduci accordi", "Play Chords")), (2, tx("Riproduci percussioni", "Play Drums"))] {
        // Dump 13: con i tasti «Riproduci percussioni» è spenta (spuntata), con i pad sono spente
        // «Riproduci note» (spuntata) e «Riproduci accordi».
        let en = if drums { k == 2 } else { k != 2 };
        if m.check(en, app.ps.typing == k || k == 2, l, "") {
            app.ps.typing = k;
        }
    }
    if m.check(true, app.ps.show_letters, tx("Mostra lettere tasti", "Show Key Letters"), "") {
        app.ps.show_letters = !app.ps.show_letters;
    }
    if m.item(true, tx("Invia tasto successivo a Sonora", "Send Next Key to Sonora"), "Esc") {
        app.musical_typing = false;
    }
    if drums {
        // Pad percussioni (dump Pad_Altro): modo del clic nel pad.
        m.sep();
        for (k, l) in [(0u8, tx("Pad percussioni", "Drum Pads")), (1, tx("Velocity", "Velocity")), (2, tx("Ripeti", "Repeat"))] {
            if m.check(true, app.ps.pad_mode == k, l, "") {
                app.ps.pad_mode = k;
            }
        }
        return;
    }
    m.sep();
    m.item(false, tx("Vista", "View"), "");
    if m.check(true, app.ps.show_keys, tx("Mostra tastiera", "Show Keyboard"), "") {
        app.ps.show_keys = !app.ps.show_keys;
    }
    if m.check(true, app.ps.show_chords, tx("Mostra accordi", "Show Chords"), "") {
        app.ps.show_chords = !app.ps.show_chords;
    }
    if m.check(true, app.ps.show_custom, tx("Mostra riga accordi personalizzati", "Show Custom Chord Row"), "") {
        app.ps.show_custom = !app.ps.show_custom;
    }
    m.sep();
    m.item(false, tx("Tastiera", "Keyboard"), "");
    let ylabels = [tx("Non attivo", "Off"), tx("Modulazione", "Modulation"), tx("Pressione canale", "Channel Pressure"), tx("Aftertouch polifonico", "Polyphonic Aftertouch"), tx("Velocity", "Velocity")];
    m.sub(true, &format!("{}{}", tx("Asse Y: ", "Y-Axis: "), ylabels[app.ps.y_axis as usize % 5]), |m| {
        for (k, l) in ylabels.iter().enumerate() {
            if k == 4 {
                m.sep();
            }
            if m.check(true, app.ps.y_axis == k as u8, l, "") {
                app.ps.y_axis = k as u8;
            }
        }
    });
    let sizes = [tx("Automatico", "Automatic"), "XS", "S", "M", "L", "XL", "XXL"];
    m.sub(true, &format!("{}{}", tx("Dimensioni: ", "Size: "), sizes[app.ps.size as usize % 7]), |m| {
        for (k, l) in sizes.iter().enumerate() {
            if m.check(true, app.ps.size == k as u8, l, "") {
                app.ps.size = k as u8;
            }
        }
    });
    m.sep();
    m.item(false, tx("Accordi", "Chords"), "");
    m.sub(true, &format!("{}{}", tx("Righe: ", "Rows: "), app.ps.rows), |m| {
        for r in [2u8, 3, 4, 6] {
            if m.check(true, app.ps.rows == r, &r.to_string(), "") {
                app.ps.rows = r;
            }
        }
    });
    let layouts = [tx("Circolo delle quinte", "Circle of Fifths"), tx("Cromatica", "Chromatic")];
    m.sub(true, &format!("{}{}", tx("Layout: ", "Layout: "), layouts[app.ps.layout as usize % 2]), |m| {
        for (k, l) in layouts.iter().enumerate() {
            if m.check(true, app.ps.layout == k as u8, l, "") {
                app.ps.layout = k as u8;
            }
        }
    });
    let roots = [tx("Automatico", "Automatic"), tx("Do", "C"), tx("Re♭", "D♭"), tx("Re", "D"), tx("Mi♭", "E♭"), tx("Mi", "E"), tx("Fa", "F"), tx("Fa♯", "F♯"), tx("Sol", "G"), tx("La♭", "A♭"), tx("La", "A"), tx("Si♭", "B♭"), tx("Si", "B")];
    m.sub(true, &format!("Root: {}", roots[app.ps.root as usize % 13]), |m| {
        for (k, l) in roots.iter().enumerate() {
            if m.check(true, app.ps.root == k as u8, l, "") {
                app.ps.root = k as u8;
            }
        }
    });
    let basses = [tx("Non attivo", "Off"), "−12", "−24"];
    m.sub(true, &format!("Bass: {}", basses[app.ps.bass as usize % 3]), |m| {
        for (k, l) in basses.iter().enumerate() {
            if m.check(true, app.ps.bass == k as u8, l, "") {
                app.ps.bass = k as u8;
            }
        }
    });
    m.sep();
    // Riga accordi personalizzata: voci attive con la riga visibile (nel dump è nascosta e le voci
    // sono spente, «Apprendi accordi» spuntata).
    let cr = app.ps.show_custom;
    m.item(false, tx("Riga accordi personalizzata", "Custom Chord Row"), "");
    if m.item(cr && !app.project.chords.is_empty(), tx("Definisci accordi dalla traccia accordi", "Define Chords from Chord Track"), "") {
        define_from_chord_track(app);
    }
    if m.item(cr, tx("Definisci accordi da tonalità", "Define Chords from Key"), "") {
        define_from_key(app);
    }
    if m.item(cr && !app.ps.custom.is_empty(), tx("Elimina tutti gli accordi personalizzati", "Delete All Custom Chords"), "") {
        app.ps.custom.clear();
        app.ps.last_custom = None;
    }
    if m.item(cr && app.ps.last_custom.is_some(), tx("Elimina l’ultimo accordo personalizzato premuto", "Delete Last Pressed Custom Chord"), "") {
        if let Some(i) = app.ps.last_custom {
            delete_custom(&mut app.ps, i);
        }
    }
    m.sep();
    if m.check(cr, app.ps.learn, tx("Apprendi accordi", "Learn Chords"), "") {
        app.ps.learn = !app.ps.learn;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menumodel::parity::{diff_local, none};

    /// Progetto delle prove a schermo della sessione 26 (`SONORA_FIXTURE_PS26=percorso`): traccia di
    /// batteria (selezionata) e traccia di strumento.
    #[test]
    fn fixture_ps26() {
        let Ok(path) = std::env::var("SONORA_FIXTURE_PS26") else { return };
        let mut app = crate::menumodel::parity::base_app();
        app.project.tracks.clear();
        let d = app.project.add_track(engine::InstrumentKind::Drums);
        app.project.add_track(engine::InstrumentKind::Synth);
        app.selected_track = Some(d);
        std::fs::write(path, app.project.to_json()).unwrap();
    }

    #[test]
    fn accordi_delle_chord_strips() {
        let mut st = PsState::default();
        assert_eq!(chord_notes(&st, 0, false), vec![48, 52, 55]);
        assert_eq!(chord_notes(&st, 1, true), vec![49, 52, 56]);
        st.seven = true;
        assert_eq!(chord_notes(&st, 7, false), vec![55, 59, 62, 65]);
        assert_eq!(chord_name(&st, 7, false), "G7");
        st.seven = false;
        st.five = true;
        assert_eq!(chord_notes(&st, 0, true), vec![48, 55, 60]);
        st.five = false;
        st.bass = 1;
        assert_eq!(chord_notes(&st, 9, true)[0], 45);
        assert_eq!(columns(1)[1], 1);
        assert_eq!(columns(0)[1], 7);
        assert_eq!(PsState::default().velocity, 90);
    }

    /// Registra sulla traccia Accordo: l'accordo va alla misura della testina.
    #[test]
    fn registra_sulla_traccia_accordo() {
        let mut app = crate::menumodel::parity::base_app();
        record_chord(&mut app, "Am");
        assert!(app.project.chords.iter().any(|c| c.tick == 0));
        // L'arpeggiatore entra e esce dagli effetti MIDI della traccia.
        app.new_track_below(engine::InstrumentKind::Synth);
        toggle_arp(&mut app);
        let t = app.selected_track.unwrap();
        assert!(matches!(app.project.track(t).unwrap().midi_fx.first(), Some(engine::MidiFx::Arpeggiator(_))));
        toggle_arp(&mut app);
        assert!(app.project.track(t).unwrap().midi_fx.is_empty());
    }

    /// Menu Altro come il dump della 13 (traccia di strumento, superficie automatica).
    #[test]
    fn menu_altro_come_logic() {
        let mut app = crate::menumodel::parity::base_app();
        let mut m = Mb::rec();
        more_mb(&mut app, &mut m);
        let mut ex = none();
        // Titoli di sezione (voci disattivate senza azione in Sonora; in Logic sono intestazioni attive).
        for s in [" > Superficie", " > Tastiera musicale", " > Vista", " > Tastiera", " > Accordi", " > Riga accordi personalizzata"] {
            ex.en.push(s);
        }
        // «Invia tasto successivo a Logic Pro» ha il tasto Esc (mods 8, senza tasto nel dump).
        ex.sc.push(" > Invia tasto successivo a Sonora");
        let d = diff_local("superficie_sonora_Altro", &m.rec, &ex);
        for l in &d {
            eprintln!("{l}");
        }
        assert!(d.is_empty());
    }

    /// Riga accordi personalizzata (manuale 13 «Create custom Chord Strips») e righe/tipi della 13.
    #[test]
    fn riga_accordi_personalizzata() {
        let mut app = crate::menumodel::parity::base_app();
        // Con 3 righe: power, minori, maggiori e i pulsanti 7/Sus/Dim/Alt (PNG 1400×600).
        assert_eq!(row_kinds(3), vec![0, 1, 2]);
        assert_eq!(kind_buttons(3), ["7", "Sus", "Dim", "Alt"]);
        assert_eq!(kind_buttons(2), ["5", "7", "Sus", "Dim"]);
        assert_eq!(strip_label(1, 1), "Do♯m");
        assert_eq!(strip_label(3, 0), "Mi♭5");
        assert!(add_custom(&mut app.ps, "Am".into(), spec_notes("Am")));
        assert_eq!(spec_notes("Am"), vec![57, 60, 64]);
        for _ in 0..20 {
            add_custom(&mut app.ps, "C".into(), vec![48]);
        }
        assert_eq!(app.ps.custom.len(), 12, "al massimo 12");
        app.ps.show_custom = true;
        app.ps.last_custom = Some(0);
        let mut m = Mb::pick(&["Elimina l’ultimo accordo personalizzato premuto"]);
        more_mb(&mut app, &mut m);
        assert!(m.hit && app.ps.custom.len() == 11 && app.ps.custom[0].0 == "C");
        let mut m = Mb::pick(&["Definisci accordi da tonalità"]);
        more_mb(&mut app, &mut m);
        assert_eq!(app.ps.custom.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["F", "C", "G", "Dm", "Am", "Em", "Bdim"]);
        record_chord(&mut app, "Am");
        app.project.add_chord(app.project.ticks_per_bar(), "F");
        let mut m = Mb::pick(&["Definisci accordi dalla traccia accordi"]);
        more_mb(&mut app, &mut m);
        assert_eq!(app.ps.custom.len(), 2);
        let mut m = Mb::pick(&["Elimina tutti gli accordi personalizzati"]);
        custom_mb(&mut app, &mut m, Some(0));
        assert!(app.ps.custom.is_empty());
    }

    /// Pad percussioni (AX/PNG 1400×600): Do1 in basso a sinistra, lettere Z…4, velocity e
    /// frequenza dalla posizione del clic, ripetizione con Gate; menu Altro dei pad come il dump.
    #[test]
    fn pad_percussioni() {
        let mut app = crate::menumodel::parity::base_app();
        assert_eq!(pad_note(0, 0), 36);
        assert_eq!(pad_note(0, 15), 51);
        assert_eq!(PAD_LETTERS[12], "1");
        assert_eq!(pad_name(36), "Kick 1");
        assert_eq!(pad_name(46), "Open HiHat");
        assert_eq!(pad_velocity_at(0.0), 127);
        assert_eq!(pad_velocity_at(1.0), 1);
        assert_eq!(pad_rate_at(0.0), 6);
        assert_eq!(pad_rate_at(0.99), 1);
        app.new_track_below(engine::InstrumentKind::Drums);
        assert!(drum_surface(&app), "superficie automatica su una traccia di batteria");
        // Ripetizione a 1/4 (120 bpm = 0,5 s) con Gate 50 %.
        pad_hit(&mut app, 36, 100, 6, 0.0);
        let iv = app.ps.repeat.unwrap().2;
        assert!((iv - 60.0 / app.project.bpm_at(0)).abs() < 1e-9);
        pad_tick(&mut app, iv + 0.001);
        assert!((app.ps.repeat.unwrap().1 - 2.0 * iv).abs() < 1e-9);
        // Dump della 13: superficie scelta a mano (Pad percussioni).
        app.ps.surface = 2;
        let mut m = Mb::rec();
        more_mb(&mut app, &mut m);
        let mut ex = none();
        for s in [" > Superficie", " > Tastiera musicale"] {
            ex.en.push(s);
        }
        ex.sc.push(" > Invia tasto successivo a Sonora");
        let d = diff_local("superficie_sonora_Pad_Altro", &m.rec, &ex);
        for l in &d {
            eprintln!("{l}");
        }
        assert!(d.is_empty());
        let mut m = Mb::pick(&["Ripeti"]);
        more_mb(&mut app, &mut m);
        assert_eq!(app.ps.pad_mode, 2);
    }
}
