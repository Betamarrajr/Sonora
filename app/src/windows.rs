//! Finestre e pannelli di Logic (User Guide 13–67): editor di elenchi (Event, Marker, Tempo,
//! Signature), Note Pad, Undo History, informazioni del progetto, Go to Position, display giganti,
//! zoom salvati, Catch; e i comandi da tastiera della fase 5.

use crate::app::{BottomTab, SonoraApp};
use crate::keys::Action;
use crate::theme;
use eframe::egui::{self, Color32, RichText, Ui};
use engine::lang::tx;
use engine::{NOTE_NAMES, PPQ, Project};

#[derive(Default)]
pub struct WindowState {
    pub list_editors: bool,
    /// 0 = Event, 1 = Marker, 2 = Tempo, 3 = Signature.
    pub list_tab: u8,
    /// Event List al livello superiore (elenco delle regioni).
    pub event_regions: bool,
    pub note_pad: bool,
    /// 0 = Progetto, 1 = Traccia.
    pub note_tab: u8,
    pub undo_history: bool,
    pub project_info: bool,
    pub go_to: Option<String>,
    /// Navigazione ▸ Vai a ▸ Numero di marcatore…
    pub marker_number: Option<String>,
    /// Imposta localizzatore sinistro/destro numericamente: (destro, testo).
    pub locator_num: Option<(bool, String)>,
    pub giant_beats: bool,
    pub giant_time: bool,
    /// Insieme di schermate ▸ Rinomina…: testo in modifica.
    pub screenset_rename: Option<String>,
    /// Zoom salvati: (pixel per battito, scorrimento, altezza tracce).
    pub zooms: [Option<(f32, f32, f32)>; 3],
    pub scroll_in_play: bool,
    pub region_float: bool,
    /// Ultima posizione raggiunta con un comando di posizionamento.
    pub last_locate: u64,
    pub selected_marker_row: Option<u64>,
    /// Impostazioni → Generali.
    pub general: bool,
    pub general_tab: u8,
    /// Elenco eventi: posizione relativa, colonne nascoste e filtri (bit), tipo e quantizzazione
    /// dell'evento da inserire.
    pub ev_relative: bool,
    pub ev_cols_hidden: u16,
    pub ev_filter_off: u16,
    pub ev_new_type: u8,
    pub ev_quant: u64,
    /// Vista: posizione e durata come tempo, lunghezza come posizione assoluta, SysEx in esadecimale;
    /// MIDI Out spento (ascolto degli eventi selezionati); posizioni prima di Quantizza (Dequantizza).
    pub ev_as_time: bool,
    pub ev_len_abs: bool,
    pub ev_sysex_hex: bool,
    pub ev_no_midi_out: bool,
    /// Elenco ritmo: granularità e informazioni aggiuntive.
    pub tempo_gran: u64,
    pub tempo_info: bool,
    /// Elenco metro e armatura: tipo dell'evento da inserire (true = tonalità).
    pub sig_new_key: bool,
    /// Finestra Trasforma.
    pub transform: Option<crate::midixform::TransformWin>,
    /// Finestre fluttuanti dei controlli di riproduzione e dell'evento.
    pub transport_float: bool,
    pub event_float: bool,
}

fn note_name(p: u8) -> String {
    crate::prefs::note_name(p as i32)
}

/// Converte "battuta battito divisione tick" (anche con punti) in tick.
pub fn parse_position(p: &Project, s: &str) -> Option<u64> {
    let parts: Vec<u64> = s.split(|c: char| c == ' ' || c == '.' || c == ':').filter(|x| !x.is_empty()).map(|x| x.parse::<u64>()).collect::<Result<_, _>>().ok()?;
    let bar = *parts.first()?;
    let bars = p.bars_between(0, u64::MAX / 4).into_iter().take(bar.max(1) as usize).last()?;
    let b = if bars.index + 1 == bar.max(1) { bars } else { return None };
    let beat = parts.get(1).copied().unwrap_or(1).max(1) - 1;
    let div = parts.get(2).copied().unwrap_or(1).max(1) - 1;
    let tick = parts.get(3).copied().unwrap_or(0);
    Some(b.start + beat * b.beat_len() + div * (PPQ / 4) + tick)
}

