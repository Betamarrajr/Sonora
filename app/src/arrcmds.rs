//! Comandi dell'area tracce dei menu Modifica e Funzioni di Logic Pro (Fase 7): selezione per
//! criteri, Sposta, Rifila, Dividi, Taglia/inserisci tempo, Lunghezza, Ripeti, Converti, Separa
//! eventi MIDI, Alias, colori, nomi, normalizzazione, parametri regione permanenti, Rimuovi
//! silenzio, valore di spostamento (nudge), più le finestre di dialogo collegate.

use crate::app::{Clipboard, RenameTarget, SonoraApp};
use crate::keys::Action as A;
use crate::theme;
use eframe::egui::{self, RichText, Ui};
use engine::lang::tx;
use engine::{PPQ, Region};

/// Valore di spostamento (Imposta valore di spostamento su ▸, ordine e nomi di Logic).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NudgeValue {
    Bar,
    Beat,
    #[default]
    Division,
    Ticks10,
    Tick,
    /// Durata dell'ingresso step (tastiera di inserimento step).
    StepInput,
    /// Nota da 1/n.
    Note(u8),
    /// Terzina da 1/n (n = 2…64; durata 1/(n·3/2)).
    Triplet(u8),
    Frames5,
    Frame,
    HalfFrame,
    /// Bit SMPTE (1/80 di fotogramma).
    SmpteBit,
    Ms10,
    Ms1,
    Sample,
}

impl NudgeValue {
    /// Voci del menu; None = separatore.
    pub const MENU: [Option<NudgeValue>; 27] = [
        Some(NudgeValue::Bar),
        Some(NudgeValue::Beat),
        Some(NudgeValue::Division),
        Some(NudgeValue::Ticks10),
        Some(NudgeValue::Tick),
        Some(NudgeValue::StepInput),
        None,
        Some(NudgeValue::Note(1)),
        Some(NudgeValue::Note(2)),
        Some(NudgeValue::Note(4)),
        Some(NudgeValue::Note(8)),
        Some(NudgeValue::Note(16)),
        Some(NudgeValue::Note(32)),
        Some(NudgeValue::Note(64)),
        Some(NudgeValue::Triplet(2)),
        Some(NudgeValue::Triplet(4)),
        Some(NudgeValue::Triplet(8)),
        Some(NudgeValue::Triplet(16)),
        Some(NudgeValue::Triplet(32)),
        Some(NudgeValue::Triplet(64)),
        None,
        Some(NudgeValue::Frames5),
        Some(NudgeValue::Frame),
        Some(NudgeValue::HalfFrame),
        Some(NudgeValue::SmpteBit),
        None,
        Some(NudgeValue::Ms10),
    ];
    pub const ALL: [NudgeValue; 9] = [NudgeValue::Tick, NudgeValue::Division, NudgeValue::Beat, NudgeValue::Bar, NudgeValue::Frame, NudgeValue::HalfFrame, NudgeValue::Sample, NudgeValue::Ms1, NudgeValue::Ms10];
    pub fn label(self) -> String {
        match self {
            NudgeValue::Bar => tx("Misura", "Bar").into(),
            NudgeValue::Beat => tx("Battito", "Beat").into(),
            NudgeValue::Division => tx("Divisione", "Division").into(),
            NudgeValue::Ticks10 => tx("10 tick", "10 Ticks").into(),
            NudgeValue::Tick => tx("Tick", "Tick").into(),
            NudgeValue::StepInput => tx("Ingresso step", "Step Input").into(),
            NudgeValue::Note(n) => engine::tf!("Nota da 1/{n}", "1/{n} Note"),
            NudgeValue::Triplet(n) => engine::tf!("Terzina da 1/{n} (1/{})", "1/{n} Triplet (1/{})", n as u32 * 3 / 2),
            NudgeValue::Frames5 => tx("5 Fotogrammi", "5 Frames").into(),
            NudgeValue::Frame => tx("Fotogramma", "Frame").into(),
            NudgeValue::HalfFrame => tx("1/2 fotogramma", "1/2 Frame").into(),
            NudgeValue::SmpteBit => tx("Bit SMPTE", "SMPTE Bit").into(),
            NudgeValue::Ms10 => "10 ms".into(),
            NudgeValue::Ms1 => "1 ms".into(),
            NudgeValue::Sample => tx("Campione", "Sample").into(),
        }
    }
    pub fn action(self) -> Option<A> {
        Some(match self {
            NudgeValue::Tick => A::NudgeTick,
            NudgeValue::Division => A::NudgeDivision,
            NudgeValue::Beat => A::NudgeBeat,
            NudgeValue::Bar => A::NudgeBar,
            NudgeValue::Frame => A::NudgeFrame,
            NudgeValue::HalfFrame => A::NudgeHalfFrame,
            NudgeValue::Sample => A::NudgeSample,
            NudgeValue::Ms1 => A::Nudge1ms,
            NudgeValue::Ms10 => A::Nudge10ms,
            _ => return None,
        })
    }
    /// Durata in tick alla posizione `at`.
    pub fn ticks(self, p: &engine::Project, at: u64) -> u64 {
        let secs = |s: f64| -> u64 { (s * p.bpm_at(at) / 60.0 * PPQ as f64).round().max(1.0) as u64 };
        let fr = p.frame_rate.max(1.0) as f64;
        match self {
            NudgeValue::Tick => 1,
            NudgeValue::Ticks10 => 10,
            NudgeValue::Division => (PPQ * 4 / p.division.max(1) as u64).max(1),
            // Ingresso step: la durata scelta nella tastiera di inserimento step (default 1/16).
            NudgeValue::StepInput => (PPQ / 4).max(1),
            NudgeValue::Note(n) => (PPQ * 4 / n.max(1) as u64).max(1),
            NudgeValue::Triplet(n) => (PPQ * 4 * 2 / (n.max(1) as u64 * 3)).max(1),
            NudgeValue::Beat => p.bar_at(at).beat_len(),
            NudgeValue::Bar => p.bar_at(at).len,
            NudgeValue::Frames5 => secs(5.0 / fr),
            NudgeValue::Frame => secs(1.0 / fr),
            NudgeValue::HalfFrame => secs(0.5 / fr),
            NudgeValue::SmpteBit => secs(1.0 / (fr * 80.0)),
            NudgeValue::Sample => secs(1.0 / p.settings.sample_rate.max(1) as f64),
            NudgeValue::Ms1 => secs(0.001),
            NudgeValue::Ms10 => secs(0.01),
        }
    }
}

/// Modifica ▸ Sposta ▸ Imposta valore di spostamento su ▸ (con la spunta sul valore attuale).
pub fn nudge_value_items(app: &mut SonoraApp, m: &mut crate::menumodel::Mb) {
    let mut list: Vec<Option<NudgeValue>> = NudgeValue::MENU.to_vec();
    list.push(Some(NudgeValue::Ms1));
    list.push(Some(NudgeValue::Sample));
    for v in list {
        let Some(v) = v else {
            m.sep();
            continue;
        };
        let hit = match v.action() {
            Some(a) => m.cmd_check(app, true, app.arr.nudge == v, &v.label(), a),
            None => m.check(true, app.arr.nudge == v, &v.label(), ""),
        };
        if hit {
            app.arr.nudge = v;
        }
    }
}

/// Modifica ▸ Allungamento tempo ▸ Algoritmo di allungamento temporale: (nome, modalità Flex usata
/// per il materiale audio allungato dai comandi «Allunga temporalmente…»). 0–2 nel menu principale,
/// 3–8 in «Algoritmi obsoleti».
pub const STRETCH_ALGOS: [(&str, &str, engine::flex::FlexMode); 9] = [
    ("Universale", "Universal", engine::flex::FlexMode::Polyphonic),
    ("Complesso", "Complex", engine::flex::FlexMode::Polyphonic),
    ("Percussivo", "Percussive", engine::flex::FlexMode::Rhythmic),
    ("Versione 5", "Version 5", engine::flex::FlexMode::Polyphonic),
    ("Qualsiasi materiale", "Any Material", engine::flex::FlexMode::Polyphonic),
    ("Monofonico", "Monophonic", engine::flex::FlexMode::Monophonic),
    ("Pad", "Pads", engine::flex::FlexMode::Polyphonic),
    ("Ritmico", "Rhythmic", engine::flex::FlexMode::Rhythmic),
    ("Solo battiti", "Beats Only", engine::flex::FlexMode::Slicing),
];

