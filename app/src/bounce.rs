//! Finestre Bounce in Place ed Export (User Guide 175–187) con le opzioni di Logic.
//! Le operazioni sono in `bounceops.rs`, l'elaborazione basata sulla selezione in `sbp.rs`.

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, RichText};
use engine::lang::tx;
use engine::render::FileFormat;

/// Tipo di finestra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BounceKind {
    TrackInPlace,
    RegionsInPlace,
    AllInPlace,
    ExportTracks,
    ExportAllTracks,
    ExportRegions,
    /// Bounce dell'uscita principale (File > Esegui il bounce > Progetto o sezione).
    Project,
}

impl BounceKind {
    pub fn is_export(self) -> bool {
        matches!(self, BounceKind::ExportTracks | BounceKind::ExportAllTracks | BounceKind::ExportRegions | BounceKind::Project)
    }
    fn title(self) -> &'static str {
        match self {
            BounceKind::TrackInPlace => tx("Bounce traccia in posizione", "Bounce Track In Place"),
            BounceKind::RegionsInPlace => tx("Bounce regioni in posizione", "Bounce Regions In Place"),
            BounceKind::AllInPlace => tx("Bounce e sostituisci tutte le tracce", "Bounce Replace All Tracks"),
            BounceKind::ExportTracks => tx("Esporta tracce come file audio", "Export Tracks as Audio Files"),
            BounceKind::ExportAllTracks => tx("Esporta tutte le tracce come file audio", "Export All Tracks as Audio Files"),
            BounceKind::ExportRegions => tx("Esporta regioni come file audio", "Export Regions as Audio Files"),
            BounceKind::Project => tx("Bounce dell'uscita stereo", "Bounce Stereo Output"),
        }
    }
}

/// Elementi del nome dei file esportati (campo Pattern).
#[derive(Clone, Debug, PartialEq)]
pub enum NamePart {
    Project,
    Track,
    Number,
    Region,
    Date,
    Custom,
}

impl NamePart {
    pub const ALL: [NamePart; 6] = [NamePart::Project, NamePart::Track, NamePart::Number, NamePart::Region, NamePart::Date, NamePart::Custom];
    pub fn label(&self) -> &'static str {
        match self {
            NamePart::Project => tx("Progetto", "Project Name"),
            NamePart::Track => tx("Traccia", "Track Name"),
            NamePart::Number => tx("Numero traccia", "Track Number"),
            NamePart::Region => tx("Regione", "Region Name"),
            NamePart::Date => tx("Data", "Date"),
            NamePart::Custom => tx("Personalizzato", "Custom"),
        }
    }
}

/// Opzioni della finestra (ricordate tra un uso e l'altro, come in Logic).
#[derive(Clone, Debug)]
pub struct BounceDialog {
    pub kind: BounceKind,
    pub name: String,
    /// In place: true = nuova traccia; false = sostituisci (traccia) o traccia selezionata (regioni).
    pub new_track: bool,
    /// Regioni: 0 = un file, 1 = un file per traccia, 2 = un file per regione.
    pub dest_file: u8,
    /// Sorgente dopo il bounce su una nuova traccia: 0 = lascia, 1 = mute, 2 = elimina.
    pub source: u8,
    pub multi_out: bool,
    pub bypass: bool,
    pub tail_file: bool,
    pub tail_region: bool,
    pub vol_pan: bool,
    /// 0 = Off, 1 = solo protezione dai sovraccarichi, 2 = On.
    pub normalize: u8,
    pub format: FileFormat,
    pub bits: u16,
    /// Export: 0 = taglia il silenzio finale, 1 = solo il ciclo, 2 = fino alla fine del progetto.
    pub range: u8,
    pub add_to_browser: bool,
    pub pattern: Vec<NamePart>,
    pub custom: String,
    /// Dither: 0 = None, 1 = POW-r #1, 2 = POW-r #2, 3 = POW-r #3.
    pub dither: u8,
    /// Modalità bounce: false = offline (veloce), true = tempo reale.
    pub realtime: bool,
    /// Formati secondari da esportare contemporaneamente.
    pub extra_formats: Vec<(FileFormat, u16)>,
}

impl BounceDialog {
    pub fn new(kind: BounceKind, name: String) -> Self {
        BounceDialog {
            kind,
            name,
            new_track: true,
            dest_file: 0,
            source: 1,
            multi_out: true,
            bypass: false,
            tail_file: true,
            tail_region: false,
            vol_pan: !kind.is_export(),
            normalize: 1,
            format: FileFormat::Wav,
            bits: 24,
            range: 0,
            add_to_browser: false,
            pattern: match kind {
                BounceKind::ExportRegions => vec![NamePart::Region],
                BounceKind::Project => vec![NamePart::Project],
                _ => vec![NamePart::Project, NamePart::Track],
            },
            custom: String::new(),
            dither: 0,
            realtime: false,
            extra_formats: Vec::new(),
        }
    }