impl SonoraApp {
    /// Comandi da tastiera aggiunti nella fase 5.
    pub fn run_action_ext(&mut self, ctx: &egui::Context, a: Action) {
        use Action as A;
        match a {
            A::DuplicateTrackContent => self.duplicate_tracks(1),
            A::NewTrackSameChannel => self.new_track_same_channel(),
            A::NewTrackNextChannel => self.new_track_next_channel(),
            A::NewTrackSelRegions => self.new_track_for_selected_regions(),
            A::NewTrackOverlapped => self.new_track_for_overlapped_regions(),
            A::DeleteUnusedTracks => self.delete_unused_tracks(),
            A::SearchTrack => self.track_search = Some(String::new()),
            A::ConfigureHeader => self.show_header_config = !self.show_header_config,
            A::ToggleHideView => self.hide_view = !self.hide_view,
            A::HideSelected => {
                let sel = self.selected_tracks();
                let all_hidden = sel.iter().all(|id| self.project.track(*id).is_some_and(|t| t.hidden));
                for id in sel {
                    if let Some(t) = self.project.track_mut(id) {
                        t.hidden = !all_hidden;
                    }
                }
            }
            A::UnhideAll => self.unhide_all(),
            A::TrackOnOff | A::TrackProtect | A::TrackFreeze => {
                use crate::trackhdr::Btn;
                let b = match a {
                    A::TrackOnOff => Btn::OnOff,
                    A::TrackProtect => Btn::Protect,
                    _ => Btn::Freeze,
                };
                let idx: Vec<usize> = self.selected_tracks().iter().filter_map(|id| self.project.tracks.iter().position(|t| t.id == *id)).collect();
                if let Some(&f) = idx.first() {
                    let to = !crate::trackhdr::state(self, f, b);
                    for i in idx {
                        crate::trackhdr::set(self, i, b, to, false);
                    }
                }
            }
            A::AssignTrackColor => self.win_color = !self.win_color,
            A::ZoomFocusedTrack => {
                if let Some(id) = self.selected_track {
                    let h = self.track_height.max(1.0);
                    if let Some(t) = self.project.track_mut(id) {
                        t.zoom = if t.zoom > 1.01 { 1.0 } else { (240.0 / h).max(2.0) };
                    }
                    self.reveal_track = Some(id);
                }
            }
            A::TrackZoomIn | A::TrackZoomOut | A::TrackZoomReset => {
                let d = match a {
                    A::TrackZoomIn => 0.25,
                    A::TrackZoomOut => -0.25,
                    _ => 0.0,
                };
                for id in self.selected_tracks() {
                    if let Some(t) = self.project.track_mut(id) {
                        t.zoom = if d == 0.0 { 1.0 } else { (t.zoom + d).clamp(0.5, 6.0) };
                    }
                }
            }
            A::TrackZoomResetAll => {
                for t in self.project.tracks.iter_mut() {
                    t.zoom = 1.0;
                }
            }
            A::FolderStack => self.create_stack(engine::StackKind::Folder),
            A::SummingStack => self.create_stack(engine::StackKind::Summing),
            A::FlattenStack => {
                let main = self.selected_track.and_then(|id| self.project.track(id)).and_then(|t| if t.stack.is_some() { Some(t.id) } else { t.parent });
                if let Some(m) = main {
                    self.project.flatten_stack(m);
                    self.fix_selection_pub();
                }
            }
            A::OpenStack | A::CloseStack => {
                let main = self.selected_track.and_then(|id| self.project.track(id)).and_then(|t| if t.stack.is_some() { Some(t.id) } else { t.parent });
                if let Some(t) = main.and_then(|m| self.project.track_mut(m)) {
                    t.collapsed = a == A::CloseStack;
                }
            }
            A::BounceTracksInPlace => self.open_bounce_dialog(crate::bounce::BounceKind::TrackInPlace),
            A::BounceAllInPlace => self.open_bounce_dialog(crate::bounce::BounceKind::AllInPlace),
            A::ExportRegions => self.open_bounce_dialog(crate::bounce::BounceKind::ExportRegions),
            A::ExportMidi => self.export_midi_file(),
            A::ClearRecallSolo => self.clear_recall_solo(),
            A::MuteOffAll => {
                for t in self.project.tracks.iter_mut() {
                    t.mute = false;
                }
            }
            A::SoloSelectedRegions => self.solo_tracks_of_selected_regions(),
            A::OpenMainWindow => ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus),
            A::OpenMixer => self.detached_mixer = true,
            A::OpenPianoRoll => self.detached_piano = true,
            A::OpenAudioFileEditor => {
                self.bottom = Some(BottomTab::PianoRoll);
                self.audio_editor_mode = 2;
            }
            A::OpenEventList => {
                self.win.list_editors = true;
                self.win.list_tab = 0;
            }
            A::OpenProjectAudio => self.show_project_audio = !self.show_project_audio,
            A::OpenEnvironment => crate::envui::open(self, false),
            A::ToggleEnvironment => crate::envui::toggle(self),
            A::OpenTempoList => {
                self.win.list_editors = true;
                self.win.list_tab = 2;
            }
            A::ListEditors => self.win.list_editors = !self.win.list_editors,
            A::NotePad => self.win.note_pad = !self.win.note_pad,
            A::UndoHistory => self.win.undo_history = !self.win.undo_history,
            A::CloseWindow => {
                // Chiude la finestra o il pannello aperto più "in alto".
                if self.win.undo_history {
                    self.win.undo_history = false;
                } else if self.win.project_info {
                    self.win.project_info = false;
                } else if self.detached_piano {
                    self.detached_piano = false;
                } else if self.detached_mixer {
                    self.detached_mixer = false;
                } else if self.win.note_pad {
                    self.win.note_pad = false;
                } else if self.win.list_editors {
                    self.win.list_editors = false;
                } else if self.show_browser {
                    self.show_browser = false;
                } else if self.bottom.is_some() {
                    self.bottom = None;
                }
            }
            A::RegionInspectorFloat => self.win.region_float = !self.win.region_float,
            A::ProjectInfo => self.win.project_info = !self.win.project_info,
            A::SaveZoom1 | A::SaveZoom2 | A::SaveZoom3 => {
                let k = match a {
                    A::SaveZoom1 => 0,
                    A::SaveZoom2 => 1,
                    _ => 2,
                };
                self.win.zooms[k] = Some((self.px_per_beat, self.scroll_x, self.track_height));
                self.status = engine::tf!("Zoom {} salvato", "Zoom {} saved", k + 1);
            }
            A::RecallZoom1 | A::RecallZoom2 | A::RecallZoom3 => {
                let k = match a {
                    A::RecallZoom1 => 0,
                    A::RecallZoom2 => 1,
                    _ => 2,
                };
                if let Some((z, s, h)) = self.win.zooms[k] {
                    self.px_per_beat = z;
                    self.scroll_x = s;
                    self.track_height = h;
                }
            }
            A::CatchPlayhead => self.follow_playhead = !self.follow_playhead,
            // Riproduzione con scorrimento è un'impostazione di ogni editor: con la Partitura in
            // primo piano cambia quella della Partitura.
            A::ScrollInPlay if self.menu_focus() == crate::menubar::Focus::Score => self.score_scroll_play = !self.score_scroll_play,
            A::ScrollInPlay => self.win.scroll_in_play = !self.win.scroll_in_play,
            A::SofToggle => crate::mixer::sof_toggle(self),
            A::SofNext | A::SofCycleReturns => crate::mixer::sof_step(self, 1),
            A::SofCycle => crate::mixer::sof_cycle_sends(self),
            A::SofPrev => crate::mixer::sof_step(self, -1),
            A::GoToPosition => {
                let pos = self.project.format_position(self.position().max(0.0) as u64);
                self.win.go_to = Some(pos.split_whitespace().collect::<Vec<_>>().join(" "));
            }
            A::PlayFromSelection => {
                if let Some(t) = self.selection_span().map(|s| s.0) {
                    self.locate(t);
                    if !self.playing() {
                        self.toggle_play();
                    }
                }
            }
            A::GoToLeftLocator => self.locate(self.project.loop_start),
            A::GoToRightLocator => self.locate(self.project.loop_end),
            A::GoToSelectionStart => {
                if let Some((s, _)) = self.selection_span() {
                    self.locate(s);
                }
            }
            A::GoToSelectionEnd => {
                if let Some((_, e)) = self.selection_span() {
                    self.locate(e);
                }
            }
            A::GoToLastRegionEnd => {
                let end = self.project.tracks.iter().flat_map(|t| t.regions.iter().map(|r| r.end())).max().unwrap_or(0);
                self.locate(end);
            }
            A::LocatorsExact => self.set_locators_by_selection(false),
            A::LocatorsForward | A::LocatorsBackward => {
                let len = self.project.loop_end.saturating_sub(self.project.loop_start);
                if a == A::LocatorsForward {
                    self.project.loop_start += len;
                    self.project.loop_end += len;
                } else if self.project.loop_start >= len {
                    self.project.loop_start -= len;
                    self.project.loop_end -= len;
                }
            }
            A::SkipCycle => {
                self.project.skip_cycle = !self.project.skip_cycle;
                self.project.loop_enabled = true;
            }
            A::Panic => self.audio.send(engine::Command::Panic),
            A::SelectionProcessing => self.open_sbp(),
            A::SelectionProcessingAgain => self.sbp_apply(),
            A::QuickHelp => self.qh.on = !self.qh.on,
            A::PasteReplace => self.paste_replace(),
            A::PasteOriginal => self.paste_original(),
            A::SelectInsideLocators => self.select_inside_locators(),
            A::SelectEmptyRegions => self.select_empty_regions(),
            A::SelectOverlapped => self.select_overlapped_regions(),
            A::SelectMuted => self.select_muted_regions(),
            A::HideUnselected => self.hide_tracks(false),
            A::SaveHeaderDefault => crate::settings::set_header_default(&self.project.settings.header),
            A::ApplyHeaderDefault => self.project.settings.header = crate::settings::header_default(),
            A::ResetHeaderDefault => self.project.settings.header = engine::HeaderConfig::default(),
            A::ArticulationEditor => self.art_editor = self.selected_track,
            A::SelectSameArticulation => self.select_same_articulation(),
            A::DeselectAll => {
                self.clear_region_selection();
                self.selected_notes.clear();
                self.marquee = None;
            }
            A::InvertSelection => {
                let sel = self.selected_region_ids();
                let all: Vec<(u64, u64)> = self.project.tracks.iter().filter(|t| self.track_visible(t)).flat_map(|t| t.regions.iter().map(move |r| (t.id, r.id))).collect();
                self.clear_region_selection();
                for (t, r) in all {
                    if !sel.contains(&r) {
                        self.toggle_region_selection(t, r);
                    }
                }
            }
            A::SnapToggle => {
                // Allinea alla griglia (⌘G in Logic): nel piano roll agisce sul suo Allinea.
                if self.bottom == Some(crate::app::BottomTab::PianoRoll) && self.piano_area.is_some_and(|r| self.last_pointer.is_some_and(|p| r.contains(p))) {
                    self.pr_snap.on = !self.pr_snap.on;
                } else {
                    self.snap.on = !self.snap.on;
                }
            }
            A::NewEmptyProject => self.file_new_empty(),
            A::ProjectSettings => self.pm.settings = !self.pm.settings,
            A::CloseProject => self.close_project(),
            A::SaveTemplate => self.save_as_template_dialog(),
            A::Import => self.import_dialog(),
            _ => {}
        }
    }

    /// Sposta il cursore ricordando la posizione (Go to Last Locate Position).
    pub fn locate(&mut self, tick: u64) {
        self.win.last_locate = self.position().max(0.0) as u64;
        self.seek(tick);
        self.reveal_playhead = true;
    }

    /// Inizio e fine della selezione: marquee, regioni o note.
    pub fn selection_span(&self) -> Option<(u64, u64)> {
        if let Some(m) = &self.marquee {
            return Some((m.start, m.end));
        }
        let ids = self.selected_region_ids();
        let regions: Vec<&engine::Region> = ids.iter().filter_map(|&r| self.region_ref(r)).collect();
        if self.bottom == Some(BottomTab::PianoRoll) && !self.selected_notes.is_empty() {
            if let Some(r) = self.selected_region_ref() {
                let notes: Vec<&engine::Note> = self.selected_notes.iter().filter_map(|&i| r.notes.get(i)).collect();
                let a = notes.iter().map(|n| r.start + n.start).min()?;
                let b = notes.iter().map(|n| r.start + n.start + n.length).max()?;
                return Some((a, b));
            }
        }
        let a = regions.iter().map(|r| r.start).min()?;
        let b = regions.iter().map(|r| r.end()).max()?;
        Some((a, b))
    }

    /// Imposta i locatori sulla selezione (arrotondati alle battute con U) e attiva il ciclo.
    pub fn set_locators_by_selection(&mut self, rounded: bool) {
        if let Some((a, b)) = self.selection_span() {
            let (a, b) = if rounded { (self.project.snap_bar_round(a), self.project.snap_bar_round(b).max(self.project.snap_bar_round(a) + 1)) } else { (a, b) };
            let b = if rounded && b <= a { a + self.project.bar_at(a).len } else { b };
            self.project.loop_start = a;
            self.project.loop_end = b;
            self.project.loop_enabled = true;
        }
    }

    /// Toggle Solo Tracks (Channel Strips) of Selected Regions, come descritto nel manuale.
    pub fn solo_tracks_of_selected_regions(&mut self) {
        let sel = self.selected_region_ids();
        let with: Vec<u64> = self.project.tracks.iter().filter(|t| t.regions.iter().any(|r| sel.contains(&r.id))).map(|t| self.project.channel_owner(t.id)).collect();
        let soloed: Vec<u64> = self.project.tracks.iter().filter(|t| t.solo).map(|t| t.id).collect();
        let all_match = !soloed.is_empty() && soloed.iter().all(|s| with.contains(s)) && with.iter().all(|w| soloed.contains(w));
        for t in self.project.tracks.iter_mut() {
            t.solo = !all_match && with.contains(&t.id);
        }
    }

    pub fn select_same_articulation(&mut self) {
        let Some(r) = self.selected_region_ref() else { return };
        let Some(&first) = self.selected_notes.first() else { return };
        let art = r.notes.get(first).map(|n| n.art).unwrap_or(0);
        self.selected_notes = r.notes.iter().enumerate().filter(|(_, n)| n.art == art).map(|(i, _)| i).collect();
    }

    /// Tracce protette o congelate: le modifiche alle loro regioni vengono annullate con un avviso.
    pub fn enforce_locked_tracks(&mut self, before: &Project) {
        let mut msg = None;
        for t in self.project.tracks.iter_mut() {
            let Some(b) = before.track(t.id) else { continue };
            let locked = (b.protect && t.protect) || (b.frozen.is_some() && t.frozen.is_some());
            if locked && t.regions != b.regions {
                t.regions = b.regions.clone();
                msg = Some(if b.protect {
                    engine::tf!("La traccia «{}» è protetta.", "Track “{}” is protected.", t.name)
                } else {
                    engine::tf!("La traccia «{}» è congelata (Freeze).", "Track “{}” is frozen.", t.name)
                });
            }
        }
        if msg.is_some() {
            self.locked_notice = msg;
        }
    }

    /// Descrizione di una modifica per la Undo History (confronto tra due stati del progetto).
    fn describe_change(a: &Project, b: &Project) -> String {
        if a.tracks.len() < b.tracks.len() {
            return tx("Crea traccia", "Create Track").into();
        }
        if a.tracks.len() > b.tracks.len() {
            return tx("Elimina traccia", "Delete Track").into();
        }
        let regions = |p: &Project| p.tracks.iter().map(|t| t.regions.len()).sum::<usize>();
        let (ra, rb) = (regions(a), regions(b));
        if ra < rb {
            return tx("Crea regione", "Create Region").into();
        }
        if ra > rb {
            return tx("Elimina regione", "Delete Region").into();
        }
        for (ta, tb) in a.tracks.iter().zip(b.tracks.iter()) {
            if ta.name != tb.name {
                return tx("Rinomina traccia", "Rename Track").into();
            }
            if ta.volume_db != tb.volume_db || ta.pan != tb.pan || ta.sends != tb.sends {
                return engine::tf!("Mixer: {}", "Mixer: {}", tb.name);
            }
            if ta.mute != tb.mute || ta.solo != tb.solo {
                return engine::tf!("Mute/Solo: {}", "Mute/Solo: {}", tb.name);
            }
            if ta.inserts != tb.inserts || ta.instrument != tb.instrument {
                return engine::tf!("Plug-in: {}", "Plug-in: {}", tb.name);
            }
            if ta.automation != tb.automation {
                return tx("Automazione", "Automation").into();
            }
            for (x, y) in ta.regions.iter().zip(tb.regions.iter()) {
                if x.notes != y.notes {
                    return tx("Modifica note", "Edit Notes").into();
                }
                if x.start != y.start {
                    return tx("Sposta regione", "Move Region").into();
                }
                if x.length != y.length {
                    return tx("Ridimensiona regione", "Resize Region").into();
                }
                if x != y {
                    return tx("Modifica regione", "Edit Region").into();
                }
            }
            if ta != tb {
                return engine::tf!("Traccia: {}", "Track: {}", tb.name);
            }
        }
        if a.markers != b.markers {
            return tx("Marker", "Marker").into();
        }
        if a.tempo_changes != b.tempo_changes || a.bpm != b.bpm {
            return tx("Ritmo", "Tempo").into();
        }
        tx("Modifica", "Edit").into()
    }
}

