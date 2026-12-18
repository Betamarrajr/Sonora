//! Menu delle tracce come in Logic: menu contestuale dell'intestazione e comandi del menu Traccia
//! (nuove tracce con lo stesso channel strip, riassegnazione, ordinamento, ricerca, nascondi…).

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, Color32, Ui, vec2};
use engine::lang::tx;
use engine::{Instrument, InstrumentKind, StackKind};

/// Tavolozza dei colori delle tracce (Assign Track Color).
pub const PALETTE: [[u8; 3]; 32] = [
    [232, 72, 72],
    [240, 120, 64],
    [240, 176, 64],
    [232, 216, 72],
    [176, 216, 72],
    [92, 201, 120],
    [64, 190, 160],
    [70, 200, 200],
    [74, 158, 255],
    [90, 120, 240],
    [130, 100, 240],
    [176, 120, 230],
    [210, 110, 220],
    [230, 120, 180],
    [230, 90, 130],
    [160, 170, 90],
    [150, 50, 50],
    [160, 80, 40],
    [160, 120, 40],
    [150, 140, 50],
    [110, 140, 50],
    [50, 130, 80],
    [40, 120, 110],
    [40, 120, 130],
    [40, 100, 170],
    [60, 80, 160],
    [90, 70, 160],
    [120, 80, 150],
    [140, 70, 140],
    [150, 80, 120],
    [150, 60, 90],
    [120, 120, 120],
];

impl SonoraApp {
    /// Clear/Recall Solo: toglie tutti i solo ricordandoli, o li richiama.
    pub fn clear_recall_solo(&mut self) {
        if self.project.any_solo() {
            self.solo_recall = self.project.tracks.iter().filter(|t| t.solo).map(|t| t.id).collect();
            for t in self.project.tracks.iter_mut() {
                t.solo = false;
            }
        } else {
            let ids = std::mem::take(&mut self.solo_recall);
            for t in self.project.tracks.iter_mut() {
                t.solo = ids.contains(&t.id);
            }
            self.solo_recall = ids;
        }
    }

    /// Sposta la traccia (con le sue secondarie se è uno stack) prima di `before` (None = in fondo).
    /// Con `copy` crea invece una traccia con lo stesso channel strip, le regioni selezionate e l'automazione.
    pub fn move_track(&mut self, id: u64, before: Option<u64>, copy: bool) {
        if before == Some(id) {
            return;
        }
        if copy {
            let owner = self.project.channel_owner(id);
            let Some(src) = self.project.track(owner).cloned() else { return };
            if src.stack.is_some() || src.vca {
                return;
            }
            let ch = self.project.track(id).map(|t| t.params.midi_out_channel).unwrap_or(1);
            self.selected_track = Some(id);
            let nid = self.make_shared_track(owner, &src, ch);
            let sel = self.selected_region_ids();
            let (regions, auto) = self.project.track(id).map(|t| (t.regions.iter().filter(|r| sel.contains(&r.id)).cloned().collect::<Vec<_>>(), t.automation.clone())).unwrap_or_default();
            let regions: Vec<engine::Region> = regions
                .into_iter()
                .map(|mut r| {
                    r.id = self.project.alloc_id();
                    r
                })
                .collect();
            if let Some(t) = self.project.track_mut(nid) {
                t.regions = regions;
                t.automation = auto;
            }
            self.move_track(nid, before, false);
            self.selected_track = Some(nid);
            self.track_sel = vec![nid];
            return;
        }
        let Some(from) = self.project.tracks.iter().position(|t| t.id == id) else { return };
        let mut n = 1;
        if self.project.tracks[from].stack.is_some() {
            while from + n < self.project.tracks.len() && self.project.tracks[from + n].parent == Some(id) {
                n += 1;
            }
        }
        if before.is_some_and(|b| self.project.tracks[from..from + n].iter().any(|t| t.id == b)) {
            return;
        }
        let mut block: Vec<engine::Track> = self.project.tracks.drain(from..from + n).collect();
        let at = before.and_then(|b| self.project.tracks.iter().position(|t| t.id == b)).unwrap_or(self.project.tracks.len());
        // Fra le secondarie di uno stack la traccia entra nello stack; fuori ne esce.
        let new_parent = if block[0].stack.is_some() { None } else { self.project.tracks.get(at).and_then(|t| t.parent) };
        block[0].parent = new_parent;
        for (k, t) in block.into_iter().enumerate() {
            self.project.tracks.insert(at + k, t);
        }
    }

    /// Clic sull'intestazione: Shift = tracce adiacenti, Ctrl = non adiacenti, Alt = senza
    /// selezionare le regioni. Senza modificatori la traccia e le sue regioni vengono selezionate
    /// (o quelle nel ciclo), come in Logic.
    pub fn click_track_mods(&mut self, id: u64, shift: bool, cmd: bool, alt: bool) {
        if shift {
            let order: Vec<u64> = self.project.tracks.iter().filter(|t| !t.channel_only).map(|t| t.id).collect();
            let from = self.selected_track.and_then(|s| order.iter().position(|x| *x == s)).unwrap_or(0);
            let to = order.iter().position(|x| *x == id).unwrap_or(from);
            let (a, b) = (from.min(to), from.max(to));
            self.track_sel = order[a..=b].to_vec();
            if self.selected_track.is_none() {
                self.selected_track = Some(id);
            }
            return;
        }
        if cmd {
            self.click_track(id, true);
            return;
        }
        self.click_track(id, false);
        if !alt && self.editing.select_regions_on_track {
            let cycle = self.project.loop_enabled.then_some((self.project.loop_start, self.project.loop_end));
            let regions: Vec<u64> = self.project.track(id).map(|t| t.regions.iter().filter(|r| cycle.is_none_or(|(a, b)| r.start < b && r.end() > a)).map(|r| r.id).collect()).unwrap_or_default();
            self.clear_region_selection();
            for r in regions {
                self.toggle_region_selection(id, r);
            }
            self.selected_track = Some(id);
        }
    }

