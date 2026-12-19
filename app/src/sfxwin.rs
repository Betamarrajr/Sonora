//! Finestre degli Effetti di Sonora: una finestra per slot, costruita dalla tabella
//! parametri del tipo (audiofx::params) con letture live (audiofx::fx_read e affini).

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, pos2, vec2};
use engine::audiofx::{self, AudioFx, R_BPM, R_CENTS, R_CORR, R_GR, R_KEYNOTE, R_LUFS_I, R_LUFS_M, R_LUFS_S, R_PEAK_L, R_PEAK_R, R_RMS_L, R_RMS_R, R_TUNE_LVL, SPEC_BANDS, TI_MASTER};
use engine::chaneq;
use engine::effects::delay_designer::{DdTap, DelayDesigner, DD_LETTERS, DD_MAX_MS, DD_TAPS, grid_label};
use engine::effects::tape::{NOTE_LABELS, note_label};
use engine::lang::tx;

/// Contenuto della finestra di un effetto (vista Editor).
pub fn editor_body(ui: &mut egui::Ui, dst: &mut AudioFx, tid: u64, si: usize, ti: usize) {
    let kind = dst.kind();
    // Compressor: pannello disegnato (plugui::comp).
    if kind == audiofx::K_COMPRESSOR {
        crate::plugui::comp::body(ui, dst, ti, si, egui::Id::unique(("comp_ui", tid, si)));
        return;
    }
    // Channel EQ: Editor disegnato (plugui::chaneq).
    if kind == audiofx::K_CHANNEL_EQ {
        crate::plugui::chaneq::body(ui, dst, ti, si, egui::Id::unique(("ceq_ui", tid, si)));
        return;
    }
    // Tape Delay: Editor disegnato (plugui::tapedelay).
    if kind == audiofx::K_TAPE_DELAY {
        let bpm = f32::from_bits(crate::plugui::tapedelay::BPM.load(std::sync::atomic::Ordering::Relaxed));
        crate::plugui::tapedelay::body(ui, dst, egui::Id::unique(("td_ui", tid, si)), bpm);
        return;
    }
    // ChromaVerb: Editor disegnato (plugui::chromaverb).
    if kind == audiofx::K_CHROMAVERB {
        crate::plugui::chromaverb::body(ui, dst, egui::Id::unique(("cv_ui", tid, si)));
        let _ = ti;
        return;
    }
    let mut fx = dst.clone();
            ui.horizontal(|ui| {
                let mut en = fx.enabled();
                if crate::theme::check_box(ui, &mut en, tx("Attivo", "On")).changed() {
                    fx.set_enabled(en);
                }
                if crate::theme::btn(ui, tx("Reimposta", "Reset")).clicked() {
                    fx = AudioFx::default_of(kind);
                }
                if AudioFx::params(kind).is_empty() {
                    ui.label(RichText::new(tx("Nessun parametro", "No parameters")).size(10.5).color(theme::TEXT_DIM));
                }
            });
            ui.separator();
            let handled = match &mut fx {
                AudioFx::ChannelEq { eq, .. } | AudioFx::LinearPhaseEq { eq, .. } => {
                    eq_body(ui, eq);
                    true
                }
                AudioFx::VintageEq { .. } => {
                    vintage_body(ui, &mut fx);
                    true
                }
                AudioFx::TapeDelay { .. } => {
                    tape_body(ui, &mut fx);
                    true
                }
                AudioFx::DelayDesigner { .. } => {
                    dd_body(ui, &mut fx);
                    true
                }
                AudioFx::SpaceDesigner { .. } => {
                    space_body(ui, &mut fx);
                    true
                }
                AudioFx::Flanger { .. } => {
                    flanger_body(ui, &mut fx);
                    true
                }
                AudioFx::Microphaser { .. } => {
                    micro_body(ui, &mut fx);
                    true
                }
                AudioFx::Phaser { .. } => {
                    phaser_body(ui, &mut fx);
                    true
                }
                AudioFx::Ringshifter { .. } => {
                    ring_body(ui, &mut fx);
                    true
                }
                AudioFx::Tremolo { .. } => {
                    tremolo_body(ui, &mut fx);
                    true
                }
                AudioFx::MatchEq {
                    freqs, gains, learn, smoothing, trim_db, match_on, apply, phase,
                    ease_in_on, ease_in_lo, ease_in_hi, ease_out_on, ease_out_lo, ease_out_hi,
                    limit_boost_on, limit_boost_db, limit_cut_on, limit_cut_db,
                    learn_src, learn_ref, ..
                } => {
                    match_body(
                        ui, ti, si, freqs, gains, learn, smoothing, trim_db, match_on, apply, phase,
                        ease_in_on, ease_in_lo, ease_in_hi, ease_out_on, ease_out_lo, ease_out_hi,
                        limit_boost_on, limit_boost_db, limit_cut_on, limit_cut_db,
                        learn_src, learn_ref,
                    );
                    true
                }
                AudioFx::LevelMeter { mode, target_db, .. } => {
                    level_meter_body(ui, ti, si, mode, target_db);
                    true
                }
                AudioFx::LoudnessMeter { target_lufs, running, vertical, .. } => {
                    loudness_body(ui, ti, si, target_lufs, running, vertical);
                    true
                }
                AudioFx::MultiMeter { view, top_db, range_db, detect, mode, .. } => {
                    spectrum_body(ui, ti, si, view, top_db, range_db, detect, mode);
                    true
                }
                AudioFx::CorrelationMeter { reaction, vertical, .. } => {
                    correlation_body(ui, ti, si, reaction, vertical);
                    true
                }
                AudioFx::BpmCounter { mult, .. } => {
                    bpm_body(ui, ti, si, mult);
                    true
                }
                AudioFx::Tuner { reference_hz, mute, .. } => {
                    tuner_body(ui, ti, si, reference_hz, mute);
                    true
                }
                AudioFx::DownMixer { format, level_l, level_r, level_mono, .. } => {
                    downmix_body(ui, format, level_l, level_r, level_mono);
                    true
                }
                AudioFx::AmpDesigner { .. } => {
                    grid_body(ui, kind, &mut fx, &[(17, 18)]);
                    true
                }
                AudioFx::LegacyGuitarAmp { .. } => {
                    grid_body(ui, kind, &mut fx, &[(12, 14)]);
                    true
                }
                AudioFx::Pedalboard { .. } => {
                    pedalboard_body(ui, &mut fx);
                    true
                }
                AudioFx::RemixFx { .. } => {
                    remix_body(ui, &mut fx);
                    generic_body(ui, kind, &mut fx);
                    true
                }
                AudioFx::StepFx { .. } => {
                    stepfx_body(ui, &mut fx);
                    generic_body(ui, kind, &mut fx);
                    true
                }
                AudioFx::BeatBreaker { .. } => {
                    beatbreaker_body(ui, &mut fx);
                    true
                }
                AudioFx::MasteringAssistant { .. } => {
                    mastering_body(ui, &mut fx, ti, si);
                    true
                }
                _ => false,
            };
            if !handled {
                // EQ a banda singola: il tipo di filtro non è un parametro automatizzabile.
                if let AudioFx::SingleBandEq { kind: bk, .. } = &mut fx {
                    ui.horizontal(|ui| {
                        ui.label(tx("Tipo", "Type"));
                        egui::ComboBox::from_id_salt("sbekind").width(140.0).selected_text(single_kind_label(*bk)).show_ui(ui, |ui| {
                            for k in 0..5u8 {
                                crate::theme::sel_value(ui, bk, k, single_kind_label(k));
                            }
                        });
                    });
                    ui.separator();
                }
                generic_body(ui, kind, &mut fx);
            }
            // Riduzione di guadagno nelle finestre di dinamica (l'Enveloper non riduce).
            if (audiofx::K_COMPRESSOR..=audiofx::K_DEESSER).contains(&kind) && kind != audiofx::K_ENVELOPER {
                ui.separator();
                gr_meter(ui, ti, si);
            }
    *dst = fx;
}

/// Vista Controlli: elenco generico dei parametri del tipo, come la vista
/// Controlli dei plug-in di Logic.
pub fn controls_body(ui: &mut egui::Ui, kind: u8, fx: &mut AudioFx) {
    ui.horizontal(|ui| {
        let mut en = fx.enabled();
        if crate::theme::check_box(ui, &mut en, tx("Attivo", "On")).changed() {
            fx.set_enabled(en);
        }
        if AudioFx::params(kind).is_empty() {
            ui.label(RichText::new(tx("Nessun parametro", "No parameters")).size(10.5).color(theme::TEXT_DIM));
        }
    });
    ui.separator();
    generic_body(ui, kind, fx);
}

/// Indice runtime di traccia per le letture (63 = Stereo Out).
pub fn read_ti(app: &SonoraApp, tid: u64) -> usize {
    if tid == crate::ctlsurf::MASTER {
        return TI_MASTER;
    }
    app.project.tracks.iter().position(|t| t.id == tid).unwrap_or(0)
}

/// Etichette dei tipi di filtro dell'EQ a banda singola.
fn single_kind_label(k: u8) -> &'static str {
    match k {
        0 => tx("Taglio bassi", "Low Cut"),
        1 => tx("Shelf bassi", "Low Shelf"),
        2 => tx("Campana", "Bell"),
        3 => tx("Shelf alti", "High Shelf"),
        _ => tx("Taglio alti", "High Cut"),
    }
}

