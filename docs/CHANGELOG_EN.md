# Sonora

An original digital audio workstation (DAW) for Windows, written in Rust, with a workflow modeled
on Logic Pro: control bar with LCD, Tracks area, global tracks, Library, Inspector, Piano Roll and Mixer.
No code, artwork, names or sounds from other products are used.

Language: **Sonora → Language → Italiano / English**. On first launch Sonora follows the Windows language.

## Installing on other PCs

Just copy `Sonora.exe` — no installer needed. It only uses libraries that ship with Windows
(Windows 10/11 64-bit, any graphics card with OpenGL 2). Windows SmartScreen may warn the first time
because the executable is not signed: choose *More info → Run anyway*.
Settings (scanned plug-ins, patches, key commands, screensets, language) live in `%APPDATA%\Sonora`.
Projects that use VST3 plug-ins need the same plug-ins installed on the other PC.

## Features

- **Transport and Control Bar**: play, stop, record, cycle, metronome, count-in, autopunch, Musical Typing,
  three LCD modes, customizable (right-click the control bar).
- **Tracks area**: Sonora Synth, Drum Machine and VST3 software instrument tracks; regions with
  Pointer, Pencil, Eraser, Scissors, Glue, Mute and Zoom tools (press **T**), multiple selection,
  marquee selection, region loop, horizontal scroll bar.
- **Global tracks** (**G**): Arrangement (move/duplicate sections with their content), Marker, Chord
  (with chord detection), Transposition, Tempo (tempo changes) and Signature (time signature changes).
- **Region inspector**: Mute, Loop, Quantize, Transpose, Velocity (non-destructive, also on multiple regions).
- **Piano Roll**: note editing with Pointer, Pencil, Eraser, Scissors, Glue and Velocity tools, quantize, grid.
- **Mixer**: faders, pan, reverb send, instrument and Audio FX slots, meters, master.
- **VST3 plug-ins** (Kontakt, Omnisphere, …): Mix → Plug-in Manager → Scan. Instruments and Audio FX,
  plug-in windows, state saved in the project.
- **MIDI keyboards**: all inputs are active by default (Record → MIDI Inputs); MIDI recording with sustain pedal.
- **Library** (**Y**) with factory and user patches, **screensets** (keys 1–9), detachable Mixer/Piano Roll windows,
  configurable **key commands** (Sonora → Key Commands).
- **File**: new, open, save (`.sonora`), bounce to WAV, up to 200 undo steps.

## New in 0.6 (Phase 2: recording and audio tracks)

- **Audio tracks**: “+ Audio” above the tracks or *Track → New Audio Track* (Ctrl+Alt+A). Import WAV, MP3,
  FLAC and OGG with *File → Import → Audio File…* (Ctrl+Shift+I) or **drag files** from Explorer onto the
  Tracks area. Regions show waveforms; gain and fades are in the region inspector.
