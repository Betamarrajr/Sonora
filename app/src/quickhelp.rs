//! Aiuto rapido come in Logic Pro: si attiva con il pulsante ? della barra di controllo (o
//! Aiuto > Aiuto rapido) e descrive l'elemento sotto il puntatore. Tre modi di visualizzazione
//! (clic destro sul pulsante ?): Pannello inspector, Finestra fluttuante, Fumetti nella posizione
//! del puntatore. Nel modo a fumetti, con il puntatore sul pulsante ?, compaiono i "consigli"
//! sulle aree principali della finestra.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use engine::lang::tx;

use crate::app::SonoraApp;
use crate::theme;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Inspector,
    Floating,
    Balloons,
}

#[derive(Default)]
pub struct QuickHelp {
    pub on: bool,
    pub mode: Option<Mode>,
    /// Elemento sotto il puntatore in questo fotogramma.
    item: Option<&'static str>,
    /// Aree registrate in questo fotogramma (rettangolo, chiave).
    areas: Vec<(Rect, &'static str)>,
    /// Ultimo elemento descritto (resta visibile finché il puntatore non va su un altro).
    pub shown: Option<&'static str>,
    /// Puntatore sul pulsante ? (consigli nel modo a fumetti).
    pub over_button: bool,
    /// Posizione del pulsante ? nel fotogramma.
    pub button_rect: Option<Rect>,
    /// Posizione da dare una volta alla finestra fluttuante (pannello trascinato fuori
    /// dall'Inspector per la barra del titolo, come in Logic).
    pub float_at: Option<Pos2>,
}

impl QuickHelp {
    pub fn mode(&self) -> Mode {
        self.mode.unwrap_or(Mode::Inspector)
    }
}

/// Testo: (titolo, descrizione) per ogni elemento.
pub fn text(key: &str) -> Option<(&'static str, &'static str)> {
    Some(match key {
        "qh_button" => (
            tx("Pulsante Aiuto rapido", "Quick Help button"),
            tx(
                "Mostra o nasconde l'aiuto rapido. Con il puntatore su questo pulsante, nel modo a fumetti, compaiono i consigli sulle aree principali.",
                "Shows or hides Quick Help. When the pointer is over this button in balloon mode, Coaching Tips for the main areas are shown.",
            ),
        ),
        "library_btn" => (tx("Pulsante Libreria", "Library button"), tx("Mostra o nasconde la Libreria (Y), da cui si scelgono le patch per la traccia selezionata.", "Shows or hides the Library (Y), where you choose patches for the selected track.")),
        "inspector_btn" => (tx("Pulsante Inspector", "Inspector button"), tx("Mostra o nasconde l'Inspector (I) con le impostazioni della traccia e della regione selezionate.", "Shows or hides the Inspector (I) with the settings of the selected track and region.")),
        "editor_btn" => (tx("Pulsante Editor", "Editors button"), tx("Mostra o nasconde l'area degli editor (E): Piano roll e gli altri editor.", "Shows or hides the Editors area (E): the Piano Roll and the other editors.")),
        "mixer_btn" => (tx("Pulsante Mixer", "Mixer button"), tx("Mostra o nasconde il Mixer (X) sotto l'area tracce.", "Shows or hides the Mixer (X) below the Tracks area.")),
        "transport" => (
            tx("Controlli di riproduzione", "Transport"),
            tx(
                "Usa questi comandi per controllare la riproduzione e impostare la posizione della testina di riproduzione, avviare e interrompere la registrazione e controllare l'area di ciclo.",
                "Use these controls to control playback, set the playhead position, start and stop recording, and control the cycle area.",
            ),
        ),
        "stop" => (tx("Pulsante Interrompi", "Stop button"), tx("Interrompe la riproduzione o la registrazione. Clic destro: opzioni del pulsante Interrompi.", "Stops playback or recording. Right-click: Stop button options.")),
        "play" => (tx("Pulsante Riproduci", "Play button"), tx("Avvia la riproduzione (Spazio). Clic destro: opzioni del pulsante Riproduci.", "Starts playback (Space bar). Right-click: Play button options.")),
        "record" => (tx("Pulsante Registra", "Record button"), tx("Avvia la registrazione sulle tracce abilitate (R). Clic destro: opzioni del pulsante Registra.", "Starts recording on the record-enabled tracks (R). Right-click: Record button options.")),
        "cycle" => (tx("Pulsante Ciclo", "Cycle button"), tx("Attiva il ciclo (C): la riproduzione ripete l'area tra i localizzatori. Clic destro: opzioni del ciclo.", "Turns on Cycle mode (C): playback repeats the area between the locators. Right-click: cycle options.")),
        "lcd" => (
            "LCD",
            tx(
                "Mostra la posizione della testina di riproduzione insieme a ritmo, tonalità, metro del progetto e altre informazioni.",
                "Shows the playhead position along with the project tempo, key, time signature and other information.",
            ),
        ),
        "metronome" => (tx("Pulsante Metronomo", "Metronome button"), tx("Attiva il clic del metronomo (K).", "Turns on the metronome click (K).")),
        "count_in" => (tx("Pulsante Conteggio", "Count-in button"), tx("Attiva il pre-conteggio prima della registrazione.", "Turns on the count-in before recording.")),
        "inspector" => (tx("Inspector", "Inspector"), tx("Mostra le impostazioni per la traccia o la regione selezionata.", "Shows the settings for the selected track or region.")),
        "library" => (tx("Libreria", "Library"), tx("Scegli le patch (strumenti ed effetti) per la traccia selezionata e salva le tue.", "Choose patches (instruments and effects) for the selected track and save your own.")),
        "tracks" => (tx("Area tracce", "Tracks area"), tx("Disponi qui registrazioni, loop e altri file multimediali per creare il tuo brano.", "Arrange recordings, loops and other media here to create your song.")),
        "track_header" => (
            tx("Intestazione traccia", "Track header"),
            tx("Nome, icona e controlli della traccia (mute, solo, registrazione, monitoraggio, volume, pan). Clic destro: menu della traccia.", "Track name, icon and controls (mute, solo, record, monitoring, volume, pan). Right-click: track menu."),
        ),
        "left_tool" => (tx("Menu strumento clic sinistro", "Left-click Tool menu"), tx("Strumento usato con il clic sinistro (T apre il menu degli strumenti).", "Tool used for left-clicks (T opens the Tool menu).")),
        "cmd_tool" => (tx("Menu strumento Ctrl+clic", "Command-click Tool menu"), tx("Strumento usato tenendo premuto Ctrl mentre si fa clic.", "Tool used while holding Command (Ctrl) as you click.")),
        "snap" => (
            tx("Allinea", "Snap"),
            tx(
                "Sceglie il passo a cui si agganciano spostamenti e modifiche. Il pulsante a sinistra attiva o disattiva l'allineamento (Ctrl+G). Durante il trascinamento: Ctrl+Alt per passi più fini, Ctrl+Alt+Shift per i tick.",
                "Sets the increment that moves and edits snap to. The button on the left turns snapping on or off (Command-G). While dragging: Control for finer steps, Control-Shift for ticks.",
            ),
        ),
        "drag_mode" => (tx("Trascina", "Drag"), tx("Cosa succede quando una regione ne copre un'altra: sovrapposizione, nessuna sovrapposizione, dissolvenza incrociata o ridistribuzione.", "What happens when a region covers another one: overlap, no overlap, crossfade or shuffle.")),
        "mixer" => (tx("Mixer", "Mixer"), tx("Channel strip delle tracce: plug-in, mandate, uscite, pan e volume.", "Channel strips of the tracks: plug-ins, sends, outputs, pan and volume.")),
        "piano" => (tx("Piano roll", "Piano Roll"), tx("Mostra le note della regione MIDI selezionata come barre su una griglia: si possono creare, spostare e modificare.", "Shows the notes of the selected MIDI region as bars on a grid: create, move and edit them here.")),
        "smart" => (tx("Smart Control", "Smart Controls"), tx("Comandi principali dello strumento e degli effetti della traccia selezionata.", "The main controls of the selected track's instrument and effects.")),
        "browser" => (tx("Browser", "Browsers"), tx("File audio del progetto e del computer da trascinare nell'area tracce.", "Project and computer audio files to drag into the Tracks area.")),
        "list_editors" => (tx("Editor elenchi", "List Editors"), tx("Eventi, marcatori, ritmo e metri del progetto in forma di elenco.", "Events, markers, tempo and signatures of the project as lists.")),
        "note_pad" => (tx("Blocco note", "Note Pad"), tx("Note di testo del progetto e della traccia selezionata.", "Text notes for the project and the selected track.")),
        _ => return None,
    })
}

impl SonoraApp {
    /// Registra un elemento: se è sotto il puntatore diventa quello descritto.
    pub fn qh_item(&mut self, resp: &egui::Response, key: &'static str) {
        if self.qh.on && resp.hovered() {
            self.qh.item = Some(key);
        }
    }