/// Etichette dei valori discreti (tipo circuito, modalità e simili).
fn discrete_labels(kind: u8, i: usize) -> Option<Vec<&'static str>> {
    match (kind, i) {
        (audiofx::K_COMPRESSOR, 0) => Some(vec!["Platinum Digital", "Vintage FET", "Vintage Opto", "Vintage VCA", "Studio VCA", "Studio FET", "Classic VCA"]),
        (audiofx::K_COMPRESSOR, 8) => Some(vec!["Off", "0 dB", "-12 dB"]),
        (audiofx::K_COMPRESSOR, 12) => Some(vec!["LP", "BP", "HP", "Par EQ", "Hi Shelf"]),
        (audiofx::K_COMPRESSOR, 18) => Some(vec!["Off", "Soft", "Hard", "Clip"]),
        (audiofx::K_COMPRESSOR, 15) => Some(vec!["Off", "Listen", "On"]),
        (audiofx::K_COMPRESSOR, 20) => Some(vec!["Peak", "RMS"]),
        (audiofx::K_COMPRESSOR, 21) => Some(vec!["Max", "Sum"]),
        (audiofx::K_COMPRESSOR, 22) => Some(vec!["Meter", "Graph"]),
        (audiofx::K_COMPRESSOR, 23) => Some(vec!["Side Chain", "Output"]),
        (audiofx::K_LIMITER, 6) => Some(vec!["Legacy", "Precision"]),
        (audiofx::K_NOISE_GATE, 7) => Some(vec!["Gate", "Ducker"]),
        (audiofx::K_NOISE_GATE, 8) => Some(vec![tx("Passa-banda", "Bandpass"), tx("Band reject", "Band Reject")]),
        (audiofx::K_DEESSER, 3) => Some(vec![tx("Relativa", "Relative"), tx("Assoluta", "Absolute")]),
        (audiofx::K_DEESSER, 4) => Some(vec![tx("Divisa", "Split"), tx("Intera", "Wide")]),
        (audiofx::K_DEESSER, 5) => Some(vec![tx("Passa-basso", "Lowpass"), tx("Campana", "Peak")]),
        (audiofx::K_EXPANDER, 7) => Some(vec![tx("Spento", "Off"), tx("Morbido", "Soft"), tx("Duro", "Hard")]),
        (audiofx::K_EXPANDER, 8) => Some(vec![tx("Picco", "Peak"), "RMS"]),
        (audiofx::K_DOWN_MIXER, 1) => Some(vec![tx("Stereo", "Stereo"), tx("Mono", "Mono")]),
        (audiofx::K_TEST_OSC, 0) => Some(vec![tx("Tono di prova", "Test Tone"), tx("Spazzata", "Sine Sweep")]),
        (audiofx::K_TEST_OSC, 1) => Some(vec![
            tx("Sinusoide", "Sine"),
            tx("Rumore bianco", "White noise"),
            tx("Rumore rosa", "Pink noise"),
            tx("Onda quadra", "Square"),
            tx("Impulso ago", "Needle Pulse"),
        ]),
        (audiofx::K_TEST_OSC, 8) => Some(vec![tx("Lineare", "Linear"), tx("Logaritmica", "Log")]),
        (audiofx::K_TEST_OSC, 11) => Some(vec![tx("Singola", "Single"), tx("Continua", "Continuous")]),
        (audiofx::K_TAPE_DELAY, 1) => Some(NOTE_LABELS.to_vec()),
        (audiofx::K_TAPE_DELAY, 7) => Some(vec![tx("Clean", "Clean"), tx("Diffuse", "Diffuse")]),
        (audiofx::K_ECHO, 0) => Some(NOTE_LABELS.to_vec()),
        (audiofx::K_SAMPLE_DELAY, 0) => Some(vec![tx("Campioni", "Samples"), "ms"]),
        (audiofx::K_STEREO_DELAY, 0) => Some(vec![
            tx("Spento", "Off"),
            tx("Sinistra", "Left"),
            tx("Destra", "Right"),
            tx("L + R", "L + R"),
            tx("L − R", "L − R"),
        ]),
        (audiofx::K_STEREO_DELAY, 2) => Some(vec![
            tx("Personalizzato", "Customized"),
            tx("Diretto", "Straight"),
            "Crossfeed",
            "90/10",
            "10/90",
            tx("Ping Pong L/R", "Ping Pong L/R"),
            tx("Pan L/R", "Pan L/R"),
            tx("Rotazione L/R", "Rotate L/R"),
        ]),
        (audiofx::K_STEREO_DELAY, 4 | 5) => Some(NOTE_LABELS.to_vec()),
        (audiofx::K_CHROMAVERB, 0) => Some(engine::effects::reverb::CHROMA_ROOMS.to_vec()),
        (audiofx::K_CHROMAVERB, 13) => Some(engine::effects::reverb::CHROMA_QUALITY.to_vec()),
        (audiofx::K_CHROMAVERB, 16) => Some(engine::effects::reverb::CHROMA_MOD_SOURCES.to_vec()),
        (audiofx::K_QUANTEC, 0) => Some(engine::effects::reverb::QUANTEC_MODELS.to_vec()),
        (audiofx::K_QUANTEC, 20) => Some(vec!["Complex", "Medium", "Simple"]),
        (audiofx::K_QUANTEC, 23 | 24) => Some(vec!["L R", "R L"]),
        (audiofx::K_QUANTEC, 26 | 27) => Some(vec![tx("Off", "Off"), "1", "2", "3", "4", "5", "6", "7", "8"]),
        (audiofx::K_SPACE_DESIGNER, 0) => Some(engine::effects::reverb::SD_MODES.to_vec()),
        (audiofx::K_SPACE_DESIGNER, 1) => Some(engine::effects::reverb::SD_QUALITY.to_vec()),
        (audiofx::K_SPACE_DESIGNER, 4) => Some(vec![
            tx("Stereo", "Stereo"),
            tx("Mono", "Mono"),
            tx("XStereo", "XStereo"),
        ]),
        // Modulazione.
        (audiofx::K_MODULATION_DELAY, 11) | (audiofx::K_PHASER, 10) | (audiofx::K_TREMOLO, 4) => {
            Some(vec![
                tx("Circolare", "Circular"),
                tx("Sinistra↔Destra", "Left↔Right"),
                tx("Davanti↔Dietro", "Front↔Rear"),
                tx("Casuale", "Random"),
                tx("Nuovo casuale", "New Random"),
            ])
        }
        (audiofx::K_PHASER, 1) => Some(vec![
            "LFO",
            tx("Inviluppo", "Envelope"),
            tx("LFO + Inviluppo", "LFO + Envelope"),
        ]),
        (audiofx::K_RINGSHIFTER, 0) => Some(vec![
            tx("Freq Shift singolo", "Single Freq Shift"),
            tx("Freq Shift doppio", "Dual Freq Shift"),
            tx("Ring Mod OSC", "OSC Ring Mod"),
            tx("Ring Mod side chain", "Side Chain Ring Mod"),
        ]),
        (audiofx::K_RINGSHIFTER, 2) => Some(vec![tx("Lineare", "Linear"), tx("Esponenziale", "Exponential")]),
        (audiofx::K_ROTOR_CABINET, 0) => Some(vec![tx("Lento", "Slow"), tx("Freno", "Brake"), tx("Veloce", "Fast")]),
        (audiofx::K_ROTOR_CABINET, 1) => Some(engine::effects::modulation::ROTOR_CABINETS.to_vec()),
        (audiofx::K_ROTOR_CABINET, 5) => Some(engine::effects::modulation::ROTOR_MOTORS.to_vec()),
        (audiofx::K_ROTOR_CABINET, 6) => Some(engine::effects::modulation::ROTOR_MICS.to_vec()),
        (audiofx::K_ROTOR_CABINET, 7) => Some(engine::effects::modulation::ROTOR_MIC_POS.to_vec()),
        (audiofx::K_SCANNER_VIBRATO, 0) => Some(engine::effects::modulation::SCANNER_TYPES.to_vec()),
        // Intonazione.
        (audiofx::K_PITCH_CORRECTION, 0) => Some(engine::effects::pitch::NOTE_NAMES_12.to_vec()),
        (audiofx::K_PITCH_CORRECTION, 1) => {
            Some(engine::effects::pitch::SCALES.iter().map(|(n, _)| *n).collect())
        }
        (audiofx::K_PITCH_CORRECTION, 3) => {
            Some(vec![tx("Normale", "Normal"), tx("Bassa", "Low")])
        }
        (audiofx::K_PITCH_SHIFTER, 4) => {
            Some(vec![tx("Normale", "Normal"), tx("Invertito", "Invert")])
        }
        (audiofx::K_PITCH_SHIFTER, 5) => Some(vec![
            tx("Batteria", "Drums"),
            tx("Voce parlata", "Speech"),
            tx("Voci", "Vocals"),
            tx("Manuale", "Manual"),
            tx("Inseguimento pitch", "Pitch Tracking"),
        ]),
        (audiofx::K_VOCAL_TRANSFORMER, 8) => Some(vec![
            tx("Sempre attivi", "Process Always"),
            tx("Mantieni non vocali", "Keep Unvoiced"),
        ]),
        // Distorsioni e specializzati (Fase 24).
        (audiofx::K_BITCRUSHER, 0) => Some(vec![
            tx("Fold", "Fold"),
            tx("Clip", "Clip"),
            tx("Wrap", "Wrap"),
        ]),
        (audiofx::K_CHROMAGLOW, 0) => Some(vec![
            tx("Tubo retrò", "Retro Tube"),
            tx("Tubo moderno", "Modern Tube"),
            tx("Magnetico", "Magnetic"),
            tx("Squeeze", "Squeeze"),
            tx("Preamp analogico", "Analog Preamp"),
        ]),
        (audiofx::K_CHROMAGLOW, 1) => Some(vec![tx("Pulito", "Clean"), tx("Colorato", "Colorful")]),
        (audiofx::K_CHROMAGLOW, 12 | 15) => Some(vec![
            "6 dB/ott",
            "12 dB/ott",
            "18 dB/ott",
            "24 dB/ott",
        ]),
        (audiofx::K_DISTORTION_II, 3) => Some(vec![
            tx("Growl", "Growl"),
            tx("Bity", "Bity"),
            tx("Nasty", "Nasty"),
            tx("Class AB soft", "Class AB soft"),
            tx("Class AB hard", "Class AB hard"),
        ]),
        // Filtri (Fase 24).
        (audiofx::K_AUTO_FILTER, 3) => Some(vec![
            tx("Passa-basso (LP)", "Lowpass (LP)"),
            tx("Passa-banda (BP)", "Bandpass (BP)"),
            tx("Passa-alto (HP)", "Highpass (HP)"),
            tx("Campana (PK)", "Peak (PK)"),
        ]),
        (audiofx::K_AUTO_FILTER, 4) => Some(vec!["6 dB", "12 dB", "18 dB", "24 dB"]),
        (audiofx::K_AUTO_FILTER, 19) => Some(vec![
            tx("Classico", "Classic"),
            tx("Valvola", "Tube"),
            tx("Scream", "Scream"),
        ]),
        (audiofx::K_AUTO_FILTER, 26) => Some(engine::effects::filters::WAVE_NAMES.to_vec()),
        (audiofx::K_FUZZ_WAH, 6) => Some(engine::effects::filters::WAH_TYPES.to_vec()),
        // Vocoder (Fase 24).
        (audiofx::K_EVOC_FILTERBANK, 4) => Some(vec![tx("Banda", "Band"), tx("Passa-alto", "Highpass")]),
        (audiofx::K_EVOC_FILTERBANK, 5) => Some(vec![tx("Banda", "Band"), tx("Passa-basso", "Lowpass")]),
        (audiofx::K_EVOC_FILTERBANK, 9) => Some(vec!["6 dB", "12 dB"]),
        (audiofx::K_EVOC_FILTERBANK, 53) => {
            Some(engine::effects::filters::WAVE_NAMES.to_vec())
        }
        (audiofx::K_EVOC_FILTERBANK, 56) => {
            Some(engine::effects::filters::WAVE_NAMES.to_vec())
        }
        (audiofx::K_EVOC_FILTERBANK, 59) => Some(vec![tx("s/s", "s/s"), tx("m/s", "m/s")]),
        (audiofx::K_EVOC_TRACK_OSC, 0) => Some(vec![
            tx("Traccia", "Track"),
            tx("Side Chain", "Side Chain"),
            tx("Oscillatore", "Oscillator"),
        ]),
        (audiofx::K_EVOC_TRACK_OSC, 13) => {
            Some(vec![tx("Banda", "Band"), tx("Passa-alto", "Highpass")])
        }
        (audiofx::K_EVOC_TRACK_OSC, 14) => {
            Some(vec![tx("Banda", "Band"), tx("Passa-basso", "Lowpass")])
        }
        (audiofx::K_EVOC_TRACK_OSC, 21) => {
            Some(engine::effects::filters::WAVE_NAMES.to_vec())
        }
        (audiofx::K_EVOC_TRACK_OSC, 22) => Some(vec![
            tx("Vocoder", "Vocoder"),
            tx("Sintesi", "Synthesis"),
            tx("Analisi", "Analysis"),
        ]),
        (audiofx::K_EVOC_TRACK_OSC, 24) => Some(vec![tx("s/s", "s/s"), tx("m/s", "m/s")]),
        (audiofx::K_EVOC_TRACK_OSC, 26) => Some(vec![
            tx("Vecchio", "Old"),
            tx("Cepstrum", "Cepstrum"),
            tx("AKF", "AKF"),
        ]),
        (audiofx::K_EVOC_TRACK_OSC, 32) => Some(vec!["Track", "SideCh"]),
        (audiofx::K_EVOC_TRACK_OSC, 34) => Some(vec!["Noise", "N + Syn", "Blend"]),
        // Imaging (Fase 24).
        (audiofx::K_BINAURAL_POST, 0) => Some(vec![
            tx("Cuffie FF (davanti)", "Headphone FF"),
            tx("Cuffie HB (orizzontale)", "Headphone HB"),
            tx("Cuffie DF (diffuso)", "Headphone DF"),
            tx("Diffusori CTC", "Speaker CTC"),
        ]),
        (audiofx::K_DIRECTION_MIXER, 0) => Some(vec!["LR".into(), "MS".into()]),
        // Legacy (Fase 24).
        (audiofx::K_LEGACY_BASS_AMP, 0) => Some(vec![
            "American Basic".into(),
            "American Deep".into(),
            "American Scoop".into(),
            "American Bright".into(),
            "New American Basic".into(),
            "New American Bright".into(),
            "Top Class DI Warm".into(),
            "Top Class DI Deep".into(),
            "Top Class DI Mid".into(),
        ]),
        (audiofx::K_LEGACY_DEESSER, 2) => Some(vec![
            "Det".into(),
            "Sup".into(),
            "Sens".into(),
            tx("Off", "Off"),
        ]),
        (audiofx::K_LEGACY_FAT_EQ, 21) => {
            Some(vec![tx("Passa alto", "Highpass"), tx("Shelf bassi", "Low Shelf")])
        }
        (audiofx::K_LEGACY_FAT_EQ, 22) => {
            Some(vec![tx("Shelf bassi", "Low Shelf"), tx("Parametrico", "Parametric")])
        }
        (audiofx::K_LEGACY_FAT_EQ, 23) => {
            Some(vec![tx("Parametrico", "Parametric"), tx("Shelf alti", "High Shelf")])
        }
        (audiofx::K_LEGACY_FAT_EQ, 24) => {
            Some(vec![tx("Shelf alti", "High Shelf"), tx("Passa basso", "Lowpass")])
        }
        (audiofx::K_LEGACY_SINGLE_EQ, 0) => Some(vec![
            tx("Shelf bassi", "Low Shelf"),
            tx("Shelf alti", "High Shelf"),
            tx("Parametrico", "Parametric"),
            tx("Taglio bassi", "Low Cut"),
            tx("Taglio alti", "High Cut"),
            tx("Passa basso", "Low Pass Filter"),
            tx("Passa alto", "High Pass Filter"),
        ]),
        (audiofx::K_LEGACY_GROOVE, 0) => Some(vec!["Beat".into(), "Tonal".into()]),
        (audiofx::K_LEGACY_GROOVE, 2) => Some(vec!["1/8".into(), "1/16".into()]),
        (audiofx::K_LEGACY_GUITAR_AMP, 0) => Some(vec![
            "UK Combo 30W".into(),
            "UK Top 50W".into(),
            "US Combo 40W".into(),
            "US Hot Combo 40W".into(),
            "US Hot Top 100W".into(),
            "Custom 50W".into(),
            "British Clean".into(),
            "British Gain".into(),
            "American Clean".into(),
            "American Gain".into(),
            "Clean Tube Amp".into(),
        ]),
        (audiofx::K_LEGACY_GUITAR_AMP, 1) => Some(vec![
            "British 1".into(),
            "British 2".into(),
            "American".into(),
            "Modern".into(),
        ]),
        (audiofx::K_LEGACY_GUITAR_AMP, 2) => Some(vec![
            "UK 1x12 open back".into(),
            "UK 2x12 open back".into(),
            "UK 2x12 closed".into(),
            "UK 4x12 closed slanted".into(),
            "US 1x10 open back".into(),
            "US 1x12 open back 1".into(),
            "US 1x12 open back 2".into(),
            "US 1x12 open back 3".into(),
            "US broad range".into(),
            "Analog simulation".into(),
            "UK 1x12".into(),
            "UK 4x12".into(),
            "US 1x12 open back".into(),
            "US 1x12 bass reflex".into(),
            tx("Di box", "DI Box"),
        ]),
        (audiofx::K_LEGACY_GUITAR_AMP, 11) => Some(vec![
            tx("Tremolo", "Tremolo"),
            tx("Vibrato", "Vibrato"),
        ]),
        (audiofx::K_LEGACY_GUITAR_AMP, 17) => Some(vec![
            tx("Molla corta", "Short Spring"),
            tx("Molla media", "Medium Spring"),
            tx("Molla lunga", "Long Spring"),
        ]),
        (audiofx::K_LEGACY_GUITAR_AMP, 19) => Some(vec![
            tx("Al centro", "Centered"),
            tx("Fuori asse", "Off-Center"),
        ]),
        (audiofx::K_LEGACY_GUITAR_AMP, 20) => Some(vec![
            tx("Condensatore", "Condenser"),
            tx("Dinamico", "Dynamic"),
        ]),
        (audiofx::K_LEGACY_SPEECH, 2) => Some(vec![
            "Generic".into(),
            "Built-in 1".into(),
            "Built-in 2".into(),
            "Built-in 3".into(),
        ]),
        (audiofx::K_LEGACY_SPEECH, 4) => Some(vec![
            tx("Solo femminile", "Female Solo"),
            tx("Voice Over femminile", "Female Voice Over"),
            tx("Solo maschile", "Male Solo"),
            tx("Voice Over maschile", "Male Voice Over"),
        ]),
        // ── Amplificatori (Fase 24) ──
        (audiofx::K_AMP_DESIGNER, 0) | (audiofx::K_AMP_DESIGNER, 1) => Some(amp_models()),
        (audiofx::K_AMP_DESIGNER, 2) => Some(amp_cabinets()),
        (audiofx::K_AMP_DESIGNER, 3) => Some(vec![
            tx("Britannico brillante", "British Bright"),
            tx("Vintage", "Vintage"),
            tx("Americano classico", "U.S. Classic"),
            tx("Moderno", "Modern"),
            tx("Boutique", "Boutique"),
        ]),
        (audiofx::K_AMP_DESIGNER, 12) => Some(vec![
            tx("Molla vintage", "Vintage Spring"),
            tx("Molla semplice", "Simple Spring"),
            tx("Molla morbida", "Mellow Spring"),
            tx("Molla brillante", "Bright Spring"),
            tx("Molla scura", "Dark Spring"),
            tx("Molla risonante", "Resonant Spring"),
            tx("Molla boutique", "Boutique Spring"),
            tx("Riverbero dolce", "Sweet Reverb"),
            tx("Riverbero ricco", "Rich Reverb"),
            tx("Riverbero caldo", "Warm Reverb"),
        ]),
        (audiofx::K_AMP_DESIGNER, 15) => Some(vec![
            tx("Tremolo", "Tremolo"),
            tx("Vibrato", "Vibrato"),
        ]),
        (audiofx::K_AMP_DESIGNER, 19) => Some(vec![
            tx("Condensatore 87", "Condenser 87"),
            tx("Condensatore 414", "Condenser 414"),
            tx("Dinamico 20", "Dynamic 20"),
            tx("Dinamico 57", "Dynamic 57"),
            tx("Dinamico 421", "Dynamic 421"),
            tx("Dinamico 609", "Dynamic 609"),
            tx("Nastro 121", "Ribbon 121"),
        ]),
        (audiofx::K_BASS_AMP_DESIGNER, 0) => Some(vec![
            tx("Classico", "Classic Amp"),
            tx("Ribaltato", "Flip Top Amp"),
            tx("Moderno", "Modern Amp"),
        ]),
        (audiofx::K_BASS_AMP_DESIGNER, 2) => Some(vec![
            tx("Canale I", "Channel I"),
            tx("Canale II", "Channel II"),
        ]),
        (audiofx::K_BASS_AMP_DESIGNER, 1) => Some(vec![
            tx("Moderno 15\"", "Modern Cabinet 15\""),
            tx("Moderno 10\"", "Modern Cabinet 10\""),
            tx("Moderno 6\"", "Modern Cabinet 6\""),
            tx("Moderno 8x10\"", "Modern Cabinet 8x10\""),
            tx("Ribaltato 15\"", "Flip Top Cabinet 15\""),
            tx("Classico 3 vie", "Classic Cabinet 3-Way"),
            tx("Potenza diretta", "Direct PowerAmp"),
            tx("Preamplificatore diretto", "Direct PreAmp"),
        ]),
        (audiofx::K_BASS_AMP_DESIGNER, 12) => Some(vec![
            tx("Medi 1", "Mid 1"),
            tx("Medi 2", "Mid 2"),
            tx("Medi 3", "Mid 3"),
        ]),
        (audiofx::K_BASS_AMP_DESIGNER, 11) => Some(vec![
            tx("Lineare", "Flat"),
            tx("Boost", "Boost"),
        ]),
        (audiofx::K_BASS_AMP_DESIGNER, 13) => Some(vec![
            tx("Lineare", "Flat"),
            tx("Boost", "Boost"),
        ]),
        (audiofx::K_BASS_AMP_DESIGNER, 24) => Some(vec![
            tx("Grafico", "Graphic"),
            tx("Parametrico", "Parametric"),
        ]),
        (audiofx::K_BASS_AMP_DESIGNER, 16) => Some(vec![
            tx("Piatto", "Flat"),
            tx("Tono 1", "Tone 1"),
            tx("Tono 2", "Tone 2"),
            tx("Tono 3", "Tone 3"),
            tx("Tono 4", "Tone 4"),
            tx("Tono 5", "Tone 5"),
            tx("Tono 6", "Tone 6"),
        ]),
        (audiofx::K_BASS_AMP_DESIGNER, 37) => Some(vec![
            tx("Condensatore 87", "Condenser 87"),
            tx("Dinamico 20", "Dynamic 20"),
            tx("Dinamico 421", "Dynamic 421"),
        ]),
        // ── Pedalboard e Stompbox (Fase 24) ──
        (audiofx::K_PEDALBOARD, i) if i < 6 => Some(board_slot_names()),
        _ if (audiofx::K_STOMP_BASE..=audiofx::K_STOMP_LAST).contains(&kind) => stomp_discrete(kind, i),
        // ── Multi-effetti e Mastering Assistant (Fase 24) ──
        (audiofx::K_PHAT_FX, 5) => Some(vec![
            tx("Passa-basso", "Lowpass"),
            tx("Passa-alto", "Highpass"),
            tx("Passa-banda", "Bandpass"),
            tx("Notch", "Notch"),
            tx("Picco", "Peak"),
        ]),
        (audiofx::K_PHAT_FX, 8) => Some(vec![
            tx("Classico", "Classic"),
            "Clip",
            "Platinum",
            "Studio VCA",
            "FET",
            "Classic VCA",
            "Vintage VCA",
            "Opto",
        ]),
        (audiofx::K_PHAT_FX, 13..=15) => Some(
            engine::effects::multifx::PHAT_FX_DIST_TYPES
                .iter()
                .copied()
                .collect(),
        ),
        (audiofx::K_PHAT_FX, 20) => Some(vec![
            "12 dB",
            "24 dB",
            tx("Risonante", "Resonant"),
            tx("Ampia", "Wide"),
        ]),
        (audiofx::K_PHAT_FX, 26) => Some(
            engine::effects::multifx::PHAT_FX_MOD_TYPES
                .iter()
                .copied()
                .collect(),
        ),
        (audiofx::K_PHAT_FX, 30) => Some(
            engine::effects::multifx::PHAT_FX_BASS_TYPES
                .iter()
                .copied()
                .collect(),
        ),
        (audiofx::K_PHAT_FX, 34)
        | (audiofx::K_PHAT_FX, 40)
        | (audiofx::K_PHAT_FX, 47)
        | (audiofx::K_PHAT_FX, 53)
        | (audiofx::K_PHAT_FX, 55)
        | (audiofx::K_PHAT_FX, 58)
        | (audiofx::K_PHAT_FX, 60) => Some(
            engine::effects::multifx::PHAT_FX_TARGETS
                .iter()
                .copied()
                .collect(),
        ),
        (audiofx::K_PHAT_FX, 39) | (audiofx::K_PHAT_FX, 46) => Some(
            engine::effects::multifx::PHAT_FX_LFO_WAVES
                .iter()
                .copied()
                .collect(),
        ),
        (audiofx::K_PHAT_FX, 43) | (audiofx::K_PHAT_FX, 50) => Some(vec![
            tx("4 battute", "4 bars"),
            tx("2 battute", "2 bars"),
            tx("1 battuta", "1 bar"),
            "1/2",
            "1/4",
            "1/8",
            "1/16",
            "1/32",
            "1/64",
        ]),
        (audiofx::K_PHAT_FX, 64) => Some(vec!["Off", "Soft", "Hard"]),
        (audiofx::K_PHAT_FX, 66..=71) => Some(vec![
            tx("Banda", "Bandpass"),
            tx("Filtro", "Filter"),
            tx("Distorsioni", "Distortion"),
            tx("Bassi", "Bass"),
            tx("Compressore", "Compressor"),
            tx("Modulazione", "Mod FX"),
        ]),
        (audiofx::K_REMIX_FX, 0) | (audiofx::K_REMIX_FX, 3) => Some(vec![
            tx("Filtro", "Filter"),
            "Wobble",
            tx("Orbita", "Orbit"),
            tx("Ripetitore", "Repeater"),
            tx("Riverbero", "Reverb"),
            "Delay",
        ]),
        (audiofx::K_REMIX_FX, 12)
        | (audiofx::K_REMIX_FX, 15)
        | (audiofx::K_REMIX_FX, 16)
        | (audiofx::K_REMIX_FX, 17) => Some(vec![
            tx("1 battuta", "1 bar"),
            "1/2",
            "1/4",
            "1/8",
            "1/16",
            "1/32",
            "1/64",
            "1/128",
            tx("1/4T", "1/4T"),
            tx("1/8T", "1/8T"),
            tx("1/16T", "1/16T"),
        ]),
        (audiofx::K_REMIX_FX, 14) => Some(vec!["Classic", "Extreme"]),
        (audiofx::K_STEP_FX, 1) => Some(vec!["1/4", "1/8", "1/16", "1/32", "1/64", "1/128", "1/256", "1/512"]),
        (audiofx::K_BEAT_BREAKER, 1) => Some(vec![
            tx("Tempo", "Time"),
            tx("Ripeti", "Repeat"),
            tx("Taglio", "Cutoff"),
            tx("Risonanza", "Resonance"),
            tx("Volume", "Volume"),
            tx("Pan", "Pan"),
        ]),
        (audiofx::K_MASTERING, 0) => Some(vec![
            tx("Pulito", "Clean"),
            tx("Valvola", "Valve"),
            tx("Punch", "Punch"),
            tx("Trasparente", "Transparent"),
        ]),
        _ => None,
    }
}

/// Nomi dei 26 modelli/amplificatori di Amp Designer (nomi inventati).
fn amp_models() -> Vec<&'static str> {
    vec![
        "Small Warm Combo",
        "Large Warm Combo",
        "Mini Warm Combo",
        "Large Dark Panel Combo",
        "Silver Panel Combo",
        "Mini Dark Panel Combo",
        "Small Brown Panel Combo",
        "Blues Blaster Combo",
        "Vintage Anglia Stack",
        "Modern Anglia Stack",
        "Brown Stack",
        "Anglia Blues Combo",
        "Anglia Combo",
        "Small Anglia Combo",
        "Boutique Anglia Combo",
        "Sunshine Stack",
        "Small Sunshine Combo",
        "Stadium Stack",
        "Stadium Combo",
        "Modern American Stack",
        "High Octane Stack",
        "Turbo Stack",
        "Studio Combo",
        "Boutique Retro Combo",
        "Thrift Shop Combo",
        "Transparent Preamp",
    ]
}

/// Nomi dei 26 diffusori di Amp Designer (nomi inventati).
fn amp_cabinets() -> Vec<&'static str> {
    vec![
        "Warm 1x12",
        "Warm 4x10",
        "Warm 1x10",
        "Dark Panel 4x10",
        "Silver Panel 2x12",
        "Dark Panel 1x10",
        "Brown Panel 1x12",
        "Brown Panel 1x15",
        "Vintage Anglia 4x12",
        "Modern Anglia 4x12",
        "Brown 4x12",
        "Anglia Blues 2x12",
        "Modern American 4x12",
        "Studio 1x12",
        "Anglia 2x12",
        "Anglia 1x12",
        "Boutique Anglia 2x12",
        "Sunshine 4x12",
        "Sunshine 1x12",
        "Stadium 4x12",
        "Stadium 2x12",
        "Boutique Retro 2x12",
        "High Octane 4x12",
        "Turbo 4x12",
        "Thrift Shop 1x8",
        "Direct",
    ]
}

/// Etichette del selettore di slot della Pedaliera, indicizzate per valore
/// (0 vuoto, 1…35 pedale, 100 Splitter, 101 Mixer).
fn board_slot_names() -> Vec<&'static str> {
    let mut v = vec![""; 102];
    v[0] = tx("(vuoto)", "(empty)");
    for id in 0..35usize {
        v[id + 1] = audiofx::pedal_name(id);
    }
    v[audiofx::BOARD_SPLITTER as usize] = tx("Splitter", "Splitter");
    v[audiofx::BOARD_MIXER as usize] = tx("Mixer", "Mixer");
    v
}