- **Audio recording**: pick devices in *Sonora → Settings → Audio…*. Turn on **R** (Record Enable) on an audio
  track, choose its input in the inspector (Input 1, 2… or 1-2 stereo); **I** turns on Input Monitoring
  (through the track's effects). Buffer latency is compensated automatically; adjust *Recording Delay* if needed.
- **Project files**: on save, audio files are copied into “*project name* - Audio Files” next to the `.sonora` file.
- **Cycle recording and take folders**: each cycle pass becomes a take. Right-click the region → *Take Folder* to
  choose a take, Flatten, Unpack to New Tracks or delete the active take. MIDI cycle mode: *Record → MIDI Recording
  Overlap in Cycle* (Create Take Folders / Merge / Replace).
- **Audio comping**: double-click an audio take folder; in the *Audio Track* editor drag across a take to comp
  that section (Quick Swipe Comping), click a take to use it whole.
- **Capture as Recording** (Shift+R), **Note Repeat** (*Record → Note Repeat*, Ctrl+Alt+R) and **MIDI step input**
  (*MIDI In* in the Piano Roll, Ctrl+Alt+K).
## New in 0.16 (Phases 8–16, reviewed)

- **Session Player** as a region on tracks with a regular instrument (VST too), styles with their own grooves, full chord
  following, automatic regeneration
- **Live Loops** that actually play: cells with their own content, quantized start and stop, scenes
- **Step Sequencer**: Pattern regions play with every row option
- **Score** rewritten: correct notation (diatonic steps, accidentals, key signature, rests, beams, ties), Linear, Page and
  Lead Sheet views, mouse editing and Part Box, real printing and MusicXML
- **Region automation**, I/O labels, input format, beat mapping, editable Smart Tempo editor
- **Stereo Output bounce** with dither and multiple formats, FCPXML export, MusicXML import

## New in 0.14.1 (checked against the real Logic Pro 12.3)

Fixes from exploring Logic Pro 12.3 on a Mac (menus, windows and behaviour read live).

- **Startup window** like Logic's: icon, name, version, a status line showing what is loading (settings, project,
  audio device, MIDI ports, plug-ins) and copyright; it closes when "Choose a Project" or the main window appears. The
  same panel is "Sonora ▸ About Sonora".
- **Main menu bar** structured like Logic 12.3: Sonora · File · Edit · Track · Navigate · Record · Mix · View · Window
  · 1 (screenset) · Help. No main Functions menu; Edit only has undo, clipboard and Select All. New items: Settings ▸,
  Close, Revert to, Export Alternative as Project, Project Settings in Logic's order (with Smart Tempo and Metronome),
  full Import and Export menus, All MIDI Tracks as MIDI File, New External MIDI Track, Track ▸ Global Tracks ▸
  (Configure Global Tracks Alt+G, single global track, Ctrl+Shift+A/K/T), Show Track Alternatives, Sort by Creation
  Date, Go To ▸, Scroll to Selection, Marker Number, Create Marker (rounded) and without rounding, complete Mix menu,
  Show Control Bar, Customize Toolbar, full screen, keyboards, MIDI settings window.
- **Tracks area local menus** Edit ⌄ · Functions ⌄ · View ⌄ with all of Logic's submenus, plus a new **region
  shortcut menu** with Logic's structure.
- **Control bar**: Output Meter by default, Logic names, new Sync, Software Monitoring, Auto Input Monitoring,
  Pre-Fader Metering, punch/locator buttons; Custom LCD with all of Logic's segments and a CPU meter.
- **Snap**: flexed regions to downbeat, Quick Swipe Comping, zero crossings (Ctrl+Alt+O).
- **Mixer**: Single/Tracks/All, Bus/Input/Output/Master-VCA/MIDI filters, Edit/Options/View menus, **Master** channel
  with Mute and Dim, Stereo Out with Bnc and M, Preview and Click channels, MIDI channel strips (Rev, Chor, 0–127
  volume), Logic's Send and Output menus (Search, Post Pan, Post Fader, Pre Fader, Bus ▸ in groups of 32, No Output).
- **Track inspector**: Icon, Default Region Type, Internal MIDI In (working), Staff Style, Q-Reference.
- **Tracks and projects**: new tracks go below the selected one and take the patch name; File ▸ New asks "Do you want
  to save…"; Cancel in New Tracks on an empty project goes back to Choose a Project; Create MIDI Region at the click.
- **Flex**: "Analyzing transients…" dialog, automatic mode, Freeze Mode set to Source Only, darker regions.
- **Piano Roll**: velocity colours by default, local inspector (Time Quantize with Strength and Swing, Scale Quantize,
  Velocity 80 for new notes), 13 tools, muted notes, local menus and note shortcut menu like Logic.
- **Audio File editor**: Audio File, Functions and View menus (backup, save copy/selection, transients, trim, DC
  offset, search peak/silence, ruler units).
- **Metronome and recording** defaults as in Logic; Italian and English names aligned with Logic 12.3.

