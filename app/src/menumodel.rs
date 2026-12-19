//! Costruttore dei menu: lo stesso codice disegna il menu con egui oppure ne registra l'albero
//! (titolo, attiva/disattiva, spunta, scorciatoia, sottomenu) senza interfaccia, per i test di
//! parità con i menu di Logic Pro registrati nell'audit (ax/menu/*.json).

use eframe::egui::{self, Ui};

use crate::app::SonoraApp;

/// Barra dei menu principale (macOS moderno): carattere da 13 pt, margine di 10 pt per lato.
pub const BAR_FONT: f32 = 13.0;
pub const BAR_PAD: f32 = 10.0;
/// Pillola del titolo aperto: grigio chiaro semitrasparente (sul fondo #a5a5a5 dà circa #c3c3c3),
/// alta 20 pt nella barra da 24, estremità tonde.
pub const BAR_PILL: egui::Color32 = egui::Color32::from_rgba_premultiplied(64, 64, 64, 64);
pub const BAR_PILL_H: f32 = 20.0;
pub const BAR_PILL_R: f32 = 10.0;

/// Stile dei titoli della barra: testo scuro in tutti gli stati, nessun fondo (la pillola si
/// disegna a parte solo sul menu aperto).
pub fn bar_title_style(s: &mut egui::Style) {
    s.spacing.button_padding = egui::vec2(BAR_PAD, 0.0);
    s.spacing.item_spacing.x = 0.0;
    // Titolo alto quanto la barra (24 pt): testo e pillola centrati in verticale.
    s.spacing.interact_size.y = 24.0;
    s.override_font_id = Some(egui::FontId::proportional(BAR_FONT));
    let v = &mut s.visuals.widgets;
    for w in [&mut v.inactive, &mut v.hovered, &mut v.active, &mut v.open] {
        w.weak_bg_fill = egui::Color32::TRANSPARENT;
        w.bg_fill = egui::Color32::TRANSPARENT;
        w.bg_stroke = egui::Stroke::NONE;
        w.fg_stroke = egui::Stroke::new(1.0, crate::theme::MENU_BAR_FG);
        w.expansion = 0.0;
    }
}

/// Rettangolo della pillola dietro al titolo aperto (centrato in verticale sul titolo).
pub fn bar_pill_rect(title: egui::Rect) -> egui::Rect {
    egui::Rect::from_center_size(title.center(), egui::vec2(title.width(), BAR_PILL_H))
}
use crate::keys::Action as A;

/// Una voce registrata.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    pub title: String,
    pub enabled: bool,
    pub mark: bool,
    /// Scorciatoia come la mostra Sonora («Ctrl+Shift+N»), vuota se non c'è.
    pub sc: String,
    pub sep: bool,
    pub sub: Option<Vec<Node>>,
}

/// Disegna (con `ui`) o registra (senza) le voci di un menu.
pub struct Mb<'a> {
    ui: Option<&'a mut Ui>,
    pub rec: Vec<Node>,
    /// Livello della barra dei menu (titoli): il titolo del menu aperto resta evidenziato.
    bar: bool,
    /// Modo tastiera: scorciatoia premuta («Ctrl+Alt+T»). La voce attiva che la mostra (non
    /// legata a un comando di Sonora, che passa dalla mappa dei tasti) risponde come se scelta.
    key: Option<String>,
    kctx: Option<egui::Context>,
    /// Vero se una voce ha risposto alla scorciatoia.
    pub hit: bool,
    in_cmd: bool,
    /// Modo scelta (test): percorso della voce da scegliere («Riproduzione», «Muto»).
    pick: Option<Vec<String>>,
}

impl<'a> Mb<'a> {
    pub fn ui(ui: &'a mut Ui) -> Self {
        Mb { ui: Some(ui), rec: Vec::new(), bar: false, key: None, kctx: None, hit: false, in_cmd: false, pick: None }
    }

    /// Titoli della barra dei menu principale.
    pub fn bar(ui: &'a mut Ui) -> Self {
        Mb { ui: Some(ui), rec: Vec::new(), bar: true, key: None, kctx: None, hit: false, in_cmd: false, pick: None }
    }