/// Etichette discrete dei controlli (switch e selettori) dei 35 stompbox.
fn stomp_discrete(kind: u8, i: usize) -> Option<Vec<&'static str>> {
    let id = (kind - audiofx::K_STOMP_BASE) as usize;
    let off_on = || Some(vec![tx("Spento", "Off"), tx("Acceso", "On")]);
    match (id, i) {
        (0, 3) => Some(vec![tx("Spento", "Off"), tx("Bassi", "Lo"), tx("Alti", "Hi")]),
        (0, 4) | (0, 5) => off_on(),
        (1, 2) => Some(vec![
            tx("Boutique", "Boutique"),
            tx("Semplice", "Simple"),
            tx("Vintage", "Vintage"),
            tx("Brillante", "Bright"),
            tx("Risonante", "Resonant"),
        ]),
        (2, 3) => Some(vec![tx("Scuro", "Dark"), tx("Brillante", "Bright")]),
        (2, 5) | (2, 6) => off_on(),
        (3, 0) => Some(vec![tx("Normale", "Norm"), tx("Inversa", "Rev")]),
        (3, 5) => off_on(),
        (5, 6) => Some(vec![tx("Bright", "Bright"), tx("Fat", "Fat")]),
        (7, 3) => Some(vec![tx("Full", "Full"), tx("Scoop", "Scoop")]),
        (10, 1) => Some(vec![tx("Treble", "Treble"), tx("Full", "Full")]),
        (14, 0) | (15, 3) => off_on(),
        (16, 2) => Some(vec![tx("Veloce", "Fast"), tx("Lento", "Slow")]),
        (17, 2) => Some(vec![tx("BP", "BP"), tx("LP", "LP")]),
        (17, 3) => Some(vec![tx("Hi", "Hi"), tx("Lo", "Lo")]),
        (17, 4) => Some(vec![tx("Su", "Up"), tx("Giù", "Down")]),
        (20, 1) => Some(vec![
            tx("Wah 1", "Wah 1"),
            tx("Wah 2", "Wah 2"),
            tx("Wah 3", "Wah 3"),
            tx("Volume", "Volume"),
        ]),
        (21, 4) => Some(vec![
            tx("Seno", "Sine"),
            tx("Triangolo", "Triangle"),
            tx("Dente di sega", "Saw"),
            tx("Quadra", "Square"),
        ]),
        (21, 10) | (22, 2) | (22, 5) | (23, 3) | (25, 2) | (26, 4) | (28, 3) => off_on(),
        (24, 3) | (24, 9) => Some(vec!["1", "2", "3", "4"]),
        (24, 13) => off_on(),
        (27, 0) => Some(vec![tx("Lin", "Lin"), tx("Exp", "Exp")]),
        (28, 2) => Some(vec![tx("Vintage", "Vintage"), tx("Modern", "Modern")]),
        (29, 0) => Some(vec![
            tx("1x12 aperto", "1x12 Open"),
            tx("1x12 chiuso", "1x12 Closed"),
            tx("2x12", "2x12"),
            tx("4x12", "4x12"),
        ]),
        (29, 4) => off_on(),
        (29, 5) => Some(vec![tx("Lento", "Slow"), tx("Freno", "Brake"), tx("Veloce", "Fast")]),
        (30, 2) => Some(vec!["V1", "V2", "V3", "C1", "C2", "C3"]),
        (30, 3) => off_on(),
        (31, 5) | (31, 6) | (31, 7) | (31, 8) | (31, 9) | (31, 10) => off_on(),
        (32, 3) => off_on(),
        _ => None,
    }
}

/// Indici mostrati come casella di controllo (attivazione/disattivazione).
fn is_checkbox(kind: u8, i: usize) -> bool {
    // Multipressor: per ogni banda On, Bypass, Solo ed Espansione sono interruttori.
    if kind == audiofx::K_MULTIPRESSOR && (3..55).contains(&i) {
        return matches!((i - 3) % 13, 0 | 1 | 2 | 6);
    }
    matches!(
        (kind, i),
        (audiofx::K_COMPRESSOR, 11 | 16)
            | (audiofx::K_EXPANDER, 3)
            | (audiofx::K_DEESSER, 6)
            | (audiofx::K_GAIN, 1 | 2 | 4 | 5)
            | (audiofx::K_IO, 4)
            | (audiofx::K_LIMITER, 4 | 7)
            | (audiofx::K_ADAPTIVE_LIMITER, 3 | 4)
            | (audiofx::K_NOISE_GATE, 9 | 10)
            | (audiofx::K_TAPE_DELAY, 0 | 15)
            | (audiofx::K_SAMPLE_DELAY, 1)
            | (audiofx::K_STEREO_DELAY, 1 | 3 | 16 | 17 | 20)
            | (audiofx::K_TEST_OSC, 4 | 5 | 6 | 12)
            | (audiofx::K_CHROMAVERB, 5 | 7 | 8 | 19 | 27)
            | (audiofx::K_QUANTEC, 5 | 6 | 16 | 25 | 28 | 29 | 30)
            | (audiofx::K_EVOC_TRACK_OSC, 31)
            | (audiofx::K_SILVERVERB, 6)
            | (audiofx::K_SPACE_DESIGNER, 3 | 5 | 13 | 14)
            | (audiofx::K_CHORUS, 2)
            | (audiofx::K_ENSEMBLE, 0 | 3 | 6)
            | (audiofx::K_FLANGER, 0)
            | (audiofx::K_MICROPHASER, 0)
            | (audiofx::K_MODULATION_DELAY, 3 | 4 | 5 | 8 | 12)
            | (audiofx::K_PHASER, 5 | 7 | 12 | 15)
            | (audiofx::K_RINGSHIFTER, 5 | 10 | 14 | 15)
            | (audiofx::K_ROTOR_CABINET, 2)
            | (audiofx::K_TREMOLO, 0)
            | (audiofx::K_PITCH_CORRECTION, 2 | 6 | 9)
            | (audiofx::K_PITCH_SHIFTER, 3)
            | (audiofx::K_VOCAL_TRANSFORMER, 1)
            | (audiofx::K_CHROMAGLOW, 3 | 8 | 10 | 14 | 17)
            | (audiofx::K_DISTORTION, 3)
            | (audiofx::K_OVERDRIVE, 3)
            | (audiofx::K_DISTORTION_II, 6)
            | (audiofx::K_PHASE_DISTORTION, 0 | 4)
            | (audiofx::K_EXCITER, 1 | 3 | 4)
            | (audiofx::K_AUTO_FILTER, 0 | 9 | 16 | 20 | 21 | 25)
            | (audiofx::K_FUZZ_WAH, 0 | 2 | 5 | 7)
            | (audiofx::K_EVOC_FILTERBANK, 57)
            | (audiofx::K_DIRECTION_MIXER, 3)
            // Legacy (Fase 24): interruttori.
            | (audiofx::K_LEGACY_FAT_EQ, 0 | 4 | 8 | 12 | 16 | 21 | 22 | 23 | 24)
            | (audiofx::K_LEGACY_DUCKER, 0 | 6)
            | (audiofx::K_LEGACY_GUITAR_AMP, 10 | 16)
            | (audiofx::K_LEGACY_SPEECH, 1 | 3)
            // Amplificatori (Fase 24): interruttori.
            | (audiofx::K_AMP_DESIGNER, 11 | 14 | 18)
            | (audiofx::K_BASS_AMP_DESIGNER, 3 | 7 | 15 | 17 | 19 | 20 | 23 | 25)
            // Multi-effetti e Mastering Assistant (Fase 24): interruttori.
            | (audiofx::K_REMIX_FX, 8)
            | (audiofx::K_MASTERING, 3 | 5 | 6 | 7)
    )
}

/// Griglia generica: un controllo per ogni parametro della tabella del tipo.
fn generic_body(ui: &mut egui::Ui, kind: u8, fx: &mut AudioFx) {
    grid_body(ui, kind, fx, &[]);
}

/// Griglia dei parametri con menu Note per i controlli sincronizzati al tempo.
///
/// `notes` elenca le coppie (indice del parametro di velocità, indice del
/// relativo pulsante Sync): quando Sync è attivo il controllo mostra i valori
/// musicali (1/64 … 1/1) invece dei hertz, come nel manuale.
fn grid_body(ui: &mut egui::Ui, kind: u8, fx: &mut AudioFx, notes: &[(usize, usize)]) {
    let ps = AudioFx::params(kind);
    if ps.is_empty() {
        return;
    }
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Grid::new("sfxgrid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            for (i, b) in ps.iter().enumerate() {
                let v = fx.get_param(i as u8).unwrap_or(b.default);
                ui.label(b.name());
                let mut nv = v;
                let note_sync = notes
                    .iter()
                    .find(|(r, _)| *r == i)
                    .map(|(_, s)| fx.get_param(*s as u8).unwrap_or(0.0) >= 0.5)
                    .unwrap_or(false);
                if note_sync {
                    let k = (v.round().max(0.0) as usize).min(NOTE_LABELS.len() - 1);
                    egui::ComboBox::from_id_salt(("sfxnote", i)).width(140.0).selected_text(NOTE_LABELS[k]).show_ui(ui, |ui| {
                        for (k, l) in NOTE_LABELS.iter().enumerate() {
                            crate::theme::sel_value(ui, &mut nv, k as f32, *l);
                        }
                    });
                } else if is_checkbox(kind, i) {
                    let mut on = v >= 0.5;
                    crate::theme::check_box(ui, &mut on, "");
                    nv = on as u8 as f32;
                } else if let Some(labels) = discrete_labels(kind, i) {
                    let k = v.round() as usize;
                    egui::ComboBox::from_id_salt(("sfxdisc", i)).width(140.0).selected_text(labels.get(k).copied().unwrap_or("")).show_ui(ui, |ui| {
                        for (k, l) in labels.iter().enumerate() {
                            crate::theme::sel_value(ui, &mut nv, k as f32, *l);
                        }
                    });
                } else {
                    let decimals = if b.unit == " Hz" { 0 } else if b.unit == ":1" { 2 } else { 1 };
                    ui.add(egui::DragValue::new(&mut nv).range(b.min..=b.max).speed((b.max - b.min) * 0.005).suffix(b.unit).max_decimals(decimals));
                }
                if nv != v {
                    fx.set_param(i as u8, nv);
                }
                ui.end_row();
            }
        });
    });
}

// ── Pedaliera ───────────────────────────────────────────────────────────────

/// Controlli dei parametri di un pedale della Pedaliera.
fn slot_grid(ui: &mut egui::Ui, salt: usize, id: usize, vals: &mut Vec<f32>) {
    let defs = audiofx::pedal_params(id);
    if vals.len() != defs.len() {
        *vals = audiofx::pedal_defaults(id);
    }
    egui::Grid::new(("pbgrid", salt)).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        for (i, b) in defs.iter().enumerate() {
            ui.label(b.name());
            let mut nv = vals[i];
            if let Some(labels) = stomp_discrete(audiofx::K_STOMP_BASE + id as u8, i) {
                let k = nv.round().max(0.0) as usize;
                egui::ComboBox::from_id_salt(("pbdisc", salt, i)).width(130.0)
                    .selected_text(labels.get(k).copied().unwrap_or(""))
                    .show_ui(ui, |ui| {
                        for (k, l) in labels.iter().enumerate() {
                            crate::theme::sel_value(ui, &mut nv, k as f32, *l);
                        }
                    });
            } else {
                let decimals = if b.unit == " Hz" { 0 } else { 1 };
                ui.add(
                    egui::DragValue::new(&mut nv)
                        .range(b.min..=b.max)
                        .speed((b.max - b.min) * 0.005)
                        .suffix(b.unit)
                        .max_decimals(decimals),
                );
            }
            if nv != vals[i] {
                vals[i] = nv;
            }
            ui.end_row();
        }
    });
}

/// Corpo della Pedaliera: 6 slot con bus, parametri per slot, Splitter, Mixer
/// e le otto Macro A–H.
fn pedalboard_body(ui: &mut egui::Ui, fx: &mut AudioFx) {
    let AudioFx::Pedalboard { slots, params, bus, macros, .. } = fx else {
        return;
    };
    slots.resize(audiofx::PEDALBOARD_SLOTS, 0);
    params.resize(audiofx::PEDALBOARD_SLOTS, Vec::new());
    bus.resize(audiofx::PEDALBOARD_SLOTS, 0);
    macros.resize(8, [0.0, 0.0]);
    let names = board_slot_names();

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.label(RichText::new(tx("Pedali", "Pedals")).strong());
        for s in 0..audiofx::PEDALBOARD_SLOTS {
            ui.horizontal(|ui| {
                ui.label(format!("{} {}", tx("Slot", "Slot"), s + 1));
                let mut sel = slots[s];
                egui::ComboBox::from_id_salt(("pb_slot", s)).width(170.0)
                    .selected_text(names.get(sel as usize).copied().unwrap_or(""))
                    .show_ui(ui, |ui| {
                        for (v, name) in names.iter().enumerate() {
                            if v == 0 || (1..=35).contains(&v)
                                || v == audiofx::BOARD_SPLITTER as usize
                                || v == audiofx::BOARD_MIXER as usize
                            {
                                crate::theme::sel_value(ui, &mut sel, v as u8, *name);
                            }
                        }
                    });
                if sel != slots[s] {
                    slots[s] = sel;
                    params[s].clear();
                }
                let id = slots[s];
                if id != 0 && id != audiofx::BOARD_SPLITTER && id != audiofx::BOARD_MIXER {
                    let mut b = bus[s];
                    egui::ComboBox::from_id_salt(("pb_bus", s)).width(62.0)
                        .selected_text(if b == 0 { "Bus A" } else { "Bus B" })
                        .show_ui(ui, |ui| {
                            crate::theme::sel_value(ui, &mut b, 0, "Bus A");
                            crate::theme::sel_value(ui, &mut b, 1, "Bus B");
                        });
                    bus[s] = b;
                }
            });
            match slots[s] {
                0 => {}
                audiofx::BOARD_SPLITTER => {
                    let v = &mut params[s];
                    if v.len() != 2 {
                        *v = vec![0.0, 800.0];
                    }
                    egui::Grid::new(("pbsplit", s)).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                        ui.label(tx("Modo", "Mode"));
                        let mut mode = v[0];
                        egui::ComboBox::from_id_salt(("pbsplitmode", s)).width(130.0)
                            .selected_text(if mode >= 0.5 {
                                tx("Frequenza", "Frequency")
                            } else {
                                tx("Dividi", "Split")
                            })
                            .show_ui(ui, |ui| {
                                crate::theme::sel_value(ui, &mut mode, 0.0, tx("Dividi", "Split"));
                                crate::theme::sel_value(ui, &mut mode, 1.0, tx("Frequenza", "Frequency"));
                            });
                        v[0] = mode;
                        ui.end_row();
                        ui.label(tx("Frequenza", "Frequency"));
                        ui.add(
                            egui::DragValue::new(&mut v[1])
                                .range(20.0..=20000.0)
                                .speed(20.0)
                                .suffix(" Hz")
                                .max_decimals(0),
                        );
                        ui.end_row();
                    });
                }
                audiofx::BOARD_MIXER => {
                    let v = &mut params[s];
                    if v.len() != 4 {
                        *v = vec![1.0, 50.0, 50.0, 50.0];
                    }
                    egui::Grid::new(("pbmix", s)).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                        ui.label(tx("Modo", "Mode"));
                        let mut mode = v[0];
                        egui::ComboBox::from_id_salt(("pbmixmode", s)).width(130.0)
                            .selected_text(match mode.round() as u8 {
                                0 => tx("Solo A", "A only"),
                                2 => tx("Solo B", "B only"),
                                _ => tx("Mix", "Mix"),
                            })
                            .show_ui(ui, |ui| {
                                crate::theme::sel_value(ui, &mut mode, 0.0, tx("Solo A", "A only"));
                                crate::theme::sel_value(ui, &mut mode, 1.0, tx("Mix", "Mix"));
                                crate::theme::sel_value(ui, &mut mode, 2.0, tx("Solo B", "B only"));
                            });
                        v[0] = mode;
                        ui.end_row();
                        for (i, label) in [
                            tx("Mix", "Mix"),
                            tx("Pan A", "Pan A"),
                            tx("Pan B", "Pan B"),
                        ]
                        .iter()
                        .enumerate()
                        {
                            ui.label(*label);
                            ui.add(
                                egui::DragValue::new(&mut v[i + 1])
                                    .range(0.0..=100.0)
                                    .speed(0.5)
                                    .suffix(" %")
                                    .max_decimals(0),
                            );
                            ui.end_row();
                        }
                    });
                }
                id => slot_grid(ui, s, (id - 1) as usize, &mut params[s]),
            }
            ui.separator();
        }

        // Macro A–H: bersaglio (slot — pedale — parametro) e valore 0–100 %.
        ui.label(RichText::new(tx("Macro A–H", "Macros A–H")).strong());
        let mut targets: Vec<(f32, String)> = vec![(0.0, tx("Libero", "Unassigned").to_string())];
        for (s, &id) in slots.iter().enumerate() {
            if id == 0 || id == audiofx::BOARD_SPLITTER || id == audiofx::BOARD_MIXER {
                continue;
            }
            let pid = (id - 1) as usize;
            for (p, b) in audiofx::pedal_params(pid).iter().enumerate() {
                targets.push((
                    (s * 32 + p + 1) as f32,
                    format!("Slot {} — {} — {}", s + 1, audiofx::pedal_name(pid), b.name()),
                ));
            }
        }
        for m in 0..8 {
            ui.horizontal(|ui| {
                ui.label(format!("Macro {}", (b'A' + m as u8) as char));
                let mut t = macros[m][0];
                let label = targets
                    .iter()
                    .find(|(v, _)| (*v - t).abs() < 0.5)
                    .map(|(_, l)| l.clone())
                    .unwrap_or_else(|| tx("Libero", "Unassigned").to_string());
                egui::ComboBox::from_id_salt(("pbmacro", m)).width(300.0)
                    .selected_text(label)
                    .show_ui(ui, |ui| {
                        for (v, l) in targets.iter() {
                            crate::theme::sel_value(ui, &mut t, *v, l.as_str());
                        }
                    });
                macros[m][0] = t;
                ui.add(
                    egui::DragValue::new(&mut macros[m][1])
                        .range(0.0..=100.0)
                        .speed(0.5)
                        .suffix(" %")
                        .max_decimals(0),
                );
            });
        }
    });
}

// ── Modulazione ─────────────────────────────────────────────────────────────

fn flanger_body(ui: &mut egui::Ui, fx: &mut AudioFx) {
    grid_body(ui, fx.kind(), fx, &[(1, 0)]);
}

fn micro_body(ui: &mut egui::Ui, fx: &mut AudioFx) {
    grid_body(ui, fx.kind(), fx, &[(1, 0)]);
}

fn phaser_body(ui: &mut egui::Ui, fx: &mut AudioFx) {
    grid_body(ui, fx.kind(), fx, &[(4, 5), (6, 7)]);
}

fn ring_body(ui: &mut egui::Ui, fx: &mut AudioFx) {
    grid_body(ui, fx.kind(), fx, &[(6, 5), (13, 14)]);
}

fn tremolo_body(ui: &mut egui::Ui, fx: &mut AudioFx) {
    grid_body(ui, fx.kind(), fx, &[(1, 0)]);
}

// ── Tape Delay ──────────────────────────────────────────────────────────────

/// Controllo numerico compatto della finestra Tape Delay.
fn tdv(ui: &mut egui::Ui, v: &mut f32, r: std::ops::RangeInclusive<f32>, suffix: &str, dec: usize) {
    ui.add(egui::DragValue::new(v).range(r).speed(0.5).suffix(suffix).max_decimals(dec));
}