    /// Registra un'area (descritta quando nessun elemento più specifico è sotto il puntatore).
    pub fn qh_area(&mut self, rect: Rect, key: &'static str) {
        self.kf_areas.push((rect, key));
        if self.qh.on {
            self.qh.areas.push((rect, key));
        }
    }

    /// Fine del fotogramma: sceglie il testo e lo disegna nel modo scelto.
    pub fn qh_finish(&mut self, ctx: &egui::Context) {
        let item = self.qh.item.take();
        let areas = std::mem::take(&mut self.qh.areas);
        if !self.qh.on {
            return;
        }
        let pointer = ctx.pointer_latest_pos();
        let over = item.or_else(|| {
            let p = pointer?;
            areas.iter().filter(|(r, _)| r.contains(p)).min_by(|a, b| a.0.area().total_cmp(&b.0.area())).map(|a| a.1)
        });
        if over.is_some() {
            self.qh.shown = over;
        }
        match self.qh.mode() {
            Mode::Inspector if self.show_inspector => {}
            Mode::Inspector | Mode::Floating => {
                let mut open = true;
                let mut w = egui::Window::new(tx("Aiuto rapido", "Quick Help")).id(egui::Id::unique("quick_help_window")).open(&mut open).resizable(false).default_width(300.0).default_pos(pos2(280.0, 200.0));
                if let Some(p) = self.qh.float_at.take() {
                    w = w.current_pos(p);
                }
                w.show(ctx, |ui| {
                    body(ui, self.qh.shown);
                });
                if !open {
                    self.qh.on = false;
                }
            }
            Mode::Balloons => {
                // I consigli sulle aree compaiono solo con il puntatore proprio sul pulsante ?.
                let on_button = self.qh.over_button && pointer.is_some_and(|p| self.qh.button_rect.is_some_and(|r| r.contains(p)));
                let mut placed: Vec<Rect> = Vec::new();
                if on_button {
                    if let Some((t, b)) = text("qh_button") {
                        let r = self.qh.button_rect.unwrap_or(Rect::NOTHING);
                        balloon(ctx, pos2(r.center().x, r.bottom() + 40.0), t, b, &mut placed);
                    }
                    for (r, k) in &areas {
                        if matches!(*k, "transport" | "lcd" | "inspector" | "tracks") {
                            if let Some((t, b)) = text(k) {
                                // Le aree in alto (barra di controllo) hanno il fumetto subito sotto.
                                let at = if r.top() < 120.0 { pos2(r.center().x, r.bottom() + 45.0) } else { r.center() };
                                balloon(ctx, at, t, b, &mut placed);
                            }
                        }
                    }
                } else if let (Some(k), Some(p)) = (over, pointer) {
                    if let Some((t, b)) = text(k) {
                        balloon(ctx, p + vec2(0.0, 60.0), t, b, &mut placed);
                    }
                }
            }
        }
        self.qh.over_button = false;
    }
}

/// Testo dell'aiuto rapido (pannello dell'inspector e finestra fluttuante).
pub fn body(ui: &mut egui::Ui, key: Option<&'static str>) {
    match key.and_then(text) {
        Some((t, b)) => {
            ui.label(egui::RichText::new(t).strong());
            ui.label(b);
            ui.label(egui::RichText::new(tx("Premi F1 per scoprire di più.", "Press F1 to learn more.")).strong());
        }
        None => {
            ui.label(egui::RichText::new(tx("L'aiuto rapido ti dà il benvenuto", "Welcome to Quick Help")).strong());
            ui.label(tx(
                "Sposta il puntatore su un elemento per visualizzarne il nome e la funzione. Per mostrare o nascondere l'aiuto rapido, scegli Aiuto > Aiuto rapido o fai clic sul pulsante ? nella barra di controllo.",
                "Move the pointer over an element to see its name and function. To show or hide Quick Help, choose Help > Quick Help or click the ? button in the control bar.",
            ));
        }
    }
}

/// Altezza del pannello Aiuto rapido nell'Inspector (barra del titolo + testo): fissa, così le
/// righe sotto non saltano quando cambia il testo.
pub const PANE_TITLE_H: f32 = 20.0;
pub const PANE_H: f32 = 150.0;

/// Pannello «Aiuto rapido» in cima all'Inspector (Logic: «An area at the top of the inspector»),
/// sopra la riga Regione, che spinge in basso. Trascinando la barra del titolo fuori
/// dall'Inspector il pannello diventa la finestra fluttuante (manuale, «Quick Help»).
pub fn inspector_section(app: &mut SonoraApp, ui: &mut egui::Ui) {
    if !app.qh.on || app.qh.mode() != Mode::Inspector {
        return;
    }
    let w = ui.available_width();
    ui.spacing_mut().item_spacing.y = 0.0;
    let (rect, _) = ui.allocate_exact_size(vec2(w, PANE_H), egui::Sense::hover());
    let title = Rect::from_min_size(rect.min, vec2(w, PANE_TITLE_H));
    let p = ui.painter();
    p.rect_filled(rect, 0.0, Color32::from_gray(0x2f));
    p.rect_filled(title, 0.0, Color32::from_gray(0x3c));
    p.text(title.center(), Align2::CENTER_CENTER, tx("Aiuto rapido", "Quick Help"), FontId::proportional(11.0), Color32::from_gray(0xd0));
    p.line_segment([pos2(rect.left(), rect.bottom() - 0.5), pos2(rect.right(), rect.bottom() - 0.5)], Stroke::new(1.0, Color32::BLACK));
    let tr = ui.interact(title, egui::Id::new("qh_pane_title"), egui::Sense::drag());
    if tr.dragged() {
        if let Some(pp) = tr.interact_pointer_pos() {
            // Anteprima: riquadro che segue il puntatore.
            let ghost = Rect::from_min_size(pp - vec2(w / 2.0, PANE_TITLE_H / 2.0), vec2(w, PANE_H));
            ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("qh_ghost"))).rect_stroke(ghost, 3.0, Stroke::new(1.0, Color32::from_gray(0xc0)), StrokeKind::Inside);
        }
    }
    if tr.drag_stopped() {
        if let Some(pp) = ui.ctx().pointer_latest_pos() {
            if pane_drop_detaches(rect, pp) {
                app.qh.mode = Some(Mode::Floating);
                app.qh.float_at = Some(pp - vec2(w / 2.0, PANE_TITLE_H / 2.0));
            }
        }
    }
    let body_r = Rect::from_min_max(pos2(rect.left() + 8.0, title.bottom() + 6.0), pos2(rect.right() - 8.0, rect.bottom() - 4.0));
    let mut bu = ui.new_child(egui::UiBuilder::new().max_rect(body_r).layout(egui::Layout::top_down(egui::Align::Min)));
    bu.set_clip_rect(body_r.intersect(ui.clip_rect()));
    bu.style_mut().override_text_style = Some(egui::TextStyle::Small);
    bu.spacing_mut().item_spacing.y = 4.0;
    body(&mut bu, app.qh.shown);
}

