# Interfacce dei plug-in (Sonora 0.26)

Fonte grafica: solo screenshot dell'audit (`/home/claude/audit26/audit/Audit_S4`). Codice: `app/src/plugui/` (kit di widget `mod.rs`, colori `theme.rs`, `arp.rs`, `comp.rs`).
Prove a schermo: `SONORA_OPEN_ARP=<scheda 0–3>` o `SONORA_OPEN_COMP=1` con `gui.sh` aprono la finestra all'avvio (aggancio in `plugui::debug_open`).

| Plugin | Grafica | Comportamento | Verificato a schermo | Note |
|---|---|---|---|---|
| Arpeggiator (Effetto MIDI) | Disegnata 1:1 su s4_156–159: Play/Latch/Mode/Delete Last/Clear, NOTE ORDER (Rate, 6 direzioni, Variation, Oct Range), schede PATTERN/OPTIONS/KEYBOARD/CONTROLLER | Tutti i controlli scrivono `ArpeggiatorParams` letti da `engine/src/midifx.rs` (verificato campo per campo); clic, trascinamenti, doppio clic/Alt+clic = default, menu (Rate, Mode, Input Snap, Root, Scale, Cycle Length, MIDI Controller/Destination); test `plugui::arp` (8) | Sì: le 4 schede accanto a Logic; clic sulle direzioni verificato | Swing mostrato nella scala di Logic (50 % = dritto): il motore arriva a ½ passo = 75 %; oltre il 75 % e sotto il 50 % in attesa (range di Logic non documentato dall'audit). Intestazione comune (pluginwin) non rifinita qui. Menu Smart Control dell'arpeggiatore (s4_155) non fatto. |
| Compressor | Editor rifatto 1:1 sui PNG `screenshot/editor/Compressor/` (1028 × 706 pt di contenuto, misure in punti): 7 pulsanti dei circuiti, Side Chain/Output, VU con Meter/Graph (arco, tacche e ago misurati), manopole grandi/piccole con corsa ±150° lineare sul passo, scale all'angolo del passo del valore, Auto Gain, AUTO, Limiter con LED, Distortion e Mode a scatti, misuratori +3…−60, vista Side Chain (DETECTION MAX/SUM, PEAK/RMS, FILTER OFF/LISTEN/ON, Frequency, Mode, Q, Gain grigio se non serve), vista Graph (curva −40…0 e storico). Vista Controlli di Logic (`plugui/controls.rs`) | Parametri con gli stessi passi di Logic (`engine::logicpar`, generati da `engine/data/plugin_params/`): 25 parametri, testi esatti di ogni passo, default del preset di Logic. DSP: Peak/RMS, Max/Sum, State Off/Listen/On, limitatore vero, distorsione Soft/Hard/Clip come nel manuale, Auto Release dipendente dal programma, controlli nascosti di un circuito senza effetto. ⌥-clic = default, doppio clic = valore scritto, trascinamento, automazione sui passi. Test `logic_plugin_params` (engine) e `plugui::comp`, `plugui::controls` | Platinum Digital (Meter, Graph, Side Chain) e vista Controlli: sì (sessione 17) | Gli altri 6 circuiti hanno colori campionati dai PNG ma la stessa disposizione e lo stesso disegno di manopole e pulsanti del Platinum: non 1:1 (manopole a barra, LED, pulsanti tondi non disegnati). Curva del grafico: gomito di Logic più largo di quello di Sonora. Intestazione comune non rifatta. |
| Chord Trigger (Effetto MIDI) | Generica (controlli egui) | Parametri reali | No | In attesa dell'audit |
| Modifier (Effetto MIDI) | Generica (controlli egui) | Parametri reali | No | In attesa dell'audit |
| Modulator (Effetto MIDI) | Generica (controlli egui) | Parametri reali | No | In attesa dell'audit |
| Note Repeater (Effetto MIDI) | Generica (controlli egui) | Parametri reali | No | In attesa dell'audit |
| Randomizer (Effetto MIDI) | Generica (controlli egui) | Parametri reali | No | In attesa dell'audit |
| Scripter (Effetto MIDI) | Generica (controlli egui) | Parametri reali | No | In attesa dell'audit |
| Transposer (Effetto MIDI) | Generica (controlli egui) | Parametri reali | No | In attesa dell'audit |
| Velocity Processor (Effetto MIDI) | Generica (controlli egui) | Parametri reali | No | In attesa dell'audit |
| Registra MIDI su traccia qui | Testo descrittivo | — | No | In attesa dell'audit |
| AVerb (Legacy) | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Adaptive Limiter | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Amp Modeler | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| AutoFilter | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| BPM Counter | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Bass Amp | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Bass Amp (Legacy) | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Beat Breaker | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Binaural Post-Processing | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Bitcrusher | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Channel EQ | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Chorus | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| ChromaGlow | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| ChromaVerb | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Clip Distortion | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Correlation Meter | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| DJ EQ (Legacy) | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| DeEsser (Legacy) | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| DeEsser 2 | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Delay Designer | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Denoiser (Legacy) | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Direction Mixer | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Distortion | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Distortion II | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Down Mixer | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Ducker (Legacy) | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| EVOC 20 Filterbank | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| EVOC 20 TrackOscillator | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Echo | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| EnVerb | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Ensemble | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Enveloper | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Exciter | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Expander | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Fat EQ (Legacy) | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Flanger | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Fuzz-Wah | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Gain | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Grooveshifter (Legacy) | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Guitar Amp Pro (Legacy) | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| I/O | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Level Meter | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Limiter | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Linear Phase EQ | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Loudness Meter | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Mastering Assistant | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Match EQ | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Microphaser | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Modulation Delay | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| MultiMeter | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Multipressor | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Noise Gate | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Overdrive | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Pedalboard | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Phase Distortion | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Phaser | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Phat FX | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Pitch Correction | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Pitch Shifter | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Quantec Room Simulator | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Remix FX | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Ringshifter | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Rotor Cabinet | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Sample Delay | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Scanner Vibrato | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Silver EQ (Legacy) | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| SilverVerb | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Single Band EQ | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Single-Band EQ (Legacy) | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Space Designer | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Spectral Gate | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Speech Enhancer (Legacy) | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Spreader | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Step FX | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Stereo Delay | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Stereo Spread | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| SubBass | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Tape Delay | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Test Oscillator | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Tremolo | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Tuner | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Vintage Console EQ | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Vintage Graphic EQ | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Vintage Tube EQ | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Vocal Transformer | Generica / editor esistente in `sfxwin.rs` | Parametri reali | No | In attesa dell'audit |
| Strumenti interni (Synth, Drums) | Generica | Parametri reali | No | In attesa dell'audit (s4_006 mostra solo l'editor di uno strumento non presente in Sonora) |
| Plug-in esterni (VST/AU/CLAP) | Editor del plug-in / vista Controlli generica | — | No | Vista Controlli generica documentata da s4_010–012: non trattata qui |