/// Corpo della finestra Tape Delay: gruppi di controlli come nel manuale.
fn tape_body(ui: &mut egui::Ui, fx: &mut AudioFx) {
    let AudioFx::TapeDelay {
        sync, note, delay_ms, deviation, smoothing, clip_db, spread, tape_head,
        low_cut, high_cut, lfo_rate, lfo_intensity, flutter_rate, flutter_intensity,
        feedback, freeze, dry, wet, ..
    } = fx
    else {
        return;
    };
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal(|ui| {
            crate::theme::check_box(ui, sync, tx("Tempo Sync", "Tempo Sync"));
            if *sync {
                ui.label(RichText::new(format!("{:.1} BPM", audiofx::bpm())).size(10.5).color(theme::TEXT_DIM));
                egui::ComboBox::from_id_salt("tapnote").width(72.0).selected_text(note_label(*note)).show_ui(ui, |ui| {
                    for (i, l) in NOTE_LABELS.iter().enumerate() {
                        crate::theme::sel_value(ui, note, i as u8, *l);
                    }
                });
                ui.label("Deviation");
                tdv(ui, deviation, -50.0..=50.0, " %", 0);
            } else {
                ui.label(tx("Tempo", "Time"));
                tdv(ui, delay_ms, 1.0..=2000.0, " ms", 0);
            }
            if crate::theme::btn(ui, "÷2").on_hover_text(tx("Dimezza il tempo", "Halve delay time")).clicked() {
                if *sync {
                    *note = (*note).saturating_sub(3);
                } else {
                    *delay_ms = (*delay_ms * 0.5).clamp(1.0, 2000.0);
                }
            }
            if crate::theme::btn(ui, "×2").on_hover_text(tx("Raddoppia il tempo", "Double delay time")).clicked() {
                if *sync {
                    *note = (*note + 3).min(20);
                } else {
                    *delay_ms = (*delay_ms * 2.0).clamp(1.0, 2000.0);
                }
            }
        });
        ui.separator();
        egui::Grid::new("tapegrid").num_columns(4).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label("Smoothing");
            tdv(ui, smoothing, 0.0..=100.0, " %", 0);
            ui.label("Clip Threshold");
            tdv(ui, clip_db, -24.0..=0.0, " dB", 1);
            ui.end_row();
            ui.label("Spread");
            tdv(ui, spread, 0.0..=100.0, " %", 0);
            ui.label(tx("Testina", "Tape Head"));
            ui.horizontal(|ui| {
                crate::theme::sel_value(ui, tape_head, 0, tx("Clean", "Clean"));
                crate::theme::sel_value(ui, tape_head, 1, tx("Diffuse", "Diffuse"));
            });
            ui.end_row();
            ui.label("Low Cut");
            tdv(ui, low_cut, 20.0..=20000.0, " Hz", 0);
            ui.label("High Cut");
            tdv(ui, high_cut, 20.0..=20000.0, " Hz", 0);
            ui.end_row();
            ui.label(tx("Velocità LFO", "LFO Rate"));
            tdv(ui, lfo_rate, 0.05..=10.0, " Hz", 2);
            ui.label(tx("Intensità LFO", "LFO Intensity"));
            tdv(ui, lfo_intensity, 0.0..=100.0, " %", 0);
            ui.end_row();
            ui.label(tx("Velocità flutter", "Flutter Rate"));
            tdv(ui, flutter_rate, 0.1..=20.0, " Hz", 2);
            ui.label(tx("Intensità flutter", "Flutter Intensity"));
            tdv(ui, flutter_intensity, 0.0..=100.0, " %", 0);
            ui.end_row();
            ui.label("Feedback");
            tdv(ui, feedback, 0.0..=100.0, " %", 0);
            crate::theme::check_box(ui, freeze, "Freeze");
            ui.end_row();
            ui.label("Dry");
            tdv(ui, dry, 0.0..=100.0, " %", 0);
            ui.label("Wet");
            tdv(ui, wet, 0.0..=100.0, " %", 0);
            ui.end_row();
        });
    });
}

// ── Delay Designer ──────────────────────────────────────────────────────────

/// Corpo della finestra Delay Designer: tap display, editor del tap e parametri globali.
fn dd_body(ui: &mut egui::Ui, fx: &mut AudioFx) {
    let AudioFx::DelayDesigner {
        sync, grid, swing, feedback_on, feedback_tap, feedback_level, dry, wet, taps, ..
    } = fx
    else {
        return;
    };
    let sel_id = egui::Id::unique("dd_sel_tap");
    let mut sel: usize = ui.data(|d| d.get_temp(sel_id)).unwrap_or(0).min(DD_TAPS - 1);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal(|ui| {
            crate::theme::check_box(ui, sync, "Tempo Sync");
            if *sync {
                ui.label(tx("Griglia", "Grid"));
                egui::ComboBox::from_id_salt("ddgrid").width(72.0).selected_text(grid_label(*grid)).show_ui(ui, |ui| {
                    for i in 0..21u8 {
                        crate::theme::sel_value(ui, grid, i, grid_label(i));
                    }
                });
                ui.label("Swing");
                tdv(ui, swing, 0.0..=100.0, " %", 0);
            }
            ui.separator();
            ui.label("Dry");
            tdv(ui, dry, 0.0..=100.0, " %", 0);
            ui.label("Wet");
            tdv(ui, wet, 0.0..=100.0, " %", 0);
        });
        ui.separator();
        // Tap display: linee verticali sulla linea temporale.
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(120.0), 86.0), Sense::click());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 3.0, theme::PANEL_DARK);
        // Griglia di riferimento ogni 2 s.
        for k in 0..=5 {
            let x = rect.left() + rect.width() * (k as f32 / 5.0);
            painter.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, theme::GRID));
            painter.text(
                pos2(x + 2.0, rect.bottom() - 10.0),
                Align2::LEFT_BOTTOM,
                format!("{} s", k * 2),
                FontId::proportional(8.0),
                theme::TEXT_DIM,
            );
        }
        for i in 0..DD_TAPS {
            let t = &taps[i];
            if !t.on {
                continue;
            }
            let x = rect.left() + rect.width() * (t.delay_ms.clamp(0.0, DD_MAX_MS) / DD_MAX_MS);
            let lvl = (t.level_db.clamp(-60.0, 6.0) + 60.0) / 66.0;
            let y = rect.bottom() - 12.0 - lvl * (rect.height() - 24.0);
            let col = if i == sel { theme::ACCENT } else if t.mute { theme::TEXT_DIM } else { theme::TEXT };
            painter.line_segment([pos2(x, rect.bottom() - 8.0), pos2(x, y)], Stroke::new(if i == sel { 2.0 } else { 1.0 }, col));
            painter.circle_filled(pos2(x, y), if i == sel { 3.5 } else { 2.5 }, col);
            painter.text(
                pos2(x, rect.top() + 1.0),
                Align2::CENTER_TOP,
                DD_LETTERS[i],
                FontId::proportional(8.5),
                col,
            );
        }
        if resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                let mut best = sel;
                let mut best_d = f32::MAX;
                for i in 0..DD_TAPS {
                    if !taps[i].on {
                        continue;
                    }
                    let x = rect.left() + rect.width() * (taps[i].delay_ms.clamp(0.0, DD_MAX_MS) / DD_MAX_MS);
                    let d = (p.x - x).abs();
                    if d < best_d {
                        best_d = d;
                        best = i;
                    }
                }
                if best_d < 24.0 {
                    sel = best;
                }
            }
        }
        ui.horizontal(|ui| {
            ui.label("Tap");
            egui::ComboBox::from_id_salt("ddsel").width(58.0).selected_text(DD_LETTERS[sel]).show_ui(ui, |ui| {
                for i in 0..DD_TAPS {
                    let mark = if taps[i].on { "" } else { " ·" };
                    crate::theme::sel_value(ui, &mut sel, i, format!("{}{}", DD_LETTERS[i], mark));
                }
            });
            if crate::theme::btn(ui, "Start").on_hover_text(tx("Cancella i tap e crea il tap A", "Erase taps and create Tap A")).clicked() {
                for t in taps.iter_mut() {
                    *t = DdTap::default();
                }
                taps[0] = DdTap { on: true, ..DdTap::default() };
                sel = 0;
            }
            if crate::theme::btn(ui, tx("+ Tap", "+ Tap")).on_hover_text(tx("Aggiunge il tap successivo", "Add the next tap")).clicked() {
                if let Some(i) = taps.iter().position(|t| !t.on) {
                    let last = taps.iter().filter(|t| t.on).map(|t| t.delay_ms).fold(0.0, f32::max);
                    let step = if *sync { DelayDesigner::grid_step_ms(audiofx::bpm(), *grid) } else { 250.0 };
                    taps[i] = DdTap { on: true, delay_ms: (last + step).clamp(0.0, DD_MAX_MS), ..DdTap::default() };
                    sel = i;
                }
            }
        });
        let t = &mut taps[sel];
        egui::Grid::new("ddtapgrid").num_columns(6).spacing([10.0, 5.0]).show(ui, |ui| {
            crate::theme::check_box(ui, &mut t.on, tx("Attivo", "On"));
            crate::theme::check_box(ui, &mut t.mute, "Mute");
            ui.label("Delay");
            tdv(ui, &mut t.delay_ms, 0.0..=DD_MAX_MS, " ms", 1);
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, "÷2").clicked() {
                    t.delay_ms = (t.delay_ms * 0.5).clamp(0.0, DD_MAX_MS);
                }
                if crate::theme::btn(ui, "×2").clicked() {
                    t.delay_ms = (t.delay_ms * 2.0).clamp(0.0, DD_MAX_MS);
                }
            });
            ui.label(format!("{} {}", tx("Tap", "Tap"), DD_LETTERS[sel]));
            ui.end_row();

            ui.label(tx("Livello", "Level"));
            tdv(ui, &mut t.level_db, -60.0..=6.0, " dB", 1);
            ui.label("Pan");
            tdv(ui, &mut t.pan, -100.0..=100.0, "", 0);
            ui.label("Spread");
            tdv(ui, &mut t.spread, 0.0..=200.0, " %", 0);
            ui.label(tx("Pitch", "Pitch"));
            crate::theme::check_box(ui, &mut t.pitch_on, "");
            ui.end_row();

            ui.label(tx("Trasponi", "Transpose"));
            tdv(ui, &mut t.transpose, -24.0..=24.0, " st", 0);
            ui.label("Fine");
            tdv(ui, &mut t.fine, -100.0..=100.0, " cent", 0);
            ui.label(tx("Filtro", "Filter"));
            crate::theme::check_box(ui, &mut t.filter_on, "");
            ui.label("");
            ui.end_row();

            ui.label("Low Cut");
            tdv(ui, &mut t.hp_hz, 20.0..=20000.0, " Hz", 0);
            ui.label("High Cut");
            tdv(ui, &mut t.lp_hz, 20.0..=20000.0, " Hz", 0);
            ui.label(tx("Pendenza", "Slope"));
            ui.horizontal(|ui| {
                crate::theme::sel_value(ui, &mut t.slope12, false, "6 dB");
                crate::theme::sel_value(ui, &mut t.slope12, true, "12 dB");
            });
            ui.label("Reso");
            tdv(ui, &mut t.resonance, 0.0..=100.0, " %", 0);
            ui.end_row();
        });
        ui.separator();
        ui.horizontal(|ui| {
            crate::theme::check_box(ui, feedback_on, "Feedback");
            ui.label(tx("Tap", "Tap"));
            egui::ComboBox::from_id_salt("ddfb").width(52.0).selected_text(DD_LETTERS[(*feedback_tap as usize).min(DD_TAPS - 1)]).show_ui(ui, |ui| {
                for i in 0..DD_TAPS {
                    crate::theme::sel_value(ui, feedback_tap, i as u8, DD_LETTERS[i]);
                }
            });
            ui.label(tx("Livello", "Level"));
            tdv(ui, feedback_level, 0.0..=100.0, " %", 0);
        });
    });
    ui.data_mut(|d| d.insert_temp(sel_id, sel));
}

// ── Space Designer ──────────────────────────────────────────────────────────

/// Corpo di Space Designer: scelta e caricamento della risposta all'impulso.
fn space_body(ui: &mut egui::Ui, fx: &mut AudioFx) {
    let mut picked: Option<Option<String>> = None;
    {
        let AudioFx::SpaceDesigner { mode, ir_path, ir_l, .. } = &mut *fx else { return };
        ui.horizontal(|ui| {
            ui.label(tx("Risposta all'impulso", "Impulse response"));
            let name = if ir_path.is_empty() && ir_l.is_empty() {
                tx("(sintetizzata)", "(synthesized)").to_string()
            } else if ir_path.is_empty() {
                tx("(salvata nel progetto)", "(saved in project)").to_string()
            } else {
                std::path::Path::new(ir_path.as_str())
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| ir_path.clone())
            };
            ui.label(RichText::new(name).size(10.5).color(theme::TEXT_DIM));
            if *mode == 0 {
                if crate::theme::btn(ui, tx("Carica IR…", "Load IR…")).clicked() {
                    if let Some(p) = crate::ctlsurf::file_dialog()
                        .add_filter(tx("File audio", "Audio Files"), crate::audiopool::EXTENSIONS)
                        .pick_file()
                    {
                        picked = Some(Some(p.to_string_lossy().to_string()));
                    }
                }
                if !ir_path.is_empty() && crate::theme::btn(ui, tx("Rimuovi", "Clear")).clicked() {
                    picked = Some(None);
                }
            } else {
                ui.label(
                    RichText::new(tx(
                        "La modalità sintetizzata ignora il file",
                        "Synthesized mode ignores the file",
                    ))
                        .size(10.0)
                        .color(theme::TEXT_DIM),
                );
            }
        });
    }
    if let (Some(p), AudioFx::SpaceDesigner { ir_path, ir_l, ir_r, ir_lr, ir_rl, ir_sr, .. }) =
        (picked, &mut *fx)
    {
        match p {
            Some(s) => {
                // Salva i campioni nel progetto: alla riapertura non serve il file.
                if let Some((sr, l, r, lr, rl)) =
                    engine::effects::reverb::load_ir_file(&s)
                {
                    *ir_l = l;
                    *ir_r = r;
                    *ir_lr = lr;
                    *ir_rl = rl;
                    *ir_sr = sr;
                }
                *ir_path = s;
            }
            None => {
                ir_path.clear();
                ir_l.clear();
                ir_r.clear();
                ir_lr.clear();
                ir_rl.clear();
                *ir_sr = 0;
            }
        }
    }
    ui.separator();
    generic_body(ui, audiofx::K_SPACE_DESIGNER, fx);
}

