# Sonora

DAW (workstation audio digitale) originale per Windows, scritta in Rust.
Interfaccia scura in stile DAW classico: trasporto con display LCD, tracce con
timeline, piano roll, mixer e inspector laterale.

Nessun codice, grafica, nome o suono di altri prodotti: synth, drum machine ed
effetti sono generati interamente dal codice di questo progetto.

## Avvio

`Sonora.exe` non richiede installazione: basta fare doppio clic.
Puoi anche aprire un progetto da riga di comando: `Sonora.exe mio_brano.sonora`.

## Novità della versione 0.16 (Fasi 8–16, riviste)

- **Session Player** come regione su tracce con strumento normale (anche VST), stili con groove propri, accordi completi,
  rigenerazione automatica
- **Live Loops** che suonano: celle con contenuto proprio, avvio e arresto quantizzati, scene
- **Step Sequencer**: le regioni Motivo suonano con tutte le opzioni di riga
- **Partitura** riscritta: notazione corretta (gradi, alterazioni, armatura, pause, travature, legature), viste Lineare,
  Pagina e Lead Sheet, modifica con mouse e Part Box, stampa e MusicXML reali
- **Automazione di regione**, etichette I/O, formato d'ingresso, mappatura dei battiti, editor Ritmo smart modificabile
- **Bounce dell'uscita stereo** con dither e più formati, esportazione FCPXML, importazione MusicXML

## Novità della versione 0.14.1 (verifica sul Logic Pro 12.3 reale)

Correzioni ricavate dall'esplorazione di Logic Pro 12.3 su Mac (menu, finestre e comportamenti letti dal vivo).

- **Finestra di avvio** come quella di Logic: icona, nome, versione, riga di stato che dice cosa sta caricando
  (impostazioni, progetto, dispositivo audio, porte MIDI, plug-in) e copyright; si chiude quando compare "Scegli un
  progetto" o la finestra principale. Lo stesso riquadro è "Sonora ▸ Informazioni su Sonora".
- **Barra dei menu principale** con la struttura di Logic 12.3: Sonora · File · Modifica · Traccia · Navigazione ·
  Registra · Mix · Vista · Finestra · 1 (screenset) · Aiuto. Nessun menu Funzioni principale; Modifica contiene solo
  annulla, appunti e Seleziona tutto. Nuove voci: Impostazioni ▸ (Generali, Audio, Registrazione, MIDI, Gestore plugin,
  Ripristina tutte le impostazioni…), Chiudi, Ripristina a, Esporta alternativa come progetto, Impostazioni progetto
  nell'ordine di Logic (con Ritmo smart e Metronomo), Importa ed Esporta con tutte le voci di Logic, Tutte le tracce MIDI
  come file MIDI, Nuova traccia MIDI esterno, Tracce globali ▸ nel menu Traccia (con Configura tracce globali Alt+G,
  traccia globale singola, Ctrl+Shift+A/K/T), Mostra Tracce alternative, Ordina per Data di creazione, Vai a ▸,
  Scorri fino alla selezione, Numero di marcatore, Crea marcatore arrotondato alla misura e senza arrotondamento,
  menu Mix completo (automazione, gruppi, Misurazione pre-fader, Cerca e aggiungi plugin), Mostra Barra di controllo,
  Personalizza barra strumenti, tutto schermo, Mostra tastiera/tastiera musicale/inserimento step, finestra MIDI.
- **Menu locali dell'area tracce** Modifica ⌄ · Funzioni ⌄ · Vista ⌄ con tutti i sottomenu di Logic (Seleziona,
  Seleziona tracce, Ripeti, Lunghezza, Suddividi, Esegui bounce o unisci, Sposta, Taglia ai transienti e alle regioni,
  Converti, Allungamento tempo, Elimina/Separa eventi MIDI, Taglia/Inserisci tempo, Ritmo, Rimuovi dissolvenze,
  Parametri regione MIDI, Alias, Cartella), Vista con righello secondario, griglia, linee dei marcatori, accordi e date
  di creazione/modifica delle regioni. Nuovo **menu contestuale delle regioni** con la struttura di Logic (Modifica,
  Seleziona, Riproduzione, Quantizza, Cartella, Nome e colore, Sposta, Taglia, Suddividi, Converti, Accordi con
  Analizza armatura, Elaborazione, Automazione, Ritmo, Esporta).
- **Barra di controllo**: misuratore di uscita di default, nomi di Logic (Precount, Clic metronomo,
  Indietro/Indietro veloce…), nuovi pulsanti Sincronizza, Monitoraggio software, Monitoraggio ingresso automatico,
  Misurazione pre-fader, localizzatori del punch alla testina e localizzatori numerici; LCD Personalizzato con
  posizioni, localizzatori, frequenza/buffer, Varispeed, ritmo, metro, armatura/fine progetto, attività MIDI e
  indicatore CPU.
- **Allinea**: regioni Flex al tempo forte, composizione rapida con scorrimento, passaggio dallo zero (Ctrl+Alt+O).
- **Mixer**: viste Singolo/Tracce/Tutto, filtri Bus/Ingresso/Uscita/Master-VCA/MIDI, menu Modifica/Opzioni/Vista,
  canale **Master** con Mute e Dim, Stereo Out con Bnc e M, canali Preview e Click nella vista Tutto, channel strip
  MIDI con Rev, Chor e volume 0–127, menu Mandate (Cerca, Post panning, Post fader, Pre fader, Bus ▸ a gruppi di 32)
  e Uscita (Cerca, Uscita stereo, Nessuna uscita, Uscita ▸, Bus ▸).
- **Inspector traccia**: Icona, Tipo di regione di default, Ingresso MIDI interno (funzionante), Stile pentagramma,
  Riferimento Q, "Tutto", "Pre-fader"; volume e pan restano nel channel strip.
- **Tracce e progetti**: le tracce nuove vanno sotto quella selezionata e prendono il nome della patch; una traccia
  audio vuota prende il nome del file trascinato; File ▸ Nuovo chiede "Desideri salvare…" (Salva/Non salvare/Annulla);
  Annulla in "Crea nuova traccia" su un progetto vuoto torna a "Scegli un progetto"; Crea regione MIDI dal punto
  cliccato, lunga una misura.
