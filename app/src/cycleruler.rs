//! Sessione 27 — Area del ciclo nei righelli (area tracce, Piano roll, Partitura, editor audio,
//! Step sequencer). Comportamento del manuale 13 («Use the cycle area in Logic Pro for Mac»):
//! - clic sull'area del ciclo nella parte alta del righello: ciclo acceso/spento;
//! - trascinare nella parte alta: nuovo ciclo (si accende da solo);
//! - trascinare la striscia dal centro: sposta il ciclo (puntatore a mano);
//! - trascinare il bordo sinistro o destro: sposta l'inizio o la fine;
//! - Maiusc-clic in un punto del righello: sposta il bordo più vicino, anche a ciclo spento;
//! - Comando-clic sull'area del ciclo: ciclo di salto.
//!
//! Aspetto della 13 (PNG `pianoroll_regione_vuota_focus_editor_2560x1396`, righello dell'area
//! tracce): righe diagonali #1d1d1d su #141414 fuori dal ciclo, ciclo #998000 acceso, #4a4a4a
//! spento, linee e numeri di battuta neri sul ciclo acceso.

use crate::app::SonoraApp;
use crate::snap::Step;
use crate::theme;
use crate::timeline::View;
use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Id, Painter, Rect, Sense, Stroke, Ui, pos2};
use engine::Project;

/// Larghezza della maniglia dei bordi (AX 13: «Localizzatore sinistro/destro» 10 pt).
pub const EDGE_W: f32 = 10.0;
/// Ciclo spento (grigio).
pub const CYCLE_OFF: Color32 = Color32::from_gray(0x4a);

/// Parte del ciclo presa all'inizio del trascinamento.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grab {
    /// Fuori dal ciclo: se ne crea uno nuovo da `anchor`.
    Create { anchor: u64 },
    /// Centro: sposta tutto il ciclo (`press` = tick del clic).
    Move { orig: (u64, u64), press: f64 },
    /// Bordo sinistro (inizio).
    Left { orig: (u64, u64) },
    /// Bordo destro (fine).
    Right { orig: (u64, u64) },
}

/// Che cosa c'è sotto il puntatore all'ascissa `x`.
pub fn grab_at(p: &Project, view: View, x: f32, step: Step) -> Grab {
    let (a, b) = (view.x(p.loop_start as f64), view.x(p.loop_end as f64));
    let orig = (p.loop_start, p.loop_end);
    if p.loop_end > p.loop_start && x >= a && x <= b {
        // Maniglie dentro il ciclo, mai più di un terzo della striscia.
        let e = EDGE_W.min((b - a) / 3.0);
        if x < a + e {
            return Grab::Left { orig };
        }
        if x > b - e {
            return Grab::Right { orig };
        }
        return Grab::Move { orig, press: view.tick(x) };
    }
    Grab::Create { anchor: crate::snap::round(p, step, view.tick(x)) }
}

/// Cursore del mouse sopra la zona del ciclo.
pub fn cursor(g: Grab) -> CursorIcon {
    match g {
        Grab::Left { .. } | Grab::Right { .. } => CursorIcon::ResizeHorizontal,
        Grab::Move { .. } => CursorIcon::Grab,
        Grab::Create { .. } => CursorIcon::Default,
    }
}

/// Trascinamento arrivato al tick `t`.
pub fn drag_to(p: &mut Project, g: Grab, t: f64, step: Step) {
    match g {
        Grab::Create { anchor } => {
            let s = crate::snap::round(p, step, t);
            let (s, e) = if s >= anchor { (anchor, s) } else { (s, anchor) };
            if e > s {
                p.loop_start = s;
                p.loop_end = e;
                p.loop_enabled = true;
            }
        }
        Grab::Move { orig, press } => {
            let len = orig.1 - orig.0;
            let ns = crate::snap::round(p, step, (orig.0 as f64 + t - press).max(0.0));
            p.loop_start = ns;
            p.loop_end = ns + len;
        }
        Grab::Left { orig } => {
            let ns = crate::snap::round(p, step, t);
            if ns < orig.1 {
                p.loop_start = ns;
            }
        }
        Grab::Right { orig } => {
            let ne = crate::snap::round(p, step, t);
            if ne > orig.0 {
                p.loop_end = ne;
            }
        }
    }
}

