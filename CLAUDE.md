# Sonora — regole di lavoro

- Rispondere sempre in italiano.
- **Regola base:** ogni funzionalità si implementa partendo dal **manuale ufficiale di Logic Pro**
  (Logic Pro User Guide, Instruments, Effects su support.apple.com) e da fonti online affidabili.
  Il comportamento descritto nel manuale va riprodotto 1:1, non dedotto dagli screenshot.
- Gli screenshot forniti dall'utente (Logic per Mac) servono per:
  - l'interfaccia (layout, nomi italiani delle voci);
  - non perdere nessuna voce o funzionalità sparsa per il programma;
  - verificare i comportamenti (es. cosa si genera creando una traccia, cosa compare nel mixer).
- Prima di dichiarare finita una fase: confrontare voce per voce con il manuale, verificare che ogni
  controllo abbia effetto (test automatici), controllare che i simboli usati esistano nei font di egui.
- Niente build finché l'utente non la chiede.
- Niente asset o nomi Apple (preset, kit, layout vanno inventati); niente reverse engineering di Logic.

## Risparmio di contesto e token (da D:\Download\Sonora\Claude.md)
- Prima di leggere un file intero, cercare con grep e leggere solo ciò che serve.
- Per esplorare il progetto, usare un subagente e riportare solo il riassunto.
- Mostrare la diff, non il file completo.
- Non ripetere ciò che è già stato deciso nella sessione.
- Se si cambia compito, proporre /compact o una nuova sessione.
- Risposte brevi per impostazione predefinita.
