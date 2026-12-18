//! Finestra di avvio, come quella di Logic Pro: mentre Sonora carica, una finestra senza barra
//! del titolo con l'icona a sinistra, il nome e la versione a destra, una riga di stato che dice
//! cosa sta succedendo e il copyright in fondo. Si chiude quando compare "Scegli un progetto" o
//! la finestra principale. Lo stesso riquadro è la finestra "Informazioni su Sonora".

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, Align2, Color32, FontId, Rect, Shape, Stroke, pos2, vec2};
use engine::Project;
use engine::lang::tx;

use crate::app::SonoraApp;
use crate::audio::Audio;
use crate::midi::{MidiIn, MidiOut};
use crate::plugins::PluginHost;

pub const SIZE: [f32; 2] = [600.0, 340.0];
const BG: Color32 = Color32::from_rgb(0xe4, 0xe5, 0xe8);
const INK: Color32 = Color32::from_rgb(0x1d, 0x1d, 0x1f);
const DIM: Color32 = Color32::from_rgb(0x6e, 0x6e, 0x73);

/// Preparazione dell'app, un passo per fotogramma, così la finestra di avvio si aggiorna.
pub struct Boot {
    open: Option<PathBuf>,
    pub startup_chooser: bool,
    pub project: Project,
    pub path: Option<PathBuf>,
    pub status: String,
    pub audio: Option<Audio>,
    pub midi: Option<MidiIn>,
    pub midi_out: Option<MidiOut>,
    pub plugins: Option<PluginHost>,
    step: u8,
}

impl Boot {
    pub fn new(open: Option<PathBuf>) -> Boot {
        let startup_chooser = open.is_none();
        Boot {
            open,
            startup_chooser,
            project: { let mut p = Project { name: tx("Senza nome", "Untitled").into(), ..Project::default() }; crate::projmgmt::new_project_defaults(&mut p); p },
            path: None,
            status: tx("Pronto", "Ready").into(),
            audio: None,
            midi: None,
            midi_out: None,
            plugins: None,
            step: 0,
        }
    }

    /// Cosa si farà al prossimo passo (riga di stato), oppure None se è tutto pronto.
    pub fn next_label(&self) -> Option<String> {
        Some(match self.step {
            0 => tx("Caricamento delle impostazioni…", "Loading settings…").into(),
            1 => match &self.open {
                Some(p) => engine::tf!("Apertura del progetto “{}”…", "Opening project “{}”…", p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()),
                None => tx("Preparazione del progetto…", "Preparing the project…").into(),
            },
            2 => {
                let p = crate::settings::audio_prefs();
                let dev = p.asio.clone().or(p.output.clone()).filter(|s| !s.is_empty());
                match dev {
                    Some(d) => engine::tf!("Apertura del dispositivo audio “{d}”…", "Opening audio device “{d}”…"),
                    None => tx("Apertura del dispositivo audio…", "Opening the audio device…").into(),
                }
            }
            3 => tx("Ricerca delle porte MIDI di ingresso e uscita…", "Looking for MIDI input and output ports…").into(),
            4 => tx("Lettura dell’elenco dei plug-in VST3, VST2 e CLAP…", "Reading the VST3, VST2 and CLAP plug-in list…").into(),
            5 => {
                let names: Vec<String> = self.project_plugin_names();
                if names.is_empty() {
                    tx("Preparazione dell’interfaccia…", "Preparing the interface…").into()
                } else {
                    engine::tf!("Caricamento dei plug-in del progetto: {}…", "Loading the project’s plug-ins: {}…", names.join(", "))
                }
            }
            _ => return None,
        })
    }

