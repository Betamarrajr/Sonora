//! Comandi da tastiera configurabili e screenset (disposizioni dello schermo).

use crate::app::{BottomTab, SonoraApp};

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};
use engine::lang::tx;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Action {
    PlayStop,
    ToStart,
    Record,
    Cycle,
    Metronome,
    PrevBar,
    NextBar,
    Delete,
    Quantize,
    PianoRoll,
    Mixer,
    ToolMenu,
    GlobalTracks,
    Inspector,
    Library,
    Undo,
    Redo,
    Save,
    SaveAs,
    Open,
    New,
    Export,
    Duplicate,
    LoopRegion,
    MuteRegion,
    SplitAtPlayhead,
    AddMarker,
    ZoomIn,
    ZoomOut,
    CountIn,
    Punch,
    MusicalTyping,
    ImportAudio,
    NewAudioTrack,
    CaptureRecording,
    FreeTempoRecording,
    DiscardRecording,
    ReplaceToggle,
    SpotErase,
    PrevTakeOrComp,
    NextTakeOrComp,
    LowLatency,
    QuickSwipe,
    OnscreenKeyboard,
    StepInputKeyboard,
    AddToLoopLibrary,
    ImportOther,
    OpenTakeFolder,
    NoteRepeat,
    StepInput,
    Browser,
    LoopBrowser,
    Copy,
    Cut,
    Paste,
    SelectAll,
    Join,
    NewInstrumentTrack,
    NewExternalMidiTrack,
    DeleteTrack,
    CreateStack,
    BounceInPlace,
    EditorToggle,
    TrackMute,
    TrackSolo,
    RecordEnable,
    InputMonitor,
    PrevTrack,
    NextTrack,
    PrevRegion,
    NextRegion,
    TransposeUp,
    TransposeDown,
    NudgeLeft,
    NudgeRight,
    ZoomVIn,
    ZoomVOut,
    RenameTrack,
    FlattenTakes,
    NewAlternative,
    RenameMarker,
    DeleteMarker,
    PrevMarker,
    NextMarker,
    LocatorsByRegions,
    Settings,
    KeyCommands,
    NewTracks,
    DuplicateTrack,
    ShowAutomation,
    ShowOutputTrack,
    ConfigureGlobalTracks,
    ShowArrangementTrack,
    ShowMarkerTrack,
    ShowSignatureTrack,
    ShowChordTrack,
    ShowTempoTrack,
    ShowVolumeTrack,
    // Filmato (Fase 18).
    OpenMovie,
    RemoveMovie,
    ShowMovieTrack,
    ShowMovieWindow,
    ImportMovieAudio,
    ExportMovieAudio,
    CreateSceneMarkersAuto,
    RemoveSceneMarkersAuto,
    OpenSmartTempo,
    TempoOperations,
    OpenScoreEditor,
    ShowFlex,
    SmartControls,
    ExportTrack,
    ExportAllTracks,
    DuplicateTrackContent,
    NewTrackSameChannel,
    NewTrackNextChannel,
    NewTrackSelRegions,
    NewTrackOverlapped,
    DeleteUnusedTracks,
    SearchTrack,
    ConfigureHeader,
    ToggleHideView,
    HideSelected,
    UnhideAll,
    TrackOnOff,
    TrackProtect,
    TrackFreeze,
    AssignTrackColor,
    ZoomFocusedTrack,
    TrackZoomIn,
    TrackZoomOut,
    TrackZoomReset,
    TrackZoomResetAll,
    FolderStack,
    SummingStack,
    FlattenStack,
    OpenStack,
    CloseStack,
    BounceTracksInPlace,
    BounceAllInPlace,
    ExportRegions,
    ExportMidi,
    ClearRecallSolo,
    MuteOffAll,
    SoloSelectedRegions,
    OpenMainWindow,
    OpenMixer,
    OpenPianoRoll,
    OpenAudioFileEditor,
    OpenEventList,
    OpenProjectAudio,
    /// Fase 21: Finestra ▸ Apri Environment MIDI (con Alt un'altra finestra) e Mostra/nascondi.
    OpenEnvironment,
    ToggleEnvironment,
    OpenTempoList,
    ListEditors,
    NotePad,
    UndoHistory,
    CloseWindow,
    RegionInspectorFloat,
    ProjectInfo,
    SaveZoom1,
    SaveZoom2,
    SaveZoom3,
    RecallZoom1,
    RecallZoom2,
    RecallZoom3,
    CatchPlayhead,
    ScrollInPlay,
    /// Mixer: Mandate sui fader (attiva/disattiva, mandata successiva/precedente, scorri).
    SofToggle,
    SofNext,
    SofPrev,
    SofCycle,
    SofCycleReturns,
    NewEmptyProject,
    ProjectSettings,
    CloseProject,
    SaveTemplate,
    Import,
    GoToPosition,
    PlayFromSelection,
    GoToLeftLocator,
    GoToRightLocator,
    GoToSelectionStart,
    GoToSelectionEnd,
    GoToLastRegionEnd,
    LocatorsExact,
    LocatorsForward,
    LocatorsBackward,
    SkipCycle,
    Panic,
    SelectionProcessing,
    SelectionProcessingAgain,
    QuickHelp,
    PasteReplace,
    PasteOriginal,
    SelectInsideLocators,
    SelectEmptyRegions,
    SelectOverlapped,
    SelectMuted,
    HideUnselected,
    SaveHeaderDefault,
    ApplyHeaderDefault,
    ResetHeaderDefault,
    ArticulationEditor,
    SelectSameArticulation,
    DeselectAll,
    InvertSelection,
    SnapToggle,
    SelectAllFollowing,
    SelectAllFollowingSameTrack,
    SelectSameColored,
    SelectEqual,
    SelectSimilar,
    SelectFirst,
    SelectLast,
    MoveToPlayhead,
    MoveToPlayheadNext,
    StartToPlayhead,
    EndToPlayhead,
    NudgeLengthLeft,
    NudgeLengthRight,
    SlipLeft,
    SlipRight,
    RotateLeft,
    RotateRight,
    ShuffleLeft,
    ShuffleRight,
    MoveToSelectedTrack,
    MoveToRecordedPosition,
    CutSection,
    CopySection,
    InsertSilence,
    InsertSection,
    RepeatSection,
    RemoveOverlaps,
    TrimEndToNext,
    FillWithinLocators,
    CropOutsideLocators,
    OptimalLengths,
    SplitByLocators,
    SeparateByPitch,
    SeparateByChannel,
    JoinPerTrack,
    LoopsToRegions,
    RepetitionsToLoops,
    LengthChange,
    LengthDouble,
    LengthHalve,
    RepeatMultiple,
    DeleteAndMove,
    PasteMultiple,
    MakeAlias,
    AliasToCopy,
    SelectAliases,
    SelectOriginal,
    SelectOrphanAliases,
    DeleteOrphanAliases,
    ReassignAlias,
    ColorByTrack,
    ColorTracksByRegion,
    NormalizeRegionGain,
    ApplyParamsPermanently,
    ApplyParamsExceptDelay,
    ApplyQuantization,
    Dequantize,
    RemoveSilence,
    ReverseToggle,
    RenameRegion,
    NameRegionsByTrack,
    NameTracksByRegion,
    TimeStretchToLocators,
    TimeStretchToBar,
    ApplyLastFade,
    ApplyDefaultCrossfade,
    NudgeTick,
    NudgeDivision,
    NudgeBeat,
    NudgeBar,
    NudgeFrame,
    NudgeHalfFrame,
    NudgeSample,
    Nudge1ms,
    Nudge10ms,
    MarqueeRuler,
    ToggleLiveLoops,
    AutoZoom,
    SnapZeroCrossings,
    PackFolder,
    UnpackFolderNew,
    UnpackFolderExisting,
    GoIntoFolder,
    GoOutOfFolder,
    MakeGroove,
    RewindFrame,
    ForwardFrame,
    PickupClock,
    PickupClockNext,
    // Fase 19.
    OpenAutomationSettings,
    OpenExternalEditor,
    ResetControllers,
    // Fase 20: superfici di controllo.
    OpenControllerAssignments,
    LearnControllerAssignment,
    OpenControlSurfaceSetup,
    BypassControlSurfaces,
    /// Impostazioni progetto ▸ Partitura, scheda n (Formato globale … Colori).
    NewSessionPlayerTrack,
    ShowBeatMapTrack,
    GoToMarkerNumber,
    ScrollToSelection,
    MarkersForSelection,
    AddMarkerUnrounded,
    AutoPoint1,
    AutoPoint2,
    AutoTrackToRegionVisible,
    AutoRegionToTrackVisible,
    AutoTrackToRegionAll,
    AutoRegionToTrackAll,
    DeleteVisibleAutomation,
    DeleteAllAutomationSel,
    DeleteOrphanAutomation,
    DeleteRedundantAutomation,
    AutomationQuickAccess,
    GroupSettings,
    GroupsActive,
    SearchPlugin,
    ToggleToolbar,
    ShowColors,
    FullScreen,
    MinimizeWindow,
    MinimizeAll,
    ZoomWindow,
    ZoomAll,
    OpenSmartControls,
    OpenStepSequencer,
    SingleGlobalTrack,
    OpenMidiTransform,
    EventFloat,
    TogglePluginWindows,
    CopyToLiveLoopsScene,
    Quit,
    Print,
    AudioToNewRegions,
    AudioToNewFiles,
    DeleteDuplicateEvents,
    InsertSceneAtPlayhead,
    ShowTempoList,
    TransposeOctUp,
    TransposeOctDown,
    SelectHighest,
    SelectLowest,
    SelectSameChannel,
    SelectSameSubposition,
    ScoreSettings(u8),
    Screenset(u8),
    /// Comandi della griglia Live Loops (indice in `liveloops::CMDS`).
    LiveLoops(u8),
    // Logic 13 (sessione 25).
    SearchBrowser,
    BrowserInstruments,
    BrowserEffects,
    RemoveBypassedSends,
    StemSplitter,
    /// Separatore stem preset 1…8 (indice 0…7 in `engine::stems::STEM_PRESETS`).
    StemPreset(u8),
    NarrowStrips,
    StepRandomSteps,
    StepRandomRows,
    StepRandomAll,
    SaveAsPatch,
    UseAsDefaultPatch,
    /// Comandi del gruppo Browser (indice in `browser13::CMDS`).
    Browser13(u8),
}