/// Il pannello trascinato fuori dall'Inspector (puntatore rilasciato fuori dal suo rettangolo,
/// a destra o in basso) diventa la finestra fluttuante.
pub fn pane_drop_detaches(pane: Rect, drop: Pos2) -> bool {
    drop.x > pane.right() + 4.0 || drop.y > pane.bottom() + 4.0 || drop.x < pane.left() - 4.0
}

/// Fumetto giallo con titolo in grassetto, centrato su `at`.
fn balloon(ctx: &egui::Context, at: Pos2, title: &str, body: &str, placed: &mut Vec<Rect>) {
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique(("qh_balloon", title))));
    let w = 240.0;
    let font = FontId::proportional(12.0);
    let galley = ctx.fonts_mut(|f| f.layout(body.to_string(), font.clone(), Color32::BLACK, w - 16.0));
    let h = galley.size().y + 30.0;
    let screen = ctx.content_rect();
    let fit = |r: Rect| r.translate(vec2((screen.left() + 4.0 - r.left()).max(0.0) + (screen.right() - 4.0 - r.right()).min(0.0), (screen.top() + 4.0 - r.top()).max(0.0) + (screen.bottom() - 4.0 - r.bottom()).min(0.0)));
    let mut rect = fit(Rect::from_center_size(at, vec2(w, h)));
    // I fumetti non si sovrappongono: se uno è già occupato, il nuovo scende sotto.
    for _ in 0..20 {
        match placed.iter().find(|o| o.expand(4.0).intersects(rect)) {
            Some(o) => rect = fit(rect.translate(vec2(0.0, o.bottom() + 8.0 - rect.top()))),
            None => break,
        }
    }
    placed.push(rect);
    p.rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(0xfb, 0xe9, 0x6a));
    p.rect_stroke(rect, CornerRadius::same(3), Stroke::new(1.0, Color32::from_rgb(0xc8, 0xa8, 0x20)), StrokeKind::Inside);
    p.text(pos2(rect.center().x, rect.top() + 12.0), Align2::CENTER_CENTER, title, FontId::proportional(12.5), Color32::BLACK);
    p.galley(pos2(rect.left() + 8.0, rect.top() + 22.0), galley, Color32::BLACK);
    let _ = theme::TEXT;
}

