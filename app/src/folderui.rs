//! Cartelle nell'area tracce (Funzioni > Cartella, apertura e chiusura dei livelli).

use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, Rect, Sense, Stroke, Ui};
use engine::lang::tx;

use crate::app::SonoraApp;
use crate::keys::Action as A;

pub fn handles(a: A) -> bool {
    matches!(a, A::PackFolder | A::UnpackFolderNew | A::UnpackFolderExisting | A::GoIntoFolder | A::GoOutOfFolder)
}

impl SonoraApp {
    /// Apre la cartella `rid` (doppio clic sulla regione cartella). Non è un passo di annulla.
    /// L'operazione avviene all'inizio del frame successivo: cambia l'elenco delle tracce.
    pub fn enter_folder(&mut self, rid: u64) -> bool {
        if !self.project.region(rid).is_some_and(|r| r.folder.is_some()) {
            return false;
        }
        self.folder_op = Some(Some(rid));
        true
    }

    /// Sale di un livello (pulsante Livello di visualizzazione, doppio clic sullo sfondo).
    pub fn leave_folder(&mut self) -> bool {
        if self.project.folder_stack.is_empty() {
            return false;
        }
        self.folder_op = Some(None);
        true
    }

    /// Esegue l'apertura o la chiusura richiesta (chiamata prima di disegnare l'interfaccia).
    pub fn apply_folder_op(&mut self) {
        match self.folder_op.take() {
            Some(Some(rid)) => {
                self.do_enter_folder(rid);
            }
            Some(None) => {
                self.do_leave_folder();
            }
            None => {}
        }
    }

    fn do_enter_folder(&mut self, rid: u64) -> bool {
        if !self.project.enter_folder(rid) {
            return false;
        }
        self.history_jump = true;
        self.clear_region_selection();
        self.selected_track = self.project.tracks.first().map(|t| t.id);
        true
    }

    fn do_leave_folder(&mut self) -> bool {
        let Some((t, r)) = self.project.folder_stack.last().map(|f| (f.track, f.region)) else {
            return false;
        };
        self.project.leave_folder();
        self.history_jump = true;
        self.select_region(t, r);
        self.selected_track = Some(t);
        true
    }

    pub fn run_folder(&mut self, a: A) {
        let sel = self.selected_region_ids();
        match a {
            A::PackFolder => {
                if sel.is_empty() {
                    // Cartella vuota sui locatori (o di 4 battute dal cursore).
                    let (s, e) = if self.project.loop_end > self.project.loop_start {
                        (self.project.loop_start, self.project.loop_end)
                    } else {
                        let s = self.project.snap_bar_floor(self.position().max(0.0) as u64);
                        (s, s + self.project.ticks_per_bar() * 4)
                    };
                    let (t, r) = self.project.pack_empty_folder(s, e - s);
                    self.select_region(t, r);
                } else if let Some((t, r)) = self.project.pack_folder(&sel) {
                    self.select_region(t, r);
                    self.selected_track = Some(t);
                }
            }
            A::UnpackFolderNew | A::UnpackFolderExisting => {
                let folders: Vec<u64> = sel.iter().copied().filter(|r| self.project.region(*r).is_some_and(|r| r.folder.is_some())).collect();
                if folders.is_empty() {
                    self.status = tx("Seleziona una cartella", "Select a folder").into();
                    return;
                }
                let mut out = Vec::new();
                for f in folders {
                    out.extend(self.project.unpack_folder(f, a == A::UnpackFolderExisting));
                }
                self.clear_region_selection();
                let ids: Vec<(u64, u64)> = out.iter().filter_map(|r| self.track_of_region(*r).map(|t| (t, *r))).collect();
                self.select_ids(ids);
            }
            A::GoIntoFolder => {
                let Some(&r) = sel.first() else { return };
                if self.project.region(r).is_some_and(|x| x.folder.is_some()) {
                    self.enter_folder(r);
                } else {
                    // Una regione MIDI si apre nel Piano Roll, come in Logic.
                    self.bottom = Some(crate::app::BottomTab::PianoRoll);
                }
            }
            A::GoOutOfFolder => {
                self.leave_folder();
            }
            _ => {}
        }
    }
}