/// Finestra "Ripeti regioni" (Ripeti > Più volte) e "Incolla più volte".
#[derive(Clone, Debug)]
pub struct RepeatDialog {
    pub paste: bool,
    pub copies: u32,
    /// Regolazione: 0 = Auto (alla battuta), 1 = nessuna, altrimenti tick della griglia.
    pub adjust: u64,
    pub aliases: bool,
}

/// Finestra "Rimuovi silenzio dalla regione audio".
#[derive(Clone, Debug)]
pub struct SilenceDialog {
    pub region: u64,
    pub threshold: f32,
    pub min_time: f32,
    pub pre_attack: f32,
    pub post_release: f32,
    pub zero_cross: bool,
}

/// Ultima dissolvenza modificata (Applica di nuovo l'ultima dissolvenza).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FadeSpec {
    pub fade_in_ms: f32,
    pub fade_out_ms: f32,
    pub in_curve: f32,
    pub out_curve: f32,
    pub out_type: engine::FadeType,
    pub in_speed: bool,
    pub out_speed: bool,
}

/// Ampiezza predefinita dello Zoom forma d'onda acceso con un clic.
pub const WAVE_ZOOM_DEFAULT: f32 = 2.0;
/// Limiti dello Zoom forma d'onda.
pub const WAVE_ZOOM_MAX: f32 = 16.0;

impl ArrState {
    /// Fattore di ingrandimento verticale delle forme d'onda nell'area tracce (1 = spento).
    pub fn wave_zoom_amount(&self) -> f32 {
        if !self.waveform_zoom {
            return 1.0;
        }
        if self.waveform_zoom_amt <= 0.0 { WAVE_ZOOM_DEFAULT } else { self.waveform_zoom_amt.clamp(1.0, WAVE_ZOOM_MAX) }
    }
}

/// Stato dei comandi di arrangiamento conservato nell'app.
#[derive(Default)]
pub struct ArrState {
    pub nudge: NudgeValue,
    /// Algoritmo di allungamento temporale (indice di STRETCH_ALGOS, 0 = Universale).
    pub stretch_algo: u8,
    pub section_clip: Option<engine::arrange::SectionClip>,
    pub repeat: Option<RepeatDialog>,
    pub length: Option<f64>,
    pub silence: Option<SilenceDialog>,
    pub last_fade: Option<FadeSpec>,
    pub marquee_ruler: bool,
    pub auto_zoom: bool,
    /// Zoom automatico verticale (tutte le tracce visibili).
    pub auto_zoom_v: bool,
    /// Zoom forma d'onda (pulsante della barra dei menu locali).
    pub waveform_zoom: bool,
    /// Ampiezza dello Zoom forma d'onda (0 = predefinita, vedi `wave_zoom_amount`), regolata
    /// tenendo premuto il pulsante e trascinando in verticale.
    pub waveform_zoom_amt: f32,
    /// Regolazione dello Zoom forma d'onda in corso: ampiezza al momento della pressione.
    pub waveform_zoom_hold: Option<f32>,
    /// Stato dello zoom automatico al fotogramma precedente (per accorgersi di quando cambia).
    pub auto_zoom_was: bool,
    pub auto_zoom_v_was: bool,
    /// Zoom prima di accendere lo zoom automatico (orizzontale: pt per battito e scorrimento;
    /// verticale: altezza delle tracce), ripristinato spegnendolo.
    pub zoom_saved_h: Option<(f32, f32)>,
    pub zoom_saved_v: Option<f32>,
    /// Valori impostati dallo zoom automatico: se cambiano altrove lo zoom è manuale e lo zoom
    /// automatico si spegne (come in Logic).
    pub auto_set_h: Option<f32>,
    pub auto_set_v: Option<f32>,
    /// Vista (area tracce) ▸ Griglia spenta.
    pub no_grid: bool,
    /// Vista ▸ Linee dei marcatori.
    pub marker_lines: bool,
    /// Vista ▸ Righello secondario (tempo sotto il righello delle misure).
    pub secondary_ruler: bool,
    /// Vista ▸ Accordi spento (accordi nelle regioni MIDI).
    pub hide_chords: bool,
    pub reassign_pending: Option<u64>,
    pub normalize: Option<NormDialog>,
    /// Ultime impostazioni di Normalizza guadagno regione.
    pub normalize_last: Option<NormDialog>,
    /// Vista ▸ Mostra data di creazione / di ultima modifica.
    pub show_created: bool,
    pub show_modified: bool,
    /// Menu contestuale aperto su un'area di dissolvenza: (regione, entrata).
    pub fade_menu: Option<(u64, bool)>,
}

/// Finestra "Normalizza guadagno": elaborazione (tutte insieme, per traccia, singolarmente),
/// metodo (picco o loudness) e livello target.
#[derive(Clone, Debug)]
pub struct NormDialog {
    pub process: u8,
    pub loudness: bool,
    pub target: f32,
    /// Celle Live Loops audio da normalizzare (Funzioni ▸ Normalizza guadagno cella…): vuoto =
    /// regioni selezionate dell'area tracce.
    pub cells: Vec<(usize, u64)>,
}

/// Il comando appartiene a questo modulo?
pub fn handles(a: A) -> bool {
    use A::*;
    matches!(
        a,
        SelectAllFollowing
            | SelectAllFollowingSameTrack
            | SelectSameColored
            | SelectEqual
            | SelectSimilar
            | SelectFirst
            | SelectLast
            | MoveToPlayhead
            | MoveToPlayheadNext
            | StartToPlayhead
            | EndToPlayhead
            | NudgeLengthLeft
            | NudgeLengthRight
            | SlipLeft
            | SlipRight
            | RotateLeft
            | RotateRight
            | ShuffleLeft
            | ShuffleRight
            | MoveToSelectedTrack
            | MoveToRecordedPosition
            | CutSection
            | CopySection
            | InsertSilence
            | InsertSection
            | RepeatSection
            | RemoveOverlaps
            | TrimEndToNext
            | FillWithinLocators
            | CropOutsideLocators
            | OptimalLengths
            | SplitByLocators
            | SeparateByPitch
            | SeparateByChannel
            | JoinPerTrack
            | LoopsToRegions
            | RepetitionsToLoops
            | LengthChange
            | LengthDouble
            | LengthHalve
            | RepeatMultiple
            | DeleteAndMove
            | PasteMultiple
            | MakeAlias
            | AliasToCopy
            | SelectAliases
            | SelectOriginal
            | SelectOrphanAliases
            | DeleteOrphanAliases
            | ReassignAlias
            | ColorByTrack
            | ColorTracksByRegion
            | NormalizeRegionGain
            | ApplyParamsPermanently
            | ApplyParamsExceptDelay
            | ApplyQuantization
            | Dequantize
            | RemoveSilence
            | ReverseToggle
            | RenameRegion
            | NameRegionsByTrack
            | NameTracksByRegion
            | TimeStretchToLocators
            | TimeStretchToBar
            | ApplyLastFade
            | ApplyDefaultCrossfade
            | NudgeTick
            | NudgeDivision
            | NudgeBeat
            | NudgeBar
            | NudgeFrame
            | NudgeHalfFrame
            | NudgeSample
            | Nudge1ms
            | Nudge10ms
            | MarqueeRuler
            | AutoZoom
            | SnapZeroCrossings
            | MakeGroove
    )
}

fn region_color(app: &SonoraApp, rid: u64) -> [u8; 3] {
    let r = app.region_ref(rid);
    r.and_then(|r| r.p.color).or_else(|| app.track_of_region(rid).and_then(|t| app.project.track(t)).map(|t| t.color)).unwrap_or([0, 0, 0])
}

