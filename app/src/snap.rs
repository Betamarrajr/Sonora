//! Allinea (Snap) come in Logic Pro: pulsante On/Off con il menu dei valori (Smart, Misura,
//! Battito, Divisione, Tick, Fotogrammi, Quarti di fotogramma, Campioni), allineamento assoluto o
//! relativo, guide di allineamento e i modificatori che scavalcano la griglia durante il
//! trascinamento (Control → Ctrl+Alt: passi di una divisione; Control-Shift → Ctrl+Alt+Shift:
//! tick). Il piano roll ha un Allinea separato con in più i valori di nota.

use eframe::egui;
use engine::{PPQ, Project};
use serde::{Deserialize, Serialize};

use engine::lang::tx;

/// Valore del menu Allinea.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum SnapValue {
    Smart,
    Bar,
    Beat,
    Division,
    Ticks,
    Frames,
    QuarterFrames,
    Samples,
    /// Valore di nota del piano roll: denominatore (1 = semibreve … 64) e terzina.
    Note(u32, bool),
}

impl SnapValue {
    /// Valori del menu dell'area tracce, nell'ordine di Logic.
    pub const TRACKS: [SnapValue; 8] = [
        SnapValue::Smart,
        SnapValue::Bar,
        SnapValue::Beat,
        SnapValue::Division,
        SnapValue::Ticks,
        SnapValue::Frames,
        SnapValue::QuarterFrames,
        SnapValue::Samples,
    ];
    /// Valori di nota del piano roll (da 1/1 a 1/64 terzina).
    pub const NOTES: [SnapValue; 14] = [
        SnapValue::Note(1, false),
        SnapValue::Note(2, false),
        SnapValue::Note(4, false),
        SnapValue::Note(8, false),
        SnapValue::Note(16, false),
        SnapValue::Note(32, false),
        SnapValue::Note(64, false),
        SnapValue::Note(2, true),
        SnapValue::Note(4, true),
        SnapValue::Note(8, true),
        SnapValue::Note(16, true),
        SnapValue::Note(32, true),
        SnapValue::Note(64, true),
        SnapValue::Note(128, true),
    ];

    pub fn label(self) -> String {
        match self {
            SnapValue::Smart => tx("Smart", "Smart").into(),
            SnapValue::Bar => tx("Misura", "Bar").into(),
            SnapValue::Beat => tx("Battito", "Beat").into(),
            SnapValue::Division => tx("Divisione", "Division").into(),
            SnapValue::Ticks => tx("Tick", "Ticks").into(),
            SnapValue::Frames => tx("Fotogrammi", "Frames").into(),
            SnapValue::QuarterFrames => tx("Quarti di fotogramma", "Quarter Frames").into(),
            SnapValue::Samples => tx("Campioni", "Samples").into(),
            SnapValue::Note(d, false) => engine::tf!("Nota da 1/{d}", "1/{d} Note"),
            SnapValue::Note(d, true) => engine::tf!("Terzina da 1/{d}", "1/{d} Triplet"),
        }
    }
}

/// Stato di Allinea (uno per l'area tracce, uno per il piano roll).
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Snap {
    /// Pulsante On/Off a sinistra del menu ("Allinea alla griglia", ⌘G in Logic → Ctrl+G).
    pub on: bool,
    pub value: SnapValue,
    /// "Allinea regioni a valore relativo" (altrimenti al valore assoluto, il default).
    pub relative: bool,
    /// "Guide di allineamento".
    pub guides: bool,
    /// "Allinea regioni audio su cui è applicato Flex al tempo forte": nello spostamento di una
    /// regione con Flex si allinea il primo marcatore Flex invece dell'inizio.
    pub flex_downbeat: bool,
    /// "Allinea composizione rapida con scorrimento".
    pub swipe: bool,
    /// "Allinea modifiche al passaggio dallo zero" (Ctrl+Alt+O).
    pub zero: bool,
    /// Allinea automazione: attivo, valore (0 = Automatico, altrimenti tick) e scarto in tick.
    pub auto_on: bool,
    pub auto_value: u64,
    pub auto_offset: i64,
}

impl Default for Snap {
    fn default() -> Self {
        Snap { on: true, value: SnapValue::Smart, relative: false, guides: true, flex_downbeat: false, swipe: true, zero: false, auto_on: true, auto_value: 0, auto_offset: 0 }
    }
}