/// Pulsante Livello di visualizzazione dell'area tracce: attivo dentro una cartella.
pub fn display_level_button(app: &mut SonoraApp, ui: &mut Ui) {
    let inside = app.project.folder_level() > 0;
    // Pulsante 33×20 come in Logic (PNG base_finestra_principale: 247…280 × 96…115, fondo
    // #4f4f4f, riga alta #535353, bordo #434343/#3d3d3d, raggio 5; freccia #848484 da spento).
    let full = ui.max_rect();
    let rect = Rect::from_min_size(pos2(full.left() + 1.0, full.center().y - 10.0), vec2(33.0, 20.0));
    let resp = ui.interact(rect, ui.id().with("display_level"), if inside { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let bg = if inside && resp.hovered() { Color32::from_gray(0x60) } else if inside { Color32::from_gray(0x58) } else { Color32::from_gray(0x4f) };
    p.rect_filled(rect, CornerRadius::same(5), bg);
    p.rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0, Color32::from_gray(0x41)), egui::StrokeKind::Outside);
    p.line_segment([pos2(rect.left() + 5.0, rect.top() + 0.5), pos2(rect.right() - 5.0, rect.top() + 0.5)], Stroke::new(1.0, Color32::from_gray(0x53)));
    let col = if inside { Color32::from_gray(225) } else { Color32::from_gray(0x84) };
    // Freccia verso l'alto con il gambo che in fondo gira a destra (livello superiore).
    let c = rect.center();
    let st = Stroke::new(1.5, col);
    let at = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    p.line_segment([at(-0.5, -4.5), at(-4.5, -0.5)], st);
    p.line_segment([at(-0.5, -4.5), at(3.5, -0.5)], st);
    p.add(egui::Shape::line(vec![at(-0.5, -4.5), at(-0.5, 4.0), at(0.2, 5.6), at(1.8, 6.4), at(4.5, 6.5)], st));
    let resp = resp.on_hover_text(if inside { tx("Esci dalla cartella", "Leave Folder") } else { tx("Livello di visualizzazione", "Display Level") });
    if resp.clicked() {
        app.leave_folder();
    }
}

/// Contenuto di una regione cartella: una striscia per traccia con le sue regioni.
pub fn paint_folder(p: &egui::Painter, r: &engine::Region, rect: Rect, head_h: f32) {
    let Some(f) = &r.folder else { return };
    // Icona cartella nell'intestazione.
    let ic = Rect::from_min_size(rect.min + vec2(4.0, 3.0), vec2(11.0, 8.0));
    let dark = Color32::from_rgb(0x15, 0x16, 0x18);
    p.rect_filled(Rect::from_min_size(ic.min, vec2(5.0, 2.5)), CornerRadius::same(1), dark);
    p.rect_filled(Rect::from_min_max(ic.min + vec2(0.0, 1.5), ic.max), CornerRadius::same(1), dark);
    let area = Rect::from_min_max(pos2(rect.left() + 1.0, rect.top() + head_h + 2.0), pos2(rect.right() - 1.0, rect.bottom() - 2.0));
    let n = f.lanes.len().max(1);
    if area.height() < 4.0 || area.width() < 3.0 {
        return;
    }
    let lh = area.height() / n as f32;
    let sx = rect.width() / r.length.max(1) as f32;
    let painter = p.with_clip_rect(area);
    for (i, l) in f.lanes.iter().enumerate() {
        let y0 = area.top() + i as f32 * lh;
        for x in &l.regions {
            let a = area.left() + x.start as f32 * sx;
            let b = (area.left() + x.end() as f32 * sx).max(a + 2.0);
            // Strisce sottili, centrate nella corsia, come le regioni in miniatura di Logic.
            let h = (lh - 2.0).clamp(2.0, 7.0);
            let yc = y0 + lh / 2.0;
            let rr = Rect::from_min_max(pos2(a, yc - h / 2.0), pos2(b - 1.0, yc + h / 2.0));
            painter.rect_filled(rr, CornerRadius::same(1), Color32::from_rgba_unmultiplied(20, 22, 26, if x.muted { 60 } else { 150 }));
        }
    }
}

/// Fine del trascinamento di `region` (con le altre regioni `ids`): se l'inizio cade dentro una
/// regione cartella della stessa traccia, le regioni entrano nella cartella. Una regione lasciata
/// su una traccia cartella fuori da ogni cartella torna sulla traccia di partenza.
pub fn drop_into_folder(app: &mut SonoraApp, region: u64, ids: &[u64]) -> bool {
    let origin = app.drag_origin_track.take();
    let Some(t) = app.track_of_region(region) else { return false };
    let Some(start) = app.project.region(region).map(|r| r.start) else { return false };
    let folder = app.project.track(t).and_then(|tr| tr.regions.iter().find(|f| f.folder.is_some() && !ids.contains(&f.id) && f.start <= start && start < f.end()).map(|f| f.id));
    match folder {
        Some(f) => {
            let lanes: Vec<(u64, u64)> = origin.map(|o| vec![(region, o)]).unwrap_or_default();
            app.project.add_to_folder_from(ids, &lanes, f);
            app.clear_region_selection();
            app.select_region(t, f);
            app.status = tx("Regioni aggiunte alla cartella", "Regions added to the folder").into();
            true
        }
        None => {
            if app.project.track(t).is_some_and(|tr| tr.folder) {
                if let Some(o) = origin.filter(|o| *o != t) {
                    for id in ids {
                        if let Some(src) = app.track_of_region(*id).filter(|s| *s == t) {
                            let _ = src;
                            let pos = app.project.track(t).and_then(|tr| tr.regions.iter().position(|r| r.id == *id));
                            if let Some(pos) = pos {
                                let r = app.project.track_mut(t).unwrap().regions.remove(pos);
                                if let Some(dst) = app.project.track_mut(o) {
                                    dst.regions.push(r);
                                }
                            }
                        }
                    }
                    app.select_region(o, region);
                }
            }
            false
        }
    }
}