- **Flex**: attivandolo compare "Analizzo i transienti…" (annullabile con Esc o Ctrl+.), poi la modalità viene scelta
  da sola ("Polifonico (automatico)"), la Modalità congelamento passa a "Solo sorgente" e la regione diventa più scura.
- **Piano roll**: colori velocity di default, inspector locale (Quantizza tempo con Potenza e Swing, Quantizza scala,
  Velocity 80 per le note nuove), 13 strumenti (nuovi Dito, Muto, Quantizza, Zoom, Pennello), note mute, menu locali
  Modifica/Funzioni/Vista e menu contestuale della nota come in Logic, schede Piano roll · Partitura · Ritmo smart.
- **Editor file audio**: menu File audio (backup, salva copia/selezione, rileva transienti), Funzioni (normalizza,
  guadagno, dissolvenze, silenzia, inverti fase/retrogrado, taglia, rimuovi DC offset, regola ritmo, cerca picco e
  silenzio), Vista (unità del righello, modalità transienti, ampiezza).
- **Metronomo e registrazione**: default di Logic (modalità semplice, clic polifonici, note e velocity, colora
  registrazioni spento, riduzione dati MIDI e cancella duplicati attivi).
- **Lingua**: nomi italiani e inglesi allineati a Logic 12.3 ("Ritmo" per i BPM, "misura", "Metro"…).

## Novità della versione 0.14 (Fase 7 completata: arrangiamento, editor audio, Flex e Varispeed)

- **Area tracce e menu Modifica/Funzioni**: selezioni (tutti i successivi, stesso colore, uguali, simili, prima/ultima),
  sposta al cursore, nudge con tutti i valori, slip, rotazione, shuffle, taglia/copia/inserisci sezione, inserisci
  silenzio, ripeti sezione, rimuovi sovrapposizioni, ritaglia alla successiva, riempi/dividi ai locatori, separa per
  altezza, unisci per traccia, cambia/raddoppia/dimezza durata, ripeti più volte, alias MIDI, normalizza guadagno,
  rimuovi silenzio (Strip Silence), righello del riquadro, zoom automatico, aggancio agli zero.
- **Parametri della regione** come nell'Inspector di Logic: quantizzazione classica/Smart con swing, terzine e
  valori misti, Q-Swing, Q-Strength, Q-Range, Q-Flam, Q-Velocity, Q-Length, ritardo, dinamica, gate, Clip Length.
- **Accordi**: traccia Accordi con gruppi, loop, progressioni, trasposizione, analisi della tonalità; accordi nelle
  regioni MIDI e audio (Chord ID); finestra Modifica accordo con Scala e Tab per creare l'accordo alla battuta
  successiva (se non lo cambi, l'accordo precedente si allunga, come nel manuale).
- **Dissolvenze**: curve, tipi Out/X/EqP/X S centrati sulla giunzione, Accelera/Rallenta, strumento Dissolvenza,
  menu contestuale dell'area di dissolvenza (Rimuovi dissolvenza, tipo), "Applica l'ultima dissolvenza o dissolvi la
  selezione a riquadro" con le regole del manuale (uscita, entrata o incrociata EqP sulla giunzione).
- **Cartelle**: Funzioni > Cartella > Impacchetta / Spacchetta in nuove tracce / in tracce esistenti; doppio clic per
  entrare, pulsante Livello di visualizzazione o doppio clic sullo sfondo per uscire; titolo "Progetto: Cartella";
  regioni trascinate sopra una cartella vi entrano; cartelle annidate. Il contenuto suona attraverso i canali delle
  tracce di origine.
- **Groove template**: Quantizza > Crea template groove (da regioni MIDI o dai transienti audio), groove in fondo al
  menu Quantizza, Rimuovi template groove dall'elenco; Q-Velocity e Q-Length seguono il groove.
- **Flex**: pulsante Mostra Flex (Ctrl+F), Flex per traccia nell'intestazione e nell'Inspector, modalità Flex Pitch,
  Monofonico, Slicing, Ritmico, Polifonico, Velocità (FX), Tempophone (FX) e Automatico, con i loro parametri
  (Riempi spazi, Decadimento, Lunghezza fetta, Lunghezza/Spostamento loop, Percussivo, Complesso, Dimensione grani,
  Formant Track/Shift, Formanti). Marcatori Flex come nel manuale (uno o tre marcatori, attraversamento, Alt senza
  stretch, gomma, menu Elimina/Posizione neutra, Reimposta modifiche manuali/tutte), Taglia ai transienti/marcatori
  Flex, quantizzazione audio (accende il Flex della traccia), barre Flex Pitch nell'area tracce.
- **Smart Tempo**: On, On + allinea battute, On + allinea battute e battiti (battiti rilevati conformati alla
  griglia), Tempo file.
- **Editor Traccia audio** rifatto: schede Traccia e File, tutta la traccia su una griglia con righello, zoom
  orizzontale e della forma d'onda, strumenti, sposta (la parte coperta di un'altra regione viene tagliata), copia con
  Alt, ritaglio dagli angoli inferiori, riquadro nella metà inferiore, Forbici, Unisci, Mute, Solo, Zoom,
  Dissolvenza, automazione (A). Flex Pitch: note con i sei hotspot, sposta/ridimensiona/taglia/unisci note,
  strumenti Vibrato e Volume, Quantizzazione tempo con Intensità, Correzione intonazione con scala, Guadagno,
  "Crea traccia MIDI dai dati Flex Pitch".
- **Varispeed**: nell'LCD personalizzato (Personalizza barra di controllo > Personalizzato > Varispeed): attivo/
  disattivo, Solo velocità / Varispeed / Varispeed e MIDI, unità %, bpm, semitoni, Hz, da −50 % a +100 %.

Correzioni:
- **Metronomo**: da spento l'icona è bianca come gli altri pulsanti.
- **Scegli un progetto**: la barra del titolo dice "Sonora"; "Scegli un progetto" è in alto al centro.
- **Ridimensionamento della finestra**: su Windows il disegno usa ora OpenGL, che segue il ridimensionamento senza
  bande nere; la barra di controllo nasconde gli elementi che non ci stanno invece di sovrapporli; la barra di stato
  tronca il messaggio. Se Sonora si chiudesse all'improvviso, il dettaglio è in `%APPDATA%\Sonora\crash.log`
  (con `SONORA_RENDERER=wgpu` si torna al renderer precedente).