    /// Tracce selezionate (o quella con il fuoco).
    pub fn selected_tracks(&self) -> Vec<u64> {
        let mut v: Vec<u64> = self.track_sel.clone();
        if v.is_empty() {
            v.extend(self.selected_track);
        }
        v.retain(|id| self.project.track(*id).is_some());
        v
    }

    fn insert_track_after(&mut self, after: u64, mut t: engine::Track) -> u64 {
        let id = t.id;
        // Dentro uno stack la nuova traccia resta nello stack.
        t.parent = self.project.track(after).and_then(|a| if a.stack.is_some() { None } else { a.parent });
        let mut at = self.project.tracks.iter().position(|x| x.id == after).map(|i| i + 1).unwrap_or(self.project.tracks.len());
        // Dopo le secondarie di uno stack.
        if self.project.track(after).is_some_and(|a| a.stack.is_some()) {
            while at < self.project.tracks.len() && self.project.tracks[at].parent == Some(after) {
                at += 1;
            }
        }
        self.project.tracks.insert(at, t);
        id
    }

    /// Track > Other > New Track With Same Channel (Alt+clic sul pulsante Duplica).
    pub fn new_track_same_channel(&mut self) {
        let Some(sel) = self.selected_track else { return };
        let owner = self.project.channel_owner(sel);
        let Some(src) = self.project.track(owner).cloned() else { return };
        if src.stack.is_some() || src.vca || src.channel_only {
            return;
        }
        let ch = self.project.track(sel).map(|t| t.params.midi_out_channel).unwrap_or(1);
        let id = self.make_shared_track(owner, &src, ch);
        self.selected_track = Some(id);
        self.track_sel = vec![id];
        self.status = tx("Nuova traccia con stesso canale", "New Track With Same Channel").into();
    }

    pub(crate) fn make_shared_track(&mut self, owner: u64, src: &engine::Track, channel: u8) -> u64 {
        let id = self.project.alloc_id();
        let mut t = src.clone();
        t.id = id;
        t.regions.clear();
        t.alternatives.clear();
        t.alt_active = 0;
        t.automation.clear();
        t.frozen = None;
        t.solo = false;
        t.channel_of = Some(owner);
        t.params.midi_out_channel = channel;
        t.notes.clear();
        t.rec_armed = false;
        t.input_monitor = false;
        if let Instrument::Audio(p) = &mut t.instrument {
            p.armed = false;
            p.monitor = false;
        }
        let after = self.selected_track.unwrap_or(owner);
        self.insert_track_after(after, t)
    }

    /// Track > Other > New Track With Next Channel: con uno strumento plug-in (multitimbrico)
    /// usa lo stesso channel strip sul canale MIDI successivo; altrimenti un nuovo channel strip.
    pub fn new_track_next_channel(&mut self) {
        let Some(sel) = self.selected_track else { return };
        let owner = self.project.channel_owner(sel);
        let Some(src) = self.project.track(owner).cloned() else { return };
        if matches!(src.instrument, Instrument::Plugin(_)) {
            let used = std::iter::once(src.params.midi_out_channel).chain(self.project.tracks.iter().filter(|t| t.channel_of == Some(owner)).map(|t| t.params.midi_out_channel)).max().unwrap_or(1).max(1);
            let id = self.make_shared_track(owner, &src, (used + 1).min(16));
            self.selected_track = Some(id);
            self.track_sel = vec![id];
            self.status = engine::tf!("Nuova traccia sul canale MIDI {}", "New track on MIDI channel {}", (used + 1).min(16));
        } else {
            let kind = src.kind();
            let id = self.project.add_track(if kind == InstrumentKind::Aux { InstrumentKind::Synth } else { kind });
            if let Some(t) = self.project.tracks.pop() {
                self.insert_track_after(sel, t);
            }
            self.selected_track = Some(id);
            self.track_sel = vec![id];
        }
    }

    /// Track > Other > New Track For Selected Regions: le regioni selezionate passano su nuove tracce
    /// (una per traccia di origine) che usano lo stesso channel strip.
    pub fn new_track_for_selected_regions(&mut self) {
        let sel = self.selected_region_ids();
        if sel.is_empty() {
            self.status = tx("Seleziona delle regioni", "Select some regions").into();
            return;
        }
        let sources: Vec<u64> = self.project.tracks.iter().filter(|t| t.regions.iter().any(|r| sel.contains(&r.id))).map(|t| t.id).collect();
        let mut last = None;
        for src_id in sources {
            let owner = self.project.channel_owner(src_id);
            let Some(src) = self.project.track(owner).cloned() else { continue };
            let ch = self.project.track(src_id).map(|t| t.params.midi_out_channel).unwrap_or(1);
            self.selected_track = Some(src_id);
            let id = self.make_shared_track(owner, &src, ch);
            let moved: Vec<engine::Region> = self
                .project
                .track_mut(src_id)
                .map(|t| {
                    let (m, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut t.regions).into_iter().partition(|r| sel.contains(&r.id));
                    t.regions = keep;
                    m
                })
                .unwrap_or_default();
            if let Some(t) = self.project.track_mut(id) {
                t.regions = moved;
            }
            last = Some(id);
        }
        if let Some(id) = last {
            self.selected_track = Some(id);
        }
    }