fn same_content(a: &Region, b: &Region) -> bool {
    a.length == b.length && a.notes == b.notes && a.audio.as_ref().map(|c| (c.file, c.offset, c.frames)) == b.audio.as_ref().map(|c| (c.file, c.offset, c.frames))
}

impl SonoraApp {
    /// Regione audio che inizia esattamente dove finisce `id` sulla stessa traccia.
    pub fn next_adjacent_audio(&self, id: u64) -> Option<u64> {
        let t = self.track_of_region(id)?;
        let r = self.region_ref(id)?;
        let end = r.end();
        self.project.track(t)?.regions.iter().find(|n| n.id != id && n.audio.is_some() && n.start.abs_diff(end) <= 2).map(|n| n.id)
    }

    /// Dissolvenze dalla selezione a riquadro, con le regole di Logic per ogni traccia.
    pub fn fade_marquee(&mut self, m: &crate::app::MarqueeSel) {
        let edits = self.project.marquee_fades(m.start, m.end, &m.tracks);
        if edits.is_empty() {
            self.status = tx("Nessuna dissolvenza da creare nella selezione", "No fade to create in the selection").into();
            return;
        }
        for (id, fin, fout) in edits {
            if let Some(r) = self.region_mut(id) {
                for c in r.clips_mut() {
                    if let Some(v) = fin {
                        c.fade_in_ms = v;
                    }
                    if let Some((v, t)) = fout {
                        c.fade_out_ms = v;
                        c.fade_out_type = t;
                    }
                }
            }
        }
    }

    /// Quantizza > Crea template groove: dalle regioni selezionate (note MIDI o transienti audio).
    pub fn make_groove(&mut self, sel: &[u64]) {
        let Some(&first) = sel.first() else {
            self.status = tx("Seleziona una o più regioni", "Select one or more regions").into();
            return;
        };
        let mut audio_onsets: Vec<u64> = Vec::new();
        for &id in sel {
            let Some(r) = self.region_ref(id).cloned() else { continue };
            let Some(clip) = r.audio.as_ref() else { continue };
            let Some(data) = self.pool.files.get(&clip.file).map(|l| l.data.clone()) else { continue };
            let sr = data.sample_rate.max(1) as f64;
            let t0 = self.project.tick_to_seconds(r.start as f64);
            for s in engine::flex::detect_transients(&data) {
                let s = s as u64;
                if s < clip.offset || s >= clip.offset + clip.frames {
                    continue;
                }
                let secs = (s - clip.offset) as f64 / sr * clip.stretch;
                audio_onsets.push(self.project.seconds_to_tick(t0 + secs).round() as u64);
            }
        }
        let name = self.region_ref(first).map(|r| r.name.clone()).unwrap_or_default();
        self.project.grooves.retain(|g| g.source != first);
        self.project.grooves.push(engine::GrooveTemplate { source: first, name: name.clone(), also: sel[1..].to_vec(), audio_onsets });
        self.status = engine::tf!("Template groove «{name}» creato", "Groove template \"{name}\" created");
    }

    /// Scrub MIDI: suona brevemente le note delle regioni non mute con l'inizio tra `a` e `b`.
    pub fn scrub_midi(&mut self, a: u64, b: u64) {
        let (lo, hi) = (a.min(b), a.max(b));
        if hi == lo || hi - lo > PPQ * 8 {
            return;
        }
        let any_solo = self.project.any_solo();
        let mut hits: Vec<(u64, u8, u8)> = Vec::new();
        for t in &self.project.tracks {
            if t.mute || (any_solo && !t.solo) || t.is_audio() {
                continue;
            }
            for r in t.regions.iter().filter(|r| !r.muted && r.audio.is_none() && r.start < hi && r.end() > lo) {
                let notes = r.p.alias_of.and_then(|s| self.project.region_by_id(s)).map(|o| o.notes.clone()).unwrap_or_else(|| r.notes.clone());
                for n in r.playback_notes_from(&notes, None) {
                    let at = r.start + n.start;
                    if at >= lo && at < hi && n.start < r.length && hits.len() < 16 {
                        hits.push((t.id, n.pitch, n.velocity));
                    }
                }
            }
        }
        let off = std::time::Instant::now() + std::time::Duration::from_millis(120);
        for (t, p, v) in hits {
            self.note_on(t, p, v);
            self.pending_note_offs.push((off, t, p));
        }
    }

    fn all_regions_list(&self) -> Vec<(u64, Region)> {
        self.project.tracks.iter().flat_map(|t| t.regions.iter().map(move |r| (t.id, r.clone()))).collect()
    }

    pub(crate) fn select_ids(&mut self, ids: Vec<(u64, u64)>) {
        self.clear_region_selection();
        if let Some(&(t, r)) = ids.first() {
            self.select_region(t, r);
            self.region_sel = ids.iter().map(|x| x.1).collect();
        }
    }

    /// Locatori (o selezione a cornice, se c'è).
    fn locators_or_marquee(&self) -> (u64, u64) {
        match &self.marquee {
            Some(m) => (m.start, m.end),
            None => (self.project.loop_start, self.project.loop_end),
        }
    }

    pub(crate) fn nudge_ticks(&self) -> u64 {
        let at = self.selected_region_ids().first().and_then(|r| self.region_ref(*r)).map(|r| r.start).unwrap_or(0);
        self.arr.nudge.ticks(&self.project, at)
    }