/// Passo risolto per l'operazione in corso (dipende da valore, zoom e modificatori).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    /// Nessun aggancio (Allinea spento): risoluzione di un tick.
    Off,
    /// Misure (anche con metro variabile).
    Bar,
    /// Battiti della misura (segue il metro).
    Beat,
    /// Passo fisso in tick (può essere frazionario per fotogrammi e campioni).
    Ticks(f64),
}

/// Modificatori di Logic durante il trascinamento.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Override {
    None,
    /// Control (Ctrl+Alt in Sonora): passi di una divisione, più fini se lo zoom è alto.
    Fine,
    /// Control-Shift (Ctrl+Alt+Shift): tick (o campioni con molto zoom).
    Finest,
}

impl Override {
    pub fn from_modifiers(m: egui::Modifiers) -> Override {
        if m.ctrl && m.alt {
            if m.shift { Override::Finest } else { Override::Fine }
        } else {
            Override::None
        }
    }
}

/// Larghezza minima in pixel di un passo "comodo" (Smart e Control).
const MIN_PX: f64 = 9.0;

/// Durata della divisione del progetto (1/16 di default) in tick.
pub fn division_ticks(p: &Project) -> f64 {
    PPQ as f64 * 4.0 / p.division.max(1) as f64
}

/// Lunghezza di un fotogramma in tick al punto `t` (segue il tempo del progetto).
fn frame_ticks(p: &Project, t: f64, quarter: bool) -> f64 {
    let fps = p.frame_rate.max(1.0) as f64;
    let secs = 1.0 / fps / if quarter { 4.0 } else { 1.0 };
    let s0 = p.tick_to_seconds(t.max(0.0));
    (p.seconds_to_tick(s0 + secs) - t.max(0.0)).max(1.0)
}

impl Snap {
    /// Passo da usare: `ppt` = pixel per tick della vista, `t` = posizione di riferimento.
    pub fn resolve(&self, p: &Project, ppt: f32, t: f64, ov: Override) -> Step {
        let ppt = ppt.max(1e-6) as f64;
        match ov {
            Override::Finest => return Step::Off,
            Override::Fine => {
                // La divisione, ridotta della metà finché un passo è più largo del minimo.
                let mut d = division_ticks(p);
                while d / 2.0 >= 1.0 && d / 2.0 * ppt >= MIN_PX * 2.0 {
                    d /= 2.0;
                }
                return Step::Ticks(d.max(1.0));
            }
            Override::None => {}
        }
        if !self.on {
            return Step::Off;
        }
        match self.value {
            SnapValue::Smart => smart(p, ppt, t),
            SnapValue::Bar => Step::Bar,
            SnapValue::Beat => Step::Beat,
            SnapValue::Division => Step::Ticks(division_ticks(p)),
            SnapValue::Ticks | SnapValue::Samples => Step::Off,
            SnapValue::Frames => Step::Ticks(frame_ticks(p, t, false)),
            SnapValue::QuarterFrames => Step::Ticks(frame_ticks(p, t, true)),
            SnapValue::Note(d, trip) => {
                let base = PPQ as f64 * 4.0 / d.max(1) as f64;
                Step::Ticks(if trip { base * 2.0 / 3.0 } else { base })
            }
        }
    }

    /// Testo del menu quando Allinea è spento ("Non attivo") o il valore scelto.
    pub fn text(&self) -> String {
        if self.on { self.value.label() } else { tx("Non attivo", "Off").into() }
    }
}

/// Smart: misura, battito, divisione o sue frazioni secondo lo zoom.
fn smart(p: &Project, ppt: f64, t: f64) -> Step {
    let (beats, unit) = p.sig_at(t.max(0.0) as u64);
    let beat = PPQ as f64 * 4.0 / unit.max(1) as f64;
    let bar = beat * beats.max(1) as f64;
    if beat * ppt < MIN_PX {
        return Step::Bar;
    }
    let div = division_ticks(p).min(beat);
    if div * ppt < MIN_PX {
        return if bar * ppt < MIN_PX * 4.0 { Step::Bar } else { Step::Beat };
    }
    let mut d = div;
    while d / 2.0 >= 1.0 && d / 2.0 * ppt >= MIN_PX {
        d /= 2.0;
    }
    if d < 2.0 { Step::Off } else { Step::Ticks(d) }
}