impl Action {
    pub fn all() -> Vec<Action> {
        let mut v = vec![
            Action::PlayStop,
            Action::ToStart,
            Action::Record,
            Action::Cycle,
            Action::Metronome,
            Action::CountIn,
            Action::Punch,
            Action::PrevBar,
            Action::NextBar,
            Action::Delete,
            Action::Duplicate,
            Action::Quantize,
            Action::LoopRegion,
            Action::MuteRegion,
            Action::SplitAtPlayhead,
            Action::AddMarker,
            Action::PianoRoll,
            Action::Mixer,
            Action::Library,
            Action::Inspector,
            Action::GlobalTracks,
            Action::ToolMenu,
            Action::MusicalTyping,
            Action::ZoomIn,
            Action::ZoomOut,
            Action::Undo,
            Action::Redo,
            Action::New,
            Action::Open,
            Action::Save,
            Action::SaveAs,
            Action::Export,
            Action::ImportAudio,
            Action::NewAudioTrack,
            Action::CaptureRecording,
            Action::FreeTempoRecording,
            Action::DiscardRecording,
            Action::ReplaceToggle,
            Action::SpotErase,
            Action::PrevTakeOrComp,
            Action::NextTakeOrComp,
            Action::LowLatency,
            Action::QuickSwipe,
            Action::OnscreenKeyboard,
            Action::StepInputKeyboard,
            Action::AddToLoopLibrary,
            Action::ImportOther,
            Action::OpenTakeFolder,
            Action::NoteRepeat,
            Action::StepInput,
            Action::Browser,
            Action::LoopBrowser,
            Action::Copy,
            Action::Cut,
            Action::Paste,
            Action::SelectAll,
            Action::Join,
            Action::NewInstrumentTrack,
            Action::NewExternalMidiTrack,
            Action::DeleteTrack,
            Action::CreateStack,
            Action::BounceInPlace,
            Action::EditorToggle,
            Action::TrackMute,
            Action::TrackSolo,
            Action::RecordEnable,
            Action::InputMonitor,
            Action::PrevTrack,
            Action::NextTrack,
            Action::PrevRegion,
            Action::NextRegion,
            Action::TransposeUp,
            Action::TransposeDown,
            Action::NudgeLeft,
            Action::NudgeRight,
            Action::ZoomVIn,
            Action::ZoomVOut,
            Action::RenameTrack,
            Action::FlattenTakes,
            Action::NewAlternative,
            Action::RenameMarker,
            Action::DeleteMarker,
            Action::PrevMarker,
            Action::NextMarker,
            Action::LocatorsByRegions,
            Action::Settings,
            Action::KeyCommands,
            Action::NewTracks,
            Action::DuplicateTrack,
            Action::ShowAutomation,
            Action::ShowOutputTrack,
            Action::ConfigureGlobalTracks,
            Action::ShowArrangementTrack,
            Action::ShowMarkerTrack,
            Action::ShowSignatureTrack,
            Action::ShowChordTrack,
            Action::ShowTempoTrack,
            Action::ShowVolumeTrack,
            Action::OpenMovie,
            Action::RemoveMovie,
            Action::ShowMovieTrack,
            Action::ShowMovieWindow,
            Action::ImportMovieAudio,
            Action::ExportMovieAudio,
            Action::CreateSceneMarkersAuto,
            Action::RemoveSceneMarkersAuto,
            Action::OpenSmartTempo,
            Action::TempoOperations,
            Action::OpenScoreEditor,
            Action::ShowFlex,
            Action::SmartControls,
            Action::ExportTrack,
            Action::ExportAllTracks,
            Action::DuplicateTrackContent,
            Action::NewTrackSameChannel,
            Action::NewTrackNextChannel,
            Action::NewTrackSelRegions,
            Action::NewTrackOverlapped,
            Action::DeleteUnusedTracks,
            Action::SearchTrack,
            Action::ConfigureHeader,
            Action::ToggleHideView,
            Action::HideSelected,
            Action::UnhideAll,
            Action::TrackOnOff,
            Action::TrackProtect,
            Action::TrackFreeze,
            Action::AssignTrackColor,
            Action::ZoomFocusedTrack,
            Action::TrackZoomIn,
            Action::TrackZoomOut,
            Action::TrackZoomReset,
            Action::TrackZoomResetAll,
            Action::FolderStack,
            Action::SummingStack,
            Action::FlattenStack,
            Action::OpenStack,
            Action::CloseStack,
            Action::BounceTracksInPlace,
            Action::BounceAllInPlace,
            Action::ExportRegions,
            Action::ExportMidi,
            Action::ClearRecallSolo,
            Action::MuteOffAll,
            Action::SoloSelectedRegions,
            Action::OpenMainWindow,
            Action::OpenMixer,
            Action::OpenPianoRoll,
            Action::OpenAudioFileEditor,
            Action::OpenEventList,
            Action::OpenProjectAudio,
            Action::OpenEnvironment,
            Action::ToggleEnvironment,
            Action::OpenTempoList,
            Action::ListEditors,
            Action::NotePad,
            Action::UndoHistory,
            Action::CloseWindow,
            Action::RegionInspectorFloat,
            Action::ProjectInfo,
            Action::SaveZoom1,
            Action::SaveZoom2,
            Action::SaveZoom3,
            Action::RecallZoom1,
            Action::RecallZoom2,
            Action::RecallZoom3,
            Action::CatchPlayhead,
            Action::ScrollInPlay,
            Action::SofToggle,
            Action::SofNext,
            Action::SofPrev,
            Action::SofCycle,
            Action::SofCycleReturns,
            Action::NewEmptyProject,
            Action::ProjectSettings,
            Action::CloseProject,
            Action::SaveTemplate,
            Action::Import,
            Action::GoToPosition,
            Action::PlayFromSelection,
            Action::GoToLeftLocator,
            Action::GoToRightLocator,
            Action::GoToSelectionStart,
            Action::GoToSelectionEnd,
            Action::GoToLastRegionEnd,
            Action::LocatorsExact,
            Action::LocatorsForward,
            Action::LocatorsBackward,
            Action::SkipCycle,
            Action::Panic,
            Action::SelectionProcessing,
            Action::SelectionProcessingAgain,
            Action::QuickHelp,
            Action::PasteReplace,
            Action::PasteOriginal,
            Action::SelectInsideLocators,
            Action::SelectEmptyRegions,
            Action::SelectOverlapped,
            Action::SelectMuted,
            Action::HideUnselected,
            Action::SaveHeaderDefault,
            Action::ApplyHeaderDefault,
            Action::ResetHeaderDefault,
            Action::ArticulationEditor,
            Action::SelectSameArticulation,
            Action::DeselectAll,
            Action::InvertSelection,
            Action::SnapToggle,
            Action::SelectAllFollowing,
            Action::SelectAllFollowingSameTrack,
            Action::SelectSameColored,
            Action::SelectEqual,
            Action::SelectSimilar,
            Action::SelectFirst,
            Action::SelectLast,
            Action::MoveToPlayhead,
            Action::MoveToPlayheadNext,
            Action::StartToPlayhead,
            Action::EndToPlayhead,
            Action::NudgeLengthLeft,
            Action::NudgeLengthRight,
            Action::SlipLeft,
            Action::SlipRight,
            Action::RotateLeft,
            Action::RotateRight,
            Action::ShuffleLeft,
            Action::ShuffleRight,
            Action::MoveToSelectedTrack,
            Action::MoveToRecordedPosition,
            Action::CutSection,
            Action::CopySection,
            Action::InsertSilence,
            Action::InsertSection,
            Action::RepeatSection,
            Action::RemoveOverlaps,
            Action::TrimEndToNext,
            Action::FillWithinLocators,
            Action::CropOutsideLocators,
            Action::OptimalLengths,
            Action::SplitByLocators,
            Action::SeparateByPitch,
            Action::SeparateByChannel,
            Action::JoinPerTrack,
            Action::LoopsToRegions,
            Action::RepetitionsToLoops,
            Action::LengthChange,
            Action::LengthDouble,
            Action::LengthHalve,
            Action::RepeatMultiple,
            Action::DeleteAndMove,
            Action::PasteMultiple,
            Action::MakeAlias,
            Action::AliasToCopy,
            Action::SelectAliases,
            Action::SelectOriginal,
            Action::SelectOrphanAliases,
            Action::DeleteOrphanAliases,
            Action::ReassignAlias,
            Action::ColorByTrack,
            Action::ColorTracksByRegion,
            Action::NormalizeRegionGain,
            Action::ApplyParamsPermanently,
            Action::ApplyParamsExceptDelay,
            Action::ApplyQuantization,
            Action::Dequantize,
            Action::RemoveSilence,
            Action::ReverseToggle,
            Action::RenameRegion,
            Action::NameRegionsByTrack,
            Action::NameTracksByRegion,
            Action::TimeStretchToLocators,
            Action::TimeStretchToBar,
            Action::ApplyLastFade,
            Action::ApplyDefaultCrossfade,
            Action::NudgeTick,
            Action::NudgeDivision,
            Action::NudgeBeat,
            Action::NudgeBar,
            Action::NudgeFrame,
            Action::NudgeHalfFrame,
            Action::NudgeSample,
            Action::Nudge1ms,
            Action::Nudge10ms,
            Action::MarqueeRuler,
            Action::ToggleLiveLoops,
            Action::AutoZoom,
            Action::SnapZeroCrossings,
            Action::PackFolder,
            Action::UnpackFolderNew,
            Action::UnpackFolderExisting,
            Action::GoIntoFolder,
            Action::GoOutOfFolder,
            Action::MakeGroove,
            Action::RewindFrame,
            Action::ForwardFrame,
            Action::PickupClock,
            Action::PickupClockNext,
            Action::OpenAutomationSettings,
            Action::OpenExternalEditor,
            Action::ResetControllers,
            Action::OpenControllerAssignments,
            Action::LearnControllerAssignment,
            Action::OpenControlSurfaceSetup,
            Action::BypassControlSurfaces,
            Action::NewSessionPlayerTrack,
            Action::ShowBeatMapTrack,
            Action::GoToMarkerNumber,
            Action::ScrollToSelection,
            Action::MarkersForSelection,
            Action::AddMarkerUnrounded,
            Action::AutoPoint1,
            Action::AutoPoint2,
            Action::AutoTrackToRegionVisible,
            Action::AutoRegionToTrackVisible,
            Action::AutoTrackToRegionAll,
            Action::AutoRegionToTrackAll,
            Action::DeleteVisibleAutomation,
            Action::DeleteAllAutomationSel,
            Action::DeleteOrphanAutomation,
            Action::DeleteRedundantAutomation,
            Action::AutomationQuickAccess,
            Action::GroupSettings,
            Action::GroupsActive,
            Action::SearchPlugin,
            Action::ToggleToolbar,
            Action::ShowColors,
            Action::FullScreen,
            Action::MinimizeWindow,
            Action::MinimizeAll,
            Action::ZoomWindow,
            Action::ZoomAll,
            Action::OpenSmartControls,
            Action::OpenStepSequencer,
            Action::SingleGlobalTrack,
            Action::OpenMidiTransform,
            Action::EventFloat,
            Action::TogglePluginWindows,
            Action::CopyToLiveLoopsScene,
            Action::Quit,
            Action::Print,
            Action::AudioToNewRegions,
            Action::AudioToNewFiles,
            Action::DeleteDuplicateEvents,
            Action::InsertSceneAtPlayhead,
            Action::ShowTempoList,
            Action::TransposeOctUp,
            Action::TransposeOctDown,
            Action::SelectHighest,
            Action::SelectLowest,
            Action::SelectSameChannel,
            Action::SelectSameSubposition,
        ];
        v.extend((0..8).map(Action::ScoreSettings));
        v.extend((1..=9).map(Action::Screenset));
        v.extend((0..crate::liveloops::CMDS.len() as u8).map(Action::LiveLoops));
        v.extend([
            Action::SearchBrowser,
            Action::BrowserInstruments,
            Action::BrowserEffects,
            Action::RemoveBypassedSends,
            Action::StemSplitter,
            Action::NarrowStrips,
            Action::StepRandomSteps,
            Action::StepRandomRows,
            Action::StepRandomAll,
            Action::SaveAsPatch,
            Action::UseAsDefaultPatch,
        ]);
        v.extend((0..8).map(Action::StemPreset));
        v.extend((0..crate::browser13::CMDS.len() as u8).map(Action::Browser13));
        v
    }