    /// Esegue un comando di questo modulo.
    pub fn run_arrange(&mut self, a: A) {
        let sel = self.selected_region_ids();
        let pos = self.position().max(0.0) as u64;
        match a {
            A::SelectAllFollowing => {
                let from = sel.iter().filter_map(|r| self.region_ref(*r)).map(|r| r.start).min().unwrap_or(pos);
                let ids = self.all_regions_list().into_iter().filter(|(_, r)| r.start >= from).map(|(t, r)| (t, r.id)).collect();
                self.select_ids(ids);
            }
            A::SelectAllFollowingSameTrack => {
                let Some(t) = sel.first().and_then(|r| self.track_of_region(*r)).or(self.selected_track) else { return };
                let from = sel.iter().filter_map(|r| self.region_ref(*r)).map(|r| r.start).min().unwrap_or(pos);
                let ids = self.project.track(t).map(|tr| tr.regions.iter().filter(|r| r.start >= from).map(|r| (t, r.id)).collect()).unwrap_or_default();
                self.select_ids(ids);
            }
            A::SelectSameColored => {
                let Some(&first) = sel.first() else { return };
                let c = region_color(self, first);
                let ids: Vec<(u64, u64)> = self.all_regions_list().into_iter().filter(|(_, r)| region_color(self, r.id) == c).map(|(t, r)| (t, r.id)).collect();
                self.select_ids(ids);
            }
            A::SelectEqual | A::SelectSimilar => {
                let Some(first) = sel.first().and_then(|r| self.region_ref(*r)).cloned() else { return };
                let beat = PPQ;
                let ids = self
                    .all_regions_list()
                    .into_iter()
                    .filter(|(_, r)| {
                        if a == A::SelectEqual {
                            same_content(r, &first)
                        } else {
                            r.audio.is_some() == first.audio.is_some() && (r.length + beat / 2) / beat == (first.length + beat / 2) / beat
                        }
                    })
                    .map(|(t, r)| (t, r.id))
                    .collect();
                self.select_ids(ids);
            }
            A::SelectFirst | A::SelectLast => {
                let t = self.selected_track;
                let mut v: Vec<(u64, Region)> = self.all_regions_list().into_iter().filter(|(tt, _)| t.is_none_or(|x| x == *tt)).collect();
                v.sort_by_key(|(_, r)| r.start);
                let pick = if a == A::SelectFirst { v.first() } else { v.last() };
                if let Some((t, r)) = pick {
                    let (t, id) = (*t, r.id);
                    self.select_region(t, id);
                }
            }
            A::MoveToPlayhead | A::MoveToPlayheadNext => {
                if sel.is_empty() {
                    return;
                }
                self.project.move_regions_to(&sel, pos);
                if a == A::MoveToPlayheadNext {
                    // Seleziona la regione successiva della traccia (Pickup Clock+).
                    if let Some(t) = sel.first().and_then(|r| self.track_of_region(*r)) {
                        let end = sel.iter().filter_map(|r| self.region_ref(*r)).map(|r| r.end()).max().unwrap_or(pos);
                        let next = self.project.track(t).and_then(|tr| tr.regions.iter().filter(|r| !sel.contains(&r.id) && r.start >= end).min_by_key(|r| r.start)).map(|r| r.id);
                        if let Some(n) = next {
                            self.select_region(t, n);
                        }
                        self.seek(end);
                    }
                }
            }
            A::StartToPlayhead | A::EndToPlayhead => {
                if let Some(m) = self.marquee.as_mut() {
                    if a == A::StartToPlayhead {
                        m.start = pos.min(m.end.saturating_sub(1));
                    } else {
                        m.end = pos.max(m.start + 1);
                    }
                    return;
                }
                for id in sel {
                    let Some(r) = self.region_ref(id).cloned() else { continue };
                    if pos <= r.start || pos >= r.end() {
                        if a == A::EndToPlayhead && pos > r.start {
                            if let Some(g) = self.region_mut(id) {
                                g.length = pos - r.start;
                            }
                        }
                        continue;
                    }
                    if r.audio.is_none() {
                        if let Some(g) = self.region_mut(id) {
                            if a == A::StartToPlayhead {
                                g.trim_start(pos);
                            } else {
                                g.length = pos - g.start;
                            }
                        }
                    } else if let Some(right) = self.project.split_region(id, pos) {
                        // Audio: si divide e si toglie la parte esclusa.
                        let gone = if a == A::StartToPlayhead { id } else { right };
                        for t in &mut self.project.tracks {
                            t.regions.retain(|x| x.id != gone);
                        }
                    }
                }
            }
            A::NudgeLengthLeft | A::NudgeLengthRight => {
                let d = self.nudge_ticks();
                for id in sel {
                    if let Some(g) = self.region_mut(id) {
                        g.length = if a == A::NudgeLengthRight { g.length + d } else { g.length.saturating_sub(d).max(1) };
                    }
                }
            }
            A::SlipLeft | A::SlipRight => {
                let d = self.nudge_ticks() as i64;
                self.project.slip(&sel, if a == A::SlipRight { d } else { -d });
            }
            A::RotateLeft | A::RotateRight => {
                let d = self.nudge_ticks() as i64;
                self.project.rotate(&sel, if a == A::RotateRight { d } else { -d });
            }
            A::ShuffleLeft => self.project.shuffle_left(&sel),
            A::ShuffleRight => self.project.shuffle_right(&sel),
            A::MoveToSelectedTrack => {
                if let Some(t) = self.selected_track {
                    let n = self.project.move_regions_to_track(&sel, t);
                    if n < sel.len() {
                        self.status = tx("Alcune regioni non sono compatibili con la traccia selezionata", "Some regions don't match the selected track type").into();
                    }
                }
            }
            A::MoveToRecordedPosition => {
                let mut moved = 0;
                for id in sel {
                    let Some(c) = self.region_ref(id).and_then(|r| r.audio.clone()) else { continue };
                    let Some(f) = self.project.audio_file(c.file).cloned() else { continue };
                    let path = crate::audiopool::resolve(&f.path, self.path.as_deref());
                    let Some(tr) = crate::importers::bwf_time_ref(&path) else { continue };
                    let secs = (tr + c.offset) as f64 / f.sample_rate.max(1) as f64;
                    let tick = self.project.seconds_to_tick(secs).max(0.0).round() as u64;
                    if let Some(g) = self.region_mut(id) {
                        g.start = tick;
                        moved += 1;
                    }
                }
                if moved == 0 {
                    self.status = tx("Nessuna regione con riferimento temporale (file registrati o Broadcast Wave)", "No time-stamped region (recorded or Broadcast Wave files)").into();
                }
            }
            A::CutSection | A::CopySection | A::InsertSilence | A::RepeatSection => {
                let (l, r) = (self.project.loop_start, self.project.loop_end);
                if r <= l {
                    self.status = tx("Imposta i localizzatori (il ciclo) prima", "Set the locators (cycle) first").into();
                    return;
                }
                let global = sel.is_empty();
                match a {
                    A::CutSection => {
                        let c = self.project.cut_section(l, r, &sel, global);
                        self.arr.section_clip = Some(c);
                        self.clear_region_selection();
                    }
                    A::CopySection => self.arr.section_clip = Some(self.project.copy_section(l, r, &sel)),
                    A::InsertSilence => self.project.insert_silence(l, r, &sel, global),
                    _ => {
                        self.project.repeat_section(l, r, &sel, global);
                    }
                }
            }
            A::InsertSection => {
                let Some(c) = self.arr.section_clip.clone() else {
                    self.status = tx("Prima taglia o copia una sezione tra i localizzatori", "Cut or copy a section between the locators first").into();
                    return;
                };
                let at = self.project.snap_bar_floor(pos);
                self.project.insert_section(at, &c, &[], true);
            }
            A::RemoveOverlaps => self.project.remove_overlaps(&sel),
            A::TrimEndToNext => self.project.trim_end_to_next(&sel),
            A::FillWithinLocators => {
                let (l, r) = (self.project.loop_start, self.project.loop_end);
                self.project.fill_within_locators(l, r, &sel);
            }
            A::CropOutsideLocators => {
                let (l, r) = self.locators_or_marquee();
                let tracks: Option<Vec<u64>> = self.marquee.as_ref().map(|m| m.tracks.clone());
                let ids: Vec<u64> = if let Some(ts) = &tracks {
                    self.project.tracks.iter().filter(|t| ts.contains(&t.id)).flat_map(|t| t.regions.iter().filter(|x| x.start < r && x.end() > l).map(|x| x.id)).collect()
                } else {
                    sel.clone()
                };
                let mut keep = Vec::new();
                for id in ids {
                    let mut cur = id;
                    if let Some(right) = self.project.split_region(cur, l) {
                        self.project.tracks.iter_mut().for_each(|t| t.regions.retain(|x| x.id != cur));
                        cur = right;
                    }
                    if let Some(right) = self.project.split_region(cur, r) {
                        self.project.tracks.iter_mut().for_each(|t| t.regions.retain(|x| x.id != right));
                    }
                    keep.push(cur);
                }
                self.marquee = None;
                let ids: Vec<(u64, u64)> = keep.iter().filter_map(|r| self.track_of_region(*r).map(|t| (t, *r))).collect();
                self.select_ids(ids);
            }
            A::OptimalLengths => {
                for id in sel {
                    let Some(r) = self.region_ref(id).cloned().filter(|r| r.audio.is_none() && !r.notes.is_empty()) else { continue };
                    let a0 = r.start + r.notes.iter().map(|n| n.start).min().unwrap_or(0);
                    let a1 = r.start + r.notes.iter().map(|n| n.start + n.length).max().unwrap_or(0);
                    let ns = self.project.snap_bar_floor(a0);
                    let b = self.project.bar_at(a1.saturating_sub(1));
                    let ne = if a1 > b.start { b.end() } else { b.start };
                    if let Some(g) = self.region_mut(id) {
                        g.trim_start(ns.max(g.start.min(ns)));
                        if ns < g.start {
                            // Inizio anticipato: le note si spostano rispetto al nuovo inizio.
                            let d = g.start - ns;
                            for n in &mut g.notes {
                                n.start += d;
                            }
                            g.start = ns;
                        }
                        g.length = ne.saturating_sub(g.start).max(1);
                    }
                }
            }
            A::SplitByLocators => {
                if self.marquee.is_some() {
                    let inner = self.marquee_split();
                    self.marquee = None;
                    let ids: Vec<(u64, u64)> = inner.iter().filter_map(|r| self.track_of_region(*r).map(|t| (t, *r))).collect();
                    self.select_ids(ids);
                } else {
                    let (l, r) = (self.project.loop_start, self.project.loop_end);
                    self.project.split_by_locators(l, r, &sel);
                }
            }
            A::SeparateByPitch => {
                let made = self.project.demix_by_pitch(&sel);
                self.status = engine::tf!("Create {} tracce", "Created {} tracks", made.len());
            }
            A::SeparateByChannel => {
                // Le note di Sonora sono sul canale della traccia: un solo canale, nessuna separazione.
                self.status = tx("Tutti gli eventi sono sullo stesso canale MIDI", "All events are on the same MIDI channel").into();
            }
            A::JoinPerTrack => {
                let groups: Vec<Vec<u64>> = self.project.tracks.iter().map(|t| t.regions.iter().filter(|r| sel.contains(&r.id)).map(|r| r.id).collect::<Vec<u64>>()).filter(|v| v.len() > 1).collect();
                for g in groups {
                    self.region_sel = g.clone();
                    self.selected_region = self.track_of_region(g[0]).map(|t| (t, g[0]));
                    self.glue_regions(g[0]);
                }
            }
            A::LoopsToRegions => {
                for id in sel {
                    self.project.loops_to_regions(id);
                }
            }
            A::RepetitionsToLoops => {
                let n = self.project.repetitions_to_loops(&sel);
                self.status = engine::tf!("{n} ripetizioni convertite in loop", "{n} repetitions converted to loops");
            }
            A::LengthChange => self.arr.length = Some(2.0),
            A::LengthDouble => self.project.double_length(&sel),
            A::LengthHalve => self.project.halve_length(&sel),
            A::RepeatMultiple => self.arr.repeat = Some(RepeatDialog { paste: false, copies: 1, adjust: 0, aliases: false }),
            A::PasteMultiple => self.arr.repeat = Some(RepeatDialog { paste: true, copies: 2, adjust: 0, aliases: false }),
            A::DeleteAndMove => {
                self.project.detach_aliases_of(&sel);
                self.project.delete_and_move(&sel);
                self.clear_region_selection();
            }
            A::MakeAlias => {
                let Some(t) = self.selected_track else { return };
                let mut at = pos;
                let mut made = Vec::new();
                for id in sel {
                    let len = self.region_ref(id).map(|r| r.length).unwrap_or(0);
                    if let Some(n) = self.project.make_alias(id, t, at) {
                        made.push((t, n));
                        at += len;
                    }
                }
                if made.is_empty() {
                    self.status = tx("Gli alias si creano solo da regioni MIDI su una traccia MIDI", "Aliases can only be made from MIDI regions onto a MIDI track").into();
                }
                self.select_ids(made);
            }
            A::AliasToCopy => self.project.alias_to_copy(&sel),
            A::SelectAliases => {
                let mut ids = Vec::new();
                for id in &sel {
                    let src = self.region_ref(*id).and_then(|r| r.p.alias_of).unwrap_or(*id);
                    for x in self.project.aliases_of(src) {
                        if let Some(t) = self.track_of_region(x) {
                            ids.push((t, x));
                        }
                    }
                }
                self.select_ids(ids);
            }
            A::SelectOriginal => {
                let ids = sel.iter().filter_map(|i| self.region_ref(*i).and_then(|r| r.p.alias_of)).filter_map(|s| self.track_of_region(s).map(|t| (t, s))).collect();
                self.select_ids(ids);
            }
            A::SelectOrphanAliases => {
                let ids = self.project.orphan_aliases().into_iter().filter_map(|s| self.track_of_region(s).map(|t| (t, s))).collect();
                self.select_ids(ids);
            }
            A::DeleteOrphanAliases => {
                let o = self.project.orphan_aliases();
                self.project.tracks.iter_mut().for_each(|t| t.regions.retain(|r| !o.contains(&r.id)));
            }
            A::ReassignAlias => {
                // Selezione: alias e una regione MIDI normale (il nuovo originale).
                let target = sel.iter().copied().find(|i| self.region_ref(*i).is_some_and(|r| r.p.alias_of.is_none() && r.audio.is_none()));
                if let Some(tg) = target {
                    for id in &sel {
                        if let Some(r) = self.region_mut(*id).filter(|r| r.p.alias_of.is_some()) {
                            r.p.alias_of = Some(tg);
                        }
                    }
                } else {
                    self.status = tx("Seleziona gli alias e la regione da usare come originale", "Select the aliases and the region to use as original").into();
                }
            }
            A::ColorByTrack => {
                for id in sel {
                    if let Some(r) = self.region_mut(id) {
                        r.p.color = None;
                    }
                }
            }
            A::ColorTracksByRegion => {
                for id in sel {
                    let c = self.region_ref(id).and_then(|r| r.p.color);
                    if let (Some(c), Some(t)) = (c, self.track_of_region(id)) {
                        if let Some(tr) = self.project.track_mut(t) {
                            tr.color = c;
                        }
                    }
                }
            }
            A::NormalizeRegionGain => {
                if sel.iter().any(|i| self.region_ref(*i).is_some_and(|r| r.audio.is_some())) {
                    self.arr.normalize = Some(NormDialog { process: 2, loudness: false, target: 0.0, cells: Vec::new() });
                } else {
                    self.status = tx("Seleziona regioni audio", "Select audio regions").into();
                }
            }
            A::ApplyParamsPermanently | A::ApplyParamsExceptDelay => {
                for id in sel {
                    let bpm = self.region_ref(id).map(|r| self.project.bpm_at(r.start)).unwrap_or(120.0);
                    if let Some(r) = self.region_mut(id) {
                        r.apply_params_permanently(a == A::ApplyParamsExceptDelay, bpm);
                    }
                }
            }
            A::MakeGroove => self.make_groove(&sel),
            A::ApplyQuantization => {
                for id in sel {
                    let groove = self.region_ref(id).and_then(|r| r.p.groove.and_then(|g| self.project.groove_grid(g, r.start)));
                    if let Some(r) = self.region_mut(id).filter(|r| r.audio.is_none() && (r.quantize > 0 || groove.is_some())) {
                        let played = r.playback_notes_from(&r.notes.clone(), groove.as_ref());
                        r.p.groove = None;
                        for (n, p) in r.notes.iter_mut().zip(played) {
                            n.start = p.start;
                        }
                        r.quantize = 0;
                        r.p.quantize2 = 0;
                        r.p.q_swing = None;
                    }
                }
            }
            A::Dequantize => {
                for id in sel {
                    if let Some(r) = self.region_mut(id) {
                        r.quantize = 0;
                        r.p.quantize2 = 0;
                        r.p.q_swing = None;
                        r.p.q_strength = None;
                        r.p.q_range = 0;
                    }
                }
            }
            A::RemoveSilence => {
                if let Some(&id) = sel.iter().find(|i| self.region_ref(**i).is_some_and(|r| r.audio.is_some() && !r.is_take_folder())) {
                    self.arr.silence = Some(SilenceDialog { region: id, threshold: 4.0, min_time: 0.1, pre_attack: 0.02, post_release: 0.1, zero_cross: true });
                } else {
                    self.status = tx("Seleziona una regione audio", "Select an audio region").into();
                }
            }
            A::ReverseToggle => {
                for id in sel {
                    if let Some(r) = self.region_mut(id) {
                        for c in r.clips_mut() {
                            c.reverse = !c.reverse;
                        }
                    }
                }
            }
            A::RenameRegion => {
                if let Some(r) = sel.first().and_then(|r| self.region_ref(*r)).cloned() {
                    self.rename = Some((RenameTarget::Region(r.id), r.name.clone()));
                }
            }
            A::NameRegionsByTrack => {
                for id in sel {
                    let name = self.track_of_region(id).and_then(|t| self.project.track(t)).map(|t| t.name.clone()).unwrap_or_default();
                    if let Some(r) = self.region_mut(id) {
                        r.name = name;
                    }
                }
            }
            A::NameTracksByRegion => {
                for id in sel {
                    let name = self.region_ref(id).map(|r| r.name.clone()).unwrap_or_default();
                    if let Some(t) = self.track_of_region(id).and_then(|t| self.project.track_mut(t)) {
                        t.name = name;
                    }
                }
            }
            A::TimeStretchToLocators | A::TimeStretchToBar => {
                for id in sel {
                    let Some(r) = self.region_ref(id).cloned() else { continue };
                    let target = if a == A::TimeStretchToLocators {
                        self.project.loop_end.saturating_sub(self.project.loop_start)
                    } else {
                        let bar = self.project.bar_at(r.start).len.max(1);
                        ((r.length + bar / 2) / bar).max(1) * bar
                    };
                    if target == 0 || r.length == 0 {
                        continue;
                    }
                    if a == A::TimeStretchToLocators {
                        let ls = self.project.loop_start;
                        if let Some(g) = self.region_mut(id) {
                            g.start = ls;
                        }
                    }
                    self.project.change_length(&[id], target as f64 / r.length as f64);
                    // Il materiale audio allungato usa l'algoritmo scelto nel menu.
                    let mode = STRETCH_ALGOS[(self.arr.stretch_algo as usize).min(STRETCH_ALGOS.len() - 1)].2;
                    if let Some(g) = self.region_mut(id) {
                        for c in g.clips_mut() {
                            c.flex_mode = mode;
                        }
                    }
                }
            }
            A::ApplyLastFade => {
                // "Applica l'ultima dissolvenza o dissolvi la selezione a riquadro".
                if let Some(m) = self.marquee.clone().filter(|m| m.end > m.start) {
                    self.fade_marquee(&m);
                    return;
                }
                let Some(f) = self.arr.last_fade.clone() else {
                    self.status = tx("Nessuna dissolvenza modificata finora", "No fade edited yet").into();
                    return;
                };
                for id in sel {
                    // Il tipo dipende da cosa segue la regione: una regione adiacente richiede una
                    // dissolvenza incrociata, uno spazio vuoto una dissolvenza in uscita.
                    let adjacent = self.next_adjacent_audio(id).is_some();
                    if let Some(r) = self.region_mut(id) {
                        for c in r.clips_mut() {
                            c.fade_in_ms = f.fade_in_ms;
                            c.fade_out_ms = f.fade_out_ms;
                            c.fade_in_curve = f.in_curve;
                            c.fade_out_curve = f.out_curve;
                            c.fade_out_type = match (adjacent, f.out_type) {
                                (true, engine::FadeType::Out) => engine::FadeType::EqP,
                                (true, t) => t,
                                (false, _) => engine::FadeType::Out,
                            };
                            c.fade_in_speed = f.in_speed;
                            c.fade_out_speed = f.out_speed;
                        }
                    }
                }
            }
            A::ApplyDefaultCrossfade => {
                // Dissolvenza incrociata tra le regioni audio selezionate affiancate, della durata di
                // Impostazioni ▸ Audio ▸ Modifica ▸ Tempo dissolvenza incrociata.
                let (ms, curve) = (self.prefs.xfade_ms.max(0.0), self.prefs.xfade_curve);
                for id in sel {
                    if let Some(r) = self.region_mut(id) {
                        if let Some(c) = r.audio.as_mut() {
                            c.fade_out_ms = ms;
                            c.fade_out_type = engine::FadeType::X;
                            c.fade_out_curve = curve;
                        }
                    }
                }
            }
            A::NudgeTick | A::NudgeDivision | A::NudgeBeat | A::NudgeBar | A::NudgeFrame | A::NudgeHalfFrame | A::NudgeSample | A::Nudge1ms | A::Nudge10ms => {
                if let Some(v) = NudgeValue::ALL.into_iter().find(|v| v.action() == Some(a)) {
                    self.arr.nudge = v;
                    self.status = engine::tf!("Valore di spostamento: {}", "Nudge value: {}", v.label());
                }
            }
            A::MarqueeRuler => self.arr.marquee_ruler = !self.arr.marquee_ruler,
            A::AutoZoom => self.arr.auto_zoom = !self.arr.auto_zoom,
            A::SnapZeroCrossings => self.snap.zero = !self.snap.zero,
            _ => {}
        }
    }
}