## Novità della versione 0.13.1 (correzioni)

- **Metronomo**: non smetteva di suonare a misura 3 battito 3. Un colpo che cadeva esattamente sul confine tra due
  blocchi audio veniva perso; ora suona sempre.
- **Registrazione ritmo libera**: funziona anche sulle tracce MIDI (strumento software o MIDI esterno), come in
  Logic; alla fine la finestra stima il tempo anche dalle note suonate.
- **Bounce delle regioni in place**: il default è "Nuova traccia" e "Traccia selezionata" si può scegliere solo con
  una traccia audio selezionata. Prima il bounce finiva sulla traccia MIDI di partenza, che non suona regioni audio.
- **Scegli un progetto**: occupa tutta la finestra (non è più un riquadro dentro la finestra) e i Dettagli sono in
  basso e si aprono verso l'alto, come in Logic.
- **Piano roll**: ogni nota mostra la riga della velocity (più è lunga, più la nota è forte), come in Logic.
- **Barra di controllo**: tolto il pallino rosso dalla Libreria (in Logic segnala solo contenuti nuovi), icona
  dell'Accordatore a diapason come in Logic, la Barra strumenti mostra la freccia verso il basso da chiusa e verso
  l'alto da aperta; lo stesso per il pulsante Tracce globali. Il Conteggio è spento nei progetti nuovi.

## Novità della versione 0.13 (Fase 6 completata: registrazione, loop e file)

- **Barra di controllo di Logic 12**: Interrompi, Riproduci, Registra, Registrazione ritmo libero, Acquisizione
  flashback, Ciclo, LCD, Sostituisci, Accordatore, Solo, Conteggio, Metronomo e volume generale; clic destro >
  *Personalizza barra di controllo* con le sezioni di Logic (Vista, Trasporto, Schermo LCD, Modalità e funzioni).
- **Menu Registra come in Logic 12**: Conteggio, Impostazioni Metronomo…, Usa griglia musicale, Consenti punch rapido,
  Monitoraggio ingresso automatico, Modalità di monitoraggio a bassa latenza, Opzioni pulsante Registra,
  Registrazioni MIDI e audio sovrapposte (ciclo attivo e non attivo), Impostazioni Registrazione…
- **Registrazione**: punch al volo e Punch rapido, Autopunch (anche dalla selezione a cornice), Sostituisci,
  multitraccia, take a strati, *Scarta registrazione e torna all'ultima posizione* (Ctrl+.), formati AIFF, WAVE (BWF)
  e CAF a 16, 24 o 32 bit float, conteggio a battute o battiti e pre-roll.
- **Acquisizione flashback** (Shift+R) anche a trasporto fermo e per l'audio; **Registrazione ritmo libero**
  (Ctrl+Maiusc+Alt+R) che ricava il tempo da ciò che suoni.
- **Metronomo** completo (Impostazioni progetto > Metronomo): clic su misura, gruppi, battiti e divisioni, polifonico,
  tono e volume, clic MIDI verso una porta esterna.
- **Comping completo**: corsie delle take sotto la cartella, Quick Swipe (Alt+Maiusc+Q), buchi con Maiusc, bordi e
  sezioni trascinabili, comp con nome, menu della cartella take con tutte le voci di Logic (Appiattisci, Appiattisci e
  unisci, Esporta, Spacchetta, Impacchetta, Taglia e Ritaglia ai bordi del comp…).
- **Browser Loop** (O): vista a pulsanti e a colonne, filtri per genere, strumento e descrittori, preferiti, scala,
  ricerca, anteprima a tempo e in tonalità, famiglie, *File > Esporta > Aggiungi alla libreria dei loop*, cartelle di
  loop senza tag. Funziona con i tuoi loop; i loop di Sonora arriveranno con la parte Extra.
- **Browser Audio del progetto** (Ctrl+8) e **Tutti i file**: regioni e file del progetto (i non usati in rosso),
  menu Modifica/File audio/Vista, Computer/Home/Progetto, percorso, vista elenco e colonne, ricerca con condizioni,
  segnalibri.
- **Importazione da Logic Pro** (*File > Importa*): AAF, Final Cut Pro XML (FCPXML e XML di Final Cut Pro 7), file MIDI,
  più file audio come tracce e lettura di base dei progetti `.logicx` (tempo, metro, tonalità, frequenza e file audio
  della cartella Media posizionati con il riferimento temporale BWF). La disposizione delle regioni dentro un `.logicx`
  non è documentata: per portare l'arrangiamento esporta da Logic come AAF o Final Cut Pro XML.
- **Tracce MIDI esterne** (Crea nuova traccia > MIDI esterno, Ctrl+Alt+X): porta e canale di destinazione, canali
  crescenti, programma, banco, volume e pan; con *Usa plugin strumento esterno* il suono torna da un ingresso audio.
  Per mandare il MIDI a un altro programma su Windows serve una porta virtuale (per esempio loopMIDI).
- **Inspector della regione mobile** (Alt+Maiusc+R), **articolazioni nel piano roll** (menu Articolazione, menu
  contestuale, Vista > Imposta colore nota: per colore regione, velocity, canale MIDI o articolazione) e **unione
  delle patch** della Libreria (menu Azione > Abilita unione patch).
- **Tastiera su schermo** (Ctrl+Maiusc+K), tastiera per l'**inserimento a passi** (Ctrl+Maiusc+Alt+K), **Accordatore**,
  **Modo Solo**, **Ripeti nota**, **Cancellazione puntuale**.

## Novità della versione 0.12.1 (correzioni)

- Zoom verticale: intestazione e corsia della traccia ora hanno sempre la stessa altezza.
- Piano roll: la tastiera è disegnata come un pianoforte (tasti neri corti sopra i bianchi), come in Logic.
- Loop: il puntatore Loop compare solo nell'angolo in alto a destra della regione; una volta creato, il loop si
  allunga o si accorcia dalla fine dell'ultima ripetizione. Come in Logic regione e ripetizioni formano un unico
  riquadro dello stesso colore, con il contenuto ripetuto più trasparente e le tacche a ogni ripetizione.