/// Disegna tutte le finestre della fase 5.
pub fn show(app: &mut SonoraApp, ctx: &egui::Context) {
    // Scorciatoie delle finestre delle fasi 8–16 (Ctrl+9 Trasforma, Alt+E Evento, V finestre plug-in).
    if !ctx.egui_wants_keyboard_input() {
        let (t9, ae, v) = ctx.input(|i| {
            let m = i.modifiers;
            (m.command && !m.alt && i.key_pressed(egui::Key::Num9), m.alt && !m.command && i.key_pressed(egui::Key::E), !m.any() && i.key_pressed(egui::Key::V))
        });
        if t9 {
            app.win.transform = if app.win.transform.is_some() { None } else { Some(Default::default()) };
        }
        if ae {
            app.win.event_float = !app.win.event_float;
        }
        if v {
            app.hide_all_plugin_windows();
        }
        // Step Sequencer: Alt+B Browser motivi; Ctrl+Alt+lettera = modalità di modifica (manuale).
        let has_pat = app.selected_region_ref().is_some_and(|r| r.pattern.is_some());
        if has_pat {
            use egui::Key as K;
            let (alt_b, mode) = ctx.input(|i| {
                let m = i.modifiers;
                let ab = m.alt && !m.command && i.key_pressed(K::B);
                let keys = [(K::S, None), (K::V, Some(0u8)), (K::G, Some(1)), (K::T, Some(2)), (K::N, Some(3)), (K::O, Some(4)), (K::L, Some(5)), (K::R, Some(6)), (K::C, Some(7)), (K::F, Some(8)), (K::A, Some(9)), (K::K, Some(10))];
                let md = if m.command && m.alt { keys.iter().find(|(k, _)| i.key_pressed(*k)).map(|(_, v)| *v) } else { None };
                (ab, md)
            });
            if alt_b {
                app.seq_browser = !app.seq_browser;
            }
            if let Some(md) = mode {
                if let Some(p) = app.selected_region_mut().and_then(|r| r.pattern.as_deref_mut()) {
                    match md {
                        None => p.onoff = true,
                        Some(k) => {
                            p.onoff = false;
                            p.edit_param = k;
                        }
                    }
                }
            }
        }
    }
    crate::trackhdr::configure_ui(app, ctx);
    crate::trackmenu::dialogs(app, ctx);
    undo_history(app, ctx);
    project_info(app, ctx);
    go_to_position(app, ctx);
    go_to_marker_number(app, ctx);
    locator_numerically(app, ctx);
    giant_displays(app, ctx);
    screenset_rename(app, ctx);
    color_window(app, ctx);
    if let Some(m) = app.locked_notice.clone() {
        let mut open = true;
        egui::Window::new("Sonora").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(m);
            if crate::theme::btn(ui, "OK").clicked() {
                open = false;
            }
        });
        if !open {
            app.locked_notice = None;
        }
    }
}

fn color_window(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.win_color {
        return;
    }
    let mut open = true;
    // Con regioni selezionate si colorano le regioni (come in Logic); se sono tutte le regioni di
    // una sola traccia cambia anche il colore della traccia. Senza regioni: le tracce selezionate.
    let regs = app.selected_region_ids();
    let cur = match regs.first() {
        Some(r) => app.region_ref(*r).and_then(|x| x.p.color).or_else(|| app.track_of_region(*r).and_then(|t| app.project.track(t)).map(|t| t.color)).unwrap_or([0, 0, 0]),
        None => app.selected_track.and_then(|t| app.project.track(t)).map(|t| t.color).unwrap_or([0, 0, 0]),
    };
    egui::Window::new(tx("Colori", "Colors")).open(&mut open).resizable(false).show(ctx, |ui| {
        if let Some(c) = crate::trackmenu::color_palette(ui, cur) {
            if regs.is_empty() {
                for id in app.selected_tracks() {
                    if let Some(t) = app.project.track_mut(id) {
                        t.color = c;
                    }
                }
            } else {
                let tracks: Vec<u64> = regs.iter().filter_map(|r| app.track_of_region(*r)).collect();
                let whole_track = tracks.windows(2).all(|w| w[0] == w[1]) && tracks.first().and_then(|t| app.project.track(*t)).is_some_and(|t| t.regions.iter().all(|r| regs.contains(&r.id)));
                for id in &regs {
                    if let Some(r) = app.region_mut(*id) {
                        r.p.color = if whole_track { None } else { Some(c) };
                    }
                }
                if whole_track {
                    if let Some(t) = tracks.first().and_then(|t| app.project.track_mut(*t)) {
                        t.color = c;
                    }
                }
            }
        }
    });
    if !open {
        app.win_color = false;
    }
}

fn undo_history(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.win.undo_history {
        return;
    }
    let mut open = true;
    let mut undo_to: Option<usize> = None;
    let mut redo_n: Option<usize> = None;
    let mut clear = false;
    egui::Window::new(tx("Cronologia annullamenti…", "Undo History…")).open(&mut open).default_size([320.0, 360.0]).show(ctx, |ui| {
        let n = app.undo.len();
        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
            // Passi annullabili (dal più vecchio), poi quelli già annullati (in grigio).
            for k in 0..n {
                let next = if k + 1 < n { &app.undo[k + 1] } else { &app.project };
                let label = SonoraApp::describe_change_pub(&app.undo[k], next);
                let current = k + 1 == n;
                let r = crate::theme::sel_label(ui, current, format!("{}  {label}", k + 1));
                if r.clicked() {
                    undo_to = Some(n - k - 1);
                }
            }
            let m = app.redo.len();
            for j in (0..m).rev() {
                let prev = if j + 1 < m { &app.redo[j + 1] } else { &app.project };
                let label = SonoraApp::describe_change_pub(prev, &app.redo[j]);
                if ui.add(crate::theme::selb(ui, false, RichText::new(format!("{}  {label}", n + m - j)).color(theme::TEXT_DIM))).clicked() {
                    redo_n = Some(m - j);
                }
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            if ui.add_enabled(app.can_undo(), crate::theme::btnw(ui, tx("Annulla", "Undo"))).clicked() {
                undo_to = Some(1);
            }
            if ui.add_enabled(app.can_redo(), crate::theme::btnw(ui, tx("Ripristina", "Redo"))).clicked() {
                redo_n = Some(1);
            }
            if crate::theme::btn(ui, tx("Elimina cronologia annullamenti", "Delete Undo History")).clicked() {
                clear = true;
            }
        });
    });
    if let Some(k) = undo_to {
        for _ in 0..k {
            app.undo();
        }
    }
    if let Some(k) = redo_n {
        for _ in 0..k {
            app.redo();
        }
    }
    if clear {
        app.undo.clear();
        app.redo.clear();
    }
    if !open {
        app.win.undo_history = false;
    }
}

impl SonoraApp {
    pub fn describe_change_pub(a: &Project, b: &Project) -> String {
        Self::describe_change(a, b)
    }
}

fn project_info(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.win.project_info {
        return;
    }
    let mut open = true;
    egui::Window::new(tx("Informazioni progetto", "Project Information")).open(&mut open).resizable(false).show(ctx, |ui| {
        let p = &app.project;
        let regions: usize = p.tracks.iter().map(|t| t.regions.len()).sum();
        let audio_regions: usize = p.tracks.iter().flat_map(|t| t.regions.iter()).filter(|r| r.audio.is_some()).count();
        let notes: usize = p.tracks.iter().flat_map(|t| t.regions.iter()).map(|r| r.notes.len()).sum();
        let auto: usize = p.tracks.iter().flat_map(|t| t.automation.iter()).map(|l| l.points.len()).sum();
        let plugins = p.plugin_refs().len();
        let json = p.to_json().len();
        egui::Grid::new("pinfo").num_columns(2).striped(true).show(ui, |ui| {
            for (k, v) in [
                (tx("Tracce", "Tracks"), p.tracks.iter().filter(|t| !t.channel_only).count().to_string()),
                (tx("Canali aux e VCA", "Aux and VCA channels"), p.tracks.iter().filter(|t| t.channel_only).count().to_string()),
                (tx("Regioni", "Regions"), regions.to_string()),
                (tx("Regioni audio", "Audio regions"), audio_regions.to_string()),
                (tx("Note", "Notes"), notes.to_string()),
                (tx("Punti di automazione", "Automation points"), auto.to_string()),
                (tx("Plug-in", "Plug-ins"), plugins.to_string()),
                (tx("File audio", "Audio files"), p.audio_files.len().to_string()),
                (tx("Marker", "Markers"), p.markers.len().to_string()),
                (tx("Memoria del progetto", "Project memory"), format!("{:.1} kB", json as f64 / 1024.0)),
            ] {
                ui.label(k);
                ui.label(v);
                ui.end_row();
            }
        });
        ui.separator();
        if crate::theme::btn(ui, tx("Riorganizza memoria", "Reorganize Memory")).clicked() {
            let fixed = app.reorganize_project();
            app.status = if fixed == 0 {
                tx("Nessun problema trovato nel progetto", "No problems found in the project").into()
            } else {
                engine::tf!("Riparati {fixed} problemi nel progetto", "Repaired {fixed} problems in the project")
            };
        }
    });
    if !open {
        app.win.project_info = false;
    }
}