/// Allinea una posizione assoluta (arrotonda al punto di griglia più vicino).
pub fn round(p: &Project, step: Step, t: f64) -> u64 {
    let t = t.max(0.0);
    match step {
        Step::Off => t.round() as u64,
        Step::Bar => p.snap_bar_round(t as u64),
        Step::Beat => {
            let b = p.bar_at(t as u64);
            let (_, unit) = p.sig_at(t as u64);
            let beat = PPQ as f64 * 4.0 / unit.max(1) as f64;
            let k = ((t - b.start as f64) / beat).round();
            (b.start as f64 + k * beat).round().min(b.end() as f64) as u64
        }
        Step::Ticks(g) => ((t / g).round() * g).round() as u64,
    }
}

/// Allinea per difetto (inizio del passo che contiene `t`).
pub fn floor(p: &Project, step: Step, t: f64) -> u64 {
    let t = t.max(0.0);
    match step {
        Step::Off => t.floor() as u64,
        Step::Bar => p.snap_bar_floor(t as u64),
        Step::Beat => {
            let b = p.bar_at(t as u64);
            let (_, unit) = p.sig_at(t as u64);
            let beat = PPQ as f64 * 4.0 / unit.max(1) as f64;
            let k = ((t - b.start as f64) / beat).floor();
            (b.start as f64 + k * beat) as u64
        }
        Step::Ticks(g) => ((t / g).floor() * g) as u64,
    }
}

/// Spostamento di un elemento che parte da `orig`: con l'allineamento assoluto la nuova
/// posizione va sulla griglia; con quello relativo si sposta di un numero intero di passi
/// mantenendo la distanza dalla griglia (es. 2.1.1.16 + un battito = 2.2.1.16).
pub fn moved(p: &Project, step: Step, relative: bool, orig: u64, raw: f64) -> u64 {
    if !relative || step == Step::Off {
        return round(p, step, raw);
    }
    let delta = raw - orig as f64;
    let g = match step {
        Step::Bar => p.bar_at(orig).len as f64,
        Step::Beat => PPQ as f64 * 4.0 / p.sig_at(orig).1.max(1) as f64,
        Step::Ticks(g) => g,
        Step::Off => 1.0,
    };
    let k = (delta / g).round();
    (orig as f64 + k * g).max(0.0).round() as u64
}

/// Lunghezza indicativa del passo (per durate minime e simili).
pub fn len(p: &Project, step: Step, t: u64) -> u64 {
    match step {
        Step::Off => 1,
        Step::Bar => p.bar_at(t).len,
        Step::Beat => PPQ * 4 / p.sig_at(t).1.max(1) as u64,
        Step::Ticks(g) => g.round().max(1.0) as u64,
    }
}