    /// Track > Other > New Track For Overlapped Regions: le regioni sovrapposte vengono distribuite
    /// su nuove tracce con lo stesso channel strip.
    pub fn new_track_for_overlapped_regions(&mut self) {
        let mut moved_any = false;
        for src_id in self.selected_tracks() {
            let Some(t) = self.project.track(src_id).cloned() else { continue };
            let mut regs = t.regions.clone();
            regs.sort_by_key(|r| (r.start, r.id));
            // Corsie: ogni regione nella prima corsia libera.
            let mut lanes: Vec<(u64, Vec<u64>)> = Vec::new();
            for r in &regs {
                match lanes.iter_mut().find(|(end, _)| *end <= r.start) {
                    Some(l) => {
                        l.0 = r.end();
                        l.1.push(r.id);
                    }
                    None => lanes.push((r.end(), vec![r.id])),
                }
            }
            if lanes.len() < 2 {
                continue;
            }
            let owner = self.project.channel_owner(src_id);
            let Some(src) = self.project.track(owner).cloned() else { continue };
            self.selected_track = Some(src_id);
            for (_, ids) in lanes.into_iter().skip(1).rev() {
                let id = self.make_shared_track(owner, &src, t.params.midi_out_channel);
                let moved: Vec<engine::Region> = self
                    .project
                    .track_mut(src_id)
                    .map(|tt| {
                        let (m, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut tt.regions).into_iter().partition(|r| ids.contains(&r.id));
                        tt.regions = keep;
                        m
                    })
                    .unwrap_or_default();
                if let Some(nt) = self.project.track_mut(id) {
                    nt.regions = moved;
                }
                moved_any = true;
            }
        }
        if !moved_any {
            self.status = tx("Nessuna regione sovrapposta", "No overlapped regions").into();
        }
    }

    /// Riassegna la traccia al channel strip di `target` (Alt: tutte le tracce che usano lo stesso).
    pub fn reassign_track(&mut self, id: u64, target: u64, all: bool) {
        let old = self.project.channel_owner(id);
        let target = self.project.channel_owner(target);
        if old == target || !self.project.channel_users(id).is_empty() {
            return;
        }
        self.plugins.store_states(&mut self.project);
        let ids: Vec<u64> = if all { self.project.tracks.iter().filter(|t| self.project.channel_owner(t.id) == old && t.id != old).map(|t| t.id).chain(std::iter::once(id)).collect() } else { vec![id] };
        let Some(src) = self.project.track(target).cloned() else { return };
        for tid in ids {
            if tid == target {
                continue;
            }
            if let Some(t) = self.project.track_mut(tid) {
                let keep = (t.id, t.name.clone(), std::mem::take(&mut t.regions), std::mem::take(&mut t.alternatives), t.alt_active, t.params.clone(), std::mem::take(&mut t.notes), t.color, t.parent);
                *t = src.clone();
                t.id = keep.0;
                t.name = keep.1;
                t.regions = keep.2;
                t.alternatives = keep.3;
                t.alt_active = keep.4;
                t.params = keep.5;
                t.notes = keep.6;
                t.color = keep.7;
                t.parent = keep.8;
                t.channel_of = Some(target);
                t.automation.clear();
                t.solo = false;
            }
        }
    }

    /// Track > Delete Unused Tracks: tracce senza regioni (non stack, non canali condivisi).
    pub fn delete_unused_tracks(&mut self) {
        let unused: Vec<u64> = self
            .project
            .tracks
            .iter()
            .filter(|t| t.regions.is_empty() && t.alternatives.iter().all(|a| a.regions.is_empty()) && t.stack.is_none() && !t.channel_only && !t.vca && !t.is_aux_channel() && self.project.channel_users(t.id).is_empty())
            .map(|t| t.id)
            .collect();
        let n = unused.len();
        self.pending_track_delete.extend(unused);
        self.status = engine::tf!("{n} tracce inutilizzate eliminate", "{n} unused tracks deleted");
    }