    pub fn label(self) -> String {
        match self {
            Action::PlayStop => tx("Play / Stop", "Play / Stop").into(),
            Action::ToStart => tx("Vai all'inizio", "Go to Beginning").into(),
            Action::Record => tx("Registra", "Record").into(),
            Action::Cycle => tx("Ciclo on/off", "Toggle Cycle").into(),
            Action::Metronome => tx("Metronomo on/off", "Toggle Metronome").into(),
            Action::PrevBar => tx("Misura precedente", "Rewind One Bar").into(),
            Action::NextBar => tx("Misura successiva", "Forward One Bar").into(),
            Action::Delete => tx("Elimina", "Delete").into(),
            Action::Quantize => tx("Quantizza note", "Quantize Notes").into(),
            Action::PianoRoll => tx("Mostra/nascondi piano roll", "Show/Hide Piano Roll").into(),
            Action::Mixer => tx("Mostra/nascondi mixer", "Show/Hide Mixer").into(),
            Action::ToolMenu => tx("Menu strumenti", "Show Tool Menu").into(),
            Action::GlobalTracks => tx("Tracce globali", "Global Tracks").into(),
            Action::Inspector => tx("Inspector", "Inspector").into(),
            Action::Library => tx("Libreria", "Library").into(),
            Action::Undo => tx("Annulla", "Undo").into(),
            Action::Redo => tx("Ripristina", "Redo").into(),
            Action::Save => tx("Salva", "Save").into(),
            Action::SaveAs => tx("Salva con nome", "Save As").into(),
            Action::Open => tx("Apri", "Open").into(),
            Action::New => tx("Nuovo progetto", "New Project").into(),
            Action::Export => tx("Esegui il bounce del progetto o della sezione", "Bounce Project or Section").into(),
            Action::Duplicate => tx("Duplica regioni", "Repeat Regions").into(),
            Action::LoopRegion => tx("Loop regione on/off", "Toggle Region Loop").into(),
            Action::MuteRegion => tx("Mute regione on/off", "Mute/Unmute Region").into(),
            Action::SplitAtPlayhead => tx("Dividi regioni al cursore", "Split Regions at Playhead").into(),
            Action::AddMarker => tx("Crea marcatore", "Create Marker").into(),
            Action::ZoomIn => tx("Zoom avanti", "Zoom In Horizontally").into(),
            Action::ZoomOut => tx("Zoom indietro", "Zoom Out Horizontally").into(),
            Action::CountIn => tx("Pre-conteggio on/off", "Toggle Count-in").into(),
            Action::Punch => tx("Punch automatico on/off", "Toggle Autopunch").into(),
            Action::MusicalTyping => tx("Tastiera musicale on/off", "Show/Hide Musical Typing").into(),
            Action::ImportAudio => tx("Importa file audio", "Import Audio File").into(),
            Action::NewAudioTrack => tx("Nuova traccia audio", "New Audio Track").into(),
            Action::CaptureRecording => tx("Acquisizione flashback", "Flashback Capture").into(),
            Action::FreeTempoRecording => tx("Registrazione ritmo libera", "Free Tempo Recording").into(),
            Action::DiscardRecording => tx("Scarta registrazione e torna all'ultima posizione di riproduzione", "Discard Recording and Return to Last Play Position").into(),
            Action::ReplaceToggle => tx("Sostituisci", "Replace").into(),
            Action::SpotErase => tx("Spot Erase", "Spot Erase").into(),
            Action::PrevTakeOrComp => tx("Seleziona take o comp precedente", "Select Previous Take or Comp").into(),
            Action::NextTakeOrComp => tx("Seleziona take o comp successivo", "Select Next Take or Comp").into(),
            Action::LowLatency => tx("Modalità di monitoraggio a bassa latenza", "Low Latency Monitoring Mode").into(),
            Action::QuickSwipe => tx("Attiva/disattiva composizione rapida con scorrimento", "Toggle Quick Swipe Comping").into(),
            Action::OnscreenKeyboard => tx("Mostra tastiera", "Show Keyboard").into(),
            Action::StepInputKeyboard => tx("Mostra tastiera di inserimento step", "Show Step Input Keyboard").into(),
            Action::AddToLoopLibrary => tx("Aggiungi regione alla libreria loop", "Add Region to Loop Library").into(),
            Action::ImportOther => tx("Importa altro…", "Import Other…").into(),
            Action::OpenTakeFolder => tx("Apri/chiudi cartella take", "Open/Close Take Folder").into(),

            Action::NoteRepeat => tx("Note Repeat on/off", "Toggle Note Repeat").into(),
            Action::StepInput => tx("Inserimento a passi (MIDI In) on/off", "Toggle MIDI Step Input").into(),
            Action::Browser => tx("Mostra/nascondi Browser", "Show/Hide Browsers").into(),
            Action::LoopBrowser => tx("Mostra/nascondi Browser dei loop", "Show/Hide Loop Browser").into(),
            Action::Copy => tx("Copia", "Copy").into(),
            Action::Cut => tx("Taglia", "Cut").into(),
            Action::Paste => tx("Incolla", "Paste").into(),
            Action::SelectAll => tx("Seleziona tutto", "Select All").into(),
            Action::Join => tx("Unisci regioni", "Join Regions").into(),
            Action::NewInstrumentTrack => tx("Nuova traccia di strumento software", "New Software Instrument Track").into(),
            Action::NewExternalMidiTrack => tx("Nuova traccia MIDI esterno", "New External MIDI Track").into(),
            Action::DeleteTrack => tx("Elimina traccia", "Delete Track").into(),
            Action::CreateStack => tx("Crea pila di tracce", "Create Track Stack").into(),
            Action::BounceInPlace => tx("Bounce in posizione", "Bounce Regions in Place").into(),
            Action::EditorToggle => tx("Mostra/nascondi editor", "Show/Hide Editor").into(),
            Action::TrackMute => tx("Mute traccia on/off", "Toggle Track Mute").into(),
            Action::TrackSolo => tx("Solo traccia on/off", "Toggle Track Solo").into(),
            Action::RecordEnable => tx("Abilita registrazione traccia", "Toggle Track Record Enable").into(),
            Action::InputMonitor => tx("Monitoraggio ingresso on/off", "Toggle Track Input Monitoring").into(),
            Action::PrevTrack => tx("Seleziona traccia precedente", "Select Previous Track").into(),
            Action::NextTrack => tx("Seleziona traccia successiva", "Select Next Track").into(),
            Action::PrevRegion => tx("Seleziona regione precedente", "Select Previous Region/Event").into(),
            Action::NextRegion => tx("Seleziona regione successiva", "Select Next Region/Event").into(),
            Action::TransposeUp => tx("Trasponi +1 semitono", "Transpose Region/Event +1 Semitone").into(),
            Action::TransposeDown => tx("Trasponi −1 semitono", "Transpose Region/Event −1 Semitone").into(),
            Action::NudgeLeft => tx("Sposta a sinistra (valore di spostamento)", "Nudge Region/Event Position Left by Nudge Value").into(),
            Action::NudgeRight => tx("Sposta a destra (valore di spostamento)", "Nudge Region/Event Position Right by Nudge Value").into(),
            Action::ZoomVIn => tx("Zoom verticale avanti", "Zoom In Vertically").into(),
            Action::ZoomVOut => tx("Zoom verticale indietro", "Zoom Out Vertically").into(),
            Action::RenameTrack => tx("Rinomina traccia", "Rename Track").into(),
            Action::FlattenTakes => tx("Appiattisci cartella take", "Flatten Take Folder").into(),
            Action::NewAlternative => tx("Nuova alternativa di traccia", "New Track Alternative").into(),
            Action::RenameMarker => tx("Rinomina marcatore", "Rename Marker").into(),
            Action::DeleteMarker => tx("Elimina marcatore", "Delete Marker").into(),
            Action::PrevMarker => tx("Vai al marcatore precedente", "Go to Previous Marker").into(),
            Action::NextMarker => tx("Vai al marcatore successivo", "Go to Next Marker").into(),
            Action::LocatorsByRegions => tx("Imposta locatori sulle regioni e attiva ciclo", "Set Locators by Regions/Events and Enable Cycle").into(),
            Action::Settings => tx("Impostazioni", "Settings").into(),
            Action::KeyCommands => tx("Comandi da tastiera…", "Key Commands…").into(),
            Action::NewTracks => tx("Nuove tracce…", "New Tracks…").into(),
            Action::ShowAutomation => tx("Mostra/nascondi automazione", "Show/Hide Automation").into(),
            Action::ShowOutputTrack => tx("Mostra/nascondi traccia uscita", "Show/Hide Output Track").into(),
            Action::ConfigureGlobalTracks => tx("Configura tracce globali…", "Configure Global Tracks…").into(),
            Action::ShowArrangementTrack => tx("Mostra traccia arrangiamento", "Show Arrangement Track").into(),
            Action::ShowMarkerTrack => tx("Mostra Traccia marcatore", "Show Marker Track").into(),
            Action::ShowSignatureTrack => tx("Mostra traccia metro e armatura", "Show Signature Track").into(),
            Action::ShowChordTrack => tx("Mostra traccia Accordo", "Show Chord Track").into(),
            Action::ShowTempoTrack => tx("Mostra traccia ritmo", "Show Tempo Track").into(),
            Action::ShowVolumeTrack => tx("Mostra traccia volume", "Show Volume Track").into(),
            Action::OpenMovie => tx("Apri filmato…", "Open Movie…").into(),
            Action::RemoveMovie => tx("Rimuovi filmato", "Remove Movie").into(),
            Action::ShowMovieTrack => tx("Mostra/Nascondi traccia filmato", "Show/Hide Movie Track").into(),
            Action::ShowMovieWindow => tx("Mostra/Nascondi finestra filmato", "Show/Hide Movie Window").into(),
            Action::ImportMovieAudio => tx("Importa audio dal filmato", "Import Audio from Movie").into(),
            Action::ExportMovieAudio => tx("Esporta audio nel filmato", "Export Audio to Movie").into(),
            Action::CreateSceneMarkersAuto => tx("Crea marcatori di scena (intervallo automatico)", "Create Scene Markers (Auto Range)").into(),
            Action::RemoveSceneMarkersAuto => tx("Rimuovi marcatori di scena (intervallo automatico)", "Remove Scene Markers (Auto Range)").into(),
            Action::OpenSmartTempo => tx("Apri editor “Ritmo smart”", "Open Smart Tempo Editor").into(),
            Action::TempoOperations => tx("Operazioni sul ritmo…", "Tempo Operations…").into(),
            Action::OpenScoreEditor => tx("Apri editor partitura", "Open Score Editor").into(),
            Action::ShowFlex => tx("Mostra/nascondi Flex Pitch/Time", "Show/Hide Flex Pitch/Time").into(),
            Action::SmartControls => tx("Mostra/nascondi Smart Controls", "Show/Hide Smart Controls").into(),
            Action::ExportTrack => tx("Esporta traccia come file audio", "Export Track as Audio File").into(),
            Action::ExportAllTracks => tx("Esporta tutte le tracce come file audio", "Export All Tracks as Audio Files").into(),
            Action::DuplicateTrack => tx("Nuova traccia con impostazioni duplicate", "New Track With Duplicate Settings").into(),
            Action::DuplicateTrackContent => tx("Nuova traccia con impostazioni e contenuti duplicati", "New Track With Duplicate Settings and Content").into(),
            Action::NewTrackSameChannel => tx("Nuova traccia con lo stesso channel strip/strumento", "New Track with Same Channel Strip/Instrument").into(),
            Action::NewTrackNextChannel => tx("Nuova traccia con canale successivo", "New Track With Next Channel").into(),
            Action::NewTrackSelRegions => tx("Nuova traccia per le regioni selezionate", "New Track For Selected Regions").into(),
            Action::NewTrackOverlapped => tx("Nuova traccia per le regioni sovrapposte", "New Track For Overlapped Regions").into(),
            Action::DeleteUnusedTracks => tx("Elimina tracce non usate", "Delete Unused Tracks").into(),
            Action::SearchTrack => tx("Cerca e seleziona traccia", "Search and Select Track").into(),
            Action::ConfigureHeader => tx("Configura intestazione traccia", "Configure Track Header").into(),
            Action::ToggleHideView => tx("Mostra/nascondi vista", "Toggle Hide View").into(),
            Action::HideSelected => tx("Nascondi/mostra tracce selezionate", "Hide/Show Selected Tracks").into(),
            Action::UnhideAll => tx("Mostra tutte le tracce", "Unhide All Tracks").into(),
            Action::TrackOnOff => tx("Traccia accesa/spenta", "Toggle Track On").into(),
            Action::TrackProtect => tx("Proteggi traccia", "Toggle Track Protection").into(),
            Action::TrackFreeze => tx("Freeze traccia", "Toggle Track Freeze").into(),
            Action::AssignTrackColor => tx("Mostra/nascondi colori", "Show/Hide Colors").into(),
            Action::ZoomFocusedTrack => tx("Zoom sulla traccia con il fuoco", "Toggle Zoom Focused Track or Row").into(),
            Action::TrackZoomIn => tx("Zoom individuale traccia avanti", "Individual Track Zoom In").into(),
            Action::TrackZoomOut => tx("Zoom individuale traccia indietro", "Individual Track Zoom Out").into(),
            Action::TrackZoomReset => tx("Ripristina zoom individuale", "Reset Individual Track Zoom").into(),
            Action::TrackZoomResetAll => tx("Ripristina zoom individuale di tutte le tracce", "Individual Track Zoom Reset for All Tracks").into(),
            Action::FolderStack => tx("Crea stack cartella", "Create Folder Stack").into(),
            Action::SummingStack => tx("Crea stack di somma", "Create Summing Stack").into(),
            Action::FlattenStack => tx("Compatta pila", "Flatten Stack").into(),
            Action::OpenStack => tx("Apri stack di tracce", "Open Track Stack").into(),
            Action::CloseStack => tx("Chiudi stack di tracce", "Close Track Stack").into(),
            Action::BounceTracksInPlace => tx("Bounce tracce in posizione", "Bounce Tracks in Place").into(),
            Action::BounceAllInPlace => tx("Bounce e sostituisci tutte le tracce", "Bounce and Replace All Tracks").into(),
            Action::ExportRegions => tx("Esporta regioni come file audio", "Export Regions as Audio Files").into(),
            Action::ExportMidi => tx("Esporta selezione come file MIDI", "Export Selection as MIDI File").into(),
            Action::ClearRecallSolo => tx("Cancella/richiama solo", "Clear/Recall Solo").into(),
            Action::MuteOffAll => tx("Disattiva tutti i mute", "Mute Off for All").into(),
            Action::SoloSelectedRegions => tx("Solo delle tracce delle regioni selezionate", "Toggle Solo Tracks of Selected Regions").into(),
            Action::OpenMainWindow => tx("Apri finestra principale", "Open Main Window").into(),
            Action::OpenMixer => tx("Apri mixer", "Open Mixer").into(),
            Action::OpenPianoRoll => tx("Apri “Piano roll”", "Open Piano Roll").into(),
            Action::OpenAudioFileEditor => tx("Apri editor file audio", "Open Audio File Editor").into(),
            Action::OpenEventList => tx("Apri elenco eventi", "Open Event List").into(),
            Action::OpenProjectAudio => tx("Apri audio progetto", "Open Project Audio").into(),
            Action::OpenEnvironment => tx("Apri Ambiente MIDI", "Open MIDI Environment").into(),
            Action::ToggleEnvironment => tx("Mostra/nascondi ambiente", "Show/Hide Environment").into(),
            Action::OpenTempoList => tx("Apri “Elenco ritmo”…", "Open Tempo List").into(),
            Action::ListEditors => tx("Mostra editor elenchi", "Show List Editors").into(),
            Action::NotePad => tx("Mostra blocchi note", "Show Note Pads").into(),
            Action::UndoHistory => tx("Cronologia annullamenti…", "Undo History…").into(),
            Action::CloseWindow => tx("Chiudi finestra", "Close Window").into(),
            Action::RegionInspectorFloat => tx("Inspector della regione mobile", "Region Inspector Float").into(),
            Action::ProjectInfo => tx("Informazioni progetto", "Project Information").into(),
            Action::SaveZoom1 => tx("Salva zoom 1", "Save as Zoom 1").into(),
            Action::SaveZoom2 => tx("Salva zoom 2", "Save as Zoom 2").into(),
            Action::SaveZoom3 => tx("Salva zoom 3", "Save as Zoom 3").into(),
            Action::RecallZoom1 => tx("Richiama zoom 1", "Recall Zoom 1").into(),
            Action::RecallZoom2 => tx("Richiama zoom 2", "Recall Zoom 2").into(),
            Action::RecallZoom3 => tx("Richiama zoom 3", "Recall Zoom 3").into(),
            Action::CatchPlayhead => tx("Catch (segui il cursore)", "Catch Playhead Position").into(),
            Action::ScrollInPlay => tx("Riproduzione con scorrimento", "Scroll in Play").into(),
            Action::SofToggle => tx("Attiva/disattiva mandate sui fader", "Toggle Sends on Faders").into(),
            Action::SofNext => tx("Mandate sui fader - Mandata successiva", "Sends on Faders - Next Send").into(),
            Action::SofPrev => tx("Mandate sui fader - Mandata precedente", "Sends on Faders - Previous Send").into(),
            Action::SofCycle => tx("Mandate sui fader - Scorri tra le mandate", "Sends on Faders - Cycle Through Sends").into(),
            Action::SofCycleReturns => tx("Mandate sui fader - Scorri tra i ritorni", "Sends on Faders - Cycle Through Returns").into(),
            Action::NewEmptyProject => tx("Nuovo progetto vuoto", "New Empty Project").into(),
            Action::ProjectSettings => tx("Impostazioni progetto", "Project Settings").into(),
            Action::CloseProject => tx("Chiudi progetto", "Close Project").into(),
            Action::SaveTemplate => tx("Salva come modello", "Save As Template").into(),
            Action::Import => tx("Importa", "Import").into(),
            Action::GoToPosition => tx("Vai a posizione", "Go to Position").into(),
            Action::PlayFromSelection => tx("Riproduci dalla selezione", "Play from Selection").into(),
            Action::GoToLeftLocator => tx("Vai al localizzatore sinistro", "Go to Left Locator").into(),
            Action::GoToRightLocator => tx("Vai al localizzatore destro", "Go to Right Locator").into(),
            Action::GoToSelectionStart => tx("Vai a inizio selezione", "Go to Selection Start").into(),
            Action::GoToSelectionEnd => tx("Vai alla fine della selezione", "Go to Selection End").into(),
            Action::GoToLastRegionEnd => tx("Vai alla fine dell'ultima regione", "Go to End of Last Region").into(),
            Action::LocatorsExact => tx("Imposta locatori sulle regioni (senza arrotondare)", "Set Locators by Regions/Events/Marquee and Enable Cycle").into(),
            Action::LocatorsForward => tx("Sposta avanti localizzatori della lunghezza del ciclo", "Move Locators Forward by Cycle Length").into(),
            Action::LocatorsBackward => tx("Sposta indietro localizzatori della lunghezza del ciclo", "Move Locators Backwards by Cycle Length").into(),
            Action::SkipCycle => tx("Salta ciclo", "Skip Cycle").into(),
            Action::Panic => tx("Note-off su tutti i canali (Panic)", "Send Discrete Note Offs (Panic)").into(),
            Action::PasteReplace => tx("Incolla e sostituisci", "Paste Replace").into(),
            Action::PasteOriginal => tx("Incolla in posizione originale", "Paste at Original Position").into(),
            Action::SelectInsideLocators => tx("Seleziona tutto all'interno dei localizzatori", "Select All Inside Locators").into(),
            Action::SelectEmptyRegions => tx("Regioni vuote", "Empty Regions").into(),
            Action::SelectOverlapped => tx("Seleziona regioni sovrapposte", "Select Overlapped Regions").into(),
            Action::SelectMuted => tx("Seleziona regioni mute", "Select Muted Regions").into(),
            Action::HideUnselected => tx("Nascondi traccia non selezionata", "Hide Unselected Track").into(),
            Action::SaveHeaderDefault => tx("Salva come impostazioni di default dell'utente", "Store as User Defaults").into(),
            Action::ApplyHeaderDefault => tx("Applica impostazioni di default dell'utente", "Apply User Defaults").into(),
            Action::ResetHeaderDefault => tx("Ripristina default", "Revert to Defaults").into(),
            Action::QuickHelp => tx("Aiuto rapido", "Quick Help").into(),
            Action::SelectionProcessingAgain => tx("Applica di nuovo elaborazione sulla selezione", "Apply Selection-Based Processing Again").into(),
            Action::SelectionProcessing => tx("Elaborazione basata sulla selezione", "Show/Hide Selection-based Processing").into(),
            Action::ArticulationEditor => tx("Articulation Set Editor", "Articulation Set Editor").into(),
            Action::SelectSameArticulation => tx("Seleziona la stessa articolazione", "Select Same Articulation").into(),
            Action::DeselectAll => tx("Deseleziona tutto", "Deselect All").into(),
            Action::InvertSelection => tx("Inverti selezione", "Invert Selection").into(),
            Action::SnapToggle => tx("Aggancio alla griglia on/off", "Toggle Snap to Grid").into(),
            Action::SelectAllFollowing => tx("Seleziona tutti gli elementi successivi", "Select All Following").into(),
            Action::SelectAllFollowingSameTrack => tx("Seleziona tutti i successivi della stessa traccia", "Select All Following of Same Track").into(),
            Action::SelectSameColored => tx("Seleziona regioni dello stesso colore", "Select Same-Colored Regions").into(),
            Action::SelectEqual => tx("Seleziona regioni uguali", "Select Equal Regions").into(),
            Action::SelectSimilar => tx("Seleziona regioni simili", "Select Similar Regions").into(),
            Action::SelectFirst => tx("Seleziona la prima", "Select First").into(),
            Action::SelectLast => tx("Seleziona l'ultima", "Select Last").into(),
            Action::MoveToPlayhead => tx("Sposta regione/evento sulla posizione della testina", "Move Region/Event to Playhead Position").into(),
            Action::MoveToPlayheadNext => tx("Sposta sulla testina e seleziona la successiva", "Move to Playhead Position and Select Next").into(),
            Action::StartToPlayhead => tx("Imposta inizio regione sulla testina", "Set Region Start to Playhead Position").into(),
            Action::EndToPlayhead => tx("Imposta fine regione sulla testina", "Set Region End to Playhead Position").into(),
            Action::NudgeLengthLeft => tx("Accorcia della durata di spostamento", "Nudge Region Length Left by Nudge Value").into(),
            Action::NudgeLengthRight => tx("Allunga della durata di spostamento", "Nudge Region Length Right by Nudge Value").into(),
            Action::SlipLeft => tx("Scorri a sinistra", "Slip Left by Nudge Value").into(),
            Action::SlipRight => tx("Scorri a destra", "Slip Right by Nudge Value").into(),
            Action::RotateLeft => tx("Ruota a sinistra", "Rotate Left by Nudge Value").into(),
            Action::RotateRight => tx("Ruota a destra", "Rotate Right by Nudge Value").into(),
            Action::ShuffleLeft => tx("Ridistribuisci a sinistra", "Shuffle Left").into(),
            Action::ShuffleRight => tx("Ridistribuisci a destra", "Shuffle Right").into(),
            Action::MoveToSelectedTrack => tx("Sposta alla traccia selezionata", "Move Selected Regions to Focused Track").into(),
            Action::MoveToRecordedPosition => tx("Sposta alla posizione registrata", "Move Region to Recorded Position").into(),
            Action::CutSection => tx("Taglia sezione tra i localizzatori", "Cut Section Between Locators").into(),
            Action::CopySection => tx("Copia sezione tra i localizzatori", "Copy Section Between Locators").into(),
            Action::InsertSilence => tx("Inserisci silenzio tra localizzatori", "Insert Silence Between Locators").into(),
            Action::InsertSection => tx("Inserisci sezione sulla testina", "Insert Section at Playhead").into(),
            Action::RepeatSection => tx("Ripeti sezione tra i localizzatori", "Repeat Section Between Locators").into(),
            Action::RemoveOverlaps => tx("Rimuovi sovrapposizioni", "Remove Overlaps").into(),
            Action::TrimEndToNext => tx("Fine regione alla regione successiva", "Trim Region End to Next Region").into(),
            Action::FillWithinLocators => tx("Riempi tra i localizzatori", "Trim Regions to Fill within Locators").into(),
            Action::CropOutsideLocators => tx("Ritaglia fuori dai localizzatori o dalla selezione", "Crop Regions outside Locators or Marquee Selection").into(),
            Action::OptimalLengths => tx("Imposta lunghezze ottimali arrotondate alla misura", "Set Optimal Region Lengths Rounded by Bar").into(),
            Action::SplitByLocators => tx("Dividi regioni ai localizzatori o alla selezione", "Split Regions at Locators or Marquee Selection").into(),
            Action::SeparateByPitch => tx("Separa eventi MIDI per tono", "Separate MIDI Events by Note Pitch").into(),
            Action::SeparateByChannel => tx("Separa eventi MIDI per canale", "Separate MIDI Events by Event Channel").into(),
            Action::JoinPerTrack => tx("Unisci per tracce", "Join Regions per Tracks").into(),
            Action::LoopsToRegions => tx("Converti loop in regioni", "Convert Loops to Regions").into(),
            Action::RepetitionsToLoops => tx("Converti ripetizioni in loop", "Convert Repetitions to Loops").into(),
            Action::LengthChange => tx("Cambia lunghezza…", "Change Length…").into(),
            Action::LengthDouble => tx("Raddoppia lunghezza", "Double Length").into(),
            Action::LengthHalve => tx("Dimezza lunghezza", "Halve Length").into(),
            Action::RepeatMultiple => tx("Ripeti più volte…", "Repeat Multiple…").into(),
            Action::DeleteAndMove => tx("Elimina e sposta", "Delete and Move").into(),
            Action::PasteMultiple => tx("Incolla più volte…", "Paste Multiple…").into(),
            Action::MakeAlias => tx("Crea alias", "Make Alias").into(),
            Action::AliasToCopy => tx("Converti alias in copia della regione", "Convert Alias to a Region Copy").into(),
            Action::SelectAliases => tx("Seleziona tutti gli alias della regione", "Select All Aliases of Region").into(),
            Action::SelectOriginal => tx("Seleziona l'originale", "Select Original").into(),
            Action::SelectOrphanAliases => tx("Seleziona alias orfani", "Select Orphan Aliases").into(),
            Action::DeleteOrphanAliases => tx("Elimina alias orfani", "Delete Orphan Aliases").into(),
            Action::ReassignAlias => tx("Riassegna alias", "Re-Assign Alias").into(),
            Action::ColorByTrack => tx("Colora regioni con il colore della traccia", "Color Regions by Track Color").into(),
            Action::ColorTracksByRegion => tx("Colora tracce con il colore delle regioni", "Color Tracks by Region Color").into(),
            Action::NormalizeRegionGain => tx("Normalizza guadagno regione", "Normalize Region Gain").into(),
            Action::ApplyParamsPermanently => tx("Applica tutti i parametri in modo permanente", "Apply All Region Parameters Permanently").into(),
            Action::ApplyParamsExceptDelay => tx("Applica tutti tranne canale e ritardo", "Apply All except Channel & Delay").into(),
            Action::ApplyQuantization => tx("Applica quantizzazione in modo permanente", "Apply Quantization Permanently").into(),
            Action::Dequantize => tx("Dequantizza", "Dequantize").into(),
            Action::RemoveSilence => tx("Rimuovi silenzio dalla regione audio…", "Remove Silence from Audio Region…").into(),
            Action::ReverseToggle => tx("Al contrario on/off", "Reverse On/Off").into(),
            Action::RenameRegion => tx("Rinomina regioni", "Rename Regions").into(),
            Action::NameRegionsByTrack => tx("Nomina regioni con il nome della traccia", "Name Regions by Track Name").into(),
            Action::NameTracksByRegion => tx("Nomina tracce con il nome delle regioni", "Name Tracks by Region Name").into(),
            Action::TimeStretchToLocators => tx("Allunga/accorcia la regione ai localizzatori", "Time Stretch Region Length to Locators").into(),
            Action::TimeStretchToBar => tx("Allunga/accorcia la regione alla misura più vicina", "Time Stretch Region Length to Nearest Bar").into(),
            Action::ApplyLastFade => tx("Applica di nuovo l'ultima dissolvenza", "Apply Last Edited Fade Again").into(),
            Action::ApplyDefaultCrossfade => tx("Applica dissolvenza incrociata di default", "Apply Default Crossfade").into(),
            Action::NudgeTick => tx("Valore di spostamento: tick", "Set Nudge Value to Tick").into(),
            Action::NudgeDivision => tx("Valore di spostamento: divisione", "Set Nudge Value to Division").into(),
            Action::NudgeBeat => tx("Valore di spostamento: battito", "Set Nudge Value to Beat").into(),
            Action::NudgeBar => tx("Valore di spostamento: misura", "Set Nudge Value to Bar").into(),
            Action::NudgeFrame => tx("Valore di spostamento: fotogramma SMPTE", "Set Nudge Value to SMPTE Frame").into(),
            Action::NudgeHalfFrame => tx("Valore di spostamento: 0,5 fotogrammi SMPTE", "Set Nudge Value to 0.5 SMPTE Frame").into(),
            Action::NudgeSample => tx("Valore di spostamento: campione", "Set Nudge Value to Sample").into(),
            Action::Nudge1ms => tx("Valore di spostamento: 1 ms", "Set Nudge Value to 1 ms").into(),
            Action::Nudge10ms => tx("Valore di spostamento: 10 ms", "Set Nudge Value to 10 ms").into(),
            Action::MarqueeRuler => tx("Righello selezione a cornice", "Marquee Ruler").into(),
            Action::ToggleLiveLoops => tx("Alterna Tracce/Live Loops", "Toggle Tracks/Live Loops").into(),
            Action::AutoZoom => tx("Zoom automatico orizzontale", "Horizontal Auto Zoom").into(),
            Action::SnapZeroCrossings => tx("Aggancia le modifiche agli zero crossing", "Snap Edits to Zero Crossings").into(),
            Action::PackFolder => tx("Crea cartella", "Pack Folder").into(),
            Action::UnpackFolderNew => tx("Estrai cartella in nuove tracce", "Unpack Folder to New Tracks").into(),
            Action::UnpackFolderExisting => tx("Estrai cartella in tracce esistenti", "Unpack Folder to Existing Tracks").into(),
            Action::GoIntoFolder => tx("Vai nella cartella o nella regione", "Go Into Folder or Region").into(),
            Action::GoOutOfFolder => tx("Esci dalla cartella o dalla regione", "Go Out of Folder or Region").into(),
            Action::MakeGroove => tx("Crea template groove", "Make Groove Template").into(),
            Action::RewindFrame => tx("Indietro di un fotogramma", "Rewind One Frame").into(),
            Action::ForwardFrame => tx("Avanti di un fotogramma", "Forward One Frame").into(),
            Action::PickupClock => tx("Sposta regione/evento sulla posizione della testina (Pickup Clock)", "Move Region/Event to Playhead Position (Pickup Clock)").into(),
            Action::PickupClockNext => tx("Sposta regione/evento sulla testina e seleziona il successivo (Pickup Clock+)", "Move Region/Event to Playhead Position and Select Next Region/Event (Pickup Clock+)").into(),
            Action::OpenAutomationSettings => tx("Apri Impostazioni automazione", "Open Automation Settings").into(),
            Action::OpenExternalEditor => tx("Apri nell'editor di campioni esterno", "Open in External Sample Editor").into(),
            Action::ResetControllers => tx("Invia controller di reset", "Send Reset Controllers").into(),
            Action::OpenControllerAssignments => tx("Apri Assegnazioni controller", "Open Controller Assignments").into(),
            Action::LearnControllerAssignment => tx("Apprendi nuova assegnazione controller", "Learn new Controller Assignment").into(),
            Action::OpenControlSurfaceSetup => tx("Apri Configurazione superfici di controllo", "Open Control Surfaces Setup").into(),
            Action::BypassControlSurfaces => tx("Ignora tutte le superfici di controllo", "Bypass All Control Surfaces").into(),
            Action::NewSessionPlayerTrack => tx("Nuova traccia SI Session Player…", "New Session Player SI Track…").into(),
            Action::ShowBeatMapTrack => tx("Mostra/nascondi traccia mappatura battiti", "Show/Hide Beat Mapping Track").into(),
            Action::GoToMarkerNumber => tx("Vai al numero di marcatore…", "Go to Marker Number…").into(),
            Action::ScrollToSelection => tx("Scorri fino alla selezione", "Scroll to Selection").into(),
            Action::MarkersForSelection => tx("Crea marcatore per regione/selezione a cornice", "Create Marker for Region/Marquee Selection").into(),
            Action::AddMarkerUnrounded => tx("Crea marcatore senza arrotondamento", "Create Marker without Rounding").into(),
            Action::AutoPoint1 => tx("Crea 1 punto di automazione ai bordi della regione", "Create 1 Automation Point at Region Borders").into(),
            Action::AutoPoint2 => tx("Crea 2 punti di automazione ai bordi della regione", "Create 2 Automation Points at Region Borders").into(),
            Action::AutoTrackToRegionVisible => tx("Converti automazioni visibili della traccia in automazioni delle regioni", "Convert Visible Track Automation to Region Automation").into(),
            Action::AutoRegionToTrackVisible => tx("Converti automazioni visibili delle regioni in automazioni della traccia", "Convert Visible Region Automation to Track Automation").into(),
            Action::AutoTrackToRegionAll => tx("Converti tutte le automazioni delle tracce in automazioni delle regioni", "Convert All Track Automation to Region Automation").into(),
            Action::AutoRegionToTrackAll => tx("Converti tutte le automazioni delle regioni in automazioni delle tracce", "Convert All Region Automation to Track Automation").into(),
            Action::DeleteVisibleAutomation => tx("Elimina automazioni visibili sulle tracce selezionate", "Delete Visible Automation on Selected Tracks").into(),
            Action::DeleteAllAutomationSel => tx("Elimina tutte le automazioni sulle tracce selezionate", "Delete All Automation on Selected Tracks").into(),
            Action::DeleteOrphanAutomation => tx("Elimina automazione non collegata sulle tracce selezionate", "Delete Orphaned Automation on Selected Tracks").into(),
            Action::DeleteRedundantAutomation => tx("Elimina punti di automazione ridondanti", "Delete Redundant Automation Points").into(),
            Action::AutomationQuickAccess => tx("Abilita accesso rapido alle automazioni", "Enable Automation Quick Access").into(),
            Action::GroupSettings => tx("Apri impostazioni gruppo", "Open Group Settings").into(),
            Action::GroupsActive => tx("Attiva/disattiva gruppi", "Toggle Groups Active").into(),
            Action::SearchPlugin => tx("Cerca e aggiungi plugin…", "Search and Add Plug-in…").into(),
            Action::ToggleToolbar => tx("Mostra/nascondi barra strumenti", "Show/Hide Toolbar").into(),
            Action::ShowColors => tx("Mostra/nascondi colori", "Show/Hide Colors").into(),
            Action::FullScreen => tx("Modalità a tutto schermo", "Full Screen").into(),
            Action::MinimizeWindow => tx("Contrai finestra", "Minimize Window").into(),
            Action::MinimizeAll => tx("Contrai tutte le finestre", "Minimize All Windows").into(),
            Action::ZoomWindow => tx("Ridimensiona finestra", "Zoom Window").into(),
            Action::ZoomAll => tx("Ridimensiona tutte le finestre", "Zoom All Windows").into(),
            Action::OpenSmartControls => tx("Apri Smart Control", "Open Smart Controls").into(),
            Action::OpenStepSequencer => tx("Apri step sequencer", "Open Step Sequencer").into(),
            Action::SingleGlobalTrack => tx("Mostra traccia globale singola", "Show Single Global Track").into(),
            Action::OpenMidiTransform => tx("Apri trasformazione MIDI", "Open MIDI Transform").into(),
            Action::EventFloat => tx("Mostra/nascondi finestra fluttuante Evento", "Show/Hide Event Float").into(),
            Action::TogglePluginWindows => tx("Mostra/nascondi tutte le finestre dei plugin", "Show/Hide All Plug-in Windows").into(),
            Action::CopyToLiveLoopsScene => tx("Copia in scena Live Loops", "Copy to Live Loops Scene").into(),
            Action::Quit => tx("Esci da Sonora", "Quit Sonora").into(),
            Action::Print => tx("Stampa", "Print").into(),
            Action::AudioToNewRegions => tx("Converti regioni audio in nuove regioni", "Convert Audio Regions to New Regions").into(),
            Action::AudioToNewFiles => tx("Converti regioni audio in nuovi file audio", "Convert Audio Regions to New Audio Files").into(),
            Action::DeleteDuplicateEvents => tx("Elimina eventi MIDI duplicati", "Delete Duplicate MIDI Events").into(),
            Action::InsertSceneAtPlayhead => tx("Inserisci scena in corrispondenza della testina", "Insert Scene at Playhead").into(),
            Action::ShowTempoList => tx("Mostra elenco ritmo", "Show Tempo List").into(),
            Action::TransposeOctUp => tx("Trasponi di +12 semitoni", "Transpose +12 Semitones").into(),
            Action::TransposeOctDown => tx("Trasponi di -12 semitoni", "Transpose -12 Semitones").into(),
            Action::SelectHighest => tx("Seleziona note più alte", "Select Highest Notes").into(),
            Action::SelectLowest => tx("Seleziona note più basse", "Select Lowest Notes").into(),
            Action::SelectSameChannel => tx("Seleziona stesso canale MIDI", "Select Same MIDI Channel").into(),
            Action::SelectSameSubposition => tx("Seleziona stessa sottoposizione", "Select Same Subposition").into(),
            Action::ScoreSettings(n) => {
                let names = crate::scorecfg::tab_names();
                engine::tf!("Impostazioni: {}", "Settings: {}", names.get(n as usize).copied().unwrap_or(""))
            }
            Action::Screenset(n) => engine::tf!("Screenset {n}", "Screenset {n}"),
            Action::LiveLoops(n) => crate::liveloops::cmd_label(n).into(),
            Action::SearchBrowser => tx("Cerca nel browser", "Search in Browser").into(),
            Action::BrowserInstruments => tx("Mostra strumenti nel browser", "Show Instruments in Browser").into(),
            Action::BrowserEffects => tx("Mostra effetti nel browser", "Show Effects in Browser").into(),
            Action::RemoveBypassedSends => tx("Rimuovi le mandate ignorate", "Remove Bypassed Sends").into(),
            Action::StemSplitter => tx("Separatore stem…", "Stem Splitter…").into(),
            Action::StemPreset(n) => engine::tf!("Separatore stem preset {}", "Stem Splitter Preset {}", n + 1),
            Action::NarrowStrips => tx("Attiva channel strip strette/ampie", "Toggle Narrow/Wide Channel Strips").into(),
            Action::StepRandomSteps => tx("Rendi casuali valori della modalità di modifica attuali per gli step selezionati", "Randomize Current Edit Mode Values for Selected Steps").into(),
            Action::StepRandomRows => tx("Rendi casuali valori della modalità di modifica attuali per le righe selezionate", "Randomize Current Edit Mode Values for Selected Rows").into(),
            Action::StepRandomAll => tx("Rendi casuali valori della modalità di modifica attuali per tutte le righe", "Randomize Current Edit Mode Values for All Rows").into(),
            Action::SaveAsPatch => tx("Salva come patch", "Save as Patch").into(),
            Action::UseAsDefaultPatch => tx("Usa come patch di default", "Use as Default Patch").into(),
            Action::Browser13(n) => crate::browser13::cmd_label(n).into(),
        }
    }

