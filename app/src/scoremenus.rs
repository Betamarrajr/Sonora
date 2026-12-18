//! Menu locali della Partitura come in Logic Pro 12.3 (ax/menu/locale_IT_partitura_*.json):
//! Layout · Modifica · Funzioni · Vista, con lo stesso costruttore della barra dei menu (`Mb`),
//! così che il test di parità confronti voce per voce titolo, stato, spunta e scorciatoia.

use crate::app::SonoraApp;
use crate::editorparity::sc;
use crate::keys::Action as A;
use crate::menumodel::Mb;
use eframe::egui::Key;
use engine::sattr as SA;
use engine::{Note, ScoreViewMode, tx};

fn notes(app: &SonoraApp) -> Vec<Note> {
    app.selected_region_ref().map(|r| r.notes.clone()).unwrap_or_default()
}

fn select_where(app: &mut SonoraApp, f: impl Fn(usize, &Note) -> bool) {
    let ns = notes(app);
    app.selected_notes = ns.iter().enumerate().filter(|(i, n)| f(*i, n)).map(|(i, _)| i).collect();
}

/// Imposta un campo degli attributi sulle note selezionate.
fn set_attr(app: &mut SonoraApp, f: (u32, u32), v: u32) {
    crate::pianomenus::edit_sel(app, |n| n.sattr = SA::set(n.sattr, f, v));
}

/// Layout (locale_IT_partitura_Layout.json).
pub fn layout_mb(app: &mut SonoraApp, m: &mut Mb) {
    let k = |key| sc(key, false, true, false, true);
    if m.item(true, tx("Mostra stili pentagramma", "Show Staff Styles"), &k(Key::S)) {
        app.show_staff_styles = true;
    }
    if m.item(true, tx("Mostra set partitura", "Show Score Sets"), &k(Key::I)) {
        app.show_score_sets = true;
    }
    if m.item(true, tx("Stili di testo…", "Text Styles…"), "") {
        app.score_cfg_tab = 0;
        app.show_score_settings = true;
    }
    m.sep();
    for (tab, l, key) in [
        (0u8, tx("Formato globale…", "Global Format…"), Key::F),
        (1, tx("Numeri e nomi…", "Numbers & Names…"), Key::N),
        (2, tx("Intavolatura…", "Tablature…"), Key::G),
        (3, tx("Accordi e griglie…", "Chords & Grids…"), Key::C),
        (4, tx("Chiavi, metri e armature…", "Clefs & Signatures…"), Key::L),
        (5, tx("Parametri layout estesi…", "Extended Layout Parameters…"), Key::X),
        (6, tx("Significato MIDI…", "MIDI Meaning…"), Key::M),
        (7, tx("Colori…", "Colors…"), Key::O),
    ] {
        if m.item(true, l, &k(key)) {
            app.score_cfg_tab = tab;
            app.show_score_settings = true;
        }
    }
    m.sep();
    if m.item(true, tx("Libreria griglie di accordi…", "Chord Grid Library…"), "") {
        app.show_chord_grid_lib = true;
    }
    if m.item(true, tx("Impostazioni partitura…", "Score Settings…"), "") {
        app.score_cfg_tab = 0;
        app.show_score_settings = true;
    }
    m.sep();
    if m.item(true, tx("Crea set partitura dalla selezione", "Create Score Set from Selection"), "") {
        let ids: Vec<u64> = app.selected_tracks();
        let n = app.project.score_sets.len() + 1;
        let id = app.project.alloc_id();
        app.project.score_sets.push(engine::model::ScoreSet { id, name: engine::tf!("Set partitura {}", "Score Set {}", n), track_ids: ids });
        app.score_set_sel = Some(app.project.score_sets.len() - 1);
    }
    m.sep();
    // Attiva solo dopo aver cambiato il layout delle righe (vista pagine/a più righe).
    let custom = app.project.score_settings.max_bars_line != 0;
    if m.item(custom, tx("Reimposta layout righe", "Reset Line Layout"), "") {
        app.project.score_settings.max_bars_line = 0;
    }
}

