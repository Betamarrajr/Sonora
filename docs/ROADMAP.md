# Roadmap di Sonora

Riferimento: **Logic Pro 12.3**. Le fasi sono ricavate capitolo per capitolo dai tre manuali ufficiali
(*Logic Pro User Guide* 1324 pagine, *Logic Pro Instruments* 752, *Logic Pro Effects* 390); dove i manuali non
bastano (soprattutto per l'aspetto grafico) si cercano sul web le informazioni pubbliche su design e funzioni.
Funzioni e organizzazione dell'interfaccia sono rifatte 1:1 per quanto possibile su Windows, scrivendo tutto da
zero: niente codice, grafica, icone, suoni, campioni, loop o preset di Apple. I numeri tra parentesi sono le pagine
dei manuali.

Ogni fase inizia confrontando il capitolo del manuale con ciò che Sonora fa già, riga per riga, e chiude le differenze.

Legenda: ✅ fatto · 🔶 parziale · ⬜ da fare

## Già disponibile (0.2)

- ✅ Progetti: nuovo, apri, salva, esporta WAV, annulla/ripristina
- ✅ Trasporto: play, stop, ciclo, metronomo, display BATT/BAT/DIV/TICK, BPM, tempo in chiave
- ✅ Tracce strumento con mute/solo, colori, meter
- ✅ Regioni MIDI: crea, sposta (anche tra tracce), ridimensiona, duplica, elimina
- ✅ Piano roll: disegno note, spostamento, durata, velocity, quantizzazione, selezione a riquadro
- ✅ Mixer: fader, pan, mandata riverbero, slot strumento ed effetti, master
- ✅ Plug-in VST3 (Kontakt, Omnisphere, …): scansione sicura, strumenti, effetti in insert, interfaccia del plug-in, stato salvato nel progetto, CC/pitch bend mappati, tempo e posizione inviati ai plug-in
- ✅ Ingresso MIDI esterno (tutte le tastiere collegate) e registrazione MIDI con pedale sustain
- ✅ Tastiera musicale dal computer
- 🔶 Effetti interni: EQ 3 bande, compressore, riverbero

## Fase 1 — Interfaccia e flusso di lavoro di base ✅ completata (versione 0.4)

- ✅ Barra di controllo: LCD a tre modalità (battute+tempo, battute grandi, ore:min:sec:fotogrammi), pre-conteggio, punch automatico, tempo corrente
- ✅ Barra di controllo personalizzabile (clic destro sulla barra o Vista → Personalizza), con pulsanti vista Libreria/Inspector/Editor/Mixer
- ✅ Libreria (Y) con patch di fabbrica, strumenti VST3 e patch dell'utente salvabili (con lo stato dei plug-in)
- ✅ Inspector della regione: mute, loop, quantizzazione, trasposizione, velocity (anche su più regioni), "Applica alle note"
- ✅ Strumenti (menu T): puntatore con selezione multipla e a riquadro, matita, gomma, forbici, colla, mute, zoom; nel piano roll anche velocity
- ✅ Screenset 1–9, mixer e piano roll in finestre separate, comandi da tastiera configurabili (Modifica → Comandi da tastiera)
- ✅ Tracce globali (G): arrangiamento (sezioni spostabili con il contenuto, duplicabili), marker, tempo con cambi di tempo
- ✅ Fine del brano trascinabile; regioni in loop fino alla regione successiva o alla fine del brano
- ✅ Barre di scorrimento orizzontali, Shift+rotella e rotella sul righello
- ✅ Traccia Metrica (cambi di tempo in chiave, anche 6/8, 7/8…), traccia Accordi con riconoscimento automatico, traccia Trasposizione globale (batterie escluse)

## Fase 2 — Registrazione ✅ completata (versioni 0.6–0.7)

- ✅ Pre-conteggio, punch in/out, take multipli e cartelle take (MIDI e audio): scelta della take, appiattisci, spacchetta in nuove tracce, elimina take
- ✅ Registrazione MIDI in ciclo: crea cartelle take, unisci (overdub), sostituisci; Note Repeat (1/4…1/32, terzine, gate); inserimento a passi (MIDI In nel piano roll)
- ✅ Cattura come registrazione (Shift+R): ciò che hai suonato durante l'ultima riproduzione diventa una regione
- ✅ Tracce audio: importazione (menu e trascinamento), registrazione dall'ingresso (WASAPI), pulsanti R e I, monitoraggio di ingresso attraverso gli effetti, scelta dei dispositivi e del buffer, compensazione della latenza e ritardo di registrazione, file nella cartella del progetto
- ✅ Comping audio con Quick Swipe nell'editor Traccia audio (dissolvenze incrociate automatiche)
- ✅ Driver ASIO (host scritto da zero, senza SDK): scelta del driver, buffer, coppia di uscite del master, ingressi, pannello di controllo del driver, latenza riportata dal driver compensata

## Fase 3 — Audio e arrangiamento ✅ completata (versione 0.8)

- ✅ Importazione WAV, AIFF, MP3, FLAC, OGG, M4A/AAC/ALAC, CAF; forme d'onda; editor Traccia audio
- ✅ Editor File audio: normalizza, dissolvenze, silenzio, inverti, inverti fase, guadagno (annullabili)
- ✅ Taglio, unione (in un nuovo file), loop delle regioni audio, dissolvenze e dissolvenze incrociate, guadagno e normalizzazione della regione
- ✅ Flex Time (durata della regione, Alt+trascina il bordo, "segui il tempo del progetto") e Flex Pitch (trasposizione della regione e modifica delle singole note)
- ✅ Smart Tempo: rilevamento del tempo, adatta la regione al progetto o il progetto alla regione
- ✅ Stack di tracce (cartella e somma), alternative di traccia, Freeze, Bounce in place
- ✅ Browser: file del progetto, tutti i file, loop (con tempo rilevato), anteprima e trascinamento
- ✅ Traccia Accordi con editor degli accordi (niente sovrapposizioni), sezioni dell'arrangiamento ridimensionabili

## Revisione 1:1 con Logic ✅ (versione 0.9)

Tutto ciò che è stato fatto nelle fasi 1–3 è stato confrontato con Logic: comandi da tastiera (Comando → Ctrl,
Opzione → Alt, Control → Ctrl+Alt), zone del puntatore sulle regioni, strumenti Testo/Solo/Dissolvenza/Selezione,
finestre Nuove tracce e Crea stack di tracce, piano roll, tracce globali e Flex.

## Fase 4 — Mix ✅ completata (versione 0.10)

- ✅ Bus aux, mandate multiple (pre/post), sottogruppi, VCA, gruppi
- ✅ Automazione (Off, Read, Touch, Latch, Write) di volume, pan, mute, mandate e parametri dei plug-in
- ✅ Uscite multiple dei plug-in (es. le uscite di Kontakt su canali aux separati)
- ✅ Compensazione della latenza dei plug-in
- ✅ Smart Controls
- ✅ Arpeggiatore ed effetti MIDI
- ✅ Plug-in VST2 e CLAP

## Nuovo piano (dalla versione 0.10)

Le fasi 1–4 restano fatte ma sono "di base": le parti che mancano dei loro capitoli vengono completate nelle fasi 5–10.
Priorità alle **funzioni**: gli strumenti e i contenuti sonori (preset, patch, loop, kit, campioni) sono spostati nella
parte **Extra**, da fare dopo; nel frattempo si suona con i plug-in VST.

### Parte A — Funzioni del manuale principale

**Fase 5 — Basi, progetti e tracce** (User Guide 13–190) — ✅ completata (versione 0.12)
- ✅ Finestre come in Logic: liste Event, Marker, Tempo, Signature; Note Pad; Undo History; Project Info; Go to Position; visori grandi
- ✅ Tutti gli strumenti nell'ordine e con i nomi del menu di Logic, menu strumento clic sinistro e Ctrl+clic (anche nel piano roll), tasto destro configurabile
- ✅ All'avvio solo "Scegli un progetto" (Nuovo progetto, Recenti, I miei modelli, Dettagli con tempo, tonalità, metro, griglia musicale, Flex Time per l'audio importato, dispositivi, frequenze), poi la finestra principale con "Crea nuova traccia"
- ✅ "Crea nuova traccia" con le quattro schede di Logic (MIDI, Motivo, Session Player, Audio), Dettagli per ogni tipo, multi-timbrico, Crescente, numero di tracce e pulsante ?
- ✅ Alternative e backup del progetto, autosave con recupero, consolidamento, pulizia, importazione di tracce e impostazioni
- ✅ Inspector della traccia e della regione con i nomi di Logic ("Traccia: …", "Regione: …"), intestazioni configurabili con impostazioni di default dell'utente
- ✅ Allinea (Snap) come in Logic: pulsante On/Off (Ctrl+G), Smart che segue lo zoom, Misura, Battito, Divisione, Tick, Fotogrammi, Quarti di fotogramma, Campioni, valore assoluto/relativo, guide di allineamento; Ctrl+Alt e Ctrl+Alt+Shift durante il trascinamento; Allinea separato nel piano roll con i valori di nota
- ✅ Trascina: Sovrapposizione, Nessuna sovrapposizione, Dissolvenza incrociata, Ridistribuzione D/S
- ✅ Forbici come in Logic (tieni premuto, fumetto con il punto di taglio, taglio al rilascio, Alt = parti uguali); note nel piano roll con fumetto Posizione/Tono e Tono/Velocity
- ✅ Loop delle regioni con il contenuto (note e forma d'onda) ripetuto e la tacca a ogni ripetizione
- ✅ Aiuto rapido (pulsante ?, Aiuto > Aiuto rapido) nei tre modi: pannello inspector, finestra fluttuante, fumetti con i consigli sulle aree principali
- ✅ Barra di controllo: Interrompi/Riproduci/Registra nell'ordine di Logic con i menu delle opzioni, Ciclo con Salta ciclo e Imposta localizzatori automaticamente, LCD con i modi Battute e progetto, Battute e tempo, Battiti, Tempo, Personalizzato e varianti grandi
- ✅ Barra strumenti (Vista > Mostra barra strumenti)
- ✅ Menu contestuali delle intestazioni, dell'area vuota delle intestazioni e dell'area tracce come in Logic; menu Vista, Aiuto, Navigazione e Registra riorganizzati; tracce globali Arrangiamento, Marcatore, Ritmo, Metro e armatura, Accordo
- ✅ Traccia Groove, Articulation Set, elaborazione basata sulla selezione, bounce ed esportazione, file MIDI, canale MIDI su tutti gli eventi

Rimandato alla Fase 6 (come concordato, fatto nella 0.13): tracce MIDI esterne, punch rapido e monitoraggio automatico, Registrazione ritmo libero e Flashback, Region Inspector fluttuante, articolazioni nel piano roll, unione delle patch della Libreria. Session Player, Motivo/step sequencer e Live Loops restano nelle loro fasi.

**Verifica 1:1 della Fase 5** (fonti: Logic Pro User Guide 12.3, support.apple.com, schermate di riferimento)
| Funzione | Esito |
|---|---|
| Allinea / Snap (valori, On/Off, Smart, modificatori) | corretta e completata |
| Forbici | corretta (prima tagliava al clic sulla griglia fissa) |
| Trascinamento note nel piano roll | corretto (prima griglia fissa) |
| Trascina (drag mode) | aggiunta |
| Menu strumenti | corretto (nomi, segno di spunta, Ctrl+clic di default = Selezione a cornice) |
| Ripetizioni del loop | corrette (ora mostrano il contenuto) |
| Avvio e Scegli un progetto | corretto (solo la finestra di scelta all'avvio) |
| Crea nuova traccia | rifatta come in Logic |
| Aiuto rapido | aggiunto |
| Opzioni dei pulsanti della barra di controllo, LCD | aggiunte |
| Nomi di menu, inspector e tracce globali | allineati alla versione italiana di Logic |
| Nome delle note (Do centrale = C3) | corretto nel piano roll |

**Fase 6 — Registrazione, loop e file** (User Guide 191–287) — ✅ completata (versione 0.13)
- ✅ Importazione da Logic Pro tramite le esportazioni ufficiali: AAF (file esterni e audio incorporato, posizioni, guadagno),
  Final Cut Pro XML (FCPXML e XML di Final Cut Pro 7, ruoli come tracce, volume, pan e automazione del volume, scelta della
  frequenza come in Logic), file MIDI, più file audio con "Aggiungi file selezionati" (nuove tracce, tracce esistenti, una traccia);
  importazione completa del pacchetto .logicx (`app/src/logicproj.rs` legge `Alternatives/000/ProjectData`): tracce con nome,
  colore, volume, pan, mute e solo dal mixer del progetto, regioni MIDI (note con velocity, canale e durata; controller,
  program change, pitch bend, aftertouch) e audio (offset e durata in frame, file risolti nel pacchetto o nel percorso salvato),
  loop e mute delle regioni, cambi di tempo, metro e tonalità (anche multipli), marcatori con i nomi RTF e sezioni di
  arrangiamento; più tempo/metro/tonalità/frequenza e i file della cartella Media posizionati con il riferimento temporale BWF.
  Restano fuori i dati che il formato non espone in forma stabile o che richiedono i plug-in di Logic (plug-in, invii, automazioni, patch degli strumenti) e gli stack di tracce, che vengono appiattiti. File > Importa con le voci di Logic e "Altro…"
- ✅ Registrazione: tutti i modi di sovrapposizione MIDI e audio con ciclo attivo e non attivo, Sostituisci, punch al volo,
  Punch rapido (Quick Punch-In, con la coda di ingresso), Autopunch (anche da selezione a cornice), multitraccia, take a strati,
  Scarta registrazione e torna all'ultima posizione di riproduzione, conteggio e pre-roll, formati AIFF/WAVE (BWF)/CAF a 16/24/32 bit float,
  colorazione delle take, Monitoraggio ingresso automatico, Modalità di monitoraggio a bassa latenza
- ✅ Flashback Capture (anche MIDI a trasporto fermo e audio dalla coda di ingresso) e Registrazione ritmo libero
- ✅ Metronomo completo (clic semplice o avanzato su misura, gruppi, battiti e divisioni, polifonico, tono, clic MIDI su porta esterna)
  e Impostazioni registrazione / Impostazioni metronomo nelle impostazioni del progetto; menu Registra come in Logic 12
- ✅ Barra di controllo di Logic 12 con la finestra Personalizza (Vista, Trasporto, Schermo LCD, Modalità e funzioni), Accordatore,
  Modo Solo, tastiera musicale, tastiera su schermo, tastiera per l'inserimento a passi, Ripeti nota, Cancellazione puntuale
- ✅ Comping completo: corsie delle take, Quick Swipe, buchi, bordi e sezioni trascinabili, comp con nome, menu della cartella
  take con tutte le voci di Logic, Appiattisci, Appiattisci e unisci, Esporta, Spacchetta (quattro modi), Impacchetta,
  taglio e ritaglio ai bordi del comp, modifica delle take con Quick Swipe disattivato
- ✅ Browser Loop equivalente agli Apple Loops: pulsanti e colonne, genere/strumento/descrittori/preferiti, scala, tonalità,
  ricerca con le recenti, ordinamento, anteprima a tempo e in tonalità, famiglie di loop, Aggiungi alla libreria dei loop,
  cartelle di loop senza tag (funziona con i loop dell'utente; i loop di Sonora sono nella parte Extra)
- ✅ Browser Audio del progetto (file e regioni, non usati in rosso, menu Modifica/File audio/Vista, raggruppamenti,
  ottimizza, copia/converti, sposta, esporta/importa informazioni delle regioni) e Tutti i file (Computer/Home/Progetto,
  avanti/indietro, percorso, vista elenco e colonne, ricerca con fino a 10 condizioni, segnalibri)
- ✅ Recuperati dalla Fase 5: tracce MIDI esterne (scheda MIDI esterno di Crea nuova traccia con Destinazione MIDI, canali
  crescenti e plug-in External Instrument con ingresso audio; Inspector con porta, canale, programma, banco, volume e pan;
  Ctrl+Alt+X), Inspector della regione mobile (Alt+Maiusc+R), articolazioni nel piano roll (menu Articolazione, menu
  contestuale, fumetto, Vista > Imposta colore nota), unione delle patch della Libreria (Effetti MIDI, Strumento,
  Effetti audio, Mandate)

Limiti noti (Windows): le porte MIDI virtuali richiedono un driver (per esempio loopMIDI); la riduzione dei dati MIDI non ha
effetto finché non si registrano i controller continui; la Registrazione ritmo libero applica un tempo medio (la mappa del
tempo arriva con la Fase 13). Session Player, Motivo e Live Loops restano nelle Fasi 9, 11 e 12.

**Verifica 1:1 della Fase 6** (fonti: Logic Pro User Guide 12.3, Novità di Logic Pro 12, schermate di riferimento)
| Funzione | Esito |
|---|---|
| Menu Registra e barra di controllo di Logic 12 | rifatti come nelle schermate (ordine, pulsanti, menu dei pulsanti) |
| Registrazioni MIDI/audio sovrapposte (ciclo on/off) | tutte le voci del manuale, con test automatici |
| Conteggio, pre-roll, metronomo | corretti (conteggio a battute e battiti, gruppi 6/8, 7/8, 5/8) |
| Comping | rifatto sul capitolo "Comp your audio recordings" |
| Importazione FCPXML/AAF/.logicx | aggiunta (finestre di scelta come nel manuale) |
| Browser Loop, Audio del progetto, Tutti i file | aggiunti |
| Colore delle note nel piano roll | corretto: di default il colore della regione, come in Logic |
| Browser dal Browser Loop | corretto: passa ai Browser invece di chiudere il pannello |

**Fase 7 — Arrangiamento, editor audio, Flex e Varispeed** ✅ completata (versione 0.14) (User Guide 288–377, 436–459)
- ✅ Tutte le funzioni dell'area tracce e dei menu Modifica/Funzioni, parametri della regione completi
- ✅ Accordi completi (Chord ID su regioni MIDI e audio, accordi nelle regioni)
- ✅ Dissolvenze e dissolvenze incrociate complete (curve, tipi), rimozione dei passaggi silenziosi (Strip Silence)
- ✅ Cartelle (folder), groove template
- ✅ Editor Traccia audio completo; Flex Time e Flex Pitch completi con le novità della 12.3 (casella Flex, Smart Tempo, File Tempo)
- ✅ Varispeed

Limiti noti: con il Varispeed la registrazione segue la velocità come un nastro (l'ingresso viene ricampionato);
"Segui il tempo" usa un rapporto costante dentro la regione, le variazioni interne si conformano con Smart Tempo
"allinea battute/battiti"; i battiti Smart Tempo partono da un tempo costante affinato sui transienti (manca ancora
l'editor Smart Tempo, Fase 13).

**Verifica 1:1 della Fase 7** (fonti: Logic Pro User Guide 12.3, cap. Arrangiamento, Flex, Editor Traccia audio, Varispeed)
| Funzione | Esito |
|---|---|
| Tab nella finestra Modifica accordo | crea l'accordo alla battuta successiva (segue Allinea); se non cambia, allunga il precedente |
| Cartelle | impacchetta su stessa traccia o nuova traccia cartella, cartella vuota, spacchetta, livelli, titolo, trascina dentro |
| Groove template | periodo a battute intere, primo attacco per posizione, sorgente eliminata = nessun effetto (test) |
| Dissolvenze dal riquadro | le quattro regole del manuale (test) |
| Algoritmi Flex | lunghezze corrette, Ritmico riempie gli spazi, scala maggiore/minore (test) |
| Marcatori Flex | 1 marcatore in alto, 3 in basso, salto all'attacco quando si attraversa, Alt senza stretch |
| Editor Traccia audio | regole del manuale (taglio delle sovrapposizioni, ritaglio negli angoli, riquadro in basso) |
| Varispeed | −50…+100 %, unità %/bpm/st/Hz, posizione doppia a +100 % (test) |

**Hotfix 0.14.1 — Verifica sul Logic Pro 12.3 reale** ✅ completata: barra dei menu, menu locali dell'area tracce e del
piano roll, menu contestuale delle regioni, barra di controllo e LCD personalizzato, mixer (Master, Preview, Click,
menu Mandate/Uscita), inspector, finestra di avvio, attivazione Flex, editor file audio, nomi IT/EN.

**Fase 8 — Editor MIDI ed editor avanzati** ✅ completata (versione 0.15) (User Guide 378–402, 460–538)
- ✅ 18 preset di MIDI Transform, Step Editor (C2–C7, velocity come opacità), note fantasma di più regioni, Link e One Track,
  dequantizza, Seleziona note più alte/più basse, colonna Mute nella Event List

**Fasi 9–16** ✅ completate e riviste (versione 0.16). La revisione ha trovato e corretto parti che c'erano solo
nell'interfaccia; qui sotto lo stato reale.

**Fase 9 — Session Player** (User Guide 403–435)
- ✅ Il Session Player è un tipo di regione, come in Logic: la traccia usa uno strumento normale (anche VST). I progetti
  precedenti si convertono all'apertura
- ✅ Drummer (acustico, elettronico, percussioni), Bass Player e Keyboard Player: stili con groove propri (cassa in quattro,
  half-time, boom bap, rullate trap, spazzole, basso camminante, slap, 808, accordi spezzati, ritmici, arpeggi, pad),
  pad semplice/complesso e piano/forte, fill, swing, pezzi del kit, segui accordi (anche minori, settime e accordi con
  basso), segui ritmo del Drummer, Rigenera (seed: stesse note a parità di impostazioni), conversione in regione MIDI
- ✅ Rigenerazione automatica quando cambiano lunghezza della regione, metro o accordi; l'editor si apre selezionando la regione
- ✅ Preset di esecuzione con i nomi dei musicisti: catalogo negli stili, preset con nomi originali e parametri salvabili
  (`Project::sp_presets`, allineamento 0.16.1)
- ✅ Mappatura delle note per kit di batteria VST: i 17 pezzi del Drummer (cassa, rullante, charleston chiuso/aperto,
  tom, crash, ride, battimani, tamburello, campanaccio, shaker) hanno una nota di destinazione 0–127 in
  `SessionPlayerParams::drum_map`; si applica in `spgen::generate_notes` (quindi a regioni, celle Live Loops e anteprima),
  si modifica nella scheda Dettagli dell'editor e si ripristina a General MIDI. Test `mappatura_kit_vst_rimappa_le_note`

**Fase 10 — Mix, automazione e Smart Controls completi** (User Guide 539–657)
- ✅ Formato d'ingresso del channel strip collegato all'ingresso reale (mono, stereo, sinistra, destra)
- ✅ Etichette I/O applicate a ingressi, bus e uscita stereo in mixer, inspector e menu
- ✅ Impostazioni del channel strip: salvano lo stato dei plug-in e al caricamento creano istanze nuove
- ✅ Automazione di regione: letta dal motore, si sposta con la regione, Mix > Converti automazione nei due sensi, curva
  disegnata nella regione
- ✅ Automation Event List, Smart Controls con layout, preset e confronto
- ✅ Scrittura dell'automazione da controller esterni (superfici: `ctlsurf::touch_param` + `Command::AutoOverride`) e
  aggancio dell'automazione alla griglia (`snap::snap_automation`, si esclude con Ctrl)

**Fase 11 — Live Loops** (User Guide 658–694)
- ✅ Le celle contengono una propria regione (MIDI, audio, Motivo, Drummer/Session Player) e suonano davvero, in loop, al
  posto delle regioni della traccia; avvio e arresto quantizzati alla battuta; trigger di scena (le tracce senza cella si
  fermano), stop per traccia e stop generale; anello di avanzamento e lampeggio in coda; scene rinominabili, duplicabili ed
  eliminabili; copia regioni → griglia e cella → area tracce
- ✅ Registrazione direttamente in una cella (`ll_rec`: secondo clic sulla cella o stop del trasporto), modifica del
  contenuto negli editor, Inizio quantizzazione a 16 voci (anche diverse da 1 battuta)

**Fase 12 — Step Sequencer** (User Guide 695–731)
- ✅ Le regioni Motivo suonano: il pattern si ripete per tutta la regione, con rotazione (anche negativa), loop di riga,
  avanti/indietro/ping-pong/casuale, gate, legatura, offset, ripetizione nota, probabilità (stabile per regione), ottava e
  trasposizione; nuove tracce Motivo dalla finestra Nuove tracce

**Fase 13 — Tracce globali complete** (User Guide 732–801)
- ✅ Mappatura dei battiti: si trascina un punto sull'evento e il tempo si ricalcola (test)
- ✅ Editor Ritmo smart modificabile (trascina, doppio clic per aggiungere, clic destro per eliminare), Operazioni sul ritmo,
  Elenco ritmo, traccia Volume del progetto
- ✅ Interprete ritmo (`app/src/tempoops.rs`: finestra, conteggio, finestra di risposta, variazione massima, smoothing,
  registrazione; menu Arrangiamento ▸ Interprete ritmo…)

**Fasi 14–15 — Partitura** (User Guide 802–907)
- ✅ Motore di notazione nuovo: note per gradi con alterazioni secondo la tonalità e armatura, valori quantizzati e scomposti
  per movimento, legature di valore, punti, pause, travature e code, interpretazione delle note brevi, chiavi automatiche
  (violino, basso, pianoforte, percussioni con teste a croce), tempi in chiave e cambi
- ✅ Viste Lineare, Pagina (impaginata) e Lead Sheet (sigle degli accordi); Score Set; stili di rigo personalizzati
  scelti dall'Inspector
- ✅ Modifica: clic per selezionare, doppio clic o strumento Nota per inserire, trascinamento per altezza (per gradi) e
  posizione, Canc per eliminare; simboli della Part Box sul rigo (articolazioni, forcelle, legature, ripetizioni, pedale…)
- ✅ Stampa (partitura impaginata aperta nel visualizzatore, anche in PDF) e Salva come SVG; esportazione MusicXML reale
- ✅ Griglie di accordi nella partitura (`scorecfg::chord_grid_library`) e terzine (valori e quantizzazione: minima,
  semiminima, croma e semicroma di terzina)
- ✅ Più voci sullo stesso rigo: la voce segue il canale MIDI della nota (canale 1 = voce 1, 2 = voce 2, ...),
  con `Measure.voices` in `app/src/notation.rs`; ogni voce ha i suoi eventi e le sue pause, gambi in su per la voce 1 e
  in giù per la voce 2 (e alternate), pause della voce 2 spostate in basso; il MusicXML esporta `<voice>` e `<backup>`.
  Assegnazione dal menu Attributi note > Voce e dall'Inspector (Canale MIDI/Voce). Test `voci_separate_sullo_stesso_rigo`
  e `canale_zero_e_voce_uno`

**Fase 16 — Condivisione ed esportazione** (User Guide 908–930)
- ✅ Bounce dell'uscita stereo (Progetto o sezione, Condividi > Esporta brano su disco): mix completo con il master,
  intervallo (ciclo, fine del contenuto, fine del progetto), coda, normalizzazione, dither (TPDF e due livelli di
  modellazione del rumore), formati aggiuntivi nello stesso passaggio
- ✅ Esportazione in XML di Final Cut Pro (tracce audio) e importazione MusicXML (anche i file con DOCTYPE, come quelli reali;
  corretto anche l'import FCPXML)
- ✅ Esportazione AAF (`app/src/aafexport.rs`: modello `assets/aaf_template.aaf`, WAVE L/R + NetworkLocator) e formati
  compressi MP3/AAC con i codificatori di Windows (`app/src/mfenc.rs`, Media Foundation)

**Versione 0.16.1 — Allineamento a Logic 12.3 delle fasi 8–16** (verifica sulla versione Mac)
- ✅ Session Player: catalogo degli stili nei gruppi di Logic, preset con nomi originali, schede Principale/Dettagli/Manuale
  con tutti i parametri di batteria, basso e tastiere, Accordi, Converti in regione MIDI/motivo, progressione di default
- ✅ Live Loops: vista affiancata alle tracce, Inizio quantizzazione (16 voci), pulsanti delle scene e stop per riga,
  inspector della cella (Modalità attivazione, Riproduci da, Inizio, Loop, Lunghezze, Muto, Velocity, Trasponi, Quantizza,
  Registrazione), cella aperta negli editor, regione in grigio mentre la cella suona, trascinamento di regioni nelle celle,
  registrazione nella cella, menu della cella e Funzioni ▸ Crea cella
- ✅ Step Sequencer: Attivo/Non attivo e 11 modalità di modifica, scala con popover, controlli per riga, motivi nuovi viola
  da 2 battute con 8 righe sulla scala del progetto
- ✅ Editor step con Set di corsie, corsie dei controller e inspector della corsia; area Automazione/MIDI del piano roll
  (Automazione · MIDI · Usati); eventi controller nelle regioni (riprodotti dal motore)
- ✅ Elenco eventi (filtri, colonne L/M, Vista, "N eventi", set Senza nome, Granularità) e finestra Trasforma (modalità,
  7 condizioni, operazioni, Seleziona/Esegui, set di trasformazioni)
- ✅ Automazione: Taglia, Relativa, Registra automazione con regioni MIDI, Traccia/Regione, Allinea automazione e scarto,
  Elenco eventi automazione nel formato di Logic; Smart Controls con Traccia/Master, Confronta, schede Controlli,
  Tasti articolazione, EQ, layout con Automatici e inspector della mappatura
- ✅ Ritmo: Operazioni sul ritmo con le 7 operazioni, grafico e Annulla; Interprete ritmo
- ✅ Partitura: Vista lineare / a più righe / pagine, inspector (Filtro, Regione, Evento), menu Layout/Modifica/Funzioni/Vista,
  Impostazioni progetto ▸ Partitura in 8 schede, pedale dal Sustain, terzine nel Riquadro parti
- ✅ Bounce del progetto come in Logic (Non compresso AIFF/WAVE/CAF, MP3 e M4A: AAC con i codificatori di Windows,
  Interlacciato/Diviso, dithering POW-R, normalizzazione, passaggio del 2° ciclo, spazio richiesto) ed Esporta ▸ Progetto
  come file AAF (WAVE mono .L/.R nella cartella "Audio Files")
- ✅ Menu Finestra: Trasformazione MIDI, finestre fluttuanti dei controlli di riproduzione e dell'Evento, Nascondi tutte
  le finestre dei plugin

**Verifica delle fasi 8–16 sul manuale (dopo la 0.16.1)** — fonti: Logic Pro User Guide (Live Loops, Step Sequencer,
Trasforma, Automazione, Smart Controls, Operazioni sul ritmo)
- ✅ Icone mancanti sostituite con simboli presenti nei font; icona Live Loops centrata nella barra di controllo
- ✅ Session Player: ogni parametro ha effetto (test automatico), fill, mezzo/doppio tempo, swing, anticipo del basso
- ✅ Live Loops: Attivazione traccia nella colonna divisoria (celle/regioni), registrazione della performance nell'area
  Tracce, Invio, Ctrl+Fine, selezione multipla con Maiusc; Riproduci da a 4 voci (Inizio, Posizione di interruzione,
  Posizione della cella in riproduzione, Posizione della testina); Inizio quantizzazione per cella e per scena (Globale);
  Q inizio loop (Non attivo, Attivo, Attivo mantieni inizio); primo passaggio da Inizio e poi solo il loop; Fine cella alla
  fine del giro del loop; coda delle celle e delle scene (Alt+clic, Alt+Invio, celle in coda all'avvio e allo stop);
  menu della scena (Modalità riproduzione, Inizio quantizzazione, Imposta tutti i pulsanti scena, Copia qui le celle in
  riproduzione, Inserisci scena vuota, Duplica, Rinomina, Elimina); scene selezionabili dal nome, frecce/Maiusc, Canc,
  trascinamento per riordinare; pulsante scena momentaneo e Riattiva
- ✅ Trasforma: Min/Max corretti, operazioni Ribalta, Dividi, Scala, Intervallo, Cresc. relativo; condizioni ≤/≥
- ✅ Step Sequencer: modalità Mescola/Pendolo/Vagabondo, sotto-righe, righe di automazione (Latch/Slide), menu "+",
  Browser motivi, Salva motivo/modello, ascolto della riga, scorciatoie delle modalità di modifica
- ✅ Automazione Taglia/Relativa sulla curva secondaria; Smart Controls con più mappature e Learn
- ✅ Operazioni sul ritmo: tipi di curva, Scala in %, ritmo costante dalla media, anteprima rossa

**Verifica sul manuale — secondo giro (oltre Live Loops)**
- ✅ Session Player: channel strip di partenza (EQ; compressore per basso e tastiere; riverbero per le tastiere)
- ✅ Interprete ritmo: Finestra in tick, conteggio, Risposta ritmo, Modifica max., Smussatura, Pre/Post giallo/rosso,
  registrazione del ritmo solo in registrazione, suona solo la traccia selezionata
- ✅ Smart Controls: ogni mappatura con intervallo, inversione e grafico propri; riordino; grafico di mappatura
  (curve predefinite, punti, Alt+trascinamento, Inverti, Azzera, Copia/Incolla)
- ✅ Elenco eventi: menu Modifica completo (Seleziona…), frecce, MIDI Out, Dequantizza, Blocca/Sblocca SMPTE,
  Vista come tempo, Lunghezza come posizione assoluta, SysEx esadecimale
- ✅ Step Editor: parametri corsia (Nome, Griglia, Penna/Lunghezza nota, Stile, Ritardo, Lunghezza, Stato, Canale,
  Numero), modalità charleston, Crea corsia (copia), Crea più corsie, Converti corsia, Seleziona tutte le corsie,
  Definizione automatica, Fissa valore
- ✅ Note: Dequantizza ripristina la posizione originale; Blocca posizione SMPTE (note e regioni) segue i cambi di ritmo
- ✅ Copia eventi MIDI… (9 modalità, copie, nuova regione); Converti pedale sustain in lunghezza nota; Includi eventi
  non di nota; Inserisci impostazioni MIDI dello strumento come eventi
- ✅ Automazione: Sposta dati regione ↔ traccia (attuale/tutti), Elimina tutte le automazioni della regione
- ✅ Copia/Inserisci scena sulla testina (Taglia/Inserisci tempo)
- ✅ Partitura: menu Modifica, Funzioni (Eventi di note, Attributi note: alterazione, gambi, nascondi), Vista
  (intestazioni regioni, riproduzione con scorrimento), Inserimento diatonico
- ✅ Maniglie tempo nel piano roll (allunga/comprimi rispetto al perno, Maiusc inverte, parte bassa sposta il bordo)
- ✅ Canale MIDI per nota (Elenco eventi, playback) e Imposta canale MIDI su numero voce
- ✅ Partitura: simboli selezionabili e spostabili in verticale, Allinea; inspector nella finestra staccata;
  Ctrl+5; valori di default dell'inserimento (velocity, canale) usati davvero
- ✅ Mixer: Impostazione prima dell'EQ come in Logic; Stereo Out con Impostazione, EQ, Read, bilanciamento

**Correzioni della versione 0.16.1**
- ✅ Scegli un progetto: un solo riquadro selezionato (i clic si leggono prima di disegnare; dopo la finestra di avvio la
  finestra non resta trasparente, che su Windows con OpenGL poteva mostrare resti del fotogramma precedente)
- ✅ Partitura: chiavi, alterazioni, armatura e simboli della Part Box disegnati come vettori (prima erano caratteri musicali
  Unicode che su Windows mancano nei font e comparivano come quadrati); valgono anche per la stampa

**Fase 17 — Surround e Spatial Audio** (User Guide 931–1015): panner surround e 3D, effetti multicanale, esportazione ADM BWF.
Il renderer certificato Dolby è proprietario: Sonora avrà un renderer proprio
- ✅ (A) Modello: 10 formati surround, Spatial Audio Dolby Atmos (7.1.2, 24 fps, tracce su Surround, plug-in sul master), uscite Surround/Object, formato d'ingresso Surround, parametri del Surround Panner/Balancer/3D Object Panner per traccia, preset e predefinito, automazione `AutoParam::Spatial`
- ✅ (A) Motore: bus multicanale del letto, panner (angolo, diversity, elevazione planare/sferica, spread, centro/LFE, altoparlanti spenti, separazione XF/XR/Y), balancer, oggetti, effetti del master surround (Guadagno multicanale, Down Mixer, Upmixer), renderer Dolby Atmos di Sonora (formati di monitoraggio 2.0/5.1/7.1/5.1.2/5.1.4/7.1.4, downmix Lo/Ro, PLIIx, Lt/Rt, fase 90, trim e bilanciamenti, binaurale semplice con Off/Near/Mid/Far), misuratori multicanale, uscita secondo le assegnazioni I/O o ripiegamento stereo
- ✅ (A) Ordine dei misuratori (DTS, SMPTE/ITU, In senso orario, Film), assegnazioni I/O Default/ITU/WG-4, estensioni del bounce
- ✅ (A) Bounce surround interlacciato/diviso; esportazione/importazione ADM BWF (chna + axml BS.2076, BW64 oltre 4 GB, automazione degli oggetti)
- ✅ (B) Surround Panner (mono/stereo) e Surround Balancer nel channel strip e nell'intestazione (punti degli altoparlanti del formato, cursore Elevazione, doppio clic: finestra, Alt+clic: ripristina, Ctrl+clic: Pan/3D Object Panner); finestra con Link, Planare/Sferica, griglia 4 cerchi × 8 settori, anello della diversity (L blu/R verde), altoparlanti on/off, puck L/R/centrale (Ctrl blocca diversity, Ctrl+Maiusc l'angolo), Angolo/Diversity–Quantità/Elevazione/Spread, Centro/LFE (+6…−∞), Separazione XF/XR/Y con riquadro trascinabile; Alt+clic sui campi: predefinito
- ✅ (B) 3D Object Panner: controllo quadrato, finestra con griglia superiore/inferiore, puck L/R/centrale (inversione oltre il centro), alone della dimensione, Sinistra/Destra, Dietro/Davanti, Elevazione, Dimensione, Spread
- ✅ (B) Menu Impostazioni dei panner: Copia/Incolla, Ripristina, Salva come predefinito, preset su file (Plug-In Settings); automazione dei parametri nel menu della corsia e registrazione Touch/Latch/Write
- ✅ (B) Uscita ▸ Surround, Pan / 3D Object Panner (anche su più canali selezionati), formato d'ingresso Surround, misuratori multicanale senza etichette (tracce e canale surround master, alti separati), Stereo Out nascosto o senza slot, canale surround master con slot, Bnc, fader, M/D
- ✅ (B) Impostazioni ▸ Audio ▸ Assegnazioni I/O (Uscita, Estensioni bounce, Ingresso; Mostra come; Default/ITU/WG-4; Ripristina estensioni) copiate nel progetto per il motore; Impostazioni ▸ Vista ▸ Mixer ▸ Ordine canali; Impostazioni progetto ▸ Audio: Formato surround e Spatial Audio; Scegli un progetto ▸ Dettagli: Formato surround e Spatial Audio; Nuove tracce: Uscita ▸ Surround; tracce nuove dei progetti Atmos come tracce letto
- ⏳ (B) Comandi legacy (Compensazione livello, progetti Logic 8–9) e simboli grafici del pulsante Formato (cerchi/quadrato): non necessari / testo; comando da tastiera «Apri impostazioni surround» (Fase 19)
- ✅ (C) Mix ▸ Dolby Atmos… (in un progetto non Atmos chiede di abilitare Spatial Audio); plug-in Dolby Atmos (renderer Sonora): formato di monitoraggio (Binaurale / altoparlanti dedicati), pulsante Lista, 3D Object Viewer (trascinamento → Personalizzata, 6 rotazioni, sfere blu/bianche, alone della dimensione), Letto e oggetti (cerchio/doppio cerchio, selezione, Canali oggetto in ingresso x/118, tracce selezionate → oggetti/letto), Rendering binaurale (Off/Near/Mid/Far, LFE fisso, attivo solo col binaurale), Downmix e trim (5.1 e 5.1.x, Da 5.1 a 2.0, 5 layout, Automatico/Manuale, Surround/Altezza, Sopra la testa/Piano dell'ascoltatore), menu Impostazioni (Ripristina, Salva come, preset)
- ✅ (C) File ▸ Esporta ▸ Progetto come audio spaziale… (Progetto/Selezione, ADM BWF 48 kHz; DD+ Film/Musica con bit rate, AC-4 L4, «Esporta anche un master ADM BWF») e File ▸ Importa ▸ Crea progetto da ADM BWF… (`app/src/spatialui.rs`)
- ✅ (C) Effetti multicanale (`engine/src/surfx.rs`, `SurFx::Multi`): formati dei plug-in (Mono, Stereo, Mono→Stereo, Mono/Stereo→Surround, Surround nativo, Dual/Multi Mono, Opzione-clic = tutti) con down/upmix automatico; Multi Mono (preconfigurazione a coppie, gruppi A–E, etichette L-R|Ls-Rs|C / Surround, Couple, Effect On/Off, rilevamento collegato); Surround Compressor (6 circuiti, gruppi A–C, Max/Sum, bypass, sezioni Principale e LFE con limitatore, soglia/uscita per canale, Ctrl+Alt sgancia); Level Meter (true peak) e Loudness Meter (BS.1770, M/S/I/LRA); monitoraggio binaurale del mix surround (Musica/Film); finestre di tutti gli effetti del master surround
- ⏳ (C) Filtro EQ e Compressore come uniche istanze multi-mono interne (gli altri effetti arrivano con le fasi 22–24); Remix FX, Space Designer, Delay Designer, Quantec, MultiMeter surround (fasi 22–24)
- ⏳ Riproduzione di file audio multicanale (oggi max 2 canali: il letto importato da ADM diventa una traccia mono per canale); MP4 Dolby Digital Plus/AC-4 (codificatori proprietari); renderer per altoparlanti integrati e head tracking (hardware Apple); file QTA

**Fase 18 — Video e sincronizzazione** (User Guide 1016–1032): traccia video, sincronizzazione ai punti del video, MTC, MIDI clock

Filmato (`engine/src/movie.rs`, `app/src/movie.rs`, `app/src/moviedec.rs`):
- ✅ Decodifica con Media Foundation (IMFSourceReader → RGB32, ricerca per tempo, lettura in avanti), due thread (fotogramma corrente / miniature), cache LRU di texture; stub non Windows (filmato sintetico con `SONORA_FAKE_MOVIE=1`)
- ✅ File ▸ Filmato ▸ Apri filmato… (un solo filmato; riapre la finestra; a finestra aperta sceglie un altro file) / Rimuovi filmato; matita sulla traccia Filmato; comandi da tastiera (Mostra/Nascondi traccia filmato Maiusc+Ctrl+O)
- ✅ Finestra Filmato mobile e ridimensionabile con cursore (il cursore di riproduzione insegue); menu contestuale: 0,25/0,5/originale/2x/3x, schermo intero, Mantieni proporzioni, Centra
- ✅ Area Filmato in cima all'inspector (chiusa all'inizio); traccia globale Filmato con miniature (allineate a sinistra, ultima a destra), menu Filmato dell'intestazione, altezza regolabile, voce nella configurazione delle tracce globali
- ✅ Impostazioni ▸ Filmato (Da filmato a progetto, Risoluzione cache, Dimensione massima cache, Usa l'uscita audio, Blocca la finestra al cambio di screenset); Impostazioni progetto ▸ Filmato (Posizione filmato, Posizione regione, Bordi regione Inizio/Fine/Lunghezza in SMPTE, Volume filmato, Mute); Risorse ▸ Copia il file del filmato nel progetto (copiato al salvataggio)
- ✅ Sincronizzazione posizione → tempo SMPTE (modulo timecode/sync) → fotogramma, con posizione, regione e regolazione fine (test)
- ⏳ Verifica a runtime su Windows (solo controllo di compilazione del codice Media Foundation da Linux)

Timecode e sincronizzazione (`engine/src/timecode.rs`, `engine/src/sync.rs`, `app/src/syncio.rs`, `app/src/syncui.rs`):
- ✅ Timecode SMPTE: 12 frequenze (23,976…60, drop frame 29,97d/30d/59,94d/60d con «;»), 80 sottofotogrammi, conversioni fotogrammi↔secondi↔tick, lettura/scrittura del testo (test)
- ✅ Scarto SMPTE del progetto («Posizione misura … suona a SMPTE», predefinito 1 1 1 1 = 01:00:00:00) e scarto di vista separato; LCD, righello secondario, editor dei campioni in SMPTE; LCD ▸ Usa scarto vista SMPTE; la Lista dei ritmi mostra il tempo reale
- ✅ Lista dei ritmi: posizione SMPTE modificabile (il ritmo precedente si adatta: misura a un tempo preciso); Opzioni ▸ Scarto vista SMPTE…
- ✅ Comandi Indietro/Avanti di un fotogramma, Pickup Clock e Pickup Clock+ (test)
- ✅ Invio MTC (quarter frame al campione nel motore; Full Frame alla localizzazione da fermo) e MIDI Clock + SPP/Start/Continue/Stop con modi clock Pattern/Song (3), avvio a posizione, lunghezza pattern, ritardo per riga, PDC, «Tutte»; fino a 10 destinazioni (test)
- ✅ MMC in uscita (Play/Record/Stop/Locate, ID uscita, Locate al doppio Stop) e in ingresso (Play, Deferred Play, Stop, Locate, Full Frame; ignorati con MTC attivo; ID ingresso) (test)
- ✅ Ricezione MTC (Sonora ricevitore): aggancio, ritardo di aggancio, rilevamento/interpretazione del formato, convalida, deriva (rilocalizzazione oltre 2 fotogrammi), modi audio MTC continuo / Trigger + velocità automatica / Trigger / Esterno (velocità del motore come un varispeed) (test)
- ✅ Modo Manuale: segue il MIDI Clock in ingresso (SPP, Start/Continue/Stop, tempo misurato, correzione di fase); «Abilita automaticamente la sincronizzazione esterna» aggancia la prima sorgente (test)
- ✅ Pulsante Sync della barra di controllo (acceso anche in aggancio automatico) con menu (Interna, Ableton Link, SMPTE/MTC, Manuale, Automatica in ingresso, MMC, Impostazioni, editor del ritmo); Impostazioni progetto ▸ Sincronizzazione (Generali, Audio con indicatori MTC/frequenza/deviazione, MIDI); Impostazioni MIDI ▸ Sincronizzazione (ritardo uscite, ritardo aggancio MTC, ritardo trasmissione MTC, ID MMC, Locate con doppio Stop); LCD: clic sul MIDI In mostra la frequenza MTC in ingresso
- ⏳ Ableton Link (protocollo di rete: voce visibile ma disattivata); scheda Unitor (solo con l'hardware Unitor8); MMC:
  Locate trascinando regioni e tracce nastro (icona MMC) da fare, mentre le preferenze hanno già il formato Fostex e la
  registrazione audio ma il motore non le applica; verifica a runtime con dispositivi MIDI reali

Audio del filmato e marcatori di scena (`engine/src/moviecut.rs`, `engine/src/movmux.rs`, `app/src/movieaudio.rs`):
- ✅ File ▸ Filmato ▸ Importa audio dal filmato (anche dal menu della traccia Filmato e da comando da tastiera): dialogo con le tracce audio del filmato e «Su tracce separate» (altrimenti sulle tracce audio selezionate); file WAV con il nome del filmato nella cartella audio del progetto, regioni all'inizio del filmato, audio incorporato silenziato; Media Foundation su Windows, symphonia (MP4/MOV) ovunque (test)
- ✅ File ▸ Filmato ▸ Esporta audio nel filmato…: bounce del progetto tra i localizzatori (ciclo attivo, filmato accorciato) o sull'intero filmato; Salva come, formato (PCM lineare in .mov / AAC), frequenza, risoluzione; colonna Abilita per le tracce audio originali. MP4/MOV riscritti senza ricodifica (remux ISO BMFF proprio, taglio esatto con edit list; verificato con ffprobe su H.264 con B-frame); altri formati su Windows: ricodifica H.264/AAC con il Sink Writer (test)
- ✅ Rilevamento dei tagli di scena con soglia fissa (istogramma cumulativo + griglia ridotta, scarta movimento, dissolvenze e lampi; test su fotogrammi sintetici e reali); Vai ▸ Altro ▸ Crea / Rimuovi marcatori scena filmato con intervalli Automatico/Intero filmato/Ciclo/Cornice/Regioni (+ «Tutti i marcatori di scena»), comandi Crea/Rimuovi marcatori di scena (intervallo automatico); ricerca in sottofondo con avanzamento e Annulla
- ✅ Marcatori di scena bloccati SMPTE (restano al tempo assoluto ai cambi di ritmo), icona dell'orologio nella traccia e nella lista; Lista marcatori ▸ Opzioni ▸ Converti in marcatore standard/di scena, Modifica ▸ Taglia/Incolla; Rimuovi filmato chiede se togliere i marcatori di scena (test)
- ✅ Set di marcatori (Nuovo, Duplica, Rinomina, Elimina, scelta del set) nella lista dei marcatori e nell'intestazione della traccia Marcatori; menu Filmato ▸ Crea set di marcatori dai tagli di scena (test)
- ✅ Colori dei marcatori: campo `Marker.color: Option<[u8; 3]>` (progetti vecchi senza il campo restano validi),
  riempimento colorato nella traccia Marcatori e sottomenu **Colore** nel menu contestuale del marker (8 colori +
  Nessun colore). Test `colore_dei_marker_roundtrip`
- ⏳ Verifica a runtime su Windows del codice Media Foundation (solo `cargo check --target x86_64-pc-windows-gnu` con `-Zbuild-std`: il target precompilato non si scarica dal proxy)

**Fase 19 — Impostazioni e comandi da tastiera completi** (User Guide 1033–1171): tutte le schede delle impostazioni e delle
impostazioni del progetto, l'elenco completo dei comandi da tastiera e delle scorciatoie del puntatore

- ✅ Finestra unica Impostazioni (`app/src/prefswin.rs`, dati in `app/src/prefs.rs`, settings.json campo `prefs`): Generali (Gestione progetti con Azione all'avvio a 7 voci + dialogo Chiedi, Modello predefinito, All'apertura di un progetto chiudi/mantieni in nuova finestra/chiedi, Backup automatico, Elementi recenti, cronologia annullamenti salvata col progetto; Modifica; Ciclo; Catch; Notifiche con ripristino avvisi; Accessibilità con annunci della posizione; Libreria suoni Posizione/Individua/Mostra), Audio (Dispositivi con «Audio attivo», latenza risultante, thread, buffer, somma; Generali con Dim regolabile, compensazione latenza Off/Audio+strumenti/Tutte, pre-roll, limite bassa latenza, monitoraggio solo traccia in evidenza; Campionatore; Modifica con tempo/curva della dissolvenza incrociata; Assegnazioni I/O con Mirroring e estensioni bounce stereo; Editor file audio con editor esterno), Registrazione, MIDI (Generali, Messaggi di reset, Sincronizzazione, Ingressi con porte spente, Uscite), Partitura, Filmato, Automazione (Scrivi per, modo dopo Write, Sposta automazione Mai/Sempre/Chiedi), Superfici di controllo (solo opzioni, `app/src/csprefs.rs` → cs.json), Vista (Aspetto, menu/inspector grandi, cursore largo, etichette di aiuto, animazioni, Do centrale C3/C4, formati tempo/ritmo/orologio/dati MIDI, colori tracce statico/24/96, colore regioni come traccia, sfondo, linee griglia, loop ombreggiati, plug-in recenti e apertura all'inserimento, tenuta del picco e tempo di ritorno dei misuratori), Informazioni personali (tag ID3); vecchie finestre e voci di menu collegate, Ripristina tutte le impostazioni esteso
- ✅ Impostazioni progetto (`engine/src/psettings.rs`, `app/src/projprefs.rs`): Generali (azzera abilitazione registrazione, priorità automazione regione), Audio (7 leggi pan nel motore + bilanciamenti, loop HQ, channel strip), Ritmo smart completo, MIDI (Generali, MIDI Thru, Filtro ingresso nel motore, Chase di controller/pitch bend/aftertouch/program/sostenute/al salto del ciclo/reset completo, Lunghezza clip), Partitura (apre la sua finestra), Accordatura (intonazione, temperamento equabile, 10 scale fisse con nota base, Utente con stretch, Hermode semplificato) sugli strumenti inclusi, Risorse
- ✅ Comandi da tastiera (`app/src/kcatalog.rs` + `kc_catalog.tsv`, `app/src/keywin.rs`): 839 comandi delle tabelle del manuale in 27 gruppi con nomi italiani, ~300 collegati alle azioni di Sonora; conversione Mac→Windows (⌘→Ctrl, ⌥→Alt, ⌃→Ctrl+Alt, tastierino = tasti normali, doppioni al primo comando); filtri Tutti/Usati/Tasto/Non usati/Personalizzati/Multi-uso/Conflitti/Premuti, ricerca con ricerche recenti, Impara per etichetta/posizione con Annulla/Sostituisci/OK, menu Azione (Inizializza tutti/selezione/non usati, Espandi/Comprimi, Scorri alla selezione, Preset Sonora/Logic convertito/set utente, Importa/Importa nella selezione/Unisci, Salva/Salva come/Salva personalizzati, Copia negli appunti); Ctrl+Alt+clic su una voce di menu apre la finestra sul comando; scheda Scorciatoie del puntatore (`kc_pointer.tsv`, ~200 voci)
- ✅ Test: leggi pan, accordatura/Hermode, filtri/reset, chase, lunghezza clip, reset controller, accordatura del synth (engine); formati di vista, balistica misuratori, avvisi, cs.json, catalogo e conversione tasti, assenza di conflitti dei tasti predefiniti e del preset Logic, inizializza/importa/unisci/filtri, set su file (app)
- ⏳ Solo salvate (funzione assente o di altre fasi): opzioni Campionatore (Extra 1), superfici di controllo e assegnazioni controller (Fase 20), MIDI 2.0, thread/somma/automazione al campione, pre-elaborazione ciclo, limita trascinamento, zone Quick Swipe, CC7/10 su volume/pan, divisione automatica della partitura, colore selezione della partitura, opzioni dell'Editor file audio salvo l'editor esterno; Force Touch, Touch Bar e Privacy (Apple) non previsti; comandi di Logic non ancora implementati elencati in grigio con il tasto convertito

**Fase 20 — Superfici di controllo** (User Guide 1182–1223)
- ✅ Protocolli puri e testati (`engine/src/ctlsurf.rs`): Mackie Control / XT / LC (fader 14 bit, V-Pot, pulsanti, LED, anelli, LCD SysEx 2×56, display tempo a 7 segmenti e assegnazione, misuratori, interrogazione e risposta alla sfida, versione, clic trasporto, fader senza tocco, sensibilità, salvaschermo), HUI (ping, zone/porte, fader, V-Pot, LED, strisce, display, timecode), OSC UDP (codifica/decodifica), spia di registrazione, pulsanti game controller
- ✅ Configurazione (Sonora ▸ Superfici di controllo ▸ Configurazione…): Nuovo ▸ Installa (elenco modelli, Ctrl+clic, Cerca / Aggiungi, avviso se il tipo esiste già) e Cerca tutto (scansione porta per porta), area Dispositivo con icone trascinabili (stessa riga = gruppo, righe diverse = superfici indipendenti, max 20 gruppi, offset banco fader e scene automatici), Modifica ▸ Elimina; inspector con parametri del dispositivo, speciali (Mackie, OSC, spia di registrazione, orientamento) e tutti i parametri del gruppo (display, mandate e plug-in, altri)
- ✅ Funzionamento: strisce per vista (Arrangiamento/Tutti con filtro/Tracce/Singolo), banchi, Flip (Duplica/Scambia/Mute), modi V-Pot (Traccia, Mandata, Pan, Plug-in, EQ, Strumento) con pagine, modo modifica relativa (Grossolano/Completo/Fine), Nome/Valore, Battute/SMPTE, Blocco traccia, trasporto, automazione, F1–F7 = screenset, zoom/scrub/jog, tocco dei fader (seleziona traccia), feedback solo delle modifiche; Ignora tutte (anche in background); Ricostruisci predefiniti; Vista mixer ▸ Collega superfici di controllo
- ✅ Controller USB MIDI: richiesta «Assegna automaticamente / No» al primo collegamento, script generico in una zona senza modalità con il nome del dispositivo, casella Auto delle Impostazioni attiva
- ✅ Assegnazioni controller (Ctrl+L Apprendi, Alt+Maiusc+K): vista semplice (Apprendi, modificatore tenuto, serie «Vuoi riempire gli intermedi?», Elimina, note MIDI con Azioni ▸ Ignora le note…, Indietro/Avanti, Collega) e vista esperto (zone e modalità con rinomina, Nome controllo, Etichetta con segnaposto @, Gruppo Flip, Esclusivo, classi Cambio modalità/Globale/Striscia di canale/Tasto/Comando da tastiera/Gruppo superfici/Gruppo automazione, Tipo di banco, schede MIDI/OSC/Game controller, Valori, Feedback, Ripetizione tasto, Riassegna/Mantieni entrambi/Annulla, Fissa alla traccia salvata nel progetto); messaggi assegnati e porte delle superfici non arrivano alle tracce
- ✅ Comandi da tastiera ▸ Superficie di controllo: Impara nuova assegnazione (pressione o rilascio) ed Elimina assegnazione
- ✅ Controller a griglia per Live Loops (Novation Launchpad, modo programmer): pad = avvio/arresto (in coda secondo la quantizzazione) delle celle, pulsanti laterali = scene, inferiori = arresto traccia, frecce = banchi di tracce/scene, ultimo pulsante = ferma tutto; LED per cella vuota/ferma/in riproduzione/in coda (lampeggio)/in registrazione e scene; orientamento 90° sinistra/destra, Offset scene Live Loops e Banco colonne Live Loops
- ✅ Automazione dalla superficie: fader e V-Pot scrivono in Touch/Latch/Write con il meccanismo di `automation::record` (tocco dei fader Mackie/HUI = tocco fino al rilascio; encoder e fader senza tocco = tocco per 0,5 s dall'ultimo movimento)
- ✅ Split superiore/inferiore (n. parametri superiori, pagine, slot e tipo di insert, traccia della striscia per ciascuna parte), vista Tutti per tipo (MIDI, Audio, Strumento, Aux, Bus = aux che ricevono un bus, Uscite/Master = Stereo Out) con banco separato per tipo; V-Pot Mandata con Destinazione/Livello/Posizione/Mute
- ✅ Mappa OSC predefinita (trasporto, banchi, volume master, volume/pan/mute/solo/rec/select/mandate per striscia; feedback di nomi, valori, trasporto e posizione), documentata nell'inspector del dispositivo OSC
- ✅ Strisce d'ingresso (`engine/src/inputs.rs`, `app/src/inputstrip.rs`): una per coppia di ingressi dell'interfaccia, con misuratori, fader, pan, mute, formato mono/stereo e monitoraggio verso lo Stereo Out (motore); nel mixer vista Tutto con il filtro Ingresso e sulla superficie nella vista Tutti (Rec = monitoraggio), salvate nel progetto
- ✅ Channel EQ a 8 bande (`engine/src/chaneq.rs`, testato): taglio basso/alto (6/12/24/48 dB/ott), shelf, campane, con attivazione, frequenza, guadagno, Q; retrocompatibile con l'EQ a 3 bande (bande 2/4/7 = bassi/medi/alti, `#[serde(default)]`); nel motore per tracce e Stereo Out; miniatura EQ del mixer con la curva reale e finestra Channel EQ (`app/src/chaneqwin.rs`: grafico con punti trascinabili, tabella delle bande); superficie: vista EQ multicanale (Banda EQ + Parametro EQ su tutte le strisce) e vista EQ della striscia (8×4 parametri a pagine, EQ premuto di nuovo per passare dall'una all'altra)
- ✅ Vista ▸ Barre superfici di controllo (area tracce e mixer): barre del colore di ogni dispositivo sulle tracce controllate
- ✅ Dialoghi modali sull'LCD: testo nella riga superiore (scorre dopo 3 s, scorrimento manuale con canale ←/→), pulsanti e radio nella riga inferiore scelti con i pulsanti sotto il display, Invio = predefinito, Annulla = Annulla (dialoghi della Fase 20 e Crea pila di tracce, con l'API `ctlsurf::modal`); per le finestre native di file l'LCD mostra «There is a file select dialog on the screen», come nel manuale
- ✅ Finestre di messaggio interne (`app/src/msgbox.rs`): tutte le richieste di conferma (salvare prima di chiudere/aprire/nuovo, alternative, recupero, backup, ritmo della regione, elimina automazioni, ripristina impostazioni, bounce e sostituisci, apertura con progetto aperto) sono finestre modali egui non bloccanti con callback; si confermano con mouse, Invio/Esc e dalla superficie (LCD + pulsanti, `ctlsurf::modal`). Native restano solo le finestre di scelta file, come in Logic
- ✅ Controller con integrazione DAW (`engine/src/dawctl.rs`, testato), in Installa e riconosciuti per nome della porta (Cerca / Cerca tutto e al collegamento, senza la richiesta del controller generico): Native Instruments Komplete Kontrol S MK2/MK3, A, M sulla porta «Komplete Kontrol DAW» (protocollo NI come documentato da ReaKontrol: handshake Hello/Goodbye, trasporto con spie, ciclo, metronomo, count-in, tap/imposta tempo, undo/redo, quantizza, 4D encoder = tracce/banchi/marcatori/griglia, 8 tracce con disponibilità, nome, selezione, mute, solo, rec, volume e pan con testo; manopole relative); Novation Launchkey MK3/MK4 in modo DAW (pot = pan, fader = volume, master, pulsanti dei fader = selezione, trasporto, Capture, Quantise, Click, Undo, tracce, scene, pad di sessione = celle Live Loops con LED, display a 2 righe); Akai APC40 MKII (modo Ableton Live: griglia 8×5, scene, arresto clip, stop all, fader, manopole pan, arm/solo/attivatore/selezione con LED, trasporto, metronomo, tap, frecce), APC mini e APC mini MK2 (griglia 8×8, scene, arresto tracce, fader); Arturia KeyLab/MiniLab e Akai MPK in modo DAW come Mackie Control sulla porta DAW
- ⏳ Il game controller funziona solo su Windows (XInput). Script e profili proprietari dei produttori non si usano: i protocolli sono ricostruiti dalla documentazione pubblica (le tabelle di Launchkey MK4 e APC sono meno dettagliate: display MK4 e colori RGB da verificare con l'hardware); la modalità plug-in/parametri del Komplete Kontrol resta al plug-in VST3 di NI

**Fase 21 — Environment** (User Guide 1224–1295)
- ✅ Modello e grafo MIDI in codice puro (`engine/src/environment.rs`, 23 test): livelli (Tutti/Globali protetti), oggetti, cavi con uscite multiple e speciali, assegnazioni delle tracce; salvato nel progetto con `#[serde(default)]` (Environment predefinito Physical Input → Monitor → Sequencer Input + Clic MIDI = comportamento di prima)
- ✅ Oggetti con elaborazione reale: Strumento (porta diretta/Off/Tutte, canale, programma/banco/volume/pan con invio immediato, trasposizione, velocity, limiti, ritardo, No Transpose/No Reset, stile rigo, Articulation Set), Multi-strumento (16 sottocanali, finestra con nomi dei programmi in 15 banchi, GM, Opzioni copia/incolla, messaggio banco), Strumento mappato (finestra per nota: nome, uscita, velocity, canale, 16 cavi, testa/posizione/gruppo, menu Inizializza; nomi sulla tastiera del Piano Roll), banchi personalizzati, Touch Tracks (regione/cartella, gruppo, trasposizione, velocity, 6 modi di trigger, Start quantizzato, Delay; trascinando una regione nell'Environment), Fader (20 stili, Ingresso/Uscita, intervallo, Valore come, filtri Off/Other/Match/All/Thru/Shot/14 Bit, Feedback, Vertical/Mute, pulsanti, testo con menu, vettoriale anche a 4 canali, SysEx Fader con checksum/posizione/formati e MIDI In), speciali (Cable Switcher, Alias Assigner, meta 49–52, 96–100, 122–127), Alias, Ornamento, Mixer GM (GS/XG, reset), Pulsanti MMC, Tastiera, Monitor, Macro (Macro-In/Out, Auto Fader, Mostra tutto, protetta, scomponi), Arpeggiatore (7 direzioni, Snap, Repeat, ottave, crescendo, Controller Base), Transformer (9 modalità, condizioni/operazioni, mappa, SysEx mapper, pitch bend 14 bit, meta), Linea di ritardo, Limitatore di voci, Divisore di canali, Chord Memorizer (finestra a due tastiere, Ascolta), Physical Input (SUM + porte), Sequencer Input (Channelize), Clic MIDI (cablabile), Channel strip (gestione automatica, CC7/10 e Fader verso il channel strip)
- ✅ Flusso reale nel motore: ingresso MIDI → Physical Input → … → Sequencer Input → tracce; tracce assegnate (menu Riassegna traccia ▸ Environment, strumento MIDI Thru) → oggetti → porte MIDI esterne (SysEx compresi) o channel strip degli strumenti di Sonora; eventi programmati a tempo (arpeggi, ritardi, Touch Tracks)
- ✅ Finestra Environment (`app/src/envui.rs`): Finestra ▸ Apri Environment MIDI (Ctrl+0, con Alt un'altra finestra), Mostra/nascondi; inspector, menu Livello (crea, rinomina, elimina, Alt = sposta), strumenti Puntatore/Matita/Gomma/Testo/MIDI Thru, vista grafica e per testo, cavi visibili/colorati, protezione, griglia, finestra senza bordi; menu Modifica/Nuovo/Opzioni/Vista/Funzioni; sposta/copia trascinando (anche tra finestre), appunti con sostituzione, allineamento, dimensioni, comandi da tastiera del gruppo MIDI Environment, modelli buffer (dimensioni, posizione, definizione con incrementi, cavi), nomi con numeri, collega in serie, invio/reimpostazione dei fader, gruppi di fader
- ✅ Scambio di Environment da un altro progetto .sonora: Livello, Unisci, Aggiorna, Sostituisci per porta/canale e per nome, Sostituzione totale, Personalizzato (Mantieni/Elimina/Identici/ID univoco/Porta-canale/Nome ≥ 80 %/Icona-nome)
- ✅ Ritardo negativo degli oggetti strumento (Strumento, Multi-strumento con sottocanale, Strumento mappato): il motore legge in anticipo le note delle tracce assegnate (`Environment::advance_ms`, `collect_advanced`), con i salti di avvio e ciclo gestiti (test end-to-end: −100 ms = 4800 campioni prima)
- ✅ Channel strip Input/Bus/Preview/Output/Master senza traccia collegati ai canali reali (`environment::strip_ref`): strisce d'ingresso (volume, pan, mute), canale aux che riceve il bus n, volume Preview, Stereo Out (volume, mute)
- ✅ Comandi dalla finestra Environment: il progetto modificato nello stesso fotogramma si invia prima del comando (niente blocco audio di ritardo con l'Environment vecchio)
- ⏳ Limiti: un solo progetto in memoria (il sorgente si sceglie con Apri; «Vai a progetto» apre i progetti recenti); l'anticipo vale per le note (gli eventi controller delle regioni restano in tempo); i Channel strip senza traccia ricevono solo il controllo (CC7/10/mute), non note

### Parte B — Effetti (manuale Effects)

**Fase 22 — EQ, dinamica, misura e utility** (Effects 87–138, 178–196, 359–364) — ✅ completata (versione 0.22.0)
- ✅ (A) Motore: 21 effetti/utility built-in in `engine/src/audiofx.rs`, per tracce e Stereo Out, stato DSP per slot, parametri salvati nei `.sonora` (campi nuovi con `#[serde(default)]`) e letture live su atomics
- ✅ (A) EQ: Channel EQ (8 bande + master gain) e Linear Phase EQ; Single Band EQ; **Match EQ** (29 parametri: 8 bande, Match, Apply ±, fase lineare via FIR, Ease-In/Out, Limit Boost/Cut, Learn con Clear/Copy/Paste); **Vintage EQ** (3 modelli: console 3 bande + low cut, graphic 10 bande con Tune, tube upper/lower; 44 parametri, Drive, Output Model, fase naturale/lineare)
- ✅ (A) Dinamica: **Compressor** (4 circuiti con rilevatori diversi, Auto Gain a 3 stati, Auto Release, filtro sidechain LP/BP/HP/ParEQ/HS con Q, gain e Listen, limiter e distorsione in uscita), Limiter (Legacy/Precision), Adaptive Limiter, Multipressor (4 bande con attacco, rilascio, Peak/RMS, soglia, rapporto, solo/bypass/on per banda), **Noise Gate** (13 parametri: Gate e Ducker, isteresi, hold, lookahead, Monitor, High/Low Cutoff, Bandpass/Band Reject), **Expander verso l'alto** (ratio 1:1…0.5:1, gain, auto gain, knee, clip, Peak/RMS), Enveloper, DeEsser 2 (Max Reduction, Relative/Absolute, Split/Wide, Lowpass/Peak)
- ✅ (A) Utility: Gain (fase L/R, bilanciamento, scambio, mono), I/O (formato, trim, mute), Test Oscillator (tono e spazzata, 5 forme, durata, scala lineare/log, trigger), Down Mixer (Stereo/Mono con livelli per canale), Tuner (riferimento 410–470 Hz, keynote, mute)
- ✅ (A) Misuratori: Level Meter (Peak, RMS, Peak&RMS, True Peak, True Peak&RMS; true peak 4×; peak hold azzerabile; target), Loudness Meter (M/S/I, LU Range con gating −20 LU, target, Start/Pausa, Reset, vista H/V), MultiMeter (analizzatore con Top/Range, goniometro, vista completa, Detection L/R/LR max/Mono, Mode Peak/Slow RMS/Fast RMS), Correlation Meter (Reaction, vista H/V, storia, picco negativo, click-reset), BPM Counter (LED di misura, 80–160 BPM, ÷2/×2, click-reset)
- ✅ (B) Interfaccia: finestre per tipo in `app/src/sfxwin.rs` (corpi dedicati per Vintage EQ, Match EQ, Down Mixer, Tuner e i cinque misuratori; griglia generica con menu a tendina e caselle per gli altri), barre e readout numerici disegnati
- ✅ (C) Verifica: `sonora/GAP-FASE22.md` copre i 21 capitoli del manuale, tutti chiusi; 306 test del motore (`cargo test -p engine --lib`)
- ✅ (D) Build release 0.22.0 ricostruita **dopo** la correzione dei tempi di dinamica: `target/release/sonora.exe` (54,5 MB, profilo `release` con `lto = "thin"`), `cargo check -p engine` e `-p sonora` a exit 0
- ✅ Sidechain esterno: `Track::sidechain_key` (id di un'altra traccia) pilota compressore, gate ed expander con il segnale della chiave (post insert, pre fader, un blocco di ritardo); scelta nel channel strip del mixer; `FxEffState::process_key` + test `sidechain_esterno_abbassa_la_traccia` e `sidechain_key_roundtrip`

**Verifica 1:1 della Fase 22** (fonti: *Logic Pro Effects* 12.3, capitoli citati in `GAP-FASE22.md`)
| Voce | Esito |
|---|---|
| Expander | ✅ riscritto come upward (prima era un downward: comportamento opposto) |
| Compressor | ✅ Auto Gain a 3 stati, Input Gain, Auto Release, sidechain completo, sezione Output |
| DeEsser 2 | ✅ Max Reduction separato dalla soglia, Relative/Absolute, Split/Wide, Lowpass/Peak |
| Enveloper | ✅ soglia, Attack Gain %, Attack/Release Time, curva di rilascio |
| Multipressor | ✅ 4 bande con parametri indipendenti, solo/bypass, espansione per banda |
| Noise Gate | ✅ 13/13 parametri, comprese modalità Ducker e filtri del sidechain |
| Match EQ | ✅ 29 parametri; Learn pre-EQ, azioni Clear/Copy/Paste, fase lineare |
| Vintage EQ | ✅ 3 modelli con parametri dedicati, Drive e saturazione, fase lineare |
| Tuner / Down Mixer | ✅ riferimento e keynote; Stereo/Mono con livelli e trim |
| Misuratori | ✅ 5 tipi con modalità, target, hold, LU Range, goniometro, storia |
| Tempi di dinamica | ✅ corretto `exp(-1/(τ·sr))` usato come fattore di aggiornamento: attacco e rilascio erano istantanei in tutti i DSP |

**Limiti onesti della Fase 22** (cosa non è identico al plug-in di riferimento)
- **Modellazione non circuito per circuito**: compressori, EQ vintage e saturazioni usano formule DSP equivalenti (rilevatori, curve, saturazione morbida), non la ricostruzione dei componenti analogici. Il comportamento dinamico è quello giusto, ma il «carattere» del modello non è misurato sull'originale.
- **Fase lineare approssimata**: Linear Phase EQ e Match EQ in fase lineare usano una FIR a lunghezza finita (`LP_LATENCY`), quindi risposta in ampiezza approssimata e una latenza dichiarata; non è la stessa FIR né lo stesso pre-ringing del plug-in originale.
- **Match EQ**: il profilo appreso (Learn) viene ora **salvato nel progetto** (`learn_src`/`learn_ref` nelle 8 bande) e ripristinato alla riapertura; Copy/Paste resta un appunto della sessione.
- **Misure standard, non calibrate sull'originale**: LUFS secondo BS.1770 (K-weighting, gating −20 LU), True Peak a 4× con interpolazione Catmull-Rom, analizzatore a risoluzione fissa. Su materiale non stazionario sono possibili frazioni di LU/dB di scarto.
- **Tuner monofonico**: rileva una sola altezza; su accordi o suoni complessi non è affidabile.
- **Sidechain = traccia chiave**, non un bus arbitrario: il segnale di key è un'altra traccia con regole fisse, non un instradamento libero a più ingressi.
- **I/O utility e Down Mixer**: lavorano formato e livelli interni; non instradano verso uscite hardware reali né compensano latenze di sistema (l'«Offset latenza» è solo un ritardo applicato all'effetto).
- **Solo stereo**: gli effetti della fase sono stereo; il multicanale esiste solo negli strumenti surround della Fase 17 (`surfx.rs`), non come variante surround di questi effetti.
- **Automazione parziale**: i parametri marcati come non automatizzabili restano fissi.

**Fase 23 — Delay, riverberi, modulazione e pitch**: Delay Designer, Echo, Sample/Stereo/Tape Delay; ChromaVerb, EnVerb,
Quantec, SilverVerb, Space Designer (con risposte all'impulso dell'utente); Chorus … Tremolo, Ringshifter, Rotor Cabinet;
Pitch Correction, Pitch Shifter, Vocal Transformer (57–77, 243–261, 300–350) — ✅ completata
- ✅ (A) **Tape Delay** (Effects 76–77, 1:1): 18 parametri — Tempo Sync con BPM del progetto, menu Note (7 valori ×
  diritta/puntata/terzina), Delay Time 1–2000 ms, ÷2/×2, Deviation ±50 %, Smoothing, Clip Threshold −24…0 dB, Spread,
  Tape Head Clean/Diffuse, Low Cut/High Cut nel loop di feedback, LFO Rate/Intensity, Flutter Rate/Intensity, Feedback,
  Freeze, Dry e Wet indipendenti. Nuovo modulo `engine/src/effects/tape.rs`, variante `AudioFx::TapeDelay` (categoria
  «Delay»), finestra dedicata in `app/src/sfxwin.rs`, BPM globale in `audiofx::set_bpm`/`bpm`. 14 test DSP e 2 di
  integrazione.
- ✅ (B) **Echo** (Effects 72–73, 1:1): delay sempre sincronizzato al tempo del progetto, menu Note (21 valori) con
  ÷2/×2, Feedback, Color (filtro armonico nel loop), Dry e Wet. Modulo `engine/src/effects/delays.rs`.
- ✅ (C) **Sample Delay** (Effects 73–74, 1:1): ritardo per canale in campioni o millisecondi, Link L & R; uscita solo
  ritardata (utilità di allineamento). Stesso modulo.
- ✅ (D) **Stereo Delay** (Effects 74–75, 1:1): 23 parametri — Input (Off/Left/Right/L+R/L−R), Tempo Sync con Note e
  Deviation per lato, Delay L/R in ms, Low/High Cut, Feedback e fase, Crossfeed L→R/R→L con fase, Routing
  (Customized, Straight, Crossfeed, 90/10, 10/90, Ping Pong, Pan, Rotate), Stereo Link, Output Mix L/R. 15 test DSP e
  3 di integrazione; etichette e caselle nella griglia generica di `app/src/sfxwin.rs`.
- ✅ (E) **Delay Designer** (Effects 57–72, 1:1): delay multitap con 26 tap (A–Z), per tap tempo 0–10 s, livello
  −60…+6 dB, pan, spread, pitch (semitoni + cent con shifter granulare), filtro passa-alto/passa-basso 6/12 dB con
  risonanza, mute; Sync con griglia musicale (21 valori) e Swing, Feedback con tap dedicato e livello, Dry/Wet. Editor
  grafico dedicato in `app/src/sfxwin.rs` (`dd_body`: tap display, Start/+Tap, editor del tap, feedback). Modulo
  `engine/src/effects/delay_designer.rs`, variante `AudioFx::DelayDesigner`; automazione dei soli 8 parametri globali
  (`DD_PARAMS`), i tap si salvano nel progetto via serde. 13 test DSP e 1 di integrazione.
- ✅ (F) **ChromaVerb** (Effects 310–317, 1:1): 14 tipi di stanza, Attack, Size, Density, Predelay (con Sync), Decay
  (con Sync), Freeze, Distance, Dry/Wet, Width, Quality (Low/High/Ultra), Mod Speed/Depth/Source (seno, casuale,
  rumore) con Smoothing, Early/Late Mix, Mono Maker con frequenza, Damping EQ a due bande (frequenza, rapporto, Q) e
  Output EQ a 6 bande (highpass, shelf bassi, due campane, shelf alti, lowpass). Motore FDN a 8 linee condiviso in
  `engine/src/effects/reverb.rs`.
- ✅ (G) **EnVerb** (Effects 317–318, 1:1): inviluppo della coda con Attack, Decay, Sustain, Hold, Release, Dry Signal
  Delay, Predelay, Density, Spread, High Cut, Crossover a due bande con livello dei bassi, Dry/Wet.
- ✅ (H) **Quantec Room Simulator** (Effects 318–329, 1:1): modelli QRS e YardStick, Room Size (m³), Reverb Time con
  moltiplicatori Low/High, Freeze con Add/Clear, Enhance, 1st Reflection Delay/Level/Spread, Reverb Delay e Level, Dry
  Level, Reverb High Cut, Bass Gain e Crossover, emulazione convertitori AD/DA con Drive, Correlation e Reverb
  Correlation.
- ✅ (I) **SilverVerb** (Effects 329–331, 1:1): Predelay, Reflectivity, Size, Density/Time, Low/High Cut, LFO di
  modulazione con Rate, Phase e Intensity, Dry/Wet.
- ✅ (J) **Space Designer** (Effects 331–350, 1:1): convoluzione FFT a partizioni con IR sintetizzata o caricata da file
  (`ir_path`, pulsante «Carica IR…» in `space_body`), modalità Sampled/Synthesized IR, Quality (Lo-Fi/Low/Medium/High),
  IR Offset, Reverse, Input, Predelay con Sync, Length, Size, Refl Shape, X-Over, Low/High Spread, Volume Compensation,
  Latency Compensation, Dry/Wet. La IR caricata viene **salvata nel progetto** (`ir_l`/`ir_r`) e ripristinata senza il
  file originale. Categoria «Riverberi» aggiunta ai menu di `inspector.rs` e `mixer.rs`. 23 test DSP, 5 di
  integrazione e 2 di persistenza.
- ✅ (K) **Modulazione** (Effects 243–261, 1:1): Chorus (Rate, Intensity, D-Mode, Mix), Ensemble (due LFO più LFO
  casuale, fino a 8 voci, Spread, Phase ±180°, Volume Compensation, Mix), Flanger (Sync, Rate, Intensity, Feedback,
  Mix), Microphaser (Sync, Rate, Intensity, Feedback), Modulation Delay (Mod Intensity, Time, Feedback, De-Warble,
  Constant Mod, D-Mode, due LFO con Sync, Link L/R, LFO Mix, Phase, Distribution, Filter, Low/High Cut, Volume Mod,
  Output Mix ±100 %), Phaser (Stages 4–12, Sweep Mode LFO/Inviluppo/LFO+Inviluppo, Ceiling, Floor, due LFO con Sync,
  Phase, LFO Mix, Distribution, Level, Warmth, Low/High Cut, Filter, Output Mix ±100 %), Ringshifter (4 modalità,
  Frequency ±8 kHz, Lin/Exp, Env Follow, LFO, delay con Sync, LFO e inviluppo con Sensitivity/Attack/Decay, Dry/Wet,
  Feedback, Stereo Width), Rotor Cabinet (Rotation Slow/Brake/Fast, 7 casse, Deflector, Acceleration, Max Rate, Motor,
  Mic Type/Position, Horn, Drum, Distance, Angle, Balance), Scanner Vibrato (7 tipi C0…V3, Depth, Stereo Phase, Rate
  Left/Right), Spreader (Rate, Intensity, Channel Delay, Mix), Tremolo (Sync, Rate, Depth, Smoothing, Distribution,
  Offset, Symmetry, Phase). Modulo `engine/src/effects/modulation.rs`, varianti `AudioFx::Chorus`…`Tremolo`,
  categorie «Modulazione» nei menu, finestre con menu Note quando Sync è attivo. 18 test DSP e 7 di integrazione.
- ✅ (L) **Intonazione** (Effects 300–350, 1:1): Pitch Correction (Root Note, Scale/Chord con 18 scale, Neural Pitch
  Detection, Pitch Range Normal/Low, Response, Tolerance, Global Tuning, Reference, Detune, Bypass All) con rilevatore
  di altezza per autocorrelazione e quantizzazione sulla scala; Pitch Shifter (Semi Tones ±24, Cents, Mix, Latency
  Comp, Stereo Link Normal/Invert, Timing Drums/Speech/Vocals/Manual/Pitch Tracking, Delay e Crossfade per la modalità
  Manual); Vocal Transformer (Pitch ±24, Robotize con Pitch Base e Tracking, Mix, Formant ±12, Glide, Grain Size,
  Formants Process Always/Keep Unvoiced, Detune). Shifter granulare a due tap con finestra di Hann in crossfade,
  formanti a tre passa-banda. Modulo `engine/src/effects/pitch.rs`, varianti `AudioFx::PitchCorrection`,
  `PitchShifter`, `VocalTransformer`, categoria «Intonazione» nei menu. 6 test DSP e 6 di integrazione.
- ✅ **Rilascio 0.23.0**: build release ricostruita dopo aver corretto `sfx_color` in `app/src/mixer.rs`
  (l'array dei colori degli slot aveva 5 voci mentre le categorie sono 8: selezionare un riverbero, un
  effetto di modulazione o di intonazione causava un panic «index out of bounds»). Aggiunto il test di
  regressione `ogni_effetto_ha_un_colore_di_slot`. Versione dell'app aggiornata a 0.23.0.
- ✅ **Rilascio 0.24.0**: chiusa la Fase 24 (multi-effetti Phat FX, Remix FX, Step FX, Beat Breaker e Mastering
  Assistant) e poi la **Fase 25** (i dieci plug-in MIDI, compresa la release velocity delle note-off). Versione
  dell'app 0.24.0 e pacchetti di distribuzione rigenerati (`Sonora-0.24.0.zip` e `sonora-sorgenti-0.24.0.zip`).
- ✅ **Rilascio 0.25.0 (audit della Fase 25 e completamento dei parametri)**: revisione del manuale Effects 12.3
  sulle sezioni dei dieci plug-in MIDI, con misure sugli eventi reali. Difetti trovati e corretti:
  - **Intervallo invertito** (Min > Max) sbagliato in tre plug-in: la condizione risultava *sempre vera*, quindi ogni
    evento veniva elaborato. Corretta in **Note Repeater**, **Velocity Processor** (intervallo note e intervallo
    valori di Value/Range) e **Randomizer** con la logica `lo <= hi ? dentro : fuori`.
  - **Note Repeater**: le note passate (Input Thru) o fuori intervallo perdevano la nota-off (note appese). Ora la
    nota-off segue sempre la nota-on.
  - **Randomizer**: il campo *seme* era memorizzato ma mai usato (uscita casuale non riproducibile). Ora il seme
    inizializza il generatore e lo stop lo azzera, come in Logic.
  - **Arpeggiator**: aggiunti *Swing*, *Lunghezza del ciclo* (Come griglia / n note / Come suonate), *Lunghezza
    casuale*, *Velocity base*, modalità *Crescendo/Casuale*, *Snap dell'ingresso*, *Fondamentale/Scala* (17 scale con
    snap alla scala) e le *zone della tastiera* (Remota/Arpeggio/Passante); *cattura silenziosa* ora silenziosa e
    mantenuta dal latch.
  - **Modulator**: aggiunti *Somiglianza* (onda casuale), *Inv.→Rate* e *Inv.→Amp*; l'innesco dell'inviluppo è
    LFO/Single/Multi (con innesco sul picco dell'LFO e uscita a passi).
  - Rimosse le manopole **Canale MIDI** del Modulator (inapplicabili: la catena MIDI FX è a canale singolo).
  - Suite `verifica_fase_25.rs` estesa da **32 a 47 prove**. Versione dell'app 0.25.0 e pacchetti di distribuzione
    rigenerati (`Sonora-0.25.0.zip` e `sonora-sorgenti-0.25.0.zip`).
- ✅ **Rilascio 0.26.0 (Fase 26 e finestre dei plug-in separate)**: chiusa la **Fase 26** (Stem Splitter, Chord ID
  dall'audio e rilevamento dei loop all'importazione) e convertite le finestre di plug-in ed effetti in **finestre di
  sistema separate**, così si possono spostare su un altro monitor come in Logic. Versione dell'app 0.26.0 e pacchetti
  di distribuzione rigenerati (`Sonora-0.26.0.zip` e `sonora-sorgenti-0.26.0.zip`).
- ✅ **Verifica funzionale delle Fasi 22 e 23 e correzione dei difetti** (dopo la segnalazione «il Pitch
  Shifter sembra non fare nulla»). Nuova suite `engine/tests/verifica_fasi_22_23.rs` (oggi 28 prove) che
  *misurano* l'uscita (livello, correlazione, spettro con Goertzel, tempi) elaborando a blocchi di 128
  campioni come il motore. Difetti reali trovati e corretti:
  - **Stato DSP azzerato a ogni blocco**: `set_sample_rate` veniva richiamato a ogni blocco audio e
    ricostruiva delay e filtri (ogni ~2,7–10 ms). Aggiunta una guardia «sample rate invariato → esci»
    a tutti gli effetti di modulazione, riverbero e intonazione.
  - **Pitch Shifter**: la grana non era allineata al periodo del segnale, quindi i due tap in
    controfase cancellavano la fondamentale (effetto percepito come «solo abbassamento di volume»).
    Ora la grana è un numero pari di periodi rilevati; a 0 semitoni l'effetto è trasparente.
  - **Rilevatore d'intonazione**: riscritto con cross-correlazione normalizzata e interpolazione
    parabolica (438→442 Hz ora esatto, prima con errore di ottava).
  - **Space Designer**: energia della risposta all'impulso sempre normalizzata (prima +15 dB ai
    valori di default) e «Comp. latenza» che ritarda davvero il dry; l'IR si rigenera anche cambiando
    spread e Reverse.
  - **Convolutore**: partizione indipendente dalla dimensione del blocco audio (prima assumeva blocchi
    uguali alla partizione); impulso a 1 s riprodotto con ampiezza corretta e solo il ritardo costante
    della partizione.
  - **Ringshifter**: l'oscillatore avanzava due volte per campione (una per canale), quindi la
    frequenza raddoppiava (200 Hz → shift di 400 Hz) e il filtro in quadratura non veniva mai
    inizializzato: ora l'oscillatore è per canale e la modalità «Single/Dual Freq Shift» produce una
    banda laterale singola corretta.
  - **Spreader**: stesso difetto di inizializzazione del filtro in quadratura, corretto.
  Suite verdi: `verifica_fasi_22_23` 28/28, `cargo test -p engine --lib` 443, `cargo test -p sonora` 91.

**Qualità audio degli effetti interni (15/11)** — test a misura in `engine/tests/qualita_audio.rs`
(`audit_qualita`, ignorato, elenca i casi sospetti su tutti gli effetti).
- **Pitch Shifter** (e Pitch Correction / Vocal Transformer, stesso `GrainShift`): la grana, ricalcolata a ogni
  campione dall'intonazione rilevata, cambiava a metà grano e spostava di colpo i punti di lettura → salti fino a
  1,2 tra campioni (pop). Ora ogni tap blocca la sua grana e la aggiorna solo quando riparte (peso nullo). Inoltre:
  rilevatore d'intonazione ~15× più leggero e senza allocazioni (prima un picco di calcolo in un solo callback
  poteva causare dropout), passaggio da/verso 0 semitoni e Mix livellati, shifter sempre alimentato.
- **Bypass** degli slot con dissolvenza di 10 ms; alla riaccensione l'effetto riparte da zero e viene «scaldato»
  con gli ultimi 8192 campioni d'ingresso tenuti durante il bypass (niente gradino su Chorus, Flanger, Modulation
  Delay, Pitch Correction, Limiter…).
- **Livellamento generico dei parametri** (`ParamSmooth` in `audiofx.rs`, criterio `smoothed_param`): guadagni,
  livelli, mix, drive, tono e profondità seguono il valore con costante di ~20 ms; durante la rampa lo slot elabora
  sottoblocchi di 16 campioni con una copia di lavoro dell'effetto, fuori dalla rampa costo nullo. Corretti anche
  `BqChain::set` e `Bq::identity` (pedali), che azzeravano lo stato dei filtri a ogni cambio di parametro, e lo
  scambio di kernel del Linear Phase EQ (ora dissolto nell'hop).
- **Linear Phase EQ**: con blocchi > 256 la FIFO traboccava (salti, dipendenza dal blocco) e la latenza reale
  (≈700) non era quella dichiarata (512): ora 512 fissi per qualunque blocco.
- **Bitcrusher**: il «fold» raddrizzava il segnale (DC 0,2). **Distortion** e 12 pedali di distorsione: filtro
  anti-DC a 10 Hz. **Tremolo**: onda quadra con slew di ~1 ms (clic a ogni fronte). **Scanner Vibrato**: scansione
  avanti-indietro (salto tap 5→0) e livello non più moltiplicato dall'intensità. **Ring Modulator** (pedale):
  portante sempre sinusoidale; Lin = frequenza quantizzata ai semitoni. **EVOC 20 TO**: la cronologia per il
  rilevamento d'intonazione si bloccava dopo 4096 campioni.
- Resta: i parametri di tempo/frequenza/dimensione non sono livellati (un salto di Delay Time o Size resta un
  salto, come cambio di stato); i menu cambiano di colpo.

**Limiti onesti della Fase 23** (cosa non è identico al plug-in di riferimento)
- **Ringshifter «Side Chain Ring Mod»**: la modalità (3) usa ora il **segnale di side-chain** quando il motore lo fornisce; senza chiave ricade sull'oscillatore interno.
- **Space Designer**: la risposta all'impulso si carica da **WAV, AIFF, CAF e FLAC** (decodifica Symphonia), anche **true-stereo a 4 canali** (L/R/L-R/R-L) e viene **ricampionata alla frequenza del progetto**; la partizione del convolutore è di **32 campioni** (latenza ≈ 0,67 ms a 48 kHz). «Synthesized IR» genera proceduralmente **cinque spazi**; non è una libreria di spazi reali e i formati proprietari dei preset Apple non vengono letti. I **campioni della IR** vengono salvati nel progetto (il file non serve più alla riapertura).
- **Riverberi FDN** (ChromaVerb, EnVerb, Quantec, SilverVerb): buoni algoritmi, ma **non ricostruzioni misurate** dell'hardware/modello originale (per esempio Quantec QRS/YardStick sono approssimati).
- **Intonazione**: rilevatore **monofonico**; «Neural Pitch Detection» è un rilevatore più robusto, **non una rete neurale**; su materiale polifonico o molto rumoroso la correzione può sbagliare l'ottava.
- **Pitch Shifter / Vocal Transformer granulari**: su transienti e materiale polifonico lasciano artefatti (smearing); lo spostamento di formanti è approssimato con tre passa-banda; le modalità «Timing» (Drums/Speech/Vocals/...) regolano grana e crossfade, **non sono algoritmi distinti**.
- **Delay Designer**: massimo **26 tap**; il pitch per tap usa uno shifter granulare approssimato; i filtri dei tap sono a 6/12 dB.
- **Sovracampionamento 2×** applicato alle saturazioni di Tape Delay, amplificatori e stompbox; non ancora alle distorsioni dei multi-effetti e a Vintage EQ.
- **Freeze/Hold** implementati come mantenimento del loop (feedback massimo): il suono si tiene, ma la gestione di memoria non è quella dell'originale.
- **Solo stereo**: nessuna variante multicanale/surround di questi effetti.

**Fase 24 — Amp, distorsioni, filtri e multi-effetto**: Amp Designer, Bass Amp Designer, Pedalboard; distorsioni; AutoFilter,
EVOC 20 Filterbank/TrackOscillator, Fuzz-Wah, Spectral Gate; imaging; Exciter, SubBass; Beat Breaker (12.3), Phat FX,
Remix FX, Step FX; Mastering Assistant; effetti legacy (12–56, 78–86, 139–177, 262–299, 351–354, 365–389)

**Stato della Fase 24** (completata). Gruppi completati e verificati a misura (livello, spettro con Goertzel, tempi,
correlazione; elaborazione a blocchi di 128 campioni come il motore):

- ✅ **Distorsioni e Specialized**, **Filtri**, **Imaging**, **Legacy** (12–56, 78–86, 139–177, 262–299, 351–354):
  categorie «Distorsione», «Specializzati», «Filtro», «Imaging», «Legacy».
- ✅ **Amplificatori**: Amp Designer (22 parametri) e Bass Amp Designer (40, con i tre microfoni e l'XY); categoria
  «Amplificatori e pedali». Modulo `engine/src/effects/amps.rs`. 13 test DSP (`verifica_fase_24.rs`).
- ✅ **Pedaliera (Pedalboard) e 35 stompbox**: un unico motore (`engine/src/effects/pedals.rs`, `StompEngine` +
  `Pedalboard`) con i 35 pedali (Delay 4, Distorsione 12, Dinamica 1, Filtro 4, Modulazione 12, Intonazione 2),
  tipi 78–112, contenitore `K_PEDALBOARD` = 113; categoria «Amplificatori e pedali». **Nomi inventati** per tutti i
  pedali (niente nomi/asset Apple). 13 test DSP (fuzz→armoniche, eco→ripetizioni, eco sincronizzata→divisione,
  molla→coda, wah→cutoff, EQ grafico→banda, Squash→compressione, tremolo→ampiezza, ottavatore/Wham→trasposizione,
  Double Dragon→Mix, Pedaliera→catena).
- ✅ **Multi-effetti**: Phat FX (72 parametri), Remix FX (20), Step FX (82), Beat Breaker (46); categoria «Multi-effetti».
  Modulo `engine/src/effects/multifx.rs`. Phat FX: tre distorsioni in serie con 11 tipi (diodi Shockley+Newton,
  triodo Koren su retta di carico, transistore Ebers-Moll) **sovracampionate 2×**, bandpass (4 tipi, reject mix),
  filtro multimodo con drive e mix, esaltatore di bassi (4 tipi), compressore (8 tipi), Mod FX (4 tipi), envelope
  follower, due LFO con forma/velocità/sync/divisione, pad XY a due bersagli per asse, limitatore soft/hard,
  ingresso e ordine delle sei unità. Remix FX: due pad XY (Filtro, Wobble, Orbita, Ripetitore, Riverbero, Delay),
  Gater sincronizzato con divisione e rumore, Downsampler Classic/Extreme, Reverse a finestra musicale, Scratch,
  Tape Stop, **FX Lock** (congela X/Y) e **Reset** (riporta i pad a neutro). Step FX: **tre modulatori fino a 128
  passi** con inviluppo A/H/R, curve, swing e legature; **29 bersagli** liberi (unità, master, Gate, Pan, altri
  modulatori, XY); cinque unità in catena (Mod FX, Delay, Filtro, Distorsione, Riverbero) con ordine; pad XY a
  quattro bersagli. Beat Breaker: **10 pattern × 32 sezioni** con griglia di riordino e drag, sei modi (Tempo,
  Ripeti, Taglio, Risonanza, Volume, Pan) con Output/Input Beat, Speed ±200 %, Curve, Repeat 1–8, filtro LP/HP con
  slope/curve/risonanza, Volume/Pan con slope/curve, **De-Click**, **Bypass Below**, **Pattern Off**, **Snap** per
  posizione/velocità/cutoff/risonanza/volume/pan e **Randomize** per probabilità/intensità (modo singolo o multiplo).
- ✅ **Mastering Assistant** (14 parametri: Carattere, Auto EQ, Loudness, Excite, Larghezza, Bypass, Loudness
  Compensation, Custom EQ a 3 bande); categoria «Mastering». **Grafici** nella finestra: spettro d'ingresso a
  **32 bande** (banco di passa-banda), **curva EQ composita a 64 punti** (Auto EQ + EQ personalizzato), barre di
  **loudness M/S/I** con riferimento −14 LUFS e **correlazione** L/R; le letture sono pubblicate dal thread audio
  (`FX_SPEC`, `FX_CURVE`, `R_LUFS_*`, `R_CORR`).

**Limiti onesti dei gruppi finora completati**
- **Amp Designer — «Model»**: il selettore del modello è un **bias di voicing**; il DSP usa Amplificatore, Diffusore e
  Tipo EQ come scelte **indipendenti**, quindi cambiare il modello **non ricarica** automaticamente amplificatore,
  diffusore ed EQ (nel plug-in di riferimento i modelli sono accoppiati).
- **Amplificatori**: i modelli di amplificatore, i diffusori e la posizione del microfono sono **approssimazioni
  sintetiche** (equalizzazioni, saturazioni e ritardi), non misure di cabinet/microfoni reali. **Guitar Amp Pro
  (legacy)** ha ora Gain, Bass, Mids, Treble, Presence, Master e Output separati, Tremolo/Vibrato con Sync e tre
  riverberi a molla, più i due microfoni e la posizione; restano approssimazioni DSP, non modelli misurati. Gli stadi
  di saturazione di Amp Designer, Bass Amp Designer e dei due amplificatori legacy sono **sovracampionati 2×**.
- **Stompbox**: sono **approssimazioni DSP originali** (curve di saturazione, filtri, delay, shifter granulare), non
  ricostruzioni misurate dei pedali reali; le distorsioni sono **sovracampionate 2×** (filtro a mezza banda a 16 tap).
- **Pedaliera**: **parametri indipendenti per ogni slot**, **bus A/B**, **Splitter** (Split o Frequency), **Mixer**
  (solo A / mix / solo B con pan) e **otto Macro A–H** con bersaglio «Slot — Pedale — Parametro» e valore 0–100 %.
  Restano non automatizzabili dall'esterno i singoli controlli annidati: si governano con le Macro o dalla finestra.
- **Ottavatore e Wham**: trasposizione con shifter granulare a finestra di Hann (artefatti su transienti e materiale
  polifonico); il Wham copre circa una ottava.
- **Multi-effetti**: sono **approssimazioni DSP originali**, non ricostruzioni misurate. **Phat FX** ha tre
  distorsioni con 11 tipi, bandpass (4 tipi, reject mix), filtro multimodo con drive e mix, esaltatore di bassi
  (4 tipi, accordatura), compressore (8 tipi, rilascio), Mod FX (4 tipi), **envelope follower**, **due LFO** con
  forma/velocità/sync/divisione, **pad XY con due bersagli per asse**, limitatore soft/hard, ingresso e **ordine
  delle unità**. I modelli circuitali (diodi Shockley+Newton, triodo Koren su retta di carico tabulata, transistore
  Ebers-Moll) sono **fisicamente ispirati e sovracampionati 2×**, ma non sono misure dei circuiti originali.
- **Remix FX**: due pad XY (Filtro, Wobble, Orbita, Ripetitore, Riverbero, Delay) e i pulsanti Gater, Downsampler,
  Reverse, Scratch, Tape Stop. Il **Gater** è sincronizzato al tempo con divisione (anche terzine) e rumore
  iniettabile; il **Reverse** usa un buffer a finestra musicale (registra un blocco e lo riproduce al contrario nel
  successivo, con latenza pari alla divisione scelta); Scratch e Tape Stop hanno la divisione musicale e usano uno
  **shifter granulare**; il Downsampler ha le modalità Classic/Extreme. **FX Lock** congela i due pad XY e **Reset**
  riporta i pad a neutro mantenendo i lock; sono comandi del puntatore, non manopole.
- **Step FX**: **tre modulatori fino a 128 passi** con inviluppo A/H/R, curve, swing e legature; **29 bersagli**
  liberi (unità, master, Gate, Pan, altri modulatori, XY); cinque unità in catena (Mod FX, Delay, Filtro,
  Distorsione, Riverbero) con **ordine**; **pad XY a quattro bersagli**. La velocità è sincronizzata a un **BPM
  esplicito** (il motore degli effetti non riceve il tempo del progetto); i livelli dei passi si editano dalla
  finestra e non sono automatizzabili dall'esterno.
- **Beat Breaker**: **10 pattern × 32 sezioni** con griglia di riordino e drag, sei modi (Tempo, Ripeti, Taglio,
  Risonanza, Volume, Pan), Output/Input Beat, Speed ±200 %, Curve, Repeat 1–8, filtro LP/HP con slope/curve/
  risonanza, Volume/Pan con slope/curve, **De-Click**, **Bypass Below**, **Pattern Off**, **Snap** per posizione/
  velocità/cutoff/risonanza/volume/pan e **Randomize** per probabilità/intensità (modo singolo o multiplo). Lo
  slicing è **sul buffer d'ingresso** (non rileva i transienti) e il tempo è il **BPM esplicito**.
- **Mastering Assistant**: l'**Auto EQ** è una correzione **adattiva a tre bande** (shelf bassi/alti su analisi a un
  polo), non la curva a molti punti misurata sui programmi di riferimento; il **Loudness** usa un target di **RMS**
  che approssima −14 LUFS (**non** la catena completa ITU-R BS.1770 con True Peak e intervallo di loudness). La
  finestra disegna **spettro a 32 bande**, **curva EQ composita a 64 punti**, barre **M/S/I** e **correlazione**;
  l'analisi è **adattiva in tempo reale**, non una passata offline.
- **Sovracampionamento**: le distorsioni di **Phat FX**, gli stadi di saturazione di **Amp Designer**, **Bass Amp
  Designer**, dei due amplificatori legacy e delle **stompbox** sono sovracampionati **2×**; le distorsioni
  standalone e i filtri restano a 1×.

Suite verdi: `cargo test -p engine --lib` **443**, `engine/tests/verifica_fase_24.rs` **121**, `verifica_fasi_22_23`
**28**, `cargo test -p sonora` **91**.

**Fase 24 completata**: distorsioni, specializzati, filtri, imaging, legacy, amplificatori, pedaliera e stompbox,
multi-effetti e Mastering Assistant.

**Fase 25 — Plug-in MIDI completi**: Arpeggiator, Chord Trigger, Modifier, Modulator, Note Repeater, Randomizer, Scripter
(JavaScript), Transposer, Velocity Processor, Record MIDI to Track (197–242)

**Stato della Fase 25** (completata). I dieci plug-in MIDI sono implementati come `MidiFx`, un enum di struct di
parametri complete (in `engine/src/mix.rs`), elaborate dal motore prima dello strumento (`engine/src/midifx.rs`,
`engine.rs`). Ogni plug-in è pilotato dalla propria finestra (`app/src/mixwin.rs`):

- ✅ **Arpeggiator**: direzioni (Su, Giù, Su/Giù, Giù/Su, Fuori→Dentro, Dentro→Fuori, Come suonato, Casuale),
  divisioni 1/4…1/32 con terzine e puntati, ottave (Range) o inversioni, variazione 1–4 (inversione di direzione,
  raddoppio, ordine casuale), Crescendo (modalità **Crescendo**/Casuale con **Velocity base**), Velocity,
  Lunghezza note, **Lunghezza casuale**, **Swing**, **Lunghezza del ciclo** (Come griglia / n note / Come suonate),
  **Snap dell'ingresso**, **Fondamentale/Scala** (17 scale con snap alla scala), Blocca direzione; **Latch** nei sei modi del
  manuale (Reset, Trasponi, Trasponi a gate, Aggiungi, Aggiungi temporaneo, Passa); **Cattura silenziosa**, **Split** e
  **zone della tastiera** (Remota/Arpeggio/Passante);
  **griglia a 16 passi** indipendente (pausa, legatura, accordo, velocity e lunghezza per passo).
- ✅ **Chord Trigger**: modi Single (l'accordo segue il tasto mantenendo la forma) e Multi (accordo per tasto);
  intervalli modificabili a mano e preset rapidi; **apprendimento** (l'accordo suonato e rilasciato viene assegnato al
  tasto di trigger; il motore lo consegna all'app con `take_learnt_chords`, applicato da `SonoraApp::apply_learnt_chords`
  senza mutare i parametri dal thread audio); intervallo di tasti di trigger.
- ✅ **Modifier**: reindirizza un evento in ingresso (Nota, CC con numero, Aftertouch, Aftertouch polifonico, Pitch
  Bend, Program, Velocity) verso un'uscita dello stesso insieme o «Off» (filtro), con Scala (%) e Somma; «Ingresso passa».
- ✅ **Modulator**: LFO (Triangolo, Seno, Quadra, Casuale) con Simmetria, Fase, Rate libero o sincrono, Lisciatura,
  numero di Passi, Livello/Offset, **Somiglianza** (onda casuale), **Inv.→Rate** e **Inv.→Amp**, e **Inviluppo** (Ritardo/Attacco/Tenuta/Rilascio) verso una destinazione (CC con
  numero, Aftertouch, Pitch Bend, Nota…); innesco dell'inviluppo LFO/Single/Multi (innesco sul picco positivo dell'LFO, uscita dell'inviluppo a passi).
- ✅ **Note Repeater**: ripetizioni 1–16 con divisione sincrona o ritardo in ms, trasposizione per ripetizione,
  velocity per ripetizione, intervallo di note (invertibile), «Ingresso passa»; le note passate o fuori intervallo
  mantengono la propria nota-off.
- ✅ **Randomizer**: casualizza Nota/Pitch, Velocity, CC, Aftertouch, Aftertouch polifonico o Pitch Bend con
  intensità, offset, peso (bassi↔alti), intervallo di ingresso (invertibile) e seme deterministico.
- ✅ **Scripter**: interprete **JavaScript ridotto** scritto a mano (`engine/src/scripter.rs`: lexer, parser, AST,
  interprete) con le API del manuale — `HandleMIDI`, `ProcessMIDI`, `ParameterChanged`, `Reset`, `GetParameter`,
  `SetParameter`, `PluginParameters` (con `valueStrings` per i menu), `NeedsTimingInfo`, `GetTimingInfo`;
  eventi `NoteOn`/`NoteOff`/`ControlChange`/`PitchBend`/`ChannelPressure`/`PolyPressure`/`ProgramChange` con
  `send`/`sendAfterMilliseconds`/`sendAtBeat`/`sendAfterBeats`/`trace`; un `HandleMIDI` che non chiama `send()` scarta
  l'evento. Editor con parametri generati dallo script (slider e menu) nella finestra MIDI FX.
- ✅ **Transposer**: trasposizione ±24 semitoni e «Correggi alla scala» con **18 scale** (maggiore/minore, modi,
  pentatoniche, blues, cromatica, …) più una **scala utente** a 12 gradi, su una fondamentale scelta.
- ✅ **Velocity Processor**: modi **Compress/Expand** (soglia, rapporto ed espansione con rapporto < 1, make-up e
  Auto/Gain con livello di riferimento), **Value/Range** (limitatore: valore e intervallo di valori, invertibile) e **Add/Scale**
  (scala %/somma); pulsanti **Process Note On** e **Process Note Off** e intervallo di note (invertibile).
- ✅ **Record MIDI to Track**: lo slot inoltra gli eventi senza modificarli; la registrazione dell'uscita MIDI FX su una
  regione è gestita dal flusso di registrazione del motore.

Oltre ai plug-in, la Fase 25 ha colmato un limite del motore: `MidiMsg::NoteOff` ora porta la **release velocity**, quindi
il pulsante «Process Note Off» del Velocity Processor ha effetto reale (prima non era osservabile). Il valore viene
letto dal MIDI in ingresso (0x80/0x90 con velocity 0) e inoltrato ai plug-in e agli host esterni (VST3, CLAP); le note-off
generate dal sequencer usano la release velocity predefinita `engine::RELEASE_VELOCITY` (64), come in Logic.

**Verifica della Fase 25** (`engine/tests/verifica_fase_25.rs`, **47 prove**): ogni prova misura l'effetto reale sugli
eventi MIDI in uscita (ordine delle note, ottave, latch, apprendimento del Chord Trigger, riassegnazione e filtro del
Modifier, generazione di CC e aftertouch del Modulator, ripetizioni e trasposizione per copia del Note Repeater,
l'ampiezza zero e l'intervallo dello Randomizer, trasposizione e correzione di scala del Transposer, le tre modalità del
Velocity Processor compresa la **release velocity** delle note-off, l'interpretazione di Script Scripter e la catena
Arpeggiator+Transposer). Quindici prove coprono le correzioni dell'audit: nota-off conservata e intervallo invertito del
Note Repeater, seme riproducibile e intervallo invertito dello Randomizer, intervallo note/valori invertito del Velocity
Processor, cattura silenziosa, snap alla scala, swing, lunghezza del ciclo e snap dell'ingresso dell'Arpeggiator,
inviluppo a passi, innesco dell'inviluppo dall'LFO e somiglianza dell'onda casuale del Modulator.
Suite verdi: `cargo test --workspace` con `cargo test -p engine --lib` **451**,
`verifica_fase_24` **121**, `verifica_fase_25` **47**, `verifica_fasi_22_23` **28**, `cargo test -p sonora` **91**.

**Limiti onesti della Fase 25** (cosa non è identico al plug-in di riferimento)
- **Scripter**: l'interprete JavaScript è **ridotto e scritto a mano**, non un motore JS completo: copre sintassi e API
  usate dagli script del manuale, ma funzioni/oggetti JS avanzati (prototipi, `class`, generatori, `Promise`, espressioni
  regolari complete, oggetti `Math`/`Date` estesi) possono mancare. L'interprete usa `Rc` mono-thread; l'istanza è
  posseduta in esclusiva dal thread audio e solo spostata (mai condivisa), da cui il `unsafe impl Send` documentato.
- **Release velocity delle regioni**: le note-off generate dalle regioni usano la release velocity predefinita (64)
  perché il modello delle note di Sonora memorizza **una sola velocity per nota**; un valore diverso arriva solo dal
  MIDI in ingresso o dagli effetti MIDI a monte.
- **Modulator**: LFO e inviluppo sono buoni algoritmi interni, **non ricostruzioni misurate** del plug-in originale.
- **Arpeggiator/Note Repeater**: la griglia di 16 passi e le variazioni riproducono il comportamento descritto dal
  manuale; la resa non è campione per campione identica a quella di Logic.
- **Canale MIDI del Modulator**: inapplicabile al motore di Sonora, dove la catena MIDI FX di una traccia elabora **un
  solo canale** (quello della traccia). Le manopole Canale dell'LFO e dell'inviluppo non sono mostrate; i campi restano
  nei parametri solo per aprire i progetti salvati con le versioni precedenti.
- **Display grafici dei plug-in MIDI**: le aree grafiche del manuale (tastiera del Chord Trigger, monitor/oscilloscopio
  dell'Arpeggiator e del Modulator, editor dell'inviluppo, valori di input/output del Velocity Processor e dello
  Randomizer) sono rese come controlli numerici e cursori: la grafica 1:1 dell'interfaccia arriva nella **Fase 27**.

### Parte C — Analisi, aspetto e rifinitura

**Fase 26 — Funzioni di analisi**: Stem Splitter, Chord ID dall'audio, rilevamento dei loop all'importazione ✅ completata (versione 0.26.0)

**Stato della Fase 26** (completata). Le tre funzioni di analisi del manuale utente (Stem Splitter, Chord ID e
rilevamento dei loop con Smart Tempo) sono implementate passando dai tipi pubblici del motore:

- ✅ **Stem Splitter** (User Guide, *Extract stems from an audio region*): il motore `engine/src/stems.rs` separa una
  regione nelle sei parti del pannello (Voce, Batteria, Basso, Chitarra, Piano, Altro) con un algoritmo **DSP fuori
  linea**, non un modello neurale:
  - **STFT** a finestra di Hann (2048 campioni, salto 1/4; 4096 per il dettaglio fine).
  - **Separazione armonica/percussiva (HPSS)** con mediane sulla frequenza (componente percussiva) e sul tempo
    (armonica) e **maschere morbide**, secondo l'approccio classico (FitzGerald 2010; esempio HPSS di librosa).
  - **Estrazione del centro** (mid/side) per la voce, che nelle produzioni è di norma al centro della scena stereo, e
    **suddivisione in bande** per basso, chitarra e piano.
  - Le maschere per bin sono **normalizzate (somma = 1)**, quindi i sei stem ricostruiscono *esattamente* il segnale:
    il submix si calcola per sottrazione (`stems::subtract`) e il pannello può estrarre qualsiasi combinazione.
  - Il pannello (`app/src/stemwin.rs`) riprende quello di Logic: menu **Preset** (sei combinazioni), casella per ogni
    stem, casella **Submix** con il pulsante **Altro** per escludere singoli stem dal submix e pulsante **Applica**.
    L'elaborazione gira in un thread in background; al termine vengono scritti file WAV a 24 bit, importati come
    sottotracce di uno **stack di somma** sotto la traccia della regione, e la **regione originale viene silenziata**.
  - Voce di menu: **Elaborazione ▸ Separatore stem...** nel menu contestuale della regione audio (comando equivalente
    a *Processing ▸ Stem Splitter*).
- ✅ **Chord ID** (User Guide, *Analyze the chords in audio or MIDI regions*): il riconoscimento era già presente
  (`engine/src/chords.rs`: cromagramma con Goertzel da Do1 a Si5 e `chord_from_chroma`; `analyze_region_chords`
  battuta per battuta, dalle note per il MIDI e dal cromagramma per l'audio). La Fase 26 aggiunge il **trascinamento
  diretto di una o più regioni sulla traccia Accordi**: al rilascio gli accordi vengono analizzati e aggiunti alla
  traccia, e le regioni **tornano alla posizione originale** (payload `RegionChordDrag` in `app/src/chordtrack.rs`,
  impostato dal trascinamento in `app/src/timeline.rs`).
- ✅ **Rilevamento dei loop all'importazione** (Smart Tempo, *enhanced loop detection*): il motore
  (`engine/src/flex.rs`) rileva il tempo con l'autocorrelazione dell'inviluppo degli attacchi e restituisce un
  `LoopEstimate`; un file è un **loop** se la durata corrisponde a un **numero intero di battute in 4/4** al tempo
  stimato, con affidabilità sufficiente. All'importazione (`audiopool::request_loop` in background, `Job::Loop`) e se
  l'opzione **Impostazioni progetto ▸ Ritmo smart ▸ Rileva i loop all'importazione** è attiva (predefinita), Sonora
  imposta il **tempo del file a un valore costante** (Smart Tempo **On**), fa seguire alla regione il tempo del
  progetto e ne allinea la lunghezza a battute intere.

**Verifica della Fase 26** (`engine/tests/verifica_fase_26.rs`, **7 prove**): ogni prova misura il risultato reale, non
l'apertura di una finestra. Ricostruzione esatta degli stem, submix = somma degli stem non estratti, i click vanno
alla batteria, il segnale centrale va alla voce, rilevamento di un loop di due battute a 120 BPM, un file che non è un
numero intero di battute non viene marcato come loop, e Chord ID dall'audio (accordo di Do maggiore → «C»).

**Finestre dei plug-in come finestre di sistema separate.** Le finestre di plug-in ed effetti non sono più vincolate al
riquadro principale: il nuovo helper `app/src/oswin.rs` (`plugin_window`) usa una *viewport* separata di eframe, così
si possono spostare su un altro monitor o fuori dalla finestra dell'app, come in Logic. Sono state convertite le
cinque famiglie: **effetti MIDI**, **equalizzatore di canale**, **effetto singolo dello slot**, **strumento interno**
e **effetti surround**.

**Limiti onesti della Fase 26** (cosa non è identico alla funzione di riferimento)

- **Qualità dello Stem Splitter**: Logic Pro usa un **modello di apprendimento automatico** (solo su Mac con chip Apple
  M1 o successivi); Sonora usa un algoritmo **DSP deterministico** (HPSS + centro + bande). Il fondamento è solido e
  la ricostruzione è esatta, ma la **separazione percettiva non è al livello** dei modelli neurali noti (Demucs,
  Spleeter, Open-Unmix, UVR/MDX-Net). Su materiale reale le parti si sentono, ma con più «sanguinamento» tra gli stem.
- **Percorso neurale non incluso**: quei modelli si potrebbero eseguire su Windows **via ONNX Runtime** (crate `ort`,
  `pykeio/ort`), ma non sono inclusi perché le **licenze non combaciano**: il codice è spesso permissivo (Demucs e
  Spleeter MIT, Open-Unmix MIT) mentre i **pesi** hanno licenze diverse (Demucs «solo per ricerca», pesi UMXL di
  Open-Unmix CC BY-NC-SA 4.0) e i **diritti sul materiale audio** sono un terzo livello ancora separato. Diventerà una
  scelta esplicita dell'utente (importare i propri pesi), non un componente predefinito.
- **Allineamento del loop**: il manuale dice che Logic mette l'**inizio del file su un battere (downbeat)**. Sonora
  posiziona la regione d'importazione sulla battuta corrente (quindi su un downbeat) e ne allinea la **lunghezza** a
  battute intere; non ritaglia il file sul primo battito rilevato.
- **Chord ID**: flusso e comandi sono 1:1 con il manuale, ma il **riconoscimento** è un algoritmo interno (cromagramma
  + confronto con i modelli di accordo), non il modello di Logic: su accordi densi o con rivolti può differire.

**Verifica indipendente delle Fasi 22–26** (seconda verifica, novembre 2026). Audit automatico di tutti i 119 tipi di
effetto e dei loro ~1590 parametri (`engine/tests/audit_parametri.rs`, ignorato: varia ogni parametro e misura l'uscita,
anche da configurazioni casuali) più confronto con il manuale Effects. Correzioni con prova a misura in
`engine/tests/verifica_audit_24.rs` (16 prove) e 3 prove nuove in `verifica_fase_26.rs`:
- **Nomi dei plug-in**: in Logic italiano non sono tradotti (menu degli slot dell'audit: «Channel EQ», «Compressor»);
  `AudioFx::label_of` ora restituisce il nome di Logic anche in italiano. I nomi inventati dei pedali restano.
- **Uscite non finite (NaN)**: Ringshifter con feedback 100 %, Phaze 2 con feedback alto, Step FX/Phat FX con unità
  ripetute nell'ordine (ora l'ordine è sempre una permutazione).
- **Controlli finti trovati e resi reali**: Spin Box (la linea di ritardo non veniva mai scritta: tutti i 6 controlli
  morti), Phaze 2 (Order/Tone per LFO, Mix tra i due phaser), Flange Factory (Wave/Symmetry/Curve), Hi-Drive
  (Treble/Full), Monster Fuzz (Texture/Grain), Tube Burner (Fat/Bias/Squash), Phase Distortion (Monitor; Phase
  Reverse ora riduce il ritardo del destro come da manuale invece di invertire la polarità; elaborazione stereo vera),
  SubBass (Freq Mix morto e Ratio interpretato come percentuale: ora è il rapporto di trasposizione 1–8, «2 = un'ottava
  sotto», con inseguitore di periodo e oscillatore sinusoidale come nel manuale), AutoFilter (Decay/Sustain/Retrigger:
  inviluppo ADSR innescato dalla soglia), Fuzz-Wah (Range = posizione del pedale), Amp Designer (Sync del tremolo),
  Bass Amp Designer (EQ aggiuntivo spostato dal D.I. al pre-amp, Pre/Post rispetto al compressore come nella tabella
  del manuale), Modulation Delay (D-Mode; Filter = passa-tutto con Low/High Cut come frequenze a 90°, prima i tagli
  erano sempre attivi), EVOC 20 TrackOscillator (Root e Scale reali con la tabella delle scale, Glide, Stereo Mode
  s/s–m/s, Track Mode Old/Cepstrum/AKF).
- **Filtri dei pedali**: lo stesso biquad elaborava L e R (stato condiviso) e spostava la risposta di un'ottava; ora
  ogni canale ha il suo stato (anche le catene passa-tutto dei phaser).
- **Channel EQ / Linear Phase EQ**: tabella dei parametri con nomi per banda e default reali (prima tutte «Frequenza»
  a 1000 Hz); aggiunta l'accensione delle 8 bande come parametri 25–32 (in coda, indici salvati invariati).
- Restano senza effetto sul segnale, **legittimamente**: misuratori (Level/Loudness/Multi/Correlation Meter, BPM
  Counter, Tuner), Stereo Link, FX Lock, i parametri di editing e Randomize di Beat Breaker, i bersagli delle Macro
  della Pedaliera senza pedali. Falsi positivi verificati a mano: Vintage EQ grafico (dipende dal modello), Noise Gate
  Hysteresis, crossfeed dello Stereo Delay, sezioni Delay/Mod di Step FX.
- Altre correzioni: Modulation Delay ritardava di un campione in meno (la linea scrive prima di leggere);
  Velocity Processor Value/Range con cursori incrociati (la prova della verifica precedente era rimasta rotta).
- **Completamenti successivi** (prove in `verifica_audit_24.rs`, 20 in tutto, e `verifica_spleeter.rs`):
  - **Quantec Room Simulator**: tutti i parametri secondari/estesi del manuale (in coda, indici 20–30): Mode
    Complex/Medium/Simple, Low/High Xover, Dry Source e 1st Reflection Source (L R / R L), 1st Phase Reverse,
    L/R Correlation Pattern (microfoni virtuali 1–8 dalle righe di Hadamard delle 8 linee; numeri uguali = coda mono,
    Off = canale muto; 8/6/4 pattern secondo il Mode), Subsonic, Freeze Add/Clear. Il vecchio «Correlation», che non
    esiste nel manuale, è diventato **Reverb Density** (0–200 %); la densità ora si può cambiare anche dopo l'avvio
    (prima i diffusori si configuravano una sola volta, in tutti i riverberi a nucleo comune).
  - **EVOC 20 TrackOscillator**: Analysis In completa (Attack, Release, Freeze, sorgente Track/SideCh con ritorno
    a Track senza catena laterale) e U/V Detection (Sensitivity, Mode Noise / N + Syn / Blend, Level).
  - **Vintage EQ**: tre plug-in come in Logic, «Vintage Console EQ», «Vintage Graphic EQ», «Vintage Tube EQ»
    (`K_VINTAGE_EQ` = Console, `K_VINTAGE_GRAPHIC_EQ`, `K_VINTAGE_TUBE_EQ`), ognuno con i propri parametri e lo stadio
    d'uscita abbinato; Output Model con «Off». Stessa variante dati: un progetto salvato col plug-in unico si riapre
    come il plug-in del suo modello (gli indici d'automazione del vecchio plug-in unico non sono convertiti).
  - **Stem Splitter neurale opzionale**: verificato sulle fonti ufficiali che **codice e modelli preaddestrati di
    Spleeter sono MIT** (file LICENSE del repository e articolo JOSS: «source code and pre-trained models … under a
    MIT license»; i dati di addestramento sono interni a Deezer e non distribuiti). Implementata l'inferenza **in Rust
    puro, senza nuove dipendenze** (`engine/src/spleeter.rs`): lettura del checkpoint TensorFlow (SSTable + float32),
    U-Net di Spleeter (ELU, BN, salti sulle uscite grezze, sigmoide; softmax tra strumenti per il 5 stem), STFT
    4096/1024 a 44,1 kHz con ricampionamento, maschere di rapporto, ultimo stem come residuo (somma = originale).
    I pesi **non** sono inclusi: si scaricano da Releases di deezer/spleeter (`2stems`, `4stems` 146 MB,
    `5stems` 183 MB compressi), si estraggono e si sceglie la cartella dal pannello (**Motore ▸ Pesi Spleeter…**).
    Mappatura: voce/batteria/basso (e piano col 5 stem) dalla rete, chitarra/piano dal DSP sullo stem «other».
    Provati entrambi i modelli reali: il 55 Hz va al basso, i colpi di rumore alla batteria, ricostruzione < 1e-4;
    circa 3–4 s di calcolo per secondo d'audio in debug.
  - Restano fuori, per scelta: la **chitarra neurale** (nessun modello Spleeter la separa; servirebbero pesi diversi,
    per esempio Demucs a 6 stem, non inclusi), il **download automatico** dei pesi (servirebbe un client HTTPS) e il
    ricordo della cartella dei pesi tra le sessioni (sta nelle preferenze, area dell'interfaccia generale).

- Correzioni ai «Limiti onesti»: Step FX **usa già** il tempo del progetto (`audiofx::bpm()`), non un BPM esplicito;
  i pesi di Spleeter sono MIT: l'affermazione «le licenze non combaciano» vale per Demucs e Open-Unmix (UMXL), non
  per Spleeter.

**Stem Splitter: motori di separazione, download dei modelli, Demucs** (Fase 26, aggiornamento)
- **Architettura** (`engine/src/stems.rs`): trait `SeparationEngine` (`id`, `name`, `native_stems`, `split` → i sei
  stem di Logic, somma = originale) con le implementazioni `DspEngine` (predefinito, sempre disponibile) e
  `SpleeterEngine`; `stems::set_engine` sceglie il motore attivo, `split_stems` lo usa. Un **modello proprio** futuro
  sarà un'altra implementazione del trait (pesi in `%APPDATA%\Sonora\models\<id>`, voce nel catalogo di
  `modeldl::MODELS`), senza toccare pannello e flusso di estrazione.
- **Download su richiesta** (`engine/src/modeldl.rs`, pannello **Motore ▸ Scarica …**): catalogo Spleeter 2/4/5 stem
  (release v1.4.0) con dimensione e SHA-256 noti; dimensione mostrata e conferma prima di partire, barra di
  avanzamento, **Annulla**, verifica di dimensione e SHA-256, estrazione (flate2 già nel progetto + lettore tar)
  in `%APPDATA%\Sonora\models`. Il trasporto usa il **curl di sistema** (incluso in Windows 10/11) come processo
  figlio: nessun client TLS aggiunto. All'apertura del pannello si ricarica la cartella salvata nelle preferenze
  (`spleeter_dir`) oppure il miglior modello già scaricato (5 → 4 → 2 stem). Prove in `verifica_modelli.rs`
  (SHA-256 su vettori standard, download completo via `file://` con verifica ed estrazione, impronta e dimensione
  errate rifiutate, archivio reale 2stems verificato e caricato).
- **Demucs v4 (htdemucs_6s, con chitarra) non è integrato**: il **codice** è MIT, ma i **pesi preaddestrati** non lo
  sono: secondo fonti secondarie (il thread sul model card di Hugging Face e un articolo di AudioShake) l'autore ha
  scritto nelle issue del repository che sono forniti solo per scopi scientifici e non coperti dalla MIT; quelle
  issue non si sono potute leggere direttamente da qui, ma il repository stesso non dà alcuna licenza esplicita
  per i pesi. Sono addestrati anche su MUSDB18-HQ, che è solo per uso non commerciale (e, per htdemucs, su un
  dataset interno non documentato). Non si possono quindi rendere motore predefinito di un'applicazione. Lo
  stesso vale per gli altri modelli con chitarra noti (MDX23C, BS-RoFormer: dati MUSDB/MoisesDB, licenze non
  commerciali). **Scelta attuale**: Spleeter 5 stem (MIT, dati interni Deezer) per voce, batteria, basso e piano, e
  DSP per la chitarra. **Strada per la chitarra neurale**: un modello proprio addestrato su materiale con licenza
  adatta (registrazioni multitraccia acquistate o prodotte, stem sintetici da strumenti virtuali con licenza), da
  inserire come nuova implementazione di `SeparationEngine`.

**Fase 27 — Aspetto grafico 1:1 con Logic 12.3** (manuali, schermate e fonti pubbliche; grafica disegnata da zero)

**Stato della Fase 27** (in corso). La tavolozza non è più stimata a occhio: è campionata dai pixel
delle schermate di riferimento e registrata in `audit/LOGIC_PRO_UI_RECONSTRUCTION.md` §8, con il
nome della costante di `app/src/theme.rs` per ogni voce. Resta un JPEG, quindi affidabilità B (±6
per canale) finché non arrivano PNG a scala 1.

Fatto finora:

- `theme.rs` con la tavolozza misurata (sfondo, corsie, pannelli, barra dei menu locali, righello,
  intestazioni traccia, inspector, schede, piano roll, tasti, LCD, meter) e `theme::mix`.
- Barra di controllo chiara (`#a6a6a6`) con testo e icone scuri, pulsanti `#9e9e9e` e hover
  `#b2b2b2`; stile scoped per i menu a comparsa della barra.
- Schede degli editor: scheda attiva azzurra `#90bbee` con bordo `#236fbd` e testo scuro
  (`piano::tab`), usata da piano roll, traccia audio, mixer, Smart Controls, partitura e step editor.
- Barre dei menu locali su `#474747` in area tracce, mixer, partitura, step editor, Smart Controls.
- Regioni: corpo nel colore pieno della traccia, intestazione schiarita col bianco (0,70 / 0,78).
- Inspector: righe su `#525252`, intestazioni di sezione su `#474747` con testo `#c2c2c2` e
  triangolino, anche per «Channel strip».
- Mixer: strip `#575757` (selezionata `#757575`), slot strumento verde, slot effetti blu, slot vuoti
  e ingressi grigi, MIDI FX verde.
- Meter stereo a scala continua (verde → gialla a −9 dB → rossa in cima), non più colorato dal picco.
- Piano roll: righe `#2c2c2c`/`#222222`, tastiera `#dcdcde`/`#1c1c1e`, colori velocity di R-001.
- **Struttura della finestra riallineata a Logic (§7)** (13/11):
  - Libreria `default_size(233)` (Logic 0–233) e Inspector `default_size(135)` (Logic 234–368,
    cioè 134 pt): prima l'inspector era largo 249 pt, che spostava l'area tracce da x≈370 a x≈480.
  - Intestazioni traccia larghe 185 pt di default (Logic 370–555): `HeaderConfig::default().width`
    e `timeline::HEADER_W`.
  - Schede dell'editor **centrate su una riga propria**, con la barra dei menu locali sotto
    (`piano::show`, `mixer::show`, `ate::editor`): prima schede e menu stavano appiccicati a sinistra
    in un'unica riga.
  - Altezza traccia `track_height` 56 → 36 pt (Logic 110–146 ≈ 36), tastiera del piano roll
    `KEYS_W` 64 → 30 (Logic 503–530 ≈ 27), inspector locale del piano roll `INSP_W` 204 → 130
    (Logic 370–500 ≈ 130), barra di controllo con margine 6 → 2 e pulsanti 26 → 24 pt.
  - LCD della barra di controllo 34 → 26 pt con tipografia ridotta (grande 30 → 22, normale
    22 → 16, modo personalizzato 13 → 11 pt): la barra scende da ≈ 44 a ≈ 34 pt.
  - Barra menu locali area tracce `TOOLBAR_H` 28 → 22, righello `RULER_H` 34 → 24 (`CYCLE_H`
    13 → 10) con numeri delle battute 11 → 9,5 pt.
  - Mixer: strip `STRIP_W` 86 → 68 pt, pulsanti `widgets::toggle_letter` 20×18 → 12×15,
    fader 28 → 24 pt, manopole Pan/Rev/Chor 30 → 26 (invio 17), mini-EQ 26 → 22, etichette del
    nome 20 → 18 pt.
  - **Mixer — colonna etichette condivisa**: realizzata generalizzando `align_fader` a una quota
    per sezione. `mixer.rs` definisce 13 sezioni (`SEC_SETTING … SEC_PAN`, `SEC_COUNT`) e la
    tabella `SEC_LABELS`; ogni strip chiama `sec_mark(app, ui, sec)` a inizio sezione e tutte si
    allineano alla quota massima (`app.mixer_sec_align` / `app.mixer_sec_next`, convergenza in
    1–3 fotogrammi). `label_column` disegna le etichette a sinistra delle strip alla stessa quota
    (larghezza `LABEL_W = 68`); la colonna si toglie con Mixer ▸ Vista ▸ Nascondi legenda. Resta
    da rifinire solo lo scorrimento (oggi la colonna scorre con le strip invece di restare fissa).
    Dettagli in §9 dell'audit.

- **Audit di parità P-001…P-007** (13–14/11, dettagli in `audit/LOGIC_PRO_VERIFICATION_REPORT.md`
  sessione 8): mandata nuova a −∞; impostazioni delle superfici di controllo collegate (2 disattivate);
  «Includi passaggi di annullamento dei plugin…» nel menu preset; catalogo comandi con i 2176 nomi IT di
  Logic; etichette e `tx()` riallineati con confronto automatico; menu Impostazione del channel strip,
  menu Gruppo, finestra Gruppi e «Nessuna uscita» in Crea nuova traccia. Test: `verifica_fase_27`
  (motore e app) e `kcatalog`.

- **Seguito (14/11)**: proprietà dei Gruppi tutte collegate; «Articolazione» nel menu Vista dei
  plug-in; B-063, B-064, B-067, B-068 corretti (legge pan di default «−3 dB con compensazione», Pan
  stereo); Inspector compatto con etichette a destra; inspector locale del piano roll affiancato
  alla tastiera (non più sovrapposto); slider Volume master nella barra di controllo. Colori nuovi
  come token in `theme.rs`, palette di Logic.

- **Chiusura residui (14/11)**: formato Dual mono degli slot (due istanze per slot, sottomenu
  Stereo / Dual mono); Panning binaurale per canale (`engine/src/binpan.rs`, stesso modello del
  renderer binaurale degli oggetti; piano con puck e finestra Angolo/Elevazione/Distanza/Spread);
  colonna delle etichette del mixer fissa durante lo scorrimento orizzontale. I nomi delle note
  restano «C2» come in Logic italiano.

- **Binaural Panner completo e Dual mono verificato (14/11, seguito)**:
  - Motore `engine/src/binpan.rs` con tutti i parametri del manuale (*Work in the Binaural Panner
    window*): modo **Planare/Sferico**, **Offset verticale**, **Quantità** e **Direzione
    inclinazione**, **Size** (raggio in metri, default 1,50 m), **Doppler** (ritardo di propagazione
    d/c interpolato: l'intonazione cambia quando la sorgente si muove), **Spread** (stereo),
    **Compensazione campo diffuso**; in più l'ombra sugli acuti per le sorgenti dietro la testa
    (metà inferiore del piano).
  - Finestra (`mixer::binaural_window`): piano con il puck di direzione e, sui canali stereo, i
    puck **L** e **R** trascinabili (Spread e raggio); campi informativi Angolo/Elevazione/Distanza;
    pulsanti Planare/Sferico; **immagine del modo** disegnata dalla geometria reale (bordo del piano
    o sfera, sorgenti, punto verde della posizione d'ascolto), trascinabile in Planare per
    l'inclinazione (Alt+trascina: offset verticale); i tre campi del Planare compaiono solo in quel
    modo; Size con Alt+clic al default; Doppler; Parametri estesi.
  - Test a misura: `binpan::tests` (12: lato, Size, raggio, Spread, Sferico, offset e inclinazione
    su geometria e audio, Doppler come ritardo e come intonazione −10 %, dietro/davanti, campo
    diffuso), `mixer::tests::binaural_puck` e `binaural_immagine_del_modo`,
    `verifica_fase_27::panning_binaurale_nel_rendering`.
  - Slot **Dual mono**: letture dal vivo di entrambe le istanze (banco `TI_DUAL_R`, selettore L/R
    nella finestra dell'effetto), test `dual_mono_letture_di_entrambe_le_istanze`; sottomenu
    **Stereo / Dual mono** anche dall'Inspector (`mixer::format_item`), test
    `mixer::tests::sottomenu_dei_formati` (clic simulati in egui).
- **Interfacce dei plug-in** (`app/src/plugui/`, stato in `PLUGIN_UI.md`, 15/11): Arpeggiator
  disegnato su s4_156–159 e Compressor su s4_021, verificati a schermo accanto a Logic; tutti i
  controlli agiscono sui parametri reali. Gli altri plug-in restano con l'interfaccia generica,
  «in attesa dell'audit».

Da fare: nomi EN dei comandi aggiunti; finestra Binaural Panner non ancora provata a schermo (il
modificatore Alt per l'offset verticale sull'immagine del modo è una scelta di Sonora: il manuale
non dice come si distinguono i due trascinamenti); letture Dual mono dell'istanza destra solo per
le prime 64 tracce;
raggi, spessori e corpi del testo misurati; stati hover/focus di ogni controllo; finestre
staccate e dialoghi; rifinitura di fader e manopole; verifica a schermo (nessuna prova `T-xxx`
eseguita, quindi niente è ancora `VERIFIED`).

**Fase 28 — Rifinitura finale**: prestazioni, stabilità, installazione, prove con interfacce audio e plug-in reali,
traduzione completa italiano/inglese

### Limiti ⏳ — cosa si può recuperare su Windows

Nessuna di queste voci dipende da macOS in sé: dove serviva hardware Apple si può usare un equivalente Windows, dove
serve un codec o un formato proprietario no. Stato di fattibilità:

| Limite (fase) | Su Windows |
|---|---|
| Comandi legacy e grafica del pulsante Formato (17) | Sì per interfaccia e scorciatoia; i progetti Logic 8–9 no (formato Apple non documentato) |
| Effetti interni multi-mono, Remix FX, Space Designer, Delay Designer, Quantec, MultiMeter surround (17) | Sì: è lavoro di motore nelle Fasi 23–24; il multi-mono interno va esteso da `SurFx::Multi` |
| File multicanale, DD+/AC-4, altoparlanti integrati, head tracking, QTA (17) | Multicanale sì (symphonia legge i canali, `AudioData` li taglia a 2); DD+/AC-4 e QTA no (codec proprietari); head tracking sì con TrackIR/OpenTrack o webcam + HRTF libera (MIT KEMAR); altoparlanti integrati no (è il renderer di macOS) |
| Verifica a runtime di Media Foundation (18) | Sì, adesso: la build nativa Windows compila già `moviedec.rs`; manca solo la prova con un filmato |
| Ableton Link, Unitor, MMC, verifica con dispositivi MIDI reali (19) | Link sì (protocollo aperto, UDP multicast); MMC e Locate sì (SysEx); verifica sì anche con porte virtuali (loopMIDI); Unitor no (serve l'hardware) |
| `cargo check --target x86_64-pc-windows-gnu -Zbuild-std` (18) | Superata: si compila nativamente con la toolchain GNU |
| «Solo salvate» della Fase 19 (MIDI 2.0, automazione al campione, Quick Swipe, CC7/10, divisione della partitura…) | Sì, è tutto software; MIDI 2.0 via Windows MIDI Services. Force Touch, Touch Bar e Privacy no (hardware/OS Apple) |
| Game controller e profili dei produttori (20) | XInput già attivo; display e RGB di Launchkey MK4/APC sì, ma servono i controller fisici per la verifica |
| Un progetto in memoria, anticipo dei controller, strip senza traccia (21) | Sì, software; il multi-documento è il cambiamento più grosso |
| Sidechain esterno, istanze multicanale, Match EQ per canale, meter multicanale (22) | Sì, software: routing della chiave, una istanza per canale, curva L/R, meter per canale |

Restano davvero fuori portata solo quattro cose: **Touch Bar / Force Touch**, il **renderer per gli altoparlanti integrati**
di macOS, i **codec Dolby Digital Plus / AC-4** e i **progetti Logic 8–9**.

### Extra — Strumenti e contenuti sonori (dopo le parti A–C)

Si suona con i VST fino a qui. I campioni di Apple non si possono usare: gli strumenti avranno modelli fisici o campioni originali.

- **Extra 1 — Campionatori e batterie**: Sampler, Quick Sampler, Auto Sampler, Drum Machine Designer, Drum Synth, Ultrabeat
  (Instruments 9–16, 191–208, 375–463, 573–638; Effects 355–358)
- **Extra 2 — Alchemy e Sample Alchemy** (Instruments 17–183, 350–374)
- **Extra 3 — Synth**: ES1, ES2, EFM1, ES E, ES M, ES P, Retro Synth, EVOC 20 PolySynth, Sculpture (Instruments 209–550)
- **Extra 4 — Strumenti vintage e da studio**: Vintage B3, Clav, Electric Piano, Mellotron, Studio Piano/Bass/Horns/Strings,
  Drum Kit Designer, strumenti legacy (Instruments 184–190, 551–572, 643–721)
- **Extra 5 — Contenuti di Sonora**: patch e preset di fabbrica per Libreria e Smart Controls, loop, kit per i Session Player,
  risposte all'impulso per Space Designer, gestore dei pacchetti di suoni (equivalente della Sound Library)
- **Extra 6 — Controllo remoto**: app di controllo remoto da tablet/telefono (equivalente di Logic Remote, guida Logic Remote 98); la Touch Bar non esiste su Windows