## New in 0.14 (Phase 7 complete: arranging, audio editor, Flex and Varispeed)

- Tracks area and Edit/Functions menus completed (selections, nudge, slip, rotate, shuffle, section commands, overlaps,
  locators, aliases, normalize, Strip Silence, marquee ruler, auto zoom, zero crossings); full Region inspector.
- Chords: Chord track groups/loops/progressions, region chords (Chord ID), Edit Chord with Scale and Tab.
- Fades: curves, Out/X/EqP/X S, Speed Up/Slow Down, fade-area shortcut menu, "Apply Last Fade or Fade Marquee Selection".
- Folders (pack/unpack, enter/leave, Display Level, drag regions into folders, nested folders) and groove templates.
- Flex: Show Flex (Ctrl+F), track Flex button and mode menu (Flex Pitch, Monophonic, Slicing, Rhythmic, Polyphonic,
  Speed, Tempophone, Automatic) with parameters; flex markers as in the manual; audio quantize; Slice at Transient/Flex
  Markers; Flex Pitch bars in the Tracks area; Smart Tempo modes and File Tempo.
- Audio Track Editor rebuilt: Track/File tabs, whole track on a time grid, tools, move/copy/trim/marquee, Flex Time,
  Flex Pitch with hotspots, Vibrato/Volume tools, Time Quantize, Pitch Correction with scale, Gain, automation,
  Create MIDI Track from Flex Pitch Data.
- Varispeed in the Custom LCD: Speed Only / Varispeed / Varispeed and MIDI, %, bpm, st, Hz.
- Fixes: white metronome icon when off; chooser window titled "Sonora" with "Choose a Project" centered; Windows now
  renders with OpenGL (smooth resizing), adaptive control bar, crash log in %APPDATA%\Sonora\crash.log.

## New in 0.13.1 (fixes)

- Metronome no longer stops at bar 3 beat 3 (clicks on an audio block boundary were dropped).
- Free Tempo Recording also works on MIDI tracks, as in Logic; tempo is estimated from the played notes.
- Bounce Regions in Place defaults to New Track; Selected Track only with an audio track selected.
- Project Chooser fills the window, with Details at the bottom opening upward, as in Logic.
- Piano Roll notes show the velocity line, as in Logic.
- Control bar: no red dot on Library, tuning-fork Tuner icon, Toolbar and Global Tracks arrows down when closed and
  up when open; Count-in off in new projects.

## New in 0.13 (Phase 6 complete: recording, loops and files)

- Logic 12 control bar (Free Tempo Recording, Flashback Capture, Replace, Tuner, Solo, Count-in, Metronome, master
  volume) with *Customize Control Bar* sections as in Logic; Record menu rebuilt as in Logic 12.
- Recording: punch on the fly, Quick Punch-In, Autopunch (also from marquee), Replace, multitrack, layered takes,
  Discard Recording and Return to Last Play Position (Ctrl+.), AIFF/WAVE (BWF)/CAF at 16/24/32-bit float, count-in
  in bars or beats, pre-roll, all MIDI/audio overlapping recording modes.
- Flashback Capture (also stopped and for audio) and Free Tempo Recording.
- Full metronome settings (bar/group/beat/division clicks, polyphonic, tone, MIDI click to an external port).
- Full comping: take lanes, Quick Swipe, holes, draggable edges and sections, named comps, the complete take folder
  menu (Flatten, Flatten and Merge, Export, Unpack, Pack, Slice/Trim at comp borders…).