    /// Track > Sort Tracks By.
    pub fn sort_tracks(&mut self, by: u8) {
        // Si ordinano i "blocchi": traccia principale con le sue secondarie (stack).
        let mut blocks: Vec<Vec<engine::Track>> = Vec::new();
        for t in self.project.tracks.drain(..) {
            if t.parent.is_some() && !blocks.is_empty() {
                blocks.last_mut().unwrap().push(t);
            } else {
                blocks.push(vec![t]);
            }
        }
        let key = |b: &Vec<engine::Track>| -> (String, i64) {
            let t = &b[0];
            match by {
                0 => (String::new(), t.params.midi_out_channel as i64),
                1 => (
                    String::new(),
                    match t.output {
                        engine::Output::Master => -1,
                        engine::Output::Bus(x) => x as i64,
                        engine::Output::None => -2,
                        engine::Output::Surround => -3,
                        engine::Output::Object => -4,
                    },
                ),
                2 => (
                    String::new(),
                    match &t.instrument {
                        Instrument::Audio(p) => p.input as i64,
                        _ => 999,
                    },
                ),
                3 => (
                    match &t.instrument {
                        Instrument::Plugin(p) => p.name.to_lowercase(),
                        Instrument::Synth(_) => "synth".into(),
                        Instrument::Drums(_) => "drums".into(),
                        Instrument::Audio(_) => "audio".into(),
                        Instrument::Aux => "aux".into(),
                        Instrument::SessionPlayer(_) => "session player".into(),
                    },
                    0,
                ),
                4 => (t.name.to_lowercase(), 0),
                // Data di creazione: gli id crescono a ogni nuova traccia.
                6 => (String::new(), t.id as i64),
                _ => (String::new(), if b.iter().any(|x| !x.regions.is_empty()) { 0 } else { 1 }),
            }
        };
        blocks.sort_by_key(key);
        // Gli aux e i VCA (solo nel mixer) restano in fondo.
        blocks.sort_by_key(|b| b[0].channel_only);
        self.project.tracks = blocks.into_iter().flatten().collect();
    }

    /// Track > Hide Selected Tracks (Ctrl+Alt+H) / Hide Unselected Tracks.
    pub fn hide_tracks(&mut self, selected: bool) {
        let sel = self.selected_tracks();
        for t in self.project.tracks.iter_mut().filter(|t| !t.channel_only) {
            if sel.contains(&t.id) == selected {
                t.hidden = true;
            }
        }
        self.hide_view = false;
        self.fix_selection_pub();
    }

    pub fn unhide_all(&mut self) {
        for t in self.project.tracks.iter_mut() {
            t.hidden = false;
        }
    }

    /// La traccia è visibile nell'area delle tracce?
    pub fn track_visible(&self, t: &engine::Track) -> bool {
        !self.project.track_hidden(t) && (self.hide_view || !t.hidden)
    }

    /// Duplica le tracce selezionate: 0 = impostazioni (vuota), 1 = impostazioni e contenuto,
    /// 2 = stesso strumento (channel strip).
    pub fn duplicate_tracks(&mut self, mode: u8) {
        if mode == 2 {
            self.new_track_same_channel();
            return;
        }
        let sel = self.selected_tracks();
        let mut last = None;
        for id in sel {
            self.selected_track = Some(id);
            self.duplicate_track();
            let new = self.selected_track;
            if mode == 1 {
                if let (Some(n), Some(src)) = (new, self.project.track(id).cloned()) {
                    let mut regions = src.regions.clone();
                    for r in &mut regions {
                        r.id = self.project.alloc_id();
                    }
                    if let Some(t) = self.project.track_mut(n) {
                        t.regions = regions;
                        t.automation = src.automation.clone();
                    }
                }
            }
            // Le tracce pronte o monitorate passano alla copia.
            if let (Some(n), Some(i)) = (new, self.project.tracks.iter().position(|t| t.id == id)) {
                let (armed, mon) = match &self.project.tracks[i].instrument {
                    Instrument::Audio(p) => (p.armed, p.monitor),
                    _ => (self.project.tracks[i].rec_armed, self.project.tracks[i].input_monitor),
                };
                if armed || mon {
                    let t = &mut self.project.tracks[i];
                    match &mut t.instrument {
                        Instrument::Audio(p) => {
                            p.armed = false;
                            p.monitor = false;
                        }
                        _ => {
                            t.rec_armed = false;
                            t.input_monitor = false;
                        }
                    }
                    if let Some(nt) = self.project.track_mut(n) {
                        match &mut nt.instrument {
                            Instrument::Audio(p) => {
                                p.armed = armed;
                                p.monitor = mon;
                            }
                            _ => {
                                nt.rec_armed = armed;
                                nt.input_monitor = mon;
                            }
                        }
                    }
                }
            }
            last = new;
        }
        if let Some(l) = last {
            self.selected_track = Some(l);
            self.track_sel = vec![l];
        }
    }

    /// Nuova traccia vuota dello stesso tipo (Alt+Shift+clic su «+») o del tipo opposto (Ctrl+Shift+clic).
    pub fn new_empty_track(&mut self, opposite: bool) {
        let audio = self.selected_track.and_then(|t| self.project.track(t)).is_some_and(|t| t.is_audio());
        let kind = if audio != opposite { InstrumentKind::Audio } else { InstrumentKind::Synth };
        let id = self.project.add_track(kind);
        if let (Some(sel), Some(t)) = (self.selected_track, self.project.tracks.pop()) {
            self.insert_track_after(sel, t);
        } else if let Some(t) = self.project.track_mut(id) {
            let _ = t;
        }
        self.selected_track = Some(id);
        self.track_sel = vec![id];
    }