    pub fn rec() -> Mb<'static> {
        Mb { ui: None, rec: Vec::new(), bar: false, key: None, kctx: None, hit: false, in_cmd: false, pick: None }
    }

    /// Modo tastiera: esegue la voce che mostra la scorciatoia `key` (vedi `key_fired`).
    pub fn key(key: String, ctx: egui::Context) -> Mb<'static> {
        Mb { ui: None, rec: Vec::new(), bar: false, key: Some(key), kctx: Some(ctx), hit: false, in_cmd: false, pick: None }
    }

    /// Modo scelta (test): sceglie la voce al percorso indicato, come un clic nel menu.
    pub fn pick(path: &[&str]) -> Mb<'static> {
        let mut m = Mb::rec();
        m.pick = Some(path.iter().map(|x| x.to_string()).collect());
        m
    }

    pub fn ctx(&self) -> egui::Context {
        self.ui.as_ref().map(|u| u.ctx().clone()).or_else(|| self.kctx.clone()).unwrap_or_default()
    }

    /// Modificatori premuti (solo disegnando).
    pub fn mods(&self) -> egui::Modifiers {
        self.ui.as_ref().map(|u| u.input(|i| i.modifiers)).unwrap_or_default()
    }

    pub fn sep(&mut self) {
        match &mut self.ui {
            Some(ui) => {
                ui.separator();
            }
            None => self.rec.push(Node { sep: true, ..Default::default() }),
        }
    }

    /// Voce: true se scelta (il menu si chiude).
    pub fn item(&mut self, en: bool, label: &str, sc: &str) -> bool {
        self.entry(en, None, label, sc)
    }

    /// Voce con segno di spunta.
    pub fn check(&mut self, en: bool, on: bool, label: &str, sc: &str) -> bool {
        self.entry(en, Some(on), label, sc)
    }

    /// Voce con una scorciatoia che Logic 13 non mostra più nel menu ma ha ancora fra i comandi da
    /// tastiera (ref/key_commands_IT.txt): il menu non la mostra, il tasto la esegue.
    pub fn item_hidden_sc(&mut self, en: bool, label: &str, sc: &str) -> bool {
        let sc = if self.key.is_some() { sc } else { "" };
        self.entry(en, None, label, sc)
    }

    /// Come `item_hidden_sc`, con il segno di spunta.
    pub fn check_hidden_sc(&mut self, en: bool, on: bool, label: &str, sc: &str) -> bool {
        let sc = if self.key.is_some() { sc } else { "" };
        self.entry(en, Some(on), label, sc)
    }

    fn entry(&mut self, en: bool, on: Option<bool>, label: &str, sc: &str) -> bool {
        match &mut self.ui {
            Some(ui) => {
                // Colonna del ✓ a sinistra in tutte le voci (macOS): niente evidenziazione.
                let b = egui::Button::new(crate::theme::menu_atoms_label(on.unwrap_or(false), label));
                let c = ui.add_enabled(en, b.shortcut_text(sc)).clicked();
                if c {
                    ui.close();
                }
                c
            }
            None if self.key.is_some() => {
                let c = !self.hit && !self.in_cmd && en && !sc.is_empty() && self.key.as_deref() == Some(sc);
                self.hit |= c;
                c
            }
            None if self.pick.is_some() => {
                let c = !self.hit && en && self.pick.as_ref().is_some_and(|p| p.len() == 1 && p[0] == label);
                self.hit |= c;
                c
            }
            None => {
                self.rec.push(Node { title: label.to_string(), enabled: en, mark: on.unwrap_or(false), sc: sc.to_string(), ..Default::default() });
                false
            }
        }
    }

    /// Voce legata a un comando da tastiera (scorciatoia attuale). Con Ctrl+Alt premuti si apre
    /// invece la finestra Comandi da tastiera su quel comando (⌃ di Logic).
    pub fn cmd(&mut self, app: &SonoraApp, en: bool, label: &str, a: A) -> bool {
        let sc = app.keys.text(a);
        self.in_cmd = true;
        let c = self.item(en, label, &sc);
        self.in_cmd = false;
        self.picked(c, a)
    }

    pub fn cmd_check(&mut self, app: &SonoraApp, en: bool, on: bool, label: &str, a: A) -> bool {
        let sc = app.keys.text(a);
        self.in_cmd = true;
        let c = self.check(en, on, label, &sc);
        self.in_cmd = false;
        self.picked(c, a)
    }

    fn picked(&mut self, c: bool, a: A) -> bool {
        if c && self.mods().ctrl && self.mods().alt {
            crate::keywin::request_select(&self.ctx(), a);
            return false;
        }
        c
    }

    /// Voce che esegue il comando di Sonora quando è scelta.
    pub fn run(&mut self, app: &mut SonoraApp, en: bool, label: &str, a: A) {
        if self.cmd(app, en, label, a) {
            let ctx = self.ctx();
            app.run_action(&ctx, a);
        }
    }

    /// Sottomenu. Registrando, il contenuto si registra sempre (anche se disattivato).
    pub fn sub(&mut self, en: bool, label: &str, f: impl FnOnce(&mut Mb<'_>)) {
        match &mut self.ui {
            Some(ui) => {
                if en && self.bar {
                    // Titolo della barra dei menu come in macOS moderno (BUG_04-12): testo da 13 pt,
                    // 10 pt di margine per lato e nessuno spazio fra i titoli; nessuna
                    // evidenziazione al solo passaggio del mouse; sul menu aperto una pillola grigio
                    // chiaro semitrasparente dietro al testo, che resta scuro.
                    let key = egui::Id::unique(("sonora_menubar_open", label));
                    let was = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
                    let r = ui.scope(|ui| {
                        bar_title_style(ui.style_mut());
                        let bg = ui.painter().add(egui::Shape::Noop);
                        // Titolo senza la colonna della spunta delle voci (`menu_btn` la aggiunge
                        // dentro i menu, e la barra conta come menu).
                        let r = ui.menu_button(label, |ui| {
                            ui.visuals_mut().override_text_color = None;
                            crate::theme::mac_menu_visuals(ui.visuals_mut());
                            let mut m = Mb::ui(ui);
                            f(&mut m);
                        });
                        if r.inner.is_some() {
                            ui.painter().set(bg, egui::Shape::rect_filled(bar_pill_rect(r.response.rect), BAR_PILL_R, BAR_PILL));
                        }
                        r
                    });
                    let open = r.inner.inner.is_some();
                    if open != was {
                        ui.data_mut(|d| d.insert_temp(key, open));
                        ui.ctx().request_repaint();
                    }
                } else if en {
                    crate::theme::menu_btn(ui, label, |ui| {
                        // Voci evidenziate in blu con testo bianco (macOS).
                        ui.visuals_mut().override_text_color = None;
                        crate::theme::mac_menu_visuals(ui.visuals_mut());
                        let mut m = Mb::ui(ui);
                        f(&mut m);
                    });
                } else {
                    ui.add_enabled(false, crate::theme::btnw(ui, crate::theme::menu_atoms(false, label)).right_text("⏵"));
                }
            }
            None if self.key.is_some() => {
                if en && !self.hit {
                    let mut m = Mb::key(self.key.clone().unwrap_or_default(), self.ctx());
                    f(&mut m);
                    self.hit |= m.hit;
                }
            }
            None if self.pick.is_some() => {
                let p = self.pick.clone().unwrap_or_default();
                if en && !self.hit && p.len() > 1 && p[0] == label {
                    let rest: Vec<&str> = p[1..].iter().map(|x| x.as_str()).collect();
                    let mut m = Mb::pick(&rest);
                    f(&mut m);
                    self.hit |= m.hit;
                }
            }
            None => {
                let mut m = Mb::rec();
                f(&mut m);
                self.rec.push(Node { title: label.to_string(), enabled: en, sub: Some(m.rec), ..Default::default() });
            }
        }
    }

    /// Contenuto disegnato a mano (solo con l'interfaccia).
    pub fn custom(&mut self, f: impl FnOnce(&mut Ui)) {
        if let Some(ui) = &mut self.ui {
            f(ui);
        }
    }
}

/// Scorciatoie premute in questo fotogramma, scritte come le mostra Sonora («Ctrl+Alt+T»).
pub fn pressed_shortcuts(ctx: &egui::Context) -> Vec<String> {
    ctx.input(|i| {
        i.events
            .iter()
            .filter_map(|e| match e {
                egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } => Some(crate::keys::Binding::new(*key, modifiers.command || modifiers.ctrl, modifiers.shift, modifiers.alt).text()),
                _ => None,
            })
            .collect()
    })
}

