# Fase 22 — gap di fedeltà col manuale (Logic Pro Effects User Guide)

Testo del manuale estratto in `tool portable\manuale-effects.txt` (pdftotext). Riferimenti riga inclusi.

## Gap motore (parametri/DSP da rivedere)

1. ✅ **Expander** (man. 4803-4848): Logic è un **upward expander** — Ratio 1:1…0.5:1, Gain,
   Auto Gain, Knee, Attack, Release, Output Clip (Off/Soft/Hard), Peak/RMS.
   Il nostro è un downward (ratio 1..10, range_db): comportamento opposto. Da rivedere.
2. ✅ **Compressor** (4349-4496): Auto Gain a 3 stati (Off / 0 dB / −12 dB) non bool; Input Gain;
   Auto Release; filtro sidechain completo (LP/BP/HP/ParEQ/HS + Q + Gain + Listen, il nostro
   ha solo HP freq); sezione Output (Limiter on/off + soglia + Distortion Off/Soft/Hard/Clip).
   OK: threshold/ratio/knee/attack/release/mix, 4 mode con detettori diversi (RMS Platinum,
   FET veloce, Opto program-dependent, VCA).
3. ✅ **DeEsser 2** (4631-4690): manca Max Reduction separato dal Threshold; Mode Relative/Absolute;
   Range Split/Wide; filtro Lowpass/Peak; Filter Solo (il nostro `listen` copre solo questo).
4. ✅ **Enveloper** (4754-4788): parametri Logic = Threshold, Attack Gain %, Attack Time,
   Release Time, Release Gain %, Out Level, Lookahead. I nostri (in_gain, attack, sustain,
   out_gain) non corrispondono. Da riscrivere.
5. ✅ **Limiter** (4872-4913): manca Output Level separato dal Gain (il nostro ceiling lo copre),
   Mode Legacy/Precision, True Peak (precision). OK: gain, release, lookahead, soft knee.
6. ✅ **Adaptive Limiter** (4268-4300): manca Lookahead param, Remove DC, True Peak.
   OK: Gain (drive_db), Out Ceiling, margin meters da aggiungere in UI.
7. ✅ **Gain** (18060-18091): manca **Balance**, **Swap L/R**, **Mono**. OK: gain, phase L/R.
8. ✅ **I/O** (18106-18134): manca Input Volume, Dry/Wet, Latency Offset/Ping, Format Mid/Side
   (i popup Output/Input hardware non si applicano a una DAW interna — usare i bus).
9. ✅ **Test Oscillator** (18205-18245): manca la **Sine Sweep mode** (Time, Linear/Log,
   Start/End Freq, Trigger Single/Continuous); nel Test Tone mancano Needle Pulse, Decorrelated,
   Dim −18 dB. Freq range manuale 1 Hz-22 kHz (nostro 10-20000).
10. ✅ **Multipressor** (4963-5047): per banda manca espansione (thr/ratio/reduction), Peak/RMS,
    Attack, Release, on/off/bypass/solo; globali: Auto Gain popup, Lookahead. Il nostro ha
    solo thr/ratio/out per banda + crossover + trim.
11. ✅ **Tuner** (9565-9585): Reference Tuning 410-470 Hz a passi di 0,1 Hz, Keynote
    (nome nota + ottava) come parametro MIDI, Mute. OK: cents, verde/arancio.
12. ✅ **Down Mixer** (18039-18044): formato di destinazione Stereo/Mono; slider di livello per
    ogni canale del formato (Sinistro/Destro in stereo, Mono in mono), con fondo scala −60 dB
    = muto e trim generale. Nel motore stereo non esistono i canali surround di Logic: i nomi
    degli slider seguono il formato di destinazione, come nel manuale.

## Gap UI (finestre, da sfxwin.rs)

13. ✅ **Level Meter** (8856-8892): Mode (Peak / RMS / Peak&RMS / True Peak / True Peak&RMS),
    Target level con linea sulla barra, Peak Hold numerico per canale azzerabile col click
    (massimo del tipo selezionato, non un tempo). True peak con oversampling 4× (Catmull-Rom).
14. ✅ **Loudness Meter** (8935-8957): Target line −30…0 LUFS, letture Momentaneo/Breve/Integrato,
    LU Range da istogramma con gating relativo −20 LU, Start/Pausa, Reset, View H/V.