    /// Rinomina più tracce: se il nome finisce con un numero, aumenta a ogni traccia.
    pub fn rename_tracks(&mut self, ids: &[u64], name: &str) {
        let name = name.trim();
        let digits = name.chars().rev().take_while(|c| c.is_ascii_digit()).count();
        let (base, start) = if digits > 0 { (&name[..name.len() - digits], name[name.len() - digits..].parse::<u64>().unwrap_or(1)) } else { (name, 0) };
        for (k, id) in ids.iter().enumerate() {
            if let Some(t) = self.project.track_mut(*id) {
                t.name = if digits > 0 { format!("{base}{}", start + k as u64) } else { name.to_string() };
            }
        }
    }
}

/// Menu contestuale dell'intestazione (Ctrl+clic in Logic, clic destro qui).
/// Voce di menu con la scorciatoia del comando (se assegnata).
fn act(ui: &mut Ui, app: &SonoraApp, label: &str, a: crate::keys::Action) -> bool {
    ui.add(crate::theme::btnw(ui, label).shortcut_text(app.keys.text(a))).clicked()
}

fn act_enabled(ui: &mut Ui, app: &SonoraApp, on: bool, label: &str, a: crate::keys::Action) -> bool {
    ui.add_enabled(on, crate::theme::btnw(ui, label).shortcut_text(app.keys.text(a))).clicked()
}

/// Menu contestuale di un'intestazione di traccia, nell'ordine di Logic Pro 12.
pub fn header_menu(app: &mut SonoraApp, ui: &mut Ui, id: u64) {
    use crate::keys::Action as A;
    let Some(t) = app.project.track(id).cloned() else { return };
    if !app.track_sel.contains(&id) {
        app.click_track(id, false);
    }
    let sel = app.selected_tracks();
    let ctx = ui.ctx().clone();
    ui.set_min_width(300.0);
    let can_reassign = !t.vca && t.stack.is_none() && app.project.channel_users(id).is_empty();
    ui.add_enabled_ui(can_reassign, |ui| {
        crate::theme::menu_btn(ui, tx("Riassegna traccia", "Reassign Track"), |ui| {
            let owner = app.project.channel_owner(id);
            let choices: Vec<(u64, String)> =
                app.project.tracks.iter().filter(|o| o.channel_of.is_none() && o.stack.is_none() && !o.vca && o.is_audio() == t.is_audio() && !o.is_aux_channel()).map(|o| (o.id, o.name.clone())).collect();
            for (cid, name) in choices {
                if crate::theme::sel_label(ui, cid == owner, name).clicked() {
                    let all = ui.input(|i| i.modifiers.alt);
                    app.reassign_track(id, cid, all);
                    ui.close();
                }
            }
            // Fase 21: oggetti assegnabili dell'Environment.
            ui.separator();
            crate::envui::reassign_menu(app, ui, id);
        });
    });
    ui.separator();
    if act(ui, app, tx("Nuova traccia audio", "New Audio Track"), A::NewAudioTrack) {
        app.new_track_below(InstrumentKind::Audio);
        ui.close();
    }
    if act(ui, app, tx("Nuova traccia di strumento software", "New Software Instrument Track"), A::NewInstrumentTrack) {
        app.new_track_below(InstrumentKind::Synth);
        ui.close();
    }
    if crate::theme::btn(ui, tx("Nuova traccia SI Session Player…", "New Session Player SI Track…")).clicked() {
        app.open_new_session_player();
        ui.close();
    }
    if act(ui, app, tx("Nuova traccia MIDI esterno", "New External MIDI Track"), A::NewExternalMidiTrack) {
        app.run_action(&ui.ctx().clone(), A::NewExternalMidiTrack);
        ui.close();
    }
    if act(ui, app, tx("Nuova traccia con impostazioni duplicate", "New Track With Duplicate Settings"), A::DuplicateTrack) {
        app.duplicate_tracks(0);
        ui.close();
    }
    if act(ui, app, tx("Nuova traccia con impostazioni e contenuti duplicati", "New Track With Duplicate Settings and Content"), A::DuplicateTrackContent) {
        app.duplicate_tracks(1);
        ui.close();
    }
    ui.separator();
    if sel.len() > 1 {
        if crate::theme::btn(ui, engine::tf!("Rinomina {} tracce…", "Rename {} Tracks…", sel.len())).clicked() {
            app.rename_many = Some(t.name.clone());
            ui.close();
        }
    } else if act(ui, app, tx("Rinomina traccia", "Rename Track"), A::RenameTrack) {
        app.rename = Some((crate::app::RenameTarget::Track(id), t.name.clone()));
        ui.close();
    }
    if act(ui, app, tx("Elimina traccia", "Delete Track"), A::DeleteTrack) {
        app.pending_track_delete.extend(sel.clone());
        ui.close();
    }
    if act(ui, app, tx("Elimina tracce non usate", "Delete Unused Tracks"), A::DeleteUnusedTracks) {
        app.delete_unused_tracks();
        ui.close();
    }
    ui.separator();
    if act_enabled(ui, app, t.stack.is_none() && t.parent.is_none(), tx("Crea pila di tracce…", "Create Track Stack…"), A::CreateStack) {
        app.stack_dialog = Some(StackKind::Folder);
        ui.close();
    }
    let main = if t.stack.is_some() { Some(id) } else { t.parent };
    if act_enabled(ui, app, main.is_some(), tx("Compatta pila", "Flatten Stack"), A::FlattenStack) {
        if let Some(m) = main {
            app.project.flatten_stack(m);
            app.fix_selection_pub();
        }
        ui.close();
    }
    let folder = main.is_some_and(|m| app.project.track(m).is_some_and(|x| x.stack == Some(StackKind::Folder)));
    if ui.add_enabled(folder, crate::theme::btnw(ui, tx("Converti pila cartella in pila somma", "Convert Folder Stack to Summing Stack"))).clicked() {
        if let Some(m) = main {
            app.project.convert_to_summing(m);
        }
        ui.close();
    }
    ui.separator();
    if act(ui, app, tx("Nascondi traccia selezionata", "Hide Selected Track"), A::HideSelected) {
        app.hide_tracks(true);
        ui.close();
    }
    if act(ui, app, tx("Nascondi traccia non selezionata", "Hide Unselected Track"), A::HideUnselected) {
        app.hide_tracks(false);
        ui.close();
    }
    if act_enabled(ui, app, app.project.tracks.iter().any(|x| x.hidden), tx("Mostra tutte le tracce", "Unhide All Tracks"), A::UnhideAll) {
        app.unhide_all();
        ui.close();
    }
    if act(ui, app, tx("Mostra/nascondi vista", "Toggle Hide View"), A::ToggleHideView) {
        app.hide_view = !app.hide_view;
        ui.close();
    }
    ui.separator();
    if act(ui, app, tx("Assegna colore traccia…", "Assign Track Color…"), A::AssignTrackColor) {
        app.win_color = true;
        ui.close();
    }
    crate::theme::menu_btn(ui, tx("Assegna icona traccia…", "Assign Track Icon…"), |ui| {
        if let Some(n) = crate::icons::palette(ui, t.icon, Color32::from_gray(215)) {
            for s in &sel {
                if let Some(tt) = app.project.track_mut(*s) {
                    tt.icon = n;
                }
            }
            ui.close();
        }
    });
    ui.separator();
    header_config_items(app, ui, &ctx);
}

