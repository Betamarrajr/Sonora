# Parità visiva — finestra principale (sessione 8, audit 20/11)

Condizioni di prova: Xvfb 2560×1440, finestra 1440×900 a (0,30), `LANG=it_IT.UTF-8`,
`SONORA_FAKE_OUTPUT=1` (nuova modalità di prova: uscita audio finta, vedi B-060), progetto vuoto
+ 1 traccia audio («Microfono o linea»), come `base_finestra_principale_1440x900.png` e
`base_mixer_1440x900.png`. Confronto: stesso ritaglio, colonne di pixel misurate con script
(`edges.py`, `px.py` nello scratchpad) e affiancamenti ingranditi.

Nota sulle coordinate: in Sonora la barra dei menu (24 pt) occupa la fascia che in Logic è la
barra del titolo (0…24 della finestra), quindi tutto il resto ha le stesse coordinate dell'AX.

| Area | Grafica | Comportamento | Verificato a schermo | Note |
|---|---|---|---|---|
| Scala (`apply_ui_zoom`) | zoom = altezza monitor / 1440, limitato 1…2; lettura solo all'avvio/cambio DPI come prima | — | Sì (Xvfb 1440 righe → zoom 1, misure 1:1) | test `ui_zoom_1440_is_1` |
| Barra dei menu | alta 24 pt, colore della fascia di Logic nel PNG 1:1 (righe 0…27 di base_finestra_principale): fondo #a5a5a5, riga 0 #c2c2c2, testo #3a3a3a, senza linea scura in fondo | invariato | Sì (affiancamento ingrandito col PNG; la linea scura in fondo è stata tolta dopo l'ultima prova, da riverificare) | richiesta dell'utente (non più nera) |
| Barra di controllo: disposizione | gruppi a x 12 / 169 / 361 / LCD 588 / 864 / 988 / pillola 1104 / 1295 come l'AX; fondo gruppi #9e9e9e r5; pulsanti 33 (37 trasporto, +1 all'ultimo) × 30 a y 37 | barra adattiva: se non c'è spazio spariscono gli elementi nello stesso ordine di prima | Sì: affiancamento ingrandito, scarto ≤ 1 pt | test `barra_come_logic_a_1440` |
| Barra di controllo: pulsanti di default | niente Live Loops; Interrompi (non «Vai all'inizio»: l'AX nuovo dice «Interrompi» a x 361); metronomo acceso; Precount acceso dopo la creazione della traccia audio | migrazione `ax_v4`: toglie Live Loops dalle preferenze e dal default salvato | Sì | test nella `tests_master`; il brief chiedeva «Vai all'inizio», l'AX lo smentisce |
| Barra di controllo: colori/icone | acceso = #676767 con icona bianca; viola #7e31a6; rosso #c83129; icone nuove di Libreria, Inspector, Sostituisci, Browser Loop, Browser, metronomo; «1234» con le cifre che crescono gradualmente (8/10/12,5/15 pt, base comune); **Smart Control** = manopola con indice in alto e 7 punti di scala, **Editor** = matita sottile con cappuccio staccato, **Blocchi note** = blocco 16×15 con fascia piena e tre righe (disegni nuovi dalle mappe di pixel del PNG) | invariato | Sì (affiancamento 4× col PNG) | residuo: icone Libreria e Browser Loop/Browser leggermente diverse nel tratto |
| Barra di controllo: finestra stretta | se il trasporto toccherebbe i pulsanti di sinistra, il blocco centrale si sposta a destra; poi si tolgono interi, in ordine, volume master, modalità, pulsanti di destra, vista centrale, Precount/metronomo | mai sovrapposizioni né tagli | Sì a 1024×700 (spariscono solo pillola e Sostituisci/Accordatore/Assolo) e a 2560×1410 | regola di Logic non documentata nell'audit: è una scelta di Sonora |
| LCD «Battute e progetto» | 264×48 a y 28, #24262e r5, separatori #2b2f37 a 119/183/247, cifre 28 pt #c7d9ea, zeri #343840, etichette 8 pt #576779, Ritmo/Metro/Armatura come il PNG | trascinamento, doppio clic, menu, modifica ritmo invariati | Sì (scarto 1–3 pt sulle cifre) | |
| Volume master | pillola #3a3a3a 142×20 a y 44, senza cursore, livello dentro | trascina in orizzontale, Alt+clic = 0 dB | Sì | |
| Barra di stato | tolta (Logic non ce l'ha); messaggi in un riquadro temporaneo 4 s | | Sì | il riquadro non esiste in Logic |
| Titolo finestra | «Senza nome - Tracce» | progetto nuovo «Senza nome» | Non verificato (Xvfb senza gestore finestre) | |
| Inspector: larghezza | 235 + divisorio nero 2 pt, fisso | non ridimensionabile | Sì | contenuto 0…234 (1 pt in meno) |
| Inspector: righe Regione/Traccia | 38 pt, triangolo, etichetta #b5b5b5 13 pt, valore bianco semigrassetto accorciato al centro, linea #3f3f3f; «Impostazioni audio di default» senza regione | chiuse di default; clic apre/chiude (stato ricordato) | Sì (posizioni e testo) | contenuto delle righe aperte non confrontato (manca nell'audit) |
| Inspector: righe aperte | le strisce restano in un rettangolo fisso in fondo (564 pt), la parte sopra scorre | aprendo Traccia/Regione le strisce non spariscono più | Sì a 1440×900, 1024×700, 2560×1410 | con 700 pt di finestra resta visibile solo la riga Regione sopra (il resto scorre) |
| Inspector: strisce | #575757, strip 118, slot 69 a +23; quote di tutte le sezioni = AX (362, 383, 394, 438, 463, 508, 534, 557, 580, 647, slider 665) | invariato | Sì: colonne di pixel identiche fino al campo dB; fader/M corretti dopo l'ultima misura (vedi Note) | guadagno d'ingresso: vedi riga dedicata |
| Guadagno d'ingresso (Inspector e mixer) | campo 50×18 (Inspector) / 40×18 (mixer) #393939 bordo #363636, numero bianco 11 pt, 27 pt sopra Impostazione allineato allo slot; manopola 15 pt a destra, anello #80bbff aperto in basso, faccia #868686, tacca scura; solo channel strip audio | valore 18…54, default 51 (AX) per canale d'ingresso, salvato nelle impostazioni audio; trascina in verticale (Maiusc fine), doppio clic per scrivere, Alt+clic = 51; il motore lo applica in digitale al canale d'ingresso (51 = 0 dB) prima di meter, monitoraggio e registrazione (`Command::SetInputGain`) | Sì (Inspector e mixer, affiancamento 3×) | test `input_gain_scales_monitoring_and_capture`, `guadagno_ingresso_come_logic`; in Logic è il guadagno del preamplificatore dell'interfaccia: su Windows non c'è un'API comune (ASIO), quindi è digitale; anello della manopola un po' più sottile del PNG |
| Area tracce: barra menu locali | 37 pt, gruppi segmentati #585858 r5, Modifica/Funzioni/Vista a +50 (89/87/67), LL/Tracce, Automazione/Flex, Segui, strumenti, menu Allinea/Trascina, zoom forma d'onda, zoom automatici, cursori di zoom con le x dell'AX; icone ridisegnate dal PNG: pulsante livello 33×20 #4f4f4f con freccia su e gancio, griglia Live Loops 4×3 punti (passo 3,7/4), Tracce 3 righe di barre (4+9, 8+5, 14), Automazione spezzata con due nodi vuoti, Flex verticali + X, puntatore con coda, croce sottile 11×11 | menu locali e pulsanti collegati; Allinea e Trascina spostati nel menu a −319 come in Logic | Sì (affiancamento 3× col PNG) | «Segui» spento di default (AX False); nodi dell'automazione ridotti di 0,3 pt dopo l'ultima prova |
| Area tracce: intestazioni | larghezza 325, riga sopra con +, duplica, tracce globali a +9/+52/+281 (35×23) | invariato | Sì | |
| Area tracce: righello | 38 pt (ciclo 20 + scala 18), #333333, area ciclo spenta #545454, numeri 13 pt in alto, tacche battiti; battuta 1 a 9 pt dal bordo (571) | invariato | Sì (numeri ogni 2 battute dopo l'ultima modifica: da riverificare) | zoom di default 12 pt/battito (48 pt/battuta) |
| Area tracce: traccia | alta 65; numero in colonna 20 con divisorio #424242; M S R I 22/21/22/21×19 a +71/+33 in coppie; volume 116×18 a +166 con legge a indice 0…233; pan 25×25 | volume: legge del fader (indice), Alt+clic 0 dB | Sì | icona audio: riquadro 28×22 r4 blu (#1362ba selezionata, #59a8ff non selezionata), forma d'onda ridisegnata (sessione 10: 6 barre misurate colonna per colonna, a y 183 come il PNG; scarto medio 3/255) — verificata a schermo |
| Pan (mixer, Inspector, intestazioni) | anello #4b4b4b aperto in basso, faccia #9a9a9a, arco verde #53D769 da ore 12 al valore (±147°), tacchetta a 0, numero con segno al centro (manopole ≥ 30 pt) | trascinamento verticale, Alt+clic al centro | Sì (+23 e −18 trascinati in Xvfb) | pan_mixer.json |
| Mixer: ridimensionamento | fader mai sotto 180 pt: con poco spazio il mixer scorre (orizzontale e verticale), testi e glifi a dimensione fissa | allineamento delle sezioni ricalcolato a ogni fotogramma (prima restava «incollato» a valori vecchi) | Sì a 1024×700 e 2560×1410 | |
| Mixer nell'area editor | si apre a y 237 (663 pt); barra di 37 pt con Modifica/Opzioni/Vista, Mandate sui fader, Singolo/Tracce/Tutto, menu, strette/ampie alle x dell'AX; colonna etichette 119, strip 67, slot 58 a +4 | filtri dei tipi spostati nel menu (non sono nella barra di Logic); default strip strette | Sì (barra e colonne); quote verticali: −7 pt nella misura precedente, corretto (scorrimento verticale tolto) — vedi Note | |
| Fader e scale | legge esatta a indice 0…233 (5/2/1/0,5/0,2/0,1 dB), cappuccio sulla quota dell'indice, tacche maggiori/minori, meter con la tabella dell'audit, meter mono 7 / stereo 12, scala del fader nella colonna etichette (0 bianco) | trascinamento a passi d'indice (Shift fine), Alt+clic 0 dB; R/I e Bnc accanto al fondo del fader | Sì (posizioni tacche ±1 pt) | test `faderlaw::tests` (legge, tacche, meter) |
| Barra dei menu principale | voci, ordine, separatori, sottomenu, spunte e scorciatoie come i dump AX (con «Logic Pro» → «Sonora», «Mostra nel Finder» → «Mostra in Esplora file»); voci di sistema macOS e servizi Apple escluse (elenco `menubar::EXCLUDED`) | stato attivo/disattivo calcolato dall'area in primo piano (area tracce, mixer, Piano roll, Partitura, Step sequencer, Session Player, Live Loops: clic sull'area, `menu_focus`) e dalla selezione; Modifica cambia con l'area come in Logic; nomi dei passi di annullamento («Annulla Crea nuove tracce», «Annulla Inserisci», «Annulla mixer Audio 1: Pan»); nome automatico dell'insieme di schermate («Tracce/Piano roll»…); elenco finestre | Barra (colore e testo) sì; contenuto dei menu verificato con i test, non voce per voce a schermo | test `menumodel::parity` (9 condizioni: base, regione MIDI (solo Modifica), mixer, Piano roll, Partitura, Step sequencer, Live Loops, 3 tracce area tracce, 3 tracce editor Session Player): 0 differenze fuori dalle eccezioni documentate nel test |

## Note
- Misure finali (build ultima, 1440×900): strisce dell'Inspector e mixer coincidono con l'AX/PNG
  entro 1 pt su tutte le quote misurate (slot, campo dB, tacche del fader, M/S, nome). Manca solo la
  riga «guadagno d'ingresso» (51) del canale audio, che Sonora non ha.
- Barra dei menu locali dell'area tracce e del mixer a finestra stretta: gli elementi di destra si
  tolgono interi da sinistra verso destra se toccherebbero quelli di sinistra.
- Strumenti di misura: `/tmp/.../scratchpad/edges.py` (transizioni lungo una colonna, Logic vs Sonora).