    /// Azione dal nome (formato Debug, es. «Screenset(3)»), usato dal catalogo e dai file dei set.
    pub fn from_name(s: &str) -> Option<Action> {
        Action::all().into_iter().find(|a| format!("{a:?}") == s)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    pub key: String,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
    /// «Impara per posizione»: vale il tasto fisico (posizione sulla tastiera), non l'etichetta.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pos: bool,
}

impl Binding {
    pub fn new(key: Key, ctrl: bool, shift: bool, alt: bool) -> Binding {
        Binding { key: key.name().to_string(), ctrl, shift, alt, pos: false }
    }
    /// Stessa combinazione (senza badare a etichetta/posizione).
    pub fn same(&self, o: &Binding) -> bool {
        self.key == o.key && self.ctrl == o.ctrl && self.shift == o.shift && self.alt == o.alt
    }
    pub fn shortcut(&self) -> Option<KeyboardShortcut> {
        let key = Key::from_name(&self.key)?;
        let mut m = Modifiers::NONE;
        if self.ctrl {
            m = m | Modifiers::COMMAND;
        }
        if self.shift {
            m = m | Modifiers::SHIFT;
        }
        if self.alt {
            m = m | Modifiers::ALT;
        }
        Some(KeyboardShortcut::new(m, key))
    }
    pub fn text(&self) -> String {
        let mut s = String::new();
        if self.pos {
            s += "⌖";
        }
        if self.ctrl {
            s += "Ctrl+";
        }
        if self.shift {
            s += "Shift+";
        }
        if self.alt {
            s += "Alt+";
        }
        s + &self.key
    }
    fn weight(&self) -> u8 {
        self.ctrl as u8 + self.shift as u8 + self.alt as u8
    }
}

/// Scorciatoie predefinite: quelle di Logic Pro con Comando → Ctrl, Opzione → Alt, Control → Ctrl+Alt.
pub fn defaults() -> BTreeMap<Action, Binding> {
    use Key::*;
    let b = |k, c, s, a| Binding::new(k, c, s, a);
    let mut m = BTreeMap::new();
    m.insert(Action::PlayStop, b(Space, false, false, false));
    m.insert(Action::ToStart, b(Enter, false, false, false));
    m.insert(Action::Record, b(R, false, false, false));
    m.insert(Action::Cycle, b(C, false, false, false));
    m.insert(Action::Metronome, b(K, false, false, false));
    m.insert(Action::PrevBar, b(Comma, false, false, false));
    m.insert(Action::NextBar, b(Period, false, false, false));
    m.insert(Action::Delete, b(Delete, false, false, false));
    m.insert(Action::Quantize, b(Q, false, false, false));
    m.insert(Action::PianoRoll, b(P, false, false, false));
    m.insert(Action::Mixer, b(X, false, false, false));
    m.insert(Action::ToolMenu, b(T, false, false, false));
    m.insert(Action::GlobalTracks, b(G, false, false, false));
    m.insert(Action::Inspector, b(I, false, false, false));
    // Logic 13: Browser unico B, Smart Control Y (prima Libreria Y e Smart Control B).
    m.insert(Action::Library, b(B, false, false, false));
    m.insert(Action::QuickHelp, b(Questionmark, false, true, false));
    m.insert(Action::PasteReplace, b(V, true, true, false));
    m.insert(Action::SelectInsideLocators, b(L, false, true, false));
    m.insert(Action::SelectOverlapped, b(O, false, true, false));
    m.insert(Action::SelectMuted, b(M, false, true, false));
    m.insert(Action::Undo, b(Z, true, false, false));
    m.insert(Action::Redo, b(Z, true, true, false));
    m.insert(Action::Save, b(S, true, false, false));
    m.insert(Action::SaveAs, b(S, true, true, false));
    m.insert(Action::Open, b(O, true, false, false));
    // Maiusc-Comando-O di Logic. (Apri filmato, Opzione-Comando-O, qui è già Allinea agli zero.)
    m.insert(Action::ShowMovieTrack, b(O, true, true, false));
    m.insert(Action::New, b(N, true, false, false));
    m.insert(Action::Export, b(B, true, false, false));
    m.insert(Action::Duplicate, b(R, true, false, false));
    // Logic 13: Attiva/disattiva loop = ⌃L (prima L, che ora passa dalla griglia Live Loops alle Tracce).
    m.insert(Action::LoopRegion, b(L, true, false, true));
    m.insert(Action::MuteRegion, b(M, true, false, true));
    m.insert(Action::SplitAtPlayhead, b(T, true, false, false));
    m.insert(Action::AddMarker, b(Quote, false, false, true));
    m.insert(Action::ZoomIn, b(ArrowRight, true, false, false));
    m.insert(Action::ZoomOut, b(ArrowLeft, true, false, false));
    // Logic 13: ⌘K apre la Superficie sonora; la tastiera musicale non ha più il tasto.
    m.insert(Action::OnscreenKeyboard, b(K, true, false, false));
    m.insert(Action::CountIn, b(K, false, true, false));
    m.insert(Action::Punch, b(P, true, false, true));
    m.insert(Action::ImportAudio, b(I, true, true, false));
    m.insert(Action::NewAudioTrack, b(A, true, false, true));
    m.insert(Action::CaptureRecording, b(R, false, true, false));
    m.insert(Action::FreeTempoRecording, b(R, true, true, true));
    m.insert(Action::DiscardRecording, b(Period, true, false, false));
    m.insert(Action::AddToLoopLibrary, b(O, true, true, true));
    m.insert(Action::ReplaceToggle, b(Slash, false, true, true));
    m.insert(Action::SpotErase, b(E, true, true, true));
    m.insert(Action::PrevTakeOrComp, b(ArrowUp, true, true, true));
    m.insert(Action::NextTakeOrComp, b(ArrowDown, true, true, true));
    m.insert(Action::LowLatency, b(L, true, true, true));
    m.insert(Action::QuickSwipe, b(Q, false, true, true));
    m.insert(Action::StepInputKeyboard, b(K, true, true, true));
    m.insert(Action::ImportOther, b(I, true, true, true));
    m.insert(Action::OpenTakeFolder, b(F, true, false, true));
    m.insert(Action::NoteRepeat, b(Enter, true, false, true));
    m.insert(Action::StepInput, b(K, true, false, true));
    // Logic 13: File di progetto O; il Browser Loop non c'è più (Browser unico).
    m.insert(Action::Browser, b(O, false, false, false));
    // Allinea modifiche al passaggio dallo zero (▴O).
    m.insert(Action::SnapZeroCrossings, b(O, true, false, true));
    m.insert(Action::Copy, b(C, true, false, false));
    m.insert(Action::Cut, b(X, true, false, false));
    m.insert(Action::Paste, b(V, true, false, false));
    m.insert(Action::SelectAll, b(A, true, false, false));
    m.insert(Action::Join, b(J, true, false, false));
    m.insert(Action::NewInstrumentTrack, b(S, true, false, true));
    m.insert(Action::NewExternalMidiTrack, b(X, true, false, true));
    // ⌘⌫ di Logic (menu Traccia ▸ Elimina traccia): Ctrl+Backspace.
    m.insert(Action::DeleteTrack, b(Backspace, true, false, false));
    m.insert(Action::DeleteUnusedTracks, b(Backspace, true, true, false));
    m.insert(Action::CreateStack, b(D, true, true, false));
    m.insert(Action::BounceInPlace, b(B, true, false, true));
    m.insert(Action::EditorToggle, b(E, false, false, false));
    m.insert(Action::TrackMute, b(M, false, false, false));
    m.insert(Action::TrackSolo, b(S, false, false, false));
    m.insert(Action::RecordEnable, b(R, true, false, true));
    // Registra nella cella ⌥R (menu contestuale della cella, contestuale_IT_liveloops_cella_vuota).
    m.insert(Action::LiveLoops(18), b(R, false, false, true));
    m.insert(Action::InputMonitor, b(I, true, false, true));
    m.insert(Action::PrevTrack, b(ArrowUp, false, false, false));
    m.insert(Action::NextTrack, b(ArrowDown, false, false, false));
    m.insert(Action::PrevRegion, b(ArrowLeft, false, false, false));
    m.insert(Action::NextRegion, b(ArrowRight, false, false, false));
    m.insert(Action::TransposeUp, b(ArrowUp, false, false, true));
    m.insert(Action::TransposeDown, b(ArrowDown, false, false, true));
    m.insert(Action::NudgeLeft, b(ArrowLeft, false, false, true));
    m.insert(Action::NudgeRight, b(ArrowRight, false, false, true));
    m.insert(Action::ZoomVIn, b(ArrowDown, true, false, false));
    m.insert(Action::ZoomVOut, b(ArrowUp, true, false, false));
    m.insert(Action::RenameTrack, b(Enter, false, true, false));
    m.insert(Action::FlattenTakes, b(U, false, true, true));
    m.insert(Action::NewAlternative, b(N, true, true, true));
    m.insert(Action::RenameMarker, b(Quote, false, true, false));
    m.insert(Action::DeleteMarker, b(Backspace, false, false, true));
    m.insert(Action::PrevMarker, b(Comma, false, false, true));
    m.insert(Action::NextMarker, b(Period, false, false, true));
    m.insert(Action::LocatorsByRegions, b(U, false, false, false));
    m.insert(Action::Settings, b(Comma, true, false, false));
    m.insert(Action::KeyCommands, b(K, false, false, true));
    m.insert(Action::NewTracks, b(N, true, false, true));
    m.insert(Action::ShowAutomation, b(A, false, false, false));
    // Manuale: Show/Hide Output Track = ⇧⌘M.
    m.insert(Action::ShowOutputTrack, b(M, true, true, false));
    // Traccia ▸ Tracce globali (Logic: ⌥G, ⇧⌘A, ⇧⌘K, ⇧⌘T).
    m.insert(Action::ConfigureGlobalTracks, b(G, false, false, true));
    m.insert(Action::ShowArrangementTrack, b(A, true, true, false));
    m.insert(Action::ShowMarkerTrack, b(K, true, true, false));
    m.insert(Action::ShowTempoTrack, b(T, true, true, false));
    // Logic 13: Mostra Flex Pitch/Time = F (prima ⌘F).
    m.insert(Action::ShowFlex, b(F, false, false, false));
    m.insert(Action::SmartControls, b(Y, false, false, false));
    m.insert(Action::ExportTrack, b(E, true, false, false));
    m.insert(Action::ExportAllTracks, b(E, true, true, false));
    m.insert(Action::DuplicateTrack, b(D, true, false, false));
    m.insert(Action::DuplicateTrackContent, b(D, true, true, true));
    m.insert(Action::NewTrackSameChannel, b(Enter, true, true, true));
    m.insert(Action::SearchTrack, b(T, true, false, true));
    m.insert(Action::ConfigureHeader, b(T, false, false, true));
    m.insert(Action::ToggleHideView, b(H, false, false, false));
    m.insert(Action::HideSelected, b(H, true, false, true));
    m.insert(Action::UnhideAll, b(H, true, true, true));
    m.insert(Action::TrackOnOff, b(M, false, false, true));
    m.insert(Action::AssignTrackColor, b(C, false, false, true));
    m.insert(Action::ZoomFocusedTrack, b(Z, true, false, true));
    m.insert(Action::TrackZoomIn, b(ArrowDown, true, false, true));
    m.insert(Action::TrackZoomOut, b(ArrowUp, true, false, true));
    m.insert(Action::TrackZoomReset, b(Backspace, true, false, true));
    m.insert(Action::TrackZoomResetAll, b(Backspace, true, true, true));
    // Logic 13: Crea cartella = ⌃⌥⇧F (prima ⇧⌘F); su Windows coincide con ⌃⇧F di «Seleziona tutto il
    // seguente sulla stessa traccia», che lo tiene (ordine della tabella): la cartella resta senza tasto.
    m.insert(Action::SummingStack, b(G, true, true, false));
    m.insert(Action::FlattenStack, b(U, true, true, false));
    m.insert(Action::BounceTracksInPlace, b(B, true, true, true));
    m.insert(Action::ExportMidi, b(E, true, false, true));
    m.insert(Action::ClearRecallSolo, b(S, false, false, true));
    m.insert(Action::MuteOffAll, b(M, true, true, true));
    m.insert(Action::OpenMainWindow, b(Num1, true, false, false));
    m.insert(Action::OpenMixer, b(Num2, true, false, false));
    m.insert(Action::OpenPianoRoll, b(Num4, true, false, false));
    m.insert(Action::OpenScoreEditor, b(Num5, true, false, false));
    m.insert(Action::OpenAudioFileEditor, b(Num6, true, false, false));
    m.insert(Action::OpenEventList, b(Num7, true, false, false));
    m.insert(Action::OpenProjectAudio, b(Num8, true, false, false));
    m.insert(Action::OpenTempoList, b(T, false, true, true));
    m.insert(Action::ListEditors, b(D, false, false, false));
    m.insert(Action::NotePad, b(P, true, true, true));
    // Logic 13 non mostra più il tasto nel menu, ma il comando da tastiera resta (catalogo).
    m.insert(Action::UndoHistory, b(Z, true, true, true));
    m.insert(Action::CloseWindow, b(W, true, false, false));
    m.insert(Action::RegionInspectorFloat, b(R, false, true, true));
    m.insert(Action::SaveZoom1, b(Num1, true, true, true));
    m.insert(Action::SaveZoom2, b(Num2, true, true, true));
    m.insert(Action::SaveZoom3, b(Num3, true, true, true));
    m.insert(Action::RecallZoom1, b(Num1, true, false, true));
    m.insert(Action::RecallZoom2, b(Num2, true, false, true));
    m.insert(Action::RecallZoom3, b(Num3, true, false, true));
    m.insert(Action::CatchPlayhead, b(Backtick, false, false, false));
    m.insert(Action::ScrollInPlay, b(Backtick, true, false, true));
    m.insert(Action::NewEmptyProject, b(N, true, true, false));
    m.insert(Action::ProjectSettings, b(P, false, false, true));
    m.insert(Action::CloseProject, b(W, true, false, true));
    m.insert(Action::Import, b(I, true, false, false));
    m.insert(Action::GoToPosition, b(Slash, false, false, false));
    m.insert(Action::PlayFromSelection, b(Space, false, true, false));
    m.insert(Action::GoToLeftLocator, b(Comma, true, true, true));
    m.insert(Action::GoToRightLocator, b(Period, true, true, true));
    m.insert(Action::GoToSelectionStart, b(Home, true, false, true));
    m.insert(Action::GoToSelectionEnd, b(End, true, false, true));
    m.insert(Action::GoToLastRegionEnd, b(Enter, false, false, true));
    m.insert(Action::LocatorsExact, b(U, true, false, false));
    m.insert(Action::LocatorsForward, b(Period, true, true, false));
    m.insert(Action::LocatorsBackward, b(Comma, true, true, false));
    m.insert(Action::SelectionProcessing, b(P, false, true, true));
    m.insert(Action::SelectSameArticulation, b(A, false, true, false));
    m.insert(Action::DeselectAll, b(D, false, true, false));
    m.insert(Action::InvertSelection, b(I, false, true, false));
    m.insert(Action::SnapToggle, b(G, true, false, false));

    for n in 1..=9u8 {
        let k = Key::from_name(&n.to_string()).unwrap_or(Num1);
        m.insert(Action::Screenset(n), b(k, false, false, false));
    }
    m.insert(Action::SelectAllFollowing, b(F, false, true, false));
    m.insert(Action::SelectAllFollowingSameTrack, b(F, true, true, true));
    m.insert(Action::SelectSameColored, b(C, false, true, false));
    m.insert(Action::SelectEqual, b(E, false, true, false));
    m.insert(Action::SelectSimilar, b(S, false, true, false));
    for (a, k) in windows_alternatives() {
        free(&mut m, a, k);
    }
    m.insert(Action::SelectFirst, b(Home, false, true, false));
    m.insert(Action::SelectLast, b(End, false, true, false));
    m.insert(Action::MoveToPlayhead, b(Semicolon, false, false, false));
    m.insert(Action::MoveToPlayheadNext, b(Semicolon, false, true, false));
    m.insert(Action::StartToPlayhead, b(OpenBracket, true, false, false));
    m.insert(Action::EndToPlayhead, b(CloseBracket, true, false, false));
    m.insert(Action::NudgeLengthLeft, b(ArrowLeft, false, true, true));
    m.insert(Action::NudgeLengthRight, b(ArrowRight, false, true, true));
    m.insert(Action::SlipLeft, b(ArrowLeft, true, false, true));
    m.insert(Action::SlipRight, b(ArrowRight, true, false, true));
    m.insert(Action::ShuffleLeft, b(OpenBracket, false, false, true));
    m.insert(Action::ShuffleRight, b(CloseBracket, false, false, true));
    m.insert(Action::MoveToSelectedTrack, b(T, true, true, true));
    m.insert(Action::InsertSection, b(V, true, false, true));
    m.insert(Action::RemoveOverlaps, b(Backslash, false, false, false));
    m.insert(Action::TrimEndToNext, b(Backslash, false, true, false));
    m.insert(Action::FillWithinLocators, b(Backslash, false, false, true));
    m.insert(Action::CropOutsideLocators, b(Backslash, true, false, false));
    m.insert(Action::OptimalLengths, b(Backslash, true, false, true));
    m.insert(Action::JoinPerTrack, b(J, false, false, false));
    // Logic 13: Converti loop in regioni = ⌃⌘L; su Windows coincide con ⌃L (Loop), che lo tiene.
    m.insert(Action::SelectAliases, b(A, false, true, true));
    m.insert(Action::ColorByTrack, b(C, false, true, true));
    m.insert(Action::ColorTracksByRegion, b(C, true, true, true));
    m.insert(Action::NormalizeRegionGain, b(G, true, false, true));
    m.insert(Action::Dequantize, b(Q, true, false, true));
    m.insert(Action::RenameRegion, b(N, false, true, false));
    m.insert(Action::NameRegionsByTrack, b(N, false, true, true));
    m.insert(Action::ApplyLastFade, b(X, false, true, true));
    m.insert(Action::OpenAutomationSettings, b(A, false, false, true));
    // Voci della barra dei menu (audit ax/menu): tasti di Logic convertiti, solo se liberi.
    free(&mut m, Action::NewSessionPlayerTrack, b(P, true, false, true));
    free(&mut m, Action::ShowBeatMapTrack, b(B, true, true, false));
    free(&mut m, Action::GoToMarkerNumber, b(Slash, false, false, true));
    free(&mut m, Action::ScrollToSelection, b(Backtick, false, true, false));
    free(&mut m, Action::MarkersForSelection, b(Quote, false, true, true));
    free(&mut m, Action::AddMarkerUnrounded, b(Quote, true, false, true));
    free(&mut m, Action::AutoPoint1, b(Num1, true, true, true));
    free(&mut m, Action::AutoPoint2, b(Num2, true, true, true));
    free(&mut m, Action::AutoTrackToRegionVisible, b(ArrowDown, true, false, true));
    free(&mut m, Action::AutoRegionToTrackVisible, b(ArrowUp, true, false, true));
    free(&mut m, Action::AutoTrackToRegionAll, b(ArrowDown, true, true, true));
    free(&mut m, Action::AutoRegionToTrackAll, b(ArrowUp, true, true, true));
    free(&mut m, Action::DeleteVisibleAutomation, b(Backspace, true, false, true));
    free(&mut m, Action::DeleteAllAutomationSel, b(Backspace, true, true, true));
    free(&mut m, Action::DeleteOrphanAutomation, b(Backspace, true, true, true));
    free(&mut m, Action::DeleteRedundantAutomation, b(Backspace, true, false, true));
    free(&mut m, Action::AutomationQuickAccess, b(A, true, false, true));
    free(&mut m, Action::GroupSettings, b(G, false, true, true));
    free(&mut m, Action::GroupsActive, b(G, false, true, false));
    free(&mut m, Action::SearchPlugin, b(P, true, false, true));
    free(&mut m, Action::ToggleToolbar, b(T, true, false, true));
    free(&mut m, Action::ShowColors, b(C, false, false, true));
    free(&mut m, Action::FullScreen, b(F11, false, false, false));
    free(&mut m, Action::MinimizeWindow, b(M, true, false, false));
    free(&mut m, Action::MinimizeAll, b(M, true, false, true));
    free(&mut m, Action::ZoomWindow, b(M, true, false, true));
    free(&mut m, Action::OpenStepSequencer, b(Num3, true, false, false));
    // Logic 13: ⌃⌥⌘G traccia globale singola, ⇧⌘C traccia Accordo.
    free(&mut m, Action::SingleGlobalTrack, b(G, true, false, true));
    free(&mut m, Action::ShowChordTrack, b(C, true, true, false));
    free(&mut m, Action::OpenMidiTransform, b(Num9, true, false, false));
    free(&mut m, Action::EventFloat, b(E, false, false, true));
    free(&mut m, Action::TogglePluginWindows, b(V, false, false, false));
    free(&mut m, Action::CopyToLiveLoopsScene, b(Home, true, false, false));
    free(&mut m, Action::Quit, b(Q, true, false, false));
    free(&mut m, Action::Print, b(P, true, false, false));
    free(&mut m, Action::AudioToNewRegions, b(R, true, false, true));
    free(&mut m, Action::AudioToNewFiles, b(F, true, false, true));
    free(&mut m, Action::DeleteDuplicateEvents, b(D, false, false, true));
    free(&mut m, Action::InsertSceneAtPlayhead, b(End, true, false, false));
    free(&mut m, Action::ShowTempoList, b(T, false, true, true));
    free(&mut m, Action::TransposeOctUp, b(ArrowUp, false, true, true));
    free(&mut m, Action::TransposeOctDown, b(ArrowDown, false, true, true));
    free(&mut m, Action::SelectHighest, b(ArrowUp, false, true, false));
    free(&mut m, Action::SelectLowest, b(ArrowDown, false, true, false));
    free(&mut m, Action::SelectSameChannel, b(H, false, true, false));
    free(&mut m, Action::SelectSameSubposition, b(P, false, true, false));
    // Fase 19: le altre azioni prendono il tasto di Logic convertito (kcatalog), se libero.
    for r in crate::kcatalog::rows() {
        if let (Some(a), Some(k)) = (r.action, r.windows_key()) {
            if !m.contains_key(&a) && !m.values().any(|x| *x == k) {
                m.insert(a, k);
            }
        }
    }
    m
}

/// Assegna il tasto solo se nessun'altra azione lo usa (doppioni: vince la prima assegnazione).
fn free(m: &mut BTreeMap<Action, Binding>, a: Action, k: Binding) {
    if !m.values().any(|x| x.same(&k)) {
        m.insert(a, k);
    }
}

/// Tasti di Logic che, convertiti per Windows (⌃ e ⌘ → Ctrl, ⌥ → Alt), coincidono con un altro
/// comando di Sonora: la versione di Windows aggiunge Maiusc. ⌃⌥⌘S (Mandate sui fader - Scorri
/// tra le mandate) diventerebbe Ctrl+Alt+S, che è ⌥⌘S (Nuova traccia di strumento software).
pub fn windows_alternatives() -> Vec<(Action, Binding)> {
    vec![(Action::SofCycle, Binding::new(Key::S, true, true, true))]
}

/// Preset «Logic Pro (tasti Mac convertiti)»: tutti i tasti delle tabelle del manuale, nell'ordine
/// delle tabelle (in caso di doppione vince il primo); le azioni non presenti restano senza tasto.
pub fn logic_preset() -> BTreeMap<Action, Option<Binding>> {
    let mut m: BTreeMap<Action, Option<Binding>> = Action::all().into_iter().map(|a| (a, None)).collect();
    let mut used: Vec<Binding> = Vec::new();
    for r in crate::kcatalog::rows() {
        if let (Some(a), Some(k)) = (r.action, r.windows_key()) {
            if !used.contains(&k) {
                used.push(k.clone());
                m.insert(a, Some(k));
            }
        }
    }
    for (a, k) in windows_alternatives() {
        if m.get(&a).is_some_and(|b| b.is_none()) && !used.contains(&k) {
            used.push(k.clone());
            m.insert(a, Some(k));
        }
    }
    m
}

pub fn config_dir() -> PathBuf {
    let base = std::env::var("APPDATA").or_else(|_| std::env::var("HOME").map(|h| format!("{h}/.config"))).unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Sonora")
}

/// File di un set di comandi da tastiera (keys.json e i set salvati in «Key Commands»).
#[derive(Serialize, Deserialize, Default)]
pub struct KeyFile {
    pub bindings: Vec<(Action, Option<Binding>)>,
    /// Nome del set caricato (vuoto = predefinito di Sonora).
    #[serde(default)]
    pub preset: String,
}

pub struct KeyMap {
    pub map: BTreeMap<Action, Option<Binding>>,
    /// Fase 19: stato della finestra Comandi da tastiera (set, filtri, apprendimento).
    pub ui: crate::keywin::KeyWinState,
    /// Azione in attesa di un nuovo tasto (finestra dei comandi).
    pub capturing: Option<Action>,
    pub open: bool,
    pub filter: String,
}

impl KeyMap {
    pub fn load() -> KeyMap {
        let mut map: BTreeMap<Action, Option<Binding>> = defaults().into_iter().map(|(a, b)| (a, Some(b))).collect();
        let mut f_preset = String::new();
        if let Some(f) = std::fs::read_to_string(config_dir().join("keys.json")).ok().and_then(|s| serde_json::from_str::<KeyFile>(&s).ok()) {
            for (a, b) in f.bindings {
                map.insert(a, b);
            }
            f_preset = f.preset;
        }
        let ui = crate::keywin::KeyWinState { preset: f_preset, ..Default::default() };
        KeyMap { map, ui, capturing: None, open: false, filter: String::new() }
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(config_dir());
        let f = KeyFile { bindings: self.map.iter().map(|(a, b)| (*a, b.clone())).collect(), preset: self.ui.preset.clone() };
        let _ = std::fs::write(config_dir().join("keys.json"), serde_json::to_string_pretty(&f).unwrap_or_default());
    }