/// Clic nel righello al tick `t`: Comando = ciclo di salto, Maiusc = bordo più vicino,
/// altrimenti (solo nella zona del ciclo) acceso/spento.
pub fn click(p: &mut Project, t: f64, shift: bool, cmd: bool, step: Step) {
    if cmd {
        p.skip_cycle = !p.skip_cycle;
        return;
    }
    if shift {
        let s = crate::snap::round(p, step, t);
        let (a, b) = (p.loop_start as f64, p.loop_end as f64);
        if (t - a).abs() <= (t - b).abs() {
            if s < p.loop_end {
                p.loop_start = s;
            }
        } else if s > p.loop_start {
            p.loop_end = s;
        }
        return;
    }
    p.loop_enabled = !p.loop_enabled;
}

/// Disegna la zona del ciclo: fondo #141414, righe diagonali, striscia del ciclo. Restituisce
/// le ascisse del ciclo (per colorare in nero linee e numeri di battuta sul ciclo acceso).
pub fn paint(p: &Painter, zone: Rect, view: View, proj: &Project) -> (f32, f32) {
    p.rect_filled(zone, 0.0, theme::BG);
    {
        // Righe diagonali a 45° larghe 4 pt, passo 9 (come il righello dell'area tracce).
        let pz = p.with_clip_rect(zone.intersect(p.clip_rect()));
        let h = zone.height();
        let mut x = zone.left() - h - ((zone.left() + view.scroll) % 9.0);
        while x < zone.right() {
            pz.line_segment([pos2(x, zone.bottom()), pos2(x + h, zone.top())], Stroke::new(4.0, Color32::from_rgb(0x1d, 0x1d, 0x1d)));
            x += 9.0;
        }
    }
    let (a, b) = (view.x(proj.loop_start as f64), view.x(proj.loop_end as f64));
    if proj.loop_end > proj.loop_start {
        let r = Rect::from_x_y_ranges(a..=b, zone.top()..=zone.bottom());
        p.rect_filled(r, 0.0, if proj.loop_enabled { theme::CYCLE } else { CYCLE_OFF });
    }
    (a, b)
}

/// Numeri e linee di battuta nella zona del ciclo (neri sul ciclo acceso, #d0d0d0 altrove).
pub fn bar_numbers(p: &Painter, zone: Rect, view: View, proj: &Project, cyc: (f32, f32)) {
    let bars = proj.bars_between(view.tick(zone.left() - 40.0) as u64, view.tick(zone.right()) as u64 + 1);
    let bar_px = bars.first().map(|b| b.len as f32 * view.ppt).unwrap_or(100.0);
    let step = [1u64, 2, 4, 8, 16, 32].into_iter().find(|s| bar_px * *s as f32 >= 60.0).unwrap_or(64);
    for bar in &bars {
        if bar.index % step != 0 {
            continue;
        }
        let x = view.x(bar.start as f64);
        let on = proj.loop_enabled && proj.loop_end > proj.loop_start && x >= cyc.0 && x < cyc.1;
        p.line_segment([pos2(x.round() + 0.5, zone.top()), pos2(x.round() + 0.5, zone.bottom())], Stroke::new(1.0, if on { Color32::BLACK } else { Color32::from_gray(0x55) }));
        p.text(pos2(x + 4.0, zone.top() + 9.0), Align2::LEFT_CENTER, format!("{}", bar.index + 1), FontId::proportional(13.0), if on { Color32::BLACK } else { Color32::from_gray(0xd0) });
    }
}