/// Voci comuni sulla configurazione delle intestazioni (anche nell'area vuota).
fn header_config_items(app: &mut SonoraApp, ui: &mut Ui, ctx: &egui::Context) {
    use crate::keys::Action as A;
    crate::theme::menu_btn(ui, tx("Componenti intestazione traccia", "Track Header Components"), |ui| {
        let mut c = app.project.settings.header.clone();
        crate::theme::check_box(ui, &mut c.on_off, tx("Pulsante On/Off", "On/Off Button"));
        crate::theme::check_box(ui, &mut c.mute, tx("Pulsante Mute", "Mute Button"));
        crate::theme::check_box(ui, &mut c.solo, tx("Pulsante Assolo", "Solo Button"));
        crate::theme::check_box(ui, &mut c.record, tx("Pulsante Abilita registrazione", "Record Enable Button"));
        crate::theme::check_box(ui, &mut c.input_monitor, tx("Pulsante Monitoraggio ingresso", "Input Monitoring Button"));
        crate::theme::check_box(ui, &mut c.freeze, tx("Pulsante Congela", "Freeze Button"));
        crate::theme::check_box(ui, &mut c.protect, tx("Pulsante Proteggi", "Protect Button"));
        crate::theme::check_box(ui, &mut c.volume, tx("Volume", "Volume"));
        crate::theme::check_box(ui, &mut c.pan, tx("Panning", "Pan"));
        crate::theme::check_box(ui, &mut c.numbers, tx("Numeri traccia", "Track Numbers"));
        crate::theme::check_box(ui, &mut c.color_bars, tx("Barre colori", "Color Bars"));
        crate::theme::check_box(ui, &mut c.icons, tx("Icone traccia", "Track Icons"));
        crate::theme::check_box(ui, &mut c.groove, tx("Traccia groove", "Groove Track"));
        if c != app.project.settings.header {
            app.project.settings.header = c;
        }
    });
    if act(ui, app, tx("Configura intestazione traccia…", "Configure Track Header…"), A::ConfigureHeader) {
        app.show_header_config = true;
        ui.close();
    }
    for a in [A::SaveHeaderDefault, A::ApplyHeaderDefault, A::ResetHeaderDefault] {
        if crate::theme::btn(ui, a.label()).clicked() {
            app.run_action_ext(ctx, a);
            ui.close();
        }
    }
}

/// Clic destro nell'area vuota sotto le intestazioni.
pub fn empty_header_menu(app: &mut SonoraApp, ui: &mut Ui) {
    use crate::keys::Action as A;
    let ctx = ui.ctx().clone();
    ui.set_min_width(300.0);
    if act(ui, app, tx("Nuova traccia audio", "New Audio Track"), A::NewAudioTrack) {
        app.add_track(InstrumentKind::Audio);
        ui.close();
    }
    if act(ui, app, tx("Nuova traccia di strumento software", "New Software Instrument Track"), A::NewInstrumentTrack) {
        app.add_track(InstrumentKind::Synth);
        ui.close();
    }
    if crate::theme::btn(ui, tx("Nuova traccia SI Session Player…", "New Session Player SI Track…")).clicked() {
        app.open_new_session_player();
        ui.close();
    }
    if act(ui, app, tx("Nuova traccia MIDI esterno", "New External MIDI Track"), A::NewExternalMidiTrack) {
        app.run_action(&ctx, A::NewExternalMidiTrack);
        ui.close();
    }
    ui.separator();
    if act(ui, app, tx("Elimina tracce non usate", "Delete Unused Tracks"), A::DeleteUnusedTracks) {
        app.delete_unused_tracks();
        ui.close();
    }
    ui.separator();
    if act_enabled(ui, app, app.project.tracks.iter().any(|x| x.hidden), tx("Mostra tutte le tracce", "Unhide All Tracks"), A::UnhideAll) {
        app.unhide_all();
        ui.close();
    }
    if act(ui, app, tx("Mostra/nascondi vista", "Toggle Hide View"), A::ToggleHideView) {
        app.hide_view = !app.hide_view;
        ui.close();
    }
    ui.separator();
    header_config_items(app, ui, &ctx);
}

