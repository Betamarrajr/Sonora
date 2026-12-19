//! Plug-In Manager (s4_081): finestra in inglese come in Logic (barra laterale in italiano).
//! Nomi personalizzati e brevi, Hide/Ignore e categorie dell'utente valgono nei menu dei plug-in
//! (`PluginHost::instruments/effects` e `plugins::display_name`).

use crate::app::SonoraApp;
use crate::prefsui as pu;
use eframe::egui::{self, vec2, RichText, Sense, Ui};
use engine::lang::tx;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::RwLock;
use vst3host::PluginInfo;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Entry {
    pub custom_name: String,
    pub short_name: String,
    pub hide: bool,
    pub ignore: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct MgrData {
    pub entries: BTreeMap<String, Entry>,
    /// Categorie dell'utente: nome → plug-in (chiavi).
    pub categories: Vec<(String, Vec<String>)>,
}

static DATA: RwLock<Option<MgrData>> = RwLock::new(None);

fn file() -> PathBuf {
    crate::settings::dir().join("pluginmgr.json")
}

/// Chiave stabile di un plug-in (formato, classe, file).
pub fn key(p: &PluginInfo) -> String {
    format!("{}|{}|{}", p.format.label(), p.class_id, p.path)
}

pub fn data() -> MgrData {
    if let Ok(g) = DATA.read() {
        if let Some(d) = g.as_ref() {
            return d.clone();
        }
    }
    let d: MgrData = std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    if let Ok(mut g) = DATA.write() {
        *g = Some(d.clone());
    }
    d
}

fn store(d: &MgrData) {
    if let Ok(mut g) = DATA.write() {
        *g = Some(d.clone());
    }
    let _ = std::fs::create_dir_all(crate::settings::dir());
    let _ = std::fs::write(file(), serde_json::to_string_pretty(d).unwrap_or_default());
}

fn entry(p: &PluginInfo) -> Entry {
    DATA.read().ok().and_then(|g| g.as_ref().and_then(|d| d.entries.get(&key(p)).cloned())).unwrap_or_default()
}

/// Il plug-in compare nei menu? (né Hide né Ignore).
pub fn visible(p: &PluginInfo) -> bool {
    if DATA.read().map(|g| g.is_none()).unwrap_or(true) {
        data();
    }
    let e = entry(p);
    !e.hide && !e.ignore
}

/// Nome personalizzato, se impostato.
pub fn custom_name(p: &PluginInfo) -> Option<String> {
    let e = entry(p);
    (!e.custom_name.trim().is_empty()).then(|| e.custom_name.trim().to_string())
}

/// Categoria «di fabbrica» dalle sottocategorie VST3 (es. "Fx|Delay" → "Delay").
fn builtin_category(p: &PluginInfo) -> String {
    let parts: Vec<&str> = p.sub_categories.split('|').filter(|s| !s.is_empty() && *s != "Fx" && *s != "Instrument").collect();
    if parts.is_empty() {
        if p.is_instrument { "Instrument".into() } else { "Effect".into() }
    } else {
        parts.join(":")
    }
}

#[derive(Clone, PartialEq, Default)]
enum Side {
    #[default]
    All,
    TopLevel,
    Category(String),
    User(usize),
    Vendor(String),
}

#[derive(Default)]
pub struct MgrUi {
    side: Side,
    search: String,
    sel: Vec<String>,
    sort: (u8, bool),
}

pub fn window(app: &mut SonoraApp, ctx: &egui::Context) {
    let mut open = app.show_plugin_manager;
    let mut d = data();
    let before = d.clone();
    let mut done = false;
    let mut st = ctx.data_mut(|m| m.remove_temp::<std::sync::Arc<std::sync::Mutex<MgrUi>>>(egui::Id::unique("pmgr_ui"))).unwrap_or_default();
    {
        let mut s = st.lock().unwrap();
        egui::Window::new("Plug-In Manager").id(egui::Id::unique("pmgr")).open(&mut open).collapsible(false).default_size([1050.0, 500.0]).resizable(true).show(ctx, |ui| {
            pu::apply_style(ui);
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, "Restore Default Settings").on_hover_text(tx("Toglie nomi personalizzati, Hide, Ignore e categorie dell'utente", "Removes custom names, Hide, Ignore and user categories")).clicked() {
                    d = MgrData::default();
                }
                if let Some((n, t, cur)) = &app.plugins.scan_progress {
                    ui.spinner();
                    ui.label(format!("{}/{} · {}", n + 1, t, cur));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::TextEdit::singleline(&mut s.search).hint_text(tx("Cerca plugin", "Search plug-ins")).desired_width(170.0));
                });
            });
            ui.add_space(4.0);
            let h = (ui.available_height() - 40.0).max(300.0);
            ui.horizontal_top(|ui| {
                // ---- barra laterale
                ui.allocate_ui(vec2(175.0, h), |ui| {
                    egui::ScrollArea::vertical().id_salt("pmgr_side").max_height(h).show(ui, |ui| sidebar(app, ui, &mut s, &mut d));
                });
                ui.separator();
                // ---- tabella
                ui.allocate_ui(vec2(ui.available_width(), h), |ui| table(app, ui, &mut s, &mut d, h));
            });
            ui.separator();
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, "Disable Failed Audio Units").on_hover_text(tx("Ignora i plug-in la cui convalida non è riuscita", "Ignore plug-ins that failed validation")).clicked() {
                    for (p, _) in &app.plugins.failed_scans {
                        d.entries.entry(format!("failed|{p}")).or_default().ignore = true;
                    }
                }
                if ui.add_enabled(!s.sel.is_empty() && !app.plugins.scanning(), crate::theme::btnw(ui, "Reset & Rescan Selection")).on_hover_text(tx("Ripete la convalida dei plug-in", "Revalidates the plug-ins")).clicked() {
                    app.plugins.start_scan(Vec::new());
                }
                if ui.add_enabled(!app.plugins.scanning(), crate::theme::btnw(ui, "Full Audio Unit Reset")).on_hover_text(tx("Cerca e convalida di nuovo tutti i plug-in (VST3, VST2, CLAP)", "Scans and validates all plug-ins again (VST3, VST2, CLAP)")).clicked() {
                    app.plugins.start_scan(Vec::new());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(crate::theme::btnw(ui, "Done").min_size(vec2(60.0, 18.0))).clicked() {
                        done = true;
                    }
                });
            });
        });
    }
    ctx.data_mut(|m| m.insert_temp(egui::Id::unique("pmgr_ui"), std::mem::take(&mut st)));
    if d != before {
        store(&d);
    }
    app.show_plugin_manager = open && !done;
}

