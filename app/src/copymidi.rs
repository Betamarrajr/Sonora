//! Copia eventi MIDI… (manuale di Logic: "Copy MIDI Events"): copia, sposta, ruota, scambia o
//! rimuove gli eventi della regione tra i localizzatori sinistro e destro.

use crate::app::SonoraApp;
use eframe::egui;
use egui::Ui;
use engine::lang::tx;
use engine::Region;

#[derive(Clone, Debug, PartialEq)]
pub struct CopyMidi {
    /// 0 Copia unione, 1 Copia sostituisci, 2 Copia inserisci, 3 Sposta unione, 4 Sposta sostituisci,
    /// 5 Sposta inserisci, 6 Ruota, 7 Scambio diretto, 8 Rimuovi.
    pub mode: u8,
    pub left: u64,
    pub right: u64,
    pub dest: u64,
    pub copies: u32,
    pub new_region: bool,
}

pub fn mode_names() -> [&'static str; 9] {
    [
        tx("Copia unione", "Copy Merge"),
        tx("Copia sostituisci", "Copy Replace"),
        tx("Copia inserisci", "Copy Insert"),
        tx("Sposta unione", "Move Merge"),
        tx("Sposta sostituisci", "Move Replace"),
        tx("Sposta inserisci", "Move Insert"),
        tx("Ruota", "Rotate"),
        tx("Scambio diretto", "Direct Swap"),
        tx("Rimuovi", "Remove"),
    ]
}

/// Posizioni assolute degli eventi della regione: (indice nota o ctrl, tick assoluto).
fn shift_all(r: &mut Region, f: impl Fn(u64) -> Option<u64>) {
    let start = r.start;
    r.notes.retain_mut(|n| match f(start + n.start) {
        Some(t) => {
            n.start = t.saturating_sub(start);
            true
        }
        None => false,
    });
    r.ctrl.retain_mut(|e| match f(start + e.tick) {
        Some(t) => {
            e.tick = t.saturating_sub(start);
            true
        }
        None => false,
    });
}

/// Applica l'operazione alla regione. Restituisce gli eventi copiati (come regione) quando va
/// creata una nuova regione alla destinazione.
pub fn apply(r: &mut Region, op: &CopyMidi) -> Option<Region> {
    let (l, rr, dest) = (op.left, op.right, op.dest);
    if rr <= l {
        return None;
    }
    let len = rr - l;
    let n = op.copies.max(1) as u64;
    let inside = |t: u64| t >= l && t < rr;
    let start = r.start;
    let mut src = r.clone();
    src.notes.retain(|x| inside(start + x.start));
    src.ctrl.retain(|x| inside(start + x.tick));
    let moving = matches!(op.mode, 3..=5);
    match op.mode {
        6 => {
            // Ruota: il blocco va alla destinazione; ciò che sta tra sorgente e destinazione scorre
            // verso la sorgente.
            if dest > l {
                shift_all(r, |t| Some(if inside(t) { t - l + dest } else if t >= rr && t < dest + len { t - len } else { t }));
            } else {
                shift_all(r, |t| Some(if inside(t) { t - l + dest } else if t >= dest && t < l { t + len } else { t }));
            }
        }
        7 => {
            // Scambio diretto con il blocco della stessa lunghezza alla destinazione.
            shift_all(r, |t| Some(if inside(t) { t - l + dest } else if t >= dest && t < dest + len { t - dest + l } else { t }));
        }
        8 => shift_all(r, |t| if inside(t) { None } else { Some(t) }),
        _ => {
            if moving {
                shift_all(r, |t| if inside(t) { None } else { Some(t) });
            }
            let span = len * n;
            match op.mode % 3 {
                1 if !op.new_region => shift_all(r, |t| if t >= dest && t < dest + span { None } else { Some(t) }),
                2 if !op.new_region => shift_all(r, |t| Some(if t >= dest { t + span } else { t })),
                _ => {}
            }
            let mut out = src.clone();
            out.notes.clear();
            out.ctrl.clear();
            for k in 0..n {
                let off = dest + k * len;
                for x in &src.notes {
                    let mut y = *x;
                    y.start = start + x.start - l + off;
                    out.notes.push(y);
                }
                for x in &src.ctrl {
                    let mut y = x.clone();
                    y.tick = start + x.tick - l + off;
                    out.ctrl.push(y);
                }
            }
            if op.new_region {
                out.start = dest;
                out.length = span;
                for x in out.notes.iter_mut() {
                    x.start -= dest;
                }
                for x in out.ctrl.iter_mut() {
                    x.tick -= dest;
                }
                return Some(out);
            }
            for x in out.notes {
                let mut y = x;
                y.start = x.start.saturating_sub(start);
                r.notes.push(y);
            }
            for x in out.ctrl {
                let mut y = x;
                y.tick = y.tick.saturating_sub(start);
                r.ctrl.push(y);
            }
        }
    }
    r.notes.sort_by_key(|x| (x.start, x.pitch));
    r.ctrl.sort_by_key(|x| x.tick);
    let end = r.notes.iter().map(|x| x.start + x.length).chain(r.ctrl.iter().map(|x| x.tick + 1)).max().unwrap_or(0);
    r.length = r.length.max(end);
    None
}