/// Clic destro nell'area tracce vuota (`on_track`: sulla corsia di una traccia).
pub fn lanes_menu(app: &mut SonoraApp, ui: &mut Ui, on_track: Option<(u64, u64)>) {
    use crate::keys::Action as A;
    let ctx = ui.ctx().clone();
    ui.set_min_width(300.0);
    if let Some((track, at)) = on_track {
        let midi = app.project.track(track).is_some_and(|t| !t.is_audio() && t.stack.is_none());
        if ui.add_enabled(midi, crate::theme::btnw(ui, tx("Crea regione MIDI", "Create MIDI Region"))).clicked() {
            // Come in Logic: dal punto cliccato (agganciato alla griglia), lunga 1 misura.
            let len = app.project.bar_at(at).len;
            app.create_region(track, at, len);
            ui.close();
        }
        if crate::theme::btn(ui, tx("Crea regione motivo", "Create Pattern Region")).clicked() {
            crate::stepeditor::create_pattern_region(app);
            ui.close();
        }
        if ui.add_enabled(
            app.project.track(track).is_some_and(|t| t.session_player().is_some()),
            crate::theme::btnw(ui, tx("Crea regione Session Player", "Create Session Player Region")),
        ).clicked() {
            // Come in Logic: 8 battute dal punto cliccato.
            let len = app.project.bar_at(at).len * 8;
            app.create_region(track, at, len);
            ui.close();
        }
        ui.separator();
    }
    let has = app.clipboard.is_some();
    if act_enabled(ui, app, has, tx("Incolla", "Paste"), A::Paste) {
        app.paste();
        ui.close();
    }
    if act_enabled(ui, app, has, tx("Incolla e sostituisci", "Paste Replace"), A::PasteReplace) {
        app.paste_replace();
        ui.close();
    }
    if act_enabled(ui, app, has, tx("Incolla in posizione originale", "Paste at Original Position"), A::PasteOriginal) {
        app.paste_original();
        ui.close();
    }
    ui.separator();
    if act(ui, app, tx("Seleziona tutto", "Select All"), A::SelectAll) {
        app.run_action(&ctx, A::SelectAll);
        ui.close();
    }
    if act(ui, app, tx("Seleziona tutto all'interno dei localizzatori", "Select All Inside Locators"), A::SelectInsideLocators) {
        app.select_inside_locators();
        ui.close();
    }
    ui.separator();
    if act(ui, app, tx("Regioni vuote", "Empty Regions"), A::SelectEmptyRegions) {
        app.select_empty_regions();
        ui.close();
    }
    if act_enabled(ui, app, app.any_overlapped(), tx("Seleziona regioni sovrapposte", "Select Overlapped Regions"), A::SelectOverlapped) {
        app.select_overlapped_regions();
        ui.close();
    }
    if act(ui, app, tx("Seleziona regioni mute", "Select Muted Regions"), A::SelectMuted) {
        app.select_muted_regions();
        ui.close();
    }
    ui.separator();
    if ui.add(crate::theme::selb(ui, app.win.scroll_in_play, tx("Riproduzione con scorrimento", "Scroll in Play")).shortcut_text(app.keys.text(A::ScrollInPlay))).clicked() {
        app.win.scroll_in_play = !app.win.scroll_in_play;
        ui.close();
    }
}

/// Tavolozza dei colori: restituisce il colore scelto.
pub fn color_palette(ui: &mut Ui, current: [u8; 3]) -> Option<[u8; 3]> {
    let mut out = None;
    egui::Grid::new("color_palette").spacing(vec2(3.0, 3.0)).show(ui, |ui| {
        for (k, c) in PALETTE.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::click());
            ui.painter().rect_filled(r, 2.0, Color32::from_rgb(c[0], c[1], c[2]));
            if *c == current || resp.hovered() {
                ui.painter().rect_stroke(r, 2.0, egui::Stroke::new(2.0, Color32::WHITE), egui::StrokeKind::Inside);
            }
            if resp.clicked() {
                out = Some(*c);
            }
            if k % 8 == 7 {
                ui.end_row();
            }
        }
    });
    out
}