## Barra dei menu principale (sessione 9)
- Modello: `app/src/menumodel.rs` (`Mb`: lo stesso codice disegna i menu o ne registra l'albero),
  `menubar::describe(app)` esporta l'albero senza interfaccia; test `menumodel::parity::*`.
- Eccezioni ammesse dal test (tutte commentate nel codice):
  - dump base preso con la finestra principale non attiva: Vista ▸ inspector, Barra di controllo,
    Personalizza…, barra strumenti, tutto schermo, Finestra ▸ Contrai/Ridimensiona, Ripristina a,
    Alternative di progetto, Crea/Rimuovi marcatori di taglio scena filmato;
  - voci con titolo vuoto nel dump (Modifica dopo «Sposta» nel base, Superfici di controllo,
    Comandi da tastiera, Ripristina a, Alternative): ordine non confrontato, voci comuni sì;
  - seconda «Taglia ⌘X» del dump = sottomenu Taglia (Trim);
  - scorciatoie: diversa solo se il tasto convertito (⌃ → Ctrl+Alt) è già di un altro comando
    (controllo automatico nel test), più 10 tasti di Sonora che il menu IT non mostra e ⌃' di
    Aiuto rapido; doppioni principali: ⌃⌘B, ⌃⌥⌘Z, ⌥⌘T, ⌥⇧⌘R, ⌃⌥⌘←/→, ⌃⌥M/B/T/F/H, ⌃↩, ⌃⇧⌘1/2,
    ⌃⌘↑/↓, ⌃(⇧)⌘⌫, ⌃⌥⌘A, ⌃⌘P, ⌥⌘P, ⌃⌥⌘T, ⌥C, ⌥⌘M, ⌃⌘M, ⌃⌥⌘M, ⌥⌘K, ⌥⌘O;
  - contenuto dei progetti dei dump non ricostruito (pile, tracce strumento nel dump Live Loops;
    T001 del 16/11); «Esci» disattivata solo nel dump Session Player.
- Voci senza funzione in Sonora (disattivate): Sostituisci o duplica traccia di percussioni…,
  Converti regioni in nuova traccia campionatore…, Separa per componente, Scrivi ritmo del progetto
  su file audio, Crea set multitraccia di «Ritmo smart», Apri in editor campioni esterno (menu).
- Cambi di default per allinearsi ai dump: Registrazioni MIDI sovrapposte = Unisci, «Seleziona
  automaticamente automazione in modalità Read» attivo, conteggio fino a 9/4, nome progetto
  «Senza nome», Elimina traccia Ctrl+Backspace, Elimina tracce non usate Ctrl+Maiusc+Backspace,
  Elimina marcatore Alt+Backspace; menu «Lingua» spostato in Impostazioni ▸ Generali.

## Sessione 10
| Area | Cosa | Verificato a schermo | Test |
|---|---|---|---|
| Mixer: icone delle strip | riquadro 28×22 colorato come in Logic: Audio 1 #1362ba (selezionata) / #59a8ff, Stereo Out #ff52da, Master #b078ff, tutte con la forma d'onda (prima: quadratino grigio 16 pt con forma d'onda blu e altoparlante 18×13); y 561 come il PNG | Sì (affiancamento 5×, scarto medio 4,6/255) | — |
| Mixer: «Read» del Master | bianco come nel PNG (le altre strip verde) | Sì | — |
| Barra di controllo: Libreria, Inspector, Barra strumenti, Mixer | ridisegnate dalle mappe di pixel del PNG: Libreria 19…39 × 43…59 (davanti più grande con due crome), interruttori 15×8, finestra 18×15 con fascia e freccia, guide sottili con anelli | Sì (riquadro d'inchiostro uguale al pixel; Mixer 1 pt più largo a sinistra) | — |
| Area tracce, parte destra | menu Allinea (cerchio 13 pt, tre punti a passo 3), Zoom forma d'onda (6 barre irregolari), zoom automatici V/H (barre 9 pt, frecce corte), ↕ e ↔ dei cursori, divisorio dei cursori spostato a 1356 (era 1366, il cursore copriva la freccia ↔) | Sì (riquadri d'inchiostro entro 1 pt) | — |
| Ritmo scritto nell'LCD (bug) | campo leggibile (fondo #3a404c, testo dell'LCD, carattere del valore), valore tutto selezionato all'apertura; Invio applica (5…990, virgola o punto), Esc annulla, clic altrove applica. Causa: con un campo attivo i comandi da tastiera consumavano anche i tasti senza Ctrl (Invio = Vai all'inizio) e poi li scartavano; ora si consumano solo quelli con Ctrl (`KeyMap::fired_where`) | Sì (98 + Invio → 98; 150 + Esc → resta 98) | `ritmo_lcd_invio_applica_esc_annulla`, `parse_lcd_bpm_come_logic`, `invio_resta_al_campo_di_testo` |
| Strisce dell'Inspector: sfarfallio (bug) | le quote comuni delle sezioni si ricavavano dal fotogramma prima e scendevano di una sezione per fotogramma (8–10 fotogrammi di assestamento a ogni apertura/chiusura di Regione/Traccia, e valori diversi secondo il percorso). Ora `mixer::begin_align/end_align` raccolgono le distanze fra sezioni e calcolano le quote in un colpo solo; se cambiano, il fotogramma si scarta e si ridisegna (`request_discard`). Vale anche per il mixer | Sì: un solo ricalcolo per apertura/chiusura (prima 13), strisce identiche al pixel con righe chiuse/aperte/entrambe aperte; disegno a riposo identico a prima | — (log con `SONORA_DEBUG_ALIGN=1`) |
| Scala del fader e del meter (bug) | etichette che si toccherebbero saltate (tacca sì, numero no), 0 e ∞ (meter: 0 e 60) sempre presenti: a 180 pt si salta solo −40 (in Logic −30/−40 si sovrappongono) | Sì (mixer 1440×900 e 2560×1410) | `scale_senza_sovrapposizioni` (tutte le altezze 80…600) |
| Barra dei menu | già fatto nella sessione 9 (test `menumodel::parity`, 9 condizioni + dump del 16/11), riverificati: 9/9 verdi | colore sì (#a5a5a5, riga 0 #c2c2c2 uguali al PNG); voci non a schermo | `menumodel::parity::*` |
| Guadagno d'ingresso | già fatto nella sessione 9 (vedi riga dedicata) | Sì (sessione 9) | `input_gain_scales_monitoring_and_capture`, `guadagno_ingresso_come_logic` |
| Test del motore | `recapply::midi_cycle_*` davano per scontato il vecchio default (cartella take): ora chiedono la cartella take in modo esplicito e controllano il default «Unisci» | — | |

Residui: nel PNG lo «Zoom orizzontale automatico» ha l'icona più scura (≈ #d8) di quello verticale, pur essendo attivo e spento come l'altro nell'AX: causa non documentata, non riprodotta. I cursori di zoom in Sonora hanno il pallino 2–3 pt più a destra.

## Sessione 11 — Piano roll e Partitura (audit 20/11)
Condizioni: Xvfb 2560×1440, finestra 1440×900 a (0,30), `LANG=it_IT.UTF-8`, `SONORA_FAKE_OUTPUT=1`,
progetto di prova generato dal test `editorparity::tests::fixture_pianoroll` (`SONORA_FIXTURE=…`):
Audio 1 + traccia strumento con regione MIDI vuota di 1 battuta a 1.4.3.161 (come l'AX) + traccia
Drummer. Confronto con `pianoroll_regione_vuota_focus_editor_1440x900.png`,
`partitura_focus_editor_1440x900.png`, `pianoroll_finestra_*.png` (colonne di pixel con `runs.py`).
Codice nuovo: `app/src/editorparity.rs` (stati, tabella velocity, mappa batteria, cornice e icone
degli editor, test), `app/src/scoremenus.rs` (menu locali della Partitura), `piano.rs`/`score.rs`
(cornice, barra, legenda, righello, griglia, tastiera, note), `notation.rs` (vista lineare di Logic,
chiavi con curve di Bézier).

| Area | Grafica | Comportamento | Verificato a schermo | Test |
|---|---|---|---|---|
| Editor in basso: cornice | parte a y 571 (Piano roll/Partitura 329 pt, il mixer resta a 663: altezze separate); bordo del fuoco #82befd; riga schede 37 con controllo segmentato 128/127/127 centrato (#276eb8 / #3c3c3c) | Piano roll ↔ Partitura; Ritmo smart: messaggio, l'editor Ritmo smart per MIDI non c'è | Sì (colonne x 600/1000/500: scarto 0–1 pt; il bordo in alto è 1 pt invece di 2) | — |
| Piano roll: barra | menu Modifica/Funzioni/Vista +8 (89/87/67), Modalità contratta +258 (attiva solo con nomi batteria), Automazione +300, Ingresso/Uscita MIDI +342/+375 (uscita accesa verde #278b3c), Segui +414 (acceso), Link +456 (oro #b78d2b), strumenti +557/+601, «Allinea:» −492 e menu 237 pt, Zoom orizzontale automatico −201 (acceso), cursori −138/−64; finestra stretta: Allinea diventa icona a −247 e gli strumenti vanno a +500 (PNG finestra) | Uscita MIDI spenta = niente ascolto; zoom automatico = la regione riempie la vista (10 pt a sinistra, 9 a destra); muovendo cursore/barra orizzontale lo zoom automatico si spegne; cursore verticale 0,667 = righe da 16 pt | Sì (editor in basso e finestra 1024) | — |
| Piano roll: legenda e righello | legenda 276×44 (icona, nome regione + «sulla traccia …»; «Una nota selezionata / in …»; senza regione «Nessuna regione selezionata»); righello #545454 23 pt, numeri 13 pt e «2 2» sui battiti; striscia regione 21 pt nel colore chiaro della traccia con triangolo e nome | clic/trascina sul righello = posizione | Sì (scarto ≤ 1 pt) | — |
| Piano roll: griglia | righe 16 pt: dentro la regione #2d2d2d/#232323, linee Mi/Fa #333333 e sotto il Do #4b4b4b; fuori #262626/#1d1d1d; verticali 1/16 #303030, battito #373737, misura #3e3e3e; bordi della regione nero + colore traccia (anche in fondo); ombra 3 pt; barra verticale #383838 senza sfumature | vista iniziale: regione vuota in basso = barra a metà (C3 a 825…840 come l'AX), finestra/note = centrata (riga 6,5 pt sopra il centro); Drummer sulla zona del kit | Sì | — |
| Piano roll: tastiera | 38 pt: bianchi #d9d9db con divisori #3e3e3e (confini ceil di 12·16/7), neri #232323 18×14, «C3» solo sui Do, tasto delle note selezionate #6797cf | clic = ascolto + seleziona tutte le note di quel tono, trascinando l'intervallo (Maiusc aggiunge) | Sì (colonne x 480/500 identiche) | — |
| Piano roll: tastiera batteria (segnalazione utente) | tastiera stretta 22 pt (neri 10) + colonna nomi 120 pt (righe con nome #212121, senza #1d1d1d, testo grigio a +3); l'inspector si restringe e il bordo della griglia resta fermo (finestra: 187 + 142 = 329); nomi dalla mappa dell'audit (generici, inglese come in Logic); con inspector stretto il titolo diventa «Quantizza tempo» | Modalità contratta = tastiera normale | Sì (editor in basso, traccia Drummer) | — |
| Note | contorno nero 1 pt alto riga+1; non selezionata = base piena con prima riga più chiara (+1/11) e barra chiara; selezionata = bordo 2 pt base, riempimento chiaro, barra base; barra 2 pt al centro da inner+4, lunga larghezza×v/127 | Matita: 1/16, velocity del cursore (80), resta selezionata, fumetto Tono/Velocity | Sì per la selezionata (righe e colonne identiche al PNG C2 della finestra: 395…411 ↔ 823…839, barra 481…502 ↔ 700…731 a zoom diverso); non selezionata non confrontata a schermo | `colori_velocity_come_logic` (127 valori base e selezionata, barra e riga chiara di v80) |
| Inspector locale del piano roll | 238 pt (finestra 290), #575757, contenuto 327 che scorre con barra #606060/#909090; posizioni dell'AX (titolo +18, menu 143 + Q 35 a +30, Potenza/Swing con cursori 4 pt #444444 e manopola 21 pt #949494, separatori #424242 a +167/+256, Quantizza scala 91 + resto, «Allinea alla scala», Velocity); larghezze relative al bordo destro (−20, −34 con barra) | Allinea alla scala attivo solo con una scala | Sì | — |
| Menu locali Piano roll | Modifica (= menu Modifica della barra), Funzioni, Vista, strumento Clic sinistro | voci, ordine, stato, spunte, scorciatoie come i dump; Trasformazione MIDI ▸ preset apre la finestra con quel preset; Vista ▸ Trasposizione regione, Righello secondario, Mostra tracce globali, Una traccia/Regioni selezionate | Barra sì; contenuto con i test | `menu_locali_piano_roll_come_logic` (0 differenze; unica eccezione la seconda «Taglia» = sottomenu) |
| Partitura: barra | Livello su +9 (disattivo), Layout/Modifica/Funzioni/Vista +50 (78/88/87/67), vista lineare/più righe/pagine +377 (viola #9b4ec2), Automazione +481, MIDI +523/+556, Segui +595, Link +637, strumenti +680/+724, Zoom verticale automatico −131, cursore −65 (0,4545 = spazio 11 pt) | come piano roll | Sì (scarto 0–2 pt) | — |
| Partitura: vista lineare | colonna 100 pt con pulsante tracce globali, righello 23 + striscia 21 allineati alle misure; fondo #bfbfb6, regione #ebebde; righe nere, spazio 11 pt, rigo superiore a 730…774 (identico al PNG), due righi a 6 spazi | Segui = salto di pagina; Riproduzione con scorrimento = testina al centro (scorrimento arrotondato al pixel) | Righi, colori, righello sì; larghezze delle misure no (vedi residui) | — |
| Chiavi (segnalazione utente) | violino e basso ridisegnate con curve di Bézier (Catmull-Rom → Bézier cubiche) a spessore variabile, punti presi dal PNG di Logic (coordinate in spazi del rigo, scalano con lo zoom), nessun font | — | Violino sì (affiancamento 4× col PNG: forma e posizione uguali, tratto 0,5–1 pt più spesso); basso solo come disegno (la traccia di prova ha un solo rigo) | — |
| Menu locali Partitura | Layout, Modifica, Funzioni (attributi note completi: alterazioni, gambi, tratti d'unione, legature, sincope, interpretazione, indipendente, pentagramma, colori), Vista | attributi salvati in `Note::sattr` (ora u32, campi in `engine::sattr`); default allineati al dump: Riproduzione con scorrimento spenta, Mostra nomi strumenti spento, inspector locale nascosto | Barra sì; contenuto con i test | `menu_locali_partitura_come_logic` (0 differenze) |
| Inspector della Partitura | con la Partitura in primo piano l'Inspector principale mostra Filtro/Regione/Evento/Riquadro parti | — | Sì (presente), grafica non allineata al PNG | — |
| Finestra Piano roll separata | 1024×718 (+28 barra del titolo = 746) in (20,50), titolo «<progetto> - Piano roll», senza riga schede, inspector 290 | Finestra ▸ Apri «Piano roll» | Sì (affiancamento col PNG: barra, legenda, inspector, tastiera, griglia allineati; C3 ±1 riga) | — |

Residui e cose non fatte (in attesa o da completare):
- Partitura: le larghezze delle misure seguono il motore di Sonora (4,05 spazi per battito), non la
  spaziatura di Logic (misura con la regione 105 pt, vuote 178); le pause di riempimento della regione
  vuota (biscroma, semicroma… ) non sono come Logic: Sonora mette una pausa intera per misura; la
  traccia di prova (sintetizzatore) ha un solo rigo, Logic mostra il doppio rigo del pianoforte;
  colonna dell'intestazione non fissa quando si scorre in orizzontale.
- Inspector della Partitura: contenuto c'è, ma impaginazione/colori non confrontati col PNG; il
  Riquadro parti non è la tavolozza di Logic.
- Ctrl+clic (strumento Comando-clic = Matita) non verificato a schermo: con xdotool il clic con Ctrl
  in Xvfb non ha creato la nota (con lo strumento Matita scelto dal menu sì).
- Scorciatoie dei menu locali senza comando di Sonora (⌃T Maniglie tempo, ⌃M Silenzia note,
  ⌥⇧I inspector, ⌃⌥⌘R righello secondario, ⌃⌥⇧… Layout): mostrate come nel dump ma non legate a tasti.
- Ritmo smart per regioni MIDI, righello secondario e tracce globali nel piano roll: stato nei menu,
  disegno assente.
- Colore della traccia di strumento: Sonora #5cc978, Logic #1aa331 (bordo regione e striscia più chiari).
- Righe del Piano roll nella finestra separata: Logic usa linee 1/16 #393939 e battito #474747 (più
  chiare che in basso); Sonora usa i valori dell'editor in basso.

## Sessione 12 — bug del 27/11 (finestra principale)
Condizioni: Xvfb 2560×1440, finestra 1440×900 a (0,30), `LANG=it_IT.UTF-8`, `SONORA_FAKE_OUTPUT=1`,
progetto vuoto + 1 traccia audio (confronto con `base_finestra_principale_1440x900.png`), più
`audio_test.sonora` (tracce MIDI + audio) e un progetto di prova con una regione audio percussiva
(Flex). Nuova modalità di prova `SONORA_FAKE_TUNER_HZ=<Hz>`: l'Accordatore analizza una sinusoide
al posto dell'ingresso.

| # | Area | Cosa | Verificato a schermo | Test |
|---|---|---|---|---|
| 1 | Aiuto rapido | Manuale: «An area at the top of the inspector». Il pannello (titolo 20 + testo, alto 150 fisso) sta in cima all'Inspector e spinge in basso Regione/Traccia (prima `inspector::show` disegnava dall'alto della colonna e copriva il pannello). Trascinando la barra del titolo fuori dall'Inspector diventa la finestra fluttuante (manuale); i tre modi restano nel menu Aiuto e nel clic destro sul pulsante ? | Sì: pannello in cima, Regione sotto; trascinamento → finestra fluttuante | `pannello_trascinato_fuori_diventa_finestra` |
| 2 | Inspector: scorrimento | Tutta la colonna scorre (righe, parametri e channel strip fino a M/S e nomi). Le strip riempiono lo spazio sotto le righe ma non scendono sotto 564 pt (`strips_height`) | Sì: Regione e Traccia aperte + Aiuto rapido, rotella fino in fondo alle strip | `colonna_inspector_scorre_tutta` |
| 3 | «1234» | Misura al pixel del PNG: cifre alte 5,5/6,5/8,5/10,5 pt **centrate sulla stessa riga** (non su una base comune), centri a −10/−5,5/+1/+9,8 dal centro del pulsante, semigrassetto | Sì (affiancamento 8×): righe 1 → 13…18 / 2 → 12…18 / 3 → 11…19 / 4 → 10…20 come il PNG entro 1 px; tratto leggermente più pieno di Logic | — |
| 4 | Accordatore | Attivo solo con una traccia audio selezionata (manuale, comandi della barra), altrimenti grigio e senza effetto. Finestra con indicatore ad arco in cent (verde ±3, arancione oltre), nota, deviazione, campo La = 410…470 Hz (passi 0,1, doppio clic 440), Mute (silenzia il canale della traccia e lo ripristina), Vista (orizzontale/verticale, 3 dimensioni) | Sì: grigio con Batteria selezionata, attivo con Audio 1; con 446 Hz finti «A3 +23 cent» arancione | `accordatore_nota_e_cent`, `accordatore_attivo_solo_con_traccia_audio_e_mute`, `detects_a440` |
| 5 | Mixer: plug-in ignorato | Niente più «— off»: slot grigio (colore dei pulsanti della strip) con il nome grigio, anche se la finestra del plug-in è aperta; stesso aspetto nell'Inspector. Trascinando dal pulsante di accensione su/giù tutti gli slot toccati prendono lo stesso stato (manuale) | Sì (Match EQ nell'Inspector, prima e dopo il clic sul pulsante a sinistra); trascinamento multiplo non provato a schermo | `slot_ignorato_grigio_senza_off` |
| 6 | Mostra Flex | Con le intestazioni alte resta la disposizione di Logic; nelle tracce audio, al posto del volume, compaiono il pulsante Flex della traccia e il menu Modalità Flex (manuale), testo accorciato su una riga. Le regioni delle tracce con Flex attivo mostrano attacchi e marcatori Flex (già presenti: clic = marcatore, trascinamento = stretch) | Sì: pulsante e menu, attivazione (Polifonico automatico), attacchi sulla regione, marcatore creato e trascinato | — |
| 7 | Righello e tracce | Divisorio a 124 (prima 123) e zona dei numeri 125…142 (era 1 pt più alta); cifre a 127…136; numero di traccia e nome allineati (246…249 × 190…198, nome da 308); corsia selezionata #353535, non selezionate #2e2e2e con riga #353535 in fondo; linee di misura +20 sul fondo; sotto le tracce niente griglia e intestazioni #575757; ombre di 3 px sotto il righello e a sinistra delle corsie; divisorio nero dell'Inspector a 235–236 | Sì: colonne x 245/640 e righe identiche al PNG (scarto 0–1 px) | — |
| 8 | Allinea e Trascina | Nessun sottomenu: il pulsante «…» (41×23 a −319, AX a 1440 con l'Inspector) apre un unico elenco Allinea (voci piatte; resta solo il sottomenu «Allinea automazione», che il manuale chiama sottomenu) + Trascina. Con spazio sufficiente (es. senza Inspector) la barra mostra i menu a comparsa «Allinea:» (con On/Off) e «Trascina:» come nel manuale | Sì (menu «…» e barra larga) | `allinea_trascina_come_logic` |
| 9 | Barra dei menu | Titolo aperto o sotto il mouse e voci evidenziate blu #0b64d8 con testo bianco come in macOS (prima testo scuro su grigio) | Sì | `menumodel::parity::*` invariati (9/9) |

Note e residui della sessione 12:
- Mixer, punto 8: il «…» del mixer (AX: 41×23 a −122) contiene i filtri dei tipi di channel strip
  come elenco piatto; non ho trovato altri sottomenu Allinea/Trascina nel mixer. Il contenuto del
  «…» di Logic non è nell'audit.
- Posizione esatta e misure del pulsante Flex e del menu Modalità nelle intestazioni, larghezze dei
  menu «Allinea:»/«Trascina:» nella barra larga e aspetto della finestra dell'Accordatore: non ci
  sono PNG/AX nell'audit, sono ricavati dal manuale.
- «Mandate sui fader» del mixer è ancora solo disegnato (interruttore e menu senza funzione).
- Le voci con spunta dei menu Allinea/Trascina usano lo stile «selezionato» di Sonora, non la
  spunta di macOS.

## Sessione 13 — punti aperti di Piano roll, Partitura e Mixer (27/11)
Condizioni come la sessione 11 (Xvfb 2560×1440, finestra 1440×900 a (0,30), `SONORA_FAKE_OUTPUT=1`,
fixture `editorparity::tests::fixture_pianoroll`; con `SONORA_FIXTURE_SENDS=1` il fixture aggiunge
mandate al Bus 1 da Audio 1 a −10 dB e dalla traccia di strumento a −20 dB). Nota per le prove con
xdotool: i tasti arrivano solo dopo `xdotool windowfocus` (era la causa del Ctrl+clic «non
funzionante» della sessione 11).

| Area | Cosa | Verificato a schermo | Test |
|---|---|---|---|
| Partitura: stile di rigo automatico | Manuale (Auto Style: «instruments using the Grand Staff … are assigned a Piano staff style»): tracce di tastiera (icona Tastiera/Sintetizzatore/Organo, Session Player tastiere) → doppio rigo violino + basso; le altre secondo l'estensione | Sì: doppio rigo sulla traccia di strumento; chiave di basso disegnata a 840…884 come il PNG (±1 pt) | `partitura_lineare_come_logic` |
| Partitura: spaziatura lineare | Misura disegnata dagli eventi (`notation::logic_bar`): stanghetta → primo evento 1,73 spazi, inizio regione → evento 1,27, prima della regione 2,55, dopo la fine 1,64, fine misura 0,5; avanzamenti delle pause misurati sul PNG; misure senza regione 4,05 spazi/battito (178 pt). Rigo solo fino alla fine della regione, niente stanghetta finale. Righello con la stessa corrispondenza tempo → x: numero sulla misura e tacche dei battiti #707171 nella striscia (7…21); niente numero né tacche prima della regione | Sì: regione 366…541 (PNG 366…543), stanghetta 448, righello 2 a 455, battiti 471/487/512 (PNG 472/488/513), 3 a 560, 4 a 739 | `partitura_lineare_come_logic` |
| Partitura: pause di riempimento | Solo dentro le regioni (estensione arrotondata alla biscroma: inizio per difetto, fine per eccesso); valore più grande allineato, puntate solo dentro il movimento (`fill_rests`). Glifi delle pause con codette ridisegnati alle misure del PNG (croma −0,94…+0,73 spazi, semicroma −1,18…+1,79, biscroma −1,85…+1,94) | Sì: biscroma, semicroma │ minima, semiminima, croma puntata come il PNG; forma delle codette più sottile di Logic | `partitura_lineare_come_logic` |
| Partitura: colonna fissa | Colonna di 100 pt (+ armatura) disegnata sopra il contenuto con velo #bfbfb6, bordo #999992, righi da 20, chiavi e 4/4 centrato a 83; il contenuto scorre sotto | Sì: in riproduzione con Segui la colonna resta ferma e le misure scorrono | — |
| Partitura: Inspector | Filtro (+8), Regione (+38, righe da 20 pt con etichette a destra fino a 118 accorciate con «...»), Evento (Canale MIDI, Velocity, Testo, Testo), Riquadro parti con la tavolozza (Tutto 103 + 4, poi 7 + 7 pulsanti da 25) e i valori di nota 16×50 in tre righe (valori, terzine, puntati); icone disegnate | Sì (affiancato al PNG): posizioni uguali entro 2–6 pt; colori diversi perché Logic è traslucido (sfondo della scrivania) | — |
| Scorciatoie dei menu locali | `Mb` ha un modo tastiera: con Piano roll/Partitura in primo piano la voce che mostra la scorciatoia premuta esegue il comando (`editorparity::local_menu_keys`); le voci legate a un comando di Sonora restano nella mappa dei tasti | Sì: ⌃T Maniglie tempo, ⌃M Silenzia note, ⌃⌥⌘R Righello secondario, G tracce globali | `scorciatoie_dei_menu_locali_eseguono_il_comando` (anche ⌥⇧I e Layout ⌃⇧F) |
| Piano roll: righello secondario | Riga SMPTE sotto la legenda/righello (`timeline::time_ruler`) | Sì | (nel test delle scorciatoie) |
| Piano roll: tracce globali | Sotto il righello, sopra la griglia (manuale): Arrangiamento, Marcatore, Ritmo, Metro e armatura, Accordo… con le stesse funzioni dell'area tracce (`timeline::global_rows`, id separati) | Sì (pulsante della legenda e G) | — |
| Piano roll: Ctrl+clic | Strumento Comando-clic = Matita: Ctrl+clic con il Puntatore crea la nota | Sì (nota creata e selezionata) | — |
| Ritmo smart (MIDI) | Scheda attiva: menu Modifica (Applica il tempo della regione al tempo del progetto, Applica il tempo del progetto alla regione e al battere, Applica modifiche automaticamente, Analizza tempo, Cancella suggerimenti, Rimuovi informazioni sul tempo) e Vista (Riproduzione con scorrimento, curva del tempo); Suggerimento/Marcatori, Aggancia, nome, posizione, ritmo con ×2/÷2, metro, metronomo, zoom; panoramica e vista principale; clic nel terzo superiore = battere, inferiore = battito, D/T in riproduzione; marcatori trascinabili. Analisi e modifiche salvate nella regione (`engine::stmidi`) | Sì: editor, suggerimenti D/T e nuova analisi | `engine::stmidi::tests` (analisi, suggerimenti, ×2/÷2, applicazione al progetto con istanti invariati) |
| Riproduzione con scorrimento | Partitura: Segui = pagina, Riproduzione con scorrimento = testina al centro; il comando da tastiera cambia quella dell'editor in primo piano | Pagina sì; testina al centro non riverificata dopo la correzione del comando | — |
| Mixer: Mandate sui fader | Interruttore e menu nella barra, voce «Mandate sui fader» e «Copia fader su mandata» nel menu della mandata, comandi da tastiera (attiva/disattiva, successiva, precedente, scorri; senza tasto predefinito perché ⌃⌥⌘S coincide con ⌥⌘S in Sonora). I fader mostrano e regolano il livello della mandata scelta; slot, manopola, cappuccio e interruttore verdi; le strip senza quella mandata hanno il fader disattivato | Sì: −10/−20 sui fader, trascinamento → mandata −1,1 dB, spegnendo i volumi tornano 0,0 | `mandate_sui_fader` |

Residui:
- Spaziatura delle note (non solo pause) nella vista lineare: valori crescenti con la durata, non
  misurati (l'audit ha solo la regione vuota).
- ~~Tavolozza: alterazioni, metri, acciaccature, teste di nota, chiavi e pause inserite a mano non
  esistono ancora in Sonora (pulsanti spenti).~~ Fatto nella sessione 14.
- Ritmo smart: niente finestra «Applica il tempo della regione…» con le opzioni (si usa allinea al
  battere più vicino), niente «Aggancia ai transienti» e set multitraccia (solo audio).
- ~~Mandate sui fader: il pan della mandata (Panning indipendente) non è ancora gestito.~~ Fatto
  nella sessione 14.

## Sessione 14 — Riquadro parti completo, bandierine, pan delle mandate (28/11)
Condizioni come la sessione 11 (Xvfb 2560×1440, finestra 1440×900 a (0,30), `SONORA_FAKE_OUTPUT=1`,
display 104). Progetto di prova con note e simboli costruito dal fixture (regione di 6 misure sulla
traccia di strumento); per il mixer il fixture con `SONORA_FIXTURE_SENDS=1`. Fonte: manuale, capitolo
Score Editor ▸ Part box (pp. 814–826) e Mixer ▸ «Adjust panning for sends independently» (p. 587).

| Area | Cosa | Verificato a schermo | Test |
|---|---|---|---|
| Tavolozza | I 6 pulsanti spenti (alterazioni, metri, pause, abbellimenti, teste, chiavi) sono attivi, con icone vettoriali; il contenuto del gruppo va su più righe (36×32 a passo 40). Ogni simbolo si **trascina sul rigo** (il simbolo segue il puntatore, al rilascio lo inserisce la partitura sotto il punto) oppure si sceglie e si fa clic sul rigo | Sì: trascinamento di ♭, ♯, chiave di violino, 2/4, A/B, pausa di croma, acciaccatura, testa quadrata; clic con la chiave di violino 8 sotto | `riquadro_parti_simboli_nuovi` (tutti i gruppi attivi) |
| Fuoco | Un clic nel Riquadro parti dell'Inspector non toglie più il fuoco alla Partitura (prima l'Inspector tornava a Regione/Traccia e la tavolozza spariva) | Sì | — |
| Alterazioni | ♯ ♭ ♮ 𝄪 𝄫 su una nota, o su tutte le selezionate se la nota è fra queste: la nota resta sul grado scritto e **cambia altezza MIDI**; grafia salvata in `sattr::ALT` (bit 37–39), doppi diesis/bemolli disegnati; spazio per le alterazioni prima della nota nella vista lineare | Sì: Si → Si♭, Do → Do♯, Mi𝄫 e Re𝄪 | sì (5 alterazioni, altezza e grafia) |
| Metri | C, C tagliato, 2/4, 3/4, 4/4, 5/4, 6/8, 12/8: cambio di metro **globale** all'inizio della misura (`SignatureChange::sym`, `Project::sig_sym0` per C e C tagliato); A/B apre la finestra Metro. In partitura: spazio prima della misura, metro dopo l'eventuale cambio di chiave; C disegnata a vettori | Sì: 2/4 alla misura 5 (cambia anche il righello dell'area tracce), A/B apre «Metro — Dalla misura 2» | sì |
| Abbellimenti | Acciaccatura (croma con barra), croma, semicroma: nota indipendente (`INDEP` = 1, `sattr::GRACE`) lunga 1/64 che finisce sul punto e **suona**; disegnata piccola (0,62), fuori dal ritmo, con tagli, alterazione e barra. Anche «Abbellimento indipendente» del menu Funzioni ora si vede così | Sì | sì (fuori dal ritmo, lunghezza, testa cliccabile) |
| Teste | Normale, croce, rombo, barra, triangolo, quadrata, cerchio con croce, grigia (grigia a schermo, assente in stampa SVG), tra parentesi (`sattr::HEAD`, bit 31–34; `Note::sattr` passa a u64) | Sì: tutte e 9 | sì (rombo) |
| Chiavi | Violino, basso, contralto, tenore, percussioni, violino 8 sotto/sopra, basso 8 sotto: cambio di chiave sul rigo (`ScoreMark::staff`) da quel punto, disegnato più piccolo (0,78); le note dopo si spostano e i clic con la Matita usano la chiave nuova. Senza note fra l'inizio della misura e il punto, la chiave va all'inizio della misura | Sì: basso alla misura 3, contralto sul rigo inferiore, violino e violino 8 sotto | sì (nota alzata di 6 spazi) |
| Pause | Semibreve, minima, semiminima, croma, semicroma, biscroma: le pause automatiche coperte spariscono, il resto si riempie di nuovo, un segnaposto tiene lo spazio; **pausa di più misure** con Lunghezza automatica (misure vuote dentro la regione), doppio clic → finestra con numero di misure e tipo moderna / «da chiesa» | Sì: croma nel rigo di basso + riempimento; pausa multipla moderna (2, 3 misure) e da chiesa (5) | sì |
| Salvataggio | Simboli, attributi delle note e metri nel file del progetto | Ripreso dal file a ogni riapertura | sì (andata e ritorno JSON) |
| Bandierine | Codette delle pause ridisegnate dal PNG partitura_focus_editor: gambo con pendenza 0,5 e spessore 2 pt, pallino da 5,5 pt, uncino pieno che sale al gambo (croma −0,91…+0,73, semicroma −0,91…+1,73, biscroma −1,82…+1,91). Bandierine delle note piene a spessore variabile (anche nei valori della tavolozza) | Sì: pause affiancate al PNG (forma e spessore come Logic); note con Interpretazione spenta | — |
| Riproduzione con scorrimento | Testina ferma al centro, la partitura scorre | Sì: due istantanee a 2,5 s di distanza, testina a x 846/844 (centro della vista 838 ±8) | — |
| Mixer: Panning indipendente | Voce attiva nel menu della mandata (spunta), con il pan del canale come punto di partenza; «Copia pan su mandata» attiva solo in quel modo. Motore: la mandata usa il suo pan (Pan/Bilanciamento o Pan stereo con larghezza) al posto di quello del canale (`send_pan_matrix`). In Mandate sui fader la manopola del pan, verde, regola il pan della mandata e il clic destro sceglie il tipo; senza Panning indipendente la manopola resta ferma (la mandata segue il canale) | Sì: menu, manopola a L30 in Mandate sui fader, pan del canale fermo a 0, valore ripreso riaccendendo | `independent_send_pan_ignores_channel_pan` |
| Mandate sui fader: tasti | Logic ha un solo tasto predefinito, ⌃⌥⌘S «Scorri tra le mandate», che in Windows diventerebbe Ctrl+Alt+S (= ⌥⌘S, Nuova traccia di strumento software): Sonora usa **Ctrl+Alt+Maiusc+S**, sia nella mappa predefinita sia nel preset di Logic (`keys::windows_alternatives`). Aggiunto «Scorri tra i ritorni» (senza tasto, come in Logic). Scorri tra le mandate = mandate della traccia selezionata nell'ordine degli slot; Scorri tra i ritorni = tutti i ritorni usati | Sì: Ctrl+Alt+Maiusc+S accende Aux 1 | `tasti_mandate_sui_fader` |

Residui della sessione 14:
- Spostamento libero con Opzione, inserimento con Maiusc in più regioni, set del Riquadro parti e
  tavolozze fluttuanti: non fatti.
- Metro additivo A+B/C, numero di misure scritto con la tastiera nella finestra Metro (con xdotool non
  ha preso il testo; la finestra è quella della traccia Metro) non verificati.
- Panning binaurale della mandata: non disponibile (voce spenta nel menu del pan della mandata).
- MusicXML: teste, abbellimenti e cambi di chiave non esportati (solo schermo e stampa SVG).
- Dimensioni e posizioni esatte delle icone della tavolozza e dei simboli inseriti: non ci sono PNG
  di Logic con questi simboli, sono disegnati dal manuale.

## Sessione 15 — Live Loops (audit 20/11)
Condizioni: Xvfb 2560×1440, finestra 1440×900 a (0,30), `SONORA_FAKE_OUTPUT=1`, display 105.
Progetto di prova dal fixture `fixture_liveloops` (`SONORA_FIXTURE_LL=percorso`): Audio 1,
strumento con regione alla misura 2, Drummer, batteria; griglia accesa con il pulsante della barra
locale, clic sulla cella Audio 1/scena 1. Confronto con `liveloops_griglia_cella_vuota_selezionata_1440x900.png`
e i PNG `contestuale_liveloops_cella_vuota*`. Fonti: `ax/finestre/liveloops_griglia_1440x900_IT.json`,
`ax/menu/*liveloops*`, manuale (Live Loops, pp. 670–692).

| Area | Cosa | Verificato a schermo | Test |
|---|---|---|---|
| Griglia affiancata | 412 pt di celle + divisore 27 (562…1001), celle 65×62 a passo 68×65 (scena 8 a x 1039), 8 scene + 2 colonne vuote (contenuto 679 pt) con scorrimento orizzontale proprio; fondo #2e2e2e, cella vuota #393939 r5, cella selezionata bordo #cbcbcb 1 pt rientrato | Sì: righe e colonne di pixel identiche al PNG (bordi a 564/164, stacchi di 3 pt, divisore nero a 974) | `geometria_griglia_come_logic` |
| Divisore | Righe #575757 con linea #191919, sotto le tracce #616161, in basso Interruzione griglia (quadrato #e5e5e5 su #474747); frecce di Attivazione traccia solo sulle tracce con celle, indicatore verde con la cella in riproduzione; trascinando la parte alta si cambia la larghezza della griglia | Sì (colori campionati uguali) | — |
| Attivazione scena | Riga da 44 pt a y 841 (pulsanti 67 ogni 68, #3b3d3f, linee #2b2e30, parte alta 27 pt #626465 sulla scena selezionata, ^ a +14, numero a +35) | Sì: colonna di pixel 835…900 identica | — |
| Legenda | 38 pt #474747: Abilita registrazione esecuzioni (37×24 a +7), «Inizio quantizzazione:» + menu 113×23, indicatore spento, Zoom griglia 34×23 (clic: celle larghe il doppio / quadrate), Attiva griglia ◁▶ nel divisore | Sì (posizioni; icona ≡R e ◁▶ disegnate, piccole differenze di tratto) | `geometria_griglia_come_logic` (zoom) |
| Fuoco | Bordo azzurro #82befd di 2 pt attorno alla griglia (legenda→fondo) quando ha il fuoco; linea d'ombra a x 563; il fuoco decide menu locali, menu della barra (`kfocus`) e Inspector | Sì | — |
| Barra di scorrimento della griglia | 15 pt in fondo, fondo #383838, cursore #747474 alto 8 | Sì | — |
| A tutta larghezza | Stessa area Tracce con intestazioni da 325 e corsie nascoste (prima era una finestra a parte con misure ×1,41) | Sì (nessun PNG di Logic in questa condizione: solo coerenza con l'AX) | — |
| Menu locali | Modifica/Funzioni/Vista della griglia in `llmenus.rs` (Mb): Modifica = menu della barra con le voci delle celle (Celle mute, Cella successiva, Mostra Flex Pitch/Time, Unisci regioni e riempi cella, Su cella MIDI, In cella motivo…); Funzioni e Vista nuovi, scorciatoie del dump che non coincidono con un comando di Sonora rispondono anche da tastiera | Sì: Funzioni e Vista aperti a schermo, voci/stati/spunte come nel JSON | `menu_locali_live_loops_come_logic` (0 differenze; eccezioni: Trim letto come voce, voci che dipendono dal progetto del dump) |
| Menu contestuale cella vuota | Aggiungi file audio… (Ctrl+Maiusc+I, importa il file nella cella senza rinominare la traccia), Crea cella, Registra nella cella (Alt+R, nuovo tasto), Incolla, Interrompi riproduzione cella ✓, Registrazione ▸ Modalità (Sostituisci, [Unisci solo strumenti], Registrazioni) / Lunghezza registrazione (Lunghezza cella, Automatico misure/battiti) / Azione fine registrazione | Sì (voci e scorciatoie; la spunta è resa con l'evidenziazione delle voci di egui come negli altri menu Mb, non con ✓) | `menu_contestuale_cella_vuota_come_logic`, `opzioni_di_registrazione_dal_menu_della_cella`, `aggiungi_file_audio_riempie_la_cella` |
| Predefinite di registrazione | Modalità predefinita Registrazioni (prima Sostituisci), Automatico (misure), Riproduci cella | — | sì |
| Inspector | Riga «Cella: Cella audio vuota» / nome della cella con la griglia in primo piano | Sì | — |
| Comportamento | Crea cella MIDI dal menu, clic sull'icona: il trasporto parte, la cella suona dalla battuta successiva con l'anello di avanzamento, la regione della traccia nell'area Tracce si spegne, scena attiva in blu | Sì | test esistenti di `liveloops` |
| Progetto Live Loops | Tessera già funzionante; ora crea Audio 1 + strumento (B-001), griglia a tutta larghezza con fuoco, Browser Loop | No (solo test) | `progetto_live_loops_come_logic` |

Residui della sessione 15:
- Zoom griglia: manca lo slider che compare tenendo premuto il pulsante (solo acceso/spento).
- Vista ▸ Link: stato memorizzato e spuntato, nessun effetto (come nell'area Tracce).
- Su Windows ⌃ e ⌥ diventano entrambi Alt: alcune scorciatoie dei menu locali coincidono (es.
  ⌃⌥⌘M «Su cella MIDI» = Ctrl+Alt+M di Silenzia; ⌃⌥⌘R Righello secondario = Abilita
  registrazione). Il menu mostra il tasto di Logic ma il tasto resta al comando di Sonora.
- Menu contestuale delle celle piene, delle scene e delle colonne vuote: non ci sono dump, restano
  quelli della sessione precedente.
- Icona ≡R e ◁▶: disegnate a mano, tratto leggermente diverso dal PNG.

## Sessione 16 — bug segnalati il 28/11 (11 punti)
Condizioni: Xvfb 2560×1440, finestra 1440×900 a (0,30), `SONORA_FAKE_OUTPUT=1`, `LANG=it_IT.UTF-8`,
display 106. Progetti: `Demo.sonora`; fixture `fixture_pianoroll` con `SONORA_FIXTURE_AUDIO=file`
(nuova: importa un file audio in Audio 1 per provare lo Zoom forma d'onda). Fonti: manuale
(«Mostrare le curve di automazione» pp. 622–625, «Aggiungere punti di automazione» p. 631,
«Zoom automatico dell'area tracce» p. 292, «Zoom delle forme d'onda» p. 297, «Usare
l'automazione nella Partitura», «Mostrare le tracce globali nella Partitura»), AX
`base_principale*_IT.json` (Bnc, M/S), PNG `pianoroll_finestra_default_regione_vuota`,
`mixer_menu_locale_Vista_aperto`, `contestuale_liveloops_cella_vuota_sub_Registrazione_Modalita`.

| # | Cosa | Verificato a schermo | Test |
|---|---|---|---|
| 1 | Automazione nelle intestazioni: riga in fondo all'intestazione (22 pt), allineata al nome (x +71) e al bordo destro dei controlli, senza uscire dal riquadro; nome, icona e M S R I restano disposti nell'altezza della traccia. Pulsante Automazione (Traccia/Regione, icona disegnata), menu Modalità con i colori del manuale (Read: verde su grigio senza dati, bianco su verde con dati; Touch senape, Latch arancione, Write viola), menu Parametro con il pulsante On/Off che compare passandoci sopra (curva silenziata grigia e non letta: `Track::auto_muted`) | Sì (prima: «Traccia» sotto il numero, «Volume» fino al bordo) | — (misure esatte: nessun PNG/AX di Logic con l'automazione visibile, in attesa dell'audit) |
| 2 | Zoom forma d'onda: clic = acceso/spento (pulsante blu, ampiezza ×2 attorno allo zero, tagliata alla regione, dissolvenze invariate); tenendolo premuto compare un cursore verticale (1×…16×), trascinando si regola | Sì (audio a −16 dB: spento, acceso, cursore a ~10×) | `zoom_forma_d_onda_ingrandisce_l_ampiezza` |
| 3 | Zoom automatico orizzontale: le regioni (battuta 1 → fine dell'ultima) riempiono la larghezza delle corsie a ogni larghezza (prima usava la fine del progetto, 64+8 misure, e restava al minimo) | Sì | `zoom_automatico_orizzontale_riempie_la_larghezza` |
| 4 | Spegnendo gli zoom automatici torna lo zoom di prima (pt per battito e scorrimento / altezza tracce); uno zoom manuale con lo zoom automatico acceso lo spegne e resta quello scelto. Il manuale non descrive l'effetto dello spegnimento: scelta di Sonora | Sì (H, V, entrambi spenti → vista iniziale) | `zoom_manuale_spegne_lo_zoom_automatico` |
| 5 | Mixer e Inspector: Bnc e R/I non spostano più la riga M/S (figlia senza allocazione) e c'è lo stacco di 2 pt fra fondo del fader e M/S. Mixer: Bnc 818…835, M 838…855, nome 861 in tutte le strisce; Inspector: Bnc 827…844, M 847…864 = AX | Sì (colonne di pixel uguali all'AX) | — |
| 6 | Piano roll con i nomi della batteria: inspector mai sotto 187 pt (PNG), tastiera 22 + nomi 120; nell'area editor della finestra principale prima l'inspector scendeva a 134 e i controlli si schiacciavano | Sì (inspector 187, nomi fino a 329 come nel PNG) | `colonne_del_piano_roll_della_batteria` |
| 7 | Piano roll, zoom orizzontale automatico: adatta la regione alla larghezza; spento torna lo zoom di prima; Ctrl+rotella, strumento Zoom e cursore lo spengono (prima Ctrl+rotella veniva annullato al fotogramma dopo) | Sì (spento → zoom precedente, acceso → regione intera) | `zoom_automatico_del_piano_roll` |
| 8 | Automazione: trascinare un punto lo sposta senza lasciare copie (prima ogni fotogramma lasciava un punto: gli «altri punti» erano ricalcolati dalla corsia già modificata). Come nel manuale: curva vuota → il primo clic mette un punto all'inizio del progetto con il valore attuale; clic sulla curva o con la Matita = punto nuovo; clic sullo sfondo = deseleziona; doppio clic sullo sfondo = punto nuovo; trascinare con la Matita disegna più punti | Sì (punto aggiunto e trascinato: 2 punti, linea dritta) | `trascinare_un_punto_lo_sposta_senza_crearne_altri` |
| 9 | Partitura lineare: colonna di chiave/armatura/metro proporzionale allo zoom (100 pt con sp 11 come nel PNG): allo zoom massimo la chiave di violino non copre più il metro | Sì, solo dopo la correzione (zoom massimo: chiave 20…88, 4/4 da 118) | `chiave_armatura_e_metro_non_si_sovrappongono`, `partitura_lineare_come_logic` |
| 10 | Partitura: Tracce globali (vista lineare, sotto il righello, con le misure allineate a quelle della partitura: corrispondenza tick → x delle misure, `timeline::with_warp`) e Automazione (corsia sotto la partitura per la prima traccia mostrata, controlli in fondo all'inspector della Partitura o nella corsia) | Sì (Arrangiamento/Marcatore/Ritmo/Metro/Accordo e corsia Volume) | — |
| 11 | Menu: le voci spuntate hanno il ✓ (disegnato) in una colonna a sinistra riservata in tutte le voci, senza evidenziazione: `Mb`, `theme::{sel_label, sel_value, check_box, btn, menu_btn, selb, btnw, menu_check}` (fuori dai menu restano i widget di egui) | Sì (Vista dell'area tracce, contestuale, Modalità automazione) | parità menu invariata |

Residui della sessione 16:
- Automazione nell'intestazione: posizione, ordine e misure dei tre controlli dedotti dal manuale
  (nessun PNG/AX di Logic con l'automazione visibile); in attesa dell'audit.
- Zoom forma d'onda: ampiezza predefinita (2×) e limiti del cursore (1…16×) non documentati.
- Effetto dello spegnimento degli zoom automatici: il manuale non lo descrive (Sonora ripristina
  lo zoom di prima).
- Partitura: tracce globali solo nella vista lineare (manuale); la corsia di automazione mostra la
  prima traccia visualizzata. Nessun PNG di Logic di queste viste.
- Menu: le intestazioni di sezione (etichette disattivate) non hanno il rientro della colonna ✓.

## Sessione 17 — plug-in con i dati esatti dell'audit (`plugin_params/`): Compressor
Condizioni: Xvfb 2560×1440 (display 107), `SONORA_OPEN_COMP=1`, `SONORA_FAKE_OUTPUT=1`,
`LANG=it_IT.UTF-8`, `Demo.sonora`; finestra del plug-in spostata a (1460,0). Confronto con lo
stesso ritaglio: contenuto di Sonora da y 58 (sotto l'intestazione comune) contro il PNG di Logic da
y 90 (sotto barra del titolo e intestazione). Fonti: `plugin_params/Compressor*.json`,
`screenshot/editor/Compressor/*.png`, `screenshot/plugin_Compressor_controlli_default.png`, manuale
Effects pp. 89–93.

| Cosa | Verificato a schermo | Test |
|---|---|---|
| Parametri: 25 parametri nell'ordine della vista Controlli, nomi inglesi anche in italiano, stessi passi di Logic (Threshold 101, Ratio 86, Attack 101, Release 120, Make Up 111, Knee 11, Limiter Threshold 101, Frequency 124, Q 21, Mix 201, Input/Output Gain 121), testo di ogni passo dalla scansione, default del preset di Logic (Ratio 2.1:1, Release 51 ms, Frequency 7040 Hz, Mode LP, Q 1.00, State Off, Peak/RMS RMS, Max, Meter, Output). Tabelle generate (`engine/data/plugin_params/gen_logicpar.py` → `engine/src/logicpar_data.rs`); `AudioFx::set_param` aggancia ogni valore al passo più vicino (le rampe anti-clic del motore usano `set_param_raw`, senza gradini), quindi automazione, trascinamenti e ⌥-clic danno gli stessi valori di Logic | — | `logic_plugin_params::compressor_parametri_come_logic` (confronto completo con JSON e scansioni, 0 scarti) |
| Automazione: curva lineare rispetto al passo interno, testo dei valori come nella vista Controlli | — | (via `logicpar`, coperto dal test sopra) |
| DSP: Peak/RMS e Side Chain Detection Max/Sum nel rilevatore; State Off (nessun filtro) / Listen / On; Gain del filtro solo in Par EQ e Hi Shelf; limitatore vero (attacco istantaneo, rilascio 50 ms, uscita mai sopra la soglia); Distortion Soft/Hard/Clip come nel manuale; Auto Release dipendente dal programma su tutti i circuiti; Knee assente in Studio VCA/FET e Classic VCA, Attack/Release assenti in Classic VCA (senza effetto, come i controlli nascosti) | — | `compressor_ogni_parametro_ha_effetto`, `compressor_rapporto_e_soglia_come_il_manuale` (−20 dB, 4.1:1, picco a −16 dB → −3 dB) |
| Editor Platinum Digital, vista Meter: pannello 1028 × 706 pt, pulsanti dei circuiti (82 pt ogni 84), Side Chain/Output, misuratori (barra 9 pt, scala +3…−60 ogni 36 pt, campo −∞ dB), VU (arco r 381 dal centro 445,708,5, tacche e ago misurati), manopole grandi r 41,5 e piccole r 29 con corsa ±150° lineare sul passo, scale all'angolo del passo del valore, Auto Gain, AUTO, Limiter, Distortion a 4 scatti, Mix, Output Gain, barra del nome | Sì (posizioni di tutti gli elementi coincidenti; differenze residue: grana spazzolata del fondo e del display non riprodotta, riflessi delle manopole più semplici) | `plugui::comp::*` |
| Editor, vista Side Chain (DETECTION, FILTER, Frequency, Mode a 5 scatti, Q, Gain grigio) e vista Graph (curva −40…0, storico, barra) | Sì | — |
| Vista Controlli (`plugui/controls.rs`): righe ogni 30 pt, campo con ▾ ▴, cursore 316…403 con pomello r 10, menu, pulsanti di opzione, caselle, titolo «Side Chain Filter», Gain e Gain Reduction disattivi; unità tolta quando il testo non entra nel campo («7040.0») | Sì (righe, campi, testi e pomelli alla stessa posizione) | `plugui::controls::*` |
| Comportamento: ⌥-clic = default (manopole, campi, cursori, pulsanti, menu); doppio clic = si scrive il valore (va sul passo con il numero più vicino); trascinamento verticale (Maiusc = fine), cursore orizzontale, ▾/▴ = un passo; clic sulle manopole a scatti = scatto successivo | Parziale (clic sui pulsanti e cambio vista provati a schermo) | `scrivere_un_valore_va_sul_passo_giusto` |

Residui della sessione 17:
- Altri 6 circuiti: colori del pannello, del display, delle etichette e delle manopole campionati
  dai PNG `circuito_*.png` e controlli nascosti corretti (Knee, Attack, Release), ma stessa
  disposizione e stesso disegno del Platinum: manopole a barra/zigrinate, LED dell'Auto Gain,
  pulsanti tondi rossi dello Studio VCA ecc. non disegnati. Non 1:1.
- Grafico: il gomito di Logic con Knee 0,7 è più largo di quello di Sonora (curva diversa sotto
  soglia); la legge esatta del Knee non è nell'audit.
- View Select: le opzioni non sono nel dump (dedotte dai pulsanti Side Chain/Output). Gain del
  filtro: intervallo −24…+24 a passi di 0,5 dal default 48 = 0.0 dB e dall'Editor (AX non lo dà).
- Vista Controlli: dopo «Gain» il PNG è tagliato; ordine e titoli di Mix, Gain Reduction,
  Input/Output Gain, Display/View Select presi dal JSON, senza verifica a schermo.
- Carattere dei circuiti: dal manuale (descrizioni qualitative), non misurato (servono i WAV di prova).
- Channel EQ, ChromaVerb, Tape Delay: non fatti in questa sessione (dati pronti in
  `engine/data/plugin_params/`, il generatore va esteso).

## Sessione 18 — bug del 04/12 e Channel EQ con i dati esatti dell'audit
Condizioni: Xvfb 2560×1440 (display 108), `LANG=it_IT.UTF-8`, `SONORA_FAKE_OUTPUT=1`; progetto di
prova `fixture_pianoroll` (Audio 1, strumento, Drummer) per il Piano roll e la barra dei menu;
`SONORA_OPEN_EQ=1` + `Demo.sonora` per il Channel EQ (finestra spostata a 1460,0; contenuto di
Sonora da y 58 contro il PNG di Logic da y 90).

### Bug del 04/12
| Cosa | Verificato a schermo | Test |
|---|---|---|
| Piano roll della batteria: la tastiera stretta (22 pt, neri 10, colonna dei nomi 120, righe 16 pt) è **quella di Logic** (`pianoroll_finestra_default_regione_vuota.png` contro `…_DeluxeClassic.png`: Logic restringe la tastiera sulle tracce di batteria); misure confermate al pixel. Corretti invece due errori trovati nel confronto: le righe (colonna dei nomi e griglia) seguono i tasti bianchi/neri e non la presenza del nome (Tambourine/F# #1d1d1d, riga vuota del G #212121/#262626); linee Si/Do e Mi/Fa anche sulla batteria (colonna dei nomi #2d2d2d, griglia fuori regione #313131/#2b2b2b); testo dei nomi #797979 (era #8c8c8c) | Sì (finestra Piano roll, ritaglio 3× affiancato al PNG: righe, tasti, nomi e linee coincidenti) | `piano::drum_cols_tests` |
| Barra dei menu principale come macOS: 13 pt, 10 pt per lato senza spazio fra i titoli (distanza fra i testi 20–22 px), titoli alti 24 pt (testo centrato), nessuna evidenziazione al passaggio del mouse, pillola grigio chiaro semitrasparente (bianco 33 %, #c3c3c3 sul fondo) alta 20 pt con estremità tonde sul menu aperto, testo che resta scuro; passaggio da un menu aperto all'altro col solo mouse invariato; fondo #a5a5a5/#c2c2c2 invariato; voci dei menu invariate | Sì (riposo, passaggio del mouse, menu aperto, cambio di menu col mouse) | `menumodel::bar_title_tests::barra_dei_menu_come_macos` + `menumodel::parity::*` |

### Channel EQ
Fonti: `plugin_params/ChannelEQ*.json`, `screenshot/editor/ChannelEQ/*.png` (+ `analisi.json`,
`stati.json`), `plugin_ChannelEQ_controlli_*.png`, manuale Effects pp. 113–119.

| Cosa | Verificato a schermo | Test |
|---|---|---|
| Parametri: 46 nell'ordine della vista Controlli (nomi inglesi, «Master  Gain» con due spazi), passi e testi dalle scansioni (frequenza 1051 a tratti, guadagno 481, Q 128 geometrico 0,1·1000^(i/127), Q degli shelf 53 = 0,1·20^(i/52), testo del Q a 2 cifre significative: la legge riproduce tutte le scansioni), pendenze 6/12/18/24/36/48, Analyzer Top +20…−40, Decay 0…30 dB/s, Scale Shift −5…+5; default del preset di Logic (Low Cut 20 Hz 12 dB/Oct Q 0,71 spento, Low Shelf 75 Hz Q 1,00, Peak 100/250/1040/2500 Hz Q 0,60/0,30/0,41/0,20, High Shelf 7500 Hz, High Cut 20000 Hz 24 dB/Oct spento, Analyzer Post/Peak/Medium, Q-Couple Asymmetric Medium, Linear 30 dB). `gen_logicpar.py` esteso (`channel_eq()`), motore con i nuovi indici 33–45; progetti vecchi dell'EQ a 3 bande: frequenze di allora conservate | — | `logic_plugin_params::channel_eq_parametri_come_logic` (0 scarti su tutte le scansioni, giro motore→passo→testo, aggancio dell'automazione al passo) |
| Vista Controlli generica: righe, campi, cursori, menu, pulsanti di opzione e caselle; scorre con il titolo fermo come in Logic | Sì (inizio e fine della lista affiancati ai due PNG: righe, testi e pomelli coincidenti entro 1 pt) | `plugui::controls::*` |
| DSP: campane e shelf con le formule del prototipo misurate sui PNG (Q dello shelf = 0,726·Q di Logic; campana: errore medio 0,1 dB); tagli Butterworth di ordine 1–8 (−3 dB alla frequenza a tutte le pendenze, come i PNG 08_*; il Q di Logic scala l'ultima sezione); Gain-Q coupling misurato per Asymmetric Medium (Q·(1+c·√|dB|), c 0,095 aumenti / 0,565 tagli: +12 dB Q 0,10 → 0,133, +24 dB Q 0,30 → 0,439, −24 → 1,13); HQ = sovracampionamento ×2 reale (mezza banda 31 coeff.); Master Gain applicato anche all'EQ della channel strip (prima mancava) | — | `channel_eq_ogni_parametro_ha_effetto` (ogni parametro audio cambia l'uscita, quelli di vista no), `channel_eq_curve_come_logic`, `chaneq::tests::*` |
| Analizzatore: FFT 2048/4096/8192 punti, 240 bande log 20 Hz–20 kHz, Peak (bin massimo) o RMS (media), decadimento in dB/s (0 = tiene il picco), Pre/Post EQ, acceso solo se Analyzer On; scala sinistra da Analyzer Top per Analyzer Range | Sì (riproduzione di Demo: curva grigia sotto l'EQ, scala 0…60) | `channel_eq_analizzatore` (−6 dBFS letti −6 dB, Pre/Post, Decay 10/30/0 dB/s, Mode, Resolution) |
| Editor 1028 × 445 (+90 di intestazione di Logic): icone delle bande a 54+118·n, grafico 38…941 log (1 kHz a 549, 300,5 pt/decade), scala destra ±15 (8,2 pt/dB, 0 a 257), sinistra 0…60, etichette delle frequenze, campi 78×20 a y 393/414/435 (spente grigie), fader Gain (0 dB a 257,5, +24 a 134 come il PNG 10), pulsanti Analyzer POST / Q-Couple / HQ, barra del nome #262626; colori campionati (fondo per fasce, testo dei campi #7d97b2, scale #778fa9/#5a6f87, riempimento) | Sì (stessi ritagli: posizioni coincidenti; 7 % dei pixel con differenza > 40, dovuta alla trama a punti del fondo resa con punti semplici) | `plugui::chaneq::tests::geometria_come_il_png` |
| Comportamento: trascinamento delle bande nel grafico (frequenza+guadagno; ⌘ un asse; ⌥⌘ Q e frequenza; tagli: in verticale la pendenza; linee del Q e del guadagno sulla banda selezionata; rotella = Q; trascinare una banda spenta la accende; clic sul fondo deseleziona); ⌥-clic = default (banda, campi, icone, pulsanti, fader, scale); doppio clic sui campi = si scrive il valore; trascinamento verticale dei campi (Maiusc fine); EQ Scale Shift trascinando la scala destra (e la sinistra ad analizzatore spento), Analyzer Top sulla sinistra; menu col clic destro (grafico: scala e Visualize Master Gain; scale: modo/Analyzer Range; Analyzer: Mode e Resolution; Q-Couple: Couple Mode); parametri estesi (Analyzer Decay) dal triangolo | Sì: trascinamento di Peak 2 (498 Hz, +6,1 dB, linee del Q, Confronta acceso), ⌥-clic su campo e su banda, doppio clic + «1000» + Invio, Scale Shift. Menu del clic destro e parametri estesi: no | `plugui::chaneq::tests::trascinamento_nel_grafico_e_tasti`, `scale_e_spostamento`, `scelta_della_banda` |
| EQ della channel strip (finestra «EQ»): stesso Editor e stessa vista Controlli | No | (stesso codice) |

Residui della sessione 18:
- Gain-Q coupling: misurato solo Asymmetric Medium; gli altri 6 modi sono scalati dal manuale
  (qualitativo), non misurati. Gli shelf non hanno coupling (PNG 06: stesso Q per +12 e −12).
- Warped: la legge della scala non è nell'audit (scelta una scala asinh); EQ Scale Shift: un
  passo = un quinto della mezza scala (Linear 30: 3 dB), non misurato.
- Analizzatore: nessun PNG di Logic con segnale; colori e trattamento delle bande basse dedotti.
  L'EQ della channel strip non ha l'analizzatore (solo il Channel EQ inserito negli slot).
- Icone delle bande e pomello del fader disegnati da zero, simili ma non identici al pixel; trama
  a punti del fondo approssimata.
- Colori delle bande nel grafico (rosso…rosa) dal manuale, non campionati (nessun PNG con una banda
  selezionata).
- Linear Phase EQ: stessi parametri secondo il manuale, ma la tabella di Logic non gli è ancora
  collegata.
- ChromaVerb e Tape Delay: non fatti.

## Sessione 19 — ChromaVerb e Tape Delay con i dati esatti dell'audit
Condizioni: Xvfb 2560×1440 (display 109), `LANG=it_IT.UTF-8`, `SONORA_FAKE_OUTPUT=1`,
`SONORA_OPEN_FX=<tipo>` (28 ChromaVerb, 23 Tape Delay: inserisce l'effetto nella prima traccia
audio, altrimenti nella prima) + `Demo.sonora`; finestra del plug-in spostata a (1460,0); contenuto
di Sonora da y 58 contro il PNG di Logic da y 90. Attenzione: nel Demo la traccia usata è
«Batteria» (non un'istanza mono come «Audio 1» dei PNG), quindi Width/Mono Maker/Spread restano
attivi a schermo; la regola dell'istanza mono è coperta solo dal codice.

### ChromaVerb
Fonti: `plugin_params/ChromaVerb*.json`, `screenshot/editor/ChromaVerb/*` (00_default, tutti_0/50/100,
analisi.json), `plugin_ChromaVerb_controlli_*.png`, manuale Effects pp. 310–316.

| Cosa | Verificato a schermo | Test |
|---|---|---|
| Parametri: 59 nell'ordine della vista Controlli; passi e testi dalle scansioni (Decay 201 a tabella, Predelay 1000, Mod Speed 228, frequenze 480 = 20·1000^(i/479) con testo a passi 1/2/5 della terza cifra — legge nuova, 0 scarti su entrambe le scansioni —, rapporti 0.10…2.00 x, Q 53/128 con la legge del Channel EQ, guadagni ±24 a 0,5); default del preset; Room Type nell'ordine di Logic (Strange Room prima di Airy) mappato sulle stanze del motore. Motore: `ChromaExt` (indici 40–58: picchi del Damping EQ, accensioni/ordini/Q dell'Output EQ, Visualizer). Width (0…150 % lineare: il cappuccio di 100 % è al 66,4 % della corsa nel PNG DETAILS), Mono Maker (Off/On) e Mono Maker Freq (20…500 Hz) **non misurati** (istanza mono nel dump) | — | `chromaverb_parametri_come_logic` (0 scarti, > 2000 confronti, default di `_default.json`, giro motore→passo→testo, aggancio dell'automazione) |
| DSP nuovo (circuito di 8 linee con matrice di Householder): in ogni linea il Damping EQ (4 bande) dà il tempo di decadimento Decay × rapporto(f); Freeze (ricircolo senza perdite, ingresso chiuso); Predelay e Predelay/Decay Sync (divisione del tempo più vicina); Attack a volume (Theatre, Dense Room, Smooth Space, Reflective Hall, Strange Room, Airy) o a densità (le altre) come nel manuale, che riparte dopo 100 ms di silenzio; Size, Density, Distance (energia precoce/tardiva e prima riflessione), Early/Late, 14 stanze con carattere diverso (dimensione, diffusione, riflessioni, colore, modulazione); Quality Low/High/Ultra (lettura senza interpolazione, lineare, cubica); Mod Speed/Depth («off» a 0)/Source/Smoothing (satura seno e rumore, smussa il casuale); Width e Mono Maker; Output EQ a 6 bande sul segnale complessivo (manuale p. 314) | — | `chromaverb_ogni_parametro_ha_effetto` (59 casi + 14 stanze tutte diverse; Visualizer senza effetto), `chromaverb_decadimento_come_il_manuale` (T60 misurato: 1,0 s a 250/1000/4000 Hz, 2,0 s; shelf alto 0,50 x → 1,0 s a 8 kHz; shelf basso 2,00 x → 2,0 s a 80 Hz), `chromaverb_freeze_predelay_e_attack_come_il_manuale`, `effects::reverb::tests::chromaverb_*` |
| Curva del Damping EQ: bande come EQ con guadagno 20·log10(rapporto), Q delle campane × 0,707 e degli shelf × 0,726, bande **sommate come scostamenti** (misurato sulla curva arancio del PNG: errore medio 0,27 % del rapporto; prodotto: 0,6 %) | Sì (curva arancio e grigie sovrapposte al PNG) | `plugui::chromaverb::tests::geometria_come_il_png` |
| Editor MAIN 1028 × 706: fondo e vignettatura campionati, griglia (colonne 2…9×10^k, y 111…484), scale 20–200 % e secondi (Decay × rapporto), punti delle bande r 5,5, pulsante del visualizzatore, riquadro della stanza (menu dei 14 algoritmi), schede MAIN/DETAILS, manopole (r 34,5 e 42, ±150°, anello, arco e indice misurati), pulsanti nota, Predelay, Freeze, fader Dry/Wet, separatori | Sì (2,4 % dei pixel con differenza > 40: testi di Logic più sottili, ombre) | idem |
| Editor DETAILS: OUTPUT EQ con accensione, icone delle 6 bande con i colori del PNG, scala ±24 dB, curva **digitale a 48 kHz** (il High Cut 12 dB/ott a 10,4 kHz scende a −13 dB a 15,8 kHz come il PNG), riempimento, punti; Quality, Mod Speed/Depth, Mod Source (3 pulsanti), Smoothing, Early/Late (scale 0/100), Width, Mono Maker con accensione | Sì | — |
| Comportamento: trascinamento dei punti del Damping EQ (frequenza/rapporto, ⌥⌘ = Q, ⌥-clic = default della banda) e dell'Output EQ (guadagno; tagli: Q), clic sulle icone = banda accesa/spenta, campi della banda scelta sotto il grafico; manopole e fader: trascinamento (Maiusc fine), ⌥-clic = default, doppio clic sul valore = si scrive (ora con il testo **selezionato**, anche nella vista Controlli e negli altri Editor) | Sì: trascinamento di Decay (5.80 s), ⌥-clic su Decay (1.10 s), doppio clic + «250» su Predelay, trascinamento del punto Low Peak (690 Hz, 0.64 x). Output EQ col mouse, menu della stanza e di Quality: no | `trascinamenti_e_tasti` |
| Vista Controlli: generica; Mono Maker (cursore a due stati) come campo largo «Off»; Width/Mono Maker disattivi sull'istanza mono. Corretto un errore della vista che scorre: 4 pt di spaziatura di egui dopo il titolo spostavano tutte le righe (anche nel Channel EQ) | Sì (righe, campi, testi e pomelli coincidenti; Width/Mono Maker attivi perché la traccia non è mono) | `plugui::controls::*` |

### Tape Delay
Fonti: `plugin_params/TapeDelay*.json`, `screenshot/editor/TapeDelay/*` (00_default e ogni controllo a
0/25/50/75/100 %, sweep.json; **vista al 75 %**, quella predefinita), `plugin_TapeDelay_controlli_default.png`,
manuale Effects pp. 76–77.

| Cosa | Verificato a schermo | Test |
|---|---|---|
| Parametri: 19 come la scheda (Feedback 0…600 % a tratti, High/Low Cut 120 = 20·1000^(i/119) con i testi della scansione, Note 17 valori, Deviation −34…+50 %, Smoothing 0…1000 ms, Flutter/LFO, Clip Threshold −20…+20 dB, Sync Time 1801 passi a tabella con il passo 900 = 0.25 esatto, Tape Head Mode); default del preset. Delay Time: massimo non valido nel dump → ms = (i+1)/10 fino a 2000 ms (dal default 6665 = «666.6 ms», **ipotesi**); Spread: nessun dato → −100…+100 (l'Editor mostra «0» a ore 12), **ipotesi**. Motore: indici nuovi 18 Sync Time e 19 Note (Note scrive anche Sync Time) | — | `tape_delay_parametri_come_logic` (> 3000 confronti, 0 scarti; Note → Sync Time) |
| DSP: Tempo Sync = Sync Time × 4 beat al tempo, con Deviation; Delay Time libero; Feedback fino al 600 % tenuto dalla saturazione (Clip Threshold −20…+20 dB nel loop); Low/High Cut nel loop; LFO e Flutter (0 Hz ammessi) levigati da Smoothing in ms; Tape Head Diffuse (filtro e flutter più marcato); Freeze; Spread (negativo = lati scambiati); Dry/Wet; linea fino a 9 s per le note lunghe | — | `tape_delay_ogni_parametro_ha_effetto` (19 + 1 casi), `tape_delay_come_il_manuale` (1/4 a 120 BPM = 500 ms, Deviation +10 % = 550 ms, 250 ms libero, Feedback 0 % una sola eco, 100 % i repeat restano, 600 % sotto controllo), `effects::tape::tests::*` |
| Editor (772 × 539 al 75 %, 1029 × 719 al 100 %): fondo sfumato, titoli delle sezioni, linee, manopole (r 26,5 e 30, ±150°, anello nero, arco verde), Tempo Sync, Delay Time con note e punti delle divisioni intorno (con Tempo Sync), Note, Deviation, :2/x2, Smoothing, Clip Threshold, Spread, Tape Head Mode, Low/High Cut su un cursore a due maniglie, Feedback, Freeze, LFO/Flutter, fader Dry/Wet, barra del nome | Sì, alla vista 75 % (4,4 % dei pixel con differenza > 40: glifi delle note e testi; Delay Time mostra 500.0 ms perché il Demo è a 120 BPM, il PNG a 110) | `plugui::tapedelay::tests::*` |
| Comportamento: trascinamento delle manopole (Feedback 91 %), ⌥-clic (Feedback 61 %), Tape Head Diffuse, Freeze ON, Tempo Sync spento (la manopola passa a Delay Time), clic sul punto della nota (1/16 puntata, 187.5 ms, Deviation azzerata), trascinamento delle maniglie Low/High Cut e della barra fra le due, doppio clic su Wet + «75» | Sì (tutti quelli elencati). Menu Note, :2/x2 col mouse: no (:2/x2 solo test) | `note_e_deviation` (Note lascia Deviation, :2 e x2) |
| Vista Controlli: righe come il PNG con **Halve Time / Double Time** (pulsanti che il dump non elenca), Spread nascosto sull'istanza mono, Delay Time disattivo con Tempo Sync, altezza 762 di Logic (scorre) | Sì (righe, campi e pomelli coincidenti; Spread visibile perché la traccia non è mono) | — |

Residui della sessione 19:
- ChromaVerb: Width, Mono Maker e Mono Maker Freq: intervalli e testi non misurati (dump su istanza
  mono). Visualizzazione in tempo reale del grafico (Visualizer) non disegnata: il pulsante cambia solo
  il parametro. Legge esatta del Decay fra i testi ripetuti (es. «1.10 s» per 7 passi) non nota:
  valori distribuiti in scala log. Carattere delle 14 stanze e scala di Attack/Size/Density/Distance
  dal manuale (qualitativo), non misurati (servono i WAV). Il Damping EQ è sommato come scostamenti
  (misurato sul grafico); la risposta del motore è vicina ma non identica fra le bande.
- ChromaVerb, vista Controlli: in Logic la parte che scorre finisce circa 30 pt più in alto (spazio
  vuoto in fondo); in Sonora arriva al bordo.
- ChromaVerb/Tape Delay: la finestra non sa se l'istanza è mono nel motore (Sonora elabora sempre in
  stereo); la regola «istanza mono» vale solo per la UI (traccia audio con ingresso mono).
- Tape Delay: Delay Time (passo e massimo) e Spread (intervallo, testo) sono ipotesi; Sync Time fra
  i testi ripetuti distribuito in scala log (esatto solo il passo 900 = 0.25); le altre note del menu
  cadono sul passo più vicino al loro valore, non verificato contro Logic.
  Pendenza dei filtri del loop (1 polo) e carattere di Clean/Diffuse non misurati. Vista predefinita
  al 75 % non impostata da sola (la Vista di Sonora è unica per tutti i plug-in).

## Sessione 20 — Step sequencer

Fonti: `screenshot/stepsequencer_motivo_libreria_1440x900.png`, `ax/finestre/stepsequencer_motivo_libreria_1440x900_IT.json`
(editor da x 649, y 571), `ax/menu/locale_IT_stepsequencer_{Modifica,Funzioni,Vista}.json`,
`popup_IT_stepsequencer_riga_{direzione,risoluzione}.json`, `ref/key_commands_IT.txt` (sezione Step sequencer), manuale
pp. 695–731. Il PNG `stepsequencer_popup_risoluzione_aperto.png` non contiene il popup (ritaglio della Libreria): il
popup Frequenza è confrontato solo con il dump. I ritagli `screenshot/velocity/v001–v127` sono note del Piano roll alle
127 velocity (già coperti da `colori_velocity_come_logic`), non servono allo Step sequencer.

Codice: modello e riproduzione in `engine/src/stepseq.rs` (spostato da `mix.rs`, riesportato); UI in `app/src/stepseq.rs`
(nuovo); `stepeditor.rs` tiene solo l'Editor step a corsie, la creazione delle regioni motivo e le scale; instradamento in
`piano.rs`; tasti in `editorparity::local_menu_keys`; MIDI per Apprendi/registrazione in `midi.rs` (`ss_tap`).

Prova a schermo: finestra 1028×900 (editor largo 791 come nel PNG, da x 237), progetto scritto dal test ignorato
`stepseq::tests::scrivi_progetto_di_prova` (traccia batteria con regione motivo del kit, 23 righe come il dump).

| Cosa | Verificato a schermo | Test |
|---|---|---|
| Geometria: titolo, barra 37, riga dei controlli del motivo 37, righe 49 (Zoom verticale 0,58), intestazioni 367, celle 24×49 da x 1026 con stacco di 4 pt ogni 4 step, box 686…725, separatori 730, ombre 1016–1018 e 682–684, barra di scorrimento | Sì: righe, step, separatori e ombre **allo stesso pixel** del PNG; differenza > 40 sul 4,8 % dei pixel dell'editor (griglia 0,8 %, intestazioni 8,7 %: icone del kit e pesi dei caratteri) | `geometria_e_colori_come_il_png` |
| Colori: fondo #474747/#3d3d3d/#525252 (selezionata)/#1c1c1c/#333333, controlli #4e4e4e e #585858, testo modalità #c4c4c4, nome regione #a18aff su #2b2b2b, lunghezza #454545, Out MIDI verde; step spento = tinta dell'icona con S 0,625 V 0,188 (cassa #30122a, rullante #302412 esatti ±1), acceso S×0,96 V 0,79 (#c97c10 ±6), bordo nero e anello bianco dello step selezionato | Sì | idem |
| Intestazione della riga: freccia sotto-righe, icona del kit (disegnata), nome con frecce, «Attivo/Non attivo» a destra (disattivato), M/S, frequenza, direzione, ruota, riduci/incrementa, casuale, cancella (attivo solo con valori diversi dal default) | Sì (posizioni misurate al pixel); icone cassa/rullante simili ma non identiche; colori degli altri elementi del kit **ipotesi** | `geometria…`, `modifica_degli_step_e_menu` |
| Barra: Modifica/Funzioni/Vista, Browser motivi/Inspector, MIDI In/Out (Out acceso), Mono, Registrazione dal vivo, Anteprima, Zoom verticale automatico, Zoom verticale, Ampiezza dello step (disattivata se tutto entra) | Sì | — |
| Selettore della modalità di modifica: assente a 791 pt come nel PNG; compare solo con l'editor largo (posizione e larghezza **ipotesi**) | Sì (assente a 791; presente a 1203) | — |
| Menu locali Modifica, Funzioni, Vista: voci, ordine, separatori, sottomenu, attive/disattivate, spunte e scorciatoie come il dump (nome «Designer drum machine» → «Batteria elettronica») | No (solo il dump) | `menu_locali_step_sequencer_come_logic` (0 differenze) |
| Popup Frequenza (23 voci in 3 gruppi, ✓ su /16) e Direzione (7 icone, ✓ avanti, scorciatoie ⌃ → Ctrl+Alt) | Direzione sì (icone, ✓, scorciatoie); il popup si apre sopra/sotto il pulsante come i menu di egui, non centrato sulla voce come in macOS | `popup_della_riga_come_logic` |
| Clic e trascinamento: accende/spegne (dipinge su più step), Maiusc-clic seleziona, ⌘(Ctrl)-clic accende in ogni modalità, trascinamento verticale dei valori con il valore sopra lo step, ⌥⇧ rampa, ⌘⌥ legature, Legatura sul bordo destro/sinistro, Loop (estremo più vicino, trascinamento su altre righe), Salta | Sì: clic, pittura, Maiusc-clic, trascinamento Velocity (77), cornice Loop. Rampa e legature: solo test del modello | `ruota_incrementa_rampa_e_legature` |
| Modalità di modifica (11 + Attivo/Non attivo), valori: Velocity 1–127 (automazione 0–127), Gate %, Nota ±12, Ottava −2…8 assoluta, Ripetizione 1–16, Probabilità, Scarto ±50 %, Frequenza step **per step**, Salta; riga «Melodico» quando gli step cambiano nota | Velocity, Loop sì | `valori_delle_modalita_e_cancella` |
| Sotto-righe: freccia, default per tipo (kit: Velocity + Ripetizione nota; melodica: Nota + Ottava come il manuale; altre **ipotesi**), menu della modalità con le modalità già usate disattivate, + / − sul bordo sinistro | Sì (apertura, controlli) | `modifica_degli_step_e_menu` |
| Motore: direzioni (Ping pong ripete gli estremi e raddoppia la lunghezza, Pendolo no — prima erano invertiti), Mescola, Vagare, Casuale; frequenza motivo/riga/step (23 valori), Salta senza tempo, Legatura che allunga e non riattacca, Gate, Legato (+1 tick), Scarto, Swing 8/16, Ripetizione nota con rampa/curva/distribuzione, Probabilità fissata alla modifica, Condizione (Sempre/Ricorrenza/Primo/Ultimo loop), canale MIDI e articolazione per step, lunghezza musicale come mcm delle righe | — | 11 test `step_sequencer::*` (engine) |
| Lunghezza motivo: gli step aggiunti duplicano il motivo; menu in 4 sezioni (valori **ipotesi**) | Popup no | `lunghezza_musicale_e_lunghezza_del_motivo` |
| Ruota (riga, motivo, sotto-riga = solo i valori), Riduci/Incrementa (Attivo/Non attivo accende/spegne tutto, Legatura lega tutto tranne l'ultimo; anche trascinando), Rendi casuale (dialogo con clic destro: Probabilità o Scarto/Intervallo; rispetta Mono), Cancella | Dialogo sì | `ruota_…`, `mono_casuale_e_registrazione` |
| Funzioni: Opzioni registrazione dal vivo, Trasponi (disattivato sui kit come nel dump), Cancella step/riga/motivo, casuale, Archivia/Ripristina modello di default (il motivo nuovo della traccia lo usa) | No | `menu_locali…`, `modifica_degli_step_e_menu` |
| Vista: Zoom riga in evidenza, Browser motivi, inspector, Mostra valori (default «righe selezionate»), Colori righe (palette **ipotesi**), Ripristina colori, colore step per regione/riga, Ordina righe (4 criteri + crescente/decrescente) | Valori sulla riga selezionata sì | `modifica_degli_step_e_menu` |
| Inspector Motivo/Riga/Step (manuale pp. 723–729: lunghezza, loop, frequenza, 7 direzioni, Legato, Swing 8/16, tonalità e Nessuna trasposizione, canale, Latch/Slide; nome riga; On/Off, Probabilità, Condizione, Ricorrenza, frequenza, Salta, Nota, Ottava, Velocity, Gate, Legatura, Scarto, canale, Articolazione, Ripetizione, rampa, curva, distribuzione) | Sì (pannello Motivo); grafica **ipotesi** (nessun PNG) | via modello |
| Browser motivi: predefiniti (nomi inventati) e utente, Motivo/Modello, ricerca, Azione (Salva motivo ⇧⌘P, Salva modello ⇧⌘T, Nuova/Elimina cartella, Usa tonalità del progetto); sui kit applica le righe per nota | Sì (pannello); grafica **ipotesi** | — |
| Apprendi (aggiungi: pulsante rosso; assegna: ambra), registrazione a step con MIDI In (avanza al rilascio dell'ultima nota), registrazione dal vivo (Velocity, Lunghezza nota → Gate/Legatura, Quantizza → Scarto), Mono, Anteprima (ciclo sulla regione a progetto fermo) | No (senza tastiera MIDI sotto Xvfb) | `apprendi_e_registrazione_a_step`, `mono_casuale_e_registrazione` |
| Comandi da tastiera della sezione Step sequencer (⌘→Ctrl, ⌥→Alt, ⌃→Ctrl+Alt): modalità ⌃⌥S/V/G/T/N/O/L/R/F/A/K, direzioni della riga ⌃+ − P Y U \ J, ⌃↑↓, ⌃⇧+ −, ⌥⌘←→, ⌥⇧←→, ⌃⇧M/S, ⌘⌫, ⇧⌘R, ⌥I, ⌥O, ⌥Spazio, ⇧↩, ⇧⌘P/T, ⌥', ⌥⌘L, frecce e ' | Sì: ⌃⌥V (Velocity), ⌃⌥L (Loop), ⌥⇧I, ⌥⇧B | `comandi_da_tastiera` |

Residui della sessione 20:
- Collisioni di tasti dovute alla regola ⌃ → Ctrl+Alt: ⌃C/⌃V (Copia/Incolla riga) vincono su ⌃⌥C (Probabilità);
  ⌃⌥P/Y/U/J/\ (direzione del motivo) coincidono con quelle della riga e vanno alla riga; ⌃⌘→/← (sotto-righe) e
  ⌥⌘⌫/⌥⌘R non sono assegnati.
- Non misurati: colori degli elementi del kit diversi da cassa e rullante, valori del menu Lunghezza motivo, posizione
  e grafica del selettore della modalità con l'editor largo, inspector, browser, dialogo Rendi casuale, palette dei
  colori, altezze minima/massima dello Zoom verticale (30…63), sotto-righe di default per le righe normali, default di
  Velocity (100) e Gate (75 %) degli step, legge dello Swing (ritardo = swing % × metà unità).
- Le note delle 23 righe del kit sono numeri General MIDI scelti da Sonora (Sonora non ha un Drum Machine Designer);
  la batteria interna suona solo una parte di quelle note.
- Seguire la traccia Accordi / accordi della regione (gradi degli accordi) e MPE non sono implementati; il pulsante
  Altezza non esiste (nel PNG con il kit Logic non lo mostra).
- I modelli di default (Archivia come modello…) restano in memoria, non nel progetto.
- Anteprima: usa il ciclo e il trasporto del progetto (li ripristina allo stop) invece di un'anteprima indipendente.
- Il trascinamento delle intestazioni per riordinare le righe non è verificato a schermo.

## Sessione 21 — Crea nuova traccia, Scegli un progetto, menu Strumenti, editor Session Player

Fonti: `ax/finestre/dialogo_crea_nuova_traccia_{Audio,MIDI_dettagli,Motivo,SessionPlayer_Drummer}_IT.json`,
`dialogo_scegli_progetto_{nuovo_dettagli,recenti}_IT.json`, `screenshot/area_tracce_menu_strumenti_aperto.png` con
`ax/menu/locale_IT_area_tracce_strumento_clic_sinistro.json`, `screenshot/3tracce_editor_SessionPlayer_1440x900.png` con
`ax/finestre/3tracce_editor_SessionPlayer_1440x900_IT.json`; per l'aspetto dei due dialoghi (nessun PNG nell'audit) i JPG
`Audit_S4/s4_001…003`. Manuale pp. 54–60 (strumenti), 117–120 (nuove tracce), 332–352 (accordi), 403–436 (Session Player).

Prove a schermo con `GUI_D=111`, impostazione Vista ▸ Aspetto = chiaro (i JPG mostrano macOS chiaro; in scuro i fogli
usano la tavolozza scura). Progetto delle prove: test ignorato `sessionplayer::tests::scrivi_progetto_3tracce`.

| Cosa | Verificato a schermo | Test |
|---|---|---|
| Crea nuova traccia: foglio 930 × 633 (383 con Dettagli chiusi) centrato nella finestra, titolo, 4 schede 215 × 227 a passo 225, pulsanti di scelta 179 × 28 da y 160 a passo 34, cerchio colorato di 54 pt con icona (quella del Session Player cambia con Drummer/Bass/Keyboard), sottotipo scelto pieno nel colore della scheda o grigio nelle altre, triangolo e «Dettagli» a 19/37,304, riquadro 930 × 250 da y 323, menu 432 × 30 con il riquadro blu, caselle 14 pt, «Dispositivo: …» in grassetto con freccia (apre Impostazioni audio), ? a 19,592, campo numero 45 × 23 a 443,591, Annulla e Crea 74 × 22 a 755/837 | Sì (MIDI, Session Player, Audio; JPG s4_001 come riferimento) | `geometria_come_ax`, `foglio_centrato_e_invio_crea` |
| Contenuto e default dei Dettagli per tipo come i 4 dump (Strumento/Multi-timbrico 4 parti disattivate/Apri libreria ✓/Apri editor ✓ per il Motivo; Stile Drummer «Pop rock», Apri libreria ✗, Apri editor ✓; Audio: Crescente, Carica patch di default, Apri libreria, Monitoraggio, Abilita registrazione tutti ✗); Dettagli aperti; «Apri libreria» dell'Audio separato da quello di MIDI | Sì | `valori_di_default_come_ax` |
| Comportamento: Drummer → ritmo 110, regione 8 battute, Channel EQ + Limiter in insert (B-030), editor Session Player aperto col fuoco, Libreria chiusa (B-104); Motivo con «Apri editor» → step sequencer in basso; Audio: «Carica patch di default» = Channel EQ + Compressor (contenuto della patch: **ipotesi**), senza = nessun plug-in; ingressi crescenti; B-101 (ultima traccia eliminata → foglio con Annulla disattivato, Esc non chiude); B-102 (ricorda tipo e sottotipo); Invio = Crea; doppio clic su scheda/sottotipo = Crea; campo numero a tastiera | Drummer e Audio sì | `crea_drummer_come_logic`, `crea_motivo_apre_lo_step_sequencer`, `audio_patch_e_ingressi`, `ultima_traccia_e_ultimo_tipo` |
| MIDI esterno: disposizione dei controlli (nessun dump) | No (**ipotesi** dal manuale) | — |
| Scegli un progetto: finestra 1042 × 626 (932 con Dettagli; la finestra di avvio si ridimensiona), barra del titolo 28, barra laterale 220 con righe da 28 a y 32 e icone, «Ottieni altri suoni» 150 × 20 in basso (apre Impostazioni ▸ Generali: Sonora non scarica contenuti), riquadri 188 × 134 a passo 200 con immagine 152 × 100, nome in pillola blu se scelto, riga Dettagli a y 534 con il riassunto centrato, Dettagli alle x/y dell'AX (caselle 431/585,585; Ritmo 40…250 a frecce; Ritmo manuale 528,612; Armatura «C Maggiore»; Metro; dispositivi 202 pt; kHz/fps; Audio spaziale «Non attivo»; Formato surround), pulsanti 191/87 × 22 a h − 42; Recenti senza Dettagli e con il primo progetto già scelto | Sì (Nuovo progetto con e senza Dettagli, Recenti vuoto) | `misure_e_valori_come_ax`, `finestra_centrata_e_dettagli` |
| Menu Strumenti dell'area tracce: menu chiaro #c4c4c4 285 × 417, bordo #eaeaea, voci 24 pt, ✓ a 13, icona a 33, testo a 50, a 1 pt dal bordo inferiore e +1 pt dal sinistro del pulsante, pulsante premuto #6d6b6b; nessuna scorciatoia (come dump e PNG); 15 icone ridisegnate dal PNG (matita, gomma, I, forbici, unisci, S/M in grassetto, lente, dissolvenza con i punti, selezione/curva automazione con i nodi, flex, guadagno, scivolamento, ruota) | Sì (affiancato al PNG: voci, righe e icone coincidenti) | `menu_strumenti_come_logic` |
| Strumenti, comportamento dal manuale: Zoom = trascinamento sullo sfondo ingrandisce la zona, clic sullo sfondo torna allo zoom di prima (prima un clic ingrandiva); Scivolamento e Ruota su una regione Session Player la convertono prima in MIDI; gli altri strumenti erano già fatti | No (solo test) | `strumento_zoom_come_il_manuale`, `slip_ruota_e_muto` |
| Editor Session Player: altezza di default 453 (da y 447), titolo senza schede, barra (Accordi 8,45 84 × 23; «Preset:» e menu 296; strumenti 557 Puntatore/Matita; «Allinea:» 819 e menu 201 «Battito»; Zoom orizzontale automatico acceso 1074; cursore 1138), righello 23 col ciclo #545454, striscia della regione #fff2bf con ▶ e nome, corsia #c9a410 con le linee #7f795f/#fff2bf, piatti a frecce e cassa/rullante a triangoli, barra di scorrimento, pannello #2e2e2e, schede 655,195, pulsante del musicista 91,243, Rigenera, cursori 1…100 su binario 275…425 (maniglia 28 × 11, oro sotto), riquadro 722 × 214 #212121/#262626 con divisori a 865 e 331, pezzi del kit 32 × 32 alle x dell'AX, pulsanti dei motivi con numero e puntini (passo 12, gruppo 57), «Segui: ritmo accordi», manopole (anello #1f1f1f, faccia #525252, arco oro), lucchetti, Croma; bordo del fuoco | Sì: differenza > 40 sul 4,9 % dei pixel dell'editor (illustrazione del batterista e preset inventati, puntini generati da Sonora, cursore della barra di scorrimento) | `geometria_e_default_come_ax` |
| Default del preset di ogni stile = valori del dump (Complessità 40,79, Intensità 86,84, Qtà stacchi 35,29, Complessità stacchi 57, Swing 0, motivi 2 e 5) | Sì (motivi 2 e 5, maniglie dei cursori alla stessa y del PNG) | `geometria_e_default_come_ax` |
| Menu Preset (manuale p. 409): preset (nomi inventati), preset dell'utente, Copia, Incolla, Salva… con nome, Elimina (solo utente, torna al default), Ripristina default, Mantieni le impostazioni quando cambi stile | Menu no | `preset_salva_ed_elimina` |
| Menu Accordi (manuale cap. Accordi; testi italiani **non** nel dump: tradotti): Segui traccia Accordi globale / Segui accordi della regione, Copia/Incolla tutti gli accordi della regione, Applica accordi dalla traccia globale, Applica accordi della regione alla traccia Accordo, Analizza armatura, Elimina accordi della regione. **Motore**: una regione con accordi propri li segue (nuovo `RegionParams::follow_global_chords`), anche nell'impronta di rigenerazione | No | `accordi_della_regione` |
| Pulsante ▶ del righello: ciclo sulla regione e regione in assolo, ripristino al secondo clic o allo stop | No | `anteprima_della_regione` |
| Finestra del musicista (pulsante Session Player): Tipo, «Cambia patch» (acceso: nome e strumento della traccia dallo stile), stili; Finestra dei motivi: 8 motivi coi puntini, scelta = motivo manuale spento; «Segui ritmo di» Accordi + Traccia (disattivati per i percussionisti) | No (grafica **ipotesi**, nessun PNG) | `cambia_patch` |
| Scheda Manuale, **motore**: motivo lungo più di 16 step che si ripete, pezzi del kit silenziati (`SpDetails::manual_muted`, `manual_page`) | No (la UI della scheda resta quella di prima: niente menu Lunghezza/Azione) | `motivo_manuale_lungo_e_silenziato` |
| Strumenti nella corsia dell'editor: Forbici (taglio al battito con Allinea), Gomma, Muto, Unisci, Puntatore | No | `forbici_nella_corsia` |

Residui della sessione 21:
- I due dialoghi sono disegnati in chiaro solo con Aspetto chiaro (o sistema chiaro); i colori esatti di macOS sono stimati dai
  JPG ridotti (nessun PNG 1:1 nell'audit). «Channel strip vuoto» del menu Strumento non c'è (Sonora non ha una traccia di
  strumento senza strumento). Le scorciatoie ⌥⌘P per il Session Player non sono state toccate.
- Scegli un progetto: la barra laterale è un grigio fisso (in macOS è traslucida); «Ottieni altri suoni» non ha l'icona.
- Editor Session Player: schede Dettagli e Manuale ancora col vecchio disegno dentro il riquadro; Bass/Keyboard usano la
  vecchia vista Principale nel riquadro (Logic non è documentato dall'audit per questi tipi); niente pagine/Lunghezza/Azione
  nel Manuale; Brush Sweep/Taps, XY pad dei Synth Bass (manuale p. 421) e gli altri controlli Synth non fatti; la seconda
  etichetta della regione a battuta 8 del PNG non è riprodotta; il cursore della barra di scorrimento è proporzionale alla
  fine del progetto (in Logic al contenuto lungo).
- Strumento Zoom: solo in orizzontale (il riquadro trascinato non cambia l'altezza delle tracce); Ruota su audio crea due
  regioni affiancate, non la cartella a una traccia del manuale.
- Suite completa (sessione 21): engine 498 + sonora 201 + altri binari, 0 falliti.

## Sessione 22 — Session Player: Dettagli, Manuale, Bass e Keyboard, Synth (LFO/Slide/Inviluppo), Zoom verticale, Ruota su audio

Fonti: manuale pp. 59 (Zoom, Ruota), 410–436 (Session Player); stile grafico preso dalla vista Principale del Drummer
(`ax/finestre/3tracce_editor_SessionPlayer_1440x900_IT.json`, `screenshot/3tracce_editor_SessionPlayer_1440x900.png`).
**L'audit documenta solo la vista Principale del Drummer**: disposizione interna di Dettagli, Manuale, viste di Bass/Keyboard,
LFO, Slide e Inviluppo, testi italiani delle voci (es. «Sensazione», «Lega le note», «Bicordi») e voci dei menu non elencate dal
manuale (Tom, Piatti, Movimento, Inizio slide, Fraseggio delle tastiere, Modo arpeggio, Lega le note) sono **ipotesi**.
Prove a schermo con `GUI_D=112`, `SONORA_FAKE_OUTPUT=1`, `LANG=it_IT.UTF-8`; progetti dai test ignorati
`sessionplayer::tests::scrivi_progetto_3tracce`, `scrivi_progetto_player` (SP_KIND/SP_STYLE), `scrivi_progetto_audio`.

| Cosa | Verificato a schermo | Test |
|---|---|---|
| Schede dinamiche: Principale/Dettagli/Manuale (larghezze AX) + LFO (Synth tranne Pad semplice), Slide (Synth Bass), Inviluppo (Pad modulato), gruppo centrato come nell'AX | Sì (Bass, 808, Pad modulato) | `spviews::tests::schede_per_stile` |
| Nuovi elementi nello stile del riquadro: manopole con etichetta e arco oro (anche bipolari), menu a comparsa con etichetta e testo accorciato «…», pulsanti accesi oro, interruttori, valori da trascinare, pulsante Altro (⋯), cursore a tastiera a 1 o 2 maniglie (trascinamento dello spazio fra le maniglie), XY pad | Sì | — |
| Dettagli Drummer acustico: Note fantasma, Percussioni, Rullante, menu Charleston/Piatti/Tom solo col pezzo acceso (manuale p. 429), Altro = kit VST; elettronico: cursori di gamma Cassa/Rullante/Charleston/Percussioni + Variazione frase; parte destra comune Sensazione (Dopo/Prima), Dinamica, Umanizza, Ritmo Automatico/Metà/Normale/Doppio | Acustico sì; elettronico no | `ogni_impostazione_di_stile_ha_effetto` |
| Dettagli Bass: Note morte, Slide, Scostamento muto, Trilli (Disco Slap), Bicordi % (R&B, Retro Rock, Cantautore pop), Laid Back (R&B), Blue note (Retro Rock, contrabbasso), Colpi pickup, Muto dinamico, Allinea fondamentale, Slap (contrabbasso), Altro = Modo slide Pitch bend/Studio Bass/Sovrapposizione | Sì (Pop rock) | idem |
| Dettagli Synth Bass: Lunghezza frase (1/2, 1, 2, 4 battute, Accordi), variazioni Ritmo/Ottava/Melodia; 808 Ripetizioni/Terzine; Pump Quantità/Forma; Sequenced Velocity/Lungh. nota/MIDI CC, Risposta agli accordi, Altro = destinazione CC | 808 sì | idem |
| Dettagli Keyboard: Abbellimenti (non Pad semplice), Strum (Pad modulato, Accordi ritmici), Velocity e Variazione frase (Pad modulato), Lunghezza nota/Ritmo/Stacchi (Accordi ritmici), Fraseggio (blocco/ritmici, «col pedale» = CC 64), Modo arpeggio | Pad modulato e Liberamente sì | idem |
| Manuale: Lunghezza (1–4 battute, sottomenu Step 1–32), panoramica delle pagine sopra la prima riga (clic = pagina), righe con il pulsante del pezzo (Drummer: silenzia), step a gruppi di 4, menu Azione Copia/Incolla pagina, Copia/Incolla motivo (anche fra regioni e fra tipi), Reimposta | Sì (pagine, menu Azione, step) | `manuale_lunghezza_pagine_e_azioni`, `manuale_incolla_da_drummer_a_basso` |
| Principale Bass: pulsante dei motivi (numero, puntini dal motivo: chiari = accenti, scuri = probabili, «Segui:»), Nota più bassa a una maniglia (B0…G2), Melodia/Ottave/Fraseggio | Sì | `motivi_accenti_e_complessita` |
| Principale Synth Bass: XY pad (x = note oltre la fondamentale, y = salti d'ottava), Estensione note a due maniglie, motivi | Sì (puck spostato, regione rigenerata) | idem |
| Principale Keyboard: Mano sinistra/destra (silenzia), posizioni delle mani sulla tastiera (L/R, trascinamento dello spazio fra le due), Voicing sinistra (5 voci, «Spezzato» solo Accordi ritmici), Stile (7 voci, «Quarti costanti» solo Accordi ritmici), Voicing destra (8 voci + 10 Synth), Movimento; Pad: Lega le note, Inizio nota, Lunghezza nota | Sì (Liberamente, Pad modulato) | `voicing_mano_destra_synth` |
| LFO: forme Triangolo/Sinusoide/Quadra/Casuale, disegno dell'onda risultante, Quantità, Frequenza (unità secondo Sinc.), Sinc. Regione/Accordo/Battiti/Libero/Casuale, Fase, Simmetria; Altro = Curva, Curva a S, Offset, A velocity, A lunghezza nota (non per i Pad), CC (default 74) | Sì (808) | `lfo_forme_e_simmetria` |
| Slide (Synth Bass): curva trascinabile, Quantità, Tempo slide, Auto, Legato, Inizio, Curva, Curva a S; Altro = Modo slide, Modo MIDI Mono (canale 2/15), Estensione pitch bend 0…96 | Sì (808) | `slide_in_pitch_bend_e_modo_mono` |
| Inviluppo (Pad modulato): disegno con nodi gialli (A, H, D) e nodi vuoti delle curve trascinabili, Attacco/Mantenimento/Decadimento, Sposta, Allinea, Inverti, motivi; Altro = Lunghezza (4 modi), CC, Offset | Sì | `ogni_impostazione_di_stile_ha_effetto` |
| Finestra dei motivi: per Bass/Keyboard i puntini dai motivi, Ottavi costanti (Accordi di blocco), Aggiungi note (Sequenced), Brush Sweep (Roots spazzolato) / Brush Taps (Pop Brush) per cassa/rullante | Sì (Bass) | idem |
| **Motore** (`spstyle.rs`, `spgen.rs`): motivi 1–8 di Bass/Keyboard che decidono il ritmo; tutti i parametri sopra hanno effetto sulle note o sugli eventi; eventi di controllo nella regione (`Region::ctrl`): LFO su CC, ducking CC 11 del Pump, slide in pitch bend con curva/legato/modo mono, accenti CC del Sequenced, inviluppo CC del Pad modulato, pedale CC 64; riga dei piatti suonata su charleston/piatto/tom; Ritmo Automatico dal ritmo del progetto | — | `ogni_impostazione_di_stile_ha_effetto` (66 casi), `spgen::ogni_parametro_ha_effetto` |
| Strumento Zoom in verticale: l'altezza delle tracce nel riquadro trascinato riempie l'area tracce e la zona va in cima; clic sullo sfondo ripristina anche altezza e scorrimento; lo zoom automatico verticale si spegne. Corretto anche il trascinamento (al rilascio egui non dà più l'origine: lo zoom non partiva mai) | Sì (Demo e progetto di prova) | `strumento_zoom_come_il_manuale` |
| Ruota su regione audio: cartella a una traccia con due regioni, stesso id della regione, icona della cartella; le rotazioni seguenti spostano solo la giunzione (regione originale e rotazione salvate in `FolderContent::rotated`) | Sì | `ruota_audio_crea_la_cartella` |

Residui della sessione 22:
- Nessun PNG/AX per Dettagli, Manuale, Bass, Keyboard, LFO, Slide, Inviluppo: misure e posizioni sono ricavate dallo stile della
  vista Principale del Drummer, non da Logic. Le illustrazioni dei musicisti restano quelle di Sonora.
- I nomi italiani delle voci non presenti nel dump sono tradotti da Sonora; le voci di alcuni menu (Tom, Piatti, Movimento, Inizio
  dello slide, Fraseggio, Modo arpeggio, Lega le note, Lunghezza frase) non sono elencate dal manuale e sono ipotesi.
- «Unpack and merge» della cartella creata da Ruota (manuale p. 59) non è fatto: resta solo lo spacchettamento già esistente.
- Brush Sweep/Taps: quale dei due stili mostri quale interruttore è un'ipotesi; i suoni sono note del rullante a bassa velocity
  (General MIDI non ha la spazzolata).
- Le vecchie funzioni della UI precedente (`main_tab_left`, `details_tab`, `manual_tab`…) sono rimaste nel file ma non sono più usate.
- Suite completa (sessione 22): engine 498 + sonora 210 + altri binari dei test (14, 11, 20, 121, 47, 10, 9, 28, 3, 1), 0 falliti.

## Sessione 24 — Logic 13: finestra principale

Fonti: audit parziale di Logic 13 (`/home/claude/audit13snap/audit13`, LEGGIMI), cornice di riferimento finestra (0,31)
2560×1396 (file `*_2560x1396*`), manuale 13 (`m13/user.txt`: «What's new in Logic Pro for Mac 13», «Find and use sounds
in the Browser», p. 695 Copia in scena Live Loops). Mac non raggiungibile: solo dati salvati.
Prove a schermo: `GUI_D=114`, Xvfb 2560×1440, finestra di Sonora 2560×1396 in (0,31) come quella di Logic,
`SONORA_FAKE_OUTPUT=1`, `LANG=it_IT.UTF-8`; progetti dai test ignorati `logic13::tests::scrivi_progetto_base13` (1 traccia
audio, ciclo 1…5 e Precount accesi come il progetto dell'audit) e `scrivi_progetto_midi13`; zoom orizzontale del progetto
dell'audit con la variabile di prova `SONORA_PX_PER_BEAT=46.875` (solo prove). Percentuali = pixel con differenza > 40.

| Cosa | Verificato a schermo | Test |
|---|---|---|
| Tema scuro 13 (theme.rs): finestra e barra #1e1e1e, separatore nero 2 pt, pannelli #262626, riquadri inspector #1c1c1c, area tracce #141414 (corsia selezionata #1b1b1b, griglia +0x11/+0x21, riga #202020), intestazioni #262626/#404040, ciclo #998000, menu #141414 bordo #595959 raggio 10, voci disattivate #4e4e4e, menu Strumenti scuro; barra dei menu di Sonora invariata (grigia), alta 28 | Sì (corsie 0,2 %, intestazioni 0,4 %) | — |
| Barra di controllo 13: pillole #141414 (bordo #292929, ombra) a 10/190/930/1428/2430, LCD centrato 1148 (#101010, cifre #c1daeb), capsule accese 32×28 (Inspector #434343, Ciclo #9e7f00, Precount #7b29bc), metronomo spento viola, flashback disattivato grigio, misuratore di uscita 142×20 nero centrato; default della 13 (Browser, Inspector, Aiuto rapido, Barra strumenti, Editor, Smart Control, Mixer, trasporto senza Registrazione ritmo libera, Precount/metronomo, Editor elenchi, Blocchi note, File di progetto) con migrazione delle preferenze; tonalità «C mag»; destra ancorata alla larghezza | Sì: barra 2,4 % | `barra_come_logic_13_a_2560`, `migrazione_alla_barra_della_13`, `preferenze_vecchie_tornano_al_volume_master` |
| Popup LCD («Personalizza le barra di controllo e lo schermo…», Usa scarto vista SMPTE disattivato senza scarto) e popover Personalizza a 4 colonne 1510×645 | Sì: popover 5,0 % (differenze = spunte dello stato del Mac) | — |
| Area tracce: barra locale 40 pt con pillole #363636 r7 alle x dell'AX, blu #0667b4, strumenti centrati, «Allinea» pulsante blu + menu con ⌃⌄, Trascina, zoom forma d'onda/automatici, cursori nel riquadro #1e1e1e; pulsanti +/duplica 35×25 #373737; righello 41 pt (righe diagonali, ciclo, numeri neri sul ciclo, tacche 13/8, maniglia a scudo, marcatore d'inizio); intestazione: M|S e R|I a pillola #4f4f4f, volume a pillola #2a2a2a con pallino 18, pan 13 (anello #0d0d0d, arco #00d543), icona #59a8ff | Sì: barra locale 6,6 %, righello 7,4 %, intestazioni 0,4 % | `allinea_trascina_come_logic` |
| Menu locali area tracce e Strumenti 13: Copia ciclo/selezione regione in scena Live Loops (testo e comportamento del manuale 13: con ciclo e senza selezione copia la sezione fra i localizzatori), «In regione motivo» solo con regioni MIDI, «Editor “Ritmo smart”» tolto da Ritmo, menu Strumenti scuro | Menu Strumenti no (solo colori nel codice) | `copia_ciclo_in_scena_live_loops`; i menu locali dell'area tracce non hanno un test di parità (sono scritti con `ui`, non con `Mb`) |
| Inspector unificato: intestazioni 40 pt (Regione/«Valori di default per la regione: Audio» aperta, Traccia chiusa, freccia a destra), riquadro #1c1c1c r10, sottogruppi Generali/Quantizza/Altro/Dissolvenze/Dettagli apribili, righe 29,5 con divisori; regione MIDI: Colore, Muto, Ripeti, Scarto velocity, Ritardo, Trasponi, Sorgente tonalità, Altro (Dinamico, Durata gate, Lunghezza clip, Partitura), Quantizza (+ Altro: Potenza/Intervallo/Flam/Velocity/Lunghezza Q), **Dettagli: Posizione, Durata, Blocca posizione temporale** (nuovi nella 13); audio: Flex, Ritmo smart, Sorgente tonalità, Ritmo file, Guadagno, Dissolvenze | Sì: base 5,6 %, regione MIDI 7,9 % | `durata_regione_come_logic_13`, `valori_di_default_per_la_regione` (engine) |
| Motore: `Project::region_defaults` (valori di default per la regione per traccia, applicati a regioni create, registrate MIDI e audio importato), `Project::parse_length` | — | idem |
| Strip dell'Inspector: quote 13 (Impostazione a 578 pt dal fondo, scarti 29/41/83/111/162/189/216/241/271/314), slot vuoti bg−13, pulsanti bg+15, raggio 5 | Sì: strip 3,9 % | — |
| Browser unico (sostituisce Libreria e Browser Loop, tasto B, pulsante Browser): 622 pt, titolo, Collega alla selezione (segue il cambio di traccia: audio → Effetti, strumento → Strumenti), Sostituisci sulla selezione, Cerca + filtri, barra laterale Tutto/Loop e one-Shot/Strumenti/Effetti/Preset di plugin/Libreria suoni, posizioni e ricerche smart («+»), filtri applicati con ×, Loop/One-shot, righe alternate, Ordinati per, volume, menu Altro (10 voci del dump), popover Tutti i filtri (tag Tipo/Strumenti/Proprietà/Genere/Descrittori) | Sì: Browser 2,0 % (vista Loop, senza contenuti) | `ricerca_per_parole_e_tag`, `collega_alla_selezione`, `carica_patch_e_viste`, `ricerca_smart` |
| Mixer nell'area editor: alto 669, scarti 13, slot/pulsanti, nomi #b2008c/#6d35b1 e fascia = colore traccia più saturo e scuro, etichetta «Icona traccia», pan 13 | Sì: area mixer 5,6 % | `fascia_del_nome_come_logic_13` |
| Barra dei menu (voci della 13, aspetto invariato): Vista e Finestra con «Mostra/Nascondi …», Browser B, Smart Control Y, File di progetto O, Mostra Flex F, Superficie sonora ⌘K, ⌘3 Apri step sequencer, Esporta «Aggiungi al browser…», «1 traccia come file audio…», MainStage (disattivate), Alternative di progetto (comandi in alto, Esporta alternativa come progetto…), Tracce globali «Mostra …» (⌃⌥⌘G, ⇧⌘C), sottomenu di Modifica disattivati senza selezione, Converti automazione, Elimina automazione al singolare, «Seleziona automaticamente automazione» non spuntata, Nascondi/mostra tracce e bounce al singolare con una traccia | Solo la barra (colore) | `barra_dei_menu_come_logic_*` (9): base sul dump 13; le altre condizioni sul dump 12.3 normalizzato (`up13`) |

Residui della sessione 24 (onesti):
- **Test dei menu sui dump 13**: solo la condizione base (`USE13` in menumodel.rs). Mixer, Piano roll, Partitura e Step
  sequencer della 13 sono stati registrati con il progetto salvato Audit13_base a 3 tracce: i progetti di prova vanno rifatti
  in quelle condizioni; intanto restano sui dump 12.3 con i titoli portati alla 13. Le differenze di tasto dovute alla tastiera
  USA del Mac (' [ ] ; / `) sono eccezioni documentate. I menu locali degli editor 13 (piccole differenze di tasti) non sono
  stati passati alla 13.
- LCD: in Logic sale di 2 pt nella barra del titolo; in Sonora quei 2 pt sono tagliati (fascia della barra dei menu).
- Ciclo, Precount e Segui testina: nel progetto dell'audit (modello ripulito) erano accesi; i default di Sonora non sono
  cambiati (Precount acceso anche nel progetto nuovo della 12.3: da verificare). Zoom orizzontale del progetto dell'audit
  46,875 pt/battito: non è un default sicuro della 13, quindi resta 12 (variabile di prova solo per il confronto).
- Popover Personalizza: posizione orizzontale centrata (ipotesi: il PNG è un ritaglio).
- Browser: ricerca in linguaggio naturale («Suona come»), ricerca per somiglianza, Splice, download dei pacchetti e la riga
  «Ottieni altro nella libreria suoni…» non replicabili; Preset di plugin elenca i preset utente del primo plug-in della traccia
  ma il caricamento passa dalla finestra del plug-in; «Mostra attributi», Crescente/Decrescente e navigazione compatta sono
  voci presenti ma senza vista dedicata; Ripeti accordi memorizzato senza effetto sull'importazione.
- Inspector: «Sorgente tonalità» MIDI = «Non attivo» (scelte solo per le regioni Session Player); triangolo Focus Browser non fatto.
- Mixer: Logic mostra il mixer scorso di 41 pt (guadagno nascosto); Sonora mostra il guadagno in alto. Etichette «Muto / Assolo»
  e «Nome» della colonna non aggiunte; finestra Mixer 1024×644 e menu del mixer non verificati a schermo.
- Menu Strumenti scuro e menu locali: non riverificati a schermo dopo il cambio di colori.
- Suite completa (sessione 24, eseguita una volta): engine 502 + altri binari (14, 11, 20, 121, 47, 10, 9, 28, 3, 1) tutti
  verdi; sonora 227 passati e **2 falliti**: `menu_locali_live_loops_come_logic` (dump 12.3 con ⌘F per Mostra Flex: aggiunta
  l'eccezione) e `default_key_commands_have_no_conflicts` (copertura dei tasti scesa a 225/282 togliendo i tasti che la 13 non
  ha più: soglia euristica portata dall'80 al 78 %). Dopo le correzioni i due test e i 9 test della barra dei menu passano
  (rilanciati singolarmente, non con una seconda suite completa).

## Sessione 25 — Logic 13: differenze 12.3→13.0 dell'audit completo

Fonti: `/home/claude/audit13` (LEGGIMI, DIFFERENZE_12.3_13.0.md, ref/key_commands_IT.txt e diff, ax/menu/diff13, dump
`ax/menu/*.json` della 13), manuale 13 (`m13/user.txt`: Play Surface, Stem Splitter, Use as Default Patch), manuale 12.3
(lpug.txt) per distinguere i cambi reali da quelli dovuti al preset U.S. dell'audit. Prove a schermo: `GUI_D=114`,
`LANG=it_IT.UTF-8`, `SONORA_FAKE_OUTPUT=1`, finestra 1700×1000 (Browser stretto) con il progetto di prova
`logic13::tests::scrivi_progetto_midi13`.

| Cosa | Verificato a schermo | Test |
|---|---|---|
| Catalogo comandi da tastiera 13 (`kc_catalog.tsv` rigenerato dall'elenco 13: 2205 comandi + righe solo del manuale): gruppo Libreria → **Browser** (16 comandi, azioni `Browser13(n)`), Cerca nel browser ⌘F, Mostra/nascondi browser B, Superficie sonora ⌘K, File di progetto O, Smart Control Y, Step sequencer ⌘3, Mostra strumenti/effetti/loop nel browser, Rimuovi le mandate ignorate, Separatore stem preset 1…8, channel strip strette/ampie, Salva come patch, Usa come patch di default, Aggiungi al browser… ⌃⇧O. Cambi reali applicati (13 US ≠ manuale 12.3 US): Smart Control Y, Loop ⌃L, Passa Live Loops/Tracce L, Entrambe le viste ⌥L, Flex F, Converti loop ⌃⌘L, Crea cartella ⌃⌥⇧F, Randomize tutte le righe ⌥⌘R, Insiemi di schermate Nx ⇧N, Apri Smart Control senza tasto, alias senza originale senza tasto. **Non applicati** i cambi dovuti solo al preset U.S. (punteggiatura, Ottava/Velocity della tastiera di inserimento step, ⌥⌘P Session Player, ⌃⌥⇧K/T ecc. che il manuale 12.3 US aveva già) | B apre il Browser, ⌘K la Superficie sonora, ⌥K la finestra comandi: sì | `default_key_commands_have_no_conflicts` di nuovo all'**80 %** (227/283: comandi che in Logic 13 hanno un tasto) |
| Finestra Comandi da tastiera: colonna «Superficie di controllo» (assegnazioni della superficie per comando), finestra 1248×717; filtri Usato più volte / Conflitti (n) / Premuto erano già presenti | Sì (colonna; nessuna assegnazione nel progetto di prova) | `initialize_import_and_filters` |
| Comandi del Browser: Nuova traccia con elemento selezionato ↩ e Sostituisci patch ⌘↩ (tasti locali con il fuoco sul Browser), Trova simile (tag tipo + strumento), Visualizza informazioni, anteprima ⌥Spazio, Cancella tag, Tutti i filtri, Salva patch, Unione patch, Aggiungi posizione/ricerca smart, Aggiungi ai preferiti, Rinomina (patch utente, ricerche smart), Elimina, Mostra in Esplora file, vista colonne (Misure/Ritmo/Tonalità); anteprima con la selezione | No (solo codice) | test esistenti del Browser |
| **Browser stretto**: barra laterale proporzionale (200 pt a 622, minimo 150), pillola Loop/One-shot centrata nella colonna dei risultati (non esce più dal bordo), filtri applicati troncati con «+N», «Ordinati per» che non passa sotto i pulsanti | Sì, finestra 1700 (Browser 413 pt) | — |
| Step sequencer: **selezione multipla** (Maiusc-clic su più step anche di righe diverse, bordo bianco, ⇧+frecce estendono), randomize step selezionati ⌥⇧⌘R / righe selezionate ⇧⌘R / tutte ⌥⌘R, descrizione «Step n di N, selezionato»; popup Risoluzione con le etichette 13 («4 misure», «1/16», «Terzina da 1/1», «1/1 puntata»); popup Direzione con i titoli e l'ordine 13 (Avanti, Inverti, Ping pong, Pendolo, Vagare, Mescola, Casuale); Ordina righe ▸ «Per tipo e componente di percussioni GM» (nuova, predefinita); Funzioni «…per le righe selezionate…»; Duplica riga senza ⌘D | No | `popup_della_riga_come_logic` (dump 13), `menu_locali_step_sequencer_come_logic` (dump 13) |
| Stem Splitter: preset 1…8 nella numerazione della 13 (6 percussioni, 7 separa tutti, 8 percussioni con pezzi singoli), interruttore «Pezzi singoli del kit» con le caselle dei pezzi, comandi da tastiera dei preset senza finestra; **motore**: `stems::split_kit` (cassa, rullante, tom, hi-hat, piatti, altre percussioni con maschere spettrali complementari: approssimazione DSP, non la rete di Logic) | No | `pezzi_del_kit_ricostruiscono_la_batteria` |
| Menu degli editor sui dump della 13 (USE13): barre dei menu Piano roll, Partitura, Live Loops, 3 tracce (focus tracce ed editor Session Player), regione MIDI; menu locali Piano roll, Partitura, Step sequencer, Live Loops, Superficie sonora Altro. Correzioni: con la Partitura davanti il Modifica è quello della Partitura e le voci del documento/finestra sono attive; «1 regione come file audio…»; «Nuova traccia con strumento successivo/stesso strumento» con una traccia di strumento; «Nascondi traccia selezionata / Nascondi tracce non selezionate» secondo il numero (editor: «Nascondi/mostra…»); con il fuoco su Live Loops voci delle celle (Celle mute, Celle vuote, Cella successiva, Su cella MIDI, In cella motivo, Unisci regioni e riempi cella) e sottomenu spenti con la cella vuota; «Copia ciclo in scena Live Loops» anche in Live Loops; Ritmo ▸ «Mostra Editor “Ritmo smart”» con una regione selezionata; mappatura battiti spenta in Live Loops; Partitura ▸ Colori «Color 0…15»; Elimina eventi MIDI attive con eventi; Tracce globali e Ordina tracce per attive con l'editor Session Player; mixer locale Modifica con «Impossibile annullare», «Elimina cronologia annullamenti», ⌘A e ⇧+lettera | Menu no | 24 test dei menu verdi; eccezioni nuove documentate nel codice (stato del progetto salvato Audit13_base, voci della 13 che non mostrano il tasto pur avendo il comando) |
| Menu contestuali Live Loops: cella piena 13 (senza «Registra nella cella», Converti in cella MIDI ⌃⌥⌘M / Sostituisci con cella Session Player, Esporta ▸ Aggiungi al browser…, Quantizza/Trasponi solo celle MIDI, Registrazione spenta per motivo/Session Player) riscritto con `Mb`; contestuale della scena già uguale | No | `menu_contestuale_cella_piena_come_logic` (dump 13) |
| **Superficie sonora** (nuovo `playsurface.rs`, sostituisce la tastiera grafica, ⌘K): Sustain (Tab), 5/7/Sus/Dim, panoramica con Z/X e doppio clic, Arpeggiatore (inserisce/toglie l'effetto MIDI), Tono polifonico, Registra sulla traccia Accordo, Altro (menu del dump), Velocity 90/Mod/Tono a molla, Chord Strips 2×12 (minori sopra), tastiera con lettere della tastiera musicale, Asse Y | Sì (confronto visivo con `superficie_sonora_Keyboard_strisce_accordi_1115x500.png`, senza percentuale) | `accordi_delle_chord_strips`, `registra_sulla_traccia_accordo`, `menu_altro_come_logic` |
| Avviso 13 «Vuoi eliminare la traccia e le regioni?» (Annulla/Elimina, icona disegnata) quando la traccia ha regioni | No | `eliminare_una_traccia_con_regioni_chiede_conferma` |
| Usa come patch di default (manuale 13): patch della traccia per le nuove tracce audio/strumento; non per Session Player | No | — |

Residui (onesti):
- Barre dei menu Mixer e Step sequencer restano sui dump 12.3: quelli della 13 sono letture a menu chiusi dell'11/12.
  Menu locali Vista/Opzioni del mixer senza test.
- Superficie sonora: Pad percussioni, Keyboard 1400×600, riga accordi personalizzata, apprendimento accordi, Sidecar e lo
  strisciare sulle Chord Strips non fatti (voci presenti, spente o solo stato); «Tono polifonico» è solo un interruttore.
- Separazione dei pezzi del kit: algoritmo spettrale di Sonora, qualità non paragonabile alla rete di Logic.
- Step sequencer: geometria della riga ancora quella della 12.3 (il popup Risoluzione della 13 si apre 25 pt più a sinistra).
- Plug-in (campo Cerca nel menu dello slot, Tru-Tape Delay), assistente intelligente, Splice, Audio Quick Look: non fatti.
- Il tasto ⌃⌥⌘G (traccia globale singola) messo nella sessione 24 c'era già nel manuale 12.3 US: è un cambio di preset,
  lasciato com'è.
- Suite completa eseguita una volta: engine 503 + binari (14, 11, 20, 121, 47, 10, 9, 28, 3, 1), sonora 234: tutti verdi.

## Sessione 26 — Logic 13: residui Live Loops, Superficie sonora, ricerca dei plug-in, Step sequencer, menu del mixer

La sessione è stata interrotta a metà e poi completata. Il lavoro fatto prima dell'interruzione è stato ricostruito con il
confronto con il backup dei sorgenti (`work26/bak26`), poi compilato, corretto e completato.
Fonti: audit 13 (`/home/claude/audit13`: `contestuale_IT_liveloops_scena.json` e PNG, `locale_IT_mixer_Vista/Opzioni.json`
e `locale_IT_finestra_mixer_*` uguali a quelli della 12.3, AX e PNG della Superficie sonora, popup dello Step sequencer),
manuale 13 (`m13/user.txt`: capitolo Live Loops pp. 686–722, «Search for a plug-in from an empty slot», «Search for an audio
effect plug-in and add it to the focused channel strip», Mixer ▸ Vista pp. 572–574 e 643–644, «Create custom Chord Strips»).
Prove a schermo: `GUI_D=115`, Xvfb 2560×1440, finestra 1700×950, `LANG=it_IT.UTF-8`, `SONORA_FAKE_OUTPUT=1`; progetti dai test
`llops::tests::fixture_ll26` (`SONORA_FIXTURE_LL26`: Audio 1 e due strumenti, cella con 3 registrazioni, cella con automazione,
10 scene) e `playsurface::tests::fixture_ps26` (`SONORA_FIXTURE_PS26`: batteria selezionata e strumento). Percentuali = pixel
con differenza oltre il 16 % (circa 41 livelli).

| Cosa | Verificato a schermo | Test |
|---|---|---|
| Live Loops — **cursore dello Zoom griglia**: tenendo premuto il pulsante (0,35 s o trascinando) compare il cursore sotto il pulsante (1,25×…4×); rilasciando sparisce; il clic accende/spegne lo zoom e ricorda il fattore. Pulsante 37×25 a −44 dal divisore e menu Inizio quantizzazione 115×25 dall'AX 13 | Sì (comportamento; l'audit non ha un PNG del cursore: forma e misure sono di Sonora) | `cursore_dello_zoom_griglia` |
| Live Loops — **Vista ▸ Link** (Non attivo / Stesso livello / Contenuto): con Stesso livello l'area tracce porta in vista la traccia selezionata altrove, con Contenuto la griglia scorre fino alla cella del contenuto selezionato. Interpretazione di Sonora: Logic collega finestre distinte, Sonora ha una sola finestra principale | No | `vista_link_segue_la_selezione` |
| Live Loops — **menu contestuale della scena** riscritto con `Mb`: voci, ordine, separatori, sottomenu Inizio quantizzazione (Globale ✓ e i valori senza «Fine cella»), Modalità attivazione (Riattiva ✓), Imposta tutte le attivazioni scena | Sì: voci e sottomenu uguali al PNG `contestuale_liveloops_scena*`; differenze di stile dei menu di Sonora (righe 24 pt invece di 22, larghezza 418 invece di 396, freccia ▸) | `menu_contestuale_scena_come_logic` (dump 13 + comportamento) |
| Live Loops — capitolo del manuale: Trasduttore smart come voce con spunta (non più un valore) con migrazione dei progetti; Alt+clic sul divisore = Pausa/Riprendi, Alt+clic sulla scena che suona = pausa; Interruzione griglia = ferma e mette in coda, di nuovo toglie dalla coda, Alt = pausa/ripresa di tutte; Riprendi delle celle in coda; cartella di registrazioni (numero, triangolo, menu Rinomina/Elimina/Appiattisci/Copia/Sposta/Estrai); simbolo di automazione; strumento Muto sulle celle; selezione a cornice; trascinamento delle celle (sposta, Alt copia, Ctrl scambia, sulle corsie = regione alla battuta, sotto l'ultima traccia = traccia nuova); regioni lasciate sotto la griglia = traccia nuova (Maiusc: una per regione); bordo dell'ultima scena trascinabile; righello dell'editor della cella (marcatori, loop, menu, ⇧⌘. / ⇧⌘,); Inspector «Cella: Valori di default audio/MIDI» (**motore**: `LiveGrid::audio_defaults/midi_defaults`, `new_cell_opts`); Normalizza guadagno cella…; Estrai loop ▸; File ▸ Importa ▸ Griglia Live Loops (colonna Celle nell'importazione delle tracce); Copia ciclo in scena dal clic destro sul ciclo; Seleziona celle mute/vuote; pulsante + della registrazione continua. In questa ripresa: Alt+Invio di nuovo toglie dalla coda anche le celle già pianificate (`dequeue`), Converti in cella MIDI lavora sulle celle (prima cercava la regione nell'area tracce) ed è attiva solo se c'è qualcosa da convertire | Cartella di registrazioni e simbolo di automazione sì; il resto no | `trasduttore_smart_parte_subito_se_in_leggero_ritardo`, `menu_della_cartella_di_registrazioni`, `trascinamento_e_selezione_a_cornice_delle_celle`, `righello_dell_editor_della_cella`, `valori_di_default_delle_celle_per_tipo`, `normalizza_guadagno_cella`, `importa_griglia_live_loops_con_le_celle`, `registrazione_della_performance_nell_area_tracce` e `togli_dalla_coda` (nuovi) |
| Live Loops — pulizia: tolti i vecchi menu `select_menu`, `playback_menu`, `name_color_menu`, `mi_en`, il vecchio `cell_to_tracks` e il campo `LLView::sy`; `liveloops.rs`, `llops.rs` e `playsurface.rs` senza avvisi. `cell_mut` di `llops.rs` resta (18 usi). In `sessionplayer.rs` il compilatore non segnala funzioni inutilizzate: le funzioni della vista Drummer sono ancora chiamate da `show`, quindi non è stato tolto nulla | — | — |
| **Superficie sonora — Pad percussioni**: pagine 1–4, Frequenza/Velocity/Gate, 16 pad (Do1 in basso a sinistra, lettere Z…4), icone disegnate per famiglia, nomi GM generici, ripetizione con Gate, modi Velocity/Ripeti del menu Altro | Sì, finestra 1400×600 come il PNG `superficie_sonora_Pad_percussioni`: **3,8 %** (barra del titolo di egui, icone più semplici, nomi dei pezzi) | `pad_percussioni` |
| **Superficie sonora — riga accordi personalizzata**: 12 posti, prossimo posto con bordo rosso, Apprendi accordi / Alt+clic, menu del clic destro, Definisci da traccia accordi / da tonalità; 3 righe power/minori/maggiori con 7/Sus/Dim/Alt | Sì, 1400×600 contro `superficie_sonora_Tasti_accordi_riga_personalizzata`: **26 %**, quasi tutto nella tastiera (il PNG è un'ottava più in alto, C2…C6, perché l'ottava era stata spostata; Sonora parte da C1 come il PNG 1115×500) e nelle righe degli accordi 4 pt più basse | `riga_accordi_personalizzata` |
| **Campo Cerca dei plug-in**: menu dell'effetto MIDI con Cerca (risultati del tipo dello slot); Mix ▸ Cerca e aggiungi plugin elenca anche gli effetti di Sonora e, come nel manuale 13, solo effetti audio (aggiunti al primo slot libero); gli strumenti solo se la ricerca non trova effetti di Sonora su una traccia di strumento | Sì: menu dell'effetto MIDI («arp» → Arpeggiator) e Cerca e aggiungi plugin («comp» → Compressor e Compressore Squash di Sonora, Compressor finito nel primo slot di Audio 1) | `cerca_negli_effetti_midi` |
| **Step sequencer**: riga del motivo 40 pt (controlli a +11 alti 24), controlli della riga a +23 alti 23, x dei controlli dall'AX 13; popup Risoluzione e Direzione aperti con la voce scelta sopra il pulsante e 11 pt a sinistra (posizione del menu dal dump 13) | No | `popup_della_riga_come_logic` e `geometria_e_colori_come_il_png` (**cambiati**: confrontavano la geometria con il dump 12.3; ora con l'AX e i dump della 13) |
| **Mixer ▸ Vista e Opzioni** riscritti con `Mb` come i dump (13 = 12.3, area editor = finestra Mixer): «Crea nuova channel strip ausiliaria» ⌃N, «Crea pile di tracce…», ⌃T, Invia tutti i dati MIDI sempre attivo, tolte le voci di Sonora Crea gruppo/Impostazioni gruppo (restano nel menu Mix e nello slot Gruppo); Vista: Nascondi/Mostra legenda ⌥⇧I, Scorri fino a ▸ 8 tipi (scorre alla prima strip del tipo), Channel strip flusso segnale, Canali con solo mandate, Segui pila di tracce, Segui opzione Nascondi (con effetto nella vista Tracce), Fader lunghi ⌃⇧L, Componenti della channel strip (21, con ⌃⇧G/I/V/X/N: nascondono le sezioni nelle strip del mixer, Stereo Out e Master, che si compattano), Componenti channel strip MIDI, Configura componenti… ⌥X (finestra); tasti attivi con il fuoco sul mixer | Sì: menu Vista e sottomenu Componenti come il PNG `mixer_area_editor_menu_locale_Vista_aperto` (eccetto le spunte di Collega/Barre); Manopola panning tolta a schermo | `menu_vista_e_opzioni_del_mixer_come_logic` (4 dump + comportamento) |

Residui (onesti):
- Mixer: Tracce cartella, Altre tracce, Tutte le tracce con la stessa channel strip, Fader lunghi e Componenti MIDI sono
  memorizzati e spuntati ma senza effetto (Sonora non disegna le strip delle cartelle né i controlli MIDI di quei componenti; i
  fader riempiono già l'altezza). «Collega superfici di controllo» e «Barre delle superfici di controllo» erano accesi sul Mac
  dell'audit: in Sonora restano impostazioni delle superfici, spente di default (eccezione documentata nel test).
- Live Loops: strumento Zoom sulla griglia, integrazione dedicata con Remix FX e profilo Launchpad non fatti; il cursore dello
  zoom non ha un riferimento grafico nell'audit.
- Superficie sonora: barra del titolo della finestra di egui al posto di quella di macOS; icone e nomi dei pezzi diversi
  (nessun asset Apple); Sidecar e lo strisciare sulle Chord Strips non fatti.
- Step sequencer non riverificato a schermo (geometria solo contro l'AX e i dump della 13).
- Tru-Tape Delay fuori dal compito.
- Suite completa eseguita una volta alla fine: engine 503 + binari (14, 11, 20, 121, 47, 10, 9, 28, 3, 1), sonora 252: tutti
  verdi.

## Sessione 27 — Logic 13: Piano roll, ciclo nei righelli, mixer, menu a menu aperto, Compressor

Fonti: audit 13 (`/home/claude/audit13`: `ax/finestre/pianoroll_regione_vuota_2560x1396_IT.json` e PNG
`pianoroll_regione_vuota_focus_editor_2560x1396`, `partitura_focus_editor_2560x1396`, `stepsequencer_motivo_2560x1396`;
`ax/misure/mixer_confronto_12.3_13.0.json` e `png/`; `ax/menu/locale_IT_*_aperto.json` e `diff13/*_aperto.md`;
`plugin_params/Compressor_circuiti.json`, `Compressor_circuito_*.json`, `screenshot/editor/Compressor/`), manuale 13
(«Use the cycle area in Logic Pro for Mac», Mixer ▸ Vista pp. 643–644), `ref/key_commands_IT.txt`.
Prove a schermo: `GUI_D=116`, Xvfb 2560×1440, finestra di Sonora 2560×1396 in (0,30) come quella di Logic, `LANG=it_IT.UTF-8`,
`SONORA_FAKE_OUTPUT=1`; progetto `logic13::tests::scrivi_progetto_pianoroll13` (Audio 1, «Deluxe Classic» con regione motivo
di 4 battute, «Deluxe Classic» con regione MIDI vuota di 1 battuta, ciclo 1…5) e `scrivi_progetto_base13`; zoom del PNG con
le variabili di prova `SONORA_PX_PER_BEAT=46.875` e (nuova) `SONORA_PR_PX_PER_BEAT=49.25` (197 pt per misura) e lo Zoom
orizzontale automatico del Piano roll spento a mano (nell'AX della 13 è spento). Percentuali = pixel con una differenza
> 40 su un canale, alla stessa geometria (coordinate della finestra).

| Cosa | Verificato a schermo | Test |
|---|---|---|
| **Piano roll 13**: schede 38 (gruppo 384×26 #363636, scelta #0667b4, divisori #4a4a4a), barra 40 #262626 (menu +10/+96/+181 85/84/64×24, pulsanti 37×26 a +252/+295/+338/+374/+417/+460, spenti #363636, disattivati #2e2e2e, Uscita MIDI #067f2d, Link #a08106), strumenti centrati nella barra, riquadro della posizione del puntatore («F2   8 1 4 1», #1e1e1e, −626), Allinea pulsante blu −448 + menu −415 (205), Zoom automatico −204, cursori nel riquadro #1e1e1e; legenda 45 (riga #181818, tracce globali 33×25 a −43); righello 45: zona del ciclo 24 (righe diagonali, ciclo #998000, numeri neri sul ciclo), scala #141414 con tacche #555555 22/14/8, striscia della regione; inspector locale 294 (12.3: 238) #262626 con menu/Q #363636 r7 alti 26, cursori 13 (corsia 6 pt blu #067dff/#3b3b3b, maniglia 20×16 #dfdfdf), etichette #9d9d9d, divisori #404040, quote dell'AX; griglia: bianchi #232323/#161616, neri #0e0e0e/#090909, linee nella regione #363636 (misura #404040), fuori #232323 (#2d2d2d), Do #393939/#242424 (Do3 #4f4f4f/#323232), Mi/Fa #303030/#1f1f1f, nessuna ombra, linea nera fra tastiera e griglia; griglia e scorrimento fino alla fine del progetto; bordo del fuoco #476a8b + #171717; altezza di default dell'editor 555/1309 (Session Player 654/1309) | Sì: editor **2,8 %** (schede 3,8, barra 4,3, legenda 11,1, righello 9,2, inspector 3,6, griglia 0,5, tastiera 33,7 %: vedi residui) | `piano_roll_come_logic_13` (AX), `colonne_del_piano_roll_della_batteria` (**cambiato**, vedi sotto) |
| **Ciclo nei righelli** (nuovo `cycleruler.rs`, manuale 13): clic = acceso/spento, trascinare fuori = nuovo ciclo (si accende), trascinare dal centro = sposta (puntatore a mano), bordi (10 pt) = inizio/fine, Maiusc-clic = bordo più vicino anche a ciclo spento, Comando-clic = ciclo di salto. Nell'area tracce (prima c'era solo la creazione) e nei righelli di Piano roll, Partitura (vista lineare, misure della partitura) ed editor della traccia audio; nell'editor della cella Live Loops il righello resta quello del loop della cella | Sì: Piano roll acceso/spento, spostato di una misura, riacceso; area tracce bordo destro trascinato (si vede subito nel Piano roll); Partitura acceso, spento e spostato; editor audio acceso dal righello (si accende anche il pulsante Ciclo) | `parti_del_ciclo_sotto_il_puntatore`, `sposta_ridimensiona_e_crea_il_ciclo`, `clic_maiusc_e_comando` |
| **Mixer 13** (`ax/misure/mixer_confronto_12.3_13.0.json`): strip 73 (12.3: 67) con margini 3/4 (Inspector 22/24, area utile 66 e 72), slot e pulsanti alti 22 (18), campi dB e picco 31×20 (Inspector 34×20) a 1 pt dai bordi, 4 pt sopra lo slider, gruppo 64×20, pan 36×36 (37), slider a x 9 (Inspector 31), M/S 33+33 senza spazio 7 pt sotto il fondo dello slider (2), R/I e Bnc subito sopra M/S, nome 72×26 3 pt sotto M/S (Inspector 117×24 a 6 pt); effetti audio: plug-in 66×20 sotto la barra di inserimento di 1 pt (passo 21), poi slot vuoti 66×22 a passo 21 fino al numero di plug-in della strip che ne ha di più e lo slot sottile 66×11; senza plug-in uno slot 66×22 | Sì: strip del mixer nell'area editor **5,6 %** (con lo scorrimento di 40 pt del mixer di Logic) | `strip_del_mixer_come_logic_13` (nuovo, legge il JSON dell'audit) |
| **Menu locali a menu aperto**: Modifica del mixer riscritto con `Mb` (stato e voci del dump: Annulla/Ripristina con il nome, Annulla/Ripristina channel strip selezionate, Includi passaggi…, ⌘X/⌘C/⌘V, ⌘A, Seleziona channel strip … con ⇧+lettera e senza separatore dopo Inverti selezione; «Seleziona channel strip strumento» disattivata senza strip di strumento); `Mb::item_hidden_sc`/`check_hidden_sc`: voce che non mostra il tasto ma lo esegue. Tasti tenuti (key_commands_IT.txt 13): mixer Deseleziona tutto ⇧D, Inverti selezione ⇧I, Abilita gruppi ⇧G (solo con il fuoco sul mixer); Step sequencer Elimina riga ⌘⌫, Cancella step ⌃⌫, Cancella riga ⌃⌘⌫, Cancella motivo ⌃⇧⌘⌫; Cronologia annullamenti senza ⌃⌥⌘Z nei menu locali (resta nella barra dei menu e fra i comandi). Tolto ⌥C da Mostra Colori righe (nella 13 ⌥C è solo «Mostra/nascondi colori», globale) | Modifica del mixer: sì (voci, ordine e separatori come `menu_aperti/mixer_area_editor_Modifica.png`; Sonora senza le icone della 13). Step sequencer Funzioni/Vista: sì (senza tasti); Modifica: la Cronologia senza tasto è solo nel codice/test | `menu_vista_e_opzioni_del_mixer_come_logic` (ora sui 6 dump `_aperto`, più i tasti ⇧D/⇧I/⇧G), `menu_locali_step_sequencer_come_logic` (dump `_aperto`, più ⌘⌫ e ⌃⌘⌫) |
| **Compressor, circuiti della 13**: cambiare circuito non cambia nessun valore (già così: test con tutti i parametri fuori default); vista Controlli: Peak/RMS disattivato fuori da Platinum (campo grigio fisso «RMS», largo come i menu), Knee in Studio VCA/Studio FET/Classic VCA, Attack/Release/Auto Release in Classic VCA; manopole dell'editor con il diametro del circuito (grandi 84/96/92/84/74/92/82, piccole 60/74/60/60/58/60/66), centro e scala invariati; **motore**: rilevatore sempre RMS fuori da Platinum, rilascio del Classic VCA dipendente dal programma su base fissa 100 ms (scelta di Sonora: Release e Auto Release sono disattivati) | Sì: vista Controlli Studio VCA (Knee e Peak/RMS grigi come `controlli_StudioVCA.png`); editor Studio VCA: manopole grandi 96, ma **33–36 %** di pixel diversi per l'aspetto del pannello (manopole metalliche a righe, pulsanti rossi, intestazione 17 pt più alta in Logic) | `circuiti_della_13_senza_cambiare_valori` (legge i 7 JSON dei circuiti: valori, disattivati, diametri) |
| **Mixer ▸ Vista ▸ Fader lunghi** (residuo della 26): senza, i fader del mixer restano di 180 pt come in Logic (prima riempivano sempre l'altezza); con, occupano lo spazio | Sì (mixer dell'area editor: fader di 180 come il PNG) | `fader_lunghi` |

Test cambiati:
- `colonne_del_piano_roll_della_batteria`: con l'inspector della 13 (294) e i nomi della batteria l'inspector è largo 190
  (294 + 38 − 142), non più 187: la griglia resta dove sarebbe senza batteria.
- `menu_vista_e_opzioni_del_mixer_come_logic` e `menu_locali_step_sequencer_come_logic`: leggono i dump `_aperto`; le
  eccezioni dei tasti di Cancella step/riga/motivo non servono più (il tasto è nascosto come in Logic). `parity::clean`
  normalizza anche la seconda voce («Ripristina <passo>»/«Impossibile ripristinare»), che dipende dalla cronologia.

Residui (onesti):
- Piano roll: la tastiera differisce del 33,7 % perché la posizione verticale di apertura non coincide (Logic mostra C3 a
  metà, Sonora con la regola della 12.3 lo mostra 4 righe più in basso: probabilmente è lo scorrimento salvato nel progetto
  dell'audit, una sola misura non basta a cambiare la regola); colore della regione/icona della traccia diversi (dati del
  progetto); manca il triangolo del marcatore d'inizio a sinistra del righello; Segui testina acceso di default in Sonora
  (spento nel progetto dell'audit) e Zoom orizzontale automatico acceso di default (spento nell'AX della 13): default non
  cambiati senza un progetto nuovo della 13. Sonora è 1 pt più in alto nell'editor (arrotondamento dell'altezza).
  Area automazione/velocity del Piano roll: nessun PNG della 13, non toccata.
- Ciclo: lo Step sequencer della 13 non ha il righello del progetto (PNG `stepsequencer_motivo`): niente ciclo. L'editor
  della traccia audio non ha un PNG della 13: il ciclo c'è (manuale), ma con l'aspetto semplice del suo righello. Il menu
  del clic destro sull'area del ciclo (Copia ciclo in scena) c'è solo nell'area tracce. Il ciclo di salto non ha un colore
  proprio (l'audit non ne ha un PNG).
- Mixer: barra del mixer dell'area editor ancora alta 37 (13: 40); Stereo Out con l'assistente di masterizzazione separato
  dallo slot (in Logic è un unico riquadro); testi degli slot non accorciati come Logic («Impostazio»); Read grigio
  sull'automazione spenta non fatto. Lo slot sottile e le righe comuni valgono solo nelle strip del mixer (Inspector: uno
  slot vuoto dopo i plug-in, 22 pt).
- Menu: niente icone nei menu locali (Annulla, Taglia, Copia…); ⇧G solo con il fuoco sul mixer (in Logic è globale).
- Compressor: aspetto dei pannelli per circuito (texture delle manopole, colori dei pulsanti) e altezza della finestra
  (Logic 1028×813, Controlli 430×931; Sonora 1028×764 e 430×790) non rifatti.
- Mixer ▸ Vista: Tracce cartella, Altre tracce, Stessa channel strip e Componenti MIDI restano senza effetto (le cartelle
  chiuse di Sonora tengono le tracce dentro la regione cartella e non hanno una channel strip; le altre richiedono strip
  che Sonora non disegna).
- Suite completa eseguita una volta: engine 503 + binari (14, 11, 20, 121, 47, 10, 9, 28, 3, 1) verdi; sonora 257 passati e
  **2 falliti**: `piano_roll_come_logic_13` (errore del test: cercava il gruppo «Piano roll» e trovava prima il pulsante di
  scelta omonimo) e `barra_dei_menu_come_logic_mixer` (dump 12.3 della barra letto a menu chiusi con «Seleziona channel
  strip strumento» attiva, contro la lettura 13 a menu aperto che la disattiva: eccezione documentata). Dopo le correzioni i
  due test e tutti i `barra_dei_menu_come_logic_*` passano (rilanciati singolarmente, non con una seconda suite completa).

## Sessione 28 (finale) — Piano roll, mixer, Compressor, opzioni del mixer, Zoom di Live Loops, icone dei menu, avvisi

Fonti: audit 13 (`/home/claude/audit13`: `ax/finestre/pianoroll_regione_vuota_2560x1396_IT.json` e PNG
`pianoroll_regione_vuota_focus_editor_2560x1396`; `ax/finestre/base_principale_mixer_2560x1396_IT.json`,
`mixer_finestra_default_1024x644_IT.json`, PNG `base_mixer_2560x1396`, `ax/misure/png/mixer_area_editor_slot_2560x1396`;
`screenshot/editor/Compressor/circuito_*.png` e `plugin_params/Compressor_circuiti.json`; `screenshot/menu_aperti/*`,
`area_tracce_menu_locale_Modifica_base.png`, `pianoroll_menu_locale_Modifica_aperto.png`; dump `locale_IT_mixer_Vista_aperto`),
audit 12.3 solo per il confronto della tastiera (`pianoroll_regione_vuota_1440x900_IT.json`), manuale 13 (`m13/user.txt`: Mixer
pp. 641–644, «Zoom a section of the Live Loops grid» p. 720).
Prove a schermo: `GUI_D=117`, Xvfb 2560×1440, `LANG=it_IT.UTF-8`, `SONORA_FAKE_OUTPUT=1`; finestra 2560×1396 in (0,30) per i
confronti a pixel con i PNG della 13 (stessa cornice), 1700×950 per Live Loops; progetti `work26/tmp28/pr13.sonora`,
`base13.sonora` (dalla sessione 27), `comp_{svca,opto,vvca,plat}.sonora` (base13 con un Compressor su Audio 1 nel circuito
indicato), `ll26.sonora`. Percentuali = pixel con una differenza > 40 su un canale.

| Cosa | Verificato a schermo | Test |
|---|---|---|
| **Piano roll, tastiera all'apertura**: regione vuota nell'editor in basso = barra verticale al 54,44 % della corsa (valore AX della 13; prima 0,5054 della 12.3) sull'area visibile delle note (417 pt = barra verticale dell'AX, senza la barra orizzontale). La stessa formula riproduce il C3 della 12.3 e della 13 a ±1 pt: niente correzioni empiriche | Sì: tastiera **1,6 %** (prima 33,7 %), griglia 1,5 %; editor intero 7,9 % con lo Zoom orizzontale automatico acceso (la 27 aveva 2,8 % spegnendolo a mano) | `tastiera_all_apertura_come_logic_13` (legge l'AX) |
| **Area Automazione/MIDI del Piano roll** (nessun PNG nell'audit 12.3 né 13): colonna sinistra #262626 come l'inspector locale, interruttore 26×24 (blu acceso) con il simbolo di accensione disegnato, Regione/Traccia a pillola #363636 con la scelta blu #0667b4, menu del parametro a pillola alta 26 con ⌃⌄ disegnate, etichette e scala 127/0 #9d9d9d; corsia con i colori della griglia 13 (nella regione #232323, fuori #161616; linee #363636/#404040 nella regione, #232323/#2d2d2d fuori); divisore #404040 e linea nera fra colonna e corsia. **Bug corretto**: la corsia era 10 pt fuori fase rispetto alla griglia delle note (mancava il margine di 10 pt dopo la tastiera) sia nel disegno sia nei clic | Sì (aspetto; nessun riferimento di Logic) | — |
| **Barra del mixer 13**: alta 40 (prima 37), fondo #262626 con la riga #191919, pillole alte 24 a +8 (l'AX dà i gruppi alti 26 a +7, il PNG li disegna di 24), Lascia la cartella 35×24 #2e2e2e disattivato (anche nell'area tracce: prima stile 12.3 #4f4f4f con bordo), Modifica/Opzioni/Vista 85/79/64 in un gruppo di 232 a +52, «Mandate sui fader:», interruttore 33 a +407 e menu a comparsa 150 a +440 con ⌃⌄, Singolo/Tracce/Tutto 183 (66/61/52) centrati ma mai prima di 6 pt dopo il menu (finestra 1024: +596), **filtri dei tipi nella barra** (Audio 55, Strum. 61, Aux 43, Bus 43, Ingresso 72, Uscita 59, Master/VCA 92, MIDI 48, blu se accesi, fine a −80) o il menu dei filtri 64×26 a −144 quando non c'è posto, strip strette/ampie 65 (31/31) a −74. Simbolo di accensione corretto (era aperto in basso a destra: ora apertura di 60° in alto, come in Logic) anche nei pulsanti delle intestazioni e del Piano roll | Sì: barra 6,4 % (4,1 % con 1 pt di scarto verticale: l'area editor di Sonora parte 1 pt più in basso, vedi residui), area del mixer **4,7 %** (27: 5,6 %) | — |
| **Testi degli slot del mixer accorciati come Logic** (PNG `mixer_area_editor_slot`): nomi brevi noti («Channel EQ» → «Chan EQ», «Multipressor» → «Multipr», «Limiter» → «Limit») solo se il nome non entra; poi via le vocali delle parole salvo l'ultima, via gli spazi davanti alle cifre, taglio a caratteri interi senza «…»; margine di 5 pt per lato come nel PNG. Solo nel mixer (l'Inspector tiene «…») | Sì: «Impostazio» come Logic; «Ingrss 1» (Logic «Ingrss1») e «Usct stereo» (Logic «Usct stere»): Inter è più stretto del carattere di Logic, quindi entra un carattere in più | `testi_degli_slot_accorciati_come_logic` |
| **Compressor, aspetto dei 7 circuiti** (tutto disegnato col painter, nessuna texture): pulsanti dei circuiti con le sfumature e i testi campionati (Platinum grigi/testo azzurro, Studio VCA rossi #b50000→#970000 e acceso #ef2020, cornice #340000, Side Chain/Output oro #966800/#e7af00; FET/Classic scuri #2c2c2c con testo arancio/bianco; Vintage chiari #ededed con acceso #828282, testo arancio nell'Opto); **lampade** rotonde rosse (Studio VCA) e ambra (Classic VCA) con l'etichetta a destra, tasti quadrati con LED (Vintage VCA) per Auto Gain, AUTO e Limiter; **manopole per circuito**: argento (Platinum, Classic), cromo a bande diagonali con anello rosso (Studio VCA), gonna nera e cappuccio d'argento (Studio FET), cappuccio blu (Vintage VCA), gonna chiara zigrinata (Vintage FET), «chicken head» nera (Vintage Opto); tacche a punti (Studio VCA/FET, Vintage VCA/FET) o a corona fitta (Opto); etichette «Threshold/Make Up» nello Studio VCA; Vintage VCA con i riquadri bordati, VU senza arco e tacche grigie lunghe, campi di picco chiari sui pannelli chiari; riga nera sopra il pannello, pannello 2 pt più alto e barra del nome 41 (finestra 1028×769 di contenuto + intestazione; Logic 1028×813 con 102 pt d'intestazione); vista Controlli alta fino a 931 − 102 | Sì, pannello contro i PNG della 13 (allineati sulla riga nera): **Studio VCA 15,7 %** (27: 33–36 %), **Vintage Opto 10,7 %**, **Platinum Digital 11,6 %**, **Vintage VCA 11,5 %** (26,0 % prima di ricampionare la sfumatura e togliere il riempimento dei riquadri) | `aspetto_dei_circuiti_della_13` (colori, stili, `title`, H = 711) |
| **Mixer ▸ Vista ▸ Tracce cartella**: nella vista Tracce la traccia cartella ha la sua strip al suo posto (con l'opzione spenta sparisce). Il motore non ha un bus della cartella, quindi la strip ha solo ciò che il motore applica alla cartella: Muto e Assolo (estesi al contenuto da `playback_view`), nome con il colore, clic = selezione, doppio clic = entra nella cartella (manuale 13 p. 644) | Sì: cartella creata da Funzioni ▸ Cartella ▸ Crea cartella, strip con l'icona, M/S e nome | `strip_delle_cartelle_nel_mixer` |
| **Componenti channel strip MIDI** (strip delle tracce MIDI esterne): Nome strumento (nome e canale), Programma e Banco (campo «--» senza valore; trascinare cambia, Alt+clic toglie), Assegna 1 = Rev (CC 91) e Assegna 2 = Chor (CC 93) secondo il menu; nell'Inspector sempre tutti | No (nessun progetto di prova con una traccia MIDI esterna) | — (il menu è nel test dei dump) |
| **Voci senza effetto possibile disattivate**: Altre tracce, Tutte le tracce con la stessa channel strip/strumento, Assegna 3…5 (motivo nel codice di `mixmenus::view_mb`) | No (solo test) | `menu_vista_e_opzioni_del_mixer_come_logic` (eccezioni `en` documentate), `strip_delle_cartelle_nel_mixer` |
| **Live Loops, strumento Zoom sulla griglia** (manuale 13 p. 720): con lo strumento Zoom (o Ctrl+Alt) trascinare apre un riquadro bianco; al rilascio il riquadro riempie la griglia (larghezza delle celle e scorrimento orizzontale, altezza delle righe = tracce come nell'area tracce); clic su una cella vuota = torna allo zoom di prima; puntatore lente | Sì con lo strumento Zoom scelto dal menu: riquadro di 2×2 celle ingrandito, clic su una cella vuota torna indietro. Ctrl+Alt tenuti con xdotool non arrivano a egui in Xvfb: non verificato | `strumento_zoom_sulla_griglia` |
| **Icone nei menu locali Modifica** (disegnate da zero nella colonna della spunta): Annulla ↶, Ripristina ↷ (anche «Impossibile…»), Taglia, Copia, Incolla, Elimina, Seleziona tutto; non su «Annulla/Ripristina mixer» e «… channel strip selezionate» (come il PNG). Accese nel Modifica del mixer (area editor e finestra), dell'area tracce, della griglia Live Loops e degli editor che usano `chrome::menus` (Piano roll, Partitura, Step sequencer, editor MIDI dello Step); la barra dei menu principale resta senza | Sì: Modifica del mixer (voci, ordine, separatori e icone come `menu_aperti/mixer_area_editor_Modifica.png`) e dello Step sequencer | — (le icone esistono solo disegnando: i test dei dump non cambiano) |
| **Step sequencer ▸ Modifica a schermo** (punto 7): voci, ordine, separatori e tasti come `menu_aperti/stepsequencer_Modifica.png`; diversi solo gli stati (nel PNG c'erano passi da annullare e step selezionati) e i tasti di Copia/Incolla riga (⌃C/⌃V di Logic = Ctrl+Alt+C/V di Sonora) | Sì | `menu_locali_step_sequencer_come_logic` |
| **Suite completa** (`cargo test -p engine -p sonora`) | — | prima esecuzione: 1 fallito (`strip_delle_cartelle_nel_mixer`, errore del test: con una sola corsia `pack_folder` non crea la traccia cartella; ora usa due tracce di strumento). Seconda esecuzione completa: **tutto verde** — engine 503 + binari 14, 11, 20, 121, 47, 10, 9, 28, 3, 1; sonora 264 (7 ignorati) |
| **Avvisi di compilazione: 0** (prima 408 nel binario, 425 con l'engine): `Id::new` → `Id::unique` (stessa funzione in egui 0.37), `Ui::id` → `scope_id`, `show_inside` → `show`, `State::offset` → `clamped_offset`, `horizontal_align`/`vertical_align` → `align`; tolto il codice mai chiamato (≈ 120 funzioni, costanti, metodi, campi e varianti: vecchi menu del Piano roll e del mixer, vecchia Libreria, vecchio pannello Channel EQ, esportazioni non collegate, campi scritti e mai letti, variante `Grid::Off`, `Glyph::Toolbar`), import inutili, commenti `///` davanti a `thread_local!`, un ramo irraggiungibile (`39` ripetuto in `spstyle.rs`). `cargo check --workspace`, `cargo check --tests -p sonora -p engine` e `cargo build -p sonora`: nessun avviso | — | suite completa (sotto) |

Residui di questa sessione (onesti):
- Compressor: Studio FET, Classic VCA e Vintage FET non confrontati a pixel (solo Studio VCA, Vintage Opto, Platinum e
  Vintage VCA). Per tutti i circuiti restano diversi il materiale delle manopole (riflessi,
  zigrinature, ombre), l'intestazione (egui invece della barra Liquid Glass della 13) e i testi (Inter invece del carattere di
  Logic). Non ci sono serie 0/50/100 % né viste Graph/Side Chain per circuito nell'audit.
- «Lascia la cartella» nello stile 13 anche nell'area tracce: visto a schermo, non misurato a pixel.
- Mixer: Sonora disegna l'area editor 1 pt più in basso del PNG (il Piano roll invece 1 pt più in alto): è la cornice
  dell'area editor, non la barra. Logic mostra il mixer scorso di 40 pt (guadagno nascosto), Sonora no.
- Cartelle nel mixer: niente fader, pan né plug-in sulla strip della cartella (nessun bus della cartella nel motore: servirebbe
  una pila di somma). La strip compare anche nell'Inspector quando è selezionata la traccia cartella.
- Icone dei menu: in Logic le voci delle sezioni con icone sono rientrate (testo a 39 pt) e quelle senza icone partono a 18;
  in Sonora tutte le voci hanno la colonna della spunta (10 pt) e l'icona sta lì, più piccola (circa 9 pt).
- Area Automazione/MIDI: altezza (110) e posizione dei controlli sono di Sonora (nessun PNG).
- Componenti MIDI: non verificati a schermo; Assegna 3…5 disattivati.

### Tutto ciò che resta aperto nel progetto (elenco definitivo, raccolto dalle sessioni 8–28 e dalla ROADMAP)

Le voci delle sessioni precedenti sono riportate come erano scritte e non sono state riverificate in questa sessione, salvo
dove è detto.

**Limiti di fondo (non risolvibili su Windows o senza dati)**
- Touch Bar / Force Touch, renderer degli altoparlanti integrati di macOS, codec Dolby Digital Plus / AC-4, progetti Logic 8–9
  (ROADMAP, «Limiti»).
- Servizi esterni: assistente intelligente, Splice, Sidecar/iPad, Audio Quick Look, ricerca in linguaggio naturale e per
  somiglianza del Browser, download dei pacchetti di suoni (sessioni 24–26).
- Stem Splitter: separazione con un algoritmo spettrale di Sonora, qualità non paragonabile alla rete di Logic (sessione 25).
- Nessun asset Apple: icone, illustrazioni dei musicisti, nomi dei pezzi e preset sono di Sonora per scelta.

**Da fare con dati che l'audit non ha («in attesa dell'audit»)**
- Interfacce dei plug-in: tutti gli effetti tranne Arpeggiator, Compressor, Channel EQ, ChromaVerb e Tape Delay hanno la vista
  generica (`PLUGIN_UI.md`); Tru-Tape Delay fuori dal compito. Compressor: niente scansioni 0/50/100 %, Graph/Side Chain per
  circuito, legge esatta del Knee; Channel EQ: Gain-Q coupling misurato solo per un modo, scala Warped, analizzatore senza PNG;
  ChromaVerb: Width/Mono Maker, legge del Decay, Visualizer; Tape Delay: Delay Time, Spread, Sync Time (sessioni 17–19).
- Automazione nelle intestazioni delle tracce, area Automazione/MIDI del Piano roll, editor della traccia audio, ciclo di salto,
  menu del «…» del mixer, finestra dell'Accordatore, cursore dello Zoom griglia di Live Loops: nessun PNG/AX (sessioni 12, 16,
  26, 27, 28).
- Session Player: schede Dettagli e Manuale, Bass, Keyboard, LFO/Slide/Inviluppo ricavati dallo stile del Drummer; voci di menu
  ipotizzate (Tom, Piatti, Movimento…); Brush Sweep/Taps; XY pad dei Synth Bass (sessioni 21–22).
- Step sequencer: colori del kit oltre cassa e rullante, menu Lunghezza motivo, dialogo Rendi casuale, palette, altezze dello
  Zoom verticale, legge dello Swing (sessione 20); traccia Accordi/gradi e MPE non implementati.
- Partitura: spaziatura delle note e delle pause di Logic, doppio rigo del pianoforte, inspector e Riquadro parti non confrontati
  col PNG, tavolozze fluttuanti, set del Riquadro parti, MusicXML senza teste/abbellimenti/cambi di chiave (sessioni 11, 13, 14).
- Dialoghi Crea nuova traccia / Scegli un progetto: colori stimati dai JPG (nessun PNG 1:1), «Channel strip vuoto» assente
  (sessione 21).

**Funzioni o comportamenti non fatti (si possono fare)**
- Mixer: bus della cartella/pila di somma per la strip della cartella; «Altre tracce», «Tutte le tracce con la stessa channel
  strip/strumento» (servono strip con un'identità propria), Assegna 3…5 delle strip MIDI; Read grigio sull'automazione spenta;
  Stereo Out con l'assistente di masterizzazione unito allo slot; scorrimento iniziale di 40 pt come Logic; etichette «Muto /
  Assolo» e «Nome» della legenda; ⇧G globale (ora solo con il fuoco sul mixer) (sessioni 24, 26, 27, 28).
- Piano roll: triangolo del marcatore d'inizio nel righello; Segui testina e Zoom orizzontale automatico accesi di default
  (spenti nel progetto dell'audit: serve un progetto nuovo della 13 per decidere); Ritmo smart MIDI, righello secondario e tracce
  globali nel piano roll solo come stato; righe della finestra separata con i colori dell'editor in basso (sessioni 11, 27).
- Live Loops: integrazione con Remix FX e profilo Launchpad; Ctrl+Alt per lo Zoom non verificato a schermo (sessioni 26, 28).
- Superficie sonora: Sidecar e lo strisciare sulle Chord Strips; «Tono polifonico» solo interruttore (sessioni 25–26).
- Browser: Preset di plugin caricati solo dalla finestra del plug-in; «Mostra attributi», Crescente/Decrescente e navigazione
  compatta senza vista; Ripeti accordi senza effetto (sessione 24).
- Inspector: Sorgente tonalità MIDI solo «Non attivo»; triangolo Focus del Browser (sessione 24).
- Area tracce / cartelle: «Unpack and merge» della cartella creata da Ruota (sessione 22); spostamento libero con Opzione e
  inserimento con Maiusc in più regioni nella Partitura (sessione 14).
- Ritmo smart: finestra «Applica il tempo della regione…», «Aggancia ai transienti», set multitraccia (sessione 13).
- Comandi da tastiera: collisioni dovute alla regola ⌃ → Ctrl+Alt (Step sequencer ⌃C/⌃V contro ⌃⌥C; Live Loops ⌃⌥⌘M/⌃⌥⌘R)
  e scorciatoie dei menu locali senza comando di Sonora (⌃T, ⌃M, ⌥⇧I, ⌃⌥⌘R…) (sessioni 11, 15, 20); test delle barre dei menu
  Mixer e Step sequencer ancora sui dump 12.3 (sessione 25).
- ROADMAP «Limiti» recuperabili su Windows: effetti interni multi-mono, Remix FX, Space Designer, Delay Designer, Quantec,
  MultiMeter surround; file multicanale oltre 2 canali; head tracking; Ableton Link, MMC/Locate, verifica con dispositivi MIDI
  reali; MIDI 2.0, automazione al campione, Quick Swipe e le altre opzioni «solo salvate»; più progetti in memoria; sidechain
  esterno, istanze e meter multicanale; verifica a runtime di Media Foundation su Windows.
- ROADMAP «Extra»: strumenti propri (campionatori e batterie, Alchemy, synth, strumenti vintage), contenuti di Sonora (patch,
  loop, kit, risposte all'impulso, gestore dei pacchetti), app di controllo remoto.

**Differenze di aspetto note e accettate solo perché non risolvibili senza asset o dati**
- Carattere Inter al posto di SF Pro (larghezze dei testi diverse: abbreviazioni del mixer, «Ingrss 1»); barra del titolo e
  intestazioni dei plug-in di egui invece di macOS 26; LCD che in Logic sale di 2 pt nella barra del titolo (sessione 24).