/// Corpo di Step FX: modulatori a passi, ordine delle unità e pad XY.
fn stepfx_body(ui: &mut egui::Ui, fx: &mut AudioFx) {
    use engine::effects::multifx::{
        STEPFX_MAX_STEPS, STEPFX_RATES, STEPFX_TARGET_NAMES, STEPFX_TARGETS,
    };
    let AudioFx::StepFx { params: p, .. } = fx else { return };
    ui.horizontal(|ui| {
        ui.label(tx("Modulatore", "Modulator"));
        for k in 0..3 {
            let on = p.mods[k].on;
            let is_sel = p.sel_mod as usize == k;
            if ui
                .add(
                    egui::Button::new(RichText::new(format!("{}", k + 1)).color(if is_sel {
                        theme::ACCENT
                    } else if on {
                        theme::TEXT
                    } else {
                        theme::TEXT_DIM
                    }))
                    .selected(is_sel),
                )
                .clicked()
            {
                p.sel_mod = k as u8;
            }
        }
        let sel = (p.sel_mod as usize).min(2);
        crate::theme::check_box(ui, &mut p.mods[sel].on, tx("Attivo", "On"));
        ui.separator();
        ui.label(tx("Bersaglio", "Target"));
        let t = p.mods[sel].target.min((STEPFX_TARGETS - 1) as u8) as usize;
        egui::ComboBox::from_id_salt("stepfx_t")
            .width(150.0)
            .selected_text(STEPFX_TARGET_NAMES[t])
            .show_ui(ui, |ui| {
                for (i, n) in STEPFX_TARGET_NAMES.iter().enumerate() {
                    crate::theme::sel_value(ui, &mut p.mods[sel].target, i as u8, *n);
                }
            });
    });
    let sel = (p.sel_mod as usize).min(2);
    ui.horizontal(|ui| {
        ui.label(tx("Velocità", "Rate"));
        let rate_names = ["1/4", "1/8", "1/16", "1/32", "1/64", "1/128", "1/256", "1/512"];
        egui::ComboBox::from_id_salt("stepfx_rate")
            .width(70.0)
            .selected_text(rate_names[(p.mods[sel].rate as usize).min(STEPFX_RATES - 1)])
            .show_ui(ui, |ui| {
                for (i, n) in rate_names.iter().enumerate() {
                    crate::theme::sel_value(ui, &mut p.mods[sel].rate, i as u8, *n);
                }
            });
        ui.label(tx("Passi", "Steps"));
        ui.add(egui::DragValue::new(&mut p.mods[sel].steps).range(2..=STEPFX_MAX_STEPS as u8).speed(0.2));
        ui.label(tx("Swing", "Swing"));
        ui.add(egui::Slider::new(&mut p.mods[sel].swing, 0.0..=100.0).suffix(" %"));
        ui.label(tx("Profondità", "Depth"));
        ui.add(egui::Slider::new(&mut p.mods[sel].depth, -100.0..=100.0).suffix(" %"));
    });
    // Griglia dei passi del modulatore selezionato.
    let steps = (p.mods[sel].steps.max(2) as usize).min(STEPFX_MAX_STEPS);
    let bar_w = 8.0f32;
    let grid_w = (steps as f32 * bar_w).max(ui.available_width());
    egui::ScrollArea::horizontal().id_salt("stepfx_grid").show(ui, |ui| {
        let (rect, resp) = ui.allocate_exact_size(vec2(grid_w, 110.0), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 3.0, theme::PANEL_DARK);
        let m = &p.mods[sel];
        for i in 0..steps {
            let x0 = rect.left() + i as f32 * bar_w;
            let x1 = x0 + bar_w - 1.0;
            let lev = m.levels.get(i).copied().unwrap_or(100.0) / 100.0;
            let off = m.lens.get(i).copied().unwrap_or(100) == 0;
            let col = if off {
                Color32::from_rgb(0x2a, 0x2b, 0x2f)
            } else {
                theme::ACCENT.gamma_multiply(0.35 + lev * 0.65)
            };
            let h = (rect.height() - 8.0) * lev;
            painter.rect_filled(
                Rect::from_min_max(pos2(x0, rect.bottom() - 4.0 - h), pos2(x1, rect.bottom() - 4.0)),
                1.0,
                col,
            );
            if i % 4 == 0 {
                painter.line_segment(
                    [pos2(x0, rect.top()), pos2(x0, rect.bottom())],
                    Stroke::new(1.0, Color32::from_white_alpha(16)),
                );
            }
        }
        if resp.clicked() || resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let idx = (((pos.x - rect.left()) / bar_w) as usize).min(steps - 1);
                let m = &mut p.mods[sel];
                if resp.secondary_clicked() {
                    // Tasto destro: spento ↔ acceso.
                    let off = m.lens.get(idx).copied().unwrap_or(100) == 0;
                    if let Some(v) = m.lens.get_mut(idx) {
                        *v = if off { 100 } else { 0 };
                    }
                } else {
                    let lev = ((rect.bottom() - 4.0 - pos.y) / (rect.height() - 8.0)).clamp(0.0, 1.0);
                    if let Some(v) = m.levels.get_mut(idx) {
                        *v = lev * 100.0;
                    }
                    if let Some(v) = m.lens.get_mut(idx) {
                        if *v == 0 {
                            *v = 100;
                        }
                    }
                }
            }
        }
    });
    ui.horizontal(|ui| {
        let mut preset = 0u8;
        ui.label(tx("Pattern", "Pattern"));
        egui::ComboBox::from_id_salt("stepfx_preset")
            .width(110.0)
            .selected_text(format!("Preset {}", preset + 1))
            .show_ui(ui, |ui| {
                for i in 0..8u8 {
                    crate::theme::sel_value(ui, &mut preset, i, format!("Preset {}", i + 1));
                }
            });
        if crate::theme::btn(ui, tx("Applica", "Apply")).clicked() {
            p.mods[0].apply_preset(preset);
        }
        if crate::theme::btn(ui, tx("Casuale", "Randomize")).clicked() {
            p.mods[0].apply_preset(3);
        }
        if crate::theme::btn(ui, tx("Inverti", "Invert")).clicked() {
            for v in p.mods[0].levels.iter_mut() {
                *v = 100.0 - *v;
            }
        }
        if crate::theme::btn(ui, tx("Svuota", "Clear")).clicked() {
            p.mods[0].levels.fill(0.0);
        }
        if crate::theme::btn(ui, "◀").on_hover_text(tx("Sposta il pattern a sinistra", "Shift pattern left")).clicked() {
            p.mods[0].levels.rotate_left(1);
        }
        if crate::theme::btn(ui, "▶").on_hover_text(tx("Sposta il pattern a destra", "Shift pattern right")).clicked() {
            p.mods[0].levels.rotate_right(1);
        }
        if crate::theme::btn(ui, tx("Tie", "Tie")).on_hover_text(tx("Lega il passo selezionato al successivo", "Tie the selected step to the next")).clicked() {
            for i in 0..STEPFX_MAX_STEPS {
                if p.mods[0].lens[i] == 101 {
                    p.mods[0].lens[i] = 100;
                }
            }
        }
    });
    ui.separator();
    // Ordine delle unità.
    ui.horizontal(|ui| {
        ui.label(tx("Ordine", "Order"));
        for s in 0..5usize {
            let name = match p.order[s] {
                0 => tx("Mod FX", "Mod FX"),
                1 => tx("Delay", "Delay"),
                2 => tx("Filtro", "Filter"),
                3 => tx("Distorsione", "Distortion"),
                _ => tx("Riverbero", "Reverb"),
            };
            ui.label(RichText::new(name).size(10.5).color(theme::TEXT));
            if s > 0 && ui.small_button("◀").clicked() {
                p.order.swap(s, s - 1);
            }
            if s < 4 && ui.small_button("▶").clicked() {
                p.order.swap(s, s + 1);
            }
            if s < 4 {
                ui.label("·");
            }
        }
    });
    ui.separator();
    // Pad XY con quattro bersagli.
    ui.horizontal(|ui| {
        let (rect, resp) = ui.allocate_exact_size(vec2(120.0, 120.0), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, theme::PANEL_DARK);
        painter.rect_stroke(rect, 4.0, Stroke::new(1.0, theme::GRID), egui::StrokeKind::Inside);
        let px = rect.left() + rect.width() * p.xy_x.clamp(0.0, 100.0) * 0.01;
        let py = rect.bottom() - rect.height() * p.xy_y.clamp(0.0, 100.0) * 0.01;
        painter.line_segment([pos2(px, rect.top()), pos2(px, rect.bottom())], Stroke::new(1.0, Color32::from_white_alpha(28)));
        painter.line_segment([pos2(rect.left(), py), pos2(rect.right(), py)], Stroke::new(1.0, Color32::from_white_alpha(28)));
        painter.circle_filled(pos2(px, py), 6.0, theme::ACCENT);
        if resp.dragged() || resp.clicked() {
            if let Some(m) = resp.interact_pointer_pos() {
                p.xy_x = ((m.x - rect.left()) / rect.width() * 100.0).clamp(0.0, 100.0);
                p.xy_y = ((rect.bottom() - m.y) / rect.height() * 100.0).clamp(0.0, 100.0);
            }
        }
        ui.vertical(|ui| {
            for row in 0..2 {
                let (label, on, t1, d1, t2, d2) = if row == 0 {
                    ("X", &mut p.xy_x_on, &mut p.xy_x_t1, &mut p.xy_x_d1, &mut p.xy_x_t2, &mut p.xy_x_d2)
                } else {
                    ("Y", &mut p.xy_y_on, &mut p.xy_y_t1, &mut p.xy_y_d1, &mut p.xy_y_t2, &mut p.xy_y_d2)
                };
                ui.horizontal(|ui| {
                    crate::theme::check_box(ui, on, label);
                    for (slot, tv, dv) in [(1, t1, d1), (2, t2, d2)] {
                        egui::ComboBox::from_id_salt(format!("stepfx_xy{row}{slot}"))
                            .width(140.0)
                            .selected_text(STEPFX_TARGET_NAMES[(*tv as usize).min(STEPFX_TARGETS - 1)])
                            .show_ui(ui, |ui| {
                                for (i, n) in STEPFX_TARGET_NAMES.iter().enumerate() {
                                    crate::theme::sel_value(ui, tv, i as u8, *n);
                                }
                            });
                        ui.add(egui::Slider::new(dv, 0.0..=100.0).suffix(" %"));
                    }
                });
            }
        });
    });
    ui.separator();
}
///
/// Il pad sinistro controlla il primo effetto XY, il destro il secondo. Il
/// trascinamento aggiorna X (orizzontale) e Y (verticale); i pulsanti FX Lock
/// e Reset hanno lo stesso comportamento del manuale: il lock congela i valori
/// correnti, il reset riporta i pad al neutro lasciando attivi i lock.
/// Corpo di Beat Breaker: pattern, sezioni, modi di editing e randomizzazione.
fn beatbreaker_body(ui: &mut egui::Ui, fx: &mut AudioFx) {
    use engine::effects::multifx::{BB_MAX_SLICES, BB_MODE_NAMES, BB_PATTERNS, BbPattern};
    const RND_NAMES: [&str; 7] = [
        "Time", "Repeat", "Cutoff", "Resonance", "Volume", "Pan", "Output Beat",
    ];
    let AudioFx::BeatBreaker { params: p, .. } = fx else { return };

    // ── Pattern e controlli globali ────────────────────────────────────────
    ui.horizontal(|ui| {
        ui.label(tx("Pattern", "Pattern"));
        for k in 0..BB_PATTERNS {
            let sel = p.pattern as usize == k;
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(format!("{}", k + 1))
                            .color(if sel { theme::ACCENT } else { theme::TEXT }),
                    )
                    .selected(sel),
                )
                .on_hover_text(p.names.get(k).cloned().unwrap_or_default())
                .clicked()
            {
                p.pattern = k as u8;
                let n = p.pat().slices.len();
                p.sel = p.sel.min(n.saturating_sub(1) as u8);
            }
        }
        let mut off = p.off;
        if crate::theme::check_box(ui, &mut off, tx("Pattern Off", "Pattern Off")).changed() {
            p.off = off;
        }
        crate::theme::menu_btn(ui, tx("Slot", "Pattern Slot Edit"), |ui| {
            ui.label(tx("Copia in:", "Copy to:"));
            for k in 0..BB_PATTERNS {
                if crate::theme::btn(ui, format!("{} — {}", k + 1, p.names[k])).clicked() {
                    let cur = p.pat().clone();
                    p.pats[k] = cur;
                }
            }
            ui.separator();
            let idx = (p.pattern as usize).min(BB_PATTERNS - 1);
            ui.label(tx("Nome dello slot", "Slot name"));
            let mut name = p.names[idx].clone();
            if ui.text_edit_singleline(&mut name).changed() {
                p.names[idx] = name;
            }
            if crate::theme::btn(ui, tx("Svuota lo slot", "Clear slot")).clicked() {
                p.pats[idx] = BbPattern::with_slices(8);
            }
        });
    });
    ui.horizontal(|ui| {
        ui.label(tx("Lunghezza", "Length"));
        let mut len = p.pat().length as f32;
        if ui
            .add(egui::DragValue::new(&mut len).range(1.0..=16.0).speed(0.1).suffix(" batt."))
            .changed()
        {
            p.pat_mut().length = len as u8;
        }
        ui.label("De-Click");
        ui.add(egui::Slider::new(&mut p.de_click, 0.0..=100.0).suffix(" %"));
        ui.label("Bypass Below");
        ui.add(
            egui::DragValue::new(&mut p.bypass_below)
                .range(20.0..=2000.0)
                .speed(2.0)
                .suffix(" Hz"),
        );
        ui.label("Mix");
        ui.add(egui::Slider::new(&mut p.mix, 0.0..=100.0).suffix(" %"));
    });
    ui.collapsing(tx("Aggancio (Snap)", "Snap"), |ui| {
        const BEAT_SNAP: [&str; 8] = [
            "Off",
            "1 battuta",
            "1/2",
            "1/4",
            "1/8",
            "1/16",
            "1/32",
            "Terzina",
        ];
        const SPEED_SNAP: [&str; 3] = ["Off", "Tempo", "Intonazione"];
        const LIN_SNAP: [&str; 4] = ["Off", "Fine", "Media", "Grossa"];
        let row = |ui: &mut egui::Ui, label: &str, v: &mut u8, names: &[&str]| {
            ui.label(label);
            egui::ComboBox::from_id_salt(label)
                .width(92.0)
                .selected_text(names[(*v as usize).min(names.len() - 1)])
                .show_ui(ui, |ui| {
                    for (k, n) in names.iter().enumerate() {
                        crate::theme::sel_value(ui, v, k as u8, *n);
                    }
                });
        };
        ui.horizontal(|ui| {
            row(ui, tx("Output Beat", "Output Beat"), &mut p.snap_out, &BEAT_SNAP);
            row(ui, tx("Input Beat", "Input Beat"), &mut p.snap_in, &BEAT_SNAP);
            row(ui, "Speed", &mut p.snap_speed, &SPEED_SNAP);
        });
        ui.horizontal(|ui| {
            row(ui, "Cutoff", &mut p.snap_cut, &LIN_SNAP);
            row(ui, "Resonance", &mut p.snap_res, &LIN_SNAP);
            row(ui, "Volume", &mut p.snap_vol, &LIN_SNAP);
            row(ui, "Pan", &mut p.snap_pan, &LIN_SNAP);
        });
    });

    // ── Modi di editing ───────────────────────────────────────────────────
    ui.horizontal(|ui| {
        ui.label(tx("Modo", "Mode"));
        for (k, n) in BB_MODE_NAMES.iter().enumerate() {
            let sel = p.mode as usize == k;
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(*n).color(if sel { theme::ACCENT } else { theme::TEXT }),
                    )
                    .selected(sel),
                )
                .clicked()
            {
                p.mode = k as u8;
            }
        }
    });

    // ── Visualizzazione delle sezioni ─────────────────────────────────────
    let mode = (p.mode as usize).min(5);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(240.0), 132.0), Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3.0, theme::PANEL_DARK);
    painter.rect_stroke(rect, 3.0, Stroke::new(1.0, theme::GRID), egui::StrokeKind::Inside);
    let pat = p.pat();
    let ns = pat.slices.len();
    let mut order: Vec<usize> = (0..ns).collect();
    order.sort_by(|&a, &b| pat.slices[a].ob.partial_cmp(&pat.slices[b].ob).unwrap_or(std::cmp::Ordering::Equal));
    for (j, &si) in order.iter().enumerate() {
        let s = pat.slices[si];
        let x0 = rect.left() + rect.width() * s.ob.clamp(0.0, 1.0);
        let x1 = order
            .get(j + 1)
            .map(|&nj| rect.left() + rect.width() * pat.slices[nj].ob.clamp(0.0, 1.0))
            .unwrap_or(rect.right());
        let (val, col) = match mode {
            0 => ((s.sp.abs() / 200.0).clamp(0.0, 1.0), theme::ACCENT),
            1 => (((s.rp as f32 - 1.0) / 7.0).clamp(0.0, 1.0), Color32::from_rgb(0x7a, 0xc8, 0x6a)),
            2 => ((s.co / 100.0).clamp(0.0, 1.0), Color32::from_rgb(0xe0, 0xa8, 0x4a)),
            3 => ((s.rq / 100.0).clamp(0.0, 1.0), Color32::from_rgb(0xc0, 0x7a, 0xe0)),
            4 => ((s.vo / 100.0).clamp(0.0, 1.0), Color32::from_rgb(0x5a, 0xc8, 0xd0)),
            _ => (((s.pa + 100.0) / 200.0).clamp(0.0, 1.0), Color32::from_rgb(0xe0, 0x7a, 0x9a)),
        };
        let top = rect.bottom() - 18.0 - val * (rect.height() - 30.0);
        let bar = Rect::from_min_max(pos2(x0 + 1.0, top), pos2((x1 - 1.0).max(x0 + 2.0), rect.bottom() - 18.0));
        let selected = p.sel as usize == si;
        painter.rect_filled(bar, 2.0, col.gamma_multiply(if selected { 0.95 } else { 0.55 }));
        if selected {
            painter.rect_stroke(bar, 2.0, Stroke::new(1.5, Color32::WHITE), egui::StrokeKind::Inside);
        }
        painter.line_segment(
            [pos2(x0, rect.top()), pos2(x0, rect.bottom())],
            Stroke::new(1.0, Color32::from_white_alpha(20)),
        );
        // Posizione di Input Beat della sezione.
        let ibx = x0 + rect.width() * s.ib.clamp(0.0, 1.0);
        painter.line_segment(
            [pos2(ibx, rect.bottom() - 16.0), pos2(ibx, rect.bottom() - 4.0)],
            Stroke::new(1.0, Color32::from_white_alpha(120)),
        );
        painter.text(
            pos2(x0 + 3.0, rect.top() + 2.0),
            Align2::LEFT_TOP,
            format!("{}", si + 1),
            FontId::proportional(9.0),
            theme::TEXT_DIM,
        );
    }
    if resp.clicked() || resp.dragged() {
        if let Some(m) = resp.interact_pointer_pos() {
            let fx_ = ((m.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            let mut pick = 0usize;
            for &si in order.iter() {
                if pat.slices[si].ob <= fx_ {
                    pick = si;
                }
            }
            p.sel = pick.min(BB_MAX_SLICES.saturating_sub(1)) as u8;
            let d = resp.drag_delta();
            let cmd = ui.input(|i| i.modifiers.command);
            let h = rect.height().max(1.0);
            let mut s = p.cur();
            match mode {
                0 => {
                    if cmd {
                        s.cv = (s.cv - d.y * 2.0).clamp(-100.0, 100.0);
                    } else {
                        s.sp = (s.sp + d.x * 2.0).clamp(-200.0, 200.0);
                        s.ib = (s.ib - d.y / h).clamp(0.0, 1.0);
                    }
                }
                1 => {
                    s.rp = ((s.rp as f32 - d.y / 18.0).round() as i32).clamp(1, 8) as u8;
                }
                2 => {
                    s.co = (s.co - d.y / h * 100.0).clamp(0.0, 100.0);
                    if cmd {
                        s.sl = (s.sl - d.x * 2.0).clamp(-100.0, 100.0);
                    }
                }
                3 => {
                    s.rq = (s.rq - d.y / h * 100.0).clamp(0.0, 100.0);
                }
                4 => {
                    s.vo = (s.vo - d.y / h * 100.0).clamp(0.0, 100.0);
                }
                _ => {
                    s.pa = (s.pa - d.y / h * 200.0).clamp(-100.0, 100.0);
                }
            }
            p.set_cur(s);
            p.snap_slice();
        }
    }

    // ── Main Editor: parametri della sezione selezionata ──────────────────
    ui.horizontal(|ui| {
        ui.label(format!("{} {}", tx("Sezione", "Slice"), p.sel + 1));
        if crate::theme::btn(ui, tx("Aggiungi", "Add")).clicked() {
            p.add_slice();
        }
        if crate::theme::btn(ui, tx("Rimuovi", "Remove")).clicked() {
            p.remove_slice();
        }
        if crate::theme::btn(ui, tx("Aggancia", "Snap")).clicked() {
            p.snap_slice();
        }
        crate::theme::menu_btn(ui, tx("Randomize", "Randomize"), |ui| {
            if crate::theme::btn(ui, tx("Applica ora", "Randomize now")).clicked() {
                p.randomize();
            }
            crate::theme::check_box(ui, &mut p.rnd_multiple, tx("Modalità multipla", "Multiple Modes"));
            for g in 0..7 {
                ui.horizontal(|ui| {
                    crate::theme::check_box(ui, &mut p.rnd_enabled[g], RND_NAMES[g]);
                    ui.add(egui::Slider::new(&mut p.rnd_prob[g], 0.0..=100.0).text(tx("Prob.", "Prob.")));
                    ui.add(egui::Slider::new(&mut p.rnd_int[g], 0.0..=100.0).text(tx("Int.", "Int.")));
                });
            }
        });
    });
    let mut s = p.cur();
    ui.horizontal(|ui| {
        ui.label(tx("Output Beat", "Output Beat"));
        let mut ob = s.ob * 100.0;
        if ui.add(egui::Slider::new(&mut ob, 0.0..=100.0).suffix(" %")).changed() {
            s.ob = ob / 100.0;
        }
        match mode {
            0 => {
                ui.label(tx("Input Beat", "Input Beat"));
                let mut ib = s.ib * 100.0;
                if ui.add(egui::Slider::new(&mut ib, 0.0..=100.0).suffix(" %")).changed() {
                    s.ib = ib / 100.0;
                }
                ui.label("Speed");
                ui.add(egui::Slider::new(&mut s.sp, -200.0..=200.0).suffix(" %"));
                ui.label("Curve");
                ui.add(egui::Slider::new(&mut s.cv, -100.0..=100.0));
            }
            1 => {
                ui.label("Repeat");
                ui.add(egui::Slider::new(&mut s.rp, 1..=8));
            }
            2 => {
                crate::theme::check_box(ui, &mut s.hp, tx("Passa-alto", "Highpass"));
                ui.label("Cutoff");
                ui.add(egui::Slider::new(&mut s.co, 0.0..=100.0).suffix(" %"));
                ui.label("Slope");
                ui.add(egui::Slider::new(&mut s.sl, -100.0..=100.0));
                ui.label("Curve");
                ui.add(egui::Slider::new(&mut s.cc, -100.0..=100.0));
                ui.label("Resonance");
                ui.add(egui::Slider::new(&mut s.rq, 0.0..=100.0).suffix(" %"));
            }
            3 => {
                ui.label("Resonance");
                ui.add(egui::Slider::new(&mut s.rq, 0.0..=100.0).suffix(" %"));
            }
            4 => {
                ui.label("Volume");
                ui.add(egui::Slider::new(&mut s.vo, 0.0..=100.0).suffix(" %"));
                ui.label("Slope");
                ui.add(egui::Slider::new(&mut s.vs, -100.0..=100.0));
                ui.label("Curve");
                ui.add(egui::Slider::new(&mut s.vc, -100.0..=100.0));
            }
            _ => {
                ui.label("Pan");
                ui.add(egui::Slider::new(&mut s.pa, -100.0..=100.0));
                ui.label("Slope");
                ui.add(egui::Slider::new(&mut s.ps, -100.0..=100.0));
                ui.label("Curve");
                ui.add(egui::Slider::new(&mut s.pc, -100.0..=100.0));
            }
        }
    });
    p.set_cur(s);
    ui.separator();
}

/// Corpo del Mastering Assistant: controlli e grafici di analisi (spettro,
/// curva EQ composita, loudness e correlazione).
fn mastering_body(ui: &mut egui::Ui, fx: &mut AudioFx, ti: usize, si: usize) {
    use engine::effects::multifx::MASTERING_CURVE_PTS;
    let AudioFx::MasteringAssistant { params: p, .. } = fx else { return };
    ui.horizontal(|ui| {
        ui.label(tx("Carattere", "Character"));
        let names = [
            tx("Pulito", "Clean"),
            tx("Valvola", "Valve"),
            tx("Punch", "Punch"),
            tx("Trasparente", "Transparent"),
        ];
        for (k, n) in names.iter().enumerate() {
            if crate::theme::sel_label(ui, p.character as usize == k, *n).clicked() {
                p.character = k as u8;
            }
        }
        ui.separator();
        ui.label("Auto EQ");
        ui.add(egui::Slider::new(&mut p.auto_eq, 0.0..=100.0).suffix(" %"));
        ui.label("Loudness");
        ui.add(egui::Slider::new(&mut p.loudness, 0.0..=10.0));
        ui.label("Width");
        ui.add(egui::Slider::new(&mut p.width, 0.0..=200.0).suffix(" %"));
    });
    ui.horizontal(|ui| {
        crate::theme::check_box(ui, &mut p.bypass, "Bypass");
        crate::theme::check_box(ui, &mut p.excite, "Excite");
        crate::theme::check_box(ui, &mut p.loudness_comp, tx("Compensazione loudness", "Loudness Compensation"));
        crate::theme::check_box(ui, &mut p.custom_eq, tx("EQ personalizzato", "Custom EQ"));
        if p.custom_eq {
            ui.label("Low");
            ui.add(egui::DragValue::new(&mut p.low_freq).range(20.0..=200.0).speed(1.0).suffix(" Hz"));
            ui.add(egui::Slider::new(&mut p.low_gain, -6.0..=6.0).suffix(" dB"));
            ui.label("Mid");
            ui.add(egui::DragValue::new(&mut p.mid_freq).range(200.0..=8000.0).speed(5.0).suffix(" Hz"));
            ui.add(egui::Slider::new(&mut p.mid_gain, -6.0..=6.0).suffix(" dB"));
            ui.label("High");
            ui.add(egui::DragValue::new(&mut p.high_freq).range(8000.0..=20000.0).speed(10.0).suffix(" Hz"));
            ui.add(egui::Slider::new(&mut p.high_gain, -6.0..=6.0).suffix(" dB"));
        }
    });
    ui.separator();

    // ── Spettro + curva EQ composita ──────────────────────────────────────
    let spec = audiofx::fx_spec(ti, si);
    let curve = audiofx::fx_curve(ti, si);
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width().max(320.0), 190.0),
        Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3.0, theme::PANEL_DARK);
    painter.rect_stroke(rect, 3.0, Stroke::new(1.0, theme::GRID), egui::StrokeKind::Inside);
    let fx_of = |hz: f32| -> f32 {
        ((hz.max(20.0) / 20.0).ln() / 1000f32.ln()).clamp(0.0, 1.0)
    };
    // Griglia: linee di frequenza e di livello.
    for hz in [20.0f32, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0, 20000.0] {
        let x = rect.left() + rect.width() * fx_of(hz);
        painter.line_segment(
            [pos2(x, rect.top()), pos2(x, rect.bottom())],
            Stroke::new(1.0, Color32::from_white_alpha(14)),
        );
        if hz >= 100.0 {
            let lbl = if hz >= 1000.0 {
                format!("{:.0}k", hz / 1000.0)
            } else {
                format!("{hz:.0}")
            };
            painter.text(
                pos2(x + 2.0, rect.bottom() - 2.0),
                Align2::LEFT_BOTTOM,
                lbl,
                FontId::proportional(8.0),
                theme::TEXT_DIM,
            );
        }
    }
    for db in [0.0f32, -12.0, -24.0, -36.0, -48.0, -60.0] {
        let y = rect.bottom() - rect.height() * ((db + 60.0) / 60.0);
        painter.line_segment(
            [pos2(rect.left(), y), pos2(rect.right(), y)],
            Stroke::new(1.0, Color32::from_white_alpha(12)),
        );
    }
    // Barre dello spettro (valori in dB).
    let bw = rect.width() / 32.0;
    for (k, db) in spec.iter().enumerate() {
        let f = 40.0 * (20000.0f32 / 40.0).powf(k as f32 / 31.0);
        let x = rect.left() + rect.width() * fx_of(f);
        let h = rect.height() * (((db.clamp(-60.0, 0.0)) + 60.0) / 60.0);
        let col = if *db > -12.0 {
            theme::CYCLE
        } else if *db > -36.0 {
            theme::ACCENT
        } else {
            Color32::from_rgb(0x3a, 0x6a, 0x9a)
        };
        painter.rect_filled(
            Rect::from_min_max(pos2(x, rect.bottom() - h), pos2(x + bw * 0.72, rect.bottom())),
            1.0,
            col.gamma_multiply(0.75),
        );
    }
    // Curva EQ composita (dB, scala ±18 dB attorno al centro).
    let mut prev: Option<egui::Pos2> = None;
    for (i, db) in curve.iter().enumerate().take(MASTERING_CURVE_PTS) {
        let f = 20.0 * 1000f32.powf(i as f32 / (MASTERING_CURVE_PTS - 1) as f32);
        let x = rect.left() + rect.width() * fx_of(f);
        let y = rect.center().y - (db.clamp(-18.0, 18.0) / 18.0) * (rect.height() * 0.45);
        let pt = pos2(x, y);
        if let Some(q) = prev {
            painter.line_segment([q, pt], Stroke::new(1.8, theme::PLAYHEAD));
        }
        prev = Some(pt);
    }
    painter.text(
        pos2(rect.left() + 4.0, rect.top() + 2.0),
        Align2::LEFT_TOP,
        tx("Spettro e curva EQ", "Spectrum and EQ curve"),
        FontId::proportional(9.0),
        theme::TEXT_DIM,
    );

    // ── Loudness (momentanea, breve, integrata) ───────────────────────────
    let lufs_m = audiofx::fx_read(ti, si, R_LUFS_M);
    let lufs_s = audiofx::fx_read(ti, si, R_LUFS_S);
    let lufs_i = audiofx::fx_read(ti, si, R_LUFS_I);
    let (lr, _) = ui.allocate_exact_size(
        vec2(ui.available_width().max(320.0), 62.0),
        Sense::hover(),
    );
    let lp = ui.painter_at(lr);
    lp.rect_filled(lr, 3.0, theme::PANEL_DARK);
    for (row, (lbl, v)) in [("M", lufs_m), ("S", lufs_s), ("I", lufs_i)].iter().enumerate() {
        let y = lr.top() + 6.0 + row as f32 * 18.0;
        lp.text(
            pos2(lr.left() + 4.0, y + 6.0),
            Align2::LEFT_CENTER,
            *lbl,
            FontId::monospace(9.0),
            theme::TEXT_DIM,
        );
        let x0 = lr.left() + 20.0;
        let w = lr.width() - 84.0;
        lp.rect_filled(
            Rect::from_min_max(pos2(x0, y), pos2(x0 + w, y + 12.0)),
            2.0,
            theme::PANEL,
        );
        let frac = ((v + 60.0) / 60.0).clamp(0.0, 1.0);
        let col = if *v > -9.0 {
            theme::CYCLE
        } else if *v > -20.0 {
            Color32::from_rgb(0x6a, 0xc8, 0x7a)
        } else {
            theme::ACCENT
        };
        lp.rect_filled(
            Rect::from_min_max(pos2(x0, y), pos2(x0 + w * frac, y + 12.0)),
            2.0,
            col.gamma_multiply(0.8),
        );
        // Riferimento −14 LUFS.
        let tx14 = x0 + w * ((-14.0 + 60.0) / 60.0);
        lp.line_segment(
            [pos2(tx14, y - 1.0), pos2(tx14, y + 13.0)],
            Stroke::new(1.0, Color32::from_white_alpha(90)),
        );
        lp.text(
            pos2(lr.right() - 2.0, y + 6.0),
            Align2::RIGHT_CENTER,
            format!("{v:.1} LUFS"),
            FontId::monospace(9.0),
            theme::TEXT,
        );
    }

    // ── Correlazione ──────────────────────────────────────────────────────
    let corr = audiofx::fx_read(ti, si, R_CORR).clamp(-1.0, 1.0);
    let (cr, _) = ui.allocate_exact_size(
        vec2(ui.available_width().max(320.0), 30.0),
        Sense::hover(),
    );
    let cp = ui.painter_at(cr);
    cp.rect_filled(cr, 3.0, theme::PANEL_DARK);
    let cx0 = cr.left() + 8.0;
    let cw = cr.width() - 16.0;
    let cy = cr.center().y;
    cp.line_segment(
        [pos2(cx0, cy), pos2(cx0 + cw, cy)],
        Stroke::new(3.0, theme::PANEL),
    );
    let cxp = cx0 + cw * (corr * 0.5 + 0.5);
    cp.line_segment(
        [pos2(cx0 + cw * 0.5, cy), pos2(cxp, cy)],
        Stroke::new(3.0, if corr < 0.0 { theme::MUTE } else { theme::ACCENT }),
    );
    cp.circle_filled(pos2(cxp, cy), 4.0, theme::PLAYHEAD);
    cp.text(
        pos2(cx0 + 2.0, cr.top() + 1.0),
        Align2::LEFT_TOP,
        "−1",
        FontId::monospace(8.0),
        theme::TEXT_DIM,
    );
    cp.text(
        pos2(cx0 + cw - 2.0, cr.top() + 1.0),
        Align2::RIGHT_TOP,
        "+1",
        FontId::monospace(8.0),
        theme::TEXT_DIM,
    );
    cp.text(
        pos2(cx0 + cw * 0.5, cr.top() + 1.0),
        Align2::CENTER_TOP,
        tx("Correlazione", "Correlation"),
        FontId::proportional(8.0),
        theme::TEXT_DIM,
    );
    ui.separator();
}