15. ✅ **Correlation Meter** (8790-8830): barra di movimento con storia (64 punti), linea del picco
    negativo storico, View H/V, Reaction Veloce/Media/Lenta, click per azzerare.
16. ✅ **BPM Counter** (8748-8767): LED lampeggiante durante la misura e fisso a misura conclusa,
    range 80-160 BPM, bottoni ÷2 e ×2 (solo visualizzazione), click sul display per azzerare.
17. ✅ **MultiMeter** (8967-9026): Analyzer con Top/Range, Goniometro (lissajous ruotato 45°),
    vista Completa, Detection L/R/LR max/Mono, Mode Peak/Slow RMS/Fast RMS, letture di
    correlazione e picco.
18. ✅ **Match EQ** (6212-6425): learn sorgente/riferimento, pulsante Match, Apply −100…200%
    (negativo inverte), Ease-In/Ease-Out con due frequenze ciascuno, Limit Boost/Cut con
    massimo regolabile, Phase (Minima / Lineare / Minima a latenza zero, lineare via OLA),
    Action menu (azzera/copia/incolla spettro). Channel Link, Hide Others e i menu dei canali
    surround non si applicano a un'istanza stereo (in Logic sono assenti su canali mono/stereo).
19. ✅ **Vintage EQ** (6637-6790): 3 modelli (Console 3 bande + low cut 18 dB/oct;
    Graphic 10 bande ±12 con Tune; Tube upper/lower) + comuni Drive, Output Model
    (Morbido/Punchy/Setoso), Phase Naturale/Lineare, Volume ±25. Fase lineare via OLA (latenza 512).
20. ✅ **Channel EQ / Linear Phase EQ** (5487-5616, 5875+): conforme (8 bande: HP, low shelf,
    4 param, high shelf, LP + master gain + analyzer). Linear Phase: parametri identici OK.
21. ✅ **Noise Gate** (5116-5153): 13/13 parametri — Threshold, Reduction/Ducking, Hysteresis,
    Open/Close, Attack, Hold, Release, Lookahead, Tipo (Gate/Ducker), Characteristics
    (Bandpass/Band Reject), Monitor, Filter con High/Low Cutoff. Come da manuale, senza
    sidechain esterna il segnale d'ingresso fa da controllo.

## Voci non replicabili 1:1 (e perché)

- **Sidechain esterna** (Noise Gate Ducker, Compressor, Match EQ Reference): Sonora non ha un bus
  di key routing tra tracce; il controllo è quindi sempre il segnale in ingresso, che è esattamente
  il comportamento del manuale quando "no external side chain is selected". Ducker e i filtri
  sidechain sono implementati.
- **Canali surround nel Down Mixer stereo** (Center/LFE): il Down Mixer della Fase 22 gira su un
  buffer L/R; per il manuale il numero di slider dipende dal formato di *destinazione*, quindi
  Stereo→Mono ne ha uno solo. Il downmix multicanale esiste separatamente negli insert surround
  (`SurFx::DownMixer`: formato di destinazione + gestione LFE), dove C/LFE ci sono ma senza
  slider di livello per canale.
- **Match EQ Channel Link / Hide Others / LFE Handling**: servono a gestire curve separate per
  canale. Il nostro Match EQ ha una curva unica applicata a L e R, cioè un link fisso al 100%;
  "Hide Others" non ha nulla da nascondere e LFE Handling vale solo per istanze surround.
  Per averli servirebbe il modello a curve per canale (L/R) con blend.

## Correzioni trasversali

- Tempi di dinamica: tutti i DSP usavano `exp(-1/(τ·sr))` come fattore di aggiornamento del
  filtro (`x += (target - x) * c`), cioè un coefficiente ≈ 1: attacco/rilascio risultavano
  istantanei. Ora il fattore è `1 - exp(...)` in compressore, limiter, adaptive limiter,
  multipressor, gate/ducker, expander, enveloper, de-esser e misuratori. Test di regressione:
  `dynamics_attack_and_release_are_time_based`.

## Convenzioni

- Nomi Apple (Platinum Digital, Silky/Punchy/Smooth, ecc.): da inventare (regola CLAUDE.md).
- Ordine proposto: 7, 5, 11, 13, 14 (piccoli) poi 1, 3, 4 (DSP), poi 6, 9, 15-17, poi 2, 10, 18-20.
