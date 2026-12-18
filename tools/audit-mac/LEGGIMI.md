# Strumenti dell'audit su Logic Pro (Mac)

Questi script leggono l'interfaccia di Logic Pro tramite l'API di **accessibilità** di macOS (System Events, JXA)
e salvano menu, alberi delle finestre, misure, parametri dei plug-in e screenshot. Non analizzano né modificano il
binario dell'app.

## Come si usano

1. Sul Mac serve una cartella condivisa con la macchina di lavoro, ad esempio via WebDAV. Su un percorso montato via
   WebDAV `watcher.js` legge e scrive con `curl`, perché la cache di macOS non è affidabile.
2. Nel Terminale del Mac, a cui vanno dati i permessi di Accessibilità e Registrazione schermo:
   `osascript -l JavaScript watcher.js /percorso/della/cartella/ax`
3. Dalla macchina di lavoro: `bash send.sh "JSON.stringify(wf())" 2000 150`. Il comando viene eseguito con
   `lib.js` caricato e il risultato torna in `out.txt`.

Esempi di funzioni in `lib.js`:
- `fixFrame()` riporta la finestra principale nella cornice (0,31) 2560×1396;
- `mbSaveOpen(nome)` salva la barra dei menu letta con i menu aperti;
- `ctxAt(x,y,file,png)` salva un menu contestuale;
- `dumpSave(nome)` salva l'albero di una finestra;
- `plugCtl(tag)` salva i parametri di default di un plug-in;
- `scanOneSafe(...)` scandisce tutti i valori di un parametro;
- `crop(...)` e `shot(...)` fanno gli screenshot.

`menu_diff13.py`, `kc_diff.py` e `plug_cmp.py` confrontano due versioni di Logic: menu, comandi da tastiera e
parametri dei plug-in.

## Attenzione

- `watcher.js` esegue **qualsiasi** codice trovi in `cmd.js`: va usato solo in una cartella privata.
- Ogni comando deve durare meno di 2 minuti. Una lettura AX molto grande, come una tabella di migliaia di righe,
  blocca lo script, quindi le letture lunghe vanno spezzate.
- Le finestre dei plug-in vanno chiuse con il loro pulsante e mai con ⌘W, che chiude la finestra principale.
- Non usare `keystroke` se non si è certi di dove sia il fuoco: il testo può finire tra i comandi da tastiera.
- Alcuni indici di `byPath([...])` dipendono dalla disposizione della finestra e dalla versione di Logic.
