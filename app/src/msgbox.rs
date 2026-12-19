//! Finestre di messaggio interne (egui, non bloccanti) al posto di quelle native: si confermano con
//! mouse e tastiera (Invio = predefinito, Esc = Annulla) e anche dalla superficie di controllo
//! (`ctlsurf::modal`: testo sull'LCD, pulsanti sotto il display). Il risultato arriva a una callback.
//! Restano native solo le finestre di scelta dei file, come in Logic.

use crate::app::SonoraApp;
use eframe::egui;
use std::collections::VecDeque;

/// Azione eseguita con l'indice del pulsante scelto.
pub type Then = Box<dyn FnOnce(&mut SonoraApp, usize)>;

pub struct MsgBox {
    pub text: String,
    pub buttons: Vec<String>,
    pub default: usize,
    pub cancel: Option<usize>,
    id: u64,
    then: Option<Then>,
}

/// Coda delle finestre di messaggio (una visibile alla volta, nell'ordine di richiesta).
#[derive(Default)]
pub struct MsgBoxes {
    queue: VecDeque<MsgBox>,
    next: u64,
}

impl MsgBoxes {
    pub fn push(&mut self, text: String, buttons: Vec<String>, default: usize, cancel: Option<usize>, then: Then) -> u64 {
        self.next += 1;
        let default = default.min(buttons.len().saturating_sub(1));
        let cancel = cancel.filter(|c| *c < buttons.len());
        self.queue.push_back(MsgBox { text, buttons, default, cancel, id: self.next, then: Some(then) });
        self.next
    }
    pub fn front(&self) -> Option<&MsgBox> {
        self.queue.front()
    }
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.queue.len()
    }
    /// Toglie la finestra in testa e restituisce la sua callback con il pulsante scelto.
    pub fn answer(&mut self, k: usize) -> Option<(Then, usize)> {
        let mut m = self.queue.pop_front()?;
        let k = k.min(m.buttons.len().saturating_sub(1));
        Some((m.then.take()?, k))
    }
}

/// Invio / Esc → pulsante predefinito / di annullamento.
pub fn key_pick(enter: bool, esc: bool, default: usize, cancel: Option<usize>) -> Option<usize> {
    if esc {
        cancel
    } else if enter {
        Some(default)
    } else {
        None
    }
}

/// Etichetta breve (max 6 caratteri) per il pulsante sotto il display.
pub fn lcd_label(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii()).take(6).collect()
}

/// Chiede una scelta tra `buttons`; `then` riceve l'indice del pulsante.
pub fn ask(app: &mut SonoraApp, text: &str, buttons: &[&str], default: usize, cancel: Option<usize>, then: impl FnOnce(&mut SonoraApp, usize) + 'static) {
    app.msgbox.push(text.into(), buttons.iter().map(|b| b.to_string()).collect(), default, cancel, Box::new(then));
}

/// Sì / No: `then` riceve true per Sì.
pub fn yes_no(app: &mut SonoraApp, text: &str, then: impl FnOnce(&mut SonoraApp, bool) + 'static) {
    use engine::lang::tx;
    ask(app, text, &[tx("No", "No"), tx("Sì", "Yes")], 1, Some(0), move |a, k| then(a, k == 1));
}

/// OK / Annulla: `then` viene eseguita solo con OK.
pub fn ok_cancel(app: &mut SonoraApp, text: &str, then: impl FnOnce(&mut SonoraApp) + 'static) {
    use engine::lang::tx;
    ask(app, text, &[tx("Annulla", "Cancel"), "OK"], 1, Some(0), move |a, k| {
        if k == 1 {
            then(a)
        }
    });
}