/// Modifica (locale_IT_partitura_Modifica.json).
pub fn edit_mb(app: &mut SonoraApp, m: &mut Mb) {
    let has = !app.selected_notes.is_empty();
    crate::menubar::undo_items(app, m, true);
    m.sep();
    m.run(app, true, tx("Taglia", "Cut"), A::Cut);
    m.run(app, true, tx("Copia", "Copy"), A::Copy);
    m.run(app, true, tx("Incolla", "Paste"), A::Paste);
    m.run(app, true, tx("Incolla e sostituisci", "Paste Replace"), A::PasteReplace);
    m.run(app, true, tx("Incolla più elementi", "Paste Multiple"), A::PasteMultiple);
    m.run(app, true, tx("Incolla in posizione originale", "Paste at Original Position"), A::PasteOriginal);
    if m.item(true, tx("Elimina", "Delete"), "") {
        crate::score::delete_selected_pub(app);
    }
    m.sub(true, tx("Ripeti", "Repeat"), |m| {
        if m.cmd(app, has, tx("Una volta", "Once"), A::Duplicate) {
            crate::pianomenus::repeat_notes(app, 1);
        }
        if m.item(has, tx("Multipli…", "Multiple…"), "") {
            app.arr.repeat = Some(crate::arrcmds::RepeatDialog { paste: false, copies: 1, adjust: 0, aliases: false });
        }
    });
    m.sub(true, tx("Lunghezza", "Length"), |m| {
        if m.item(has, tx("Raddoppia", "Double"), "") {
            crate::pianomenus::edit_sel(app, |n| n.length = (n.length * 2).max(1));
        }
        if m.item(has, tx("Dimezza", "Halve"), "") {
            crate::pianomenus::edit_sel(app, |n| n.length = (n.length / 2).max(1));
        }
        if m.item(has, tx("Modifica…", "Change…"), "") {
            app.arr.length = Some(1.0);
        }
    });
    m.sep();
    m.sub(true, tx("Seleziona", "Select"), |m| select_mb(app, m));
    m.sep();
    m.sub(true, tx("Taglia", "Trim"), |m| crate::pianomenus::trim_items_mb(app, m));
    if m.check(true, app.score_diatonic, tx("Inserimento diatonico", "Diatonic Insert"), "") {
        app.score_diatonic = !app.score_diatonic;
    }
    // Allinea (manuale: «Align Object Positions Vertically»).
    if m.item(true, tx("Allinea", "Align"), "") {
        crate::score::align_marks(app);
    }
}