impl SonoraApp {
    /// Reorganize Memory: controlla il progetto e ripara i riferimenti rotti.
    pub fn reorganize_project(&mut self) -> usize {
        let mut fixed = 0;
        let ids: Vec<u64> = self.project.tracks.iter().map(|t| t.id).collect();
        for t in self.project.tracks.iter_mut() {
            if t.parent.is_some_and(|p| !ids.contains(&p)) {
                t.parent = None;
                fixed += 1;
            }
            if t.channel_of.is_some_and(|p| !ids.contains(&p)) {
                t.channel_of = None;
                fixed += 1;
            }
            if t.vca_assign.is_some_and(|p| !ids.contains(&p)) {
                t.vca_assign = None;
                fixed += 1;
            }
            for r in t.regions.iter_mut() {
                let before = r.notes.len();
                r.notes.retain(|n| n.length > 0 && n.pitch < 128);
                fixed += before - r.notes.len();
                if r.length == 0 {
                    r.length = PPQ;
                    fixed += 1;
                }
            }
        }
        if self.project.groove_track.is_some_and(|g| !ids.contains(&g)) {
            self.project.groove_track = None;
            fixed += 1;
        }
        // Id duplicati.
        let mut seen = std::collections::HashSet::new();
        let mut next = self.project.next_id;
        for t in self.project.tracks.iter_mut() {
            for r in t.regions.iter_mut() {
                if !seen.insert(r.id) {
                    r.id = next;
                    next += 1;
                    fixed += 1;
                }
            }
        }
        self.project.next_id = next;
        fixed
    }
}

fn go_to_position(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(mut s) = app.win.go_to.clone() else { return };
    let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let mut go = false;
    egui::Window::new(tx("Vai a posizione", "Go to Position")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, -80.0]).show(ctx, |ui| {
        ui.label(tx("Misura, battito, divisione, tick", "Bar, beat, division, tick"));
        let r = ui.text_edit_singleline(&mut s);
        r.request_focus();
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            go = true;
        }
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                close = true;
            }
            if crate::theme::btn(ui, "OK").clicked() {
                go = true;
            }
        });
    });
    if go {
        if let Some(t) = parse_position(&app.project, &s) {
            app.locate(t);
        }
        close = true;
    }
    app.win.go_to = if close { None } else { Some(s) };
}

/// Vai a ▸ Numero di marcatore…: i marcatori sono numerati in ordine di posizione da 1.
fn go_to_marker_number(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(mut s) = app.win.marker_number.clone() else { return };
    let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let mut go = false;
    egui::Window::new(tx("Vai al marcatore numero", "Go to Marker Number")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, -80.0]).show(ctx, |ui| {
        ui.label(tx("Numero di marcatore", "Marker Number"));
        let r = ui.text_edit_singleline(&mut s);
        r.request_focus();
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            go = true;
        }
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                close = true;
            }
            if crate::theme::btn(ui, "OK").clicked() {
                go = true;
            }
        });
    });
    if go {
        let mut ticks: Vec<u64> = app.project.markers.iter().map(|m| m.tick).collect();
        ticks.sort_unstable();
        match s.trim().parse::<usize>().ok().and_then(|n| n.checked_sub(1)).and_then(|n| ticks.get(n)) {
            Some(&t) => app.locate(t),
            None => app.status = tx("Marcatore inesistente", "No such marker").into(),
        }
        close = true;
    }
    app.win.marker_number = if close { None } else { Some(s) };
}

/// Barra di controllo ▸ Imposta localizzatore sinistro/destro numericamente.
fn locator_numerically(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some((right, mut s)) = app.win.locator_num.clone() else { return };
    let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let mut go = false;
    let title = if right { tx("Localizzatore destro", "Right Locator") } else { tx("Localizzatore sinistro", "Left Locator") };
    egui::Window::new(title).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, -80.0]).show(ctx, |ui| {
        ui.label(tx("Misura, battito, divisione, tick", "Bar, beat, division, tick"));
        let r = ui.text_edit_singleline(&mut s);
        r.request_focus();
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            go = true;
        }
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                close = true;
            }
            if crate::theme::btn(ui, "OK").clicked() {
                go = true;
            }
        });
    });
    if go {
        if let Some(t) = parse_position(&app.project, &s) {
            if right {
                app.project.loop_end = t.max(app.project.loop_start + 1);
            } else {
                app.project.loop_start = t;
                if app.project.loop_end <= t {
                    app.project.loop_end = t + app.project.ticks_per_bar();
                }
            }
        }
        close = true;
    }
    app.win.locator_num = if close { None } else { Some((right, s)) };
}

/// Finestra «Rinomina insieme di schermate».
fn screenset_rename(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(mut t) = app.win.screenset_rename.take() else { return };
    let mut open = true;
    let mut done = false;
    egui::Window::new(tx("Rinomina insieme di schermate", "Rename Screenset")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
        let r = ui.text_edit_singleline(&mut t);
        r.request_focus();
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            done = true;
        }
    });
    if done {
        let cur = app.screensets.current.max(1);
        app.screensets.names.insert(cur, t);
        app.screensets.save();
    } else if open {
        app.win.screenset_rename = Some(t);
    }
}

fn giant_displays(app: &mut SonoraApp, ctx: &egui::Context) {
    let pos = app.position().max(0.0);
    // Pannello LCD scuro con il numero grande centrato (come i visori giganti di Logic; §8: `LCD_BG`).
    let panel = |ui: &mut Ui, text: &str| {
        let size = egui::vec2(ui.available_width().max(200.0), ui.available_height().max(60.0));
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        ui.painter().rect_filled(rect, egui::CornerRadius::same(6), theme::LCD_BG);
        let fs = (rect.height() * 0.7).clamp(24.0, 200.0);
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::monospace(fs), theme::LCD_TEXT);
    };
    if app.win.giant_beats {
        let mut open = true;
        let text = app.project.format_position(pos as u64);
        egui::Window::new(tx("Visore battiti grande", "Giant Beats Display")).open(&mut open).default_size([520.0, 150.0]).show(ctx, |ui| panel(ui, &text));
        app.win.giant_beats = open;
    }
    if app.win.giant_time {
        let mut open = true;
        let secs = app.project.tick_to_seconds(pos);
        let text = format!("{:02}:{:02}:{:02}.{:03}", (secs / 3600.0) as u64, (secs / 60.0) as u64 % 60, secs as u64 % 60, ((secs.fract()) * 1000.0) as u64);
        egui::Window::new(tx("Visore tempo grande", "Giant Time Display")).open(&mut open).default_size([520.0, 150.0]).show(ctx, |ui| panel(ui, &text));
        app.win.giant_time = open;
    }
}

// ------------------------------------------------------------------ editor di elenchi e Note Pad

/// Pannello degli editor di elenchi (tasto D), a destra dell'area delle tracce.
pub fn list_editors(app: &mut SonoraApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        for (k, l) in [(0u8, tx("Evento", "Event")), (1, tx("Marcatore", "Marker")), (2, tx("Ritmo", "Tempo")), (3, tx("Metro e armatura", "Signature"))] {
            if crate::theme::sel_label(ui, app.win.list_tab == k, RichText::new(l).strong()).clicked() {
                app.win.list_tab = k;
            }
        }
    });
    ui.separator();
    match app.win.list_tab {
        0 => event_list(app, ui),
        1 => marker_list(app, ui),
        2 => tempo_list(app, ui),
        _ => signature_list(app, ui),
    }
}

pub fn tick_drag(ui: &mut Ui, p: &Project, v: &mut u64) -> egui::Response {
    let mut x = *v as f64;
    let r = ui.add(egui::DragValue::new(&mut x).speed(PPQ as f64 / 16.0).range(0.0..=f64::MAX).custom_formatter(|t, _| p.format_position(t.max(0.0) as u64)).custom_parser(|s| parse_position(p, s).map(|t| t as f64)));
    *v = x.max(0.0) as u64;
    r
}

fn len_drag(ui: &mut Ui, v: &mut u64) -> egui::Response {
    let mut x = *v as f64;
    let r = ui.add(egui::DragValue::new(&mut x).speed(PPQ as f64 / 32.0).range(1.0..=f64::MAX).custom_formatter(|t, _| {
        let t = t.max(0.0) as u64;
        let beats = t / PPQ;
        let rest = t % PPQ;
        format!("{} {} {} {:>3}", beats / 4, beats % 4, rest / (PPQ / 4), rest % (PPQ / 4))
    }));
    *v = x.max(1.0) as u64;
    r
}

/// Filtri dell'Elenco eventi (K.5).
fn filter_names() -> [&'static str; 8] {
    [
        tx("Note", "Notes"),
        tx("Modifica di programma", "Progr. Change"),
        tx("Pitch bend", "Pitch Bend"),
        tx("Controller", "Controller"),
        tx("Aftertouch", "Aftertouch"),
        tx("Aftertouch polifonico", "Poly Aftertouch"),
        tx("Esclusivo del sistema", "Syst. Exclusive"),
        tx("Informazioni aggiuntive", "Additional Info"),
    ]
}

/// Colonne attivabili da Vista: Bloccato, Muto, Posizione, Stato, Canale, Numero, Valore, Articolazione, Lunghezza/Info.
fn column_names() -> [&'static str; 9] {
    [
        tx("Bloccato", "Locked"),
        tx("Muto", "Muted"),
        tx("Posizione", "Position"),
        tx("Stato", "Status"),
        tx("Canale", "Channel"),
        tx("Numero", "Number"),
        tx("Valore", "Value"),
        tx("Articolazione", "Articulation"),
        tx("Lunghezza/informazioni", "Length/Info"),
    ]
}

/// Riga dell'elenco: nota o evento controller (indice nella regione).
#[derive(Clone, Copy)]
enum Row {
    Note(usize),
    Ctrl(usize),
}

fn ctrl_filter(k: engine::CtrlKind) -> usize {
    match k {
        engine::CtrlKind::Program => 1,
        engine::CtrlKind::PitchBend => 2,
        engine::CtrlKind::Control => 3,
        engine::CtrlKind::Aftertouch => 4,
        engine::CtrlKind::PolyAftertouch => 5,
    }
}

fn ctrl_status(k: engine::CtrlKind) -> &'static str {
    match k {
        engine::CtrlKind::Program => tx("Programma", "Program"),
        engine::CtrlKind::PitchBend => "Pitch Bend",
        engine::CtrlKind::Control => "Control",
        engine::CtrlKind::Aftertouch => "Aftertouch",
        engine::CtrlKind::PolyAftertouch => "Poly Aftertouch",
    }
}