/// Apre la finestra con i localizzatori del progetto e la testina come destinazione.
pub fn open(app: &mut SonoraApp) {
    let (l, r) = (app.project.loop_start, app.project.loop_end);
    app.copy_midi = Some(CopyMidi { mode: 0, left: l, right: r.max(l + 1), dest: app.position().max(0.0) as u64, copies: 1, new_region: false });
}

pub fn window(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(mut op) = app.copy_midi.clone() else { return };
    let mut open = true;
    let mut run = false;
    let mut cancel = false;
    egui::Window::new(tx("Copia eventi MIDI", "Copy MIDI Events")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui: &mut Ui| {
        let p = app.project.clone();
        egui::Grid::new("cmidi").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            ui.label(tx("Modalità:", "Mode:"));
            let names = mode_names();
            egui::ComboBox::from_id_salt("cmidi_mode").selected_text(names[op.mode as usize % 9]).show_ui(ui, |ui| {
                for (k, n) in names.iter().enumerate() {
                    crate::theme::sel_value(ui, &mut op.mode, k as u8, *n);
                }
            });
            ui.end_row();
            ui.label(tx("Localizzatore sinistro:", "Left Locator:"));
            crate::windows::tick_drag(ui, &p, &mut op.left);
            ui.end_row();
            ui.label(tx("Localizzatore destro:", "Right Locator:"));
            crate::windows::tick_drag(ui, &p, &mut op.right);
            ui.end_row();
            ui.label(tx("Destinazione:", "Destination:"));
            crate::windows::tick_drag(ui, &p, &mut op.dest);
            ui.end_row();
            ui.label(tx("Numero di copie:", "Number of Copies:"));
            ui.add_enabled(op.mode < 3, egui::DragValue::new(&mut op.copies).range(1..=99));
            ui.end_row();
            ui.label("");
            ui.add_enabled(op.mode < 6, egui::Checkbox::new(&mut op.new_region, tx("Crea nuova regione", "Create new Region")));
            ui.end_row();
        });
        ui.separator();
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                cancel = true;
            }
            if crate::theme::btn(ui, "OK").clicked() {
                run = true;
            }
        });
    });
    if run {
        let ids = app.selected_region_ids();
        let ids = if ids.is_empty() { app.selected_region.map(|r| vec![r.1]).unwrap_or_default() } else { ids };
        for id in ids {
            let Some(tid) = app.track_of_region(id) else { continue };
            let Some(r) = app.region_mut(id) else { continue };
            if r.audio.is_some() {
                continue;
            }
            if let Some(mut nr) = apply(r, &op) {
                nr.id = app.project.alloc_id();
                if let Some(t) = app.project.track_mut(tid) {
                    t.regions.push(nr);
                    t.regions.sort_by_key(|x| x.start);
                }
            }
        }
        app.copy_midi = None;
    } else if cancel || !open {
        app.copy_midi = None;
    } else {
        app.copy_midi = Some(op);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::{Note, PPQ};

    fn reg() -> Region {
        let bar = PPQ * 4;
        Region::new(1, "r", 0, bar * 4, (0..4).map(|b| Note::new(60 + b as u8, b * bar, PPQ, 100)).collect())
    }

    #[test]
    fn modalita() {
        let bar = PPQ * 4;
        let op = |mode| CopyMidi { mode, left: 0, right: bar, dest: bar * 2, copies: 1, new_region: false };
        let pitch_at = |r: &Region, t: u64| r.notes.iter().filter(|n| n.start == t).map(|n| n.pitch).collect::<Vec<_>>();
        // Copia unione: la battuta 1 si aggiunge alla 3.
        let mut r = reg();
        apply(&mut r, &op(0));
        assert_eq!(pitch_at(&r, bar * 2), vec![60, 62]);
        // Copia sostituisci: la 3 viene sostituita.
        let mut r = reg();
        apply(&mut r, &op(1));
        assert_eq!(pitch_at(&r, bar * 2), vec![60]);
        // Copia inserisci: il resto scorre di una battuta.
        let mut r = reg();
        apply(&mut r, &op(2));
        assert_eq!(pitch_at(&r, bar * 3), vec![62]);
        // Sposta unione: la sorgente si svuota.
        let mut r = reg();
        apply(&mut r, &op(3));
        assert!(pitch_at(&r, 0).is_empty());
        // Ruota: battuta 1 → 3, le battute 2 e 3 scorrono indietro.
        let mut r = reg();
        apply(&mut r, &op(6));
        assert_eq!(pitch_at(&r, 0), vec![61]);
        assert_eq!(pitch_at(&r, bar), vec![62]);
        assert_eq!(pitch_at(&r, bar * 2), vec![60]);
        // Scambio diretto: battute 1 e 3 si scambiano.
        let mut r = reg();
        apply(&mut r, &op(7));
        assert_eq!(pitch_at(&r, 0), vec![62]);
        assert_eq!(pitch_at(&r, bar * 2), vec![60]);
        // Rimuovi.
        let mut r = reg();
        apply(&mut r, &op(8));
        assert_eq!(r.notes.len(), 3);
        // Nuova regione con 2 copie.
        let mut r = reg();
        let nr = apply(&mut r, &CopyMidi { copies: 2, new_region: true, ..op(0) }).unwrap();
        assert_eq!(nr.start, bar * 2);
        assert_eq!(nr.notes.len(), 2);
    }
}