/// Modifica ▸ Seleziona della Partitura (voci diverse dal Piano roll: «eventi»).
fn select_mb(app: &mut SonoraApp, m: &mut Mb) {
    let has = !app.selected_notes.is_empty();
    let ns = notes(app);
    let first = app.selected_notes.first().and_then(|&i| ns.get(i).copied());
    if m.cmd(app, true, tx("Tutto", "All"), A::SelectAll) {
        select_where(app, |_, _| true);
    }
    if m.cmd(app, true, tx("Tutti gli elementi successivi", "All Following"), A::SelectAllFollowing) {
        let s = first.map(|n| n.start).unwrap_or(0);
        select_where(app, |_, n| n.start >= s);
    }
    if m.cmd(app, true, tx("Tutti gli elementi successivi dello stesso tono", "All Following of Same Pitch"), A::SelectAllFollowingSameTrack) {
        let (s, p) = first.map(|n| (n.start, n.pitch)).unwrap_or((0, 0));
        select_where(app, |_, n| n.start >= s && (first.is_none() || n.pitch == p));
    }
    if m.cmd(app, true, tx("Tutto all’interno dei localizzatori", "All Inside Locators"), A::SelectInsideLocators) {
        let rs = app.selected_region_ref().map(|r| r.start).unwrap_or(0);
        let (l, r) = (app.project.loop_start, app.project.loop_end);
        select_where(app, |_, n| rs + n.start >= l && rs + n.start < r);
    }
    if m.item(true, tx("Tutte le regioni e gli eventi", "All Regions and Events"), "") {
        select_where(app, |_, _| true);
        app.score_mark_sel = (0..app.project.score_marks.len()).collect();
    }
    m.sep();
    if m.cmd(app, true, tx("Note mute", "Muted Notes"), A::SelectMuted) {
        select_where(app, |_, n| n.muted);
    }
    let all = ns.clone();
    let any_ov = ns.iter().enumerate().any(|(i, n)| all.iter().enumerate().any(|(j, o)| j != i && o.pitch == n.pitch && o.start < n.start + n.length && n.start < o.start + o.length));
    if m.cmd(app, any_ov, tx("Eventi sovrapposti", "Overlapped Events"), A::SelectOverlapped) {
        let all2 = ns.clone();
        select_where(app, |i, n| all2.iter().enumerate().any(|(j, o)| j != i && o.pitch == n.pitch && o.start < n.start + n.length && n.start < o.start + o.length));
    }
    if m.cmd(app, true, tx("Note dello stesso colore", "Same-Colored Notes"), A::SelectSameColored) {
        let v = first.map(|n| n.velocity / 16).unwrap_or(0);
        select_where(app, |_, n| n.velocity / 16 == v);
    }
    m.sep();
    let pitches: Vec<u8> = app.selected_notes.iter().filter_map(|&i| ns.get(i).map(|n| n.pitch)).collect();
    if m.cmd(app, has, tx("Eventi simili", "Similar Events"), A::SelectSimilar) {
        let names: Vec<u8> = pitches.iter().map(|p| p % 12).collect();
        select_where(app, |_, n| names.contains(&(n.pitch % 12)));
    }
    if m.cmd(app, has, tx("Eventi uguali", "Equal Events"), A::SelectEqual) {
        select_where(app, |_, n| pitches.contains(&n.pitch));
    }
    if m.cmd(app, has, tx("Stesso canale MIDI", "Same MIDI Channel"), A::SelectSameChannel) {
        let chs: Vec<u8> = app.selected_notes.iter().filter_map(|&i| ns.get(i).map(|n| n.channel)).collect();
        select_where(app, |_, n| chs.contains(&n.channel));
    }
    if m.cmd(app, has, tx("Stessa sottoposizione", "Same Subposition"), A::SelectSameSubposition) {
        crate::pianomenus::select_cmd(app, A::SelectSameSubposition);
    }
    if m.cmd(app, true, tx("Note più alte", "Highest Notes"), A::SelectHighest) {
        crate::pianomenus::select_cmd(app, A::SelectHighest);
    }
    if m.cmd(app, true, tx("Note più basse", "Lowest Notes"), A::SelectLowest) {
        crate::pianomenus::select_cmd(app, A::SelectLowest);
    }
    m.sep();
    if m.cmd(app, true, tx("Evento successivo", "Next Event"), A::NextRegion) {
        crate::pianomenus::step_note_pub(app, 1);
    }
    if m.cmd(app, true, tx("Evento precedente", "Previous Event"), A::PrevRegion) {
        crate::pianomenus::step_note_pub(app, -1);
    }
    m.sep();
    if m.cmd(app, true, tx("Deseleziona tutto", "Deselect All"), A::DeselectAll) {
        app.selected_notes.clear();
        app.score_mark_sel.clear();
    }
    let g = app.selected_marker.is_some() || !app.selected_chords.is_empty();
    if m.item(g, tx("Deseleziona tracce globali", "Deselect Global Tracks"), "") {
        app.selected_marker = None;
        app.selected_chords.clear();
    }
    if m.item(true, tx("Deseleziona fuori dai localizzatori", "Deselect Outside Locators"), "") {
        let rs = app.selected_region_ref().map(|r| r.start).unwrap_or(0);
        let (l, r) = (app.project.loop_start, app.project.loop_end);
        let sel = app.selected_notes.clone();
        select_where(app, |i, n| sel.contains(&i) && rs + n.start >= l && rs + n.start < r);
    }
    if m.cmd(app, true, tx("Inverti selezione", "Invert Selection"), A::InvertSelection) {
        let sel = app.selected_notes.clone();
        select_where(app, |i, _| !sel.contains(&i));
    }
}