/// Corpo di Remix FX: i due pad XY con FX Lock e Reset.
fn remix_body(ui: &mut egui::Ui, fx: &mut AudioFx) {
    let AudioFx::RemixFx { params: p, .. } = fx else { return };
    ui.horizontal(|ui| {
        let mut drag: Option<(bool, f32, f32)> = None;
        for (which, title, x, y) in [
            (false, tx("XY sinistro", "Left XY"), p.pad_l_x, p.pad_l_y),
            (true, tx("XY destro", "Right XY"), p.pad_r_x, p.pad_r_y),
        ] {
            ui.vertical(|ui| {
                ui.label(RichText::new(title).size(10.5).color(theme::TEXT_DIM));
                let (rect, resp) = ui.allocate_exact_size(vec2(150.0, 150.0), Sense::click_and_drag());
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 4.0, theme::PANEL_DARK);
                painter.rect_stroke(rect, 4.0, Stroke::new(1.0, theme::GRID), egui::StrokeKind::Inside);
                // Rete di riferimento.
                for k in 1..4 {
                    let fx_ = rect.left() + rect.width() * k as f32 / 4.0;
                    let fy = rect.top() + rect.height() * k as f32 / 4.0;
                    painter.line_segment(
                        [pos2(fx_, rect.top()), pos2(fx_, rect.bottom())],
                        Stroke::new(1.0, Color32::from_white_alpha(10)),
                    );
                    painter.line_segment(
                        [pos2(rect.left(), fy), pos2(rect.right(), fy)],
                        Stroke::new(1.0, Color32::from_white_alpha(10)),
                    );
                }
                let px = rect.left() + rect.width() * (x.clamp(0.0, 100.0) * 0.01);
                let py = rect.bottom() - rect.height() * (y.clamp(0.0, 100.0) * 0.01);
                painter.line_segment([pos2(px, rect.top()), pos2(px, rect.bottom())], Stroke::new(1.0, Color32::from_white_alpha(28)));
                painter.line_segment([pos2(rect.left(), py), pos2(rect.right(), py)], Stroke::new(1.0, Color32::from_white_alpha(28)));
                painter.circle_filled(pos2(px, py), 6.0, theme::ACCENT);
                painter.circle_stroke(pos2(px, py), 6.0, Stroke::new(1.0, Color32::BLACK));
                if resp.dragged() || resp.clicked() {
                    if let Some(m) = resp.interact_pointer_pos() {
                        let nx = ((m.x - rect.left()) / rect.width() * 100.0).clamp(0.0, 100.0);
                        let ny = ((rect.bottom() - m.y) / rect.height() * 100.0).clamp(0.0, 100.0);
                        drag = Some((which, nx, ny));
                    }
                }
            });
        }
        if let Some((which, nx, ny)) = drag {
            if which {
                p.pad_r_x = nx;
                p.pad_r_y = ny;
            } else {
                p.pad_l_x = nx;
                p.pad_l_y = ny;
            }
            // Muovere un pad riattiva gli effetti dopo un Reset.
            p.reset = false;
        }
    });
    ui.horizontal(|ui| {
        let lock = p.fx_lock;
        if ui
            .add(egui::Button::new(RichText::new(tx("FX Lock", "FX Lock")).color(if lock { theme::ACCENT } else { theme::TEXT })).selected(lock))
            .on_hover_text(tx(
                "Congela i valori X/Y correnti quando il puntatore lascia il pad",
                "Freezes the current X and Y values when the pointer is removed from the pad",
            ))
            .clicked()
        {
            p.fx_lock = !lock;
        }
        if ui
            .button(tx("Reset", "Reset"))
            .on_hover_text(tx(
                "Ferma subito gli effetti dei pad XY; i lock restano attivi",
                "Immediately halts all XY pad effects; active locks remain",
            ))
            .clicked()
        {
            p.reset = true;
            p.pad_l_x = 100.0;
            p.pad_l_y = 0.0;
            p.pad_r_x = 100.0;
            p.pad_r_y = 0.0;
        }
    });
    ui.separator();
}

// ── EQ vintage ──────────────────────────────────────────────────────────────

/// Casella di controllo su un parametro f32 (0/1) della tabella.
fn f32_check(ui: &mut egui::Ui, v: &mut f32) {
    let mut on = *v >= 0.5;
    if crate::theme::check_box(ui, &mut on, "").changed() {
        *v = on as u8 as f32;
    }
}

fn hz_value(ui: &mut egui::Ui, v: &mut f32, min: f32, max: f32) {
    ui.add(
        egui::DragValue::new(v)
            .range(min..=max)
            .speed((max - min) * 0.002)
            .suffix(" Hz")
            .max_decimals(0),
    );
}

/// Corpo dell'EQ vintage: selettore del modello e controlli specifici.
fn vintage_body(ui: &mut egui::Ui, fx: &mut AudioFx) {
    let AudioFx::VintageEq {
        model, drive_db, out_model, linear_phase, volume_db,
        c_eq_on, c_lowcut_on, c_lowcut_hz, c_low_on, c_low_gain, c_low_hz,
        c_mid_on, c_mid_gain, c_mid_hz, c_high_on, c_high_gain,
        g_eq_on, g_tune, g_bands,
        t_up_on, t_low_boost, t_low_atten, t_low_hz, t_high_boost, t_high_bw, t_high_hz,
        t_high_atten, t_atten_sel_hz, t_low_on, t_llow_hz, t_low_peak, t_dip_hz, t_dip,
        t_lhigh_hz, t_high_peak, ..
    } = fx else { return };

    // Il modello è il plug-in stesso (Vintage Console/Graphic/Tube EQ): niente selettore.
    let _ = &model;
    egui::Grid::new("vintcommon").num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
        ui.label("Drive");
        ui.add(egui::DragValue::new(drive_db).range(0.0..=24.0).speed(0.1).suffix(" dB").max_decimals(1));
        ui.label(tx("Stadio uscita", "Output Model"));
        // nomi del manuale: Smooth (Console EQ), Punchy (Graphic EQ), Silky (Tube EQ), Off
        let outs = ["Smooth (Console EQ)", "Punchy (Graphic EQ)", "Silky (Tube EQ)", "Off"];
        egui::ComboBox::from_id_salt("vintout")
            .width(100.0)
            .selected_text(outs[(*out_model as usize).min(3)])
            .show_ui(ui, |ui| {
                for (k, n) in outs.iter().enumerate() {
                    crate::theme::sel_value(ui, out_model, k as u8, *n);
                }
            });
        ui.end_row();
        ui.label(tx("Fase lineare", "Linear Phase"));
        crate::theme::check_box(ui, linear_phase, "");
        ui.label(tx("Volume", "Volume"));
        ui.add(egui::DragValue::new(volume_db).range(-25.0..=25.0).speed(0.1).suffix(" dB").max_decimals(1));
        ui.end_row();
    });
    ui.separator();

    match *model {
        1 => {
            // ── Graphic: 10 bande con Q proporzionale e accordatura. ──
            ui.horizontal(|ui| {
                f32_check(ui, g_eq_on);
                ui.label(tx("Circuito attivo", "EQ In/Out"));
                ui.add_space(12.0);
                ui.label(tx("Accordatura", "Tune"));
                ui.add(egui::DragValue::new(g_tune).range(-12.0..=12.0).speed(0.1).suffix(" st").max_decimals(1));
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                const LABELS: [&str; 10] = ["31", "63", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
                for k in 0..10 {
                    ui.vertical(|ui| {
                        ui.add_sized(
                            [16.0, 110.0],
                            egui::Slider::new(&mut g_bands[k], -12.0..=12.0).vertical().show_value(false),
                        );
                        ui.label(RichText::new(LABELS[k]).size(9.0).color(theme::TEXT_DIM));
                    });
                }
            });
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, tx("Azzera bande", "Reset bands")).clicked() {
                    g_bands.fill(0.0);
                }
            });
        }
        2 => {
            // ── Tube: sezione alta (unità superiore) e bassa (unità inferiore). ──
            ui.horizontal(|ui| {
                f32_check(ui, t_up_on);
                ui.label(RichText::new(tx("Sezione alta", "Upper unit")).strong());
            });
            egui::Grid::new("vinttubeup").num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label(tx("Boost bassi", "Low Boost"));
                ui.add(egui::DragValue::new(t_low_boost).range(0.0..=13.5).speed(0.1).suffix(" dB").max_decimals(1));
                ui.label(tx("Attenua bassi", "Low Atten"));
                ui.add(egui::DragValue::new(t_low_atten).range(0.0..=17.5).speed(0.1).suffix(" dB").max_decimals(1));
                ui.end_row();
                ui.label(tx("Freq. bassi", "Low Freq"));
                hz_value(ui, t_low_hz, 20.0, 100.0);
                ui.label(tx("Boost alti", "High Boost"));
                ui.add(egui::DragValue::new(t_high_boost).range(0.0..=18.0).speed(0.1).suffix(" dB").max_decimals(1));
                ui.end_row();
                ui.label(tx("Larghezza alti", "High Bandwidth"));
                ui.add(egui::DragValue::new(t_high_bw).range(0.0..=1.0).speed(0.01).max_decimals(2));
                ui.label(tx("Freq. alti", "High Freq"));
                hz_value(ui, t_high_hz, 1000.0, 16000.0);
                ui.end_row();
                ui.label(tx("Attenua alti", "High Atten"));
                ui.add(egui::DragValue::new(t_high_atten).range(0.0..=16.0).speed(0.1).suffix(" dB").max_decimals(1));
                ui.label(tx("Freq. shelf alti", "High Atten Sel"));
                hz_value(ui, t_atten_sel_hz, 5000.0, 20000.0);
                ui.end_row();
            });
            ui.separator();
            ui.horizontal(|ui| {
                f32_check(ui, t_low_on);
                ui.label(RichText::new(tx("Sezione bassa", "Lower unit")).strong());
            });
            egui::Grid::new("vinttubelo").num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label(tx("Freq. bassi", "Low Freq"));
                hz_value(ui, t_llow_hz, 200.0, 1000.0);
                ui.label(tx("Picco bassi", "Low Peak"));
                ui.add(egui::DragValue::new(t_low_peak).range(0.0..=10.0).speed(0.1).suffix(" dB").max_decimals(1));
                ui.end_row();
                ui.label(tx("Freq. dip", "Dip Freq"));
                hz_value(ui, t_dip_hz, 200.0, 5000.0);
                ui.label("Dip");
                ui.add(egui::DragValue::new(t_dip).range(0.0..=10.0).speed(0.1).suffix(" dB").max_decimals(1));
                ui.end_row();
                ui.label(tx("Freq. alti", "High Freq"));
                hz_value(ui, t_lhigh_hz, 1500.0, 5000.0);
                ui.label(tx("Picco alti", "High Peak"));
                ui.add(egui::DragValue::new(t_high_peak).range(0.0..=8.0).speed(0.1).suffix(" dB").max_decimals(1));
                ui.end_row();
            });
        }
        _ => {
            // ── Console: taglio bassi, shelf bassi, campana medi, shelf alti fissi. ──
            ui.horizontal(|ui| {
                f32_check(ui, c_eq_on);
                ui.label(tx("Circuito attivo", "EQ In/Out"));
            });
            egui::Grid::new("vintconsole").num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label("");
                ui.label(RichText::new(tx("Sezione", "Section")).size(9.5).color(theme::TEXT_DIM));
                ui.label(RichText::new(tx("Guadagno", "Gain")).size(9.5).color(theme::TEXT_DIM));
                ui.label(RichText::new(tx("Frequenza", "Frequency")).size(9.5).color(theme::TEXT_DIM));
                ui.end_row();
                crate::theme::check_box(ui, c_lowcut_on, "");
                ui.label(tx("Taglio bassi", "Low Cut"));
                ui.label(RichText::new("18 dB/ott").size(9.0).color(theme::TEXT_DIM));
                hz_value(ui, c_lowcut_hz, 50.0, 300.0);
                ui.end_row();
                f32_check(ui, c_low_on);
                ui.label(tx("Bassi", "Low"));
                ui.add(egui::DragValue::new(c_low_gain).range(-16.0..=16.0).speed(0.1).suffix(" dB").max_decimals(1));
                hz_value(ui, c_low_hz, 35.0, 220.0);
                ui.end_row();
                f32_check(ui, c_mid_on);
                ui.label(tx("Medi", "Mid"));
                ui.add(egui::DragValue::new(c_mid_gain).range(-18.0..=18.0).speed(0.1).suffix(" dB").max_decimals(1));
                hz_value(ui, c_mid_hz, 360.0, 7200.0);
                ui.end_row();
                f32_check(ui, c_high_on);
                ui.label(tx("Alti", "High"));
                ui.add(egui::DragValue::new(c_high_gain).range(-16.0..=16.0).speed(0.1).suffix(" dB").max_decimals(1));
                ui.label(RichText::new("12 kHz").size(9.5).color(theme::TEXT_DIM));
                ui.end_row();
            });
        }
    }
}

// ── EQ a canale / fase lineare ──────────────────────────────────────────────