    fn project_plugin_names(&self) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for t in &self.project.tracks {
            if let engine::Instrument::Plugin(p) = &t.instrument {
                v.push(p.name.clone());
            }
            v.extend(t.inserts.iter().map(|p| p.name.clone()));
        }
        v.extend(self.project.master_inserts.iter().map(|p| p.name.clone()));
        v.dedup();
        if v.len() > 4 {
            let n = v.len() - 3;
            v.truncate(3);
            v.push(engine::tf!("altri {n}", "{n} more"));
        }
        v
    }

    /// Esegue il passo successivo. Restituisce None quando l'app è pronta.
    pub fn step(&mut self) -> Option<()> {
        match self.step {
            0 => {
                // Impostazioni: lingua già letta; qui si leggono le altre (in cache per l'avvio).
                let _ = crate::settings::editing();
            }
            1 => {
                if let Some(p) = self.open.clone() {
                    self.project = Project::demo();
                    match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|s| Project::from_json(&s).map_err(|e| e.to_string())) {
                        Ok(pr) => {
                            self.project = pr;
                            self.path = Some(p);
                        }
                        Err(e) => self.status = engine::tf!("Impossibile aprire il file: {e}", "Couldn't open the file: {e}"),
                    }
                }
            }
            2 => {
                let audio = if crate::settings::prefs().audio_enabled { Audio::start(Arc::new(self.project.clone()), &crate::settings::audio_prefs()) } else { Audio::start_silent() };
                if let Some(e) = &audio.error {
                    self.status = engine::tf!("Audio non disponibile ({e}): il trasporto funziona senza suono", "Audio unavailable ({e}): the transport works without sound");
                }
                self.audio = Some(audio);
            }
            3 => {
                if let Some(a) = &self.audio {
                    let mut midi = MidiIn::new();
                    midi.connect(a.tx.clone());
                    let mut out = MidiOut::new();
                    out.connect(a.tx.clone());
                    self.midi = Some(midi);
                    self.midi_out = Some(out);
                }
            }
            4 => self.plugins = Some(PluginHost::new()),
            5 => {
                if let (Some(pl), Some(a)) = (self.plugins.as_mut(), self.audio.as_ref()) {
                    if let Some(msg) = pl.sync(&self.project, a) {
                        self.status = msg;
                    }
                }
            }
            _ => return None,
        }
        self.step += 1;
        (self.step <= 5).then_some(())
    }
}

/// Logo di Sonora (immagine fornita dall'utente, 256×256 RGBA).
pub const LOGO_256: &[u8] = include_bytes!("../assets/logo_256.rgba");
/// Logo piccolo per l'icona della finestra (64×64 RGBA).
pub const LOGO_64: &[u8] = include_bytes!("../assets/logo_64.rgba");

/// Icona della finestra e della barra delle applicazioni.
pub fn window_icon() -> std::sync::Arc<egui::IconData> {
    std::sync::Arc::new(egui::IconData { rgba: LOGO_64.to_vec(), width: 64, height: 64 })
}

/// Disegna il logo di Sonora nel rettangolo (texture caricata una volta sola).
pub fn paint_icon(p: &egui::Painter, rect: Rect) {
    let ctx = p.ctx();
    let id = egui::Id::new("sonora_logo_tex");
    let tex = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
        let t = ctx.load_texture("sonora_logo", egui::ColorImage::from_rgba_unmultiplied([256, 256], LOGO_256), egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, t.clone()));
        t
    });
    p.image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}

/// Riquadro della finestra di avvio (anche "Informazioni su Sonora").
pub fn card(ui: &mut egui::Ui, rect: Rect, status: &str) {
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 14.0, BG);
    p.rect_stroke(rect, 14.0, Stroke::new(1.0, Color32::from_gray(200)), egui::StrokeKind::Inside);
    let icon = Rect::from_center_size(pos2(rect.left() + 150.0, rect.top() + 150.0), vec2(190.0, 190.0));
    paint_icon(&p, icon);
    let x = rect.left() + 290.0;
    // Nome in grassetto (Inter SemiBold).
    p.text(pos2(x, rect.top() + 104.0), Align2::LEFT_CENTER, "Sonora", FontId::new(40.0, egui::FontFamily::Name("bold".into())), INK);
    p.text(pos2(x, rect.top() + 148.0), Align2::LEFT_CENTER, engine::tf!("Versione {}", "Version {}", env!("CARGO_PKG_VERSION")), FontId::proportional(15.0), DIM);
    // Riga di stato (troncata se troppo lunga).
    let max_w = rect.right() - x - 20.0;
    let width = |s: &str| ui.fonts_mut(|f| f.layout_no_wrap(s.to_string(), FontId::proportional(12.0), INK).size().x);
    let mut s = status.to_string();
    if width(&s) > max_w {
        let mut chars: Vec<char> = s.chars().collect();
        while chars.len() > 4 {
            chars.pop();
            let t: String = chars.iter().collect::<String>() + "…";
            if width(&t) <= max_w {
                s = t;
                break;
            }
        }
    }
    p.text(pos2(x, rect.top() + 214.0), Align2::LEFT_CENTER, s, FontId::proportional(12.0), INK);
    p.text(pos2(x, rect.bottom() - 46.0), Align2::LEFT_CENTER, tx("Copyright © 2025–2026 Betahouse Records.", "Copyright © 2025–2026 Betahouse Records."), FontId::proportional(10.5), DIM);
    p.text(pos2(x, rect.bottom() - 30.0), Align2::LEFT_CENTER, tx("Tutti i diritti riservati.", "All rights reserved."), FontId::proportional(10.5), DIM);
}