/// Disegna la finestra in testa alla coda (a ogni fotogramma) e ne gestisce la risposta.
pub fn show(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(m) = app.msgbox.front() else { return };
    let (id, text, buttons, default, cancel) = (m.id, m.text.clone(), m.buttons.clone(), m.default, m.cancel);
    let mut pick = None;
    egui::Modal::new(egui::Id::unique(("msgbox", id))).show(ctx, |ui| {
        ui.set_max_width(420.0);
        // Avvisi nello stile di Logic 13 («titolo\n\ntesto»: titolo in grassetto, pulsanti a pillola
        // 128×30, predefinito blu; dialogo_elimina_traccia_e_regioni 292×218).
        if let Some((head, body)) = text.split_once("\n\n") {
            ui.set_max_width(250.0);
            // Icona d'avviso (triangolo giallo disegnato, 66×66 come nell'AX).
            let (r, _) = ui.allocate_exact_size(egui::vec2(66.0, 66.0), egui::Sense::hover());
            let c = r.center();
            ui.painter().add(egui::Shape::convex_polygon(vec![c + egui::vec2(0.0, -26.0), c + egui::vec2(28.0, 24.0), c + egui::vec2(-28.0, 24.0)], egui::Color32::from_rgb(0xf5, 0xc5, 0x18), egui::Stroke::NONE));
            ui.painter().text(c + egui::vec2(0.0, 6.0), egui::Align2::CENTER_CENTER, "!", egui::FontId::proportional(28.0), egui::Color32::from_gray(0x20));
            ui.add_space(8.0);
            ui.label(egui::RichText::new(head).strong().size(13.0));
            ui.add_space(6.0);
            ui.label(egui::RichText::new(body).size(13.0));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                for (k, b) in buttons.iter().enumerate() {
                    let fill = if k == default { egui::Color32::from_rgb(0x0a, 0x84, 0xff) } else { egui::Color32::from_rgb(0x3a, 0x3a, 0x3a) };
                    if ui.add_sized([122.0, 30.0], egui::Button::new(egui::RichText::new(b).color(egui::Color32::WHITE)).fill(fill).corner_radius(15)).clicked() {
                        pick = Some(k);
                    }
                }
            });
        } else {
            ui.label(egui::RichText::new("Sonora").strong());
            ui.add_space(4.0);
            ui.label(&text);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                for (k, b) in buttons.iter().enumerate() {
                    let mut btn = egui::Button::new(b);
                    if k == default {
                        btn = btn.fill(ui.visuals().selection.bg_fill);
                    }
                    if ui.add(btn).clicked() {
                        pick = Some(k);
                    }
                }
            });
        }
    });
    if pick.is_none() {
        pick = ctx.input(|i| key_pick(i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape), default, cancel));
    }
    if pick.is_none() {
        let labels: Vec<String> = buttons.iter().map(|b| lcd_label(b)).collect();
        let refs: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
        pick = crate::ctlsurf::modal(app, &format!("msg{id}"), &text, &refs, default, cancel);
    }
    if let Some(k) = pick {
        if let Some((f, k)) = app.msgbox.answer(k) {
            f(app, k);
        }
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Logic 13: eliminare una traccia con regioni chiede conferma; senza regioni no.
    #[test]
    fn eliminare_una_traccia_con_regioni_chiede_conferma() {
        let mut app = crate::menumodel::parity::base_app();
        app.new_track_below(engine::InstrumentKind::Synth);
        let t = app.selected_track.unwrap();
        app.delete_selected_track();
        assert_eq!(app.pending_track_delete, vec![t]);
        app.pending_track_delete.clear();
        app.create_region(t, 0, 3840);
        app.delete_selected_track();
        assert!(app.pending_track_delete.is_empty());
        assert!(app.msgbox.front().unwrap().text.starts_with("Vuoi eliminare la traccia e le regioni?") || engine::lang::english());
        let (f, k) = app.msgbox.answer(1).unwrap();
        f(&mut app, k);
        assert_eq!(app.pending_track_delete, vec![t]);
    }

    #[test]
    fn coda_e_risposta() {
        let mut q = MsgBoxes::default();
        q.push("a".into(), vec!["No".into(), "Sì".into()], 5, Some(9), Box::new(|_, _| {}));
        q.push("b".into(), vec!["OK".into()], 0, None, Box::new(|_, _| {}));
        assert_eq!(q.len(), 2);
        let f = q.front().unwrap();
        assert_eq!((f.text.as_str(), f.default, f.cancel), ("a", 1, None));
        let (_, k) = q.answer(7).unwrap();
        assert_eq!(k, 1);
        assert_eq!(q.front().unwrap().text, "b");
        assert!(q.answer(0).is_some());
        assert!(q.answer(0).is_none());
    }

    #[test]
    fn tasti_ed_etichette() {
        assert_eq!(key_pick(true, false, 2, Some(0)), Some(2));
        assert_eq!(key_pick(false, true, 2, Some(0)), Some(0));
        assert_eq!(key_pick(false, true, 2, None), None);
        assert_eq!(key_pick(false, false, 2, Some(0)), None);
        assert_eq!(lcd_label("Non salvare"), "Non sa");
    }
}