/// Menu delle alternative di traccia.
pub fn alternatives_menu(app: &mut SonoraApp, ui: &mut Ui, id: u64) {
    let Some(t) = app.project.track(id).cloned() else { return };
    for (k, a) in t.alternatives.iter().enumerate() {
        if crate::theme::sel_label(ui, k == t.alt_active, &a.name).clicked() {
            app.project.select_track_alternative(id, k);
            app.clear_region_selection();
            ui.close();
        }
    }
    if !t.alternatives.is_empty() {
        ui.separator();
    }
    if crate::theme::btn(ui, tx("Nuova", "New")).clicked() {
        app.project.new_track_alternative(id, false);
        app.clear_region_selection();
        ui.close();
    }
    if crate::theme::btn(ui, tx("Duplica", "Duplicate")).clicked() {
        app.project.new_track_alternative(id, true);
        app.clear_region_selection();
        ui.close();
    }
    if crate::theme::btn(ui, tx("Rinomina…", "Rename…")).clicked() {
        app.rename_alt = Some((id, t.alternatives.get(t.alt_active).map(|a| a.name.clone()).unwrap_or_default()));
        ui.close();
    }
    if let Some(rid) = app.selected_region.map(|r| r.1) {
        if crate::theme::btn(ui, tx("Rinomina dalla regione", "Rename by Region")).clicked() {
            if let Some(name) = app.region_ref(rid).map(|r| r.name.clone()) {
                if let Some(tt) = app.project.track_mut(id) {
                    if tt.alternatives.is_empty() {
                        tt.alternatives.push(engine::TrackAlternative { name: name.clone(), regions: Vec::new() });
                    } else {
                        let a = tt.alt_active.min(tt.alternatives.len() - 1);
                        tt.alternatives[a].name = name;
                    }
                }
            }
            ui.close();
        }
    }
    if t.alternatives.len() > 1 {
        ui.separator();
        if crate::theme::btn(ui, tx("Elimina", "Delete")).clicked() {
            app.project.delete_track_alternative(id);
            app.clear_region_selection();
            ui.close();
        }
        if crate::theme::btn(ui, tx("Elimina le inattive", "Delete Inactive")).clicked() {
            if let Some(tt) = app.project.track_mut(id) {
                let a = tt.alt_active.min(tt.alternatives.len() - 1);
                let keep = tt.alternatives[a].clone();
                tt.alternatives = vec![keep];
                tt.alt_active = 0;
            }
            app.clear_region_selection();
            ui.close();
        }
    }
}

/// Finestre del menu Traccia: Rinomina più tracce, Cerca e seleziona traccia, rinomina alternativa.
pub fn dialogs(app: &mut SonoraApp, ctx: &egui::Context) {
    if let Some(mut name) = app.rename_many.clone() {
        let sel = app.selected_tracks();
        let mut done = false;
        let mut cancel = false;
        egui::Window::new(engine::tf!("Rinomina {} tracce", "Rename {} Tracks", sel.len())).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label(tx("Se il nome finisce con un numero, aumenta a ogni traccia.", "If the name ends in a number, it increases for each track."));
            let r = ui.text_edit_singleline(&mut name);
            r.request_focus();
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                done = true;
            }
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    cancel = true;
                }
                if crate::theme::btn(ui, "OK").clicked() {
                    done = true;
                }
            });
        });
        if done {
            app.rename_tracks(&sel, &name);
            app.rename_many = None;
        } else if cancel {
            app.rename_many = None;
        } else {
            app.rename_many = Some(name);
        }
    }
    if let Some((tid, mut name)) = app.rename_alt.clone() {
        let mut close = false;
        egui::Window::new(tx("Rinomina alternativa", "Rename Alternative")).collapsible(false).resizable(false).show(ctx, |ui| {
            let r = ui.text_edit_singleline(&mut name);
            r.request_focus();
            if (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) || crate::theme::btn(ui, "OK").clicked() {
                if let Some(t) = app.project.track_mut(tid) {
                    if t.alternatives.is_empty() {
                        t.alternatives.push(engine::TrackAlternative { name: name.clone(), regions: Vec::new() });
                    } else {
                        let a = t.alt_active.min(t.alternatives.len() - 1);
                        t.alternatives[a].name = name.clone();
                    }
                }
                close = true;
            }
        });
        app.rename_alt = if close { None } else { Some((tid, name)) };
    }
    if let Some(mut q) = app.track_search.clone() {
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let mut pick = None;
        egui::Window::new(tx("Cerca e seleziona traccia", "Search and Select Track")).collapsible(false).resizable(false).default_width(300.0).show(ctx, |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut q).hint_text(tx("Nome o numero della traccia", "Track name or number")));
            r.request_focus();
            let ql = q.trim().to_lowercase();
            let mut n = 0;
            let mut first = None;
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for (k, t) in app.project.tracks.iter().filter(|t| !t.channel_only).enumerate() {
                    let num = (k + 1).to_string();
                    if !ql.is_empty() && !t.name.to_lowercase().contains(&ql) && num != ql {
                        continue;
                    }
                    let hidden = if t.hidden { tx(" (nascosta)", " (hidden)") } else { "" };
                    if crate::theme::sel_label(ui, false, format!("{num}  {}{hidden}", t.name)).clicked() {
                        pick = Some(t.id);
                    }
                    first.get_or_insert(t.id);
                    n += 1;
                }
            });
            if n == 0 {
                ui.label(egui::RichText::new(tx("Nessuna traccia trovata", "No tracks found")).color(theme::TEXT_DIM));
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                pick = pick.or(first);
            }
        });
        if let Some(id) = pick {
            if let Some(t) = app.project.track_mut(id) {
                t.hidden = false;
            }
            app.click_track_mods(id, false, false, false);
            app.reveal_track = Some(id);
            close = true;
        }
        app.track_search = if close { None } else { Some(q) };
    }
}