    /// Ripristina le impostazioni predefinite (pulsante Restore Defaults).
    fn defaults(&mut self) {
        let name = std::mem::take(&mut self.name);
        *self = BounceDialog::new(self.kind, name);
    }
}

pub fn safe(s: &str) -> String {
    s.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect::<String>().trim().to_string()
}

impl SonoraApp {
    pub fn open_bounce_dialog(&mut self, kind: BounceKind) {
        if kind == BounceKind::Project {
            self.open_project_bounce();
            return;
        }
        let sel = self.selected_region_ids();
        if matches!(kind, BounceKind::RegionsInPlace | BounceKind::ExportRegions) && sel.is_empty() {
            self.status = tx("Seleziona le regioni", "Select the regions").into();
            return;
        }
        if matches!(kind, BounceKind::TrackInPlace | BounceKind::ExportTracks) && self.selected_tracks().is_empty() {
            self.status = tx("Seleziona una traccia", "Select a track").into();
            return;
        }
        let base = match kind {
            BounceKind::RegionsInPlace | BounceKind::ExportRegions => sel.first().and_then(|r| self.region_ref(*r)).map(|r| r.name.clone()),
            _ => self.selected_track.and_then(|t| self.project.track(t)).map(|t| t.name.clone()),
        }
        .unwrap_or_else(|| self.project.name.clone());
        let name = if kind.is_export() { base } else { format!("{base}_bip") };
        // Le opzioni usate l'ultima volta per lo stesso tipo di finestra restano.
        let mut d = match self.bounce_last.iter().find(|d| d.kind == kind) {
            Some(prev) => prev.clone(),
            None => BounceDialog::new(kind, String::new()),
        };
        d.name = name;
        if kind == BounceKind::Project {
            d.name = self.project.name.clone();
            // Come in Logic: con il ciclo attivo si esporta l'intervallo del ciclo.
            if self.bounce_last.iter().all(|x| x.kind != kind) {
                d.range = if self.project.loop_enabled { 1 } else { 0 };
                d.tail_file = true;
            }
        }
        self.bounce_dialog = Some(d);
    }
}

fn radio_row(ui: &mut egui::Ui, value: &mut u8, items: &[&str]) {
    ui.horizontal(|ui| {
        for (k, l) in items.iter().enumerate() {
            ui.radio_value(value, k as u8, *l);
        }
    });
}