fn eq_body(ui: &mut egui::Ui, eq: &mut engine::chaneq::ChannelEq) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 180.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 3.0, theme::LCD_BG);
    for f in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0] {
        let x = rect.left() + chaneq::freq_norm(f) * rect.width();
        p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, theme::GRID));
        p.text(pos2(x + 2.0, rect.bottom() - 10.0), Align2::LEFT_CENTER, if f >= 1000.0 { format!("{}k", f / 1000.0) } else { format!("{f}") }, FontId::proportional(9.0), theme::TEXT_DIM);
    }
    for db in [-12.0f32, 0.0, 12.0] {
        let y = rect.center().y - db / 24.0 * rect.height() * 0.45;
        p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0, if db == 0.0 { theme::GRID_BAR } else { theme::GRID }));
    }
    for (k, b) in eq.bands.iter().enumerate() {
        if !b.on {
            continue;
        }
        let single = engine::chaneq::ChannelEq { bands: vec![b.clone()], master_db: 0.0, ..Default::default() };
        p.add(egui::Shape::line(crate::chaneqwin::curve(rect, &single, 24.0, 96), Stroke::new(1.0, crate::chaneqwin::band_color(k).gamma_multiply(0.5))));
    }
    p.add(egui::Shape::line(crate::chaneqwin::curve(rect, eq, 24.0, 160), Stroke::new(2.0, Color32::WHITE)));
    for k in 0..eq.bands.len() {
        let b = eq.bands[k].clone();
        let x = rect.left() + chaneq::freq_norm(b.freq) * rect.width();
        let y = if chaneq::is_cut(b.kind) { rect.center().y } else { rect.center().y - b.gain.clamp(-24.0, 24.0) / 24.0 * rect.height() * 0.45 };
        let pt = Rect::from_center_size(pos2(x, y), vec2(12.0, 12.0));
        let r = ui.interact(pt, ui.scope_id().with(("sfxeqpt", k)), Sense::drag());
        p.circle_filled(pt.center(), 5.0, if b.on { crate::chaneqwin::band_color(k) } else { Color32::DARK_GRAY });
        if r.dragged() {
            let d = r.drag_delta();
            let bm = &mut eq.bands[k];
            bm.freq = chaneq::norm_freq(chaneq::freq_norm(bm.freq) + d.x / rect.width());
            if !chaneq::is_cut(bm.kind) {
                bm.gain = (bm.gain - d.y / (rect.height() * 0.45) * 24.0).clamp(-24.0, 24.0);
            }
            bm.on = true;
        }
    }
    egui::Grid::new("sfxeqgrid").num_columns(9).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label("");
        for k in 0..8 {
            ui.label(RichText::new(format!("{}", k + 1)).color(crate::chaneqwin::band_color(k)).strong());
        }
        ui.end_row();
        ui.label(tx("Attiva", "On"));
        for b in eq.bands.iter_mut() {
            crate::theme::check_box(ui, &mut b.on, "");
        }
        ui.end_row();
        ui.label(tx("Frequenza", "Frequency"));
        for b in eq.bands.iter_mut() {
            ui.add(egui::DragValue::new(&mut b.freq).range(20.0..=20000.0).speed(5.0).suffix(" Hz").max_decimals(0));
        }
        ui.end_row();
        ui.label(tx("Guadagno/Pendenza", "Gain/Slope"));
        for (k, b) in eq.bands.iter_mut().enumerate() {
            if chaneq::is_cut(b.kind) {
                egui::ComboBox::from_id_salt(("sfxeqs", k)).width(72.0).selected_text(format!("{:.0} dB/Oct", b.gain)).show_ui(ui, |ui| {
                    for s in chaneq::SLOPES {
                        crate::theme::sel_value(ui, &mut b.gain, s, format!("{s:.0} dB/Oct"));
                    }
                });
            } else {
                ui.add(egui::DragValue::new(&mut b.gain).range(-24.0..=24.0).speed(0.1).suffix(" dB").max_decimals(1));
            }
        }
        ui.end_row();
        ui.label("Q");
        for b in eq.bands.iter_mut() {
            ui.add(egui::DragValue::new(&mut b.q).range(0.1..=100.0).speed(0.01).max_decimals(2));
        }
        ui.end_row();
    });
    ui.horizontal(|ui| {
        ui.label(tx("Guadagno generale", "Master Gain"));
        ui.add(egui::DragValue::new(&mut eq.master_db).range(-24.0..=24.0).speed(0.1).suffix(" dB").max_decimals(1));
    });
}

// ── Match EQ ────────────────────────────────────────────────────────────────

/// Appunti condivisi delle curve del Match EQ (come il Clipboard di Logic).
fn match_clip() -> &'static std::sync::Mutex<Option<[f32; 8]>> {
    static CLIP: std::sync::Mutex<Option<[f32; 8]>> = std::sync::Mutex::new(None);
    &CLIP
}

#[allow(clippy::too_many_arguments)]
fn match_body(
    ui: &mut egui::Ui,
    ti: usize,
    si: usize,
    freqs: &mut [f32; 8],
    gains: &mut [f32; 8],
    learn: &mut u8,
    smoothing: &mut f32,
    trim_db: &mut f32,
    match_on: &mut bool,
    apply: &mut f32,
    phase: &mut u8,
    ease_in_on: &mut bool,
    ease_in_lo: &mut f32,
    ease_in_hi: &mut f32,
    ease_out_on: &mut bool,
    ease_out_lo: &mut f32,
    ease_out_hi: &mut f32,
    limit_boost_on: &mut bool,
    limit_boost_db: &mut f32,
    limit_cut_on: &mut bool,
    limit_cut_db: &mut f32,
    learn_src: &mut [f32; 8],
    learn_ref: &mut [f32; 8],
) {
    // Durante l'apprendimento il profilo misurato viene copiato nel modello
    // dell'effetto, così finisce nel progetto.
    if *learn > 0 {
        let (s, r) = audiofx::fx_learn(ti, si);
        *learn_src = s;
        *learn_ref = r;
    }
    ui.horizontal(|ui| {
        ui.label(tx("Apprendimento", "Learn"));
        for (k, l) in [(0u8, tx("Spento", "Off")), (1, tx("Sorgente", "Source")), (2, tx("Riferimento", "Reference"))] {
            crate::theme::sel_value(ui, learn, k, l);
        }
        ui.separator();
        crate::theme::check_box(ui, match_on, tx("Match", "Match"));
        ui.label(tx("Applica", "Apply"));
        ui.add(egui::DragValue::new(apply).range(-100.0..=200.0).speed(1.0).suffix(" %").max_decimals(0));
        ui.label(tx("Fase", "Phase"));
        let phases = [tx("Minima", "Minimal"), tx("Lineare", "Linear"), tx("Minima a latenza zero", "Minimal, Zero Latency")];
        egui::ComboBox::from_id_salt("matchphase")
            .width(150.0)
            .selected_text(phases[(*phase as usize).min(2)])
            .show_ui(ui, |ui| {
                for (k, l) in phases.iter().enumerate() {
                    crate::theme::sel_value(ui, phase, k as u8, *l);
                }
            });
        ui.separator();
        ui.label(tx("Smussatura", "Smoothing"));
        ui.add(egui::DragValue::new(smoothing).range(0.0..=1.0).speed(0.01).max_decimals(2));
        ui.label(tx("Trim", "Trim"));
        ui.add(egui::DragValue::new(trim_db).range(-12.0..=12.0).speed(0.1).suffix(" dB").max_decimals(1));
    });
    ui.horizontal(|ui| {
        crate::theme::check_box(ui, ease_in_on, tx("Ease-In", "Ease-In"));
        ui.add(egui::DragValue::new(ease_in_lo).range(20.0..=2000.0).speed(1.0).suffix(" Hz").max_decimals(0));
        ui.label("–");
        ui.add(egui::DragValue::new(ease_in_hi).range(20.0..=2000.0).speed(1.0).suffix(" Hz").max_decimals(0));
        ui.separator();
        crate::theme::check_box(ui, ease_out_on, tx("Ease-Out", "Ease-Out"));
        ui.add(egui::DragValue::new(ease_out_lo).range(1000.0..=20000.0).speed(10.0).suffix(" Hz").max_decimals(0));
        ui.label("–");
        ui.add(egui::DragValue::new(ease_out_hi).range(1000.0..=20000.0).speed(10.0).suffix(" Hz").max_decimals(0));
        ui.separator();
        crate::theme::check_box(ui, limit_boost_on, tx("Limite boost", "Limit Boost"));
        ui.add(egui::DragValue::new(limit_boost_db).range(0.0..=24.0).speed(0.1).suffix(" dB").max_decimals(1));
        crate::theme::check_box(ui, limit_cut_on, tx("Limite taglio", "Limit Cut"));
        ui.add(egui::DragValue::new(limit_cut_db).range(0.0..=24.0).speed(0.1).suffix(" dB").max_decimals(1));
        ui.separator();
        crate::theme::menu_btn(ui, tx("Azioni", "Action"), |ui| {
            for (src, clear, copy, paste) in [
                (0usize, tx("Azzera sorgente", "Clear Current"), tx("Copia sorgente", "Copy Current"), tx("Incolla sorgente", "Paste Current")),
                (1, tx("Azzera riferimento", "Clear Reference"), tx("Copia riferimento", "Copy Reference"), tx("Incolla riferimento", "Paste Reference")),
            ] {
                if crate::theme::btn(ui, clear).clicked() {
                    audiofx::fx_learn_clear(ti, si, src);
                    if src == 0 {
                        *learn_src = [-96.0; 8];
                    } else {
                        *learn_ref = [-96.0; 8];
                    }
                    ui.close();
                }
                if crate::theme::btn(ui, copy).clicked() {
                    let (s, r) = audiofx::fx_learn(ti, si);
                    *match_clip().lock().unwrap() = Some(if src == 0 { s } else { r });
                    if src == 0 {
                        *learn_src = s;
                    } else {
                        *learn_ref = r;
                    }
                    ui.close();
                }
                if crate::theme::btn(ui, paste).clicked() {
                    if let Some(c) = *match_clip().lock().unwrap() {
                        for k in 0..8 {
                            audiofx::fx_learn_set(ti, si, src, k, c[k]);
                        }
                        if src == 0 {
                            *learn_src = c;
                        } else {
                            *learn_ref = c;
                        }
                    }
                    ui.close();
                }
                ui.separator();
            }
        });
    });
    let (src, rfr) = (*learn_src, *learn_ref);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 160.0), Sense::click());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 3.0, theme::LCD_BG);
    let pt_of = |band: usize, v: f32| pos2(rect.left() + chaneq::freq_norm(freqs[band]) * rect.width(), rect.center().y - v / 12.0 * rect.height() * 0.45);
    // Curve apprese: sorgente (scuro) e riferimento (chiaro).
    let non_empty = |a: &[f32; 8]| a.iter().any(|v| v.abs() > 0.01 && *v > -60.0);
    if non_empty(&src) {
        p.add(egui::Shape::line((0..8).map(|b| pt_of(b, src[b].clamp(-12.0, 12.0))).collect(), Stroke::new(1.0, Color32::from_gray(110))));
    }
    if non_empty(&rfr) {
        p.add(egui::Shape::line((0..8).map(|b| pt_of(b, rfr[b].clamp(-12.0, 12.0))).collect(), Stroke::new(1.0, Color32::from_gray(160))));
    }
    for db in [-6.0f32, 0.0, 6.0] {
        let y = rect.center().y - db / 12.0 * rect.height() * 0.45;
        p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0, if db == 0.0 { theme::GRID_BAR } else { theme::GRID }));
    }
    // Linee dei limiti di boost/taglio.
    for (on, db, col) in [
        (*limit_boost_on, *limit_boost_db, Color32::from_rgb(0xd0, 0xa0, 0x3a)),
        (*limit_cut_on, -*limit_cut_db, Color32::from_rgb(0xd0, 0x5a, 0x4a)),
    ] {
        if on {
            let y = rect.center().y - db / 12.0 * rect.height() * 0.45;
            p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0, col));
        }
    }
    // Confini delle aree Ease-In / Ease-Out.
    for (on, f, col) in [
        (*ease_in_on, *ease_in_lo, Color32::from_gray(90)),
        (*ease_in_on, *ease_in_hi, Color32::from_gray(90)),
        (*ease_out_on, *ease_out_lo, Color32::from_gray(90)),
        (*ease_out_on, *ease_out_hi, Color32::from_gray(90)),
    ] {
        if on {
            let x = rect.left() + chaneq::freq_norm(f) * rect.width();
            p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, col));
        }
    }
    // Curva delle correzioni.
    let curve_col = if *match_on { Color32::WHITE } else { Color32::from_gray(110) };
    p.add(egui::Shape::line((0..8).map(|b| pt_of(b, gains[b])).collect(), Stroke::new(2.0, curve_col)));
    for b in 0..8 {
        let pt = Rect::from_center_size(pt_of(b, gains[b]), vec2(12.0, 12.0));
        let r = ui.interact(pt, ui.scope_id().with(("sfxmatch", b)), Sense::drag());
        p.circle_filled(pt.center(), 5.0, Color32::from_rgb(0x6c, 0xc8, 0xe8));
        if r.dragged() {
            let d = r.drag_delta();
            gains[b] = (gains[b] - d.y / (rect.height() * 0.45) * 12.0).clamp(-12.0, 12.0);
        }
    }
    if resp.clicked() {
        // La curva appresa diventa la correzione: riferimento meno sorgente.
        if non_empty(&src) && non_empty(&rfr) {
            for b in 0..8 {
                gains[b] = (rfr[b] - src[b]).clamp(-12.0, 12.0);
            }
            // Un nuovo match riparte da Apply 100% e con la curva inserita.
            *apply = 100.0;
            *match_on = true;
        }
    }
    resp.on_hover_text(tx("Clic per applicare la differenza riferimento − sorgente", "Click to apply the reference − source difference"));
    egui::Grid::new("sfxmatchgrid").num_columns(9).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label("");
        for b in 0..8 {
            ui.label(RichText::new(format!("{}", b + 1)).color(theme::TEXT_DIM).strong());
        }
        ui.end_row();
        ui.label(tx("Frequenza", "Frequency"));
        for b in 0..8 {
            ui.add(egui::DragValue::new(&mut freqs[b]).range(40.0..=12800.0).speed(8.0).suffix(" Hz").max_decimals(0));
        }
        ui.end_row();
        ui.label(tx("Guadagno", "Gain"));
        for b in 0..8 {
            ui.add(egui::DragValue::new(&mut gains[b]).range(-12.0..=12.0).speed(0.1).suffix(" dB").max_decimals(1));
        }
        ui.end_row();
    });
}

// ── Misuratori ──────────────────────────────────────────────────────────────

/// Colore di una barra di livello: rosso sopra 0 dB, giallo sopra il target.
fn meter_col(db: f32, target: f32) -> Color32 {
    if db >= 0.0 {
        Color32::from_rgb(0xd0, 0x5a, 0x4a)
    } else if db > target {
        Color32::from_rgb(0xd0, 0xa0, 0x3a)
    } else {
        Color32::from_rgb(0x5a, 0xc0, 0x6a)
    }
}

/// Barra verticale di livello (dB, scala −60…0) con RMS e peak hold facoltativi.
fn vbar(ui: &mut egui::Ui, w: f32, h: f32, db: f32, rms: Option<f32>, hold: Option<f32>, target: f32, label: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 2.0, theme::LCD_BG);
    let norm = |db: f32| ((db + 60.0) / 60.0).clamp(0.0, 1.0);
    let col = meter_col(db, target);
    let fill = |p: &egui::Painter, v: f32, c: Color32| {
        if v > 0.005 {
            let top = rect.bottom() - 1.0 - v * (rect.height() - 2.0);
            p.rect_filled(Rect::from_min_max(pos2(rect.left() + 1.0, top), pos2(rect.right() - 1.0, rect.bottom() - 1.0)), 0.0, c);
        }
    };
    if let Some(rms) = rms {
        fill(&p, norm(rms), col.gamma_multiply(0.45));
    }
    fill(&p, norm(db), col);
    // Linea del peak hold.
    if let Some(hold) = hold {
        if hold > -59.5 {
            let y = rect.bottom() - 1.0 - norm(hold) * (rect.height() - 2.0);
            p.line_segment([pos2(rect.left() + 1.0, y), pos2(rect.right() - 1.0, y)], Stroke::new(1.0, Color32::WHITE));
        }
    }
    // Linea del target.
    let ty = rect.bottom() - 1.0 - norm(target) * (rect.height() - 2.0);
    p.line_segment([pos2(rect.left() + 1.0, ty), pos2(rect.right() - 1.0, ty)], Stroke::new(1.0, Color32::from_rgb(0x8a, 0x7a, 0x3a)));
    p.text(pos2(rect.left() + 2.0, rect.top() + 1.0), Align2::LEFT_TOP, label, FontId::proportional(9.0), theme::TEXT_DIM);
}

fn level_meter_body(ui: &mut egui::Ui, ti: usize, si: usize, mode: &mut u8, target_db: &mut f32) {
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    ui.horizontal(|ui| {
        ui.label(tx("Modo", "Mode"));
        let names = [
            tx("Picco", "Peak"),
            tx("RMS", "RMS"),
            tx("Picco e RMS", "Peak & RMS"),
            tx("True Peak", "True Peak"),
            tx("True Peak e RMS", "True Peak & RMS"),
        ];
        egui::ComboBox::from_id_salt("lvmode")
            .width(160.0)
            .selected_text(names[(*mode as usize).min(4)])
            .show_ui(ui, |ui| {
                for (k, n) in names.iter().enumerate() {
                    crate::theme::sel_value(ui, mode, k as u8, *n);
                }
            });
        ui.separator();
        ui.label(tx("Target", "Target"));
        ui.add(egui::Slider::new(target_db, -60.0..=0.0).suffix(" dB").max_decimals(1));
    });
    // Peak Hold numerico: si azzera cliccando (o all'avvio della riproduzione).
    let (hl, hr) = (
        audiofx::fx_read(ti, si, audiofx::R_HOLD_L).max(-60.0),
        audiofx::fx_read(ti, si, audiofx::R_HOLD_R).max(-60.0),
    );
    let hold_txt = format!(
        "{}  L {:+.1} dB · R {:+.1} dB",
        tx("Peak Hold", "Peak Hold"),
        hl,
        hr
    );
    if ui
        .label(RichText::new(hold_txt).size(11.5))
        .interact(Sense::click())
        .on_hover_text(tx("Clic per azzerare", "Click to reset"))
        .clicked()
    {
        audiofx::fx_meter_reset(ti, si, 0);
    }
    let (pl, pr) = (
        audiofx::fx_read(ti, si, R_PEAK_L),
        audiofx::fx_read(ti, si, R_PEAK_R),
    );
    let (ml, mr) = (
        audiofx::fx_read(ti, si, R_RMS_L),
        audiofx::fx_read(ti, si, R_RMS_R),
    );
    let (tl, tr) = (
        audiofx::fx_read(ti, si, audiofx::R_TP_L),
        audiofx::fx_read(ti, si, audiofx::R_TP_R),
    );
    let (bl, br, rl, rr) = match *mode {
        1 => (ml, mr, None, None),
        2 => (pl, pr, Some(ml), Some(mr)),
        3 => (tl, tr, None, None),
        4 => (tl, tr, Some(ml), Some(mr)),
        _ => (pl, pr, None, None),
    };
    ui.add_space(4.0);
    let h = (ui.available_height() - 24.0).max(120.0);
    ui.horizontal(|ui| {
        vbar(ui, 34.0, h, bl, rl, Some(hl), *target_db, "L");
        vbar(ui, 34.0, h, br, rr, Some(hr), *target_db, "R");
    });
}

/// Barra orizzontale LUFS con linea del target.
fn lufs_hbar(ui: &mut egui::Ui, label: &str, v: f32, target: f32) {
    ui.horizontal(|ui| {
        ui.label(label);
        let (rect, _) = ui.allocate_exact_size(vec2((ui.available_width() - 170.0).max(80.0), 14.0), Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 2.0, theme::LCD_BG);
        let norm = |v: f32| ((v + 60.0) / 60.0).clamp(0.0, 1.0);
        let vv = norm(v);
        if vv > 0.005 {
            let col = if v > target {
                Color32::from_rgb(0xd0, 0xa0, 0x3a)
            } else {
                Color32::from_rgb(0x6c, 0xc8, 0xe8)
            };
            p.rect_filled(
                Rect::from_min_max(
                    pos2(rect.left() + 1.0, rect.top() + 1.0),
                    pos2(rect.left() + 1.0 + vv * (rect.width() - 2.0), rect.bottom() - 1.0),
                ),
                0.0,
                col,
            );
        }
        let tx_x = rect.left() + 1.0 + norm(target) * (rect.width() - 2.0);
        p.line_segment(
            [pos2(tx_x, rect.top()), pos2(tx_x, rect.bottom())],
            Stroke::new(1.0, Color32::from_rgb(0x8a, 0x7a, 0x3a)),
        );
        ui.label(format!("{v:+.1}"));
    });
}

