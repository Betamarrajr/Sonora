# `plugin_params/` — parametri esatti dei plug-in di Logic Pro 12.3

Fonte: vista **Controlli** della finestra del plug-in (Vista ▸ Controlli), letta con l'accessibilità di macOS. Per ogni parametro Logic espone il **valore interno intero** (AXValue), l'intervallo (AXMinValue…AXMaxValue) e il **testo mostrato** (AXValueDescription, es. "20.0 Hz"). Ogni cursore è stato portato dal minimo al massimo un passo alla volta, registrando il testo a ogni passo, e poi rimesso al default.

## File
- `<Plugin>.json`: scheda pulita del plug-in: elenco parametri con `nome_it`, `nome_en`, `tipo` (cursore, casella, menu, radio), `default` (valore interno) e `default_testo`, `min`, `max`, `step`, `legge` (curva) oppure `opzioni`. Esempio completo: `ChannelEQ.json`.
- `<Plugin>_default.json`: tutti i parametri con il valore all'inserimento (preset di default).
- `<Plugin>_scan.json` / `<Plugin>_scan_<parametro>.json`: scansione completa `[valore_interno, testo]` per ogni cursore: è la **tabella di verità** da usare per la mappatura valore → testo e per verificare le formule.

## Come usarle in Sonora
1. Il parametro interno di Sonora deve avere **lo stesso numero di passi** (min…max) di Logic, così automazioni, trascinamento e ⌥-clic danno gli stessi valori.
2. La conversione passo → valore fisico va presa dalla `legge` (formula o tratti) e controllata contro la scansione: 0 scarti.
3. Il testo mostrato deve avere lo stesso formato (decimali, segno +, unità, "k").
4. Nella vista Controlli i nomi dei parametri sono **in inglese anche con Logic in italiano**: `nome_it` = `nome_en`.

## Stato
| Plug-in | Parametri | Scansione | Editor grafico | Misure audio |
|---|---|---|---|---|
| Channel EQ | ✅ 46 | ✅ | ✅ 16 stati (guadagno, Q, shelf, pendenze 6–48 dB) | ⬜ servono i WAV di prova |
| Compressor | ✅ 25 | ✅ (Ratio, Release, Q: tabella) | ✅ 7 circuiti, Meter/Graph, Side Chain, manopole 0/50/100% | ⬜ |
| ChromaVerb | ✅ 59 | ✅ (Decay, Mod Speed, Q: tabella; Width e Mono Maker da misurare in stereo) | ✅ MAIN/DETAILS, manopole 0/50/100% | ⬜ |
| Tape Delay | ✅ 19 | ✅ (Cut, Sync Time: tabella; Feedback fino al 600% da confermare) | ✅ 11 controlli a 0/25/50/75/100% | ⬜ |
| Space Designer, Pitch Shifter, Limiter, Arpeggiator | ⬜ | ⬜ | ⬜ | ⬜ |

## Editor grafico (`../screenshot/editor/<Plugin>/`)
I numeri della vista Controlli non bastano per ricostruire l'aspetto: per ogni plug-in c'è anche la serie di PNG 1:1 dell'**Editor** con i parametri a 0/25/50/75/100% (Tape Delay: un parametro alla volta; ChromaVerb: tutti insieme a 0/50/100%), più `sweep.json` / `analisi.json` con:
- legge dell'indice delle manopole (angolo in funzione dell'indice interno, centro e raggio in punti);
- aspetto di archi, indici, fader, testi e colori;
- schede (MAIN/DETAILS…), pulsanti speciali, varianti.

Regola generale osservata finora: **l'indice delle manopole è lineare rispetto al valore interno** (non al valore mostrato), con lo 0% in basso a sinistra, il 50% a ore 12 e il 100% in basso a destra. Corsa: Tape Delay 300°, ChromaVerb circa 312°.