/// Interazione nella zona del ciclo di un righello degli editor (stato del trascinamento nei dati
/// temporanei di egui, chiave `id`).
pub fn interact(app: &mut SonoraApp, ui: &mut Ui, zone: Rect, view: View, step: Step, id: Id) -> egui::Response {
    let resp = ui.interact(zone, id, Sense::click_and_drag());
    let key = id.with("grab");
    if let Some(h) = resp.hover_pos() {
        let g = ui.data(|d| d.get_temp::<Grab>(key)).unwrap_or_else(|| grab_at(&app.project, view, h.x, step));
        ui.ctx().set_cursor_icon(cursor(g));
    }
    let (shift, cmd) = ui.input(|i| (i.modifiers.shift, i.modifiers.command));
    if resp.drag_started() {
        let press = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()).unwrap_or(zone.center());
        let g = grab_at(&app.project, view, press.x, step);
        ui.data_mut(|d| d.insert_temp(key, g));
    }
    if resp.dragged() {
        if let (Some(g), Some(pp)) = (ui.data(|d| d.get_temp::<Grab>(key)), resp.interact_pointer_pos()) {
            drag_to(&mut app.project, g, view.tick(pp.x), step);
        }
    }
    if resp.drag_stopped() {
        ui.data_mut(|d| d.remove::<Grab>(key));
    }
    if resp.clicked() {
        if let Some(pp) = resp.interact_pointer_pos() {
            click(&mut app.project, view.tick(pp.x), shift, cmd, step);
        }
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::PPQ;

    fn proj() -> Project {
        let mut p = Project::default();
        let bar = p.ticks_per_bar();
        p.loop_start = 0;
        p.loop_end = bar * 4;
        p.loop_enabled = true;
        p
    }
    /// Battuta 1 a x 100, 50 pt per battuto (200 pt per battuta).
    fn view() -> View {
        View { left: 100.0, ppt: 50.0 / PPQ as f32, scroll: 0.0 }
    }

    #[test]
    fn parti_del_ciclo_sotto_il_puntatore() {
        let p = proj();
        let v = view();
        // Ciclo 1…5 = x 100…900.
        assert!(matches!(grab_at(&p, v, 104.0, Step::Bar), Grab::Left { .. }));
        assert!(matches!(grab_at(&p, v, 896.0, Step::Bar), Grab::Right { .. }));
        assert!(matches!(grab_at(&p, v, 500.0, Step::Bar), Grab::Move { .. }));
        let bar = p.ticks_per_bar();
        assert_eq!(grab_at(&p, v, 1310.0, Step::Bar), Grab::Create { anchor: bar * 6 });
        assert_eq!(cursor(grab_at(&p, v, 500.0, Step::Bar)), CursorIcon::Grab);
        assert_eq!(cursor(grab_at(&p, v, 104.0, Step::Bar)), CursorIcon::ResizeHorizontal);
    }

    #[test]
    fn sposta_ridimensiona_e_crea_il_ciclo() {
        let v = view();
        let mut p = proj();
        let bar = p.ticks_per_bar();
        // Sposta di due battute (400 pt) dal centro: la lunghezza resta 4 battute.
        let g = grab_at(&p, v, 500.0, Step::Bar);
        drag_to(&mut p, g, v.tick(910.0), Step::Bar);
        assert_eq!((p.loop_start, p.loop_end), (bar * 2, bar * 6));
        // Bordo destro alla battuta 9, poi il sinistro alla 4.
        let g = grab_at(&p, v, v.x((bar * 6) as f64) - 2.0, Step::Bar);
        drag_to(&mut p, g, (bar * 8) as f64 + 10.0, Step::Bar);
        assert_eq!(p.loop_end, bar * 8);
        let g = grab_at(&p, v, v.x((bar * 2) as f64) + 2.0, Step::Bar);
        drag_to(&mut p, g, (bar * 3) as f64, Step::Bar);
        assert_eq!((p.loop_start, p.loop_end), (bar * 3, bar * 8));
        // Il bordo non supera l'altro.
        let g = grab_at(&p, v, v.x((bar * 3) as f64) + 2.0, Step::Bar);
        drag_to(&mut p, g, (bar * 12) as f64, Step::Bar);
        assert_eq!(p.loop_start, bar * 3);
        // Nuovo ciclo trascinando fuori (verso sinistra): si accende da solo.
        p.loop_enabled = false;
        let g = grab_at(&p, v, v.x((bar * 12) as f64), Step::Bar);
        drag_to(&mut p, g, (bar * 10) as f64, Step::Bar);
        assert_eq!((p.loop_start, p.loop_end, p.loop_enabled), (bar * 10, bar * 12, true));
        // Spostare il ciclo spento non lo accende.
        p.loop_enabled = false;
        let g = grab_at(&p, v, v.x((bar * 11) as f64), Step::Bar);
        drag_to(&mut p, g, (bar * 12) as f64, Step::Bar);
        assert_eq!((p.loop_start, p.loop_end, p.loop_enabled), (bar * 11, bar * 13, false));
    }

    #[test]
    fn clic_maiusc_e_comando() {
        let mut p = proj();
        let bar = p.ticks_per_bar();
        click(&mut p, 10.0, false, false, Step::Bar);
        assert!(!p.loop_enabled);
        click(&mut p, 10.0, false, false, Step::Bar);
        assert!(p.loop_enabled);
        // Maiusc-clic: il bordo più vicino, anche a ciclo spento.
        p.loop_enabled = false;
        click(&mut p, (bar * 6) as f64, true, false, Step::Bar);
        assert_eq!((p.loop_start, p.loop_end, p.loop_enabled), (0, bar * 6, false));
        click(&mut p, (bar * 1) as f64, true, false, Step::Bar);
        assert_eq!((p.loop_start, p.loop_end), (bar, bar * 6));
        // Comando-clic: ciclo di salto.
        click(&mut p, (bar * 2) as f64, false, true, Step::Bar);
        assert!(p.skip_cycle);
    }
}