fn event_list(app: &mut SonoraApp, ui: &mut Ui) {
    let region = app.selected_region;
    let regions_level = app.win.event_regions || region.is_none();
    // Barra: livello superiore, Modifica, Funzioni, Vista.
    ui.horizontal(|ui| {
        if ui.add_enabled(!regions_level, crate::theme::btnw(ui, "⏶")).on_hover_text(tx("Livello di visualizzazione superiore", "Display Level Up")).clicked() {
            app.win.event_regions = true;
        }
        crate::theme::menu_btn(ui, tx("Modifica", "Edit"), |ui| {
            if ui.add(crate::theme::btnw(ui, tx("Annulla", "Undo")).shortcut_text("Ctrl+Z")).clicked() {
                app.undo();
                ui.close();
            }
            if ui.add(crate::theme::btnw(ui, tx("Ripeti", "Redo")).shortcut_text("Ctrl+Maiusc+Z")).clicked() {
                app.redo();
                ui.close();
            }
            ui.separator();
            if ui.add_enabled(!app.selected_notes.is_empty(), crate::theme::btnw(ui, tx("Elimina", "Delete")).shortcut_text("Canc")).clicked() {
                delete_selected_notes(app);
                ui.close();
            }
            ui.separator();
            for (k, l, sc) in [
                (0, tx("Seleziona tutto", "Select All"), "Ctrl+A"),
                (1, tx("Seleziona tutti gli elementi successivi", "Select All Following"), "Maiusc+F"),
                (2, tx("Seleziona all'interno dei localizzatori", "Select Inside Locators"), "Maiusc+I"),
                (3, tx("Seleziona eventi sovrapposti", "Select Overlapping Events"), ""),
                (4, tx("Seleziona eventi silenziati", "Select Muted Events"), "Maiusc+M"),
                (5, tx("Seleziona eventi simili", "Select Similar Events"), "Maiusc+S"),
                (6, tx("Seleziona eventi uguali", "Select Equal Events"), "Maiusc+E"),
                (7, tx("Seleziona eventi alla stessa posizione", "Select Same Position"), ""),
                (8, tx("Inverti selezione", "Toggle Selection"), "Maiusc+T"),
            ] {
                if ui.add(crate::theme::btnw(ui, l).shortcut_text(sc)).clicked() {
                    select_events(app, k);
                    ui.close();
                }
            }
        });
        crate::theme::menu_btn(ui, tx("Funzioni", "Functions"), |ui| {
            let sel = !app.selected_notes.is_empty();
            if ui.add_enabled(sel, crate::theme::btnw(ui, if regions_level { tx("Silenzia regioni/celle", "Mute Regions/Cells") } else { tx("Silenzia note", "Mute Notes") }).shortcut_text("Ctrl+M")).clicked() {
                let s = app.selected_notes.clone();
                if let Some(r) = app.selected_region_mut() {
                    for i in s {
                        if let Some(n) = r.notes.get_mut(i) {
                            n.muted = !n.muted;
                        }
                    }
                }
                ui.close();
            }
            if ui.add_enabled(sel, crate::theme::btnw(ui, tx("Quantizza eventi", "Quantize Events")).shortcut_text("Q")).clicked() {
                quantize_selected(app);
                ui.close();
            }
            let can_deq = app.selected_region_ref().is_some_and(|r| app.selected_notes.iter().any(|i| r.notes.get(*i).is_some_and(|n| n.orig.is_some())));
            if ui.add_enabled(can_deq, crate::theme::btnw(ui, tx("Dequantizza", "Dequantize")).shortcut_text("Ctrl+Alt+Q")).clicked() {
                crate::pianomenus::dequantize(app);
                ui.close();
            }
            ui.separator();
            if crate::theme::btn(ui, tx("Trasformazione MIDI…", "MIDI Transform…")).clicked() {
                app.win.transform = Some(Default::default());
                ui.close();
            }
            ui.separator();
            if ui.add_enabled(sel, crate::theme::btnw(ui, tx("Blocca posizione SMPTE", "Lock SMPTE Position"))).clicked() {
                crate::pianomenus::lock_smpte(app, true);
                ui.close();
            }
            if ui.add_enabled(sel, crate::theme::btnw(ui, tx("Sblocca posizione SMPTE", "Unlock SMPTE Position"))).clicked() {
                crate::pianomenus::lock_smpte(app, false);
                ui.close();
            }
        });
        crate::theme::menu_btn(ui, tx("Vista", "View"), |ui| {
            if ui.add(crate::theme::selb(ui, app.win.ev_relative, tx("Posizione relativa", "Relative Position")).shortcut_text("Ctrl+Maiusc+R")).clicked() {
                app.win.ev_relative = !app.win.ev_relative;
            }
            if ui.add(crate::theme::selb(ui, app.win.ev_as_time, tx("Posizione e durata evento come tempo", "Event Position and Length as Time")).shortcut_text("Ctrl+Alt+R")).clicked() {
                app.win.ev_as_time = !app.win.ev_as_time;
            }
            if ui.add(crate::theme::selb(ui, app.win.ev_len_abs, tx("Lunghezza come posizione assoluta", "Length as Absolute Position")).shortcut_text("Ctrl+Maiusc+A")).clicked() {
                app.win.ev_len_abs = !app.win.ev_len_abs;
            }
            if crate::theme::sel_label(ui, app.win.ev_sysex_hex, tx("SysEx in formato esadecimale", "SysEx in Hex Format")).clicked() {
                app.win.ev_sysex_hex = !app.win.ev_sysex_hex;
            }
            ui.separator();
            for (k, n) in column_names().iter().enumerate() {
                if crate::theme::sel_label(ui, app.win.ev_cols_hidden & (1 << k) == 0, *n).clicked() {
                    app.win.ev_cols_hidden ^= 1 << k;
                }
            }
        });
    });
    if regions_level {
        region_level(app, ui, region.is_some());
        return;
    }
    // Filtri: i pulsanti attivi (blu) mostrano quel tipo di evento.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for (k, n) in filter_names().iter().enumerate() {
            let on = app.win.ev_filter_off & (1 << k) == 0;
            if ui.add(crate::theme::btnw(ui, RichText::new(*n).size(10.0).color(if on { Color32::WHITE } else { theme::TEXT_DIM })).fill(if on { theme::ACCENT.gamma_multiply(0.7) } else { theme::PANEL })).clicked() {
                app.win.ev_filter_off ^= 1 << k;
            }
        }
    });
    // Riga di inserimento: + · tipo · Quantizza · Q.
    let types = [tx("Note", "Notes"), tx("Modifica di programma", "Progr. Change"), tx("Pitch bend", "Pitch Bend"), tx("Controller", "Controller"), tx("Aftertouch", "Aftertouch")];
    ui.horizontal(|ui| {
        if crate::theme::btn(ui, "+").on_hover_text(tx("Crea un evento alla posizione del cursore", "Create an event at the playhead")).clicked() {
            let pos = app.position().max(0.0) as u64;
            let (q, ty) = (app.win.ev_quant, app.win.ev_new_type);
            if let Some(r) = app.selected_region_mut() {
                if r.audio.is_none() {
                    let mut rel = pos.saturating_sub(r.start).min(r.length.saturating_sub(1));
                    if q > 0 {
                        rel = rel / q * q;
                    }
                    if ty == 0 {
                        r.notes.push(engine::Note::new(60, rel, PPQ / 4, 80));
                        r.notes.sort_by_key(|n| (n.start, n.pitch));
                    } else {
                        let kind = [engine::CtrlKind::Program, engine::CtrlKind::PitchBend, engine::CtrlKind::Control, engine::CtrlKind::Aftertouch][ty as usize - 1];
                        r.ctrl.push(engine::CtrlEvent { tick: rel, kind, num: if kind == engine::CtrlKind::Control { 1 } else { 0 }, value: 0, channel: 0 });
                        r.ctrl.sort_by_key(|e| e.tick);
                    }
                }
            }
        }
        egui::ComboBox::from_id_salt("ev_newtype").selected_text(types[app.win.ev_new_type as usize % 5]).show_ui(ui, |ui| {
            for (k, n) in types.iter().enumerate() {
                crate::theme::sel_value(ui, &mut app.win.ev_new_type, k as u8, *n);
            }
        });
        ui.label(tx("Quantizza:", "Quantize:"));
        let qs: [(u64, &str); 5] = [(0, tx("Non attivo", "Off")), (PPQ, "1/4"), (PPQ / 2, "1/8"), (PPQ / 4, "1/16"), (PPQ / 8, "1/32")];
        let cur = qs.iter().find(|q| q.0 == app.win.ev_quant).map(|q| q.1).unwrap_or("");
        egui::ComboBox::from_id_salt("ev_q").selected_text(cur).show_ui(ui, |ui| {
            for (v, n) in qs {
                crate::theme::sel_value(ui, &mut app.win.ev_quant, v, n);
            }
        });
        if crate::theme::btn(ui, "Q").on_hover_text(tx("Quantizza gli eventi selezionati", "Quantize the selected events")).clicked() {
            quantize_selected(app);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if crate::theme::sel_label(ui, !app.win.ev_no_midi_out, "MIDI Out").on_hover_text(tx("Ascolta gli eventi selezionati", "Play the selected events")).clicked() {
                app.win.ev_no_midi_out = !app.win.ev_no_midi_out;
            }
        });
    });
    let p = app.project.clone();
    let ch = region.and_then(|(t, _)| p.track(t)).map(|t| t.params.midi_out_channel.max(1)).unwrap_or(1);
    let arts = region.and_then(|(t, _)| p.track(t)).and_then(|t| t.articulation.clone());
    let Some(r) = app.selected_region_ref().cloned() else { return };
    if r.audio.is_some() {
        ui.label(RichText::new(tx("Regione audio: nessun evento MIDI", "Audio region: no MIDI events")).color(theme::TEXT_DIM));
        return;
    }
    let hidden = app.win.ev_cols_hidden;
    let show = |k: usize| hidden & (1 << k) == 0;
    let filt = app.win.ev_filter_off;
    let mut rows: Vec<(u64, Row)> = Vec::new();
    if filt & 1 == 0 {
        rows.extend(r.notes.iter().enumerate().map(|(i, n)| (n.start, Row::Note(i))));
    }
    rows.extend(r.ctrl.iter().enumerate().filter(|(_, e)| filt & (1 << ctrl_filter(e.kind)) == 0).map(|(i, e)| (e.tick, Row::Ctrl(i))));
    rows.sort_by_key(|x| x.0);
    let total = rows.len();
    let mut notes = r.notes.clone();
    let mut ctrl = r.ctrl.clone();
    let mut changed = false;
    let mut select: Option<(usize, bool)> = None;
    let mut define: Option<(crate::stepeditor::LaneKind, String)> = None;
    let rel = app.win.ev_relative;
    let (as_time, len_abs) = (app.win.ev_as_time, app.win.ev_len_abs);
    let footer = 22.0;
    egui::ScrollArea::vertical().id_salt("ev_notes").max_height((ui.available_height() - footer).max(60.0)).show(ui, |ui| {
        egui::Grid::new("ev_grid").striped(true).show(ui, |ui| {
            let heads = ["L", "M", tx("Posizione", "Position"), tx("Stato", "Status"), "Ch", "Num", "Val", "Art", tx("Lunghezza/Info", "Length/Info")];
            for (k, h) in heads.iter().enumerate() {
                if show(k) {
                    ui.label(RichText::new(*h).color(theme::TEXT_DIM).size(11.0));
                }
            }
            ui.end_row();
            for (_, row) in &rows {
                match *row {
                    Row::Note(i) => {
                        let n = &mut notes[i];
                        let sel = app.selected_notes.contains(&i);
                        if show(0) {
                            // L: posizione SMPTE bloccata (clic per bloccare/sbloccare).
                            if crate::theme::sel_label(ui, n.locked, if n.locked { "🔒" } else { " " }).clicked() {
                                n.locked = !n.locked;
                                changed = true;
                            }
                        }
                        if show(1) && crate::theme::check_box(ui, &mut n.muted, "").changed() {
                            changed = true;
                        }
                        if show(2) {
                            let mut abs = if rel { n.start } else { r.start + n.start };
                            if pos_cell(ui, &p, &mut abs, as_time, if rel { r.start } else { 0 }).changed() {
                                n.start = if rel { abs } else { abs.saturating_sub(r.start) };
                                changed = true;
                            }
                        }
                        if show(3) && crate::theme::sel_label(ui, sel, tx("Nota", "Note")).clicked() {
                            select = Some((i, ui.input(|i| i.modifiers.shift || i.modifiers.command)));
                            define = Some((crate::stepeditor::LaneKind::Velocity(Some(n.pitch)), note_name(n.pitch)));
                        }
                        if show(4) {
                            // Canale della nota (modificabile; 0 → quello della traccia).
                            let mut c = if n.channel == 0 { ch as i32 } else { n.channel as i32 };
                            if ui.add(egui::DragValue::new(&mut c).range(1..=16)).changed() {
                                n.channel = c as u8;
                                changed = true;
                            }
                        }
                        if show(5) {
                            let mut pitch = n.pitch as i32;
                            if ui.add(egui::DragValue::new(&mut pitch).range(0..=127).custom_formatter(|v, _| note_name(v as u8))).changed() {
                                n.pitch = pitch as u8;
                                changed = true;
                            }
                        }
                        if show(6) {
                            let mut vel = n.velocity as i32;
                            if ui.add(egui::DragValue::new(&mut vel).range(1..=127)).changed() {
                                n.velocity = vel as u8;
                                changed = true;
                            }
                        }
                        if show(7) {
                            let label = if n.art == 0 { "-".to_string() } else { arts.as_ref().and_then(|s| s.name_of(n.art)).map(|s| s.to_string()).unwrap_or_else(|| n.art.to_string()) };
                            egui::ComboBox::from_id_salt(("ev_art", i)).width(70.0).selected_text(label).show_ui(ui, |ui| {
                                if crate::theme::sel_label(ui, n.art == 0, "-").clicked() {
                                    n.art = 0;
                                    changed = true;
                                }
                                if let Some(s) = &arts {
                                    for a in &s.articulations {
                                        if crate::theme::sel_label(ui, n.art == a.id, &a.name).clicked() {
                                            n.art = a.id;
                                            changed = true;
                                        }
                                    }
                                }
                            });
                        }
                        if show(8) {
                            let abs_start = r.start + n.start;
                            if len_abs {
                                // Lunghezza come posizione assoluta: si mostra (e si modifica) la fine.
                                let mut end = abs_start + n.length;
                                if pos_cell(ui, &p, &mut end, as_time, 0).changed() {
                                    n.length = end.saturating_sub(abs_start).max(1);
                                    changed = true;
                                }
                            } else if as_time {
                                let secs = p.tick_to_seconds((abs_start + n.length) as f64) - p.tick_to_seconds(abs_start as f64);
                                ui.label(RichText::new(format!("{secs:.3} s")).monospace());
                            } else if len_drag(ui, &mut n.length).changed() {
                                changed = true;
                            }
                        }
                        ui.end_row();
                    }
                    Row::Ctrl(i) => {
                        let e = &mut ctrl[i];
                        if show(0) {
                            ui.label("");
                        }
                        if show(1) {
                            ui.label("");
                        }
                        if show(2) {
                            let mut abs = if rel { e.tick } else { r.start + e.tick };
                            if pos_cell(ui, &p, &mut abs, as_time, if rel { r.start } else { 0 }).changed() {
                                e.tick = if rel { abs } else { abs.saturating_sub(r.start) };
                                changed = true;
                            }
                        }
                        if show(3) && crate::theme::sel_label(ui, false, ctrl_status(e.kind)).clicked() {
                            let nm = if e.kind == engine::CtrlKind::Control && !engine::cc_name(e.num).is_empty() { engine::cc_name(e.num).to_string() } else { ctrl_status(e.kind).to_string() };
                            define = Some((crate::stepeditor::LaneKind::Ctrl(e.kind, if matches!(e.kind, engine::CtrlKind::Control | engine::CtrlKind::PolyAftertouch) { e.num } else { 0 }), nm));
                        }
                        if show(4) {
                            ui.label(if e.channel == 0 { ch.to_string() } else { e.channel.to_string() });
                        }
                        if show(5) {
                            if matches!(e.kind, engine::CtrlKind::Control | engine::CtrlKind::PolyAftertouch) {
                                let mut nn = e.num as i32;
                                if ui.add(egui::DragValue::new(&mut nn).range(0..=127)).changed() {
                                    e.num = nn as u8;
                                    changed = true;
                                }
                            } else {
                                ui.label("");
                            }
                        }
                        if show(6) {
                            let range = if e.kind == engine::CtrlKind::PitchBend { -8192..=8191 } else { 0..=127 };
                            if ui.add(egui::DragValue::new(&mut e.value).range(range)).changed() {
                                changed = true;
                            }
                        }
                        if show(7) {
                            ui.label("");
                        }
                        if show(8) {
                            ui.label(if e.kind == engine::CtrlKind::Control { engine::cc_name(e.num) } else { "" });
                        }
                        ui.end_row();
                    }
                }
            }
        });
    });
    // In fondo: nome della regione e numero di eventi.
    ui.horizontal(|ui| {
        ui.label(RichText::new(&r.name).color(theme::TEXT_DIM));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(engine::tf!("{} eventi", "{} Events", total)).color(theme::TEXT_DIM));
        });
    });
    if let Some((k, n)) = define {
        crate::stepeditor::auto_define(app, k, n);
    }
    // Frecce sinistra/destra: evento precedente/successivo (Maiusc estende la selezione).
    let note_rows: Vec<usize> = rows.iter().filter_map(|(_, r)| if let Row::Note(i) = r { Some(*i) } else { None }).collect();
    if select.is_none() && ui.ui_contains_pointer() && !ui.ctx().egui_wants_keyboard_input() {
        let (l, rgt, sh) = ui.input(|i| (i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight), i.modifiers.shift));
        if (l || rgt) && !note_rows.is_empty() {
            let cur = app.selected_notes.last().and_then(|x| note_rows.iter().position(|y| y == x));
            let to = match cur {
                Some(c) if l => c.saturating_sub(1),
                Some(c) => (c + 1).min(note_rows.len() - 1),
                None => 0,
            };
            if sh {
                select = Some((note_rows[to], true));
                if app.selected_notes.contains(&note_rows[to]) {
                    select = None;
                }
            } else {
                select = Some((note_rows[to], false));
            }
        }
    }
    if let Some((i, add)) = select {
        if add {
            if let Some(k) = app.selected_notes.iter().position(|x| *x == i) {
                app.selected_notes.remove(k);
            } else {
                app.selected_notes.push(i);
            }
        } else {
            app.selected_notes = vec![i];
        }
        // MIDI Out attivo: l'evento selezionato si sente.
        if !app.win.ev_no_midi_out && app.selected_notes.contains(&i) {
            if let (Some((tid, _)), Some(n)) = (region, r.notes.get(i)) {
                app.note_on(tid, n.pitch, n.velocity);
                app.pending_note_offs.push((std::time::Instant::now() + std::time::Duration::from_millis(250), tid, n.pitch));
            }
        }
    }
    if changed {
        if let Some(rm) = app.selected_region_mut() {
            rm.notes = notes;
            ctrl.sort_by_key(|e| e.tick);
            rm.ctrl = ctrl;
        }
    }
}