/// Funzioni (locale_IT_partitura_Funzioni.json).
pub fn functions_mb(app: &mut SonoraApp, m: &mut Mb) {
    let has = !app.selected_notes.is_empty();
    let reg = app.selected_region_ref().is_some();
    m.sub(true, tx("Quantizzazione", "Quantization"), |m| {
        if m.cmd(app, reg, tx("Quantizza eventi", "Quantize Events"), A::Quantize) {
            crate::pianomenus::quantize_time(app);
        }
        if m.cmd(app, reg, tx("Dequantizza", "Dequantize"), A::Dequantize) {
            crate::pianomenus::dequantize(app);
        }
        // Fissa le posizioni (e le durate) visualizzate: le note prendono i valori della
        // quantizzazione di visualizzazione della regione.
        for (k, l) in [(0u8, tx("Fissa posizioni delle note visualizzate", "Fix Displayed Note Positions")), (1, tx("Fissa posizioni e durate delle note visualizzate", "Fix Displayed Note Positions and Durations"))] {
            if m.item(reg, l, "") {
                fix_displayed(app, k == 1);
            }
        }
    });
    m.sub(true, tx("Elimina eventi MIDI", "Delete MIDI Events"), |m| {
        let ins = app.selected_region_ref().is_some_and(|r| {
            let (a, b) = (app.project.loop_start, app.project.loop_end);
            r.notes.iter().any(|n| r.start + n.start >= a && r.start + n.start < b)
        });
        let outs = app.selected_region_ref().is_some_and(|r| {
            let (a, b) = (app.project.loop_start, app.project.loop_end);
            r.notes.iter().any(|n| r.start + n.start < a || r.start + n.start >= b)
        });
        // Logic 13 (dump partitura_Funzioni con una nota selezionata): «Fuori dai localizzatori»,
        // «Fuori dai limiti della regione» e «Deselezionati…» sono attive appena la regione ha eventi.
        let any_notes = app.selected_region_ref().is_some_and(|r| !r.notes.is_empty());
        let outs = outs || any_notes;
        let outr = any_notes;
        for (k, l, en) in [(0u8, tx("Duplicati", "Duplicates"), reg), (1, tx("All’interno dei localizzatori", "Inside Locators"), ins), (2, tx("Fuori dai localizzatori", "Outside Locators"), outs), (3, tx("Fuori dai llimiti della regione", "Outside Region Boundaries"), outr)] {
            let hit = if k == 0 { m.cmd(app, en, l, A::DeleteDuplicateEvents) } else { m.item(en, l, "") };
            if hit {
                if let Some((t, r)) = app.selected_region {
                    app.select_region(t, r);
                }
                crate::arrmenus::delete_midi_events(app, k);
                app.selected_notes.clear();
            }
        }
        let _ = m.item(any_notes, tx("Deselezionati all’interno della selezione", "Unselected Within Selection"), "");
        let _ = has;
    });
    m.sub(true, tx("Eventi di note", "Note Events"), |m| {
        if m.item(reg, tx("Converti pedale sustain in lunghezza nota", "Convert Sustain Pedal to Note Length"), "") {
            if let Some(r) = app.selected_region_mut() {
                crate::pianomenus::sustain_to_length(r);
            }
        }
        if m.item(reg, tx("Imposta canale MIDI su numero voce", "Set MIDI Channel to Voice Number"), "") {
            crate::pianomenus::set_channel_to_voice(app);
        }
        if m.item(reg, tx("Assegna canali MIDI in base alla suddivisione della partitura", "Assign MIDI Channels Based on Score Split"), &sc(Key::C, false, true, false, true)) {
            assign_channels_by_split(app);
        }
    });
    if m.item(has, tx("Copia eventi MIDI…", "Copy MIDI Events…"), "") {
        crate::copymidi::open(app);
    }
    m.sep();
    m.sub(true, tx("Attributi note", "Note Attributes"), |m| note_attributes(app, m));
    m.sub(true, tx("Attributi testo", "Text Attributes"), |m| {
        if m.item(true, tx("Font…", "Font…"), "") {
            app.score_cfg_tab = 0;
            app.show_score_settings = true;
        }
        m.sub(true, tx("Allinea", "Align"), |m| {
            let page = app.score_view == ScoreViewMode::Page;
            for (k, l) in [
                (0u8, tx("Locale a sinistra", "Local Left")),
                (1, tx("Locale al centro", "Local Center")),
                (2, tx("Locale a destra", "Local Right")),
                (3, tx("Pagina a sinistra", "Page Left")),
                (4, tx("Pagina al centro", "Page Center")),
                (5, tx("Pagina a destra", "Page Right")),
            ] {
                if m.check(k < 3 || page, app.ed.sc_text_align == k, l, "") {
                    app.ed.sc_text_align = k;
                }
            }
        });
    });
    m.sep();
    m.sub(true, tx("Trasformazione MIDI", "MIDI Transform"), |m| crate::pianomenus::midi_transform_mb(app, m, has));
}