- Loop: spostando una regione in loop le ripetizioni la seguono (prima venivano tagliate e poi ricomparivano).
- Forbici su un loop: come in Logic le ripetizioni diventano regioni vere e si taglia nel punto scelto, senza
  cambiare il suono (anche cliccando sulle ripetizioni).
- Ripristinati i pulsanti di navigazione della barra di controllo e i cursori di zoom dell'area tracce.
- Aiuto rapido a fumetti: i consigli compaiono solo con il puntatore sul pulsante ? e i fumetti non si sovrappongono.

## Novità della versione 0.12 (Fase 5 completata: basi, progetti e tracce)

Tutto quanto fatto finora è stato ricontrollato sul manuale di Logic Pro 12.3, sulle guide Apple e sulle
schermate di riferimento, e corretto dove funzionava in modo diverso.

- **Avvio come in Logic**: compare solo "Scegli un progetto"; dopo la scelta si apre la finestra principale con
  **Crea nuova traccia** (schede MIDI, Motivo, Session Player e Audio con i Dettagli di ogni tipo).
- **Allinea** (Snap): pulsante On/Off (Ctrl+G), Smart che si adatta allo zoom, Misura, Battito, Divisione, Tick,
  Fotogrammi, Quarti di fotogramma, Campioni, valore assoluto o relativo, guide di allineamento.
  Tieni premuto **Ctrl+Alt** (Control di Logic) per passi più fini o **Ctrl+Alt+Shift** per i singoli tick.
  Il piano roll ha il suo Allinea con i valori di nota. Con Allinea spento lo spostamento è libero.
- **Trascina**: Sovrapposizione, Nessuna sovrapposizione, Dissolvenza incrociata, Ridistribuzione D/S.
- **Forbici** come in Logic: tieni premuto, scorri (il fumetto mostra il punto) e rilascia per tagliare; con Alt
  la regione viene divisa in parti uguali.
- **Piano roll**: fumetto con posizione e tono mentre sposti le note, tono e velocity al clic; menu strumento
  clic sinistro e Ctrl+clic; il Do centrale è C3 come in Logic.
- **Loop**: le ripetizioni mostrano note e forma d'onda.
- **Aiuto rapido** (pulsante ? o Shift+?): nell'inspector, in una finestra o a fumetti con i consigli sulle aree.
- **Barra di controllo**: Interrompi, Riproduci e Registra con i menu delle opzioni di Logic (clic destro),
  Ciclo con Salta ciclo e Imposta localizzatori automaticamente, LCD con tutti i modi (menu ⌄).
- **Barra strumenti**, menu contestuali dell'area tracce e delle intestazioni, menu Vista e Aiuto come in Logic,
  nomi italiani di Logic in menu, inspector e tracce globali.
- Impostazioni progetto: Divisione, Sincronizzazione (frequenza fotogrammi), Smart Tempo.

## Novità della versione 0.11 (Fase 5 in corso: basi, progetti e tracce)

- **Progetti come in Logic**: Project Chooser con modelli e tap tempo, **alternative** del progetto, **backup**
  automatici (ultimi 10) con *Revert to*, **autosave** con recupero dopo un crash, *Save a Copy*, *Save As Template*,
  pulizia e consolidamento dei file, impostazioni e informazioni del progetto, importazione di tracce
  (contenuto, plug-in, mandate, I/O, automazione, note) da altri progetti.
- **Tracce**: intestazioni configurabili (on/off, M/S/R/I, freeze, protezione, volume, pan, numeri, icone…),
  24 icone originali, riordino trascinando, nascondi tracce (H), tracce disattivate, tracce che condividono lo
  stesso channel strip, menu Traccia completo (ordina, rinomina in serie, cerca, elimina inutilizzate…).
- **Inspector della traccia**: ingresso MIDI per porta e canale, canale MIDI di uscita, Transpose, Velocity,
  limiti di tasti e velocity, Delay in tick o ms, No Transpose, No Reset, Freeze Mode.
- **Strumenti**: tutti quelli di Logic nell'ordine del suo menu (anche Automation Select/Curve con curve e
  gradini, Gain, Slip, Rotate, Flex), strumento Comando-clic e del tasto destro configurabili.
- **Traccia Groove**, **Articulation Set** (articolazioni, key switch, uscite su canale/nota/CC/Program),
  **chase delle note**, **Skip Cycle**, **Scroll in Play**, **Panic**.
- **Elaborazione basata sulla selezione** con set A/B, anteprima e *applica di nuovo*.
- **Bounce e esportazione**: Bounce in Place di tracce e regioni, esportazione di tracce e regioni come file audio
  (WAV 16/24/32 bit float, AIFF), nomi a modello, normalizzazione, code; importazione ed esportazione di file MIDI.
- **Finestre**: liste Event, Marker, Tempo e Signature, Note Pad, Undo History, Go to Position, display giganti,
  Impostazioni > Generali (modifica, strumenti, catch, passi di annullamento).

## Novità della versione 0.10 (Fase 4 completata: Mix)

- **Mixer come in Logic**: ogni channel strip ha, dall'alto, l'anteprima dell'EQ, gli slot **MIDI FX**, lo
  strumento o l'ingresso, gli slot **Audio FX**, le **mandate** (con manopola del livello), l'**uscita**, il
  **gruppo**, il **VCA**, il **modo di automazione**, il pan, il fader con meter e i pulsanti R/I/M/S.
  Viste **Singolo / Tracce / Tutti** e filtri Audio, Strumenti, Aux, VCA. Effetti anche sullo **Stereo Out**.