    pub fn text(&self, a: Action) -> String {
        self.map.get(&a).and_then(|b| b.as_ref()).map(|b| b.text()).unwrap_or_default()
    }

    /// Azioni premute in questo fotogramma (le combinazioni più specifiche prima).
    /// Con la tastiera musicale attiva le lettere senza modificatori sono ignorate.
    pub fn fired(&self, ctx: &egui::Context, musical_typing: bool) -> Vec<Action> {
        self.fired_where(ctx, musical_typing, false)
    }

    /// Come `fired`, ma con `ctrl_only` considera (e consuma) solo le combinazioni con Ctrl:
    /// mentre si scrive in un campo, Invio, Esc, cifre e lettere devono arrivare al campo.
    pub fn fired_where(&self, ctx: &egui::Context, musical_typing: bool, ctrl_only: bool) -> Vec<Action> {
        // Durante l'apprendimento (o con «Premuti») i tasti servono alla finestra.
        if self.open && self.ui.capturing() {
            return Vec::new();
        }
        const TYPING: &[&str] = &["A", "W", "S", "E", "D", "F", "T", "G", "Y", "H", "U", "J", "K", "Z", "X"];
        let mut list: Vec<(&Action, &Binding)> = self.map.iter().filter_map(|(a, b)| b.as_ref().map(|b| (a, b))).filter(|(_, b)| !ctrl_only || b.ctrl).collect();
        list.sort_by_key(|(_, b)| std::cmp::Reverse(b.weight()));
        ctx.input_mut(|i| {
            let mut out = Vec::new();
            for (a, b) in list {
                if musical_typing && b.weight() == 0 && TYPING.contains(&b.key.as_str()) {
                    continue;
                }
                // egui trasforma Ctrl+C/X/V in eventi Copia/Taglia/Incolla invece che in tasti.
                let clip = if b.ctrl && !b.shift && !b.alt {
                    match b.key.as_str() {
                        "C" => i.events.iter().any(|e| matches!(e, egui::Event::Copy)),
                        "X" => i.events.iter().any(|e| matches!(e, egui::Event::Cut)),
                        "V" => i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))),
                        _ => false,
                    }
                } else {
                    false
                };
                if clip {
                    out.push(*a);
                    continue;
                }
                if b.pos {
                    // Tasto fisico: si confronta physical_key con i modificatori esatti.
                    let want = Key::from_name(&b.key);
                    let hit = i.events.iter().position(|e| matches!(e, egui::Event::Key { physical_key: Some(pk), pressed: true, modifiers, .. } if Some(*pk) == want && modifiers.command == b.ctrl && modifiers.shift == b.shift && modifiers.alt == b.alt));
                    if let Some(k) = hit {
                        i.events.remove(k);
                        out.push(*a);
                    }
                    continue;
                }
                if let Some(sc) = b.shortcut() {
                    if i.consume_shortcut(&sc) {
                        out.push(*a);
                    }
                }
            }
            out
        })
    }
}