/// Barra verticale LUFS con linea del target.
fn lufs_vbar(ui: &mut egui::Ui, w: f32, h: f32, label: &str, v: f32, target: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 2.0, theme::LCD_BG);
    let norm = |v: f32| ((v + 60.0) / 60.0).clamp(0.0, 1.0);
    let vv = norm(v);
    if vv > 0.005 {
        let col = if v > target {
            Color32::from_rgb(0xd0, 0xa0, 0x3a)
        } else {
            Color32::from_rgb(0x6c, 0xc8, 0xe8)
        };
        let top = rect.bottom() - 1.0 - vv * (rect.height() - 2.0);
        p.rect_filled(
            Rect::from_min_max(pos2(rect.left() + 1.0, top), pos2(rect.right() - 1.0, rect.bottom() - 1.0)),
            0.0,
            col,
        );
    }
    let ty = rect.bottom() - 1.0 - norm(target) * (rect.height() - 2.0);
    p.line_segment(
        [pos2(rect.left() + 1.0, ty), pos2(rect.right() - 1.0, ty)],
        Stroke::new(1.0, Color32::from_rgb(0x8a, 0x7a, 0x3a)),
    );
    p.text(pos2(rect.center().x, rect.top() + 2.0), Align2::CENTER_TOP, label, FontId::proportional(9.0), theme::TEXT_DIM);
    p.text(pos2(rect.center().x, rect.bottom() - 2.0), Align2::CENTER_BOTTOM, format!("{v:+.1}"), FontId::proportional(9.0), theme::TEXT_DIM);
}

fn loudness_body(ui: &mut egui::Ui, ti: usize, si: usize, target_lufs: &mut f32, running: &mut bool, vertical: &mut bool) {
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    ui.horizontal(|ui| {
        ui.label(tx("Target", "Target"));
        ui.add(egui::Slider::new(target_lufs, -30.0..=0.0).suffix(" LUFS").max_decimals(1));
        ui.separator();
        let lbl = if *running { tx("Pausa", "Pause") } else { tx("Avvia", "Start") };
        if crate::theme::btn(ui, lbl).clicked() {
            *running = !*running;
        }
        if crate::theme::btn(ui, tx("Azzera", "Reset")).clicked() {
            audiofx::fx_meter_reset(ti, si, 1);
        }
        ui.separator();
        ui.label(tx("Vista", "View"));
        egui::ComboBox::from_id_salt("loudview")
            .width(120.0)
            .selected_text(if *vertical { tx("Verticale", "Vertical") } else { tx("Orizzontale", "Horizontal") })
            .show_ui(ui, |ui| {
                crate::theme::sel_value(ui, vertical, true, tx("Verticale", "Vertical"));
                crate::theme::sel_value(ui, vertical, false, tx("Orizzontale", "Horizontal"));
            });
    });
    let (m, s, i) = (
        audiofx::fx_read(ti, si, R_LUFS_M),
        audiofx::fx_read(ti, si, R_LUFS_S),
        audiofx::fx_read(ti, si, R_LUFS_I),
    );
    let lra = audiofx::fx_read(ti, si, audiofx::R_LRA);
    if *vertical {
        let h = (ui.available_height() - 56.0).max(110.0);
        ui.horizontal(|ui| {
            lufs_vbar(ui, 34.0, h, "M", m, *target_lufs);
            lufs_vbar(ui, 34.0, h, "S", s, *target_lufs);
            lufs_vbar(ui, 34.0, h, "I", i, *target_lufs);
        });
    } else {
        lufs_hbar(ui, tx("Momentaneo", "Momentary"), m, *target_lufs);
        lufs_hbar(ui, tx("Breve termine", "Short term"), s, *target_lufs);
        lufs_hbar(ui, tx("Integrato", "Integrated"), i, *target_lufs);
    }
    ui.add_space(4.0);
    ui.label(RichText::new(format!("I {:+.1} LUFS · LU Range {:.1} LU", i, lra)).size(13.0));
}

/// Analizzatore di spettro, goniometro e sezione di livello del MultiMeter.
fn spectrum_body(
    ui: &mut egui::Ui,
    ti: usize,
    si: usize,
    view: &mut u8,
    top_db: &mut f32,
    range_db: &mut f32,
    detect: &mut u8,
    mode: &mut u8,
) {
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    ui.horizontal(|ui| {
        ui.label(tx("Vista", "View"));
        let views = [tx("Analizzatore", "Analyzer"), tx("Goniometro", "Goniometer"), tx("Completa", "Full")];
        egui::ComboBox::from_id_salt("mmview")
            .width(130.0)
            .selected_text(views[(*view as usize).min(2)])
            .show_ui(ui, |ui| {
                for (k, n) in views.iter().enumerate() {
                    crate::theme::sel_value(ui, view, k as u8, *n);
                }
            });
        ui.separator();
        ui.label("Top");
        ui.add(egui::DragValue::new(top_db).range(-40.0..=0.0).speed(0.5).suffix(" dB").max_decimals(0));
        ui.label("Range");
        ui.add(egui::DragValue::new(range_db).range(10.0..=90.0).speed(1.0).suffix(" dB").max_decimals(0));
        ui.separator();
        ui.label(tx("Rilevamento", "Detection"));
        let dets = [tx("Sinistro", "Left"), tx("Destro", "Right"), tx("LR max", "LR max"), tx("Mono", "Mono")];
        egui::ComboBox::from_id_salt("mmdet")
            .width(100.0)
            .selected_text(dets[(*detect as usize).min(3)])
            .show_ui(ui, |ui| {
                for (k, n) in dets.iter().enumerate() {
                    crate::theme::sel_value(ui, detect, k as u8, *n);
                }
            });
        ui.label(tx("Modo", "Mode"));
        let modes = [tx("Picco", "Peak"), tx("RMS lento", "Slow RMS"), tx("RMS veloce", "Fast RMS")];
        egui::ComboBox::from_id_salt("mmmode")
            .width(110.0)
            .selected_text(modes[(*mode as usize).min(2)])
            .show_ui(ui, |ui| {
                for (k, n) in modes.iter().enumerate() {
                    crate::theme::sel_value(ui, mode, k as u8, *n);
                }
            });
    });
    let avail = (ui.available_height() - 44.0).max(140.0);
    let analyzer = |ui: &mut egui::Ui, h: f32| {
        let spec = audiofx::fx_spec(ti, si);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 3.0, theme::LCD_BG);
        let lo = (*top_db - *range_db).max(-120.0);
        let span = (*range_db).max(1.0);
        let bw = rect.width() / SPEC_BANDS as f32;
        for (b, db) in spec.iter().enumerate() {
            let v = ((db - lo) / span).clamp(0.0, 1.0);
            if v > 0.01 {
                let bh = v * (rect.height() - 2.0);
                p.rect_filled(
                    Rect::from_min_max(
                        pos2(rect.left() + b as f32 * bw + 1.0, rect.bottom() - 1.0 - bh),
                        pos2(rect.left() + (b + 1) as f32 * bw - 1.0, rect.bottom() - 1.0),
                    ),
                    0.0,
                    Color32::from_rgb(0x6c, 0xc8, 0xe8),
                );
            }
        }
        for db in [0.0f32, -12.0, -24.0, -36.0, -48.0] {
            if db <= *top_db && db >= lo {
                let y = rect.bottom() - 1.0 - ((db - lo) / span) * (rect.height() - 2.0);
                p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0, theme::GRID));
            }
        }
    };
    let gonio = |ui: &mut egui::Ui, h: f32| {
        let trace = audiofx::fx_trace(ti, si);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 3.0, theme::LCD_BG);
        let c = rect.center();
        let rad = (rect.height().min(rect.width()) * 0.46).max(10.0);
        p.circle_stroke(c, rad, Stroke::new(1.0, theme::GRID));
        p.line_segment([pos2(c.x, c.y - rad), pos2(c.x, c.y + rad)], Stroke::new(1.0, theme::GRID_BAR));
        p.line_segment([pos2(c.x - rad * 0.7, c.y + rad * 0.7), pos2(c.x + rad * 0.7, c.y - rad * 0.7)], Stroke::new(1.0, theme::GRID));
        let s = 1.0 / std::f32::consts::SQRT_2;
        for (l, r) in trace {
            let x = (l - r) * s;
            let y = (l + r) * s;
            p.circle_filled(pos2(c.x + x * rad, c.y - y * rad), 1.1, Color32::from_rgb(0x6c, 0xc8, 0xe8));
        }
        p.text(pos2(c.x, rect.top() + 2.0), Align2::CENTER_TOP, "M", FontId::proportional(9.0), theme::TEXT_DIM);
        p.text(pos2(rect.left() + 4.0, c.y), Align2::LEFT_CENTER, "L", FontId::proportional(9.0), theme::TEXT_DIM);
        p.text(pos2(rect.right() - 4.0, c.y), Align2::RIGHT_CENTER, "R", FontId::proportional(9.0), theme::TEXT_DIM);
    };
    match *view {
        0 => analyzer(ui, avail),
        1 => gonio(ui, avail),
        _ => {
            analyzer(ui, avail * 0.56);
            ui.add_space(4.0);
            gonio(ui, avail * 0.40);
        }
    }
    let corr = audiofx::fx_read(ti, si, R_CORR);
    let (pl, pr) = (
        audiofx::fx_read(ti, si, R_PEAK_L),
        audiofx::fx_read(ti, si, R_PEAK_R),
    );
    ui.label(
        RichText::new(format!(
            "{}: {:+.2} · {} {:+.1} / {:+.1} dB",
            tx("Correlazione", "Correlation"),
            corr,
            tx("Picco", "Peak"),
            pl,
            pr
        ))
        .size(11.0)
        .color(theme::TEXT_DIM),
    );
}

fn correlation_body(ui: &mut egui::Ui, ti: usize, si: usize, reaction: &mut u8, vertical: &mut bool) {
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    ui.horizontal(|ui| {
        ui.label(tx("Reazione", "Reaction"));
        let names = [tx("Veloce", "Fast"), tx("Media", "Medium"), tx("Lenta", "Slow")];
        egui::ComboBox::from_id_salt("corrreaction")
            .width(110.0)
            .selected_text(names[(*reaction as usize).min(2)])
            .show_ui(ui, |ui| {
                for (k, n) in names.iter().enumerate() {
                    crate::theme::sel_value(ui, reaction, k as u8, *n);
                }
            });
        ui.separator();
        ui.label(tx("Vista", "View"));
        egui::ComboBox::from_id_salt("corrview")
            .width(120.0)
            .selected_text(if *vertical { tx("Verticale", "Vertical") } else { tx("Orizzontale", "Horizontal") })
            .show_ui(ui, |ui| {
                crate::theme::sel_value(ui, vertical, true, tx("Verticale", "Vertical"));
                crate::theme::sel_value(ui, vertical, false, tx("Orizzontale", "Horizontal"));
            });
    });
    let corr = audiofx::fx_read(ti, si, R_CORR);
    let trace = audiofx::fx_trace(ti, si);
    let neg_peak = trace[0].1;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 3.0, theme::LCD_BG);
    // Zona negativa (fuori fase, rossa) e positiva (in fase, verde).
    let cx = rect.center().x;
    p.rect_filled(Rect::from_min_max(pos2(rect.left() + 2.0, rect.top() + 2.0), pos2(cx, rect.bottom() - 2.0)), 0.0, Color32::from_rgb(0x6a, 0x2a, 0x2a));
    p.rect_filled(Rect::from_min_max(pos2(cx, rect.top() + 2.0), pos2(rect.right() - 2.0, rect.bottom() - 2.0)), 0.0, Color32::from_rgb(0x2a, 0x5a, 0x32));
    // Linea del picco negativo storico.
    if neg_peak < -0.01 {
        let nx = rect.left() + 2.0 + (neg_peak + 1.0) / 2.0 * (rect.width() - 4.0);
        p.line_segment([pos2(nx, rect.top() + 1.0), pos2(nx, rect.bottom() - 1.0)], Stroke::new(1.0, Color32::from_rgb(0xd0, 0xa0, 0x3a)));
    }
    let x = rect.left() + 2.0 + (corr + 1.0) / 2.0 * (rect.width() - 4.0);
    p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(2.0, Color32::WHITE));
    p.text(pos2(rect.left() + 4.0, rect.bottom() - 12.0), Align2::LEFT_CENTER, "−1", FontId::proportional(9.0), theme::TEXT_DIM);
    p.text(pos2(cx, rect.bottom() - 12.0), Align2::CENTER_CENTER, "0", FontId::proportional(9.0), theme::TEXT_DIM);
    p.text(pos2(rect.right() - 4.0, rect.bottom() - 12.0), Align2::RIGHT_CENTER, "+1", FontId::proportional(9.0), theme::TEXT_DIM);
    if resp.clicked() {
        audiofx::fx_meter_reset(ti, si, 3);
    }
    // Barra di movimento: storia delle ultime decine di secondi.
    let (hrect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    let hp = ui.painter_at(hrect);
    hp.rect_filled(hrect, 2.0, theme::LCD_BG);
    let n = audiofx::TRACE_PTS.max(1);
    let bw = hrect.width() / n as f32;
    for (k, (v, _)) in trace.iter().enumerate() {
        let col = if *v < -0.01 {
            Color32::from_rgb(0xd0, 0x6a, 0x3a)
        } else {
            Color32::from_rgb(0x4a, 0x9a, 0x5a)
        };
        let y = hrect.center().y - v.clamp(-1.0, 1.0) * (hrect.height() * 0.42);
        hp.line_segment([pos2(hrect.left() + k as f32 * bw, hrect.center().y), pos2(hrect.left() + k as f32 * bw, y)], Stroke::new(bw.max(1.0), col));
    }
    hp.line_segment([pos2(hrect.left(), hrect.center().y), pos2(hrect.right(), hrect.center().y)], Stroke::new(1.0, theme::GRID_BAR));
    ui.label(RichText::new(format!("{corr:+.2}")).size(13.0));
}

fn bpm_body(ui: &mut egui::Ui, ti: usize, si: usize, mult: &mut u8) {
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    let bpm = audiofx::fx_read(ti, si, R_BPM);
    let measuring = audiofx::fx_read(ti, si, audiofx::R_BPM_LED) > 0.5;
    ui.horizontal(|ui| {
        let (led, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
        let blink = (ui.input(|i| i.time) * 2.0).fract() < 0.5;
        let col = if measuring {
            if blink {
                Color32::from_rgb(0xd0, 0xa0, 0x3a)
            } else {
                Color32::from_rgb(0x60, 0x4a, 0x18)
            }
        } else if bpm > 0.0 {
            Color32::from_rgb(0x5a, 0xc0, 0x6a)
        } else {
            Color32::from_rgb(0x40, 0x40, 0x40)
        };
        ui.painter().circle_filled(led.center(), 4.5, col);
        let txt = if bpm > 0.0 {
            format!("{bpm:.1} BPM")
        } else {
            tx("In attesa di battute…", "Waiting for beats…").to_string()
        };
        if ui
            .label(RichText::new(txt).size(26.0))
            .interact(Sense::click())
            .on_hover_text(tx("Clic per azzerare", "Click to reset"))
            .clicked()
        {
            audiofx::fx_meter_reset(ti, si, 2);
        }
    });
    ui.horizontal(|ui| {
        if crate::theme::btn(ui, "÷2").clicked() {
            *mult = if *mult == 1 { 0 } else { 1 };
        }
        if crate::theme::btn(ui, "×2").clicked() {
            *mult = if *mult == 2 { 0 } else { 2 };
        }
        ui.separator();
        ui.label(RichText::new(tx("Lascia riprodurre la musica: il contatore stima il tempo.", "Let the music play: the counter estimates the tempo.")).size(10.5).color(theme::TEXT_DIM));
    });
}

// ── Mixaggio discendente ────────────────────────────────────────────────────

/// Corpo del Down Mixer: formato di destinazione e livelli dei canali.
fn downmix_body(
    ui: &mut egui::Ui,
    format: &mut u8,
    level_l: &mut f32,
    level_r: &mut f32,
    level_mono: &mut f32,
) {
    ui.horizontal(|ui| {
        ui.label(tx("Formato", "Format"));
        let cur = if *format == 0 { tx("Stereo", "Stereo") } else { tx("Mono", "Mono") };
        egui::ComboBox::from_id_salt("downfmt")
            .width(110.0)
            .selected_text(cur)
            .show_ui(ui, |ui| {
                crate::theme::sel_value(ui, format, 0, tx("Stereo", "Stereo"));
                crate::theme::sel_value(ui, format, 1, tx("Mono", "Mono"));
            });
    });
    ui.separator();
    // Un livello per ogni canale del formato di destinazione.
    let slider = |ui: &mut egui::Ui, label: &str, v: &mut f32| {
        ui.horizontal(|ui| {
            ui.label(label);
            ui.add(egui::Slider::new(v, -60.0..=6.0).suffix(" dB").max_decimals(1));
            if *v <= -59.5 {
                ui.label(RichText::new(tx("muto", "muted")).size(9.5).color(theme::TEXT_DIM));
            }
        });
    };
    if *format == 0 {
        slider(ui, tx("Sinistro", "Left"), level_l);
        slider(ui, tx("Destro", "Right"), level_r);
    } else {
        slider(ui, tx("Mono", "Mono"), level_mono);
    }
}

fn tuner_body(ui: &mut egui::Ui, ti: usize, si: usize, reference_hz: &mut f32, mute: &mut bool) {
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    let cents = audiofx::fx_read(ti, si, R_CENTS);
    let lvl = audiofx::fx_read(ti, si, R_TUNE_LVL);
    let key = audiofx::fx_read(ti, si, R_KEYNOTE);
    let active = lvl > -60.0;
    ui.horizontal(|ui| {
        ui.label(tx("Riferimento", "Reference Tuning"));
        ui.add(
            egui::DragValue::new(reference_hz)
                .range(410.0..=470.0)
                .speed(0.1)
                .suffix(" Hz")
                .max_decimals(1),
        );
        ui.add_space(12.0);
        crate::theme::check_box(ui, mute, tx("Mute", "Mute"));
    });
    ui.horizontal(|ui| {
        if active {
            let midi = key.round() as i32;
            if (0..=127).contains(&midi) {
                const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
                ui.label(
                    RichText::new(format!("{}{}", NAMES[(midi % 12) as usize], midi / 12 - 1))
                        .size(26.0)
                        .color(Color32::WHITE),
                );
            }
        }
        ui.label(if active {
            RichText::new(format!("{cents:+.0} {}", tx("cent", "cents"))).size(24.0)
        } else {
            RichText::new(tx("In attesa di segnale…", "Waiting for signal…")).size(15.0).color(theme::TEXT_DIM)
        });
    });
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 3.0, theme::LCD_BG);
    let cx = rect.center().x;
    let x = cx + (cents / 50.0).clamp(-1.0, 1.0) * (rect.width() / 2.0 - 6.0);
    p.line_segment([pos2(cx, rect.top() + 4.0), pos2(cx, rect.bottom() - 4.0)], Stroke::new(1.0, theme::GRID_BAR));
    p.circle_filled(pos2(x, rect.center().y), 6.0, if active && cents.abs() < 5.0 { Color32::from_rgb(0x5a, 0xc0, 0x6a) } else { Color32::from_rgb(0xd0, 0xa0, 0x3a) });
    p.text(pos2(rect.left() + 4.0, rect.bottom() - 10.0), Align2::LEFT_CENTER, "−50", FontId::proportional(9.0), theme::TEXT_DIM);
    p.text(pos2(rect.right() - 4.0, rect.bottom() - 10.0), Align2::RIGHT_CENTER, "+50", FontId::proportional(9.0), theme::TEXT_DIM);
    if active {
        ui.label(format!("{} {:+.1} dB", tx("Livello", "Level"), lvl));
    }
}

/// Barra di riduzione di guadagno per le finestre di dinamica.
fn gr_meter(ui: &mut egui::Ui, ti: usize, si: usize) {
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    let gr = audiofx::fx_read(ti, si, R_GR);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 2.0, theme::LCD_BG);
    let v = (gr / 24.0).clamp(0.0, 1.0);
    if v > 0.005 {
        p.rect_filled(Rect::from_min_max(pos2(rect.right() - 1.0 - v * (rect.width() - 2.0), rect.top() + 1.0), pos2(rect.right() - 1.0, rect.bottom() - 1.0)), 0.0, Color32::from_rgb(0xd0, 0xa0, 0x3a));
    }
    ui.label(format!("{}: −{:.1} dB", tx("Riduzione", "Gain reduction"), gr));
}