/// Funzioni ▸ Attributi note.
fn note_attributes(app: &mut SonoraApp, m: &mut Mb) {
    let up = |k| sc(k, false, false, true, true);
    m.sub(true, tx("Alterazioni", "Accidentals"), |m| {
        if m.item(true, tx("Alterazione di default", "Default Accidental"), "") {
            set_attr(app, SA::ACC, 0);
            set_attr(app, SA::ACC_SHOW, 0);
        }
        m.sep();
        if m.item(true, tx("Spostamento enarmonico: #", "Enharmonic Shift: #"), &sc(Key::Num3, false, true, false, false)) {
            set_attr(app, SA::ACC, 1);
        }
        if m.item(true, tx("Spostamento enarmonico: b", "Enharmonic Shift: b"), &sc(Key::B, false, true, false, false)) {
            set_attr(app, SA::ACC, 2);
        }
        if m.item(true, tx("Da bemolle a diesis", "Flats to Sharps"), "") {
            crate::pianomenus::edit_sel(app, |n| if SA::get(n.sattr, SA::ACC) == 2 { n.sattr = SA::set(n.sattr, SA::ACC, 1) });
        }
        if m.item(true, tx("Da diesis a bemolle", "Sharps to Flats"), "") {
            crate::pianomenus::edit_sel(app, |n| if SA::get(n.sattr, SA::ACC) == 1 { n.sattr = SA::set(n.sattr, SA::ACC, 2) });
        }
        m.sep();
        for (v, l) in [(1u32, tx("Forza alterazioni", "Force Accidental")), (2, tx("Nascondi alterazioni", "Hide Accidental")), (3, tx("Alterazioni di cortesia", "Bracket Accidental"))] {
            if m.item(true, l, "") {
                set_attr(app, SA::ACC_SHOW, v);
            }
        }
    });
    m.sub(true, tx("Gambi", "Stems"), |m| {
        for (v, l, k) in [(0u32, tx("Default", "Default"), ""), (1, tx("Su", "Up"), "up"), (2, tx("Giù", "Down"), "down"), (3, tx("Nascondi", "Hide"), "")] {
            let s = match k {
                "up" => up(Key::ArrowUp),
                "down" => up(Key::ArrowDown),
                _ => String::new(),
            };
            if m.item(true, l, &s) {
                set_attr(app, SA::STEM, v);
            }
        }
        m.sep();
        for (v, l) in [(0u32, tx("Posizione gambo: default", "Stem Position: Default")), (1, tx("Posizione gambo: al centro", "Stem Position: Center")), (2, tx("Posizione gambo: laterale", "Stem Position: Side")), (3, tx("Posizione gambo: automatica", "Stem Position: Auto"))] {
            if m.item(true, l, "") {
                set_attr(app, SA::STEM_POS, v);
            }
        }
        m.sep();
        if m.item(true, tx("Fine gambo: lunghezza di default", "Stem End: Default Length"), "") {
            set_attr(app, SA::STEM_END, 0);
        }
        for (d, l, key) in [(1i32, tx("Fine gambo: sposta verso l’alto", "Stem End: Move Up"), Key::ArrowUp), (-1, tx("Fine gambo: sposta verso il basso", "Stem End: Move Down"), Key::ArrowDown)] {
            if m.item(true, l, &sc(key, true, false, true, false)) {
                crate::pianomenus::edit_sel(app, |n| {
                    let cur = SA::get(n.sattr, SA::STEM_END) as i32;
                    let cur = if cur >= 8 { cur - 16 } else { cur };
                    let v = (cur + d).clamp(-8, 7);
                    n.sattr = SA::set(n.sattr, SA::STEM_END, (v & 15) as u32);
                });
            }
        }
    });
    m.sub(true, tx("Tratti d’unione", "Beams"), |m| {
        for (v, l, k) in [(0u32, tx("Default", "Default"), Key::D), (1, tx("Tratto d’unione tra selezionate", "Beam Selected"), Key::B), (2, tx("Rimuovi tratto d’unione tra selezionate", "Unbeam Selected"), Key::U)] {
            if m.item(true, l, &sc(k, false, false, false, true)) {
                set_attr(app, SA::BEAM, v);
            }
        }
    });
    m.sub(true, tx("Legature di portamento automatiche", "Auto Slurs"), |m| {
        let _ = m.item(false, tx("Converti in legatura di portamento manuale", "Convert to Manual Slur"), "");
        for l in [
            tx("Direzione automatica legatura di portamento", "Auto Slur Direction"),
            tx("Legatura di portamento sopra", "Slur Above"),
            tx("Legatura di portamento sotto", "Slur Below"),
            tx("Legatura di portamento ultima nota", "Slur Last Note"),
            tx("Legature di portamento per le note selezionate non contigue", "Slurs for Non-Contiguous Selected Notes"),
        ] {
            let _ = m.item(true, l, "");
        }
    });
    m.sub(true, tx("Legature di valore", "Ties"), |m| {
        let k = |key| sc(key, false, true, true, true);
        for (v, l, s) in [(0u32, tx("Default", "Default"), String::new()), (1, tx("Sopra", "Up"), k(Key::ArrowUp)), (2, tx("Sotto", "Down"), k(Key::ArrowDown)), (3, tx("Nascondi", "Hide"), String::new())] {
            if m.item(true, l, &s) {
                set_attr(app, SA::TIE, v);
            }
        }
        m.sep();
        if m.item(true, tx("Forma regolare", "Regular Shape"), "") {
            set_attr(app, SA::TIE_DOTTED, 0);
        }
        if m.item(true, tx("Linea punteggiata", "Dotted Line"), "") {
            set_attr(app, SA::TIE_DOTTED, 1);
        }
    });
    for (f, title, en, keyf, keyr) in [(SA::SYNC, tx("Sincope", "Syncopation"), "sync", Key::Y, Key::Y), (SA::INTERP, tx("Interpretazione", "Interpretation"), "interp", Key::I, Key::I)] {
        let _ = en;
        m.sub(true, title, |m| {
            if m.item(true, tx("Default", "Default"), "") {
                set_attr(app, f, 0);
            }
            if m.item(true, tx("Forza", "Force"), &sc(keyf, false, true, false, true)) {
                set_attr(app, f, 1);
            }
            if m.item(true, tx("Rifiuta", "Defeat"), &sc(keyr, false, false, false, true)) {
                set_attr(app, f, 2);
            }
        });
    }
    m.sub(true, tx("Indipendente", "Independent"), |m| {
        for (v, l) in [(1u32, tx("Abbellimento indipendente", "Independent Grace")), (2, tx("Indipendente", "Independent")), (0, tx("Non indipendenti", "Not Independent"))] {
            if m.item(true, l, "") {
                set_attr(app, SA::INDEP, v);
            }
        }
    });
    m.sub(true, tx("Assegnazione voce/pentagramma", "Voice/Staff Assignment"), |m| {
        for (v, l) in [(0u32, tx("Pentagramma di default", "Default Staff")), (1, tx("Pentagramma sopra voce", "Staff Above Voice")), (2, tx("Pentagramma sotto voce", "Staff Below Voice"))] {
            if m.item(true, l, "") {
                set_attr(app, SA::STAFF, v);
            }
        }
    });
    m.sub(true, tx("Colori", "Colors"), |m| {
        for (v, l) in [(0u32, tx("Colore di default", "Default Color")), (1, tx("Colore tono", "Pitch Color")), (2, tx("Colore velocity", "Velocity Color"))] {
            if m.item(true, l, "") {
                set_attr(app, SA::COLOR, v);
            }
        }
        m.sep();
        for k in 0..16u32 {
            // Logic 13: «Color N» anche in italiano (stringa esatta del dump partitura_Funzioni).
            if m.item(true, &format!("Color {k}"), "") {
                set_attr(app, SA::COLOR, 3 + k);
            }
        }
    });
    m.sep();
    if m.item(true, tx("Ripristina tutti gli attributi", "Reset All Attributes"), &sc(Key::Backspace, false, true, false, true)) {
        crate::pianomenus::edit_sel(app, |n| n.sattr = 0);
    }
}