/// Finestra «Comandi da tastiera» (keywin.rs).
pub fn window(app: &mut SonoraApp, ctx: &egui::Context) {
    crate::keywin::window(app, ctx);
}

// ------------------------------------------------------------------ screenset

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub show_library: bool,
    pub show_inspector: bool,
    /// 0 = nessun editor, 1 = piano roll, 2 = mixer.
    pub bottom: u8,
    pub show_global: bool,
    pub px_per_beat: f32,
    pub track_height: f32,
    pub pr_px_per_beat: f32,
    pub detached_mixer: bool,
    pub detached_piano: bool,
}

impl Layout {
    pub fn capture(app: &SonoraApp) -> Layout {
        Layout {
            show_library: app.show_library,
            show_inspector: app.show_inspector,
            bottom: match app.bottom {
                None => 0,
                Some(BottomTab::PianoRoll) => 1,
                Some(BottomTab::Mixer) => 2,
                Some(BottomTab::Smart) => 3,
            },
            show_global: app.show_global,
            px_per_beat: app.px_per_beat,
            track_height: app.track_height,
            pr_px_per_beat: app.pr_px_per_beat,
            detached_mixer: app.detached_mixer,
            detached_piano: app.detached_piano,
        }
    }
    pub fn apply(&self, app: &mut SonoraApp) {
        app.show_library = self.show_library;
        app.show_inspector = self.show_inspector;
        app.bottom = match self.bottom {
            1 => Some(BottomTab::PianoRoll),
            2 => Some(BottomTab::Mixer),
            3 => Some(BottomTab::Smart),
            _ => None,
        };
        app.show_global = self.show_global;
        app.px_per_beat = self.px_per_beat;
        app.track_height = self.track_height;
        app.pr_px_per_beat = self.pr_px_per_beat;
        app.detached_mixer = self.detached_mixer;
        app.detached_piano = self.detached_piano;
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Screensets {
    pub current: u8,
    pub slots: BTreeMap<u8, Layout>,
    /// Nome scelto con «Rinomina…» (default: il nome della finestra, «Tracce»).
    #[serde(default)]
    pub names: BTreeMap<u8, String>,
    /// Insiemi bloccati («Blocca»): passando a un altro insieme non si memorizza la disposizione.
    #[serde(default)]
    pub locked: std::collections::BTreeSet<u8>,
}

impl Screensets {
    pub fn load() -> Screensets {
        std::fs::read_to_string(config_dir().join("screensets.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Screensets { current: 1, slots: BTreeMap::new(), names: BTreeMap::new(), locked: Default::default() })
    }
    pub fn save(&self) {
        let _ = std::fs::create_dir_all(config_dir());
        let _ = std::fs::write(config_dir().join("screensets.json"), serde_json::to_string_pretty(self).unwrap_or_default());
    }
}

/// Passa allo screenset `n`: memorizza la disposizione attuale e richiama quella salvata.
pub fn switch_screenset(app: &mut SonoraApp, n: u8) {
    let cur = Layout::capture(app);
    let from = app.screensets.current.max(1);
    if !app.screensets.locked.contains(&from) || !app.screensets.slots.contains_key(&from) {
        app.screensets.slots.insert(from, cur.clone());
    }
    if let Some(l) = app.screensets.slots.get(&n).cloned() {
        l.apply(app);
    } else {
        app.screensets.slots.insert(n, cur);
    }
    crate::movie::screenset_switched(app, from, n);
    app.screensets.current = n;
    app.screensets.save();
    app.status = engine::tf!("Screenset {n}", "Screenset {n}");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mandate sui fader: ⌃⌥⌘S di Logic diventa Ctrl+Alt+Maiusc+S (Ctrl+Alt+S è già Nuova
    /// traccia di strumento software), nella mappa di Sonora e nel preset di Logic; gli altri
    /// comandi di Mandate sui fader, come in Logic, non hanno tasto.
    #[test]
    fn tasti_mandate_sui_fader() {
        let d = defaults();
        let k = Binding::new(Key::S, true, true, true);
        assert!(d.get(&Action::SofCycle).is_some_and(|b| b.same(&k)));
        assert!(d.get(&Action::NewInstrumentTrack).is_some_and(|b| b.same(&Binding::new(Key::S, true, false, true))));
        for a in [Action::SofToggle, Action::SofNext, Action::SofPrev, Action::SofCycleReturns] {
            assert!(!d.contains_key(&a), "{a:?}");
        }
        let lp = logic_preset();
        assert!(lp.get(&Action::SofCycle).cloned().flatten().is_some_and(|b| b.same(&k)));
        assert_eq!(d.values().filter(|b| b.same(&k)).count(), 1);
    }

    #[test]
    fn default_bindings_are_unique_and_parse() {
        let d = defaults();
        let mut seen = std::collections::HashSet::new();
        for (a, b) in &d {
            assert!(b.shortcut().is_some(), "{a:?}");
            assert!(seen.insert(b.text()), "doppione: {}", b.text());
        }
        // Come in Logic molti comandi non hanno un tasto di default: basta che ogni azione esista.
        assert!(Action::all().len() >= d.len());
    }
}

#[cfg(test)]
mod text_focus_tests {
    use super::*;

    /// Mentre si scrive in un campo (es. il Ritmo nell'LCD) Invio (Vai all'inizio) non deve
    /// essere consumato dai comandi da tastiera: arriva al campo, che lo usa per applicare.
    #[test]
    fn invio_resta_al_campo_di_testo() {
        let km = KeyMap::load();
        let ctx = egui::Context::default();
        let ev = egui::Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        let ri = egui::RawInput { events: vec![ev.clone()], ..Default::default() };
        let mut left = false;
        let mut out = ctx.run_ui(ri, |ui| {
            let fired = km.fired_where(ui.ctx(), true, true);
            assert!(!fired.contains(&Action::ToStart));
            left = ui.input(|i| i.key_pressed(Key::Enter));
        });
        out.textures_delta.clear();
        assert!(left, "Invio ancora disponibile per il campo");
        // Senza campo attivo Invio resta «Vai all'inizio».
        let ri = egui::RawInput { events: vec![ev], ..Default::default() };
        let mut out = ctx.run_ui(ri, |ui| {
            assert!(km.fired(ui.ctx(), false).contains(&Action::ToStart));
        });
        out.textures_delta.clear();
    }
}