/// Imposta valore di spostamento su ▸
pub fn nudge_value_menu(app: &mut SonoraApp, ui: &mut Ui) {
    nudge_value_items(app, &mut crate::menumodel::Mb::ui(ui));
}

/// Finestre di dialogo dei comandi (Ripeti/Incolla più volte, Cambia lunghezza, Rimuovi silenzio).
pub fn windows(app: &mut SonoraApp, ctx: &egui::Context) {
    if let Some(mut d) = app.arr.repeat.clone() {
        let mut close = false;
        let mut go = false;
        egui::Modal::new(egui::Id::new("arr_repeat")).show(ctx, |ui| {
            ui.set_width(320.0);
            ui.label(RichText::new(if d.paste { tx("Incolla più volte", "Paste Multiple") } else { tx("Ripeti regioni", "Repeat Regions") }).strong());
            egui::Grid::new("rep_grid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label(tx("Numero di copie:", "Number of Copies:"));
                ui.add(egui::DragValue::new(&mut d.copies).range(1..=999));
                ui.end_row();
                ui.label(tx("Regolazione:", "Adjustment:"));
                let tpb = app.project.ticks_per_bar();
                let opts: [(u64, String); 6] = [
                    (0, tx("Auto", "Auto").to_string()),
                    (1, tx("Nessuna", "None").to_string()),
                    (tpb, tx("Misura", "Bar").to_string()),
                    (PPQ, tx("Battito", "Beat").to_string()),
                    (PPQ / 4, "1/16".to_string()),
                    (PPQ / 2, "1/8".to_string()),
                ];
                let cur = opts.iter().find(|o| o.0 == d.adjust).map(|o| o.1.clone()).unwrap_or_default();
                egui::ComboBox::from_id_salt("rep_adj").selected_text(cur).show_ui(ui, |ui| {
                    for (v, l) in &opts {
                        crate::theme::sel_value(ui, &mut d.adjust, *v, l);
                    }
                });
                ui.end_row();
                if !d.paste {
                    ui.label(tx("Crea:", "Create:"));
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut d.aliases, false, tx("Copie", "Copies"));
                        ui.radio_value(&mut d.aliases, true, tx("Alias", "Aliases"));
                    });
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    close = true;
                }
                if crate::theme::btn(ui, "OK").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    go = true;
                }
            });
        });
        if go {
            let tpb = app.project.ticks_per_bar();
            let grid = match d.adjust {
                0 => tpb,
                1 => 0,
                g => g,
            };
            if d.paste {
                if let Some(Clipboard::Regions(regs)) = app.clipboard.clone() {
                    let a = regs.iter().map(|r| r.1.start).min().unwrap_or(0);
                    let b = regs.iter().map(|r| r.1.end()).max().unwrap_or(a);
                    let mut span = b - a;
                    if grid > 0 {
                        span = span.div_ceil(grid) * grid;
                    }
                    let start = app.position().max(0.0) as u64;
                    for k in 0..d.copies as u64 {
                        app.seek(start + k * span);
                        app.paste();
                    }
                    app.seek(start);
                }
            } else {
                let sel = app.selected_region_ids();
                app.project.repeat_regions(&sel, d.copies, grid, d.aliases);
            }
            close = true;
        }
        app.arr.repeat = if close { None } else { Some(d) };
    }
    if let Some(mut f) = app.arr.length {
        let mut close = false;
        let mut go = false;
        egui::Modal::new(egui::Id::new("arr_length")).show(ctx, |ui| {
            ui.label(RichText::new(tx("Cambia lunghezza", "Change Length")).strong());
            ui.horizontal(|ui| {
                ui.label(tx("Fattore di lunghezza:", "Length Factor:"));
                egui::ComboBox::from_id_salt("len_factor").selected_text(format!("{f}")).show_ui(ui, |ui| {
                    for v in [0.25, 1.0 / 3.0, 0.5, 2.0 / 3.0, 0.75, 1.5, 2.0, 3.0, 4.0, 8.0, 16.0] {
                        crate::theme::sel_value(ui, &mut f, v, format!("{:.3}", v).trim_end_matches('0').trim_end_matches('.').to_string());
                    }
                });
            });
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
            let sel = app.selected_region_ids();
            app.project.change_length(&sel, f);
            close = true;
        }
        app.arr.length = if close { None } else { Some(f) };
    }
    silence_window(app, ctx);
    normalize_window(app, ctx);
}

