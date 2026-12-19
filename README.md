<p align="center">
  <img src="docs/img/logo.png" width="160" alt="Logo di Sonora">
</p>

<h1 align="center">Sonora</h1>

<p align="center">
  <b>Una DAW per Windows scritta da zero in Rust, nata come progetto di fantasia: replicare 1:1 Logic Pro su Windows.</b><br>
  <i>A Windows DAW written from scratch in Rust, born as a fantasy project: a 1:1 replica of Logic Pro for Windows.</i>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/linguaggio-Rust-orange" alt="Rust">
  <img src="https://img.shields.io/badge/piattaforma-Windows%2010%2F11-blue" alt="Windows">
  <img src="https://img.shields.io/badge/GUI-egui%200.37-purple" alt="egui">
  <img src="https://img.shields.io/badge/licenza-MIT-green" alt="MIT">
  <img src="https://img.shields.io/badge/stato-sperimentale-yellow" alt="sperimentale">
</p>

<p align="center">
  <img src="docs/img/finestra_principale.png" width="900" alt="Finestra principale di Sonora">
</p>

> 🇬🇧 **[Full English version below](#english)** · 🇮🇹 Versione italiana qui sotto

# 🇮🇹 Italiano

Sonora è un esperimento: costruire su Windows una workstation audio che si comporti e appaia il più possibile
come Logic Pro per Mac, partendo solo dai manuali pubblici e dall'osservazione dell'app vera. Non contiene codice,
grafica, icone, suoni, campioni, loop o preset di Apple: tutto è scritto e disegnato da zero.

Il progetto è **sperimentale e incompleto**. Lo pubblico così com'è, perché chi vuole possa riprenderlo, studiarlo o
continuarlo.

> **Nota legale.** Sonora è un progetto indipendente e **non è affiliato, approvato o sostenuto da Apple Inc.**
> «Logic Pro», «Mac» e «macOS» sono marchi di Apple Inc., citati solo per descrivere il riferimento del progetto.
> Il repository non contiene manuali, screenshot, file o dati di Apple: i materiali dell'audit descritti più sotto
> sono rimasti privati.

---

## Indice

- [Screenshot](#screenshot)
- [Scaricare e provare](#scaricare-e-provare)
- [Cosa c'è](#cosa-cè)
- [Compilare dai sorgenti](#compilare-dai-sorgenti)
- [Struttura del codice](#struttura-del-codice)
- [Come è stato sviluppato](#come-è-stato-sviluppato)
- [L'audit su Logic Pro vero](#laudit-su-logic-pro-vero)
- [Stato attuale e cosa resta da fare](#stato-attuale-e-cosa-resta-da-fare)
- [Riprendere il lavoro](#riprendere-il-lavoro)
- [Ringraziamenti](#ringraziamenti)
- [Licenza](#licenza)

---

## Screenshot

Tutte le immagini sono catture di Sonora (build attuale, progetto Demo), non di Logic.

| Piano roll | Mixer |
|---|---|
| <img src="docs/img/piano_roll.png" width="440" alt="Piano roll"> | <img src="docs/img/mixer.png" width="440" alt="Mixer"> |
| **Browser** | **Superficie sonora** |
| <img src="docs/img/browser.png" width="440" alt="Browser"> | <img src="docs/img/superficie_sonora.png" width="440" alt="Superficie sonora"> |

<p align="center"><b>Plug-in Channel EQ</b>: parametri, intervalli e valori misurati su Logic, grafica rifatta da zero<br>
<img src="docs/img/plugin_channel_eq.png" width="900" alt="Channel EQ di Sonora"></p>

## Scaricare e provare

Nella pagina **Releases** del repository c'è lo zip con `Sonora.exe`, un progetto `Demo.sonora` e `Demo.wav`.
Non serve installazione: si estrae lo zip e si fa doppio clic su `Sonora.exe` (Windows 10/11, 64 bit).
Si può anche aprire un progetto da riga di comando: `Sonora.exe Demo.sonora`.

La lingua dell'interfaccia è l'italiano, con l'inglese disponibile. I nomi delle voci seguono quelli della versione
italiana di Logic.

## Cosa c'è

Sono circa 210.000 righe di Rust in 226 file e più di 1.000 test automatici. Le parti principali:

- **Finestra principale** con la grafica scura di Logic 13: barra di controllo con LCD, area tracce, inspector
  unificato, Browser unico (strumenti, effetti, loop, preset), editor in basso, Aiuto rapido.
- **Motore audio** a campione esatto: sequencer, mixer con bus, mandate, gruppi e VCA, automazione, ciclo,
  metronomo, registrazione audio e MIDI con take e comping, Flex Time e Flex Pitch, Varispeed, bounce ed esportazione.
- **Editor**: piano roll, partitura (lineare, pagina, lead sheet), editor audio, Step sequencer, Live Loops, Session
  Player, liste eventi, marcatori e tempo, tracce globali.
- **Effetti e strumenti scritti da zero**, con i parametri e gli intervalli dei plug-in di Logic: Channel EQ,
  Compressor in più circuiti, ChromaVerb, Tape Delay, molti altri effetti, plug-in MIDI e uno Stem Splitter
  approssimativo.
- **Plug-in esterni** VST2, VST3 e CLAP (`vst3host`, `plughost`), più un host ASIO (`asiohost`).
- **Menu e comandi da tastiera** con struttura, ordine e scorciatoie di Logic 13, convertiti a Windows
  (⌘→Ctrl, ⌥→Alt, ⌃→Ctrl+Alt).

L'elenco completo, versione per versione, è in [`docs/NOVITA_VERSIONI.md`](docs/NOVITA_VERSIONI.md) (italiano) e
[`docs/CHANGELOG_EN.md`](docs/CHANGELOG_EN.md) (inglese).

## Compilare dai sorgenti

Sonora si compila con la toolchain Rust **GNU** (`x86_64-pc-windows-gnu`) e MinGW-w64. Il linker è impostato in
`.cargo/config.toml`.

1. Installa Rust da <https://rustup.rs> e il target GNU: `rustup target add x86_64-pc-windows-gnu`.
2. Installa MinGW-w64 (ad esempio quello di MSYS2) e metti `x86_64-w64-mingw32-gcc` nel `PATH`.
3. Nella cartella del progetto:

   ```
   cargo build --release -p sonora
   ```

4. L'eseguibile è in `target/release/sonora.exe` (oppure in `target/x86_64-pc-windows-gnu/release/` se si indica
   il target).

Lo script [`tools/build3.ps1`](tools/build3.ps1) è quello usato durante lo sviluppo, con Rust e MinGW portatili in
una cartella accanto al sorgente. Prepara anche `Sonora.exe` e gli zip di build e sorgente. I percorsi vanno adattati.

**Test**:

- `cargo test -p engine` esegue i test del motore audio.
- `cargo test -p sonora` esegue i test dell'interfaccia. Una parte di questi, i **test di parità** di menu, comandi
  e misure, legge i dati dell'audit (vedi sotto), che non sono nel repository: senza quei dati falliscono o vanno
  esclusi. I percorsi sono in `app/src/menumodel.rs` (`AUDIT`, `AUDIT13`) e `app/src/editorparity.rs`.

## Struttura del codice

```
engine/      motore audio senza interfaccia, testabile da solo
  src/model.rs       progetto, tracce, regioni, note (salvati in JSON, estensione .sonora)
  src/engine.rs      sequencer a campione esatto, mixer, ciclo, metronomo
  src/effects/       effetti (EQ, dinamica, riverberi, delay, modulazione…)
  src/stems.rs       Stem Splitter
  data/plugin_params parametri, intervalli e valori misurati sui plug-in di Logic
app/         interfaccia egui/eframe 0.37 e uscita audio (WASAPI tramite cpal, ASIO)
  src/app.rs         finestra principale
  src/theme.rs       colori e misure
  src/menumodel.rs   modello dei menu e test di parità con i dump di Logic
  src/kc_catalog.tsv catalogo dei comandi da tastiera
  …                  un file per area: mixer.rs, piano.rs, liveloops.rs, stepseq.rs, browser13.rs…
vst3host/, plughost/   host per plug-in VST3, VST2 e CLAP
asiohost/, fakeasio/   host ASIO e driver finto per i test
testplugin/, testvst2/, testclap/   plug-in di prova
docs/        storia del progetto, roadmap e note di parità
tools/       script di build e strumenti dell'audit su Mac
```

L'interfaccia possiede il progetto e, a ogni modifica, ne invia una copia al thread audio tramite un canale. Il
thread audio non si blocca mai e pubblica posizione e livelli con variabili atomiche.

## Come è stato sviluppato

Sonora è stato sviluppato **con l'aiuto di un assistente AI (Claude, di Anthropic)**, in sessioni di lavoro guidate
dall'autore. L'assistente scriveva il codice in un ambiente Linux con compilazione incrociata, e l'autore compilava e
provava su Windows. Le regole del progetto sono in [`CLAUDE.md`](CLAUDE.md). Le principali:

1. **Prima il manuale.** Ogni funzione parte dai manuali ufficiali pubblici di Logic Pro (*User Guide*,
   *Instruments*, *Effects*) e va riprodotta come la descrivono, capitolo per capitolo.
2. **Poi l'app vera.** Gli screenshot e l'audit su Logic servono per l'aspetto (posizioni, misure, colori, nomi
   italiani) e per controllare i comportamenti.
3. **Niente materiale Apple e niente reverse engineering.** Nessun file, asset, suono o preset di Apple, e nessuna
   analisi del binario. Si usano solo l'interfaccia di accessibilità e gli screenshot. I nomi dei preset sono
   inventati e «Apple Loops» è diventato «Loop».
4. **Test per tutto.** Ogni controllo deve avere effetto (test automatici), e menu e comandi sono confrontati in
   automatico con i dati letti da Logic.
5. **Verifica a schermo.** Ogni sessione chiude con un resoconto onesto, che dice per ogni voce se è «verificato a
   schermo», «solo test» o «non fatto».

### Le iterazioni

| Periodo | Riferimento | Cosa è stato fatto |
|---|---|---|
| Fasi 1–4 (versioni 0.2–0.10) | manuali di Logic 12.3 | base: interfaccia, registrazione, audio e arrangiamento, mix |
| Revisione 1:1 (0.9) | manuali | confronto voce per voce prima del mix |
| Fasi 5–16 (0.11–0.16) | *User Guide*, capitolo per capitolo | progetti e tracce, registrazione e file, Flex e Varispeed, editor MIDI, Session Player, mix e automazione, Live Loops, Step sequencer, tracce globali, partitura, esportazione |
| Fasi 17–21 | *User Guide* | surround, video e sincronizzazione, impostazioni e comandi, superfici di controllo, Environment |
| Fasi 22–26 (fino alla 0.22+) | manuale *Effects* | EQ, dinamica, delay, riverberi, modulazione, amp e distorsioni, plug-in MIDI, Stem Splitter e analisi |
| Fase 27, sessioni 9–23 | **audit su Logic 12.3 vero** | menu, finestre, misure e colori 1:1, parametri esatti dei plug-in, correzione dei bug segnalati |
| Sessioni 24–28 | **audit su Logic 13.0** | nuova grafica scura, Browser unico, inspector unificato, Superficie sonora, nuovi comandi da tastiera, differenze 12.3→13.0 |

I dettagli sono qui:

- [`docs/ROADMAP.md`](docs/ROADMAP.md): tutte le fasi, con le pagine dei manuali, lo stato di ogni voce e i limiti
  su Windows.
- [`docs/PARITA_VISIVA.md`](docs/PARITA_VISIVA.md): il diario delle sessioni 9–28. Per ognuna riporta cosa è
  cambiato, le misure e cosa è stato verificato o no.
- [`docs/GAP-FASE22.md`](docs/GAP-FASE22.md) e [`docs/PLUGIN_UI.md`](docs/PLUGIN_UI.md): note sugli effetti e sulle
  interfacce dei plug-in.

## L'audit su Logic Pro vero

Gran parte della fedeltà viene da un **audit dell'app ufficiale**, fatto su un Mac virtuale che girava dentro
Windows. Il metodo:

- Uno script JXA (JavaScript for Automation) resta in ascolto in un Terminale del Mac
  ([`tools/audit-mac/watcher.js`](tools/audit-mac/watcher.js)). L'assistente scrive un comando in `cmd.js`, in una
  cartella condivisa via WebDAV. Lo script lo esegue tramite l'**API di accessibilità** di macOS (System Events) e
  scrive il risultato in `out.txt`.
- [`tools/audit-mac/lib.js`](tools/audit-mac/lib.js) raccoglie le funzioni usate per l'audit:
  - lettura delle barre dei menu (anche con i menu aperti, per avere spunte e stati veri);
  - lettura dei menu locali e contestuali;
  - lettura degli alberi delle finestre con posizioni e dimensioni;
  - scansione di tutti i valori dei parametri dei plug-in;
  - screenshot ritagliati a 1:1.
- Si è sempre lavorato con la finestra di Logic in una cornice fissa (0,31) di 2560×1396 punti, per rendere
  confrontabili misure e screenshot.
- Gli script Python ([`tools/audit-mac/`](tools/audit-mac)) confrontano i menu e i comandi da tastiera tra due
  versioni e i parametri dei plug-in.

L'audit ha prodotto:

- dump in JSON di barre dei menu, menu locali e contestuali;
- alberi di accessibilità delle finestre principali e delle finestre di dialogo;
- misure;
- l'elenco dei comandi da tastiera;
- le scansioni dei plug-in (Channel EQ, Compressor, ChromaVerb, Tape Delay);
- circa 400 screenshot di riferimento, prima di Logic 12.3 (novembre 2026) e poi di Logic 13.0 (dicembre 2026).

Questi dati **non sono pubblicati**: sono materiale ricavato da un software proprietario. Gli strumenti invece sono
qui, quindi chi ha una licenza di Logic può rigenerarli. In `engine/data/plugin_params` e in `app/src/kc_catalog.tsv`
ci sono solo i valori numerici e i nomi che servono al funzionamento di Sonora.

**Tre avvertenze per chi usa gli strumenti dell'audit:**

- Una lettura AX molto grande, per esempio una tabella di 2000 righe in un colpo solo, blocca lo script: meglio
  spezzarla in parti brevi.
- Le finestre dei plug-in vanno chiuse con il loro pulsante e mai con ⌘W, che chiude la finestra principale.
- `watcher.js` esegue qualsiasi codice trovi in `cmd.js`: va usato solo in una cartella privata.

## Stato attuale e cosa resta da fare

Il riferimento è **Logic Pro 13.0**. Lo sviluppo si è fermato con la **Sessione 28 (finale)**, il 19 dicembre 2026:
tutti i test passano e il codice compila senza avvisi.

**Fatto e verificato a schermo** (sessioni 24–28):

- finestra principale 13, barra dei menu, area tracce, inspector, Browser;
- piano roll in grafica 13: 2,8 % di pixel diversi, con il ciclo nel righello di piano roll, partitura ed editor audio;
- mixer con le misure della 13: 4,7 %, con le strip delle cartelle;
- Live Loops, con lo Zoom sulla griglia;
- Step sequencer, Superficie sonora;
- Compressor con 7 circuiti: per 4 di questi il pannello è stato confrontato a pixel con Logic, con differenze tra il 10 % e il 16 %;
- Channel EQ, ChromaVerb e Tape Delay con i parametri esatti.

**Aperto.** L'elenco completo e definitivo è in fondo a
[`docs/PARITA_VISIVA.md`](docs/PARITA_VISIVA.md), nella sezione «Tutto ciò che resta aperto nel progetto». In breve:

- interfacce dedicate per gli altri effetti (oggi hanno la vista generica);
- strumenti propri (Alchemy, Sampler, synth vintage…) e contenuti sonori originali;
- Remix FX, Space Designer, Delay Designer;
- dettagli di partitura e Session Player;
- alcune opzioni del mixer (Altre tracce, Stessa channel strip, bus della cartella);
- collisioni di alcune scorciatoie dovute alla conversione ⌃ → Ctrl+Alt.

Alcune cose non si possono replicare: la ricerca in linguaggio naturale e i suoni Splice del Browser, la Touch Bar,
i codec Dolby proprietari e i progetti Logic 8–9.

## Riprendere il lavoro

1. Leggi [`CLAUDE.md`](CLAUDE.md) (regole), [`docs/ROADMAP.md`](docs/ROADMAP.md) e le ultime sessioni di
   [`docs/PARITA_VISIVA.md`](docs/PARITA_VISIVA.md).
2. Compila e lancia `cargo test -p engine`.
3. Per la parità visiva serve un riferimento. Si possono usare il manuale ufficiale e un'app Logic propria, con gli
   strumenti in `tools/audit-mac/`. Togli o adatta i test di parità che puntano ai dati dell'audit.
4. Lavora un'area alla volta, con test e verifica a schermo, e annota tutto in `PARITA_VISIVA.md`.

Pull request e fork sono benvenuti.

## Ringraziamenti

Un ringraziamento speciale all'**autore di WSM** («Mac apps on Windows»), che ha reso possibile usare direttamente
l'app ufficiale di Logic Pro su un PC Windows. Senza poter osservare dal vivo l'app vera (menu, finestre,
comportamenti e parametri), questo livello di fedeltà non sarebbe stato possibile.

Grazie anche a:

- i progetti open source su cui Sonora si appoggia: [egui/eframe](https://github.com/emilk/egui),
  [cpal](https://github.com/RustAudio/cpal), [symphonia](https://github.com/pdeljanov/Symphonia) e tutte le crate
  elencate in `Cargo.lock`;
- il font [Inter](https://rsms.me/inter/) (licenza SIL OFL, `app/assets/Inter-OFL.txt`).

## Licenza

Il codice di Sonora è distribuito con licenza **MIT** (vedi [`LICENSE`](LICENSE)). Il font Inter mantiene la sua
licenza SIL Open Font License.

---

<a name="english"></a>

# 🇬🇧 English

**Sonora is a Windows DAW written from scratch in Rust. It started as a fantasy project: a 1:1 replica of Logic Pro for Windows.**

Sonora is an experiment: a digital audio workstation for Windows that behaves and looks as close as possible to
Logic Pro for Mac. It was built only from Apple's public user manuals and from watching the real app. It contains no
Apple code, artwork, icons, sounds, samples, loops or presets: everything is written and drawn from scratch.

The project is **experimental and unfinished**. I am publishing it as it is, so that anyone can pick it up, study it or
carry it on.

> **Legal note.** Sonora is an independent project and is **not affiliated with, endorsed or sponsored by Apple Inc.**
> «Logic Pro», «Mac» and «macOS» are trademarks of Apple Inc. They are mentioned only to describe what the project
> was modelled on. This repository contains no Apple manuals, screenshots, files or data. The audit material
> described below has stayed private.

## Contents

- [Screenshots](#screenshots)
- [Download and try it](#download-and-try-it)
- [What's in it](#whats-in-it)
- [Building from source](#building-from-source)
- [Code layout](#code-layout)
- [How it was developed](#how-it-was-developed)
- [The audit of the real Logic Pro](#the-audit-of-the-real-logic-pro)
- [Current status and what is left](#current-status-and-what-is-left)
- [Picking up the work](#picking-up-the-work)
- [Acknowledgements](#acknowledgements)
- [License](#license)

## Screenshots

The screenshots are at the top of this page and in the Italian section above. They show Sonora (current build, Demo
project), not Logic:
- the main window;
- the piano roll;
- the mixer;
- the Browser;
- the Play Surface;
- the Channel EQ plug-in.

## Download and try it

The **Releases** page has a zip with `Sonora.exe`, a `Demo.sonora` project and `Demo.wav`. Nothing needs installing:
unzip it and double-click `Sonora.exe` (Windows 10/11, 64-bit). You can also open a project from the command line:
`Sonora.exe Demo.sonora`.

The interface language is Italian, with English available. Menu item names follow the Italian version of Logic.

## What's in it

About 210,000 lines of Rust in 226 files, and more than 1,000 automated tests. The main parts:

- **Main window** with Logic 13's dark look:
  - control bar with LCD;
  - tracks area;
  - unified inspector;
  - single Browser (instruments, effects, loops, presets);
  - editors at the bottom;
  - Quick Help.
- **Audio engine**, sample-accurate:
  - sequencer;
  - mixer with buses, sends, groups and VCAs;
  - automation, cycle, metronome;
  - audio and MIDI recording with takes and comping;
  - Flex Time and Flex Pitch, Varispeed;
  - bounce and export.
- **Editors**:
  - piano roll;
  - score (linear, page, lead sheet);
  - audio editor;
  - Step Sequencer;
  - Live Loops;
  - Session Players;
  - event, marker and tempo lists;
  - global tracks.
- **Effects and instruments written from scratch**, using the parameters and ranges of Logic's plug-ins: Channel EQ,
  Compressor with several circuit types, ChromaVerb, Tape Delay, many other effects, MIDI plug-ins, and a rough
  Stem Splitter.
- **Third-party plug-ins**: VST2, VST3 and CLAP (`vst3host`, `plughost`), plus an ASIO host (`asiohost`).
- **Menus and key commands** with Logic 13's structure, order and shortcuts, mapped to Windows
  (⌘→Ctrl, ⌥→Alt, ⌃→Ctrl+Alt).

The full list, version by version, is in [`docs/CHANGELOG_EN.md`](docs/CHANGELOG_EN.md) and in
[`docs/NOVITA_VERSIONI.md`](docs/NOVITA_VERSIONI.md) (Italian).

## Building from source

Sonora builds with the Rust **GNU** toolchain (`x86_64-pc-windows-gnu`) and MinGW-w64. The linker is set in
`.cargo/config.toml`.

1. Install Rust from <https://rustup.rs>, then add the GNU target: `rustup target add x86_64-pc-windows-gnu`.
2. Install MinGW-w64 (for example the one from MSYS2) and put `x86_64-w64-mingw32-gcc` on your `PATH`.
3. In the project folder, run:

   ```
   cargo build --release -p sonora
   ```

4. The executable is `target/release/sonora.exe`, or `target/x86_64-pc-windows-gnu/release/` if you pass the target.

[`tools/build3.ps1`](tools/build3.ps1) is the script used during development. It expects portable Rust and MinGW in a
folder next to the source, and it also produces `Sonora.exe` and the build and source zips. Adjust its paths.

**Tests**:

- `cargo test -p engine` runs the audio engine tests.
- `cargo test -p sonora` runs the UI tests. Some of them are **parity tests**: they compare menus, key commands and
  measurements against the audit data (see below), which is not in this repository. Without that data they fail and
  must be skipped. The paths are in `app/src/menumodel.rs` (`AUDIT`, `AUDIT13`) and `app/src/editorparity.rs`.

## Code layout

```
engine/      audio engine with no UI, testable on its own
  src/model.rs       project, tracks, regions, notes (saved as JSON, .sonora extension)
  src/engine.rs      sample-accurate sequencer, mixer, cycle, metronome
  src/effects/       effects (EQ, dynamics, reverbs, delays, modulation…)
  src/stems.rs       Stem Splitter
  data/plugin_params parameters, ranges and values measured on Logic's plug-ins
app/         egui/eframe 0.37 UI and audio output (WASAPI through cpal, ASIO)
  src/app.rs         main window
  src/theme.rs       colours and sizes
  src/menumodel.rs   menu model and parity tests against Logic's dumps
  src/kc_catalog.tsv key command catalogue
  …                  one file per area: mixer.rs, piano.rs, liveloops.rs, stepseq.rs, browser13.rs…
vst3host/, plughost/   hosts for VST3, VST2 and CLAP plug-ins
asiohost/, fakeasio/   ASIO host and a fake driver for tests
testplugin/, testvst2/, testclap/   test plug-ins
docs/        project history, roadmap and parity notes (Italian)
tools/       build script and the Mac audit tools
```

The UI owns the project and sends a copy to the audio thread over a channel after every change. The audio thread
never blocks, and it publishes the playhead position and levels through atomic variables.

## How it was developed

Sonora was developed **with an AI assistant (Anthropic's Claude)**, in working sessions guided by the author. The
assistant wrote the code in a Linux environment with cross-compilation, and the author built and tested it on
Windows. The project rules are in [`CLAUDE.md`](CLAUDE.md). The main ones:

1. **Manual first.** Every feature starts from Logic Pro's official public manuals (*User Guide*, *Instruments*,
   *Effects*) and must work as they describe, chapter by chapter.
2. **Then the real app.** Screenshots and the audit of Logic are used for the look (positions, sizes, colours,
   Italian names) and to check behaviour.
3. **No Apple material and no reverse engineering.** No Apple files, assets, sounds or presets, and no analysis of
   the app's binary. Only the accessibility interface and screenshots are used. Preset names are made up, and
   «Apple Loops» became «Loop».
4. **Tests for everything.** Every control must do something (automated tests). Menus and key commands are checked
   automatically against the data read from Logic.
5. **On-screen checks.** Every session ends with an honest report. For each item it says whether it was «checked
   on screen», «tests only» or «not done».

### Iterations

| Period | Reference | What was done |
|---|---|---|
| Phases 1–4 (versions 0.2–0.10) | Logic 12.3 manuals | foundations: UI, recording, audio and arranging, mixing |
| 1:1 review (0.9) | manuals | item-by-item comparison before mixing |
| Phases 5–16 (0.11–0.16) | *User Guide*, chapter by chapter | projects and tracks, recording and files, Flex and Varispeed, MIDI editors, Session Players, mixing and automation, Live Loops, Step Sequencer, global tracks, score, export |
| Phases 17–21 | *User Guide* | surround, video and sync, settings and key commands, control surfaces, Environment |
| Phases 22–26 (up to 0.22+) | *Effects* manual | EQ, dynamics, delays, reverbs, modulation, amps and distortion, MIDI plug-ins, Stem Splitter and analysis |
| Phase 27, sessions 9–23 | **audit of the real Logic 12.3** | menus, windows, sizes and colours 1:1, exact plug-in parameters, fixes for reported bugs |
| Sessions 24–28 | **audit of Logic 13.0** | new dark look, single Browser, unified inspector, Play Surface, new key commands, 12.3→13.0 differences |

The details are in these files (Italian):

- [`docs/ROADMAP.md`](docs/ROADMAP.md): every phase, with the manual pages, the status of each item and the limits
  on Windows.
- [`docs/PARITA_VISIVA.md`](docs/PARITA_VISIVA.md): the log of sessions 9–28. Each entry records what changed, the
  measurements, and what was or wasn't verified.
- [`docs/GAP-FASE22.md`](docs/GAP-FASE22.md) and [`docs/PLUGIN_UI.md`](docs/PLUGIN_UI.md): notes on the effects and
  the plug-in interfaces.

## The audit of the real Logic Pro

Much of the fidelity comes from an **audit of the official app**, run on a virtual Mac inside Windows. How it works:

- A JXA (JavaScript for Automation) script runs in a Mac Terminal
  ([`tools/audit-mac/watcher.js`](tools/audit-mac/watcher.js)). The assistant writes a command into `cmd.js` in a
  folder shared over WebDAV. The script runs it through the macOS **accessibility API** (System Events) and writes
  the result to `out.txt`.
- [`tools/audit-mac/lib.js`](tools/audit-mac/lib.js) holds the audit functions:
  - reading the menu bars, including with the menus open, to get the real check marks and states;
  - reading local and context menus;
  - reading window trees with positions and sizes;
  - sweeping every value of a plug-in parameter;
  - taking 1:1 cropped screenshots.
- Logic's window was always kept in a fixed frame of 2560×1396 points at (0,31), so that measurements and
  screenshots could be compared.
- Python scripts in [`tools/audit-mac/`](tools/audit-mac) compare menus and key commands between two versions, and
  compare plug-in parameters.

The audit produced:

- JSON dumps of the menu bars and of the local and context menus;
- accessibility trees of the main windows and dialogs;
- measurements;
- the key command list;
- plug-in sweeps (Channel EQ, Compressor, ChromaVerb, Tape Delay);
- about 400 reference screenshots, first of Logic 12.3 (November 2026) and then of Logic 13.0 (December 2026).

This data is **not published**, because it comes from proprietary software. The tools are included, so anyone with
a Logic licence can regenerate it. `engine/data/plugin_params` and `app/src/kc_catalog.tsv` hold only the numbers and
names Sonora needs to work.

**Three warnings for anyone using the audit tools:**

- A very large AX read, such as a 2000-row table in one go, hangs the script. Split it into short parts.
- Close plug-in windows with their own button, never with ⌘W: it closes the main window.
- `watcher.js` runs any code it finds in `cmd.js`. Only use it in a private folder.

## Current status and what is left

The reference is **Logic Pro 13.0**. Development stopped with **Session 28 (final)** on 19 December 2026: every
test passes and the code builds with no warnings.

**Done and checked on screen** (sessions 24–28):

- Logic 13 main window, menu bar, tracks area, inspector, Browser;
- piano roll in the Logic 13 look: 2.8 % of pixels differ, with the cycle in the ruler of the piano roll, score and
  audio editor;
- mixer with Logic 13's measurements: 4.7 %, with folder strips;
- Live Loops, with grid Zoom;
- Step Sequencer, Play Surface;
- Compressor with all 7 circuits: the panel of 4 of them was compared pixel by pixel with Logic, with differences
  between 10 % and 16 %;
- Channel EQ, ChromaVerb and Tape Delay with exact parameters.

**Open.** The full, final list is at the end of [`docs/PARITA_VISIVA.md`](docs/PARITA_VISIVA.md), in the section
«Tutto ciò che resta aperto nel progetto» (in Italian). In short:

- dedicated interfaces for the other effects (they currently use the generic view);
- Sonora's own instruments (Alchemy, Sampler, vintage synths…) and original sound content;
- Remix FX, Space Designer, Delay Designer;
- score and Session Player details;
- some mixer options (Other Tracks, Same Channel Strip, folder bus);
- a few shortcut collisions caused by mapping ⌃ to Ctrl+Alt.

Some things cannot be replicated: the Browser's natural-language search and Splice sounds, the Touch Bar,
proprietary Dolby codecs and Logic 8–9 projects.

## Picking up the work

1. Read [`CLAUDE.md`](CLAUDE.md) (the rules), [`docs/ROADMAP.md`](docs/ROADMAP.md) and the latest sessions in
   [`docs/PARITA_VISIVA.md`](docs/PARITA_VISIVA.md).
2. Build, then run `cargo test -p engine`.
3. Visual parity needs a reference. You can use the official manual and your own copy of Logic, with the tools in
   `tools/audit-mac/`. Remove or adapt the parity tests that point to the audit data.
4. Work on one area at a time, with tests and on-screen checks, and log everything in `PARITA_VISIVA.md`.

Pull requests and forks are welcome.

## Acknowledgements

Special thanks to the **author of WSM ("Mac apps on Windows")**, which made it possible to run the official Logic Pro
app directly on a Windows PC. Without being able to watch the real app live (its menus, windows, behaviour and
parameters), this level of fidelity would not have been possible.

Thanks also to:

- the open-source projects Sonora is built on: [egui/eframe](https://github.com/emilk/egui),
  [cpal](https://github.com/RustAudio/cpal), [symphonia](https://github.com/pdeljanov/Symphonia), and all the crates
  listed in `Cargo.lock`;
- the [Inter](https://rsms.me/inter/) typeface (SIL OFL licence, `app/assets/Inter-OFL.txt`).

## License

Sonora's code is released under the **MIT** licence (see [`LICENSE`](LICENSE)). The Inter typeface keeps its own SIL
Open Font License.