fn sidebar(app: &SonoraApp, ui: &mut Ui, s: &mut MgrUi, d: &mut MgrData) {
    let item = |ui: &mut Ui, s: &mut MgrUi, v: Side, l: &str| -> egui::Response {
        let r = ui.add(crate::theme::selb(ui, s.side == v, l).min_size(vec2(165.0, 18.0)));
        if r.clicked() {
            s.side = v;
        }
        r
    };
    item(ui, s, Side::All, tx("Mostra tutti", "Show All"));
    item(ui, s, Side::TopLevel, tx("Livello superiore", "Top Level"));
    ui.horizontal(|ui| {
        ui.label(RichText::new(tx("Categoria", "Category")).size(11.0).color(pu::pal(ui).dim));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("+").on_hover_text(tx("Nuova categoria", "New Category")).clicked() {
                let n = d.categories.len() + 1;
                d.categories.push((engine::tf!("Categoria {}", "Category {}", n), Vec::new()));
            }
        });
    });
    // Categorie dell'utente (destinazione del trascinamento dei plug-in dalla tabella).
    let mut del = None;
    for i in 0..d.categories.len() {
        let name = d.categories[i].0.clone();
        let r = item(ui, s, Side::User(i), &name);
        if let Some(keys) = r.dnd_release_payload::<Vec<String>>() {
            for k in keys.iter() {
                if !d.categories[i].1.contains(k) {
                    d.categories[i].1.push(k.clone());
                }
            }
        }
        r.context_menu(|ui| {
            ui.text_edit_singleline(&mut d.categories[i].0);
            if crate::theme::btn(ui, tx("Elimina", "Delete")).clicked() {
                del = Some(i);
                ui.close();
            }
        });
    }
    if let Some(i) = del {
        d.categories.remove(i);
        s.side = Side::All;
    }
    let mut cats: Vec<String> = app.plugins.catalog.iter().map(builtin_category).collect();
    cats.sort();
    cats.dedup();
    for c in cats {
        item(ui, s, Side::Category(c.clone()), &c);
    }
    ui.label(RichText::new(tx("Produttore", "Manufacturer")).size(11.0).color(pu::pal(ui).dim));
    let mut vendors: Vec<String> = app.plugins.catalog.iter().map(|p| p.vendor.clone()).collect();
    vendors.sort_by_key(|v| v.to_lowercase());
    vendors.dedup();
    for v in vendors {
        item(ui, s, Side::Vendor(v.clone()), &v);
    }
}