/// Campo posizione: battute/battiti, o tempo (h:mm:ss.mmm) con "come tempo".
fn pos_cell(ui: &mut Ui, p: &Project, v: &mut u64, as_time: bool, base: u64) -> egui::Response {
    if as_time {
        let secs = p.tick_to_seconds((*v + base) as f64) - if base > 0 { p.tick_to_seconds(base as f64) } else { 0.0 };
        let (h, m, sec) = ((secs / 3600.0) as u64, ((secs / 60.0) as u64) % 60, secs % 60.0);
        return ui.label(RichText::new(format!("{h}:{m:02}:{sec:06.3}")).monospace());
    }
    tick_drag(ui, p, v)
}

/// Quantizza le note selezionate (la posizione originale resta nella nota, per Dequantizza).
fn quantize_selected(app: &mut SonoraApp) {
    let q = if app.win.ev_quant > 0 { app.win.ev_quant } else { PPQ / 4 };
    let s = app.selected_notes.clone();
    if let Some(r) = app.selected_region_mut() {
        for i in s {
            if let Some(n) = r.notes.get_mut(i) {
                n.quantize_to((n.start + q / 2) / q * q);
            }
        }
    }
}

/// Comandi Seleziona del menu Modifica dell'Elenco eventi (sulle note della regione).
pub fn select_events(app: &mut SonoraApp, kind: usize) {
    let Some(r) = app.selected_region_ref().cloned() else { return };
    let sel = app.selected_notes.clone();
    let first = sel.iter().filter_map(|i| r.notes.get(*i)).map(|n| n.start).min();
    let refn: Vec<engine::Note> = sel.iter().filter_map(|i| r.notes.get(*i).cloned()).collect();
    let (l0, l1) = (app.project.loop_start, app.project.loop_end);
    let pick = |i: usize, n: &engine::Note| -> bool {
        match kind {
            0 => true,
            1 => first.is_some_and(|f| n.start >= f),
            2 => {
                let a = r.start + n.start;
                a >= l0 && a + n.length <= l1
            }
            3 => r.notes.iter().enumerate().any(|(j, m)| j != i && m.start < n.start + n.length && n.start < m.start + m.length),
            4 => n.muted,
            // Simili: stessa nota (qualsiasi velocity); uguali: stessa nota e stessa velocity.
            5 => refn.iter().any(|m| m.pitch == n.pitch),
            6 => refn.iter().any(|m| m.pitch == n.pitch && m.velocity == n.velocity),
            7 => refn.iter().any(|m| m.start == n.start),
            _ => !sel.contains(&i),
        }
    };
    app.selected_notes = r.notes.iter().enumerate().filter(|(i, n)| pick(*i, n)).map(|(i, _)| i).collect();
}