- Loop Browser (O): button and column views, filters, favorites, scale, search, tempo- and key-matched preview,
  loop families, Add to Loop Library, untagged loop folders (works with your loops; Sonora's own loops come with Extra).
- Project Audio Browser (Ctrl+8) and All Files Browser (Computer/Home/Project, path, list and column views,
  search conditions, bookmarks).
- Import from Logic Pro (*File > Import*): AAF, Final Cut Pro XML (FCPXML and FCP 7 XML), MIDI files, several audio
  files as tracks, and a basic read of `.logicx` projects (tempo, signature, key, sample rate, Media audio files placed
  by BWF time stamp). The region layout inside `.logicx` is undocumented: export AAF or FCP XML from Logic for it.
- External MIDI tracks (New Tracks > External MIDI, Ctrl+Alt+X): destination port and channel, ascending channels,
  program, bank, volume, pan; External Instrument with an audio input return. Sending MIDI to another app on Windows
  needs a virtual port driver (e.g. loopMIDI).
- Region Inspector Float (Alt+Shift+R), articulations in the Piano Roll (Articulation pop-up, shortcut menu,
  View > Set Note Color), Library patch merging.
- Onscreen keyboard, step input keyboard, Tuner, Solo mode, Note Repeat, Spot Erase.

## New in 0.12.1 (fixes)

- Vertical zoom: track header and lane always have the same height.
- Piano Roll keyboard drawn like a real piano (short black keys), as in Logic.
- Loops: Loop pointer only at the region's upper-right corner; once looped, the loop length is changed from the end
  of the last repetition; repetitions look like the region; moving a looped region keeps its loops.
- Scissors on loops convert the repetitions into regions and cut at the chosen point, as in Logic.
- Control bar navigation buttons and Tracks area zoom sliders restored.
- Quick Help balloons: Coaching Tips only with the pointer on the ? button, no overlapping balloons.

## New in 0.12 (Phase 5 complete: basics, projects and tracks)

Everything built so far was re-checked against the Logic Pro 12.3 User Guide, Apple's support pages and
reference screenshots, and corrected where it behaved differently.

- Startup like Logic: only the Project Chooser appears; after choosing, the main window opens with the
  Create New Track dialog (MIDI, Pattern, Session Player and Audio, with per-type Details).
- Snap: On/Off button (Command-G → Ctrl+G), Smart (zoom dependent), Bar, Beat, Division, Ticks, Frames,
  Quarter Frames, Samples, absolute/relative, alignment guides; hold Ctrl+Alt (Logic's Control) for finer steps or
  Ctrl+Alt+Shift for ticks. The Piano Roll has its own Snap with note values.
- Drag modes: Overlap, No Overlap, X-Fade, Shuffle R/L.
- Scissors like Logic (press, move, release; Option → Alt for equal parts); note help tags in the Piano Roll.
- Looped regions show their repeated content.
- Quick Help (? button or Shift-?) as Inspector pane, floating window or balloons with Coaching Tips.
- Control bar: Stop/Play/Record and Cycle button options, LCD display modes; Toolbar; context menus;
  View and Help menus organised like Logic.

## New in 0.11 (Phase 5 in progress: basics, projects and tracks)

- Projects: Project Chooser with templates and tap tempo, project alternatives, automatic backups with Revert to,
  autosave with crash recovery, Save a Copy, Save As Template, clean up/consolidate, project settings and info,
  track import from other projects.
- Tracks: configurable track headers, 24 original icons, drag reordering, hide tracks, track on/off, tracks sharing
  one channel strip, full Track menu.
- Track Inspector: MIDI input port and channel, output channel, Transpose, Velocity, key and velocity limits,
  Delay (ticks or ms), No Transpose, No Reset, Freeze Mode.
- All Logic tools in menu order, configurable Command-click and right-button tools.
- Groove track, Articulation Sets, note chase, Skip Cycle, Scroll in Play, Panic.
- Selection-Based Processing with A/B sets, preview and apply again.
- Bounce in Place and track/region export (WAV/AIFF), MIDI file import and export.
- Event, Marker, Tempo and Signature lists, Note Pad, Undo History, Go to Position, giant displays, General settings.

## New in 0.10 (Phase 4: Mix)

- **Logic-style Mixer**: channel strips with EQ thumbnail, **MIDI FX**, instrument/input, **Audio FX**, **Sends**,
  **Output**, **Group**, **VCA**, **automation mode**, pan, fader and meter. Single / Tracks / All views and filters.
  Inserts on the Stereo Out.
- **Aux buses** created automatically when a send or output picks a bus; pre/post-fader sends; **subgroups**.
- **VCA faders** and **Groups** (linked volume/pan/mute/solo/record/selection/sends/automation mode).
- Solo keeps the aux channels fed by soloed tracks audible, and soloing an aux keeps its sources audible.
- **Automation** (**A**): lanes for volume, pan, mute, sends, built-in instrument and channel effects and any
  **plug-in parameter**; Off/Read/Touch/Latch/Write modes, recorded from faders, knobs, Smart Controls and
  plug-in editors.
- **Smart Controls** (**B**), **MIDI FX** (Arpeggiator, Chord Trigger, Modifier, Note Repeater, Randomizer,
  Transposer, Velocity Processor), **multi-output instruments**, **plug-in delay compensation**.
- **VST2 and CLAP** plug-ins besides VST3.
- **Export Track as Audio File** (Ctrl+E) and **Export All Tracks as Audio Files** (Ctrl+Shift+E): one WAV per track, all as long as the project.
- Loop pointer in the region's upper-right corner; Logic-style velocity colors in the Piano Roll (purple/blue → green → yellow → orange → red).
- Fixes: the Solo tool plays only the clicked region; trimming a MIDI region's start hides notes instead of deleting them.

## New in 0.9 (1:1 review against Logic before Phase 4)

- **Logic's key commands** with the rule **Command → Ctrl**, **Option → Alt**, **Control → Ctrl+Alt**
  (Ctrl+C/X/V/A, Ctrl+R Repeat, Ctrl+J Join, Ctrl+B Bounce, Ctrl+D New Track With Duplicate Setting,
  Ctrl+Alt+N New Tracks, Ctrl+Shift+D Create Track Stack, arrows for track/region selection, Alt+arrows to
  transpose and nudge, U for locators, marker commands, Alt+K Key Commands). If you customized shortcuts,
  use *Key Commands → Restore Defaults*.
- **New Tracks dialog**, **Create Track Stack** dialog, rename tracks by double-clicking their name.
- **Region click zones**: upper-right corner = Loop (drag to any length), lower-right = length, lower-left = start;
  Alt-drag copies; Ctrl-click uses the Pencil (Command-click tool).
- New tools: **Text**, **Solo**, **Fade**, **Marquee** (delete, cut/copy, split and set locators on a time range).
- **Piano Roll**: resize notes from both edges, Alt-drag copy, context menu, Pointer no longer creates notes
  (Ctrl-click or Pencil does).
- Global tracks: chords and markers with lengths, Logic-style tempo/transposition points, key signatures.
- **Flex**: Flex markers in Flex Time view, Flex modes (Monophonic, Polyphonic, Slicing, Rhythmic, Speed),
  Flex Pitch Drift/Vibrato/Gain/Formant and Pitch Correction.

## New in 0.8 (Phase 3: audio and arrangement)

- **Browsers** (**F**, **O** for loops): Project, All Files, Loops with preview and drag into the Tracks area;
  loops follow the project tempo.
- More formats (AIFF, M4A/AAC, ALAC, CAF). **Flex Time** (Option/Alt-drag a region end, Follow Project Tempo) and
  **Flex Pitch** (region transpose and per-note editing). **Smart Tempo** detection.
- **Audio File Editor**, audio region loop, join, crossfade and gain normalization.
- **Track Stacks** (folder and summing), **Track Alternatives**, **Freeze**, **Bounce in Place**.
- Chord editor for the Chord track; arrangement markers can be resized.

- Audio drivers: Windows (WASAPI) or **ASIO** (Sonora → Settings → Audio…), with master output pair,
  driver inputs and the driver's control panel.

See `ROADMAP.md` (Italian) for the planned phases.