- **Bus e canali aux**: scegliendo un bus in una mandata (o nell'uscita) Sonora crea il canale aux, come Logic.
  Mandate **pre o post fader**, attivabili/disattivabili; **sottogruppi** mandando l'uscita di più tracce su un
  bus. *Opzioni → Nuovo channel strip aux*. Un aux si può portare nell'area delle tracce (*Crea traccia*).
- **VCA**: *Opzioni → Nuovo VCA* o dallo slot VCA del canale; il fader VCA regola volume e mute dei canali
  assegnati senza spostare i loro fader.
- **Gruppi**: dallo slot Gruppo o *Opzioni → Nuovo gruppo…*; nelle impostazioni si scelgono le proprietà
  collegate (volume e pan in modo relativo, mute, solo, abilitazione alla registrazione, selezione, mandate,
  modo di automazione).
- **Solo intelligente**: mettendo in solo una traccia si sentono anche gli aux che ricevono il suo audio; mettendo
  in solo un aux si sentono le sue sorgenti.
- **Automazione** (tasto **A**): ogni traccia mostra la curva del parametro scelto (volume, pan, mute, mandate,
  parametri dello strumento di Sonora, EQ/compressore/riverbero e **qualsiasi parametro dei plug-in**).
  Clic per aggiungere un punto, trascina per spostare (anche più punti selezionati), trascina sul vuoto per
  selezionare, doppio clic o Canc per eliminare, Ctrl per agganciare alla griglia, menu con *Semplifica*.
  Modi **Off, Read, Touch, Latch, Write** come in Logic: in Touch si scrive mentre si muove un controllo e al
  rilascio si torna alla curva in 200 ms; in Latch si continua fino allo stop; Write riscrive dal cursore.
  Si registra muovendo fader, manopole, Smart Controls o i controlli nelle **interfacce dei plug-in**.
- **Smart Controls** (tasto **B**): otto manopole collegate automaticamente ai parametri principali (strumento
  di Sonora, primi parametri del plug-in, EQ) oppure assegnate a mano con *Assegna*.
- **Effetti MIDI** (slot MIDI FX): Arpeggiator (modi, velocità, ottave, durata, latch), Chord Trigger,
  Modifier, Note Repeater, Randomizer, Transposer, Velocity Processor.
- **Strumenti multi-uscita** (Kontakt e simili): il pulsante **+** sotto lo slot dello strumento crea un canale aux
  per le uscite 3-4, 5-6… come in Logic.
- **Compensazione della latenza dei plug-in**: tutte le tracce restano allineate anche con plug-in che
  introducono ritardo (limitatori a look-ahead, convoluzioni…).
- **Plug-in VST2 e CLAP** oltre ai VST3: la scansione cerca nelle cartelle standard di tutti e tre i formati
  (*Mix → Gestione plug-in → Cerca plug-in*). Nei menu i VST2 e i CLAP hanno il formato tra parentesi.
- **Correzioni**: lo strumento Solo fa suonare solo la regione tenuta premuta; spostando in avanti l'inizio di una
  regione MIDI le note restano nascoste invece di essere cancellate (tornano spostando il bordo indietro).
- Nell'inspector in fondo ci sono i due channel strip della traccia e della sua uscita, come in Logic.
- **Esportazione**: *File → Esporta → Traccia come file audio* (Ctrl+E, anche dal clic destro sull'intestazione)
  e *Tutte le tracce come file audio* (Ctrl+Maiusc+E) per portare il multitraccia in un altro programma: un WAV
  per traccia, tutti lunghi quanto il progetto e allineati dall'inizio, con gli effetti e le mandate della traccia.
  Il mix completo resta *File → Bounce progetto* (Ctrl+B).
- **Puntatore Loop**: nell'angolo in alto a destra di una regione il puntatore diventa quello del loop (con il
  simbolo accanto) e trascinando si crea il loop, come in Logic.
- **Colori della velocity** nel piano roll come in Logic: dal viola/blu (bassa) al verde, giallo, arancio e rosso (127).

## Novità della versione 0.9 (revisione 1:1 con Logic prima della Fase 4)

- **Comandi da tastiera di Logic**: le scorciatoie predefinite sono quelle di Logic Pro con la regola
  **Comando → Ctrl**, **Opzione → Alt**, **Control → Ctrl+Alt** (tabella sotto). Se in passato hai cambiato le
  scorciatoie, usa *Comandi da tastiera → Ripristina predefiniti* per avere quelle nuove.
- **Copia / Taglia / Incolla** (Ctrl+C / X / V) di regioni e note: si incolla al cursore sulla traccia selezionata.
  **Seleziona tutto** (Ctrl+A), **Unisci** (Ctrl+J), **Ripeti regioni** (Ctrl+R).
- **Frecce**: su/giù traccia precedente/successiva, sinistra/destra regione (o nota) precedente/successiva;
  con Alt trasponi di un semitono e sposti di 1/16; Ctrl+su/giù zoom verticale.
- **Finestra Nuove tracce** (pulsante **+**, Ctrl+Alt+N, doppio clic sotto le tracce): strumento software (Synth
  Sonora o qualsiasi VST3), audio o drum machine, numero di tracce, *Apri la Libreria*.
  **Nuova traccia con impostazioni duplicate** (Ctrl+D). **Crea stack di tracce** (Ctrl+Maiusc+D) con la stessa
  finestra di Logic (cartella o somma).
- **Rinomina**: doppio clic sul nome della traccia (o Maiusc+Invio); strumento Testo per le regioni.
- **Zone del puntatore sulle regioni come in Logic**: angolo in alto a destra = **loop** trascinabile fino a dove
  vuoi; in basso a destra = durata; in basso a sinistra = **inizio** (il contenuto resta al suo posto);
  **Alt+trascina = copia**. **Ctrl+clic** usa la Matita (strumento Comando-clic di Logic).
- **Nuovi strumenti** nel menu Strumenti (T): **Testo** (X), **Solo** (S, tieni premuto su una regione per
  ascoltarla da sola), **Dissolvenza** (A, trascina sulla metà sinistra/destra di una regione audio; doppio clic
  toglie le dissolvenze), **Selezione** (R): seleziona un intervallo su più tracce, poi Canc elimina solo quella
  parte, Ctrl+X/C copia, Ctrl+T divide ai bordi, U imposta il ciclo.
- **Piano roll**: bordo sinistro della nota = inizio, bordo destro = durata, **Alt+trascina copia**, il puntatore
  sul vuoto deseleziona (Ctrl+clic o Matita creano la nota), clic destro apre il menu (Taglia, Copia, Incolla,
  Elimina, Seleziona tutto, Seleziona note della stessa altezza, Quantizza, Legato).
- **Marker**: *Rinomina* (Maiusc+'), *Elimina* (Alt+Canc), vai al precedente/successivo (Alt+, / Alt+.).
- **U**: imposta i locatori sulle regioni selezionate (o sulla selezione) e attiva il ciclo.
- **Tracce globali**: accordi e marker con durata, ridimensionabili e senza sovrapposizioni; il punto di tempo e di
  trasposizione si aggiunge con un clic come in Logic; armature di chiave nella traccia Tempo in chiave.
- **Flex**: nella vista Flex Time i marker Flex si aggiungono con un clic (si agganciano ai transienti), si
  trascinano e si eliminano con doppio clic; modalità Flex *Monofonica*, *Polifonica*, *Slicing*, *Ritmica*,
  *Velocità*. Flex Pitch con Pitch, Drift, Vibrato, Guadagno, Formanti e *Correzione intonazione*.

## Novità della versione 0.8 (Fase 3 completata: audio e arrangiamento)

- **Browser** (tasto **F**; **O** apre i loop): *Progetto*, *Tutti i file*, *Loop*. Clic per ascoltare,
  doppio clic per importare al cursore, oppure trascina il file nell'area delle tracce. Nella scheda Loop aggiungi
  le cartelle con i tuoi loop: Sonora ne rileva il tempo e, una volta trascinati, seguono il tempo del progetto.
- **Nuovi formati**: AIFF, M4A/AAC, ALAC, CAF oltre a WAV, MP3, FLAC, OGG.
- **Flex**: nell'inspector della regione audio *Trasposizione*, *Intonazione fine*, *Durata (Flex Time)* e
  *Segui il tempo del progetto*. **Alt+trascina** il bordo destro di una regione audio per allungarla o accorciarla
  senza cambiarne l'altezza. Nell'editor in basso la vista **Flex Pitch** mostra le note cantate o suonate: trascinale
  in su o in giù (Shift: a centesimi).
- **Smart Tempo**: *Rileva tempo* nell'inspector, poi *Adatta la regione al progetto* o *Adatta il tempo del progetto*.
- **Editor File audio** (vista *File* dell'editor in basso): seleziona e applica normalizza, dissolvenze, silenzio,
  inverti, inverti fase, ±3 dB. Si lavora su una copia: Annulla torna al file originale.
- **Regioni audio**: loop, *Unisci* (crea un nuovo file), *Crea dissolvenza incrociata*, *Normalizza guadagno*.
- **Stack di tracce**: Ctrl+clic sulle intestazioni per selezionare più tracce, poi clic destro → *Crea stack di
  tracce* (cartella o somma). Il triangolo apre e chiude lo stack.
- **Alternative di traccia**, **Congela (F)** e **Bounce in place** dal clic destro sull'intestazione della traccia.
- **Traccia Accordi**: doppio clic apre l'editor dell'accordo (fondamentale, tipo, basso); un accordo dura fino al
  successivo. **Arrangiamento**: trascina il bordo destro di una sezione per cambiarne la durata.
- Tolti i testi di aiuto dalle tracce globali.

## Novità della versione 0.7

- **ASIO**: in *Sonora → Impostazioni → Audio…* scegli il driver (*Windows (WASAPI)* oppure il driver ASIO
  della tua interfaccia). Con ASIO puoi scegliere le uscite del master, usare gli ingressi del driver e aprire il
  suo pannello di controllo. Latenza minima e compensazione automatica della registrazione.
- Nel mixer il clic sullo slot *Strumento* di Synth Sonora e Drum machine apre la finestra dello strumento.

## Novità della versione 0.6 (Fase 2 completata: registrazione e tracce audio)

- **Tracce audio**: «+ Audio» sopra le tracce, oppure *Traccia → Nuova traccia audio* (Ctrl+Alt+A).
  Importa WAV, MP3, FLAC e OGG con *File → Importa → File audio…* (Ctrl+Shift+I) o **trascinando i file**
  da Esplora risorse sulla timeline. La regione mostra la forma d'onda; nell'inspector ci sono guadagno e
  dissolvenze. Le regioni audio durano un tempo fisso: se cambi il tempo restano alla stessa velocità.
- **Registrazione audio**: scegli i dispositivi in *Sonora → Impostazioni → Audio…* (anche *Registra →
  Impostazioni audio…*). Sulla traccia audio premi **R** (abilita registrazione) e scegli l'ingresso
  nell'inspector (Ingresso 1, 2… o 1-2 stereo); **I** attiva il monitoraggio dell'ingresso, che passa
  anche dagli effetti della traccia. Poi premi Registra. La latenza dei buffer viene compensata da sola;
  se serve, regola il *Ritardo di registrazione*.
- **File del progetto**: al salvataggio i file audio vengono copiati nella cartella
  «*nome progetto* - Audio Files» accanto al file `.sonora`, così il progetto si può spostare su un altro PC.
  Se un file manca, l'inspector della regione propone *Individua file…*.
- **Ciclo e cartelle take**: registrando in ciclo ogni giro diventa una take. Clic destro sulla regione →
  *Cartella take* per scegliere la take, appiattire, spacchettare su nuove tracce o eliminare la take.
  Per il MIDI puoi scegliere in *Registra → Sovrapposizione registrazione MIDI in ciclo*: crea cartelle take,
  unisci o sostituisci.
- **Comping audio**: doppio clic su una cartella take audio. Nell'editor *Traccia audio* trascina
  orizzontalmente su una take per usare quella parte (Quick Swipe Comping); clic su una take per usarla intera.
- **Cattura come registrazione** (Shift+R): se hai suonato durante la riproduzione senza registrare,
  Sonora crea la regione con ciò che hai suonato.
- **Note Repeat** (*Registra → Note Repeat*, Ctrl+Alt+R): le note tenute si ripetono a tempo (1/4…1/32, terzine).
- **Inserimento a passi**: pulsante **MIDI In** nel piano roll (Ctrl+Alt+K). A trasporto fermo ogni nota
  suonata (tastiera MIDI o tastiera musicale) entra al cursore con la durata della griglia, poi il cursore avanza.
  Gli accordi entrano insieme.
- Regioni audio sovrapposte: suona quella in primo piano, come in Logic.

## Novità della versione 0.5: italiano e inglese

- **Lingua**: menu *Sonora → Lingua → Italiano / English*. Al primo avvio Sonora usa la lingua di Windows;
  la scelta viene ricordata. Il README in inglese è `README.en.md`.
- **Menu come in Logic**: Sonora, File, Modifica, Traccia, Naviga, Registra, Mix, Vista, Finestra, Aiuto.
  Accanto alle voci di menu compare la scorciatoia da tastiera attuale.
- Nomi delle funzioni allineati a Logic (Area tracce, Barra di controllo, Strumento Puntatore, Traccia Arrangiamento…).
- Gestione plug-in ora in *Mix*, ingressi MIDI in *Registra → Ingressi MIDI*, screenset e finestre separate in *Finestra*.

## Novità della versione 0.4 (Fase 1 completata)

- **Traccia Metrica**: clic destro nella traccia Metrica per cambiare tempo in chiave da una battuta (2/4…7/4, 3/8…12/8).
  Righello, griglia, aggancio, metronomo, LCD e plug-in seguono la metrica.
- **Traccia Accordi**: doppio clic per scrivere un accordo, oppure clic destro su una regione →
  *Rileva accordi* per riconoscerli automaticamente battuta per battuta.
- **Traccia Trasposizione**: traspone in tempo reale tutte le tracce MIDI (le batterie no; ogni traccia
  si può escludere dall'inspector). Doppio clic per un punto, trascina su/giù per i semitoni.
- **Barra di controllo personalizzabile**: clic destro sulla barra (o Vista → Personalizza). Nuovi pulsanti
  Libreria / Inspector / Editor / Mixer. Lo zoom orizzontale ora è nella barra sopra le tracce.
- Il pannello in basso (piano roll/mixer) mantiene l'altezza che imposti.
- Tracce globali da mostrare: Vista → Tracce globali da mostrare.

## Requisiti e installazione su altri PC

Basta copiare `Sonora.exe`: non serve installare nulla. Usa solo librerie già presenti in Windows
(Windows 10 o 11 a 64 bit, scheda video con OpenGL 2 o superiore, cioè praticamente qualsiasi PC).
Le impostazioni (plug-in trovati, patch, scorciatoie, screenset) sono salvate in `%APPDATA%\Sonora`.
I progetti che usano plug-in VST3 richiedono gli stessi plug-in installati anche sull'altro PC.

## Novità della versione 0.3 (Fase 1)

- **Strumenti** (premi **T** e poi la lettera, oppure usa la barra sopra le tracce): Puntatore (T),
  Matita (P), Gomma (E), Forbici (I), Colla (G), Mute (M), Zoom (Z). Nel piano roll anche Velocity (V).
  Con il puntatore: Shift+clic o trascinamento su uno spazio vuoto per selezionare più regioni.
- **Inspector della regione**: mute, loop, quantizzazione, trasposizione e velocity senza modificare le note.
  "Applica alle note" le rende definitive.
- **Tracce globali** (G): Arrangiamento (doppio clic per creare Intro/Strofa/Ritornello; trascina una sezione
  per spostarla con tutto il contenuto, clic destro per duplicarla), Marker (doppio clic), Tempo (doppio clic per
  un cambio di tempo, trascina il punto per BPM e posizione).
- **Barra di controllo**: pre-conteggio (1234), punch automatico (Alt+trascina nel righello per la zona rossa),
  clic sul display per cambiare visualizzazione.
- **Libreria** (Y): suoni pronti per i synth interni, i tuoi strumenti VST3 e le tue patch (Salva in basso).
- **Screenset** (tasti 1–9): ogni screenset ricorda pannelli e zoom. Mixer e piano roll si possono staccare in una
  finestra separata (pulsante *Finestra*).
- **Comandi da tastiera** configurabili: Modifica → Comandi da tastiera.
- **Scorrimento**: barra in basso nella timeline e nel piano roll, Shift+rotella, rotella sul righello, Ctrl+rotella per lo zoom.

## Novità della versione 0.2

- **Plug-in VST3** (Kontakt, Omnisphere, Serum, Arturia…): menu *Plug-in → Cerca plug-in VST3*.
  Sonora cerca in `C:\Program Files\Common Files\VST3`. Ogni plug-in viene letto in un
  processo separato, così uno difettoso non chiude il programma. Poi scegli lo strumento
  dall'inspector (sezione *Strumento*) o con *Plug-in → Nuova traccia strumento*. Aggiungi gli
  effetti in *Effetti audio (insert)*. Apri l'interfaccia del plug-in con *Apri interfaccia*
  o con un clic sullo slot *Strumento* nel mixer. Lo stato dei plug-in (suoni caricati,
  impostazioni) viene salvato nel progetto.
- **Tastiera MIDI esterna**: Sonora ascolta tutte le tastiere collegate (menu *MIDI* per
  sceglierne una o aggiornare l'elenco). Suona la traccia selezionata.
- **Registrazione**: premi ⏺ (o R). Registra sulla traccia selezionata; il pedale sustain
  viene incorporato nella durata delle note. Con il ciclo attivo registra nella zona del ciclo.
- Corretto il crash all'eliminazione di una traccia.

Limiti attuali: solo VST3 (non VST2/.dll); dei plug-in con più uscite si usa l'uscita
principale. Le prossime funzioni sono in `ROADMAP.md`.

## Funzioni (versione 0.1)

- **Trasporto**: play/pausa, stop (il secondo stop torna all'inizio), battuta
  precedente/successiva, display BATT/BAT/DIV/TICK e minuti:secondi, BPM (30–300),
  tempo in 2/4–7/4, ciclo, metronomo.
- **Tracce**: tracce synth e batteria, mute/solo, meter, colori, rinomina.
- **Timeline**: righello con ciclo trascinabile, regioni MIDI da creare (doppio
  clic), spostare (anche tra tracce), ridimensionare, duplicare ed eliminare,
  aggancio alla griglia, zoom (Ctrl+rotella), cursore che segue la riproduzione.
- **Piano roll**: aggiungi note con un clic, trascina per spostarle, bordo destro
  per la durata, clic destro per eliminare, selezione a riquadro, Ctrl+A,
  quantizzazione, velocity, ascolto dei tasti. Sulle tracce di batteria i tasti
  mostrano il nome dei suoni.
- **Mixer**: fader in dB, pan, mandata al riverbero, mute/solo, meter stereo,
  canale master.
- **Strumenti**: synth polifonico a 16 voci (2 oscillatori anti-aliasing, filtro
  risonante con inviluppo, ADSR) e drum machine sintetizzata (cassa, rullante,
  clap, rim, charleston chiuso/aperto, 3 tom, crash, ride).
- **Effetti per traccia**: EQ a 3 bande, compressore, mandata al riverbero master.
- **Tastiera musicale**: suona con A–K dalla tastiera del computer (Z/X = ottava).
- **File**: nuovo, apri, salva (`.sonora`, JSON leggibile), esporta in WAV
  44,1 kHz 16 bit. Annulla/ripristina fino a 200 passi.

## Scorciatoie

Regola: **Comando → Ctrl**, **Opzione → Alt**, **Control → Ctrl+Alt**. Tutte si cambiano in
*Sonora → Comandi da tastiera…* (Alt+K).

| Tasto | Azione |
|---|---|
| Spazio | Play / Stop |
| Invio | Vai all'inizio |
| R | Registra |
| Shift+R | Cattura come registrazione |
| , / . | Battuta precedente / successiva |
| C / K / Shift+K | Ciclo / Metronomo / Pre-conteggio |
| U | Locatori sulle regioni e ciclo attivo |
| Ctrl+Alt+P | Punch automatico |
| T | Menu strumenti |
| Y / I / G / F / O | Libreria / Inspector / Tracce globali / Browser / Loop |
| E / P / X | Editor / Piano roll / Mixer |
| 1–9 | Screenset |
| Ctrl+Z / Ctrl+Shift+Z | Annulla / Ripristina |
| Ctrl+C / X / V / A | Copia / Taglia / Incolla / Seleziona tutto |
| Canc (Backspace) | Elimina |
| Ctrl+R | Ripeti regioni |
| Ctrl+T | Dividi al cursore (o ai bordi della selezione) |
| Ctrl+J | Unisci regioni |
| L | Loop regione |
| Ctrl+Alt+M | Mute regione |
| Q | Quantizza |
| ↑ / ↓ | Traccia precedente / successiva |
| ← / → | Regione o nota precedente / successiva |
| Alt+↑ / Alt+↓ | Trasponi ±1 semitono |
| Alt+← / Alt+→ | Sposta di 1/16 |
| Ctrl+← / Ctrl+→ | Zoom orizzontale |
| Ctrl+↑ / Ctrl+↓ | Zoom verticale |
| M / S | Mute / Solo traccia |
| A | Mostra/nascondi automazione |
| B | Smart Controls |
| Ctrl+Alt+R / Ctrl+Alt+I | Abilita registrazione / Monitoraggio ingresso |
| Ctrl+Alt+N | Nuove tracce… |
| Ctrl+Alt+A / Ctrl+Alt+S | Nuova traccia audio / strumento software |
| Ctrl+D | Nuova traccia con impostazioni duplicate |
| Ctrl+Canc | Elimina traccia |
| Shift+Invio | Rinomina traccia |
| Ctrl+Shift+D | Crea stack di tracce |
| Ctrl+Shift+Alt+N | Nuova alternativa di traccia |
| Alt+Shift+U | Appiattisci cartella take |
| Ctrl+Alt+B | Bounce in place |
| Alt+' / Shift+' / Alt+Canc | Crea / Rinomina / Elimina marker |
| Alt+, / Alt+. | Marker precedente / successivo |
| Ctrl+K / Ctrl+Alt+K | Tastiera musicale / Inserimento a passi |
| Ctrl+Alt+Invio | Note Repeat |
| Ctrl+N / O / S / Shift+S | Nuovo / Apri / Salva / Salva con nome |
| Ctrl+Shift+I | Importa file audio |
| Ctrl+B | Bounce del progetto (WAV) |
| Ctrl+E / Ctrl+Shift+E | Esporta traccia / tutte le tracce come file audio |
| Ctrl+, / Alt+K | Impostazioni / Comandi da tastiera |
| Alt+trascina regione o nota | Copia |
| Alt+trascina bordo regione audio | Flex Time |

## Compilare dai sorgenti su Windows

1. Installa Rust da <https://rustup.rs> (accetta i "Build Tools" di Visual Studio
   quando richiesto).
2. Nella cartella del progetto:

   ```
   cargo build --release
   ```

3. L'eseguibile è in `target\release\sonora.exe`.

Test del motore audio: `cargo test -p engine`.

## Architettura

```
engine/   motore audio, senza interfaccia (testabile da solo)
  model.rs    progetto, tracce, regioni, note (salvati in JSON)
  engine.rs   sequencer a campione esatto, mixer, ciclo, metronomo
  synth.rs    synth polifonico sottrattivo
  drums.rs    drum machine sintetizzata
  dsp.rs      filtri biquad/SVF, compressore, riverbero, pan
  audiofile.rs  lettura WAV/MP3/FLAC/OGG e scrittura WAV
  render.rs   rendering offline ed esportazione WAV
  tests.rs    test del motore (tempi, ciclo, audio, comp, ingresso, Note Repeat…)
app/      interfaccia egui + uscita audio cpal (WASAPI)
```

L'interfaccia possiede il progetto; a ogni modifica ne invia una copia al thread
audio tramite un canale. Il thread audio non si blocca mai e pubblica posizione e
livelli con variabili atomiche.

## Prossimi passi possibili

- Registrazione MIDI da tastiera USB e dalla tastiera musicale
- Tracce audio (importazione WAV/MP3, forme d'onda)
- Automazione di volume, pan e parametri
- Plug-in VST3/CLAP
- Cambi di tempo, marker, più effetti (delay, chorus)