/// Esegue la voce dei menu `menus` che mostra la scorciatoia premuta (menu locali degli editor:
/// in Logic ogni scorciatoia mostrata nel menu esegue il comando). Vero se una voce ha risposto;
/// il tasto viene consumato.
pub fn key_fired(app: &mut SonoraApp, ctx: &egui::Context, menus: &[fn(&mut SonoraApp, &mut Mb)]) -> bool {
    for sc in pressed_shortcuts(ctx) {
        for f in menus {
            let mut m = Mb::key(sc.clone(), ctx.clone());
            f(app, &mut m);
            if m.hit {
                ctx.input_mut(|i| {
                    i.events.retain(|e| !matches!(e, egui::Event::Key { key, pressed: true, modifiers, .. } if crate::keys::Binding::new(*key, modifiers.command || modifiers.ctrl, modifiers.shift, modifiers.alt).text() == sc));
                });
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
pub mod parity {
    //! Confronto della barra dei menu di Sonora con i dump AX di Logic (audit 20/11,
    //! ax/menu/menubar_IT_*.json): nome, ordine, separatori, sottomenu, attiva/disattiva, spunta
    //! e scorciatoia (⌘→Ctrl, ⌥→Alt, ⌃→Ctrl+Alt, come kcatalog.rs). Le eccezioni sono elencate qui
    //! sotto, ognuna con il motivo.
    use super::Node;
    use crate::app::SonoraApp;
    use eframe::egui::Key;
    use serde_json::Value;

    pub const AUDIT: &str = "/home/claude/audit26/audit/ax/menu";
    /// Dump della 13 (sessione 24): si leggono questi quando esistono, altrimenti quelli della 12.3.
    pub const AUDIT13: &str = "/home/claude/audit13/ax/menu";

    /// Dump della 13 già usati dai test: quelli presi nelle stesse condizioni dei progetti di prova
    /// (progetto nuovo con una traccia audio). Le altre condizioni della 13 (mixer, Piano roll,
    /// Partitura, Step sequencer) sono state registrate con il progetto salvato Audit13_base a tre
    /// tracce: finché i progetti di prova non sono rifatti in quelle condizioni restano sui dump della
    /// 12.3, normalizzati con `up13`.
    pub const USE13: &[&str] = &[
        "menubar_IT_base_1traccia_audio.json",
        "locale_IT_area_tracce_Modifica_base.json",
        "locale_IT_area_tracce_Funzioni_base.json",
        "locale_IT_area_tracce_Vista.json",
        "locale_IT_area_tracce_strumento_clic_sinistro.json",
        // Sessione 25: barre dei menu e menu locali degli editor della 13.
        // (finestra_mixer_davanti e stepsequencer_focus_editor della 13 sono letture a menu chiusi
        // dell'11/12, come quelle della 12.3: LEGGIMI 13 «Mancanze e limiti». Restano sulla 12.3.)
        "menubar_IT_pianoroll_focus_editor.json",
        "menubar_IT_partitura_focus_editor.json",
        "menubar_IT_liveloops_cella_vuota_selezionata.json",
        "menubar_IT_3tracce_regione_drummer_focus_tracce.json",
        "menubar_IT_3tracce_regione_drummer_editor_SessionPlayer.json",
        "menubar_IT_regione_MIDI_selezionata.json",
        "locale_IT_pianoroll_Modifica.json",
        "locale_IT_pianoroll_Funzioni.json",
        "locale_IT_pianoroll_Vista.json",
        "locale_IT_pianoroll_strumento_clic_sinistro.json",
        "locale_IT_partitura_Modifica.json",
        "locale_IT_partitura_Funzioni.json",
        "locale_IT_partitura_Vista.json",
        "locale_IT_partitura_Layout.json",
        "locale_IT_stepsequencer_Modifica.json",
        "locale_IT_stepsequencer_Funzioni.json",
        "locale_IT_stepsequencer_Vista.json",
        "locale_IT_liveloops_Modifica.json",
        "locale_IT_liveloops_Funzioni.json",
        "locale_IT_liveloops_Vista.json",
        "locale_IT_mixer_Modifica.json",
        "locale_IT_mixer_Opzioni.json",
        "locale_IT_mixer_Vista.json",
        "locale_IT_finestra_mixer.json",
        "locale_IT_finestra_mixer_Modifica.json",
        "locale_IT_finestra_mixer_Opzioni.json",
        "locale_IT_finestra_mixer_Vista.json",
        "locale_IT_superficie_sonora_Altro.json",
        "locale_IT_superficie_sonora_Pad_Altro.json",
        // Sessione 27: letture a menu aperto del 18/12 (mixer, finestra Mixer, Step sequencer).
        "locale_IT_mixer_Modifica_aperto.json",
        "locale_IT_mixer_Opzioni_aperto.json",
        "locale_IT_mixer_Vista_aperto.json",
        "locale_IT_finestra_mixer_Modifica_aperto.json",
        "locale_IT_finestra_mixer_Opzioni_aperto.json",
        "locale_IT_finestra_mixer_Vista_aperto.json",
        "locale_IT_stepsequencer_Modifica_aperto.json",
        "locale_IT_stepsequencer_Funzioni_aperto.json",
        "locale_IT_stepsequencer_Vista_aperto.json",
    ];

    /// Percorso del dump: quello della 13 se è fra quelli in uso, altrimenti quello della 12.3.
    pub fn dump_path(file: &str) -> String {
        if is13(file) { format!("{AUDIT13}/{file}") } else { format!("{AUDIT}/{file}") }
    }

    /// Vero se il dump viene dalla 13.
    pub fn is13(file: &str) -> bool {
        USE13.contains(&file) && std::path::Path::new(&format!("{AUDIT13}/{file}")).exists()
    }

    /// Voce normalizzata: titolo («---» = separatore), stato, spunta, scorciatoia di Windows.
    #[derive(Clone, Debug)]
    pub struct It {
        pub title: String,
        pub en: bool,
        pub mark: bool,
        pub sc: String,
        pub sub: Option<Vec<It>>,
    }

    /// Titoli di Logic → Sonora (nome del prodotto, Finder → Esplora file).
    fn rename(t: &str) -> String {
        t.replace("Logic Pro", "Sonora").replace("Mostra nel Finder", "Mostra in Esplora file").replace("Mostra file audio nel Finder", "Mostra file audio in Esplora file").replace("“Designer drum machine”", "“Batteria elettronica”")
    }

    /// Tasto Mac del dump → tasto di egui (tastiera italiana di Logic; i simboli seguono il comando
    /// del manuale: È = Apostrophe, À = Semicolon, Ò = Slash, < e ` = Grave Accent…).
    fn key_of(k: &str, glyph: Option<i64>) -> Option<Key> {
        if let Some(g) = glyph {
            return Some(match g {
                11 => Key::Enter,
                23 => Key::Backspace,
                100 => Key::ArrowLeft,
                101 => Key::ArrowRight,
                102 => Key::Home,
                104 => Key::ArrowUp,
                105 => Key::End,
                106 => Key::ArrowDown,
                98 => Key::PageUp,
                107 => Key::PageDown,
                _ => return None,
            });
        }
        Some(match k {
            "\r" => Key::Enter,
            "\u{8}" => Key::Backspace,
            "\u{f729}" => Key::Home,
            "\u{f72b}" => Key::End,
            "\u{f700}" => Key::ArrowUp,
            "\u{f701}" => Key::ArrowDown,
            "\u{f702}" => Key::ArrowLeft,
            "\u{f703}" => Key::ArrowRight,
            "È" => Key::Quote,
            "À" => Key::Semicolon,
            "Ò" => Key::Slash,
            "<" | "`" => Key::Backtick,
            "'" => Key::OpenBracket,
            "Ì" => Key::CloseBracket,
            "," => Key::Comma,
            "." => Key::Period,
            k => return Key::from_name(&k.to_uppercase()),
        })
    }

    /// Scorciatoia di Logic convertita come la mostra Sonora («Ctrl+Shift+N»).
    pub fn win_shortcut(it: &Value) -> String {
        let k = it.get("key").and_then(|v| v.as_str()).unwrap_or("");
        let glyph = it.get("glyph").and_then(|v| v.as_i64());
        if k.is_empty() && glyph.is_none() {
            return String::new();
        }
        let mods = it.get("mods").and_then(|v| v.as_i64()).unwrap_or(0);
        if mods & 16 != 0 && k.eq_ignore_ascii_case("f") {
            return "F11".into(); // fn F (tutto schermo) → F11 di Windows
        }
        let Some(key) = key_of(k, glyph) else { return format!("?{k}") };
        let (shift, opt, ctl, cmd) = (mods & 1 != 0, mods & 2 != 0, mods & 4 != 0, mods & 8 == 0);
        crate::keys::Binding::new(key, cmd || ctl, shift, opt || ctl).text()
    }

    fn from_json(v: &Value) -> Vec<It> {
        v.as_array()
            .map(|a| {
                a.iter()
                    .map(|it| {
                        let sep = it.get("sep").and_then(|x| x.as_bool()).unwrap_or(false);
                        let title = if sep { "---".to_string() } else { rename(it.get("title").and_then(|x| x.as_str()).unwrap_or("")) };
                        It {
                            title,
                            en: it.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false),
                            mark: it.get("mark").map(|m| !m.is_null() && m.as_str() != Some("")).unwrap_or(false),
                            sc: win_shortcut(it),
                            sub: it.get("sub").map(from_json),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn load(cond: &str) -> Vec<It> {
        let file = format!("menubar_IT_{cond}.json");
        let s = std::fs::read_to_string(dump_path(&file)).expect("dump AX");
        let v: Value = serde_json::from_str(&s).unwrap();
        let out: Vec<It> = v
            .as_array()
            .unwrap()
            .iter()
            .map(|m| It { title: rename(m["title"].as_str().unwrap_or("")), en: true, mark: false, sc: String::new(), sub: Some(from_json(&m["items"])) })
            .collect();
        let _ = file;
        out
    }

    /// Dump della 12.3 (condizioni non ancora registrate con la 13): titoli portati a quelli della
    /// 13 (voci rinominate; quelle tolte nella 13 spariscono) e senza «Mostra »/«Nascondi » davanti,
    /// che la lettura della 12.3 senza aprire i menu perdeva (LEGGIMI dell'audit 13).
    pub fn up13(items: &[It]) -> Vec<It> {
        let map = |t: &str| -> Option<&'static str> {
            Some(match t {
                "libreria" => "Browser",
                "browser" => "File di progetto",
                "tastiera" => "Superficie sonora",
                "Flex Pitch/Time" => "Flex Pitch/Time",
                "Regione/cella nella libreria loop…" => "Aggiungi al browser…",
                "Tracce come file audio…" => "1 traccia come file audio…",
                "Crea marcatore per regione/selezione a cornice" => "Crea marcatore per selezione regione",
                "Elimina automazioni visibili sulle tracce selezionate" => "Elimina automazioni visibili sulla traccia selezionata",
                "Elimina tutte le automazioni sulle tracce selezionate" => "Elimina tutte le automazioni sulla traccia selezionata",
                "Elimina automazione non collegata sulle tracce selezionate" => "Elimina automazione non collegata sulla traccia selezionata",
                "Browser Loop" | "Editor “Ritmo smart”" => "",
                _ => return None,
            })
        };
        items
            .iter()
            .filter_map(|it| {
                let mut it = it.clone();
                if let Some(n) = map(&it.title) {
                    if n.is_empty() {
                        return None;
                    }
                    it.title = n.to_string();
                }
                it.title = strip13(&it.title);
                it.sub = it.sub.as_ref().map(|s| up13(s));
                Some(it)
            })
            .collect()
    }

    /// Toglie «Mostra »/«Nascondi » dal titolo (solo per il confronto con i dump della 12.3).
    pub fn strip13(t: &str) -> String {
        t.strip_prefix("Mostra ").or_else(|| t.strip_prefix("Nascondi ")).unwrap_or(t).to_string()
    }

    fn strip_all(items: &[It]) -> Vec<It> {
        items.iter().map(|it| It { title: strip13(&it.title), sub: it.sub.as_ref().map(|s| strip_all(s)), ..it.clone() }).collect()
    }

    pub fn from_nodes(n: &[Node]) -> Vec<It> {
        n.iter().map(|x| It { title: if x.sep { "---".into() } else { x.title.clone() }, en: x.enabled, mark: x.mark, sc: x.sc.clone(), sub: x.sub.as_ref().map(|s| from_nodes(s)) }).collect()
    }

    /// Toglie le voci escluse, i separatori doppi e quelli all'inizio e alla fine.
    pub fn clean(items: &[It], path: &str) -> Vec<It> {
        let mut out: Vec<It> = Vec::new();
        for (k, it) in items.iter().enumerate() {
            // Prima voce di un menu Modifica: «Annulla <ultimo passo>» dipende dalla cronologia del
            // progetto in cui è stato preso il dump (Inserisci eventi, Inserisci celle motivo…).
            let it = &if k == 0 && (it.title.starts_with("Annulla ") || it.title == "Annulla") && !it.title.starts_with("Annulla mixer") && !it.title.starts_with("Annulla channel strip") { It { title: "Annulla …".into(), ..it.clone() } } else { it.clone() };
            // Sessione 27: anche la seconda voce («Ripristina <passo>» / «Impossibile ripristinare»)
            // dipende dalla cronologia; solo per le letture a menu aperto della 13 (`*_aperto`),
            // che hanno la cronologia del progetto Audit13 («Ripristina Inserisci plugin…»).
            let it = &if k == 1 && (it.title.starts_with("Ripristina ") || it.title == "Impossibile ripristinare") && !it.title.starts_with("Ripristina mixer") && !it.title.starts_with("Ripristina channel strip") { It { title: "Ripristina …".into(), ..it.clone() } } else { it.clone() };
            let p = format!("{path} > {}", it.title);
            let lp = p.trim_start_matches(" > ").replacen("Sonora", "Logic Pro", 1);
            if it.title != "---" && crate::menubar::EXCLUDED.iter().any(|e| e.replace("Logic Pro", "Sonora") == lp.replace("Logic Pro", "Sonora")) {
                continue;
            }
            let mut it = it.clone();
            if let Some(s) = &it.sub {
                let had = s.iter().any(|x| x.title != "---");
                let c = clean(s, &p);
                if had && c.iter().all(|x| x.title == "---") {
                    continue; // sottomenu con sole voci escluse (Condividi)
                }
                it.sub = Some(c);
            }
            if it.title == "---" && out.last().is_none_or(|l| l.title == "---") {
                continue;
            }
            out.push(it);
        }
        while out.last().is_some_and(|l| l.title == "---") {
            out.pop();
        }
        out
    }

    /// Eccezioni documentate.
    pub struct Exc {
        /// Sottomenu che nel dump hanno voci senza titolo (lette come separatori): l'ordine dei
        /// figli non si confronta, solo le voci presenti in entrambi.
        pub gaps: Vec<&'static str>,
        /// Voci di Sonora in più o di Logic mancanti, ammesse (percorso).
        pub extra: Vec<&'static str>,
        /// Stato attivo/disattivo diverso, ammesso (percorso).
        pub en: Vec<&'static str>,
        /// Scorciatoia diversa, ammessa (percorso).
        pub sc: Vec<&'static str>,
        /// Spunta diversa, ammessa (percorso).
        pub mark: Vec<&'static str>,
    }

    pub fn cmp(a: &[It], b: &[It], path: &str, parent_en: bool, ex: &Exc, out: &mut Vec<String>) {
        let ta: Vec<&str> = a.iter().map(|x| x.title.as_str()).collect();
        let tb: Vec<&str> = b.iter().map(|x| x.title.as_str()).collect();
        let gap = ex.gaps.contains(&path);
        if !gap && ta != tb {
            // Prima differenza, per un messaggio leggibile.
            let i = ta.iter().zip(&tb).position(|(x, y)| x != y).unwrap_or(ta.len().min(tb.len()));
            let ok = ta.iter().filter(|t| **t != "---" && !tb.contains(t)).all(|t| ex.extra.contains(&format!("{path} > {t}").as_str()))
                && tb.iter().filter(|t| **t != "---" && !ta.contains(t)).all(|t| ex.extra.contains(&format!("{path} > {t}").as_str()));
            let strip = |v: &[&str]| -> Vec<String> { v.iter().filter(|t| !ex.extra.contains(&format!("{path} > {t}").as_str())).map(|s| s.to_string()).collect::<Vec<_>>() };
            let (sa, sb) = (squash(strip(&ta)), squash(strip(&tb)));
            if !ok || sa != sb {
                out.push(format!("ORDINE {path}: Logic {:?} ≠ Sonora {:?} (dalla posizione {i})", &ta[i.min(ta.len())..], &tb[i.min(tb.len())..]));
            }
        }
        for (ia, x) in a.iter().enumerate().filter(|(_, x)| x.title != "---") {
            let p = format!("{path} > {}", x.title);
            // Titoli ripetuti (Registrazioni MIDI sovrapposte): si confronta l'n-esima occorrenza.
            let nth = a[..ia].iter().filter(|z| z.title == x.title).count();
            let Some(y) = b.iter().filter(|y| y.title == x.title).nth(nth) else {
                if gap && nth == 0 && !ex.extra.contains(&p.as_str()) {
                    out.push(format!("MANCA {p}"));
                }
                continue;
            };
            if parent_en && x.en != y.en && !ex.en.contains(&p.as_str()) {
                out.push(format!("STATO {p}: Logic {} Sonora {}", on(x.en), on(y.en)));
            }
            if x.mark != y.mark && !ex.mark.contains(&p.as_str()) {
                out.push(format!("SPUNTA {p}: Logic {} Sonora {}", x.mark, y.mark));
            }
            // Tasto diverso ammesso solo se il tasto di Logic convertito è già di un altro comando
            // di Sonora (doppione della conversione ⌃→Ctrl+Alt: vince la prima voce, kcatalog.rs).
            // Logic 13: «Cronologia annullamenti…» non mostra più il tasto nei menu, ma il comando da
            // tastiera ⌃⌥⌘Z c'è ancora (audit13/ref/key_commands_IT.txt): Sonora lo tiene.
            // Lo stesso vale per altre voci dei menu locali degli editor della 13 (il comando da
            // tastiera è ancora nell'elenco della 13 con lo stesso tasto).
            const NO_KEY13: [&str; 7] = ["> Cronologia annullamenti…", "> Mostra Tracce globali", "> Configura tracce globali…", "> Mostra Colori righe", "> Dequantizza", "> Cancella step", "> Cancella riga"];
            let undo_hist = x.sc.is_empty() && (NO_KEY13.iter().any(|e| p.ends_with(e)) || p.ends_with("> Cancella motivo"));
            if x.sc != y.sc && !undo_hist && !ex.sc.contains(&p.as_str()) && !collision(&x.sc, &y.sc) {
                out.push(format!("TASTO {p}: Logic «{}» Sonora «{}»{}", x.sc, y.sc, owner(&x.sc)));
            }
            match (&x.sub, &y.sub) {
                (Some(sa), Some(sb)) => cmp(sa, sb, &p, parent_en && x.en && y.en, ex, out),
                (None, None) => {}
                _ if ex.extra.contains(&p.as_str()) => {}
                _ => out.push(format!("SOTTOMENU {p}: Logic {} Sonora {}", x.sub.is_some(), y.sub.is_some())),
            }
        }
    }

    /// Il tasto di Logic (convertito) è già assegnato a un altro comando: Sonora mostra il suo o nessuno.
    fn collision(logic: &str, _sonora: &str) -> bool {
        !logic.is_empty() && crate::keys::defaults().values().any(|b| b.text() == logic)
    }

    /// Azione di Sonora che usa già il tasto (per i messaggi).
    fn owner(sc: &str) -> String {
        if sc.is_empty() {
            return String::new();
        }
        let d = crate::keys::defaults();
        match d.iter().find(|(_, b)| b.text() == sc) {
            Some((a, _)) => format!(" [occupato da {a:?}]"),
            None => " [libero]".into(),
        }
    }

    fn squash(v: Vec<String>) -> Vec<String> {
        let mut o: Vec<String> = Vec::new();
        for t in v {
            if t == "---" && o.last().is_none_or(|l| l == "---") {
                continue;
            }
            o.push(t);
        }
        while o.last().is_some_and(|l| l == "---") {
            o.pop();
        }
        o
    }

    fn on(b: bool) -> &'static str {
        if b { "attiva" } else { "disattivata" }
    }

    /// Menu locale registrato nell'audit (`ax/menu/locale_IT_<nome>.json`).
    pub fn load_local(name: &str) -> Vec<It> {
        let s = std::fs::read_to_string(dump_path(&format!("locale_IT_{name}.json"))).expect("dump AX");
        let v: Value = serde_json::from_str(&s).unwrap();
        from_json(&v[0]["items"])
    }

    /// Differenze fra un menu locale di Logic e quello di Sonora.
    pub fn diff_local(name: &str, son: &[Node], ex: &Exc) -> Vec<String> {
        let logic = clean(&load_local(name), "");
        let son = clean(&from_nodes(son), "");
        let mut out = Vec::new();
        cmp(&logic, &son, "", true, ex, &mut out);
        out
    }

    /// Menu contestuale trascritto dai PNG (`contestuale_IT_<nome>.json`: voci senza «enabled»
    /// attive, scorciatoie scritte con i glifi del Mac, es. «⇧⌘I»).
    pub fn load_context(name: &str) -> Vec<It> {
        // Logic 13 (sessione 25): trascrizioni della 13 quando esistono (cella vuota uguale alla 12.3,
        // cella piena e scena nuove).
        let f13 = format!("{AUDIT13}/contestuale_IT_{name}.json");
        let f = if std::path::Path::new(&f13).exists() { f13 } else { format!("{AUDIT}/contestuale_IT_{name}.json") };
        let s = std::fs::read_to_string(f).expect("dump");
        let v: Value = serde_json::from_str(&s).unwrap();
        fn conv(v: &Value) -> Vec<It> {
            v.as_array()
                .map(|a| {
                    a.iter()
                        .map(|it| {
                            let sep = it.get("sep").and_then(|x| x.as_bool()).unwrap_or(false);
                            let g = it.get("scorciatoia").and_then(|x| x.as_str()).unwrap_or("");
                            let sc = if g.is_empty() {
                                String::new()
                            } else {
                                let (sh, op, ct, cm) = (g.contains('⇧'), g.contains('⌥'), g.contains('⌃'), g.contains('⌘'));
                                let k: String = g.chars().filter(|c| !"⇧⌥⌃⌘".contains(*c)).collect();
                                let key = match k.as_str() {
                                    "↩" => Key::Enter,
                                    "⌫" => Key::Backspace,
                                    k => Key::from_name(&k.to_uppercase()).expect("tasto"),
                                };
                                crate::keys::Binding::new(key, cm || ct, sh, op || ct).text()
                            };
                            It {
                                title: if sep { "---".into() } else { it.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string() },
                                en: it.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true),
                                mark: it.get("mark").is_some_and(|m| !m.is_null() && m.as_str() != Some("")),
                                sc,
                                sub: it.get("sub").map(conv),
                            }
                        })
                        .collect()
                })
                .unwrap_or_default()
        }
        conv(&v["items"])
    }

    /// Differenze fra un menu contestuale trascritto e quello di Sonora.
    pub fn diff_context(name: &str, son: &[Node], ex: &Exc) -> Vec<String> {
        let logic = clean(&load_context(name), "");
        let son = clean(&from_nodes(son), "");
        let mut out = Vec::new();
        cmp(&logic, &son, "", true, ex, &mut out);
        out
    }

    /// Nessuna eccezione.
    pub fn none() -> Exc {
        Exc { gaps: vec![], extra: vec![], en: vec![], sc: vec![], mark: vec![] }
    }

    /// Differenze fra il dump di Logic e l'albero di Sonora.
    pub fn diff(cond: &str, app: &mut SonoraApp, ex: &Exc) -> Vec<String> {
        let d13 = is13(&format!("menubar_IT_{cond}.json"));
        let logic = clean(&load(cond), "");
        let logic = if d13 { logic } else { up13(&logic) };
        let son = clean(&from_nodes(&crate::menubar::describe(app)), "");
        let son = if d13 { son } else { strip_all(&son) };
        let mut out = Vec::new();
        cmp(&logic, &son, "", true, ex, &mut out);
        out
    }

    /// Progetto nuovo con una traccia audio creata (passo di annullamento «Crea nuove tracce»).
    pub fn base_app() -> SonoraApp {
        unsafe { std::env::set_var("SONORA_FAKE_OUTPUT", "1") };
        let mut app = SonoraApp::new(None);
        app.project = engine::Project::default();
        app.path = None;
        app.undo.clear();
        app.redo.clear();
        let before = app.project.clone();
        app.new_track_below(engine::InstrumentKind::Audio);
        app.undo.push(before);
        app.kfocus = "tracks";
        app.bottom = None;
        app.show_live_loops = false;
        app.clipboard = None;
        app.qh.mode = None;
        app.qh.on = false;
        app.screensets = Default::default();
        app.screensets.current = 1;
        // Impostazioni di default (non quelle salvate sul computer delle prove).
        app.editing.auto_select_read = false;
        app
    }

    /// Eccezioni valide per tutte le condizioni.
    pub fn common() -> Exc {
        Exc {
            gaps: vec![
                // Apri recenti: elenco dei progetti dell'utente.
                " > File > Apri recenti",
                // Dump vuoti (voci senza titolo) nei sottomenu dinamici di Logic.
                " > Sonora > Comandi da tastiera",
                " > Sonora > Superfici di controllo",
                " > File > Ripristina a",
                " > File > Alternative di progetto",
                // Logic 13: preset dei comandi da tastiera (lingue e Pro Tools) letti dal Mac.
                " > Sonora > Comandi da tastiera > Preset",
            ],
            extra: vec![
                // Logic 13: alternative e salvataggi del progetto dell'audit (nomi e date del Mac).
                " > File > Alternative di progetto > Senza nome",
                " > File > Alternative di progetto > Audit13_base",
                " > File > Ripristina a > Salvataggio\t \t11/12/26, 22:43:36",
                " > File > Ripristina a > Salvataggio\t \t11/12/26, 23:24:34",
                " > File > Apri recenti > Audit13_base",
                // Logic 13, progetto salvato Audit13_base: salvataggi e backup in Ripristina a, titolo
                // della finestra (in Sonora «Senza nome»).
                " > File > Ripristina a > Salvataggio\t \t12/12/26, 01:24:36",
                " > File > Ripristina a > Salvataggio\t \t12/12/26, 10:43:06",
                " > File > Ripristina a > Backup  1\t11/12/26, 23:24:34",
                " > File > Ripristina a > Backup  1\t12/12/26, 01:24:36",
                " > File > Ripristina a > Backup  2\t11/12/26, 23:24:34",
                " > Finestra > Audit13_base - Tracce",
                " > Finestra > Senza nome - Tracce",
                " > Sonora > Comandi da tastiera > Preset > Simplified Chinese",
                " > Sonora > Comandi da tastiera > Preset > Spanish",
                " > Sonora > Comandi da tastiera > Preset > • Pro Tools",
                " > Sonora > Comandi da tastiera > Preset > German",
                " > Sonora > Comandi da tastiera > Preset > French",
                " > Sonora > Comandi da tastiera > Preset > Japanese",
                " > Sonora > Comandi da tastiera > Preset > U.S.",
                " > Sonora > Comandi da tastiera > Preset > Swedish",
                " > Sonora > Comandi da tastiera > Preset > Italian",
                // Voci dinamiche di Apprendi assegnazione (dipendono dall'ultimo controllo toccato).
                " > Sonora > Superfici di controllo > Apprendi assegnazione per “Mostra/nascondi inspector”",
                " > Sonora > Superfici di controllo > Apprendi assegnazione per “Mostra/nascondi editor”",
                " > Sonora > Superfici di controllo > Apprendi assegnazione per “nessun parametro di destinazione”",
                // Nome dell'undo e della finestra: dipendono dal progetto del Mac.
                " > Modifica > Annulla Modifica nome channel strip",
                " > Modifica > Annulla Crea nuove tracce",
                // Dump della 12.3 con una traccia: «Nascondi/mostra tracce …»; la 13 con una sola
                // traccia dice «Nascondi traccia (non) selezionata».
                " > Traccia > Nascondi/mostra tracce selezionate",
                " > Traccia > Nascondi/mostra tracce non selezionate",
                " > Traccia > traccia selezionata",
                " > Traccia > traccia non selezionata",
                // «Mostra traccia uscita»: nel progetto dell'audit l'uscita era rinominata (LEGGIMI 13);
                // in un progetto nuovo è «Mostra traccia master», come in Sonora.
                " > Traccia > Mostra traccia uscita",
                " > Traccia > Mostra traccia master",
                // 12.3: «Tracce in posizione…» anche con una traccia; 13: singolare con una traccia.
                " > File > Esegui il bounce > Tracce in posizione…",
                " > File > Esegui il bounce > Traccia in posizione…",
                // Voci della 13 che i dump della 12.3 non hanno (MainStage, alternative).
                " > File > Esporta > Tracce selezionate come patch di MainStage…",
                " > File > Esporta > Tracce selezionate come set di MainStage…",
                " > File > Alternative di progetto > Esporta alternativa come progetto…",
                " > Modifica > Taglia",
                // Apri recenti: progetti del Mac dell'audit.
                " > File > Apri recenti > T001_audit_prova",
                " > File > Apri recenti > Senza nome",
                // Sonora: voce dinamica «Apprendi assegnazione…» (titolo vuoto nel dump).
                " > Sonora > Superfici di controllo > Apprendi assegnazione…",
                " > Sonora > Comandi da tastiera > Modifica assegnazioni…",
                " > Sonora > Comandi da tastiera > Preset",
            ],
            en: vec![
                // Dump della 12.3: Alternative di progetto disattivate su un progetto non salvato e
                // Aggiungi al browser (ex libreria loop) senza selezione; nella 13 sono attive.
                " > File > Alternative di progetto",
                " > File > Esporta > Aggiungi al browser…",
                // Cancella menu: dipende dai progetti recenti del computer.
                " > File > Apri recenti > Cancella menu",
                // Dump 13 del progetto salvato Audit13_base: Ripristina a ha i salvataggi.
                " > File > Ripristina a",
                // MainStage non esiste su Windows: voci presenti ma disattivate.
                " > File > Esporta > Tracce selezionate come patch di MainStage…",
                " > File > Esporta > Tracce selezionate come set di MainStage…",
                // Comandi da tastiera: attivo solo nel dump base (sottomenu vuoto), disattivato
                // negli altri; in Sonora resta attivo (apre la finestra dei comandi).
                " > Sonora > Comandi da tastiera",
            ],
            sc: vec![
                // Tasti di Sonora (catalogo del manuale) che il menu IT di Logic non mostra.
                " > Sonora > Impostazioni > Generali…",
                " > File > Impostazioni progetto > Generali…",
                " > Traccia > Altro > Nuova traccia con impostazioni e contenuti duplicati",
                " > Traccia > Tracce globali > traccia Accordo",
                " > Navigazione > Vai a > Localizzatore sinistro",
                " > Navigazione > Vai a > Localizzatore destro",
                " > Navigazione > Vai a > Marcatore successivo",
                " > Navigazione > Vai a > Marcatore precedente",
                " > Registra > Modalità di monitoraggio a bassa latenza",
                // ⌃' della tastiera italiana: il manuale (US) dà Maiusc-/ per Aiuto rapido.
                " > Aiuto > Aiuto rapido",
                // Voci di Logic senza funzione in Sonora (disattivate): nessun tasto.
                " > Traccia > Sostituisci o duplica traccia di percussioni…",
                " > Traccia > Converti regioni in nuova traccia campionatore…",
                // Dump della 13 presi con la tastiera USA (', [, ], ;, /, `): Sonora segue la tastiera
                // italiana del manuale.
                " > Navigazione > Altro > Crea senza arrotondamento",
                " > Navigazione > Rinomina marcatore",
                " > Navigazione > Altro > Crea marcatore per selezione regione",
                // Dump della 12.3 (condizioni non ancora rifatte con la 13): tasti cambiati nella 13.
                " > Finestra > Apri step sequencer",
                " > Finestra > Apri Smart Control",
                " > Finestra > Superficie sonora",
                " > Finestra > tastiera musicale",
                " > Modifica > Flex Pitch/Time",
                " > Vista > Browser",
                " > Vista > Smart Control",
                " > Vista > File di progetto",
                " > Vista > Attiva modalità a tutto schermo",
                " > Finestra > Ridimensiona tutto",
                " > Traccia > Nuova traccia SI Session Player…",
                " > Traccia > Tracce globali > traccia Accordo",
                " > Traccia > Tracce globali > traccia globale singola",
                " > Modifica > Cronologia annullamenti…",
                // Seconda «Taglia ⌘X» del dump: in Sonora è il sottomenu Taglia (Trim) dell'area
                // tracce, che nel dump AX compare come voce senza figli.
                " > Modifica > Taglia",
            ],
            // Dump della 12.3: «Seleziona automaticamente automazione in modalità Read» era spuntata;
            // nella 13 non lo è più (default di Sonora seguito alla 13).
            // Dump 13 di Audit13_base: testina non sul localizzatore sinistro.
            mark: vec![" > Mix > Seleziona automaticamente automazione in modalità Read", " > Navigazione > Vai a > Localizzatore sinistro"],
        }
    }

    #[test]
    fn barra_dei_menu_come_logic_base() {
        let mut app = base_app();
        // Progetto dell'audit 13: ciclo acceso (battute 1…5).
        app.project.loop_enabled = true;
        let mut ex = common();
        // Dump base preso con la finestra principale non attiva (stesso stato di Contrai e
        // Ridimensiona, che macOS disattiva solo senza finestra attiva): in tutte le altre
        // condizioni con la finestra principale davanti queste voci sono attive, come in Sonora.
        ex.en.extend([
            " > Vista > inspector",
            " > Vista > Barra di controllo",
            " > Vista > Personalizza barra di controllo e schermo…",
            " > Vista > barra strumenti",
            " > Vista > Personalizza barra strumenti…",
            " > Vista > Attiva modalità a tutto schermo",
            " > Finestra > Contrai",
            " > Finestra > Ridimensiona",
            // Attive solo nel dump base (sottomenu vuoti / senza filmato); disattivate in tutti
            // gli altri dump nelle stesse condizioni (progetto non salvato, nessun filmato).
            " > File > Ripristina a",
            " > File > Alternative di progetto",
            " > Navigazione > Altro > Crea marcatori di taglio scena filmato",
            " > Navigazione > Altro > Rimuovi marcatori di taglio scena filmato",
        ]);

        let d = diff("base_1traccia_audio", &mut app, &ex);
        for l in &d {
            eprintln!("{l}");
        }
        eprintln!("differenze: {}", d.len());
        assert!(d.is_empty());
    }

    /// Progetto con una traccia di strumento e una regione MIDI vuota selezionata (passo
    /// «Inserisci»), fuoco sull'editor (scheda `tab`) o sull'area tracce.
    fn midi_app(kind: engine::InstrumentKind) -> SonoraApp {
        let mut app = base_app();
        app.project = engine::Project::default();
        app.undo.clear();
        app.new_track_below(kind);
        let t = app.selected_track.unwrap();
        let before = app.project.clone();
        app.create_region(t, 0, app.project.ticks_per_bar());
        app.undo.push(before);
        let r = app.project.track(t).unwrap().regions[0].id;
        app.select_region(t, r);
        app
    }

    fn show(d: &[String]) {
        eprintln!("== {}", std::thread::current().name().unwrap_or(""));
        for l in d {
            eprintln!("{l}");
        }
        eprintln!("differenze: {}", d.len());
    }

    /// Voci che dipendono da Live Loops/Session Player/stato del progetto non riproducibile qui
    /// sono nelle eccezioni del singolo test.
    #[test]
    fn barra_dei_menu_come_logic_mixer() {
        let mut app = base_app();
        app.detached_mixer = true;
        app.bottom = Some(crate::app::BottomTab::Mixer);
        app.kfocus = "mixer_win";
        // Passo del mixer «Audio 1: Pan».
        let t = app.selected_track.unwrap();
        app.mixer_undo.push(crate::app::MixerSnapshot::capture(&app.project));
        app.project.track_mut(t).unwrap().pan = 0.2;
        let mut ex = common();
        // Il dump ripete due volte ogni voce di Tracce globali e aggiunge «traccia trasposizione»
        // (voci nascoste lette dall'AX).
        ex.gaps.push(" > Traccia > Tracce globali");
        ex.extra.push(" > Traccia > Tracce globali > traccia trasposizione");
        ex.en.extend([" > File > Ripristina a", " > File > Alternative di progetto"]);
        // Sessione 27: il dump della barra (12.3, letto a menu chiusi: stati vecchi) la dà attiva;
        // la lettura della 13 a menu aperto (locale_IT_mixer_Modifica_aperto) la disattiva senza
        // strip di strumento, come fa ora Sonora.
        ex.en.push(" > Modifica > Seleziona channel strip strumento");
        let d = diff("finestra_mixer_davanti", &mut app, &ex);
        show(&d);
        assert!(d.is_empty());
    }

    #[test]
    fn barra_dei_menu_come_logic_pianoroll() {
        let mut app = midi_app(engine::InstrumentKind::Synth);
        app.bottom = Some(crate::app::BottomTab::PianoRoll);
        app.pr_editor_tab = 0;
        app.kfocus = "piano";
        let ex = common();
        let d = diff("pianoroll_focus_editor", &mut app, &ex);
        show(&d);
        assert!(d.is_empty());
    }

    #[test]
    fn barra_dei_menu_come_logic_partitura() {
        let mut app = midi_app(engine::InstrumentKind::Synth);
        app.bottom = Some(crate::app::BottomTab::PianoRoll);
        app.pr_editor_tab = 3;
        app.kfocus = "piano";
        let mut ex = common();
        // Stesso dump: nella barra i sottomenu Ripeti e Lunghezza risultano spenti, nel menu locale
        // Modifica della Partitura (letto nella stessa condizione) sono attivi: Sonora segue il menu locale.
        ex.en.extend([" > Modifica > Ripeti", " > Modifica > Lunghezza"]);
        let d = diff("partitura_focus_editor", &mut app, &ex);
        show(&d);
        assert!(d.is_empty());
    }

    #[test]
    fn barra_dei_menu_come_logic_stepsequencer() {
        let mut app = midi_app(engine::InstrumentKind::Drums);
        // Il dump è stato preso con la Libreria aperta.
        app.show_library = true;
        let r = app.selected_region.unwrap().1;
        crate::sessionplayer::convert_to_pattern(&mut app, r);
        app.bottom = Some(crate::app::BottomTab::PianoRoll);
        app.pr_editor_tab = 1;
        app.kfocus = "piano";
        let mut ex = common();
        // Il progetto del dump aveva una pila di tracce selezionata.
        ex.en.push(" > Traccia > Compatta pila");
        // Dump della 12.3 (letto a menu chiusi): titoli fissi. Nella 13 dipendono dalla selezione
        // («1 regione come file audio…», «Nuova traccia con strumento successivo» con una traccia di
        // strumento: dump 13 pianoroll, 3tracce, liveloops).
        ex.extra.extend([
            " > File > Esporta > Regioni come file audio…",
            " > File > Esporta > 1 regione come file audio…",
            " > Traccia > Altro > Nuova traccia con canale successivo",
            " > Traccia > Altro > Nuova traccia con stesso canale",
            " > Traccia > Altro > Nuova traccia con strumento successivo",
            " > Traccia > Altro > Nuova traccia con stesso strumento",
        ]);
        let d = diff("stepsequencer_focus_editor", &mut app, &ex);
        show(&d);
        assert!(d.is_empty());
    }

    #[test]
    fn barra_dei_menu_come_logic_regione_modifica() {
        // Dump del 16/11 (progetto T001): si confronta solo la struttura del menu Modifica, che
        // nel dump base ha le ultime voci senza titolo.
        let mut app = midi_app(engine::InstrumentKind::Synth);
        app.kfocus = "tracks";
        // Nel progetto T001 non c'era nulla da annullare; c'erano tracce audio.
        app.undo.clear();
        app.new_track_below(engine::InstrumentKind::Audio);
        let t = app.project.tracks[0].id;
        let r = app.project.tracks[0].regions[0].id;
        app.select_region(t, r);
        app.selected_track = Some(t);
        app.track_sel = vec![t];
        app.undo.clear();
        // Dump della 13 (progetto Audit13_base): cronologia con passi da annullare.
        app.undo.push(app.project.clone());
        let logic = load("regione_MIDI_selezionata");
        let son = from_nodes(&crate::menubar::describe(&mut app));
        let pick = |v: &[It]| v.iter().find(|m| m.title == "Modifica").cloned().unwrap();
        // «Non usate»: nel progetto T001 ogni traccia aveva regioni; «Deseleziona tracce globali»:
        // nel T001 c'era una selezione nelle tracce globali.
        let ex = Exc { gaps: vec![], extra: vec![" > Modifica > Taglia"], en: vec![" > Modifica > Seleziona tracce > Non usate", " > Modifica > Seleziona > Deseleziona tracce globali"], sc: common().sc, mark: vec![] };
        let mut out = Vec::new();
        // Dump della 12.3: titoli portati alla 13 (vedi `up13`).
        let (a, b) = (up13(&clean(&[pick(&logic)], "")), strip_all(&clean(&[pick(&son)], "")));
        cmp(&a, &b, "", true, &ex, &mut out);
        show(&out);
        assert!(out.is_empty());
    }

    #[test]
    fn barra_dei_menu_come_logic_liveloops() {
        let mut app = base_app();
        let before = app.project.clone();
        app.show_live_loops = true;
        crate::liveloops::ensure_scenes(&mut app);
        app.undo.push(before);
        let t = app.selected_track.unwrap();
        crate::liveloops::select_cell(&mut app, 0, t);
        app.ll_multi = vec![(0, t)];
        app.kfocus = "live_loops";
        // Progetto dell'audit 13: ciclo acceso.
        app.project.loop_enabled = true;
        let mut ex = common();
        // Progetto del dump: traccia di strumento selezionata (qui una traccia audio) e due tracce
        // non selezionate; Ripristina a con i salvataggi del Mac.
        ex.extra.extend([
            " > Traccia > Altro > Nuova traccia con strumento successivo",
            " > Traccia > Altro > Nuova traccia con stesso strumento",
            " > Traccia > Altro > Nuova traccia con canale successivo",
            " > Traccia > Altro > Nuova traccia con stesso canale",
            " > Traccia > Nascondi tracce non selezionate",
            " > Traccia > Nascondi traccia non selezionata",
            " > Sonora > Superfici di controllo > Apprendi assegnazione per “Cella Live Loops (colonna 1)”",
        ]);
        ex.en.extend([" > Traccia > Tracce globali > Mostra Tracce globali", " > Traccia > Tracce globali > Configura tracce globali…", " > Traccia > Tracce globali > Mostra traccia globale singola"]);
        ex.mark.push(" > Navigazione > Vai a > Localizzatore sinistro");
        // Progetto del dump con tracce di strumento, una pila somma e regioni; qui una sola
        // traccia audio vuota.
        ex.en.extend([
            " > Modifica > Seleziona tracce > Strumento",
            " > Modifica > Seleziona tracce > Pila somma",
            " > File > Esporta > Tutte le tracce MIDI come file MIDI…",
            " > Traccia > Compatta pila",
            " > Mix > Crea automazione traccia > Crea dissolvenza volume in uscita sull’output principale",
            // Separa per componente (Drummer): non ancora in Sonora.
            " > Modifica > Converti > Separa per componente",
        ]);
        let d = diff("liveloops_cella_vuota_selezionata", &mut app, &ex);
        show(&d);
        assert!(d.is_empty());
    }

    /// Audio + strumento + Session Player (Drummer) con la regione del Session Player selezionata.
    fn three_tracks() -> SonoraApp {
        let mut app = base_app();
        app.new_track_below(engine::InstrumentKind::Synth);
        app.new_track_below(engine::InstrumentKind::SessionPlayer);
        let t = app.selected_track.unwrap();
        app.create_region(t, 0, app.project.ticks_per_bar() * 4);
        let r = app.project.track(t).unwrap().regions[0].id;
        crate::sessionplayer::generate_region(&mut app, r, &Default::default());
        app.select_region(t, r);
        app
    }

    #[test]
    fn barra_dei_menu_come_logic_3tracce_focus_tracce() {
        let mut app = three_tracks();
        // Editor Session Player aperto sotto (nome dell'insieme di schermate «Tracce/Session Player»).
        app.bottom = Some(crate::app::BottomTab::PianoRoll);
        app.pr_editor_tab = 2;
        app.kfocus = "tracks";
        let ex = common();
        let d = diff("3tracce_regione_drummer_focus_tracce", &mut app, &ex);
        show(&d);
        assert!(d.is_empty());
    }

    #[test]
    fn barra_dei_menu_come_logic_3tracce_editor_session_player() {
        let mut app = three_tracks();
        app.bottom = Some(crate::app::BottomTab::PianoRoll);
        app.pr_editor_tab = 2;
        app.kfocus = "piano";
        let mut ex = common();
        // «Esci da Logic Pro» disattivata solo in questo dump (stato transitorio di Logic).
        ex.en.push(" > Sonora > Esci da Sonora");
        // Voce dinamica di Apprendi assegnazione (ultimo comando usato sul Mac).
        ex.extra.push(" > Sonora > Superfici di controllo > Apprendi assegnazione per “Nuova traccia SI Session Player…”");
        let d = diff("3tracce_regione_drummer_editor_SessionPlayer", &mut app, &ex);
        show(&d);
        assert!(d.is_empty());
    }
}

#[cfg(test)]
mod bar_title_tests {
    use super::*;

    /// BUG_04-12: 13 pt, 10 pt per lato, nessun fondo al passaggio del mouse, testo scuro anche
    /// sul menu aperto, pillola grigio chiaro semitrasparente alta 20 pt con estremità tonde.
    #[test]
    fn barra_dei_menu_come_macos() {
        let mut s = egui::Style::default();
        bar_title_style(&mut s);
        assert_eq!(s.spacing.button_padding.x, 10.0);
        assert_eq!(s.spacing.item_spacing.x, 0.0);
        assert_eq!(s.override_font_id.as_ref().map(|f| f.size), Some(13.0));
        for w in [s.visuals.widgets.hovered, s.visuals.widgets.open, s.visuals.widgets.active] {
            assert_eq!(w.weak_bg_fill, egui::Color32::TRANSPARENT);
            assert_eq!(w.fg_stroke.color, crate::theme::MENU_BAR_FG);
        }
        let r = bar_pill_rect(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(50.0, 24.0)));
        assert_eq!((r.width(), r.height(), r.top()), (50.0, 20.0, 2.0));
        assert_eq!(BAR_PILL_R * 2.0, BAR_PILL_H);
        // Sul fondo scuro #1e1e1e la pillola schiarisce (grigio), senza tinta.
        let bg = crate::theme::MENU_BAR_BG;
        let a = BAR_PILL.a() as f32 / 255.0;
        let out = bg.r() as f32 * (1.0 - a) + BAR_PILL.r() as f32;
        assert!(out > 75.0 && out < 100.0, "{out}");
        assert!(BAR_PILL.r() == BAR_PILL.g() && BAR_PILL.g() == BAR_PILL.b());
    }
}
