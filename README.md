# Sonora

**Una DAW per Windows scritta da zero in Rust, nata come progetto di fantasia: replicare 1:1 Logic Pro su Windows.**

> 🇬🇧 English summary [below](#english).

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
| Sessioni 24–26 | **audit su Logic 13.0** | nuova grafica scura, Browser unico, inspector unificato, Superficie sonora, nuovi comandi da tastiera, differenze 12.3→13.0 |

I dettagli sono qui:

- [`docs/ROADMAP.md`](docs/ROADMAP.md): tutte le fasi, con le pagine dei manuali, lo stato di ogni voce e i limiti
  su Windows.
- [`docs/PARITA_VISIVA.md`](docs/PARITA_VISIVA.md): il diario delle sessioni 9–26. Per ognuna riporta cosa è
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

Il riferimento attuale è **Logic Pro 13.0**. L'ultima sessione documentata è la 26 (dicembre 2026).

**Fatto e verificato**:

- finestra principale 13, barra dei menu, area tracce, inspector, Browser;
- Live Loops, Step sequencer, Superficie sonora;
- menu del mixer;
- parametri esatti di Channel EQ, Compressor, ChromaVerb e Tape Delay.

**Aperto** (dettagli in `docs/PARITA_VISIVA.md`, sessioni 25 e 26):

- **Piano roll**:
  - grafica non ancora aggiornata alla 13;
  - in Logic l'area del ciclo attiva compare anche nel righello del piano roll.
- **Mixer**:
  - misure di fader, pan e meter da rifare sulla 13;
  - Tracce cartella, Altre tracce e Fader lunghi si spuntano ma non fanno ancora nulla.
- **Compressor**: confronto con la 13 di tutti i modelli di circuito.
- **Barre dei menu di Mixer e Step sequencer** da rileggere a menu aperti nella 13.
- **Step sequencer**: popup Risoluzione e misure della riga, da verificare a schermo.
- **Live Loops**: strumento Zoom sulla griglia, Remix FX, profili per i controller.
- **Strumenti** (Alchemy, Sampler, synth vintage…): solo in parte. I contenuti sonori di Logic non si possono
  usare, quindi servono modelli e campioni originali.
- **Funzioni impossibili da replicare**: ricerca in linguaggio naturale e suoni Splice del Browser, Touch Bar,
  codec Dolby proprietari, progetti Logic 8–9.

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
## English

**Sonora** is a Windows DAW written from scratch in Rust. It started as a fantasy project: a 1:1 replica of
Logic Pro, behaviour and UI, for Windows. It contains no Apple code, artwork, icons, sounds, loops or presets, and
it is **not affiliated with or endorsed by Apple Inc.** «Logic Pro» is a trademark of Apple Inc.

- **Status:** experimental and unfinished. About 210k lines of Rust and over 1,000 automated tests. The current
  reference is Logic Pro 13.0: main window, tracks area, inspector, Browser, mixer, piano roll, score, Live Loops,
  Step Sequencer, Session Players, many effects with Logic's exact parameter ranges, and VST2/VST3/CLAP/ASIO hosting.
  The UI language is Italian, with English available.
- **Download:** see *Releases*. Unzip and run `Sonora.exe`, no installation needed.
- **Build:** use the Rust GNU toolchain (`x86_64-pc-windows-gnu`) with MinGW-w64, then `cargo build --release -p sonora`.
  `cargo test -p engine` runs the engine tests. The UI *parity tests* read private audit data that is not included.
- **How it was built:**
  - It was developed with an AI assistant (Anthropic's Claude), one guided session at a time.
  - Every feature started from Apple's public user manuals.
  - Look and behaviour were then checked against the real app, through a macOS accessibility-API audit (scripts in
    `tools/audit-mac/`) and pixel comparisons of screenshots.
  - The full history is in `docs/ROADMAP.md` and `docs/PARITA_VISIVA.md`, both in Italian.
- **Thanks:** special thanks to the **author of WSM ("Mac apps on Windows")**, which made it possible to run the
  official Logic Pro app directly on a Windows PC and study it live.
- **License:** MIT.