fn delete_selected_notes(app: &mut SonoraApp) {
    let mut sel = app.selected_notes.clone();
    sel.sort_unstable();
    if let Some(r) = app.selected_region_mut() {
        for i in sel.into_iter().rev() {
            if i < r.notes.len() {
                r.notes.remove(i);
            }
        }
    }
    app.selected_notes.clear();
}

/// Elenco eventi al livello delle regioni: S · M · Posizione · Nome · Trc · Lunghezza.
fn region_level(app: &mut SonoraApp, ui: &mut Ui, has_region: bool) {
    let p = app.project.clone();
    let mut rows: Vec<(u64, u64, &engine::Region, usize)> = p.tracks.iter().enumerate().flat_map(|(ti, t)| t.regions.iter().map(move |r| (t.id, r.start, r, ti + 1))).collect();
    rows.sort_by_key(|r| (r.1, r.3));
    let total = rows.len();
    let mut mute: Option<u64> = None;
    egui::ScrollArea::vertical().id_salt("ev_regions").max_height((ui.available_height() - 50.0).max(60.0)).show(ui, |ui| {
        egui::Grid::new("ev_reg_grid").striped(true).num_columns(6).show(ui, |ui| {
            for h in ["S", "M", tx("Posizione", "Position"), tx("Nome", "Name"), tx("Trc", "Trk"), tx("Lunghezza", "Length")] {
                ui.label(RichText::new(h).color(theme::TEXT_DIM).size(11.0));
            }
            ui.end_row();
            for (tid, _, r, num) in rows {
                let sel = app.is_region_selected(r.id);
                ui.label("");
                let mut m = r.muted;
                if crate::theme::check_box(ui, &mut m, "").changed() {
                    mute = Some(r.id);
                }
                if crate::theme::sel_label(ui, sel, p.format_position(r.start)).clicked() {
                    app.select_region(tid, r.id);
                }
                if ui.label(&r.name).double_clicked() {
                    app.select_region(tid, r.id);
                    app.win.event_regions = false;
                }
                ui.label(num.to_string());
                ui.label(p.format_length(r.start, r.length));
                ui.end_row();
            }
        });
    });
    if let Some(id) = mute {
        if let Some(g) = app.region_mut(id) {
            g.muted = !g.muted;
        }
    }
    ui.horizontal(|ui| {
        if has_region && crate::theme::btn(ui, tx("Mostra gli eventi della regione selezionata", "Show the selected region's events")).clicked() {
            app.win.event_regions = false;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(engine::tf!("{} regioni", "{} Regions", total)).color(theme::TEXT_DIM));
        });
    });
}

fn set_label(ui: &mut Ui, it: &str, en: &str) {
    ui.label(RichText::new(if engine::lang::english() { format!("{en}: Untitled") } else { format!("{it}: Senza nome") }).size(11.0).color(theme::TEXT_DIM));
}