/// Picco (lineare) e loudness integrata approssimata (LUFS, media quadratica con soglia) di un clip.
fn clip_levels(app: &SonoraApp, rid: u64) -> Option<(f32, f32)> {
    region_levels(app, app.region_ref(rid)?)
}

/// Picco (lineare) e loudness integrata (LUFS) dell'audio di una regione o del contenuto di una cella.
pub(crate) fn region_levels(app: &SonoraApp, r: &engine::Region) -> Option<(f32, f32)> {
    let c = r.audio.clone()?;
    let l = app.pool.files.get(&c.file)?;
    let (a, b) = (c.offset as usize, ((c.offset + c.frames) as usize).min(l.data.frames()));
    let pk = engine::flex::peak(&l.data, a, b);
    let mut sum = 0.0f64;
    let mut n = 0usize;
    let blk = (l.data.sample_rate as usize / 10).max(1);
    let mut k = a;
    while k < b {
        let e = (k + blk).min(b);
        let mut ms = 0.0f64;
        for ch in &l.data.channels {
            for s in &ch[k..e] {
                ms += (*s as f64) * (*s as f64);
            }
        }
        ms /= ((e - k) * l.data.channels.len().max(1)) as f64;
        // Soglia assoluta di -70 LUFS come nella misura integrata.
        if 10.0 * ms.max(1e-12).log10() - 0.691 > -70.0 {
            sum += ms;
            n += 1;
        }
        k = e;
    }
    let lufs = if n > 0 { (10.0 * (sum / n as f64).log10() - 0.691) as f32 } else { -70.0 };
    Some((pk, lufs))
}