fn table(app: &SonoraApp, ui: &mut Ui, s: &mut MgrUi, d: &mut MgrData, h: f32) {
    let q = s.search.to_lowercase();
    let in_user: Vec<String> = d.categories.iter().flat_map(|c| c.1.iter().cloned()).collect();
    let mut rows: Vec<&PluginInfo> = app
        .plugins
        .catalog
        .iter()
        .filter(|p| match &s.side {
            Side::All => true,
            Side::TopLevel => !in_user.contains(&key(p)),
            Side::Category(c) => builtin_category(p) == *c,
            Side::User(i) => d.categories.get(*i).is_some_and(|c| c.1.contains(&key(p))),
            Side::Vendor(v) => p.vendor == *v,
        })
        .filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q) || p.vendor.to_lowercase().contains(&q))
        .collect();
    let (col, asc) = s.sort;
    rows.sort_by(|a, b| {
        let o = match col {
            1 => (a.vendor.to_lowercase(), a.name.to_lowercase()).cmp(&(b.vendor.to_lowercase(), b.name.to_lowercase())),
            2 => (a.is_instrument, a.name.to_lowercase()).cmp(&(b.is_instrument, b.name.to_lowercase())),
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        };
        if asc { o } else { o.reverse() }
    });
    let heads = ["Name", "Custom Name", "Short Name", "Type", "Manufacturer", "Version", "Compatibility", "Hide", "Ignore"];
    let widths = [190.0, 110.0, 95.0, 80.0, 110.0, 60.0, 150.0, 45.0, 45.0];
    ui.horizontal(|ui| {
        for (i, hname) in heads.iter().enumerate() {
            let sc = match i {
                0 => Some(0u8),
                3 => Some(2),
                4 => Some(1),
                _ => None,
            };
            let arrow = if sc == Some(col) { if asc { " ▴" } else { " ▾" } } else { "" };
            let r = ui.add_sized([widths[i], 16.0], egui::Label::new(RichText::new(format!("{hname}{arrow}")).size(11.0).strong()).sense(Sense::click()));
            if let (Some(c), true) = (sc, r.clicked()) {
                s.sort = if s.sort.0 == c { (c, !s.sort.1) } else { (c, true) };
            }
        }
    });
    ui.separator();
    egui::ScrollArea::vertical().id_salt("pmgr_tab").max_height(h - 30.0).auto_shrink([false, false]).show(ui, |ui| {
        for (n, p) in rows.iter().enumerate() {
            let k = key(p);
            let e = d.entries.entry(k.clone()).or_default();
            let sel = s.sel.contains(&k);
            let rr = ui.horizontal(|ui| {
                let r = ui.add_sized([widths[0], 18.0], crate::theme::selb(ui, sel, egui::RichText::new(&p.name)).truncate());
                if r.clicked() {
                    if ui.input(|i| i.modifiers.command || i.modifiers.shift) {
                        if sel {
                            s.sel.retain(|x| *x != k);
                        } else {
                            s.sel.push(k.clone());
                        }
                    } else {
                        s.sel = vec![k.clone()];
                    }
                }
                // Trascina sulle categorie della barra laterale.
                if r.drag_started() {
                    let keys = if sel { s.sel.clone() } else { vec![k.clone()] };
                    r.dnd_set_drag_payload(keys);
                }
                ui.add(egui::TextEdit::singleline(&mut e.custom_name).desired_width(widths[1] - 6.0));
                ui.add(egui::TextEdit::singleline(&mut e.short_name).desired_width(widths[2] - 6.0).char_limit(12));
                ui.add_sized([widths[3], 18.0], egui::Label::new(if p.is_instrument { "Instrument" } else { "Effect" }));
                ui.add_sized([widths[4], 18.0], egui::Label::new(&p.vendor).truncate());
                ui.add_sized([widths[5], 18.0], egui::Label::new(p.format.label()));
                ui.add_sized([widths[6], 18.0], egui::Label::new(tx("convalidato correttamente", "successfully validated")).truncate());
                ui.allocate_ui(vec2(widths[7], 18.0), |ui| pu::check(ui, &mut e.hide, ""));
                ui.allocate_ui(vec2(widths[8], 18.0), |ui| pu::check(ui, &mut e.ignore, ""));
            });
            if n % 2 == 1 {
                ui.painter().rect_filled(rr.response.rect, 0.0, pu::pal(ui).stripe.gamma_multiply(0.25));
            }
        }
        for (path, err) in &app.plugins.failed_scans {
            ui.horizontal(|ui| {
                let name = std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                ui.add_sized([widths[0], 18.0], egui::Label::new(RichText::new(name).color(pu::pal(ui).dim)).truncate());
                ui.add_space(widths[1] + widths[2] + widths[3] + widths[4] + widths[5] + 20.0);
                ui.add_sized([widths[6], 18.0], egui::Label::new(RichText::new(tx("convalida non riuscita", "validation failed")).color(crate::theme::METER_RED)).truncate()).on_hover_text(err);
                let e = d.entries.entry(format!("failed|{path}")).or_default();
                ui.add_space(widths[7]);
                ui.allocate_ui(vec2(widths[8], 18.0), |ui| pu::check(ui, &mut e.ignore, ""));
            });
        }
        if rows.is_empty() && app.plugins.failed_scans.is_empty() {
            ui.label(RichText::new(tx("Nessun plug-in: usa Full Audio Unit Reset per cercarli.", "No plug-ins: use Full Audio Unit Reset to scan.")).color(pu::pal(ui).dim));
        }
    });
    // Le voci senza modifiche non si salvano.
    d.entries.retain(|_, e| *e != Entry::default());
}