/// Voci del menu a comparsa Allinea (manuale: «Snap pop-up menu»), una sotto l'altra senza
/// sottomenu (l'unico sottomenu è «Allinea automazione», come nel manuale). Usate dal menu
/// Allinea della barra locale e dal menu «…» quando la barra è stretta.
pub fn menu_items(ui: &mut egui::Ui, snap: &mut Snap, values: &[SnapValue], tracks: bool) {
    if ui.add(crate::theme::selb(ui, snap.on, tx("Allinea alla griglia", "Snap to Grid")).shortcut_text("Ctrl+G")).clicked() {
        snap.on = !snap.on;
        ui.close();
    }
    ui.separator();
    for &v in values {
        if crate::theme::sel_label(ui, snap.on && snap.value == v, v.label()).clicked() {
            snap.value = v;
            snap.on = true;
            ui.close();
        }
    }
    ui.separator();
    let (abs, rel) = if tracks {
        (tx("Allinea regioni al valore assoluto", "Snap Regions to Absolute Value"), tx("Allinea regioni a valore relativo", "Snap Regions to Relative Value"))
    } else {
        (tx("Allinea note al valore assoluto", "Snap Notes to Absolute Value"), tx("Allinea note a valore relativo", "Snap Notes to Relative Value"))
    };
    if crate::theme::sel_label(ui, !snap.relative, abs).clicked() {
        snap.relative = false;
        ui.close();
    }
    if crate::theme::sel_label(ui, snap.relative, rel).clicked() {
        snap.relative = true;
        ui.close();
    }
    if tracks {
        ui.separator();
        if crate::theme::sel_label(ui, snap.flex_downbeat, tx("Allinea regioni audio su cui è applicato Flex al tempo forte", "Snap Flexed Audio Regions to Downbeat")).clicked() {
            snap.flex_downbeat = !snap.flex_downbeat;
            ui.close();
        }
        if crate::theme::sel_label(ui, snap.swipe, tx("Allinea composizione rapida con scorrimento", "Snap Quick Swipe Comping")).clicked() {
            snap.swipe = !snap.swipe;
            ui.close();
        }
        if ui.add(crate::theme::selb(ui, snap.zero, tx("Allinea modifiche al passaggio dallo zero", "Snap Edits to Zero Crossings")).shortcut_text("Ctrl+Alt+O")).clicked() {
            snap.zero = !snap.zero;
            ui.close();
        }
        ui.separator();
        crate::theme::menu_btn(ui, tx("Allinea automazione", "Snap Automation"), |ui| {
            if crate::theme::sel_label(ui, snap.auto_on, tx("Attivo", "Active")).clicked() {
                snap.auto_on = !snap.auto_on;
            }
            ui.separator();
            for (v, l) in auto_snap_values() {
                if crate::theme::sel_label(ui, snap.auto_value == v, l).clicked() {
                    snap.auto_value = v;
                    ui.close();
                }
            }
        });
        if ui.add(crate::theme::btnw(ui, tx("Scarto allineamento automazione…", "Automation Snap Offset…")).shortcut_text("Alt+A")).clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("auto_snap_offset_open"), true));
            ui.close();
        }
        ui.separator();
        if crate::theme::sel_label(ui, snap.guides, tx("Guide di allineamento", "Alignment Guides")).clicked() {
            snap.guides = !snap.guides;
            ui.close();
        }
    }
}

/// Voci del menu a comparsa Trascina (manuale: «Drag pop-up menu»).
pub fn drag_items(ui: &mut egui::Ui, mode: &mut crate::app::DragMode) {
    for m in crate::app::DragMode::ALL {
        if crate::theme::sel_label(ui, *mode == m, m.label()).clicked() {
            *mode = m;
            ui.close();
        }
    }
}

/// Valori di Allinea automazione: (tick, nome); 0 = Automatico (segue la griglia e lo zoom).
pub fn auto_snap_values() -> Vec<(u64, &'static str)> {
    use engine::PPQ;
    vec![
        (0, engine::lang::tx("Automatico", "Automatic")),
        (PPQ * 4, engine::lang::tx("Misura", "Bar")),
        (PPQ * 2, "1/2"),
        (PPQ, "1/4"),
        (PPQ / 2, "1/8"),
        (PPQ / 4, "1/16"),
        (PPQ / 8, "1/32"),
        (PPQ / 16, "1/64"),
        (PPQ * 4 / 3, "1/2 T"),
        (PPQ * 2 / 3, "1/4 T"),
        (PPQ / 3, "1/8 T"),
        (PPQ / 6, "1/16 T"),
    ]
}

/// Allinea un tick di automazione secondo Allinea automazione (con lo scarto).
pub fn snap_automation(s: &Snap, tick: f64, auto_step: u64) -> u64 {
    if !s.auto_on {
        return tick.max(0.0) as u64;
    }
    let g = if s.auto_value > 0 { s.auto_value } else { auto_step.max(1) } as f64;
    let off = s.auto_offset as f64;
    (((tick - off) / g).round() * g + off).max(0.0) as u64
}

/// Finestra Scarto allineamento automazione (in tick).
pub fn auto_offset_window(app: &mut crate::app::SonoraApp, ctx: &egui::Context) {
    let id = egui::Id::unique("auto_snap_offset_open");
    let open_flag: bool = ctx.data(|d| d.get_temp(id)).unwrap_or(false);
    if !open_flag {
        return;
    }
    let mut open = true;
    egui::Window::new(engine::lang::tx("Scarto allineamento automazione", "Automation Snap Offset")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(engine::lang::tx("Scarto:", "Offset:"));
            ui.add(egui::DragValue::new(&mut app.snap.auto_offset).range(-3840..=3840).suffix(engine::lang::tx(" tick", " ticks")));
        });
        if crate::theme::btn(ui, "OK").clicked() {
            ctx.data_mut(|d| d.insert_temp(id, false));
        }
    });
    if !open {
        ctx.data_mut(|d| d.insert_temp(id, false));
    }
}