/// App eframe: prima la finestra di avvio, poi Sonora.
pub struct Launcher {
    boot: Option<Boot>,
    app: Option<SonoraApp>,
    label: String,
    frames: u32,
    target: [f32; 2],
}

impl Launcher {
    pub fn new(open: Option<PathBuf>, target: [f32; 2]) -> Launcher {
        let boot = Boot::new(open);
        let label = boot.next_label().unwrap_or_default();
        Launcher { boot: Some(boot), app: None, label, frames: 0, target }
    }
}

impl eframe::App for Launcher {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.app.is_some() { crate::theme::PANEL.to_normalized_gamma_f32() } else { [0.0, 0.0, 0.0, 0.0] }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if let Some(app) = self.app.as_mut() {
            app.ui(ui, frame);
            return;
        }
        let ctx = ui.ctx().clone();
        if self.frames == 0 {
            if let Some(cmd) = egui::ViewportCommand::center_on_screen(&ctx) {
                ctx.send_viewport_cmd(cmd);
            }
        }
        self.frames += 1;
        egui::CentralPanel::default().frame(egui::Frame::new()).show_inside(ui, |ui| {
            let rect = ui.max_rect();
            card(ui, rect, &self.label);
        });
        // Il primo fotogramma mostra la finestra; poi un passo per fotogramma.
        // SONORA_SPLASH_HOLD=ms: rallenta i passi (per vedere la finestra di avvio).
        let hold = std::env::var("SONORA_SPLASH_HOLD").ok().and_then(|v| v.parse::<u64>().ok());
        if let Some(ms) = hold {
            std::thread::sleep(std::time::Duration::from_millis(ms));
        }
        if self.frames >= 2 {
            if let Some(b) = self.boot.as_mut() {
                if b.step().is_some() {
                    self.label = b.next_label().unwrap_or_default();
                } else {
                    let b = self.boot.take().unwrap();
                    let mut app = SonoraApp::from_boot(b);
                    crate::liveloops::migrate(&mut app);
                    self.app = Some(app);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(true));
                    // La trasparenza serviva solo agli angoli arrotondati della finestra di avvio: su
                    // Windows (OpenGL) una finestra trasparente può mostrare resti del fotogramma precedente.
                    ctx.send_viewport_cmd(egui::ViewportCommand::Transparent(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(900.0, 560.0)));
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(self.target[0], self.target[1])));
                    // Centrata con la nuova dimensione (center_on_screen userebbe ancora quella
                    // della finestra di avvio).
                    if let Some(m) = ctx.input(|i| i.viewport().monitor_size) {
                        let pos = ((m - egui::vec2(self.target[0], self.target[1] + 30.0)) * 0.5).max(egui::Vec2::ZERO);
                        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos.to_pos2()));
                    }
                }
            }
        }
        ctx.request_repaint();
    }
}

/// Sonora ▸ Informazioni su Sonora: lo stesso riquadro, chiuso con un clic o Esc.
pub fn about_window(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.splash_about {
        return;
    }
    let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    egui::Modal::new(egui::Id::unique("about_sonora")).frame(egui::Frame::new()).show(ctx, |ui| {
        let (rect, resp) = ui.allocate_exact_size(vec2(SIZE[0], SIZE[1]), egui::Sense::click());
        card(ui, rect, &engine::tf!("Motore audio: {} · {} Hz", "Audio engine: {} · {} Hz", app.audio.device_name, app.audio.sample_rate));
        if resp.clicked() {
            close = true;
        }
    });
    if close {
        app.splash_about = false;
    }
}