fn marker_list(app: &mut SonoraApp, ui: &mut Ui) {
    let p = app.project.clone();
    ui.horizontal(|ui| {
        crate::theme::menu_btn(ui, tx("Modifica", "Edit"), |ui| {
            if crate::theme::btn(ui, tx("Crea marcatore", "Create Marker")).clicked() {
                crate::timeline::add_marker_at_playhead(app);
                ui.close();
            }
            if ui.add_enabled(app.win.selected_marker_row.is_some(), crate::theme::btnw(ui, tx("Elimina", "Delete"))).clicked() {
                if let Some(id) = app.win.selected_marker_row.take() {
                    app.project.markers.retain(|m| m.id != id);
                }
                ui.close();
            }
            let sel = app.win.selected_marker_row;
            crate::movieaudio::marker_list_edit(app, ui, sel);
        });
        crate::theme::menu_btn(ui, tx("Opzioni", "Options"), |ui| {
            if crate::theme::btn(ui, tx("Vai alla posizione del marcatore", "Go to Marker Position")).clicked() {
                if let Some(t) = app.win.selected_marker_row.and_then(|id| p.markers.iter().find(|m| m.id == id)).map(|m| m.tick) {
                    app.seek(t);
                }
                ui.close();
            }
            ui.separator();
            let sel = app.win.selected_marker_row;
            crate::movieaudio::marker_list_options(app, ui, sel);
        });
        crate::theme::menu_btn(ui, tx("Vista", "View"), |ui| {
            if crate::theme::sel_label(ui, app.win.ev_relative, tx("Posizione relativa", "Relative Position")).clicked() {
                app.win.ev_relative = !app.win.ev_relative;
            }
        });
        if crate::theme::btn(ui, "+").on_hover_text(tx("Crea marcatore", "Create Marker")).clicked() {
            crate::timeline::add_marker_at_playhead(app);
        }
        crate::movieaudio::marker_set_menu(app, ui);
    });
    let mut markers = p.markers.clone();
    markers.sort_by_key(|m| m.tick);
    let mut changed = false;
    egui::ScrollArea::vertical().id_salt("mk_list").max_height(ui.available_height() * 0.6).show(ui, |ui| {
        egui::Grid::new("mk_grid").striped(true).num_columns(4).show(ui, |ui| {
            for h in ["S", tx("Posizione", "Position"), tx("Nome del marcatore", "Marker Name"), tx("Lunghezza", "Length")] {
                ui.label(RichText::new(h).color(theme::TEXT_DIM).size(11.0));
            }
            ui.end_row();
            for m in markers.iter_mut() {
                let sel = app.win.selected_marker_row == Some(m.id);
                // Colonna S: orologio dei marcatori di scena (bloccati SMPTE).
                let (cr, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                if crate::movieaudio::is_scene(app, m.id) {
                    crate::movieaudio::clock(ui.painter(), cr.center(), 5.0, theme::TEXT);
                }
                if tick_drag(ui, &p, &mut m.tick).changed() {
                    changed = true;
                }
                let r = ui.add(egui::TextEdit::singleline(&mut m.name).desired_width(120.0).background_color(if sel { Color32::from_gray(60) } else { theme::PANEL_DARK }));
                if r.changed() {
                    changed = true;
                }
                if r.gained_focus() {
                    app.win.selected_marker_row = Some(m.id);
                }
                let mut len = if m.length == 0 { p.bar_at(m.tick).len } else { m.length };
                if len_drag(ui, &mut len).changed() {
                    m.length = len;
                    changed = true;
                }
                ui.end_row();
            }
        });
    });
    // Testo del marcatore selezionato.
    if let Some(id) = app.win.selected_marker_row {
        ui.separator();
        ui.label(RichText::new(tx("Testo del marcatore", "Marker Text")).strong());
        if let Some(m) = markers.iter_mut().find(|m| m.id == id) {
            if ui.add(egui::TextEdit::multiline(&mut m.text).desired_rows(4).desired_width(f32::INFINITY)).changed() {
                changed = true;
            }
        }
    }
    if changed {
        app.project.markers = markers;
    }
}

const GRANULARITY: [(u64, &str); 6] = [(PPQ * 4, "1/1"), (PPQ * 2, "1/2"), (PPQ, "1/4"), (PPQ / 2, "1/8"), (PPQ / 4, "1/16"), (PPQ / 8, "1/32")];

/// La Lista dei ritmi mostra sempre il tempo SMPTE reale (mai lo scarto di vista).
fn smpte(p: &Project, tick: u64) -> String {
    engine::sync::real_tc(p, tick as f64).format(engine::sync::rate(p), true)
}

fn tempo_list(app: &mut SonoraApp, ui: &mut Ui) {
    let p = app.project.clone();
    if app.win.tempo_gran == 0 {
        app.win.tempo_gran = PPQ / 2;
    }
    ui.horizontal(|ui| {
        crate::theme::menu_btn(ui, tx("Modifica", "Edit"), |ui| {
            if crate::theme::btn(ui, tx("Crea cambio di ritmo", "Create Tempo Event")).clicked() {
                let at = p.snap_bar_floor(app.position().max(0.0) as u64);
                if at > 0 && !app.project.tempo_changes.iter().any(|t| t.tick == at) {
                    let bpm = p.bpm_at(at);
                    app.project.tempo_changes.push(engine::TempoChange { tick: at, bpm });
                    app.project.tempo_changes.sort_by_key(|t| t.tick);
                }
                ui.close();
            }
        });
        crate::theme::menu_btn(ui, tx("Opzioni", "Options"), |ui| {
            if crate::theme::btn(ui, tx("Operazioni sul ritmo…", "Tempo Operations…")).clicked() {
                app.show_tempo_ops = true;
                app.tempo_ops = None;
                ui.close();
            }
            crate::theme::menu_btn(ui, tx("Granularità", "Granularity"), |ui| {
                for (t, n) in GRANULARITY {
                    if crate::theme::sel_label(ui, app.win.tempo_gran == t, n).clicked() {
                        app.win.tempo_gran = t;
                        ui.close();
                    }
                }
            });
            if crate::theme::btn(ui, tx("Scarto vista SMPTE…", "SMPTE View Offset…")).clicked() {
                app.pm.settings = true;
                app.pm.settings_tab = 5;
                ui.data_mut(|d| d.insert_temp(egui::Id::unique("sync_settings_sub"), 0u8));
                ui.close();
            }
        });
        if crate::theme::sel_label(ui, app.win.tempo_info, tx("Informazioni aggiuntive", "Additional Info")).clicked() {
            app.win.tempo_info = !app.win.tempo_info;
        }
        set_label(ui, "Set di ritmi", "Tempo Set");
    });
    let mut bpm = app.project.bpm;
    let mut changes = app.project.tempo_changes.clone();
    let mut changed = false;
    let mut delete = None;
    let mut smpte_edit: Option<(usize, f64)> = None;
    let gran = app.win.tempo_gran.max(1);
    let info = app.win.tempo_info;
    egui::ScrollArea::vertical().id_salt("tempo_list").show(ui, |ui| {
        egui::Grid::new("tempo_grid").striped(true).show(ui, |ui| {
            for h in [tx("Posizione", "Position"), tx("Ritmo", "Tempo"), tx("Posizione SMPTE", "SMPTE Position")] {
                ui.label(RichText::new(h).color(theme::TEXT_DIM).size(11.0));
            }
            if info {
                ui.label(RichText::new(tx("Battiti al minuto", "Beats/min")).color(theme::TEXT_DIM).size(11.0));
            }
            ui.label("");
            ui.end_row();
            ui.label(p.format_position(0));
            if ui.add(egui::DragValue::new(&mut bpm).range(5.0..=990.0).speed(0.1).max_decimals(4)).changed() {
                changed = true;
            }
            ui.label(RichText::new(smpte(&p, 0)).monospace());
            if info {
                ui.label("");
            }
            ui.label("");
            ui.end_row();
            // Granularità: le curve fitte mostrano un evento per intervallo.
            let mut last_bucket: Option<u64> = None;
            for (k, c) in changes.iter_mut().enumerate() {
                let bucket = c.tick / gran;
                if last_bucket == Some(bucket) {
                    continue;
                }
                last_bucket = Some(bucket);
                if tick_drag(ui, &p, &mut c.tick).changed() {
                    changed = true;
                }
                if ui.add(egui::DragValue::new(&mut c.bpm).range(5.0..=990.0).speed(0.1).max_decimals(4)).changed() {
                    changed = true;
                }
                // Posizione SMPTE modificabile: il ritmo precedente si adatta (posiziona una misura a un tempo).
                let mut tc = engine::sync::real_tc(&p, c.tick as f64);
                if crate::syncui::smpte_field(ui, &format!("tempo{k}"), &mut tc, engine::sync::rate(&p)) {
                    smpte_edit = Some((k, tc.to_secs(engine::sync::rate(&p))));
                }
                if info {
                    ui.label(format!("{:.4}", c.bpm * p.beat_unit.max(1) as f64 / 4.0));
                }
                if ui.small_button("×").clicked() {
                    delete = Some(k);
                }
                ui.end_row();
            }
        });
    });
    if let Some(k) = delete {
        changes.remove(k);
        changed = true;
    }
    if changed {
        changes.sort_by_key(|c| c.tick);
        app.project.bpm = bpm;
        app.project.tempo_changes = changes;
    } else if let Some((k, secs)) = smpte_edit {
        let mut q = app.project.clone();
        q.bpm = bpm;
        q.tempo_changes = changes;
        if engine::sync::place_tempo_at_smpte(&mut q, k, secs).is_some() {
            app.project.bpm = q.bpm;
            app.project.tempo_changes = q.tempo_changes;
        } else {
            app.status = tx("Posizione SMPTE non raggiungibile con un ritmo valido", "SMPTE position not reachable with a valid tempo").into();
        }
    }
}

fn signature_list(app: &mut SonoraApp, ui: &mut Ui) {
    let pos = app.position().max(0.0) as u64;
    ui.horizontal(|ui| {
        crate::theme::menu_btn(ui, tx("Modifica", "Edit"), |ui| {
            if crate::theme::btn(ui, tx("Crea tempo", "Create Time Signature")).clicked() {
                crate::timeline::new_signature_dialog(app, false, pos);
                ui.close();
            }
            if crate::theme::btn(ui, tx("Crea tonalità", "Create Key Signature")).clicked() {
                crate::timeline::new_signature_dialog(app, true, pos);
                ui.close();
            }
        });
        // "+ Tempo": tipo dell'evento da inserire (in Logic italiano il metro si chiama Tempo).
        if crate::theme::btn(ui, "+").clicked() {
            crate::timeline::new_signature_dialog(app, app.win.sig_new_key, pos);
        }
        egui::ComboBox::from_id_salt("sig_new").selected_text(if app.win.sig_new_key { tx("Tonalità", "Key") } else { tx("Tempo", "Time") }).show_ui(ui, |ui| {
            crate::theme::sel_value(ui, &mut app.win.sig_new_key, false, tx("Tempo", "Time"));
            crate::theme::sel_value(ui, &mut app.win.sig_new_key, true, tx("Tonalità", "Key"));
        });
        set_label(ui, "Set di metri e armature", "Signature Set");
    });
    let p = app.project.clone();
    let mut rows: Vec<(u64, String, u8, usize)> = Vec::new();
    rows.push((0, format!("{}/{}", p.beats_per_bar, p.beat_unit), 0, usize::MAX));
    for (k, s) in p.signature_changes.iter().enumerate() {
        rows.push((s.tick, format!("{}/{}", s.beats, s.unit), 0, k));
    }
    for (k, c) in p.key_changes.iter().enumerate() {
        rows.push((c.tick, c.name(), 1, k));
    }
    if p.key_changes.iter().all(|k| k.tick > 0) {
        rows.push((0, p.key_at(0).name(), 1, usize::MAX));
    }
    rows.sort_by_key(|r| (r.0, r.2));
    let mut delete = None;
    egui::Grid::new("sig_grid").striped(true).num_columns(4).show(ui, |ui| {
        for h in [tx("Posizione", "Position"), tx("Tipo", "Type"), tx("Valore", "Value"), ""] {
            ui.label(RichText::new(h).color(theme::TEXT_DIM).size(11.0));
        }
        ui.end_row();
        for (tick, val, kind, k) in rows {
            ui.label(p.format_position(tick));
            ui.label(if kind == 0 { tx("Tempo", "Time") } else { tx("Tonalità", "Key") });
            ui.label(val);
            if k != usize::MAX && ui.small_button("×").clicked() {
                delete = Some((kind, k));
            } else if k == usize::MAX {
                ui.label("");
            }
            ui.end_row();
        }
    });
    if let Some((kind, k)) = delete {
        if kind == 0 {
            app.project.signature_changes.remove(k);
        } else {
            app.project.key_changes.remove(k);
        }
    }
}

/// Note Pad (Ctrl+Alt+Shift+P): note del progetto e della traccia.
pub fn note_pad(app: &mut SonoraApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        if crate::theme::sel_label(ui, app.win.note_tab == 0, RichText::new(tx("Progetto", "Project")).strong()).clicked() {
            app.win.note_tab = 0;
        }
        if crate::theme::sel_label(ui, app.win.note_tab == 1, RichText::new(tx("Traccia", "Track")).strong()).clicked() {
            app.win.note_tab = 1;
        }
    });
    ui.separator();
    if app.win.note_tab == 0 {
        ui.add(egui::TextEdit::multiline(&mut app.project.notes).desired_width(f32::INFINITY).desired_rows(20).hint_text(tx("Note del progetto", "Project notes")));
    } else if let Some(id) = app.selected_track {
        let name = app.project.track(id).map(|t| t.name.clone()).unwrap_or_default();
        ui.label(RichText::new(name).color(theme::TEXT_DIM));
        if let Some(t) = app.project.track_mut(id) {
            ui.add(egui::TextEdit::multiline(&mut t.notes).desired_width(f32::INFINITY).desired_rows(20).hint_text(tx("Note della traccia", "Track notes")));
        }
    } else {
        ui.label(tx("Seleziona una traccia", "Select a track"));
    }
}

/// Finestra fluttuante dei controlli di riproduzione.
pub fn transport_float(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.win.transport_float {
        return;
    }
    let mut open = true;
    egui::Window::new(tx("Controlli di riproduzione", "Transport")).open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, "⏮").clicked() {
                app.seek(0);
            }
            if crate::theme::btn(ui, "■").clicked() {
                app.stop();
            }
            if crate::theme::btn(ui, if app.playing() { "⏸" } else { "▶" }).clicked() {
                app.toggle_play();
            }
            if crate::theme::btn(ui, RichText::new("●").color(Color32::from_rgb(0xe0, 0x40, 0x40))).clicked() {
                app.toggle_record();
            }
            ui.separator();
            let pos = app.position().max(0.0) as u64;
            ui.label(RichText::new(app.project.format_position(pos)).monospace().size(15.0));
            ui.label(RichText::new(format!("{:.1}", app.project.bpm_at(pos))).monospace());
        });
    });
    ctx.request_repaint_after(std::time::Duration::from_millis(60));
    app.win.transport_float = open;
}

/// Finestra fluttuante Evento: il primo evento selezionato (posizione, nota, velocity, lunghezza).
pub fn event_float(app: &mut SonoraApp, ctx: &egui::Context) {
    if !app.win.event_float {
        return;
    }
    let mut open = true;
    let p = app.project.clone();
    let start = app.selected_region_ref().map(|r| r.start).unwrap_or(0);
    let first = app.selected_notes.first().copied();
    egui::Window::new(tx("Evento", "Event")).open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
        let Some(i) = first else {
            ui.label(RichText::new(tx("Nessun evento selezionato", "No event selected")).color(theme::TEXT_DIM));
            return;
        };
        let Some(mut n) = app.selected_region_ref().and_then(|r| r.notes.get(i).copied()) else { return };
        let mut changed = false;
        egui::Grid::new("ev_float").num_columns(4).show(ui, |ui| {
            for h in [tx("Posizione", "Position"), tx("Nota", "Note"), "Vel", tx("Lunghezza", "Length")] {
                ui.label(RichText::new(h).size(11.0).color(theme::TEXT_DIM));
            }
            ui.end_row();
            let mut abs = start + n.start;
            if tick_drag(ui, &p, &mut abs).changed() {
                n.start = abs.saturating_sub(start);
                changed = true;
            }
            let mut pitch = n.pitch as i32;
            if ui.add(egui::DragValue::new(&mut pitch).range(0..=127).custom_formatter(|v, _| note_name(v as u8))).changed() {
                n.pitch = pitch as u8;
                changed = true;
            }
            let mut vel = n.velocity as i32;
            if ui.add(egui::DragValue::new(&mut vel).range(1..=127)).changed() {
                n.velocity = vel as u8;
                changed = true;
            }
            if len_drag(ui, &mut n.length).changed() {
                changed = true;
            }
            ui.end_row();
        });
        if changed {
            if let Some(r) = app.selected_region_mut() {
                if let Some(x) = r.notes.get_mut(i) {
                    *x = n;
                }
            }
        }
    });
    app.win.event_float = open;
}