/// Pulsante ? della barra di controllo con il menu dei modi (clic destro).
pub fn button(app: &mut SonoraApp, ui: &mut egui::Ui) {
    let on = app.qh.on;
    let r = ui
        .add(egui::Button::new(egui::RichText::new("?").strong().color(if on { Color32::BLACK } else { theme::TEXT })).fill(if on { Color32::from_rgb(0xe8, 0xb8, 0x30) } else { Color32::from_gray(60) }).corner_radius(10.0).min_size(vec2(22.0, 20.0)))
        .on_hover_text(tx("Aiuto rapido (Shift+?)", "Quick Help (Shift-?)"));
    if r.clicked() {
        app.qh.on = !app.qh.on;
    }
    app.qh.button_rect = Some(r.rect);
    if r.hovered() {
        app.qh.over_button = true;
    }
    app.qh_item(&r, "qh_button");
    r.context_menu(|ui| mode_menu(app, ui));
}

/// Menu del pulsante ? (modi di visualizzazione dell'Aiuto rapido).
pub fn mode_menu(app: &mut SonoraApp, ui: &mut egui::Ui) {
    let m = app.qh.mode();
    for (mode, l) in [(Mode::Inspector, tx("Pannello inspector", "Inspector Pane")), (Mode::Floating, tx("Finestra fluttuante", "Floating Window")), (Mode::Balloons, tx("Fumetti nella posizione del puntatore", "Bubbles at Pointer Location"))] {
        if crate::theme::sel_label(ui, m == mode, l).clicked() {
            app.qh.mode = Some(mode);
            app.qh.on = true;
            ui.close();
        }
    }
}

/// "Scopri di più" (F1): apre la guida di Sonora (README accanto al programma).
pub fn open_guide() {
    let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) else { return };
    let lang_en = engine::lang::tx("it", "en") == "en";
    let file = [if lang_en { "README.en.md" } else { "README.md" }, "README.md"].into_iter().map(|f| dir.join(f)).find(|p| p.exists());
    let Some(file) = file else { return };
    #[cfg(windows)]
    let _ = std::process::Command::new("cmd").args(["/C", "start", ""]).arg(&file).spawn();
    #[cfg(not(windows))]
    let _ = std::process::Command::new("xdg-open").arg(&file).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pannello_trascinato_fuori_diventa_finestra() {
        let pane = Rect::from_min_size(pos2(0.0, 87.0), vec2(235.0, PANE_H));
        assert!(!pane_drop_detaches(pane, pos2(100.0, 100.0)));
        assert!(pane_drop_detaches(pane, pos2(600.0, 120.0)));
        assert!(pane_drop_detaches(pane, pos2(100.0, 600.0)));
    }
}