/// Normalizza guadagno regione con le impostazioni indicate (anche "Applica di nuovo").
fn apply_normalize(app: &mut SonoraApp, d: &NormDialog) {
    if !d.cells.is_empty() {
        crate::llops::normalize_cells(app, &d.cells, d.process, d.loudness, d.target);
        return;
    }
    let sel: Vec<u64> = app.selected_region_ids().into_iter().filter(|i| app.region_ref(*i).is_some_and(|r| r.audio.is_some())).collect();
    let levels: Vec<(u64, u64, f32, f32)> = sel.iter().filter_map(|i| Some((*i, app.track_of_region(*i)?, clip_levels(app, *i)?.0, clip_levels(app, *i)?.1))).collect();
    // Gruppi: tutti insieme, per traccia o uno per regione; nel gruppo vale il livello più alto.
    let key = |t: u64, r: u64| -> u64 {
        match d.process {
            0 => 0,
            1 => t,
            _ => r,
        }
    };
    for &(rid, tid, _, _) in &levels {
        let g: Vec<&(u64, u64, f32, f32)> = levels.iter().filter(|x| key(x.1, x.0) == key(tid, rid)).collect();
        let gain = if d.loudness {
            let l = g.iter().map(|x| x.3).fold(f32::MIN, f32::max);
            d.target - l
        } else {
            let pk = g.iter().map(|x| x.2).fold(0.0f32, f32::max).max(1e-6);
            d.target - 20.0 * pk.log10()
        };
        if let Some(r) = app.region_mut(rid) {
            for c in r.clips_mut() {
                c.gain_db = gain;
            }
        }
    }
}

/// Funzioni ▸ Applica di nuovo "Normalizza guadagno regione".
pub fn normalize_again(app: &mut SonoraApp) {
    if let Some(d) = app.arr.normalize_last.clone() {
        apply_normalize(app, &d);
    }
}

fn normalize_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(mut d) = app.arr.normalize.clone() else { return };
    let mut close = false;
    let mut go = false;
    egui::Modal::new(egui::Id::new("arr_normalize")).show(ctx, |ui| {
        ui.set_width(340.0);
        ui.label(RichText::new(tx("Normalizza guadagno", "Normalize Gain")).strong());
        egui::Grid::new("norm_grid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label(tx("Elabora", "Process"));
            let labels = if d.cells.is_empty() {
                [tx("Tutte le regioni insieme", "All regions equally"), tx("Regioni insieme per traccia", "Regions equally per track"), tx("Regioni singolarmente", "Regions individually")]
            } else {
                [tx("Tutte le celle insieme", "All cells equally"), tx("Celle insieme per traccia", "Cells equally per track"), tx("Celle singolarmente", "Cells individually")]
            };
            egui::ComboBox::from_id_salt("norm_proc").selected_text(labels[d.process as usize]).show_ui(ui, |ui| {
                for (k, l) in labels.iter().enumerate() {
                    crate::theme::sel_value(ui, &mut d.process, k as u8, *l);
                }
            });
            ui.end_row();
            ui.label(tx("Metodo", "Method"));
            egui::ComboBox::from_id_salt("norm_method").selected_text(if d.loudness { tx("Loudness", "Loudness") } else { tx("Picco", "Peak") }).show_ui(ui, |ui| {
                if crate::theme::sel_value(ui, &mut d.loudness, false, tx("Picco", "Peak")).changed() {
                    d.target = 0.0;
                }
                if crate::theme::sel_value(ui, &mut d.loudness, true, tx("Loudness", "Loudness")).changed() {
                    d.target = -14.0;
                }
            });
            ui.end_row();
            ui.label(tx("Livello target", "Target Level"));
            if d.loudness {
                ui.add(egui::Slider::new(&mut d.target, -40.0..=0.0).suffix(" LUFS"));
            } else {
                ui.add(egui::Slider::new(&mut d.target, -30.0..=0.0).suffix(" dB"));
            }
            ui.end_row();
        });
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                close = true;
            }
            if crate::theme::btn(ui, tx("Applica", "Apply")).clicked() {
                go = true;
            }
        });
    });
    if go {
        apply_normalize(app, &d);
        app.arr.normalize_last = Some(d.clone());
        close = true;
    }
    app.arr.normalize = if close { None } else { Some(d) };
}

/// Parti non silenziose di un'audio (campioni dall'inizio del clip): soglia in % del picco,
/// silenzio minimo, pre-attacco e post-rilascio in secondi.
pub fn non_silent_parts(data: &engine::AudioData, from: usize, to: usize, d: &SilenceDialog) -> Vec<(usize, usize)> {
    let sr = data.sample_rate.max(1) as f32;
    let to = to.min(data.frames());
    if to <= from {
        return Vec::new();
    }
    let peak = engine::flex::peak(data, from, to).max(1e-9);
    let thr = peak * d.threshold.clamp(0.0, 100.0) / 100.0;
    let win = (sr * 0.005) as usize + 1;
    let mut parts: Vec<(usize, usize)> = Vec::new();
    let mut i = from;
    let mut cur: Option<usize> = None;
    let mut quiet_since: Option<usize> = None;
    while i < to {
        let j = (i + win).min(to);
        let mut m = 0.0f32;
        for ch in &data.channels {
            for s in &ch[i..j] {
                m = m.max(s.abs());
            }
        }
        if m >= thr {
            if cur.is_none() {
                cur = Some(i);
            }
            quiet_since = None;
        } else if let Some(s) = cur {
            let q = *quiet_since.get_or_insert(i);
            if (j - q) as f32 / sr >= d.min_time {
                parts.push((s, q));
                cur = None;
                quiet_since = None;
            }
        }
        i = j;
    }
    if let Some(s) = cur {
        parts.push((s, quiet_since.unwrap_or(to)));
    }
    let pre = (d.pre_attack * sr) as usize;
    let post = (d.post_release * sr) as usize;
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (a, b) in parts {
        let a = a.saturating_sub(pre).max(from);
        let b = (b + post).min(to);
        match out.last_mut() {
            Some(l) if a <= l.1 => l.1 = l.1.max(b),
            _ => out.push((a, b)),
        }
    }
    // Ricerca degli zero crossing: i bordi vanno al passaggio per lo zero più vicino.
    if d.zero_cross {
        let ch = &data.channels[0];
        let zc = |k: usize| -> usize {
            let lim = (sr * 0.005) as usize;
            for off in 0..lim {
                for c in [k.saturating_sub(off), (k + off).min(to.saturating_sub(1))] {
                    if c + 1 < ch.len() && (ch[c] <= 0.0) != (ch[c + 1] <= 0.0) {
                        return c;
                    }
                }
            }
            k
        };
        for p in &mut out {
            p.0 = zc(p.0).max(from);
            p.1 = zc(p.1).min(to).max(p.0 + 1);
        }
    }
    out
}