/// Disegna la finestra Bounce/Export aperta.
pub fn dialog(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(mut d) = app.bounce_dialog.take() else { return };
    let sel_audio = app.selected_track.and_then(|t| app.project.track(t)).is_some_and(|t| t.is_audio());
    let mut keep = true;
    let mut go = false;
    egui::Window::new(d.kind.title()).collapsible(false).resizable(false).default_width(440.0).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        egui::Grid::new("bounce_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            if !d.kind.is_export() || d.kind == BounceKind::ExportRegions {
                if d.kind != BounceKind::AllInPlace {
                    ui.label(tx("Nome", "Name"));
                    ui.text_edit_singleline(&mut d.name);
                    ui.end_row();
                }
            }
            match d.kind {
                BounceKind::TrackInPlace => {
                    ui.label(tx("Destinazione", "Destination"));
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut d.new_track, true, tx("Nuova traccia", "New Track"));
                        ui.radio_value(&mut d.new_track, false, tx("Sostituisci traccia", "Replace Track"));
                    });
                    ui.end_row();
                }
                BounceKind::RegionsInPlace => {
                    ui.label(tx("Destinazione", "Destination"));
                    ui.horizontal(|ui| {
                        // Una regione audio può stare solo su una traccia audio: con una traccia di
                        // strumento selezionata il bounce va su una nuova traccia audio.
                        if !sel_audio {
                            d.new_track = true;
                        }
                        ui.radio_value(&mut d.new_track, true, tx("Nuova traccia", "New Track"));
                        ui.add_enabled_ui(sel_audio, |ui| ui.radio_value(&mut d.new_track, false, tx("Traccia selezionata", "Selected Track")))
                            .response
                            .on_disabled_hover_text(tx("Seleziona una traccia audio per mettervi il bounce", "Select an audio track to place the bounce on it"));
                    });
                    ui.end_row();
                    ui.label(tx("File di destinazione", "Destination File"));
                    egui::ComboBox::from_id_salt("bip_destfile")
                        .selected_text(match d.dest_file {
                            0 => tx("Un file", "One File"),
                            1 => tx("Un file per traccia", "One File per Track"),
                            _ => tx("Un file per regione", "One File per Region"),
                        })
                        .show_ui(ui, |ui| {
                            crate::theme::sel_value(ui, &mut d.dest_file, 0, tx("Un file", "One File"));
                            crate::theme::sel_value(ui, &mut d.dest_file, 1, tx("Un file per traccia", "One File per Track"));
                            crate::theme::sel_value(ui, &mut d.dest_file, 2, tx("Un file per regione", "One File per Region"));
                        });
                    ui.end_row();
                    ui.label(tx("Sorgente", "Source"));
                    ui.add_enabled_ui(d.new_track, |ui| radio_row(ui, &mut d.source, &[tx("Lascia", "Leave"), tx("Muto", "Mute"), tx("Elimina", "Delete")]));
                    ui.end_row();
                }
                k if k.is_export() => {
                    ui.label(tx("Formato", "Save Format"));
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut d.format, FileFormat::Wav, "WAV");
                        ui.radio_value(&mut d.format, FileFormat::Aiff, "AIFF");
                    });
                    ui.end_row();
                    ui.label(tx("Risoluzione", "Bit Depth"));
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut d.bits, 16, "16 bit");
                        ui.radio_value(&mut d.bits, 24, "24 bit");
                        if d.format == FileFormat::Wav {
                            ui.radio_value(&mut d.bits, 32, tx("32 bit float", "32-bit Float"));
                        } else if d.bits == 32 {
                            d.bits = 24;
                        }
                    });
                    ui.end_row();
                    if k != BounceKind::ExportRegions {
                        ui.label(tx("Intervallo", "Range"));
                        egui::ComboBox::from_id_salt("exp_range")
                            .selected_text(match d.range {
                                0 => tx("Taglia il silenzio alla fine", "Trim Silence at File End"),
                                1 => tx("Solo l'intervallo del ciclo", "Export Cycle Range Only"),
                                _ => tx("Estendi fino alla fine del progetto", "Extend File Length to Project End"),
                            })
                            .show_ui(ui, |ui| {
                                crate::theme::sel_value(ui, &mut d.range, 0, tx("Taglia il silenzio alla fine", "Trim Silence at File End"));
                                crate::theme::sel_value(ui, &mut d.range, 1, tx("Solo l'intervallo del ciclo", "Export Cycle Range Only"));
                                crate::theme::sel_value(ui, &mut d.range, 2, tx("Estendi fino alla fine del progetto", "Extend File Length to Project End"));
                            });
                        ui.end_row();
                    }
                }
                _ => {}
            }
        });
        ui.separator();
        if d.kind == BounceKind::Project {
            // Il mix completo comprende già tutte le uscite.
        } else if d.kind.is_export() {
            ui.horizontal(|ui| {
                ui.label(tx("Strumenti multi-uscita:", "Multi-Output Software Instruments:"));
                ui.radio_value(&mut d.multi_out, true, tx("Un file per traccia", "One File per Track"));
                ui.radio_value(&mut d.multi_out, false, tx("Solo il canale principale", "Main Output Only"));
            });
        } else if d.kind != BounceKind::AllInPlace {
            crate::theme::check_box(ui, &mut d.multi_out, tx("Includi le uscite multiple dello strumento", "Include Instrument Multi-Outputs"));
        }
        if d.kind != BounceKind::Project {
            crate::theme::check_box(ui, &mut d.bypass, tx("Bypassa i plug-in di effetto", "Bypass Effect Plug-ins"));
        }
        if d.kind.is_export() {
            crate::theme::check_box(ui, &mut d.tail_file, tx("Includi la coda dell'audio", "Include Audio Tail"));
        } else if d.kind == BounceKind::RegionsInPlace {
            crate::theme::check_box(ui, &mut d.tail_file, tx("Aggiungi la coda degli effetti al file", "Add Effects Tail to File"));
            ui.add_enabled(d.tail_file, egui::Checkbox::new(&mut d.tail_region, tx("Aggiungi la coda degli effetti alla regione", "Add Effects Tail to Region")));
        }
        if d.kind != BounceKind::Project {
            crate::theme::check_box(ui, &mut d.vol_pan, tx("Includi l'automazione di volume e pan", "Include Volume/Pan Automation"));
        }
        ui.horizontal(|ui| {
            ui.label(tx("Normalizza", "Normalize"));
            egui::ComboBox::from_id_salt("bip_norm")
                .selected_text(match d.normalize {
                    0 => "Off",
                    1 => tx("Solo protezione dai sovraccarichi", "Overload Protection Only"),
                    _ => "On",
                })
                .show_ui(ui, |ui| {
                    crate::theme::sel_value(ui, &mut d.normalize, 0, "Off");
                    crate::theme::sel_value(ui, &mut d.normalize, 1, tx("Solo protezione dai sovraccarichi", "Overload Protection Only"));
                    crate::theme::sel_value(ui, &mut d.normalize, 2, "On");
                });
        });
        if d.kind.is_export() {
            crate::theme::check_box(ui, &mut d.add_to_browser, tx("Aggiungi i file al Browser del progetto", "Add resulting files to Project Audio Browser"));
            ui.separator();
            name_pattern(ui, &mut d);
        }
        // Dither.
        ui.horizontal(|ui| {
            ui.label("Dither");
            let dither_labels = crate::bounceproj::dither_labels();
            egui::ComboBox::from_id_salt("bip_dither")
                .selected_text(dither_labels[d.dither as usize % 4])
                .show_ui(ui, |ui| {
                    for (k, l) in dither_labels.iter().enumerate() {
                        crate::theme::sel_value(ui, &mut d.dither, k as u8, *l);
                    }
                });
        });
        // Modalità bounce.
        ui.horizontal(|ui| {
            ui.label(tx("Modalità", "Mode"));
            ui.radio_value(&mut d.realtime, false, tx("Offline (veloce)", "Offline (Fast)"));
            ui.radio_value(&mut d.realtime, true, tx("Tempo reale", "Realtime"))
                .on_hover_text(tx("Sonora calcola il bounce allo stesso modo in entrambe le modalità: il risultato è identico", "Sonora renders the bounce the same way in both modes: the result is identical"));
        });
        // Formati aggiuntivi.
        if d.kind.is_export() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tx("Formati aggiuntivi", "Additional Formats")).size(11.0).color(theme::TEXT_DIM));
                if ui.small_button("+WAV").clicked() && !d.extra_formats.iter().any(|(f, _)| *f == FileFormat::Wav) {
                    d.extra_formats.push((FileFormat::Wav, 24));
                }
                if ui.small_button("+AIFF").clicked() && !d.extra_formats.iter().any(|(f, _)| *f == FileFormat::Aiff) {
                    d.extra_formats.push((FileFormat::Aiff, 24));
                }
            });
            let mut rm = None;
            for (k, (fmt, bits)) in d.extra_formats.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("{:?}", fmt));
                    ui.radio_value(bits, 16, "16");
                    ui.radio_value(bits, 24, "24");
                    if *fmt == FileFormat::Wav {
                        ui.radio_value(bits, 32, "32f");
                    }
                    if ui.small_button("×").clicked() {
                        rm = Some(k);
                    }
                });
            }
            if let Some(k) = rm {
                d.extra_formats.remove(k);
            }
        }
        ui.separator();
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, tx("Ripristina predefiniti", "Restore Defaults")).clicked() {
                d.defaults();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let ok = if d.kind.is_export() { tx("Esporta…", "Export…") } else { "OK" };
                if crate::theme::btn(ui, RichText::new(ok).strong()).clicked() {
                    go = true;
                }
                if crate::theme::btn(ui, tx("Annulla", "Cancel")).clicked() {
                    keep = false;
                }
            });
        });
    });
    if go {
        app.bounce_last.retain(|x| x.kind != d.kind);
        app.bounce_last.push(d.clone());
        app.run_bounce(d);
        return;
    }
    if keep {
        app.bounce_dialog = Some(d);
    }
}

/// Campo Pattern: elementi del nome dei file, nell'ordine scelto.
fn name_pattern(ui: &mut egui::Ui, d: &mut BounceDialog) {
    ui.label(RichText::new(tx("Nome dei file", "File Name Pattern")).strong());
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(tx("Aggiungi:", "Add:")).color(theme::TEXT_DIM));
        for p in NamePart::ALL {
            if ui.small_button(p.label()).clicked() && !d.pattern.contains(&p) {
                d.pattern.push(p);
            }
        }
    });
    let mut remove = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(tx("Pattern:", "Pattern:")).color(theme::TEXT_DIM));
        for (k, p) in d.pattern.iter().enumerate() {
            if crate::theme::btn(ui, format!("{} ×", p.label())).on_hover_text(tx("Clic per togliere", "Click to remove")).clicked() {
                remove = Some(k);
            }
        }
    });
    if let Some(k) = remove {
        d.pattern.remove(k);
    }
    if d.pattern.contains(&NamePart::Custom) {
        ui.horizontal(|ui| {
            ui.label(tx("Testo personalizzato", "Custom"));
            ui.text_edit_singleline(&mut d.custom);
        });
    }
}