/// Fissa posizioni (e durate) visualizzate: arrotonda le note al valore di quantizzazione della
/// visualizzazione (Regione ▸ Quantizza dell'inspector; Default = 1/16).
fn fix_displayed(app: &mut SonoraApp, lengths: bool) {
    let q = match app.project.score_settings.quant {
        0 => engine::PPQ / 4,
        q => q,
    };
    let sel = app.selected_notes.clone();
    if let Some(r) = app.selected_region_mut() {
        for (i, n) in r.notes.iter_mut().enumerate() {
            if sel.is_empty() || sel.contains(&i) {
                n.start = (n.start + q / 2) / q * q;
                if lengths {
                    n.length = ((n.length + q / 2) / q * q).max(q);
                }
            }
        }
    }
}

/// Assegna canali MIDI in base alla suddivisione della partitura: con lo stile pianoforte le note
/// sotto il Do centrale (punto di suddivisione) vanno sul canale 2, le altre sul canale 1.
fn assign_channels_by_split(app: &mut SonoraApp) {
    let sel = app.selected_notes.clone();
    if let Some(r) = app.selected_region_mut() {
        for (i, n) in r.notes.iter_mut().enumerate() {
            if sel.is_empty() || sel.contains(&i) {
                n.channel = if n.pitch < 60 { 2 } else { 1 };
            }
        }
    }
}