fn silence_window(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(mut d) = app.arr.silence.clone() else { return };
    let Some(r) = app.region_ref(d.region).cloned() else {
        app.arr.silence = None;
        return;
    };
    let Some(c) = r.audio.clone() else {
        app.arr.silence = None;
        return;
    };
    let data = app.pool.files.get(&c.file).map(|l| l.data.clone());
    let parts = data.as_ref().map(|dt| non_silent_parts(dt, c.offset as usize, (c.offset + c.frames) as usize, &d)).unwrap_or_default();
    let mut close = false;
    let mut go = false;
    egui::Modal::new(egui::Id::new("arr_silence")).show(ctx, |ui| {
        ui.set_width(380.0);
        ui.label(RichText::new(tx("Rimuovi silenzio dalla regione audio", "Remove Silence from Audio Region")).strong());
        egui::Grid::new("sil_grid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label(tx("Soglia", "Threshold"));
            ui.add(egui::Slider::new(&mut d.threshold, 1.0..=50.0).suffix(" %"));
            ui.end_row();
            ui.label(tx("Tempo minimo di silenzio", "Minimum Time to Accept as Silence"));
            ui.add(egui::DragValue::new(&mut d.min_time).range(0.0..=5.0).speed(0.01).suffix(" s"));
            ui.end_row();
            ui.label(tx("Tempo di pre-attacco", "Pre Attack-Time"));
            ui.add(egui::DragValue::new(&mut d.pre_attack).range(0.0..=1.0).speed(0.005).suffix(" s"));
            ui.end_row();
            ui.label(tx("Tempo di post-rilascio", "Post Release-Time"));
            ui.add(egui::DragValue::new(&mut d.post_release).range(0.0..=2.0).speed(0.01).suffix(" s"));
            ui.end_row();
            ui.label("");
            crate::theme::check_box(ui, &mut d.zero_cross, tx("Cerca gli zero crossing", "Search Zero Crossings"));
            ui.end_row();
        });
        // Anteprima: le parti che restano.
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 40.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, 3.0, theme::PANEL_DARK);
        let span = c.frames.max(1) as f32;
        for (a, b) in &parts {
            let x0 = rect.left() + (*a as f32 - c.offset as f32) / span * rect.width();
            let x1 = rect.left() + (*b as f32 - c.offset as f32) / span * rect.width();
            ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(x0, rect.top() + 4.0), egui::pos2(x1.max(x0 + 1.0), rect.bottom() - 4.0)), 2.0, theme::ACCENT);
        }
        ui.label(RichText::new(engine::tf!("{} regioni", "{} regions", parts.len())).color(theme::TEXT_DIM));
        if data.is_none() {
            ui.label(RichText::new(tx("Audio non ancora caricato", "Audio not loaded yet")).color(theme::METER_RED));
        }
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                close = true;
            }
            if ui.add_enabled(!parts.is_empty(), crate::theme::btnw(ui, "OK")).clicked() {
                go = true;
            }
        });
    });
    if go {
        let Some(fsr) = app.project.audio_file(c.file).map(|f| f.sample_rate as f64) else { return };
        let Some(t) = app.track_of_region(r.id) else { return };
        let mut made = Vec::new();
        for (k, (a, b)) in parts.iter().enumerate() {
            let skip = (*a as u64).saturating_sub(c.offset);
            let start_secs = app.project.tick_to_seconds(r.start as f64) + skip as f64 / fsr * c.stretch;
            let start = app.project.seconds_to_tick(start_secs).max(0.0).round() as u64;
            let frames = (*b - *a) as u64;
            let clip = engine::AudioClip { offset: *a as u64, frames, fade_in_ms: 0.0, fade_out_ms: 0.0, ..c.clone() };
            let len = app.project.clip_len_ticks(start, &clip).unwrap_or(PPQ).max(1);
            let id = app.project.alloc_id();
            let mut nr = Region::new(id, format!("{}.{}", r.name, k + 1), start, len, Vec::new());
            nr.audio = Some(clip);
            nr.p = r.p.clone();
            made.push((t, nr));
        }
        app.project.tracks.iter_mut().for_each(|tr| tr.regions.retain(|x| x.id != r.id));
        let ids: Vec<(u64, u64)> = made.iter().map(|(t, nr)| (*t, nr.id)).collect();
        for (t, nr) in made {
            if let Some(tr) = app.project.track_mut(t) {
                tr.regions.push(nr);
            }
        }
        app.select_ids(ids);
        close = true;
    }
    app.arr.silence = if close { None } else { Some(d) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_parts() {
        let sr = 1000;
        let mut ch = vec![0.0f32; 3000];
        for s in &mut ch[500..900] {
            *s = 0.8;
        }
        for s in &mut ch[2000..2200] {
            *s = 0.5;
        }
        let data = engine::AudioData { sample_rate: sr, channels: vec![ch] };
        let d = SilenceDialog { region: 0, threshold: 4.0, min_time: 0.1, pre_attack: 0.02, post_release: 0.05, zero_cross: false };
        let p = non_silent_parts(&data, 0, 3000, &d);
        assert_eq!(p.len(), 2, "{p:?}");
        assert!(p[0].0 >= 470 && p[0].0 <= 485 && p[0].1 >= 945 && p[0].1 <= 965, "{p:?}");
    }
}

/// Menu contestuale di un'area di dissolvenza (Ctrl+clic in Logic).
pub fn fade_menu(app: &mut SonoraApp, ui: &mut Ui, rid: u64, is_in: bool) {
    let Some(c) = app.region_ref(rid).and_then(|r| r.audio.clone()) else { return };
    let mut set = |app: &mut SonoraApp, f: &dyn Fn(&mut engine::AudioClip)| {
        if let Some(r) = app.region_mut(rid) {
            for c in r.clips_mut() {
                f(c);
            }
        }
    };
    if crate::theme::btn(ui, tx("Rimuovi dissolvenza", "Remove Fade")).clicked() {
        set(app, &|c| {
            if is_in {
                c.fade_in_ms = 0.0;
            } else {
                c.fade_out_ms = 0.0;
                c.fade_out_type = engine::FadeType::Out;
            }
        });
        ui.close();
    }
    ui.separator();
    if is_in {
        if crate::theme::sel_label(ui, !c.fade_in_speed, tx("Dissolvenza in entrata", "Fade In")).clicked() {
            set(app, &|c| c.fade_in_speed = false);
            ui.close();
        }
        if crate::theme::sel_label(ui, c.fade_in_speed, tx("Velocizza", "Speed Up")).clicked() {
            set(app, &|c| c.fade_in_speed = true);
            ui.close();
        }
    } else {
        if crate::theme::sel_label(ui, !c.fade_out_speed, tx("Dissolvenza in uscita", "Fade Out")).clicked() {
            set(app, &|c| c.fade_out_speed = false);
            ui.close();
        }
        if crate::theme::sel_label(ui, c.fade_out_speed, tx("Rallenta", "Slow Down")).clicked() {
            set(app, &|c| c.fade_out_speed = true);
            ui.close();
        }
        ui.separator();
        let adjacent = app.next_adjacent_audio(rid).is_some();
        for t in [engine::FadeType::Out, engine::FadeType::X, engine::FadeType::EqP, engine::FadeType::XS] {
            // I tipi incrociati valgono solo con una regione successiva.
            let ok = t == engine::FadeType::Out || adjacent;
            if ui.add_enabled(ok, crate::theme::selb(ui, c.fade_out_type == t, t.long_label())).clicked() {
                set(app, &|c| c.fade_out_type = t);
                ui.close();
            }
        }
    }
}