/// Vista (locale_IT_partitura_Vista.json).
pub fn view_mb(app: &mut SonoraApp, m: &mut Mb) {
    m.sub(true, tx("Link", "Link"), |m| {
        for (k, l) in [(0u8, tx("Non attivo", "Off")), (1, tx("Stesso livello", "Same Level")), (2, tx("Contenuto", "Content"))] {
            if m.check(true, app.ed.sc_link == k, l, "") {
                app.ed.sc_link = k;
            }
        }
    });
    m.sub(true, tx("Colori", "Colors"), |m| {
        for (k, l) in [
            (0u8, tx("Normale", "Normal")),
            (1, tx("Mostra tono", "Show Pitch")),
            (2, tx("Mostra velocity", "Show Velocity")),
            (3, tx("Mostra assegnazione voce", "Show Voice Assignment")),
            (4, tx("Forza bianco e nero", "Force Black and White")),
        ] {
            if m.check(true, app.ed.sc_colors == k, l, "") {
                app.ed.sc_colors = k;
            }
        }
    });
    m.sep();
    m.sub(true, tx("Modalità di visualizzazione", "View Mode"), |m| {
        for (v, l, s) in [
            (ScoreViewMode::Linear, tx("Vista lineare", "Linear View"), String::new()),
            (ScoreViewMode::Wrapped, tx("Vista a più righe", "Wrapped View"), String::new()),
            (ScoreViewMode::Page, tx("Vista pagine", "Page View"), sc(Key::P, false, false, false, true)),
        ] {
            let on = app.score_view == v || (v == ScoreViewMode::Wrapped && app.score_view == ScoreViewMode::LeadSheet);
            if m.check(true, on, l, &s) {
                app.score_view = v;
            }
        }
    });
    let page = app.score_view == ScoreViewMode::Page;
    m.sub(true, tx("Opzioni di visualizzazione pagina", "Page View Options"), |m| {
        if m.check(page, app.ed.sc_margins, tx("Mostra margini", "Show Margins"), "") {
            app.ed.sc_margins = !app.ed.sc_margins;
        }
        if m.check(page, app.ed.sc_page_pairs, tx("Mostra pagine a coppie", "Show Page Pairs"), "") {
            app.ed.sc_page_pairs = !app.ed.sc_page_pairs;
        }
        if m.check(page, app.ed.sc_page_rulers, tx("Mostra righelli pagina", "Show Page Rulers"), &sc(Key::R, false, true, false, true)) {
            app.ed.sc_page_rulers = !app.ed.sc_page_rulers;
        }
    });
    m.sep();
    let ins = if app.score_insp { tx("Nascondi inspector locale", "Hide Local Inspector") } else { tx("Mostra inspector locale", "Show Local Inspector") };
    if m.item(true, ins, &sc(Key::I, false, true, true, false)) {
        app.score_insp = !app.score_insp;
    }
    if m.check(true, app.score_region_headers, tx("Mostra intestazioni regioni", "Show Region Headers"), "") {
        app.score_region_headers = !app.score_region_headers;
    }
    m.sep();
    if m.item(page, tx("Vai alla pagina…", "Go to Page…"), &sc(Key::Slash, false, false, false, true)) {
        app.status = tx("Vai alla pagina: usa la barra di scorrimento della vista pagine", "Go to Page: use the page view scroll bar").into();
    }
    m.sub(true, tx("Barre di durata", "Duration Bars"), |m| {
        for (k, l) in [(0u8, tx("Non attivo", "Off")), (1, tx("Note selezionate", "Selected Notes")), (2, tx("Tutte le note", "All Notes"))] {
            if m.check(true, app.ed.sc_dur_bars == k, l, "") {
                app.ed.sc_dur_bars = k;
            }
        }
    });
    m.sub(true, tx("Guide", "Guides"), |m| {
        for (k, l) in [(0u8, tx("Non attivo", "Off")), (1, tx("Oggetti trascinati", "Dragged Objects")), (2, tx("Oggetti selezionati", "Selected Objects")), (3, tx("Tutti gli oggetti", "All Objects"))] {
            if m.check(true, app.ed.sc_guides == k, l, "") {
                app.ed.sc_guides = k;
            }
        }
    });
    if m.check(true, app.ed.sc_expand_folders, tx("Espandi cartelle", "Explode Folders"), &sc(Key::F, false, false, false, true)) {
        app.ed.sc_expand_folders = !app.ed.sc_expand_folders;
    }
    if m.check(true, app.ed.sc_expand_poly, tx("Espandi polifonia", "Explode Polyphony"), &sc(Key::X, false, false, false, true)) {
        app.ed.sc_expand_poly = !app.ed.sc_expand_poly;
    }
    if m.cmd_check(app, true, app.score_scroll_play, tx("Riproduzione con scorrimento", "Scroll in Play"), A::ScrollInPlay) {
        app.score_scroll_play = !app.score_scroll_play;
    }
    m.sep();
    if m.check(true, app.ed.sc_sec_ruler, tx("Righello secondario", "Secondary Ruler"), &sc(Key::R, true, false, true, true)) {
        app.ed.sc_sec_ruler = !app.ed.sc_sec_ruler;
    }
    if m.check(true, app.ed.sc_globals, tx("Mostra Tracce globali", "Show Global Tracks"), &sc(Key::G, false, false, false, false)) {
        app.ed.sc_globals = !app.ed.sc_globals;
    }
    if m.cmd(app, true, tx("Configura tracce globali…", "Configure Global Tracks…"), A::ConfigureGlobalTracks) {
        app.global_config = true;
    }
    let _ = m.check(app.ed.sc_globals, false, tx("Pulsanti di protezione traccia globale", "Global Track Protect Buttons"), "");
    let on = app.project.score_settings.show_instrument_names;
    if m.check(true, on, tx("Mostra nomi strumenti", "Show Instrument Names"), &sc(Key::N, false, true, false, true)) {
        app.project.score_settings.show_instrument_names = !on;
    }
}
