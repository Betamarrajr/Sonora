//! Motore di notazione della partitura: dalle note MIDI alle misure (valori, pause, legature di
//! valore, alterazioni secondo la tonalità), e dalle misure al disegno su qualsiasi superficie
//! (schermo, SVG per la stampa) e al MusicXML. Una sola descrizione serve a tutti e tre, così
//! quello che si vede è quello che si stampa e si esporta.

use engine::{Project, ScoreSymbol, PPQ};

// ================================================================== modello musicale

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clef {
    Treble,
    Bass,
    Alto,
    Tenor,
    Perc,
    /// Chiavi d'ottava del Riquadro parti (violino 8 sotto/sopra, basso 8 sotto).
    Treble8vb,
    Treble8va,
    Bass8vb,
}

impl Clef {
    /// Grado diatonico della riga inferiore (Do4 = 4·7 = 28).
    pub fn bottom_step(self) -> i32 {
        match self {
            Clef::Treble | Clef::Perc => 30, // Mi4
            Clef::Bass => 18,                // Sol2
            Clef::Alto => 24,                // Fa3
            Clef::Tenor => 22,               // Re3
            Clef::Treble8vb => 23,
            Clef::Treble8va => 37,
            Clef::Bass8vb => 11,
        }
    }
    /// Chiave dal codice del Riquadro parti (`ScoreSymbol::clef`).
    pub fn from_code(c: u8) -> Clef {
        [Clef::Treble, Clef::Bass, Clef::Alto, Clef::Tenor, Clef::Perc, Clef::Treble8vb, Clef::Treble8va, Clef::Bass8vb][c as usize % 8]
    }
    /// Disegno di base e ottava (−1 sotto, +1 sopra).
    pub fn base(self) -> (Clef, i32) {
        match self {
            Clef::Treble8vb => (Clef::Treble, -1),
            Clef::Treble8va => (Clef::Treble, 1),
            Clef::Bass8vb => (Clef::Bass, -1),
            c => (c, 0),
        }
    }
    /// Riga di riferimento della chiave (spazi dalla riga inferiore): Sol, Fa, Do.
    fn anchor(self) -> f32 {
        match self.base().0 {
            Clef::Treble => 1.0,
            Clef::Bass | Clef::Tenor => 3.0,
            _ => 2.0,
        }
    }
    fn xml(self) -> (&'static str, u8) {
        match self.base().0 {
            Clef::Treble => ("G", 2),
            Clef::Bass => ("F", 4),
            Clef::Alto => ("C", 3),
            Clef::Tenor => ("C", 4),
            _ => ("percussion", 2),
        }
    }
}

/// Chiave in vigore a un tick su un rigo, dai cambi di chiave del Riquadro parti.
pub fn clef_at(base: Clef, changes: &[(u64, Clef)], tick: u64) -> Clef {
    changes.iter().rev().find(|c| c.0 <= tick).map(|c| c.1).unwrap_or(base)
}

/// Nota scritta: grado diatonico, alterazione (−1, 0, +1) e testa (x per le percussioni).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spelled {
    pub step: i32,
    pub alter: i8,
    pub x_head: bool,
    /// Testa (campo `sattr::HEAD`: 0 normale, 1 croce, 2 rombo, 3 barra, 4 triangolo,
    /// 5 quadrato, 6 cerchio con croce, 7 grigia, 8 tra parentesi).
    pub head: u8,
}

/// Quinte dell'armatura (positive = diesis) per una tonalità.
pub fn key_fifths(root: u8, minor: bool) -> i8 {
    let major_root = if minor { (root + 3) % 12 } else { root % 12 };
    [0, -5, 2, -3, 4, -1, 6, 1, -4, 3, -2, 5][major_root as usize]
}

/// Alterazione dell'armatura per ognuna delle 7 lettere (Do…Si).
pub fn key_alters(fifths: i8) -> [i8; 7] {
    let mut a = [0i8; 7];
    const SHARPS: [usize; 7] = [3, 0, 4, 1, 5, 2, 6];
    const FLATS: [usize; 7] = [6, 2, 5, 1, 4, 0, 3];
    if fifths > 0 {
        for &l in &SHARPS[..fifths as usize] {
            a[l] = 1;
        }
    } else {
        for &l in &FLATS[..(-fifths) as usize] {
            a[l] = -1;
        }
    }
    a
}

const LETTER_PC: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];

/// Grafia di un'altezza nella tonalità indicata (diesis nelle tonalità con diesis, bemolli nelle altre).
pub fn spell(pitch: u8, fifths: i8) -> Spelled {
    let pc = pitch % 12;
    let oct = pitch as i32 / 12 - 1;
    let alters = key_alters(fifths);
    // Prima la nota naturale o alterata come nell'armatura.
    for l in 0..7 {
        let base = LETTER_PC[l] as i8 + alters[l];
        if (base.rem_euclid(12)) as u8 == pc {
            let o = oct + if base < 0 { 1 } else if base >= 12 { -1 } else { 0 };
            return Spelled { step: o * 7 + l as i32, alter: alters[l], x_head: false, head: 0 };
        }
    }
    let (letter, alter): (usize, i8) = if fifths >= 0 {
        [(0, 0), (0, 1), (1, 0), (1, 1), (2, 0), (3, 0), (3, 1), (4, 0), (4, 1), (5, 0), (5, 1), (6, 0)][pc as usize]
    } else {
        [(0, 0), (1, -1), (1, 0), (2, -1), (2, 0), (3, 0), (4, -1), (4, 0), (5, -1), (5, 0), (6, -1), (6, 0)][pc as usize]
    };
    Spelled { step: oct * 7 + letter as i32, alter, x_head: false, head: 0 }
}

/// Grafia con l'alterazione scritta dal Riquadro parti (`sattr::ALT`), se ancora coerente con
/// l'altezza (la nota naturale dev'essere un tasto bianco); altrimenti la grafia normale.
pub fn written_spell(pitch: u8, attr: u64, normal: Spelled) -> Spelled {
    let a = engine::sattr::get(attr, engine::sattr::ALT) as i32;
    if a == 0 {
        return normal;
    }
    let alter = a - 3;
    let nat = pitch as i32 - alter;
    if !(0..=127).contains(&nat) {
        return normal;
    }
    let pc = nat.rem_euclid(12) as u8;
    let Some(l) = LETTER_PC.iter().position(|x| *x == pc) else { return normal };
    Spelled { step: (nat / 12 - 1) * 7 + l as i32, alter: alter as i8, ..normal }
}

/// Alterazione trascinata dal Riquadro parti su una nota (altezza mostrata `pitch`, attributi,
/// quinte della tonalità in vigore, già con l'enarmonia forzata): la nota resta sul suo grado
/// scritto con l'alterazione `a` (−2…+2). Restituisce la nuova altezza e gli attributi (ALT
/// impostata, enarmonia forzata tolta).
pub fn apply_alter(pitch: u8, attr: u64, fifths: i8, a: i8) -> (u8, u64) {
    let cur = written_spell(pitch, attr, spell(pitch, fifths));
    let np = pitch_with_alter(cur.step, a);
    (np, engine::sattr::set(attr & !3, engine::sattr::ALT, (a as i32 + 3) as u32))
}

/// Altezza della nota scritta sul grado `step` con l'alterazione `alter` (−2…+2).
pub fn pitch_with_alter(step: i32, alter: i8) -> u8 {
    let l = step.rem_euclid(7) as usize;
    let oct = step.div_euclid(7);
    ((oct + 1) * 12 + LETTER_PC[l] as i32 + alter as i32).clamp(0, 127) as u8
}

/// Altezza MIDI di un grado diatonico nella tonalità (con l'alterazione dell'armatura).
pub fn step_to_pitch(step: i32, fifths: i8) -> u8 {
    let l = step.rem_euclid(7) as usize;
    let oct = step.div_euclid(7);
    ((oct + 1) * 12 + LETTER_PC[l] as i32 + key_alters(fifths)[l] as i32).clamp(0, 127) as u8
}

/// Batteria General MIDI sul rigo delle percussioni: grado e testa a croce per i piatti.
pub fn drum_spell(pitch: u8) -> Spelled {
    let (step, x) = match pitch {
        35 | 36 => (31, false),          // cassa: Fa4
        37 | 38 | 39 | 40 => (35, false), // rullante: Do5
        41 | 43 => (32, false),          // tom basso
        45 | 47 => (34, false),          // tom medio
        48 | 50 => (36, false),          // tom alto
        42 | 44 | 46 => (37, true),      // charleston: Sol5
        49 | 52 | 55 | 57 => (38, true), // crash: La5
        51 | 53 | 59 => (36, true),      // ride: Fa5
        _ => (33, false),
    };
    Spelled { step, alter: 0, x_head: x, head: x as u8 }
}

pub fn drum_pitch_for_step(step: i32) -> u8 {
    match step {
        ..=31 => 36,
        32 | 33 => 41,
        34 => 45,
        35 => 38,
        36 => 48,
        37 => 42,
        _ => 49,
    }
}

/// Nota della partitura con il suo riferimento alla regione.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteRef {
    pub track: u64,
    pub region: u64,
    pub index: usize,
}

/// Elemento di una misura: accordo (anche di una nota) o pausa.
#[derive(Clone, Debug)]
pub struct Event {
    /// Posizione dall'inizio della misura (tick).
    pub pos: u64,
    /// Valore base (PPQ·4 = semibreve) e punto.
    pub base: u64,
    pub dotted: bool,
    /// Note dell'accordo (vuoto = pausa), con alterazione da mostrare.
    pub notes: Vec<(Spelled, Option<i8>, u8, NoteRef)>,
    pub tie_start: bool,
    pub tie_stop: bool,
    /// Gambo dagli Attributi nota: 0 automatico, 1 su, 2 giù, 3 nascosto.
    pub stem: u8,
    /// Segnaposto di una pausa inserita a mano: occupa il suo spazio nella misura ma la disegna
    /// il simbolo (selezionabile) del Riquadro parti.
    pub hidden: bool,
}

impl Event {
    pub fn is_rest(&self) -> bool {
        self.notes.is_empty()
    }
    pub fn dur(&self) -> u64 {
        if self.dotted { self.base * 3 / 2 } else { self.base }
    }
}

/// Una voce della misura. La voce si ricava dal canale MIDI della nota: canale 1 = voce 1,
/// canale 2 = voce 2, e così via (canale 0 = voce 1). È il modello della partitura di Logic.
#[derive(Clone, Debug)]
pub struct Voice {
    /// Numero di voce, da 0 (voce 1) in su.
    pub index: u8,
    pub events: Vec<Event>,
}

pub struct Measure {
    pub start: u64,
    pub len: u64,
    pub sig: (u32, u32),
    pub fifths: i8,
    pub voices: Vec<Voice>,
}

impl Measure {
    /// Tutti gli eventi delle voci (per la larghezza e l'esportazione).
    pub fn events(&self) -> impl Iterator<Item = &Event> {
        self.voices.iter().flat_map(|v| v.events.iter())
    }
    /// Numero di eventi di tutte le voci.
    pub fn event_count(&self) -> usize {
        self.voices.iter().map(|v| v.events.len()).sum()
    }
    /// Vero se la misura non contiene note (solo pause).
    pub fn is_empty(&self) -> bool {
        self.voices.iter().all(|v| v.events.iter().all(|e| e.is_rest()))
    }
}

/// Un rigo: chiave e filtro delle altezze (pianoforte: violino ≥ Do4, basso sotto).
#[derive(Clone)]
pub struct StaffDef {
    pub clef: Clef,
    pub lo: u8,
    pub hi: u8,
}

pub struct Part {
    pub track: u64,
    pub name: String,
    pub staves: Vec<StaffDef>,
    pub transpose: i8,
    /// Misure per rigo.
    pub measures: Vec<Vec<Measure>>,
    /// Regioni MIDI della traccia come le mostra la vista lineare (`logic_span`), in ordine.
    pub spans: Vec<(u64, u64)>,
    /// Abbellimenti (note con Indipendente ▸ Abbellimento indipendente): fuori dal ritmo,
    /// disegnati piccoli prima della nota a cui portano (fine = inizio + durata).
    pub graces: Vec<Grace>,
    /// Per rigo: pause inserite a mano (inizio, fine) e intervalli coperti (anche dalle pause
    /// di più misure), da `staff_ctx`.
    pub user_rests: Vec<Vec<(u64, u64)>>,
    pub covered: Vec<Vec<(u64, u64)>>,
}

/// Abbellimento: inizio e fine assoluti, altezza scritta, attributi e riferimento.
#[derive(Clone, Copy, Debug)]
pub struct Grace {
    pub start: u64,
    pub end: u64,
    pub pitch: u8,
    pub sattr: u64,
    pub r: NoteRef,
}

/// Stile di rigo della traccia: 0 Automatico, 1 Pianoforte, 2 Violino, 3 Basso, 4 Percussioni;
/// gli stili personalizzati (id) scelgono chiave e trasposizione.
pub fn staves_for(p: &Project, track: &engine::Track, notes: &[(u8, u64, u64, NoteRef)]) -> (Vec<StaffDef>, i8) {
    let full = |c| StaffDef { clef: c, lo: 0, hi: 127 };
    let piano = vec![StaffDef { clef: Clef::Treble, lo: 60, hi: 127 }, StaffDef { clef: Clef::Bass, lo: 0, hi: 59 }];
    // Stili personalizzati (Stili di rigo): 5 = il primo dell'elenco, 6 il secondo…
    if let Some(def) = (track.params.staff_style as usize).checked_sub(5).and_then(|k| p.staff_styles.get(k)) {
        let c = [Clef::Treble, Clef::Bass, Clef::Alto, Clef::Tenor, Clef::Perc][def.clef as usize % 5];
        return (vec![full(c)], def.transpose);
    }
    match track.params.staff_style {
        1 => (piano, 0),
        2 => (vec![full(Clef::Treble)], 0),
        3 => (vec![full(Clef::Bass)], 0),
        4 => (vec![full(Clef::Perc)], 0),
        _ => {
            if matches!(track.instrument, engine::Instrument::Drums(_)) || track.session_player().is_some_and(|sp| sp.kind == engine::model::SessionPlayerKind::Drummer) {
                return (vec![full(Clef::Perc)], 0);
            }
            match p.score_settings.default_clef {
                1 => return (vec![full(Clef::Treble)], 0),
                2 => return (vec![full(Clef::Bass)], 0),
                3 => return (vec![full(Clef::Alto)], 0),
                4 => return (vec![full(Clef::Tenor)], 0),
                _ => {}
            }
            // Manuale (Stile automatico): «Two-handed parts and instruments using the Grand Staff
            // … are assigned a Piano staff style». Le tracce di tastiera (icona Tastiera,
            // Sintetizzatore, Organo, Session Player tastiere) hanno sempre il doppio rigo, come la
            // traccia di strumento predefinita di Logic (PNG partitura_focus_editor).
            if is_keyboard_track(track) {
                return (piano, 0);
            }
            let lo = notes.iter().map(|n| n.0).min().unwrap_or(60);
            let hi = notes.iter().map(|n| n.0).max().unwrap_or(72);
            if lo < 55 && hi > 64 {
                (piano, 0)
            } else if hi < 60 || (lo < 53 && hi < 64) {
                (vec![full(Clef::Bass)], 0)
            } else {
                (vec![full(Clef::Treble)], 0)
            }
        }
    }
}

/// Traccia di pianoforte o tastiera (doppio rigo con lo stile automatico).
pub fn is_keyboard_track(t: &engine::Track) -> bool {
    if t.session_player().is_some_and(|sp| sp.kind == engine::model::SessionPlayerKind::KeyboardPlayer) {
        return true;
    }
    if matches!(t.instrument, engine::Instrument::Audio(_) | engine::Instrument::Aux | engine::Instrument::Drums(_) | engine::Instrument::SessionPlayer(_)) {
        return false;
    }
    matches!(crate::icons::icon_of(t), 1..=3)
}

/// Estensione visualizzata di una regione nella vista lineare di Logic: inizio arrotondato per
/// difetto e fine per eccesso alla biscroma (AX: regione da 1.4.3.161 lunga 1 misura → pause da
/// biscroma + semicroma all'inizio e minima, semiminima, croma puntata alla fine).
pub fn logic_span(start: u64, end: u64) -> (u64, u64) {
    let g = PPQ / 8;
    (start / g * g, end.div_ceil(g) * g)
}

/// Pause di riempimento di Logic da `pos` a `end` (posizioni nella misura): ogni pausa è il
/// valore più grande allineato alla sua posizione che non supera la fine; le pause puntate solo
/// dentro un movimento (croma puntata sì, semiminima puntata a cavallo dei movimenti no).
pub fn fill_rests(mut pos: u64, end: u64, bar_len: u64) -> Vec<(u64, u64, bool)> {
    let mut out = Vec::new();
    while pos < end {
        let left = end - pos;
        let mut chosen = None;
        for &(base, dotted) in &VALUES {
            let v = if dotted { base * 3 / 2 } else { base };
            if v > left || v > bar_len {
                continue;
            }
            let ok = if dotted { v < PPQ && pos % base == 0 && pos % PPQ + v <= PPQ } else if base >= PPQ * 4 { pos == 0 && v == bar_len } else { pos % base.min(PPQ * 2) == 0 && (base < PPQ * 2 || pos % (PPQ * 2) == 0) };
            if ok {
                chosen = Some((v, base, dotted));
                break;
            }
        }
        let (v, base, dotted) = chosen.unwrap_or((left.min(PPQ / 16).max(1), PPQ / 16, false));
        out.push((pos, base, dotted));
        pos += v;
    }
    out
}

/// Vista lineare di Logic: le pause compaiono solo dentro le regioni (fuori il rigo è vuoto);
/// le misure senza note della regione si riempiono con `fill_rests`.
pub fn apply_logic_rests(parts: &mut [Part]) {
    for pt in parts.iter_mut() {
        let spans = pt.spans.clone();
        for staff in pt.measures.iter_mut() {
            for m in staff.iter_mut() {
                if !m.is_empty() {
                    continue;
                }
                let (bs, be) = (m.start, m.start + m.len);
                let mut events = Vec::new();
                for &(a, z) in &spans {
                    let (a, z) = (a.max(bs), z.min(be));
                    if a < z {
                        for (pos, base, dotted) in fill_rests(a - bs, z - bs, m.len) {
                            events.push(Event { pos, base, dotted, notes: Vec::new(), tie_start: false, tie_stop: false, stem: 0, hidden: false });
                        }
                    }
                }
                m.voices = if events.is_empty() { Vec::new() } else { vec![Voice { index: 0, events }] };
            }
        }
        apply_user_rests(pt);
    }
}

/// Pause inserite a mano (manuale: «You can also add rests manually»): dove coprono le pause
/// automatiche queste spariscono e il resto si riempie di nuovo; al loro posto un segnaposto
/// nascosto tiene lo spazio nella misura (la pausa la disegna il simbolo). Le misure coperte da
/// una pausa di più misure restano senza pause, con un segnaposto di misura intera.
pub fn apply_user_rests(pt: &mut Part) {
    for (k, staff) in pt.measures.iter_mut().enumerate() {
        let (Some(cov), Some(urs)) = (pt.covered.get(k), pt.user_rests.get(k)) else { continue };
        if cov.is_empty() {
            continue;
        }
        for m in staff.iter_mut() {
            let (bs, be) = (m.start, m.start + m.len);
            if !cov.iter().any(|c| c.0 < be && bs < c.1) {
                continue;
            }
            if m.voices.is_empty() {
                m.voices.push(Voice { index: 0, events: Vec::new() });
            }
            for v in m.voices.iter_mut() {
                let mut out: Vec<Event> = Vec::new();
                for ev in v.events.drain(..) {
                    let (a, z) = (bs + ev.pos, bs + ev.pos + ev.dur());
                    if !ev.is_rest() || !cov.iter().any(|c| c.0 < z && a < c.1) {
                        out.push(ev);
                        continue;
                    }
                    let mut segs = vec![(a, z)];
                    for c in cov {
                        segs = segs.into_iter().flat_map(|(s0, e0)| {
                            if c.1 <= s0 || c.0 >= e0 { vec![(s0, e0)] } else { [(s0, c.0.max(s0)), (c.1.min(e0), e0)].into_iter().filter(|x| x.0 < x.1).collect() }
                        }).collect();
                    }
                    for (s0, e0) in segs {
                        for (pos, base, dotted) in fill_rests(s0 - bs, e0 - bs, m.len) {
                            out.push(Event { pos, base, dotted, notes: Vec::new(), tie_start: false, tie_stop: false, stem: 0, hidden: false });
                        }
                    }
                }
                if v.index == 0 {
                    for &(a, z) in urs.iter().filter(|r| r.0 >= bs && r.0 < be) {
                        let pos = a - bs;
                        if !out.iter().any(|e| e.pos == pos) {
                            out.push(Event { pos, base: z - a, dotted: false, notes: Vec::new(), tie_start: false, tie_stop: false, stem: 0, hidden: true });
                        }
                    }
                    if out.is_empty() {
                        out.push(Event { pos: 0, base: PPQ * 4, dotted: false, notes: Vec::new(), tie_start: false, tie_stop: false, stem: 0, hidden: true });
                    }
                }
                out.sort_by_key(|e| e.pos);
                v.events = out;
            }
        }
    }
}

/// Valori disponibili (base, puntato), dal più lungo.
const VALUES: [(u64, bool); 11] = [
    (PPQ * 4, false),
    (PPQ * 2, true),
    (PPQ * 2, false),
    (PPQ, true),
    (PPQ, false),
    (PPQ / 2, true),
    (PPQ / 2, false),
    (PPQ / 4, true),
    (PPQ / 4, false),
    (PPQ / 8, false),
    (PPQ / 16, false),
];

/// Scompone una durata in valori scrivibili, allineati ai movimenti.
pub fn decompose(mut pos: u64, mut dur: u64, bar_len: u64) -> Vec<(u64, u64, bool)> {
    let mut out = Vec::new();
    while dur > 0 {
        let mut chosen = None;
        for &(base, dotted) in &VALUES {
            let v = if dotted { base * 3 / 2 } else { base };
            if v > dur || v > bar_len {
                continue;
            }
            let align = base.min(PPQ);
            // Fuori dal movimento un valore non ne supera la fine (sincope scritta con legatura).
            let off_beat = pos % PPQ != 0 && pos % PPQ + v > PPQ;
            if pos % align == 0 && !off_beat && (base < PPQ * 4 || pos == 0) {
                chosen = Some((v, base, dotted));
                break;
            }
        }
        let (v, base, dotted) = chosen.unwrap_or((dur.min(PPQ / 16).max(1), PPQ / 16, false));
        out.push((pos, base, dotted));
        pos += v;
        dur = dur.saturating_sub(v);
    }
    out
}

/// Griglia di visualizzazione (quantizzazione della partitura, come la Quantizza di Logic).
pub const Q: u64 = PPQ / 4;

fn qz(t: u64) -> u64 {
    (t + Q / 2) / Q * Q
}

/// Costruisce le parti (una per traccia) per l'intervallo [from, to).
pub fn build_parts(p: &Project, tracks: &[u64], from: u64, to: u64) -> Vec<Part> {
    let mut parts = Vec::new();
    for &tid in tracks {
        let Some(t) = p.track(tid) else { continue };
        // Note della traccia in tick assoluti (anche delle regioni in loop).
        let mut notes: Vec<(u8, u64, u64, NoteRef)> = Vec::new();
        let mut graces: Vec<Grace> = Vec::new();
        let ss = &p.score_settings;
        if ss.hide_muted_tracks && t.mute {
            continue;
        }
        for r in t.regions.iter().filter(|r| r.audio.is_none() && !(r.muted && ss.hide_muted_regions)) {
            for (i, n) in r.notes.iter().enumerate() {
                // Attributi nota ▸ Nascondi: la nota non compare nella partitura (ma suona).
                if (n.muted && ss.hide_muted_notes) || n.start >= r.length || n.sattr & 16 != 0 {
                    continue;
                }
                // Quantizza della regione (visualizzazione): griglia binaria o ternaria più vicina.
                let mut start = r.start + n.start;
                if ss.quant > 0 {
                    let q = |g: u64| (start + g / 2) / g * g;
                    let a = q(ss.quant);
                    start = if ss.quant_tri > 0 {
                        let b = q(ss.quant_tri);
                        if b.abs_diff(start) < a.abs_diff(start) { b } else { a }
                    } else {
                        a
                    };
                }
                if start < to && start + n.length > from {
                    let pitch = (n.pitch as i16 + r.transpose as i16).clamp(0, 127) as u8;
                    let nr = NoteRef { track: tid, region: r.id, index: i };
                    if engine::sattr::get(n.sattr, engine::sattr::INDEP) == 1 {
                        let s0 = r.start + n.start;
                        graces.push(Grace { start: s0, end: s0 + n.length, pitch, sattr: n.sattr, r: nr });
                        continue;
                    }
                    notes.push((pitch, start, n.length.min(r.length - n.start), nr));
                }
            }
        }
        let (staves, transpose) = staves_for(p, t, &notes);
        let measures = staves.iter().map(|sd| staff_measures(p, &notes, sd, transpose, from, to)).collect();
        let mut spans: Vec<(u64, u64)> = t.regions.iter().filter(|r| r.audio.is_none() && !(r.muted && ss.hide_muted_regions)).map(|r| logic_span(r.start, r.end())).collect();
        spans.sort_unstable();
        let mut pt = Part { track: tid, name: t.name.clone(), staves, transpose, measures, spans, graces, user_rests: Vec::new(), covered: Vec::new() };
        for k in 0..pt.staves.len() {
            let c = staff_ctx(&p.score_marks, &pt, k);
            pt.user_rests.push(c.rests.iter().filter(|r| r.3 == 0).map(|r| (r.1, r.2)).collect());
            pt.covered.push(c.covered);
        }
        apply_user_rests(&mut pt);
        parts.push(pt);
    }
    parts
}

fn staff_measures(p: &Project, all: &[(u8, u64, u64, NoteRef)], sd: &StaffDef, transpose: i8, from: u64, to: u64) -> Vec<Measure> {
    // Note del rigo con la voce presa dal canale MIDI (canale 1 = voce 1, 2 = voce 2, ...).
    let mut notes: Vec<(u8, u8, u64, u64, NoteRef)> = all
        .iter()
        .filter(|n| n.0 >= sd.lo && n.0 <= sd.hi)
        .map(|n| {
            let ch = p.region_by_id(n.3.region).and_then(|g| g.notes.get(n.3.index)).map(|x| x.channel).unwrap_or(0);
            (ch.saturating_sub(1), (n.0 as i16 + transpose as i16).clamp(0, 127) as u8, qz(n.1), qz(n.1 + n.2).max(qz(n.1) + Q), n.3)
        })
        .collect();
    notes.sort_by_key(|n| (n.2, n.1));
    // Voci presenti sul rigo, in ordine.
    let mut voice_ids: Vec<u8> = notes.iter().map(|n| n.0).collect();
    voice_ids.sort_unstable();
    voice_ids.dedup();
    let mut out = Vec::new();
    let mut bar = p.bar_at(from);
    while bar.start < to {
        let (bs, be) = (bar.start, bar.end());
        let key = p.key_at(bs);
        let fifths = key_fifths(key.root, key.minor);
        let kalt = key_alters(fifths);
        let mut voices = Vec::new();
        for &vi in &voice_ids {
            let vn: Vec<(u8, u64, u64, NoteRef)> = notes.iter().filter(|n| n.0 == vi).map(|n| (n.1, n.2, n.3, n.4)).collect();
            let events = voice_events(p, &vn, sd, bs, be, fifths, &kalt);
            // Una voce senza note in questa battuta non compare: niente pause di riempimento.
            if events.iter().any(|e| !e.is_rest()) {
                voices.push(Voice { index: vi, events });
            }
        }
        if voices.is_empty() {
            // Battuta vuota: pausa di semibreve.
            voices.push(Voice { index: 0, events: vec![Event { pos: 0, base: PPQ * 4, dotted: false, notes: Vec::new(), tie_start: false, tie_stop: false, stem: 0, hidden: false }] });
        }
        out.push(Measure { start: bs, len: be - bs, sig: (bar.beats, bar.unit), fifths, voices });
        bar = p.bar_at(be);
    }
    out
}

/// Eventi di una singola voce in una battuta: accordi, interpretazione, pause di riempimento.
fn voice_events(p: &Project, notes: &[(u8, u64, u64, NoteRef)], sd: &StaffDef, bs: u64, be: u64, fifths: i8, kalt: &[i8; 7]) -> Vec<Event> {
    // Accordi: stesso inizio; la durata arriva al massimo all'accordo seguente (una voce).
    let mut chords: Vec<(u64, u64, Vec<(u8, NoteRef)>)> = Vec::new();
    for n in notes {
        match chords.last_mut() {
            Some(c) if c.0 == n.1 => {
                c.1 = c.1.min(n.2);
                c.2.push((n.0, n.3));
            }
            _ => chords.push((n.1, n.2, vec![(n.0, n.3)])),
        }
    }
    for k in 0..chords.len() {
        let start = chords[k].0;
        let next = chords.get(k + 1).map(|c| c.0);
        // Interpretazione (attiva come in Logic): una nota breve arriva all'attacco seguente se e
        // entro un movimento, altrimenti alla fine del suo movimento; niente pause minuscole.
        let beat_end = (start / PPQ + 1) * PPQ;
        let mut end = chords[k].1;
        if p.score_settings.interpretation {
            match next {
                Some(n) if n - start <= PPQ => end = end.max(n),
                _ => end = end.max(beat_end.min(next.unwrap_or(u64::MAX))),
            }
        }
        if let Some(n) = next {
            end = end.min(n);
        }
        chords[k].1 = end.max(start + Q);
    }
    let mut state: std::collections::HashMap<i32, i8> = Default::default();
    let mut events = Vec::new();
    let mut cursor = bs;
    let mut k = 0;
    while k < chords.len() && chords[k].1 <= bs {
        k += 1;
    }
    while k < chords.len() && chords[k].0 < be {
        let (cs, ce, ref members) = chords[k];
        let s = cs.max(bs);
        if s > cursor {
            for (pos, base, dotted) in decompose(cursor - bs, s - cursor, be - bs) {
                events.push(Event { pos, base, dotted, notes: Vec::new(), tie_start: false, tie_stop: false, stem: 0, hidden: false });
            }
        }
        let e = ce.min(be);
        let pieces = decompose(s - bs, e - s, be - bs);
        let n = pieces.len();
        for (j, (pos, base, dotted)) in pieces.into_iter().enumerate() {
            let mut ns = Vec::new();
            let mut stem = 0u8;
            for &(pitch, r) in members.iter() {
                let attr = p.region_by_id(r.region).and_then(|g| g.notes.get(r.index)).map(|n| n.sattr).unwrap_or(0);
                if stem == 0 {
                    stem = ((attr >> 2) & 3) as u8;
                }
                // Attributi nota - Alterazione: diesis o bemolle forzati (enarmonia).
                let f = match attr & 3 {
                    1 => 7,
                    2 => -7,
                    _ => fifths,
                };
                let mut sp = if sd.clef == Clef::Perc { drum_spell(pitch) } else { spell(pitch, f) };
                if sd.clef != Clef::Perc {
                    sp = written_spell(pitch, attr, sp);
                }
                let h = engine::sattr::get(attr, engine::sattr::HEAD) as u8;
                if h > 0 {
                    sp.head = h;
                }
                // Alterazione da mostrare: diversa da quella in vigore nella misura su quella riga.
                let cur = *state.get(&sp.step).unwrap_or(&kalt[sp.step.rem_euclid(7) as usize]);
                let show = if sd.clef != Clef::Perc && sp.alter != cur && !(j > 0 || cs < bs) { Some(sp.alter) } else { None };
                state.insert(sp.step, sp.alter);
                ns.push((sp, show, pitch, r));
            }
            ns.sort_by_key(|x| x.0.step);
            ns.dedup_by_key(|x| x.0.step);
            events.push(Event { pos, base, dotted, notes: ns, tie_start: j + 1 < n || ce > be, tie_stop: j > 0 || cs < bs, stem, hidden: false });
        }
        cursor = e;
        if ce > be {
            break;
        }
        k += 1;
    }
    if cursor < be {
        for (pos, base, dotted) in decompose(cursor - bs, be - cursor, be - bs) {
            events.push(Event { pos, base, dotted, notes: Vec::new(), tie_start: false, tie_stop: false, stem: 0, hidden: false });
        }
    }
    events
}

// ================================================================== disegno

pub type Col = [u8; 4];
pub const INK: Col = [20, 20, 22, 255];
pub const SEL: Col = [40, 120, 230, 255];
/// Colore della selezione (Impostazioni ▸ Partitura ▸ Colore selezione), come 0xRRGGBB.
static SEL_RGB: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x2878e6);

/// Imposta il colore della selezione nella partitura.
pub fn set_sel_color(c: [u8; 3]) {
    SEL_RGB.store(((c[0] as u32) << 16) | ((c[1] as u32) << 8) | c[2] as u32, std::sync::atomic::Ordering::Relaxed);
}

/// Colore corrente della selezione.
pub fn sel_color() -> Col {
    let v = SEL_RGB.load(std::sync::atomic::Ordering::Relaxed);
    [(v >> 16) as u8, (v >> 8) as u8, v as u8, 255]
}
pub const DIM: Col = [120, 120, 125, 255];

#[derive(Clone, Copy)]
pub enum Anchor {
    Left,
    Center,
    Right,
}

/// Superficie di disegno (schermo o SVG). Coordinate in pixel, y verso il basso.
pub trait Canvas {
    fn line(&mut self, a: (f32, f32), b: (f32, f32), w: f32, c: Col);
    fn polyline(&mut self, pts: &[(f32, f32)], w: f32, c: Col);
    fn fill(&mut self, pts: &[(f32, f32)], c: Col);
    fn text(&mut self, p: (f32, f32), s: &str, size: f32, anchor: Anchor, c: Col, bold: bool);
    /// Vero per la stampa (SVG): le teste grigie non si stampano.
    fn print(&self) -> bool {
        false
    }
}

/// Posizione dei righi e delle misure, per tradurre i clic in tick e altezze.
#[derive(Clone, Debug)]
pub struct StaffBox {
    pub track: u64,
    /// Rigo nella parte (0 = superiore) e cambi di chiave del Riquadro parti su quel rigo.
    pub staff: usize,
    pub clefs: Vec<(u64, Clef)>,
    pub clef: Clef,
    pub bottom: f32,
    pub sp: f32,
    pub x0: f32,
    pub x1: f32,
}

#[derive(Clone, Debug)]
pub struct BarBox {
    pub x0: f32,
    pub x1: f32,
    pub start: u64,
    pub len: u64,
    pub y0: f32,
    pub y1: f32,
    pub fifths: i8,
    /// Vista lineare di Logic: punti (posizione nella misura, x) della corrispondenza tempo → x
    /// usata da righello, testina, sfondo delle regioni e clic (vuoto = proporzionale).
    pub anchors: Vec<(u64, f32)>,
}

impl BarBox {
    /// x del tick (assoluto) dentro la misura.
    pub fn x_of(&self, t: u64) -> f32 {
        let pos = t.saturating_sub(self.start).min(self.len);
        if self.anchors.len() >= 2 {
            let k = self.anchors.iter().rposition(|a| a.0 <= pos).unwrap_or(0).min(self.anchors.len() - 2);
            let (a, b) = (self.anchors[k], self.anchors[k + 1]);
            if b.0 <= a.0 {
                return a.1;
            }
            return a.1 + (pos - a.0) as f32 / (b.0 - a.0) as f32 * (b.1 - a.1);
        }
        self.x0 + PAD + pos as f32 / self.len.max(1) as f32 * (self.x1 - self.x0 - PAD * 1.5)
    }
    /// Posizione nella misura sotto la x (inverso di `x_of`).
    pub fn pos_at(&self, x: f32) -> u64 {
        if self.anchors.len() >= 2 {
            let n = self.anchors.len();
            let k = (0..n - 1).rev().find(|&k| x >= self.anchors[k].1).unwrap_or(0);
            let (a, b) = (self.anchors[k], self.anchors[k + 1]);
            let f = ((x - a.1) / (b.1 - a.1).max(0.01)).clamp(0.0, 1.0);
            return (a.0 + (f as f64 * b.0.saturating_sub(a.0) as f64) as u64).min(self.len.saturating_sub(1));
        }
        let f = ((x - self.x0 - PAD) / (self.x1 - self.x0 - PAD * 1.5).max(1.0)).clamp(0.0, 0.999);
        (f as f64 * self.len as f64) as u64
    }
}

#[derive(Default)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub staves: Vec<StaffBox>,
    pub bars: Vec<BarBox>,
    pub heads: Vec<((f32, f32, f32, f32), NoteRef)>,
    /// Riquadri dei simboli (indice in `Opts::marks`).
    pub marks: Vec<((f32, f32, f32, f32), usize)>,
}

impl Layout {
    /// Tick sotto la coordinata x (agganciato alla griglia della partitura).
    pub fn tick_at(&self, x: f32, y: f32) -> Option<u64> {
        let b = self.bars.iter().find(|b| x >= b.x0 && x < b.x1 && y >= b.y0 && y <= b.y1)?;
        Some(b.start + b.pos_at(x) / Q * Q)
    }
    /// x di un tick (della prima riga di misure che lo contiene).
    pub fn x_of(&self, t: u64) -> Option<f32> {
        let b = self.bars.iter().find(|b| t >= b.start && t < b.start + b.len).or_else(|| self.bars.last().filter(|b| t >= b.start + b.len))?;
        Some(b.x_of(t))
    }
    pub fn staff_at(&self, x: f32, y: f32) -> Option<&StaffBox> {
        self.staves.iter().filter(|s| x >= s.x0 && x <= s.x1).min_by(|a, b| (a.bottom - 2.0 * a.sp - y).abs().total_cmp(&(b.bottom - 2.0 * b.sp - y).abs()))
    }
    pub fn head_at(&self, x: f32, y: f32) -> Option<NoteRef> {
        self.heads.iter().find(|(r, _)| x >= r.0 && x <= r.2 && y >= r.1 && y <= r.3).map(|h| h.1)
    }
    pub fn fifths_at(&self, tick: u64) -> i8 {
        self.bars.iter().find(|b| tick >= b.start && tick < b.start + b.len).map(|b| b.fifths).unwrap_or(0)
    }
}

pub struct Opts<'a> {
    pub zoom: f32,
    /// Larghezza per l'impaginazione (None = lineare, una sola riga).
    pub wrap: Option<f32>,
    pub lead_sheet: bool,
    pub selected: &'a [NoteRef],
    pub title: Option<(String, String)>,
    pub ink: Col,
    pub marks: &'a [engine::model::ScoreMark],
    /// Simboli selezionati (indici in `marks`).
    pub sel_marks: &'a [usize],
    /// Vista lineare della Partitura di Logic (PNG partitura_focus_editor): righe nere, primo
    /// rigo con la riga superiore a 41 pt, 6 spazi fra i righi del pianoforte, niente graffa né
    /// numeri di misura (c'è il righello), rigo da 21 pt, misure più strette (4,05 spazi per
    /// battito).
    pub logic: bool,
}

const PAD: f32 = 12.0;

fn ellipse(c: (f32, f32), rx: f32, ry: f32) -> Vec<(f32, f32)> {
    let rot: f32 = -0.35;
    (0..18)
        .map(|k| {
            let a = k as f32 / 18.0 * std::f32::consts::TAU;
            let (x, y) = (a.cos() * rx, a.sin() * ry);
            (c.0 + x * rot.cos() - y * rot.sin(), c.1 + x * rot.sin() + y * rot.cos())
        })
        .collect()
}

/// Grigio delle teste «grigie» (visibili a schermo, non stampate).
pub const GRAY_HEAD: Col = [150, 150, 150, 255];

/// Contorno chiuso pieno o vuoto (teste geometriche).
fn shape(cv: &mut dyn Canvas, pts: &[(f32, f32)], filled: bool, w: f32, col: Col) {
    if filled {
        cv.fill(pts, col);
    } else {
        let mut p = pts.to_vec();
        p.push(pts[0]);
        cv.polyline(&p, w, col);
    }
}

/// Testa della nota (`head` come `Spelled::head`): disegno vettoriale per ogni tipo del gruppo
/// Teste delle note del Riquadro parti.
fn note_head(cv: &mut dyn Canvas, c: (f32, f32), sp: f32, filled: bool, head: u8, col: Col) {
    let w = sp * 0.16;
    let (x, y) = c;
    match head {
        1 => {
            let r = sp * 0.42;
            cv.line((x - r, y - r), (x + r, y + r), sp * 0.17, col);
            cv.line((x - r, y + r), (x + r, y - r), sp * 0.17, col);
        }
        2 => shape(cv, &[(x - sp * 0.62, y), (x, y - sp * 0.5), (x + sp * 0.62, y), (x, y + sp * 0.5)], filled, w, col),
        3 => {
            // Barra obliqua spessa (notazione ritmica).
            let (dx, dy) = (sp * 0.55, sp * 0.95);
            if filled {
                cv.fill(&[(x - dx - sp * 0.18, y + dy), (x - dx + sp * 0.22, y + dy), (x + dx + sp * 0.18, y - dy), (x + dx - sp * 0.22, y - dy)], col);
            } else {
                shape(cv, &[(x - dx - sp * 0.18, y + dy), (x - dx + sp * 0.22, y + dy), (x + dx + sp * 0.18, y - dy), (x + dx - sp * 0.22, y - dy)], false, w * 0.8, col);
            }
        }
        4 => shape(cv, &[(x - sp * 0.6, y + sp * 0.48), (x + sp * 0.6, y + sp * 0.48), (x, y - sp * 0.5)], filled, w, col),
        5 => shape(cv, &[(x - sp * 0.55, y - sp * 0.45), (x + sp * 0.55, y - sp * 0.45), (x + sp * 0.55, y + sp * 0.45), (x - sp * 0.55, y + sp * 0.45)], filled, w, col),
        6 => {
            let r = sp * 0.48;
            let circ: Vec<(f32, f32)> = (0..=20).map(|k| {
                let a = std::f32::consts::TAU * k as f32 / 20.0;
                (x + a.cos() * r, y + a.sin() * r)
            }).collect();
            cv.polyline(&circ, sp * 0.13, col);
            let d = r * 0.72;
            cv.line((x - d, y - d), (x + d, y + d), sp * 0.13, col);
            cv.line((x - d, y + d), (x + d, y - d), sp * 0.13, col);
        }
        7 => {
            // Grigia: a schermo grigia, in stampa nascosta (resta il gambo).
            if !cv.print() {
                shape(cv, &ellipse(c, sp * 0.62, sp * 0.42), filled, w, GRAY_HEAD);
            }
        }
        8 => {
            shape(cv, &ellipse(c, sp * 0.62, sp * 0.42), filled, w, col);
            for dir in [-1.0f32, 1.0] {
                let pts: Vec<(f32, f32)> = (0..=8).map(|k| {
                    let a = (k as f32 / 8.0 - 0.5) * 2.2;
                    (x + dir * (sp * 0.95 + a.cos() * sp * 0.25 - sp * 0.25), y + a.sin() * sp * 0.75)
                }).collect();
                cv.polyline(&pts, sp * 0.11, col);
            }
        }
        _ => shape(cv, &ellipse(c, sp * 0.62, sp * 0.42), filled, w, col),
    }
}

fn draw_rest(cv: &mut dyn Canvas, x: f32, bottom: f32, sp: f32, base: u64, col: Col) {
    let mid = bottom - 2.0 * sp;
    match base {
        b if b >= PPQ * 4 => cv.fill(&[(x - sp * 0.6, mid - sp), (x + sp * 0.6, mid - sp), (x + sp * 0.6, mid - sp * 0.5), (x - sp * 0.6, mid - sp * 0.5)], col),
        b if b >= PPQ * 2 => cv.fill(&[(x - sp * 0.6, mid - sp * 0.5), (x + sp * 0.6, mid - sp * 0.5), (x + sp * 0.6, mid), (x - sp * 0.6, mid)], col),
        // Semiminima: zigzag pieno alto 3 spazi e largo 1 (PNG di Logic: 489…501 × 735…768).
        b if b >= PPQ => {
            let z = [(0.05, -1.5), (0.5, -0.75), (0.1, -0.05), (0.5, 0.65), (-0.15, 0.55), (0.15, 1.5)];
            let pts: Vec<(f32, f32)> = z.iter().map(|&(dx, dy)| (x + (dx - 0.15) * sp, mid + dy * sp)).collect();
            cv.polyline(&pts, sp * 0.3, col);
        }
        // Pause con codette (PNG partitura_focus_editor, spazio 11 pt, misure dal centro del
        // rigo): gambo obliquo (pendenza 0,5, spesso 2 pt) e per ogni valore una codetta piena
        // = pallino (diametro 5,5 pt) unito al gambo da un uncino spesso che sale verso destra.
        // Croma: gambo −0,91…+0,73, pallino −0,68; semicroma −0,91…+1,73, pallini −0,68/+0,32;
        // biscroma −1,82…+1,91, pallini −1,59/−0,64/+0,32 (passo 0,97 spazi).
        _ => {
            let flags = if base >= PPQ / 2 { 1 } else if base >= PPQ / 4 { 2 } else if base >= PPQ / 8 { 3 } else { 4 };
            let (top, bot, first) = match flags {
                1 => (-0.91, 0.73, -0.68),
                2 => (-0.91, 1.73, -0.68),
                3 => (-1.82, 1.91, -1.59),
                _ => (-2.79, 1.91, -2.56),
            };
            let slope = 0.5;
            let xm = x + sp * (0.53 - 0.12 * flags as f32);
            let sx = |dy: f32| xm - dy * sp * slope;
            let (yt, yb) = (mid + top * sp, mid + bot * sp);
            cv.fill(&[(sx(top) - sp * 0.09, yt), (sx(top) + sp * 0.11, yt), (sx(bot) + sp * 0.09, yb), (sx(bot) - sp * 0.11, yb)], col);
            for f in 0..flags {
                let dy = first + f as f32 * 0.97;
                let cy = mid + dy * sp;
                let cx = sx(dy) - sp * 0.88;
                cv.fill(&ellipse((cx, cy), sp * 0.25, sp * 0.24), col);
                // Uncino: dal fondo del pallino al gambo, 0,23 spazi sopra il centro del pallino.
                let k = sp / 11.0;
                let ex = sx(dy - 0.23) - cx;
                let hook = [(0.0, 0.6, 2.4), (ex * 0.35 / k, 2.4, 2.9), (ex * 0.7 / k, 1.9, 2.6), (ex / k, -2.4, 1.9)];
                bezier_stroke(cv, (cx, cy), k, &hook, col);
            }
        }
    }
}

/// Posizioni dei simboli dell'armatura (gradi) per chiave.
fn key_sig_steps(clef: Clef, sharps: bool) -> [i32; 7] {
    let treble_sharps = [38, 35, 39, 36, 33, 37, 34];
    let treble_flats = [34, 37, 33, 36, 32, 35, 31];
    let base = if sharps { treble_sharps } else { treble_flats };
    let (b, oct) = clef.base();
    let shift = match b {
        Clef::Bass => -14,
        Clef::Alto | Clef::Tenor => -7,
        _ => 0,
    } + oct * 7;
    base.map(|s| s + shift)
}

/// Traccia una curva in unità di spazio (sp) a partire da un'origine, con y verso il basso.
fn path(cv: &mut dyn Canvas, o: (f32, f32), sp: f32, pts: &[(f32, f32)], w: f32, col: Col) {
    let v: Vec<(f32, f32)> = pts.iter().map(|p| (o.0 + p.0 * sp, o.1 + p.1 * sp)).collect();
    cv.polyline(&v, w, col);
}

fn dot(cv: &mut dyn Canvas, c: (f32, f32), r: f32, col: Col) {
    cv.fill(&ellipse(c, r, r), col);
}

/// Chiavi disegnate come vettori: non dipendono dai font del sistema (su Windows i simboli
/// musicali Unicode spesso mancano e comparirebbero come quadrati).
fn clef_glyph(cv: &mut dyn Canvas, clef: Clef, x: f32, bottom: f32, sp: f32, col: Col) {
    clef_glyph_k(cv, clef, x, bottom, sp, 1.0, col);
}

/// Chiave in scala `k` (cambi di chiave più piccoli, come «Smaller Clef Changes» di Logic): la
/// riga di riferimento (Sol, Fa, Do) resta sulla sua riga del rigo. Le chiavi d'ottava hanno
/// un «8» piccolo sotto o sopra.
pub fn clef_glyph_k(cv: &mut dyn Canvas, clef: Clef, x: f32, bottom: f32, sp: f32, k: f32, col: Col) {
    let a = clef.anchor();
    let (base, oct) = clef.base();
    let sk = sp * k;
    let bk = bottom - a * sp + a * sk;
    clef_base(cv, base, x, bk, sk, col);
    if oct != 0 {
        let (dx, dy) = match base {
            Clef::Treble => (1.55, if oct < 0 { 2.75 } else { -6.35 }),
            _ => (1.0, if oct < 0 { 0.75 } else { -5.0 }),
        };
        cv.text((x + sk * dx, bk + sk * dy), "8", (sk * 1.25).max(7.0), Anchor::Center, col, true);
    }
}

fn clef_base(cv: &mut dyn Canvas, clef: Clef, x: f32, bottom: f32, sp: f32, col: Col) {
    match clef {
        Clef::Treble => {
            // Tracciato ricavato dalla chiave di Logic nel PNG partitura_focus_editor (spazio
            // 11 pt): punti del centro del tratto (x, y in pt dall'origine sulla riga del Sol) e
            // spessore, uniti con curve di Bézier (Catmull-Rom) a spessore variabile.
            let o = (x + sp * 0.4, bottom - sp);
            const T: [(f32, f32, f32); 31] = [
                (15.5, 4.0, 1.8), (12.0, 4.2, 3.6), (8.5, 0.5, 3.6), (9.2, -4.6, 3.8), (13.0, -8.0, 3.4),
                (19.0, -9.4, 3.0), (24.2, -6.8, 3.6), (25.6, -2.0, 4.0), (24.0, 3.6, 3.8), (19.5, 8.2, 3.0),
                (13.0, 9.6, 2.6), (6.8, 6.2, 3.4), (2.2, 0.0, 4.0), (1.4, -7.0, 5.0), (3.6, -13.0, 6.0),
                (8.2, -18.6, 6.8), (14.0, -24.6, 6.4), (18.8, -30.0, 4.6), (20.2, -36.0, 3.0), (20.0, -41.0, 3.2),
                (17.5, -46.6, 5.4), (14.2, -45.0, 4.6), (12.6, -40.0, 3.0), (12.3, -32.0, 2.6), (13.2, -20.0, 2.4),
                (15.6, -11.0, 2.4), (16.8, -2.0, 2.4), (17.8, 8.0, 2.6), (19.2, 17.0, 2.8), (17.6, 25.6, 3.0),
                (12.0, 27.0, 3.0),
            ];
            bezier_stroke(cv, o, sp / 11.0, &T, col);
            dot(cv, (o.0 + 9.4 * sp / 11.0, o.1 + 22.2 * sp / 11.0), sp * 0.43, col);
        }
        Clef::Bass => {
            // Dal PNG di Logic: pallino sulla riga del Fa, arco che si assottiglia verso il
            // basso a sinistra, due punti ai lati della riga.
            let o = (x + sp * 0.4, bottom - 3.0 * sp);
            const B: [(f32, f32, f32); 11] = [
                (2.6, -5.2, 2.0), (5.4, -8.6, 2.4), (12.0, -9.8, 3.2), (18.0, -7.8, 4.8), (20.4, -2.6, 6.0),
                (20.2, 4.0, 6.4), (18.0, 10.0, 6.0), (14.0, 15.0, 5.4), (9.0, 19.0, 4.6), (3.6, 22.4, 3.4),
                (-0.4, 24.0, 1.8),
            ];
            bezier_stroke(cv, o, sp / 11.0, &B, col);
            dot(cv, (o.0 + 5.0 * sp / 11.0, o.1 - 2.0 * sp / 11.0), sp * 0.42, col);
            dot(cv, (o.0 + 27.0 * sp / 11.0, o.1 - 5.5 * sp / 11.0), sp * 0.24, col);
            dot(cv, (o.0 + 27.0 * sp / 11.0, o.1 + 5.0 * sp / 11.0), sp * 0.24, col);
        }
        Clef::Alto | Clef::Tenor => {
            let mid = if clef == Clef::Alto { bottom - 2.0 * sp } else { bottom - 3.0 * sp };
            let top = mid - 2.0 * sp;
            let bot = mid + 2.0 * sp;
            cv.fill(&[(x + sp * 0.3, top), (x + sp * 0.75, top), (x + sp * 0.75, bot), (x + sp * 0.3, bot)], col);
            cv.line((x + sp * 1.05, top), (x + sp * 1.05, bot), sp * 0.16, col);
            for dir in [-1.0f32, 1.0] {
                let pts = [(1.05, 0.0), (1.5, -0.5 * dir), (2.1, -1.0 * dir), (2.2, -1.6 * dir), (1.8, -2.0 * dir), (1.4, -1.8 * dir)];
                path(cv, (x, mid), sp, &pts, sp * 0.24, col);
            }
        }
        _ => {
            cv.fill(&[(x + sp * 0.6, bottom - sp * 3.0), (x + sp * 1.0, bottom - sp * 3.0), (x + sp * 1.0, bottom - sp), (x + sp * 0.6, bottom - sp)], col);
            cv.fill(&[(x + sp * 1.4, bottom - sp * 3.0), (x + sp * 1.8, bottom - sp * 3.0), (x + sp * 1.8, bottom - sp), (x + sp * 1.4, bottom - sp)], col);
        }
    }
}

/// Tratto a spessore variabile lungo una curva di Bézier cubica che passa per i punti (spline di
/// Catmull-Rom convertita in segmenti di Bézier): `pts` = (x, y, spessore) in pt a scala 1,
/// moltiplicati per `k`. Ogni pezzetto è un quadrilatero convesso, con giunti tondi.
fn bezier_stroke(cv: &mut dyn Canvas, o: (f32, f32), k: f32, pts: &[(f32, f32, f32)], col: Col) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    let at = |i: isize| pts[i.clamp(0, n as isize - 1) as usize];
    let mut samples: Vec<(f32, f32, f32)> = Vec::new();
    for i in 0..n - 1 {
        let (p0, p1, p2, p3) = (at(i as isize - 1), at(i as isize), at(i as isize + 1), at(i as isize + 2));
        // Punti di controllo di Bézier della spline di Catmull-Rom.
        let c1 = (p1.0 + (p2.0 - p0.0) / 6.0, p1.1 + (p2.1 - p0.1) / 6.0);
        let c2 = (p2.0 - (p3.0 - p1.0) / 6.0, p2.1 - (p3.1 - p1.1) / 6.0);
        let steps = 10;
        for s in 0..steps {
            let t = s as f32 / steps as f32;
            let u = 1.0 - t;
            let (b0, b1, b2, b3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            let x = b0 * p1.0 + b1 * c1.0 + b2 * c2.0 + b3 * p2.0;
            let y = b0 * p1.1 + b1 * c1.1 + b2 * c2.1 + b3 * p2.1;
            let w = p1.2 + (p2.2 - p1.2) * t;
            samples.push((o.0 + x * k, o.1 + y * k, w * k));
        }
    }
    let l = pts[n - 1];
    samples.push((o.0 + l.0 * k, o.1 + l.1 * k, l.2 * k));
    for w in samples.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = (dx * dx + dy * dy).sqrt().max(1e-4);
        let (nx, ny) = (-dy / len, dx / len);
        cv.fill(&[(a.0 + nx * a.2 / 2.0, a.1 + ny * a.2 / 2.0), (b.0 + nx * b.2 / 2.0, b.1 + ny * b.2 / 2.0), (b.0 - nx * b.2 / 2.0, b.1 - ny * b.2 / 2.0), (a.0 - nx * a.2 / 2.0, a.1 - ny * a.2 / 2.0)], col);
        dot(cv, (b.0, b.1), b.2 / 2.0, col);
    }
}

/// Alterazione (1 diesis, −1 bemolle, 0 bequadro, 2 doppio diesis, −2 doppio bemolle) che
/// termina a destra in `right`, centrata su `y`.
pub fn accidental(cv: &mut dyn Canvas, a: i8, right: f32, y: f32, sp: f32, col: Col) {
    let x = |k: f32| right - k * sp;
    match a {
        2 => {
            // Doppio diesis: croce con le punte piene.
            let r = sp * 0.42;
            let c = (x(0.5), y);
            cv.line((c.0 - r, c.1 - r), (c.0 + r, c.1 + r), sp * 0.17, col);
            cv.line((c.0 - r, c.1 + r), (c.0 + r, c.1 - r), sp * 0.17, col);
            for (dx, dy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let t = (c.0 + dx * r * 1.1, c.1 + dy * r * 1.1);
                cv.fill(&[(t.0, t.1), (t.0 - dx * sp * 0.4, t.1), (t.0, t.1 - dy * sp * 0.4)], col);
            }
        }
        -2 => {
            accidental(cv, -1, right, y, sp, col);
            accidental(cv, -1, right - sp * 0.85, y, sp, col);
        }
        1 => {
            cv.line((x(0.95), y - 1.3 * sp), (x(0.95), y + 1.45 * sp), sp * 0.12, col);
            cv.line((x(0.45), y - 1.45 * sp), (x(0.45), y + 1.3 * sp), sp * 0.12, col);
            for dy in [-0.45f32, 0.45] {
                cv.fill(&[(x(1.25), y + (dy + 0.2) * sp), (x(0.1), y + (dy - 0.1) * sp), (x(0.1), y + (dy - 0.42) * sp), (x(1.25), y + (dy - 0.12) * sp)], col);
            }
        }
        -1 => {
            cv.line((x(1.0), y - 2.0 * sp), (x(1.0), y + 0.55 * sp), sp * 0.13, col);
            path(cv, (right, y), sp, &[(-1.0, 0.55), (-0.3, 0.0), (-0.25, -0.45), (-0.6, -0.55), (-1.0, -0.15)], sp * 0.2, col);
        }
        _ => {
            cv.line((x(1.0), y - 1.5 * sp), (x(1.0), y + 0.6 * sp), sp * 0.12, col);
            cv.line((x(0.35), y - 0.6 * sp), (x(0.35), y + 1.5 * sp), sp * 0.12, col);
            for dy in [-0.4f32, 0.6] {
                cv.fill(&[(x(1.0), y + (dy + 0.05) * sp), (x(0.35), y + (dy - 0.2) * sp), (x(0.35), y + (dy - 0.55) * sp), (x(1.0), y + (dy - 0.3) * sp)], col);
            }
        }
    }
}

/// Simboli della Part Box disegnati come vettori (o testo semplice: "tr", "Ped.", "8va").
/// Icona di un simbolo per la tavolozza del Riquadro parti (centrata in `c`).
pub fn draw_symbol_icon(cv: &mut dyn Canvas, s: ScoreSymbol, c: (f32, f32), col: Col) {
    let sp = 5.0;
    if let Some(a) = s.accidental() {
        let w = if a == -2 { 1.9 } else { 1.2 };
        accidental(cv, a, c.0 + w * 0.5 * 5.5, c.1, 5.5, col);
        return;
    }
    if let Some((b, u, sym)) = s.time_sig() {
        let sp = 4.6;
        if b == 0 {
            cv.text((c.0, c.1 - sp), "A", sp * 2.4, Anchor::Center, col, true);
            cv.text((c.0, c.1 + sp), "B", sp * 2.4, Anchor::Center, col, true);
        } else {
            draw_time_sig(cv, c.0, c.1 + 2.0 * sp, sp, (b, u), sym, sp * 2.4, col);
        }
        return;
    }
    if let Some(kind) = s.grace() {
        let gs = 4.2;
        let h = (c.0 - 2.0, c.1 + 6.0);
        note_head(cv, h, gs, true, 0, col);
        let sx = h.0 + gs * 0.58;
        let top = h.1 - 15.0;
        cv.line((sx, h.1), (sx, top), 1.0, col);
        for f in 0..if kind == 2 { 2 } else { 1 } {
            note_flag(cv, sx, top + f as f32 * gs * 0.85, gs, 1.0, col);
        }
        if kind == 0 {
            cv.line((sx - 5.0, top + 9.0), (sx + 6.0, top + 2.5), 1.0, col);
        }
        return;
    }
    if let Some(h) = s.head() {
        note_head(cv, c, 7.0, true, h as u8, col);
        return;
    }
    if let Some(code) = s.clef() {
        let sp = 3.2;
        clef_glyph_k(cv, Clef::from_code(code), c.0 - 1.6 * sp, c.1 + 2.0 * sp, sp, 1.0, col);
        return;
    }
    if let Some(len) = s.rest_len() {
        if len == 0 {
            // Pausa di più misure: barra spessa con le stanghette.
            cv.fill(&[(c.0 - 9.0, c.1 - 2.0), (c.0 + 9.0, c.1 - 2.0), (c.0 + 9.0, c.1 + 2.0), (c.0 - 9.0, c.1 + 2.0)], col);
            cv.line((c.0 - 9.0, c.1 - 5.0), (c.0 - 9.0, c.1 + 5.0), 1.0, col);
            cv.line((c.0 + 9.0, c.1 - 5.0), (c.0 + 9.0, c.1 + 5.0), 1.0, col);
        } else {
            let y = if len >= PPQ * 2 { c.1 + 2.0 * sp + sp * 0.5 } else { c.1 + 2.0 * sp };
            draw_rest(cv, c.0, y, sp, len, col);
        }
        return;
    }
    match s {
        ScoreSymbol::Text => cv.text(c, "A", 15.0, Anchor::Center, col, true),
        ScoreSymbol::PedalDown => cv.text((c.0 - 12.0, c.1), "Ped.", 11.0, Anchor::Left, col, false),
        ScoreSymbol::Crescendo | ScoreSymbol::Decrescendo => {
            let (a, b) = if s == ScoreSymbol::Crescendo { (c.0 - 12.0, c.0 + 12.0) } else { (c.0 + 12.0, c.0 - 12.0) };
            cv.line((a, c.1), (b, c.1 - 5.0), 1.2, col);
            cv.line((a, c.1), (b, c.1 + 5.0), 1.2, col);
        }
        ScoreSymbol::Slur => {
            let pts: Vec<(f32, f32)> = (0..=10).map(|i| { let f = i as f32 / 10.0; (c.0 - 12.0 + 24.0 * f, c.1 + 4.0 - (f * std::f32::consts::PI).sin() * 8.0) }).collect();
            cv.polyline(&pts, 1.4, col);
        }
        ScoreSymbol::RepeatStart | ScoreSymbol::RepeatEnd => {
            let (thick, dots) = if s == ScoreSymbol::RepeatStart { (c.0 - 5.0, c.0 + 4.0) } else { (c.0 + 5.0, c.0 - 4.0) };
            cv.line((thick, c.1 - 10.0), (thick, c.1 + 10.0), 3.0, col);
            cv.line(((thick + dots) / 2.0, c.1 - 10.0), ((thick + dots) / 2.0, c.1 + 10.0), 1.0, col);
            dot(cv, (dots, c.1 - 3.0), 1.6, col);
            dot(cv, (dots, c.1 + 3.0), 1.6, col);
        }
        _ => symbol(cv, s, c, sp * 1.4, col),
    }
}

/// Icona di un valore di nota (gambo in su, codette; `kind` 1 terzina con «3», 2 puntata).
pub fn draw_value_icon(cv: &mut dyn Canvas, base: u64, kind: u8, c: (f32, f32), col: Col) {
    let sp = 6.0;
    note_head(cv, c, sp, base < PPQ * 2, 0, col);
    if base < PPQ * 4 {
        let sx = c.0 + sp * 0.58;
        let top = c.1 - sp * 3.6;
        cv.line((sx, c.1), (sx, top), 1.0, col);
        let flags = match base {
            b if b >= PPQ => 0,
            b if b >= PPQ / 2 => 1,
            b if b >= PPQ / 4 => 2,
            b if b >= PPQ / 8 => 3,
            b if b >= PPQ / 16 => 4,
            _ => 5,
        };
        for f in 0..flags {
            let y = top + f as f32 * sp * 0.55;
            note_flag(cv, sx, y, sp * 0.62, 1.0, col);
        }
    }
    match kind {
        1 => cv.text((c.0, c.1 - sp * 4.6), "3", 8.0, Anchor::Center, col, false),
        2 => dot(cv, (c.0 + sp * 1.2, c.1), 1.3, col),
        _ => {}
    }
}

fn symbol(cv: &mut dyn Canvas, s: ScoreSymbol, c: (f32, f32), sp: f32, col: Col) {
    let w = sp * 0.18;
    match s {
        ScoreSymbol::Accent => path(cv, c, sp, &[(-0.8, -0.45), (0.8, 0.0), (-0.8, 0.45)], w, col),
        ScoreSymbol::Staccato => dot(cv, c, sp * 0.22, col),
        ScoreSymbol::Tenuto => cv.line((c.0 - 0.7 * sp, c.1), (c.0 + 0.7 * sp, c.1), w * 1.2, col),
        ScoreSymbol::Fermata => {
            let arc: Vec<(f32, f32)> = (0..=16).map(|k| {
                let a = std::f32::consts::PI * k as f32 / 16.0;
                (-a.cos() * 1.3, -a.sin() * 1.1 + 0.5)
            }).collect();
            path(cv, c, sp, &arc, w, col);
            dot(cv, (c.0, c.1 + 0.25 * sp), sp * 0.2, col);
        }
        ScoreSymbol::Mordent => {
            path(cv, c, sp, &[(-1.2, 0.3), (-0.7, -0.3), (-0.3, 0.3), (0.2, -0.3), (0.6, 0.3), (1.1, -0.3)], w, col);
            cv.line((c.0 - 0.05 * sp, c.1 - 0.7 * sp), (c.0 - 0.05 * sp, c.1 + 0.7 * sp), w * 0.7, col);
        }
        ScoreSymbol::Turn => {
            let pts: Vec<(f32, f32)> = (0..=24).map(|k| {
                let t = k as f32 / 24.0 * std::f32::consts::TAU;
                (-1.2 + 2.4 * k as f32 / 24.0, -t.sin() * 0.45)
            }).collect();
            path(cv, c, sp, &pts, w * 1.3, col);
        }
        ScoreSymbol::PedalUp => {
            for k in 0..4 {
                let a = std::f32::consts::PI * k as f32 / 4.0;
                cv.line((c.0 - a.cos() * 0.6 * sp, c.1 - a.sin() * 0.6 * sp), (c.0 + a.cos() * 0.6 * sp, c.1 + a.sin() * 0.6 * sp), w, col);
            }
        }
        ScoreSymbol::Coda => {
            let circ: Vec<(f32, f32)> = (0..=24).map(|k| {
                let a = std::f32::consts::TAU * k as f32 / 24.0;
                (a.cos() * 0.8, a.sin() * 1.0)
            }).collect();
            path(cv, c, sp, &circ, w, col);
            cv.line((c.0 - 1.3 * sp, c.1), (c.0 + 1.3 * sp, c.1), w, col);
            cv.line((c.0, c.1 - 1.5 * sp), (c.0, c.1 + 1.5 * sp), w, col);
        }
        ScoreSymbol::Segno => {
            path(cv, c, sp, &[(0.7, -0.9), (0.2, -1.1), (-0.6, -0.8), (-0.6, -0.2), (0.6, 0.2), (0.6, 0.8), (-0.2, 1.1), (-0.7, 0.9)], w * 1.3, col);
            cv.line((c.0 - 0.9 * sp, c.1 + 1.1 * sp), (c.0 + 0.9 * sp, c.1 - 1.1 * sp), w * 0.7, col);
            dot(cv, (c.0 - 0.8 * sp, c.1 - 0.15 * sp), sp * 0.16, col);
            dot(cv, (c.0 + 0.8 * sp, c.1 + 0.15 * sp), sp * 0.16, col);
        }
        ScoreSymbol::Breath => path(cv, c, sp, &[(0.0, -0.6), (0.15, -0.2), (-0.1, 0.4)], w * 1.3, col),
        ScoreSymbol::Trill => cv.text(c, "tr", sp * 2.0, Anchor::Center, col, true),
        ScoreSymbol::PedalDown => cv.text(c, "Ped.", sp * 1.6, Anchor::Left, col, false),
        ScoreSymbol::Ottava8va => cv.text(c, "8va", sp * 1.7, Anchor::Center, col, false),
        ScoreSymbol::Ottava8vb => cv.text(c, "8vb", sp * 1.7, Anchor::Center, col, false),
        _ => {}
    }
}

/// Tempo in chiave centrato in `x` sul rigo: numeri (battiti sopra, unità sotto) o i simboli C
/// (tempo ordinario) e C tagliato disegnati come vettori (`sym` come `SignatureChange::sym`).
pub fn draw_time_sig(cv: &mut dyn Canvas, x: f32, bottom: f32, sp: f32, sig: (u32, u32), sym: u8, size: f32, col: Col) {
    if sym == 1 || sym == 2 {
        let c = (x, bottom - 2.0 * sp);
        // Arco della C a spessore variabile (più spesso a sinistra) con il pallino in alto.
        let pts: Vec<(f32, f32, f32)> = (0..=16).map(|k| {
            let a = (50.0 + 260.0 * k as f32 / 16.0f32).to_radians();
            (a.cos() * 9.5, -a.sin() * 10.5, 1.3 + 2.4 * (-a.cos()).max(0.0))
        }).collect();
        bezier_stroke(cv, c, sp / 11.0, &pts, col);
        dot(cv, (c.0 + sp * 0.62, c.1 - sp * 0.42), sp * 0.2, col);
        if sym == 2 {
            cv.line((c.0, c.1 - sp * 1.6), (c.0, c.1 + sp * 1.6), sp * 0.14, col);
        }
        return;
    }
    cv.text((x, bottom - 3.0 * sp), &sig.0.to_string(), size, Anchor::Center, col, true);
    cv.text((x, bottom - sp), &sig.1.to_string(), size, Anchor::Center, col, true);
}

/// Bandierina di nota piena (come le codette delle pause del PNG di Logic): dal fondo del gambo
/// `(x, y)` si allarga e scende a destra, assottigliandosi in punta. `dir` 1 = gambo in su.
fn note_flag(cv: &mut dyn Canvas, x: f32, y: f32, sp: f32, dir: f32, col: Col) {
    let k = sp / 11.0;
    let pts = [(0.4, 0.0, 2.8), (2.2, 4.6, 3.3), (6.6, 9.2, 3.0), (9.2, 14.6, 2.4), (9.0, 20.0, 1.7), (7.0, 24.5, 1.0)];
    let v: Vec<(f32, f32, f32)> = pts.iter().map(|p| (p.0, p.1 * dir, p.2)).collect();
    bezier_stroke(cv, (x, y), k, &v, col);
}

/// Disegna le parti e restituisce le posizioni per l'interazione.
/// Avanzamento (in spazi del rigo) dopo un evento nella vista lineare di Logic. Pause misurate
/// sul PNG partitura_focus_editor (spazio 11 pt, centro → centro): biscroma 34 pt, semicroma 28,6,
/// croma puntata 23, semiminima 25, minima 27. Le note non sono nel PNG: valori crescenti con la
/// durata (in attesa dell'audit).
fn logic_adv(ev: &Event) -> f32 {
    let dot = |d: f32| if ev.dotted { d } else { 0.0 };
    if ev.is_rest() {
        return match ev.base {
            b if b >= PPQ * 4 => 3.0,
            b if b >= PPQ * 2 => 2.45 + dot(0.15),
            b if b >= PPQ => 2.27 + dot(0.13),
            b if b >= PPQ / 2 => if ev.dotted { 2.1 } else { 2.2 },
            b if b >= PPQ / 4 => 2.6,
            b if b >= PPQ / 8 => 3.1,
            _ => 3.3,
        };
    }
    let base = match ev.base {
        b if b >= PPQ * 4 => 4.5,
        b if b >= PPQ * 2 => 3.7,
        b if b >= PPQ => 3.1,
        b if b >= PPQ / 2 => 2.7,
        b if b >= PPQ / 4 => 2.4,
        _ => 2.2,
    };
    base + dot(0.5)
}

/// Spazio (in spazi del rigo) per le alterazioni prima di un evento: 1 per diesis, bemolle e
/// bequadro, 1,9 per il doppio bemolle.
fn acc_space(ev: &Event) -> f32 {
    ev.notes.iter().filter_map(|n| n.1).map(|a| if a == -2 { 1.9 } else { 1.0 }).fold(0.0, f32::max)
}

/// Misura nella vista lineare di Logic: larghezza, centri degli eventi (posizione → x) e punti
/// della corrispondenza tempo → x, relativi alla stanghetta d'inizio. Misure: stanghetta → primo
/// evento 1,73 spazi; inizio regione → primo evento 1,27; prima della regione 2,55; dopo la fine
/// della regione 1,64; fine misura 0,5; misure senza regione 4,05 spazi per battito (178 pt).
/// Sul righello il primo battito è 0,64 spazi dopo la stanghetta e gli altri 0,55 prima del centro.
fn logic_bar(parts: &[Part], b: usize, sp: f32, lead: f32) -> (f32, Vec<(u64, f32)>, Vec<(u64, f32)>) {
    let (w, mut centers, mut anchors) = logic_bar0(parts, b, sp);
    if lead <= 0.0 {
        return (w, centers, anchors);
    }
    // Spazio per un cambio di metro o di chiave all'inizio della misura.
    for c in centers.iter_mut() {
        c.1 += lead;
    }
    for a in anchors.iter_mut().skip(1) {
        a.1 += lead;
    }
    (w + lead, centers, anchors)
}

fn logic_bar0(parts: &[Part], b: usize, sp: f32) -> (f32, Vec<(u64, f32)>, Vec<(u64, f32)>) {
    let Some(m0) = parts.iter().find_map(|pt| pt.measures.first().and_then(|s| s.get(b))) else { return (0.0, Vec::new(), Vec::new()) };
    let (bs, len) = (m0.start, m0.len);
    // Regioni nella misura (unione delle parti).
    let mut cov: Vec<(u64, u64)> = parts.iter().flat_map(|pt| pt.spans.iter()).filter_map(|&(a, z)| { let (a, z) = (a.max(bs), z.min(bs + len)); (a < z).then(|| (a - bs, z - bs)) }).collect();
    cov.sort_unstable();
    let mut merged: Vec<(u64, u64)> = Vec::new();
    for c in cov {
        match merged.last_mut() {
            Some(l) if c.0 <= l.1 => l.1 = l.1.max(c.1),
            _ => merged.push(c),
        }
    }
    // Avanzamento per attacco: il massimo fra tutti i righi.
    let mut onsets: std::collections::BTreeMap<u64, f32> = Default::default();
    let mut pre: std::collections::BTreeMap<u64, f32> = Default::default();
    for pt in parts {
        for staff in &pt.measures {
            if let Some(m) = staff.get(b) {
                for e in m.events() {
                    let a = onsets.entry(e.pos).or_insert(0.0);
                    *a = a.max(logic_adv(e));
                    let q = pre.entry(e.pos).or_insert(0.0);
                    *q = q.max(acc_space(e));
                }
            }
        }
    }
    if merged.is_empty() && onsets.is_empty() {
        let w = len as f32 / PPQ as f32 * 4.05 * sp;
        return (w, Vec::new(), vec![(0, 0.0), (len, w)]);
    }
    if merged.is_empty() {
        merged.push((0, len));
    }
    let mut centers = Vec::new();
    let mut anchors = vec![(0u64, 0.0f32)];
    let (mut x, mut cur) = (0.0f32, 0u64);
    for &(a, z) in &merged {
        if a > cur {
            x += if cur == 0 { 2.55 * sp } else { 1.64 * sp };
            anchors.push((a, x));
            x += 1.27 * sp;
        } else {
            x += 1.73 * sp;
            if a == 0 && onsets.contains_key(&0) {
                anchors[0].1 = 0.64 * sp;
            }
        }
        for (&pos, &adv) in onsets.range(a..z) {
            // Le alterazioni stanno prima della testa: lo spazio si aggiunge davanti all'evento.
            let acc = pre.get(&pos).copied().unwrap_or(0.0) * sp;
            if pos > a {
                anchors.push((pos, x - 0.55 * sp));
            }
            x += acc;
            centers.push((pos, x));
            x += adv * sp;
        }
        if z >= len {
            x += 0.5 * sp;
        }
        anchors.push((z, x));
        cur = z;
    }
    if cur < len {
        x += 1.64 * sp;
        anchors.push((len, x));
    }
    // Il primo punto deve restare sulla stanghetta se la misura non inizia con un attacco.
    let mut fixed: Vec<(u64, f32)> = Vec::new();
    for a in anchors {
        match fixed.last_mut() {
            Some(l) if l.0 == a.0 => l.1 = l.1.max(a.1),
            _ => fixed.push(a),
        }
    }
    (x, centers, fixed)
}

/// Colonna fissa della vista lineare di Logic (100 pt): righe del rigo da 20, linea d'inizio del
/// sistema, chiavi, armatura e tempo in chiave (centro del 4/4 a 83 pt), bordo #999992 a destra.
/// `scroll` = scorrimento orizzontale: sotto la colonna il contenuto resta velato.
pub fn logic_column_width(fifths: i8, sp: f32) -> f32 {
    // Larghezza proporzionale allo spazio del rigo: 100 pt con lo zoom del PNG di Logic
    // (sp 11, colonna 238…338), e a ogni zoom chiave → armatura → metro mantengono le stesse
    // distanze (prima la colonna restava larga 100 e, allo zoom massimo, la chiave di violino
    // copriva il metro).
    20.0 + 80.0 / 11.0 * sp + fifths.unsigned_abs() as f32 * 1.1 * sp
}

pub fn draw_logic_column(p: &Project, lay: &Layout, sig: (u32, u32), fifths: i8, cv: &mut dyn Canvas, ink: Col) {
    let Some(first) = lay.staves.first() else { return };
    let sp = first.sp;
    let w = logic_column_width(fifths, sp);
    let left = 20.0;
    for st in &lay.staves {
        for l in 0..5 {
            let ly = st.bottom - l as f32 * st.sp;
            cv.line((left, ly), (w, ly), 1.0, ink);
        }
        clef_glyph(cv, st.clef, left + sp * 0.5, st.bottom, sp, ink);
        if p.score_settings.show_key_signature && st.clef != Clef::Perc && fifths != 0 {
            let steps = key_sig_steps(st.clef, fifths > 0);
            for i in 0..fifths.unsigned_abs() as usize {
                let ky = st.bottom - (steps[i] - st.clef.bottom_step()) as f32 * sp / 2.0;
                accidental(cv, if fifths > 0 { 1 } else { -1 }, left + sp * 5.8 + i as f32 * sp * 1.1, ky, sp, ink);
            }
        }
        if p.score_settings.show_time_signature {
            let tx = w - 1.55 * sp;
            let sym = p.sig_sym_at(lay.bars.first().map(|b| b.start).unwrap_or(0));
            draw_time_sig(cv, tx, st.bottom, sp, sig, sym, sp * 2.6, ink);
        }
    }
    let last = lay.staves.last().unwrap();
    cv.line((left, first.bottom - 4.0 * sp), (left, last.bottom), 1.0, ink);
}

/// Simboli del Riquadro parti che cambiano il disegno di un rigo: cambi di chiave (tick, chiave,
/// indice del simbolo) e pause inserite a mano (indice del simbolo, inizio, fine, misure della
/// pausa multipla); `covered` = intervalli in cui le pause automatiche non si disegnano.
#[derive(Default, Clone)]
pub struct StaffCtx {
    pub clefs: Vec<(u64, Clef, usize)>,
    pub rests: Vec<(usize, u64, u64, u32)>,
    pub covered: Vec<(u64, u64)>,
}

impl StaffCtx {
    pub fn clef_at(&self, base: Clef, tick: u64) -> Clef {
        self.clefs.iter().rev().find(|c| c.0 <= tick).map(|c| c.1).unwrap_or(base)
    }
}

/// Contesto di ogni rigo di una parte dai simboli del progetto.
pub fn staff_ctx(marks: &[engine::model::ScoreMark], pt: &Part, k: usize) -> StaffCtx {
    let mut c = StaffCtx::default();
    let ms = &pt.measures[k];
    for (mi, mk) in marks.iter().enumerate().filter(|(_, m)| m.track == pt.track && m.staff as usize == k.min(pt.staves.len().saturating_sub(1))) {
        if let Some(code) = mk.symbol.clef() {
            c.clefs.push((mk.tick, Clef::from_code(code), mi));
        } else if let Some(len) = mk.symbol.rest_len() {
            if len > 0 {
                c.rests.push((mi, mk.tick, mk.tick + len, 0));
                c.covered.push((mk.tick, mk.tick + len));
            } else if let Some(b0) = ms.iter().position(|m| mk.tick >= m.start && mk.tick < m.start + m.len) {
                // Pausa di più misure: Lunghezza automatica = misure vuote fino alla nota seguente.
                // (solo le misure dentro le regioni: nella vista lineare il rigo finisce con la regione).
                let in_region = |m: &Measure| pt.spans.is_empty() || pt.spans.iter().any(|s| s.0 < m.start + m.len && m.start < s.1);
                let n = if mk.length > 0 { mk.length as usize } else { ms[b0..].iter().take_while(|m| m.is_empty() && in_region(m)).count().max(1) };
                let n = n.min(ms.len() - b0);
                let (a, z) = (ms[b0].start, ms[b0 + n - 1].start + ms[b0 + n - 1].len);
                c.rests.push((mi, a, z, n as u32));
                c.covered.push((a, z));
            }
        }
    }
    c.clefs.sort_by_key(|x| x.0);
    c
}

pub fn render(p: &Project, parts: &[Part], o: &Opts, cv: &mut dyn Canvas) -> Layout {
    let sp = 7.0 * o.zoom;
    let ink = o.ink;
    let mut lay = Layout::default();
    let Some(first) = parts.iter().find(|pt| !pt.measures.is_empty() && !pt.measures[0].is_empty()) else { return lay };
    let nbars = first.measures[0].len();
    let ll = o.logic && o.wrap.is_none();
    let ctxs: Vec<Vec<StaffCtx>> = parts.iter().map(|pt| (0..pt.staves.len()).map(|k| staff_ctx(o.marks, pt, k)).collect()).collect();
    // Cambio di metro o di simbolo del metro all'inizio della misura.
    let sig_change = |b: usize| b > 0 && (first.measures[0][b - 1].sig != first.measures[0][b].sig || p.sig_sym_at(first.measures[0][b - 1].start) != p.sig_sym_at(first.measures[0][b].start));
    let lead = |b: usize| {
        let m = &first.measures[0][b];
        let mut l = if sig_change(b) && p.score_settings.show_time_signature { 3.2 * sp } else { 0.0 };
        if ctxs.iter().flatten().any(|c| c.clefs.iter().any(|x| x.0 == m.start)) {
            l += 2.4 * sp;
        }
        l
    };
    let llbars: Vec<(f32, Vec<(u64, f32)>, Vec<(u64, f32)>)> = if ll { (0..nbars).map(|b| logic_bar(parts, b, sp, lead(b))).collect() } else { Vec::new() };
    // Larghezza di ogni misura: proporzionale alla durata, con spazio minimo per gli eventi.
    let widths: Vec<f32> = if ll { llbars.iter().map(|l| l.0).collect() } else { (0..nbars)
        .map(|b| {
            let len = first.measures[0][b].len as f32;
            let events = parts.iter().flat_map(|pt| pt.measures.iter()).map(|m| m.get(b).map(|m| m.event_count()).unwrap_or(0)).max().unwrap_or(1);
            (len / PPQ as f32 * if o.logic { 4.05 } else { 9.0 } * sp).max(events as f32 * sp * 3.4 + PAD * 2.0)
        })
        .collect() };
    let header = |fifths: i8, with_time: bool| sp * 4.5 + fifths.unsigned_abs() as f32 * sp * 1.1 + if with_time { sp * 3.0 } else { 0.0 } + sp;
    // Sistemi (righe di misure).
    let mut systems: Vec<(usize, usize)> = Vec::new();
    let left = if ll { 20.0 } else { (if o.logic { 21.0 } else { 10.0 }) + if parts.len() > 1 { sp * 8.0 } else { 0.0 } };
    match o.wrap {
        None => systems.push((0, nbars)),
        Some(w) => {
            let mut s = 0;
            let mut acc = left;
            for b in 0..nbars {
                let h = if b == s { header(first.measures[0][b].fifths, b == 0) } else { 0.0 };
                let max_bars = p.score_settings.max_bars_line as usize;
                if b > s && (acc + h + widths[b] > w - 20.0 || (max_bars > 0 && b - s >= max_bars)) {
                    systems.push((s, b));
                    s = b;
                    acc = left + header(first.measures[0][b].fifths, false) + widths[b];
                } else {
                    acc += h + widths[b];
                }
            }
            systems.push((s, nbars));
        }
    }
    let staff_count: usize = parts.iter().map(|pt| pt.staves.len()).sum();
    let mut y = if o.logic { 41.0 - sp * 6.0 } else { sp * 5.0 };
    if let Some((title, composer)) = &o.title {
        cv.text((o.wrap.unwrap_or(600.0) / 2.0, y), title, sp * 3.0, Anchor::Center, ink, true);
        if !composer.is_empty() {
            cv.text((o.wrap.unwrap_or(600.0) - 20.0, y + sp * 3.5), composer, sp * 1.6, Anchor::Right, ink, false);
        }
        y += sp * 7.0;
    }
    let mut max_x: f32 = 0.0;
    for &(b0, b1) in &systems {
        let top = y + sp * 6.0;
        // Posizioni verticali dei righi.
        let mut bottoms = Vec::new();
        let mut yy = top;
        for pt in parts {
            for (k, _) in pt.staves.iter().enumerate() {
                yy += 4.0 * sp;
                bottoms.push(yy);
                yy += if k + 1 < pt.staves.len() { if o.logic { sp * 6.0 } else { sp * 7.0 } } else { sp * 10.0 };
            }
        }
        let sys_top = top;
        let sys_bottom = *bottoms.last().unwrap_or(&top);
        // Intestazione: chiave, armatura, tempo in chiave.
        let fifths0 = first.measures[0][b0].fifths;
        let with_time = b0 == 0 && p.score_settings.show_time_signature;
        // Vista lineare di Logic: intestazione nella colonna fissa (`draw_logic_column`).
        let hx = if ll { logic_column_width(fifths0, sp) } else { left + header(fifths0, with_time) };
        let mut x = hx;
        let xs: Vec<f32> = (b0..b1)
            .map(|b| {
                let v = x;
                x += widths[b];
                v
            })
            .collect();
        let x_end = x;
        max_x = max_x.max(x_end);
        // Vista lineare di Logic: il rigo arriva alla fine dell'ultima regione.
        let staff_end = if ll {
            let ends = parts.iter().flat_map(|pt| pt.spans.iter()).map(|s| s.1).max();
            ends.and_then(|e| (b0..b1).find(|&b| e > first.measures[0][b].start && e <= first.measures[0][b].start + first.measures[0][b].len).map(|b| {
                let bx = xs[b - b0];
                let m = &first.measures[0][b];
                let a = &llbars[b].2;
                let bb = BarBox { x0: bx, x1: bx + widths[b], start: m.start, len: m.len, y0: 0.0, y1: 0.0, fifths: 0, anchors: a.iter().map(|q| (q.0, q.1 + bx)).collect() };
                bb.x_of(e.min(m.start + m.len))
            }).or_else(|| (e >= first.measures[0][b1 - 1].start + first.measures[0][b1 - 1].len).then_some(x_end))).unwrap_or(hx)
        } else {
            x_end
        };
        let mut si = 0;
        for (pi, pt) in parts.iter().enumerate() {
            for (k, sd) in pt.staves.iter().enumerate() {
                let bottom = bottoms[si];
                si += 1;
                let clefs: Vec<(u64, Clef)> = ctxs[pi][k].clefs.iter().map(|c| (c.0, c.1)).collect();
                for l in 0..5 {
                    let ly = bottom - l as f32 * sp;
                    cv.line((left, ly), (staff_end, ly), 1.0, if o.logic { ink } else { DIM });
                }
                if ll {
                    lay.staves.push(StaffBox { track: pt.track, staff: k, clefs: clefs.clone(), clef: sd.clef, bottom, sp, x0: left, x1: x_end });
                    continue;
                }
                clef_glyph(cv, sd.clef, left + sp * 0.5, bottom, sp, ink);
                if parts.len() > 1 && k == 0 && b0 == 0 && p.score_settings.show_instrument_names {
                    cv.text((left - sp, bottom - 2.0 * sp), &pt.name, sp * 1.5, Anchor::Right, ink, false);
                }
                if p.score_settings.show_key_signature && sd.clef != Clef::Perc && fifths0 != 0 {
                    let steps = key_sig_steps(sd.clef, fifths0 > 0);
                    for i in 0..fifths0.unsigned_abs() as usize {
                        let ky = bottom - (steps[i] - sd.clef.bottom_step()) as f32 * sp / 2.0;
                        accidental(cv, if fifths0 > 0 { 1 } else { -1 }, left + sp * 5.8 + i as f32 * sp * 1.1, ky, sp, ink);
                    }
                }
                if with_time {
                    let tx = hx - sp * 2.6;
                    draw_time_sig(cv, tx, bottom, sp, first.measures[0][0].sig, p.sig_sym_at(first.measures[0][0].start), sp * 2.6, ink);
                }
                lay.staves.push(StaffBox { track: pt.track, staff: k, clefs: clefs.clone(), clef: sd.clef, bottom, sp, x0: left, x1: x_end });
            }
            // Graffa del pianoforte.
            if pt.staves.len() == 2 && !o.logic {
                let b = bottoms[si - 1];
                let t = bottoms[si - 2] - 4.0 * sp;
                cv.line((left - 3.0, t), (left - 3.0, b), 2.5, ink);
            }
        }
        // Inizio del sistema.
        cv.line((left, sys_top + 4.0 * sp - 4.0 * sp), (left, sys_bottom), 1.2, ink);

        for (bi, b) in (b0..b1).enumerate() {
            let bx = xs[bi];
            let bw = widths[b];
            let m0 = &first.measures[0][b];
            // Stanghetta finale della misura.
            let mut si = 0;
            for pt in parts {
                let t = bottoms[si] - 4.0 * sp;
                let bo = bottoms[si + pt.staves.len() - 1];
                si += pt.staves.len();
                if !ll || bx + bw < staff_end - 0.5 {
                    cv.line((bx + bw, t), (bx + bw, bo), 1.0, ink);
                }
            }
            if b + 1 == nbars && !ll {
                cv.line((bx + bw + 3.0, sys_top), (bx + bw + 3.0, sys_bottom), 3.0, ink);
            }
            // Numero di battuta (all'inizio del sistema, o ogni battuta nella vista lineare).
            if p.score_settings.show_bar_numbers && !o.logic && (bi == 0 || o.wrap.is_none()) {
                let n = p.bar_at(m0.start).index + 1;
                cv.text((bx + 2.0, sys_top - sp * 1.5), &n.to_string(), sp * 1.3, Anchor::Left, DIM, false);
            }
            // Cambi di tempo in chiave dopo la prima battuta (anche solo C / C tagliato).
            if sig_change(b) && p.score_settings.show_time_signature {
                // Dopo l'eventuale cambio di chiave all'inizio della misura.
                let clef_here = ctxs.iter().flatten().any(|c| c.clefs.iter().any(|x| x.0 == m0.start));
                let tx = if ll { bx + sp * 1.6 } else { bx + sp * 1.2 } + if clef_here { sp * 2.4 } else { 0.0 };
                for &bo in &bottoms {
                    draw_time_sig(cv, tx, bo, sp, m0.sig, p.sig_sym_at(m0.start), sp * 2.4, ink);
                }
            }
            let anchors: Vec<(u64, f32)> = if ll { llbars[b].2.iter().map(|a| (a.0, a.1 + bx)).collect() } else { Vec::new() };
            let bbox = BarBox { x0: bx, x1: bx + bw, start: m0.start, len: m0.len, y0: sys_top - sp * 4.0, y1: sys_bottom + sp * 6.0, fifths: m0.fifths, anchors };
            lay.bars.push(bbox.clone());
            let centers: &[(u64, f32)] = if ll { &llbars[b].1 } else { &[] };
            let xpos = |pos: u64| match centers.iter().find(|c| c.0 == pos) {
                Some(c) => bx + c.1,
                None if ll => bbox.x_of(m0.start + pos),
                None => bx + PAD + pos as f32 / m0.len.max(1) as f32 * (bw - PAD * 1.5),
            };
            // Sigle degli accordi (Lead Sheet).
            if o.lead_sheet {
                for c in p.chords.iter().filter(|c| c.tick >= m0.start && c.tick < m0.start + m0.len) {
                    cv.text((xpos(c.tick - m0.start), sys_top - sp * 3.5), &c.name, sp * 1.9, Anchor::Left, ink, true);
                }
            }
            let mut si = 0;
            for (pi, pt) in parts.iter().enumerate() {
                for (k, sd) in pt.staves.iter().enumerate() {
                    let bottom = bottoms[si];
                    si += 1;
                    let Some(m) = pt.measures[k].get(b) else { continue };
                    let sc = &ctxs[pi][k];
                    draw_measure(cv, &mut lay, m, sd.clef, sc, bottom, sp, &xpos, o, ink);
                    let lead_b = if ll { lead(b) } else { 0.0 };
                    draw_staff_marks(cv, &mut lay, p, pt, k, sd, sc, m, bx + lead_b, bw - lead_b, bottom, sp, &xpos, &bbox, ll, o, ink);
                    // Simboli della Part Box sopra il rigo.
                    if k == 0 {
                        for (mi, mk) in o.marks.iter().enumerate().filter(|(_, mk)| mk.track == pt.track && mk.tick >= m.start && mk.tick < m.start + m.len && mk.symbol.clef().is_none() && mk.symbol.rest_len().is_none()) {
                            let mx = xpos(mk.tick - m.start);
                            let dy = mk.dy * sp;
                            let ty = bottom - 4.0 * sp - sp * 2.0 - dy;
                            let ink = if o.sel_marks.contains(&mi) { sel_color() } else { ink };
                            let (hy, hh) = match mk.symbol {
                                ScoreSymbol::Crescendo | ScoreSymbol::Decrescendo => (bottom + sp * 3.0 - dy, sp),
                                ScoreSymbol::PedalDown | ScoreSymbol::PedalUp => (bottom + sp * 4.5 - dy, sp),
                                _ => (ty, sp * 1.2),
                            };
                            lay.marks.push(((mx - sp, hy - hh, mx + sp * 3.0, hy + hh), mi));
                            match mk.symbol {
                                ScoreSymbol::Crescendo | ScoreSymbol::Decrescendo => {
                                    let w = (mk.length.max(PPQ) as f32 / m.len as f32 * (bw - PAD * 1.5)).max(sp * 4.0);
                                    let yb = bottom + sp * 3.0 - dy;
                                    let (open, close) = if mk.symbol == ScoreSymbol::Crescendo { (mx, mx + w) } else { (mx + w, mx) };
                                    cv.line((open, yb), (close, yb - sp * 0.7), 1.0, ink);
                                    cv.line((open, yb), (close, yb + sp * 0.7), 1.0, ink);
                                }
                                ScoreSymbol::Slur => {
                                    let w = (mk.length.max(PPQ) as f32 / m.len as f32 * (bw - PAD * 1.5)).max(sp * 4.0);
                                    let pts: Vec<(f32, f32)> = (0..=12).map(|i| {
                                        let f = i as f32 / 12.0;
                                        (mx + f * w, ty + sp - (f * std::f32::consts::PI).sin() * sp * 1.2)
                                    }).collect();
                                    cv.polyline(&pts, 1.2, ink);
                                }
                                ScoreSymbol::RepeatStart | ScoreSymbol::RepeatEnd => {
                                    let lx = if mk.symbol == ScoreSymbol::RepeatStart { bx + 3.0 } else { bx + bw - 3.0 };
                                    cv.line((lx, bottom - 4.0 * sp), (lx, bottom), 3.0, ink);
                                    let dx = if mk.symbol == ScoreSymbol::RepeatStart { sp } else { -sp };
                                    for dy in [1.5, 2.5] {
                                        cv.fill(&ellipse((lx + dx, bottom - dy * sp), sp * 0.25, sp * 0.25), ink);
                                    }
                                }
                                ScoreSymbol::PedalDown | ScoreSymbol::PedalUp => {
                                    symbol(cv, mk.symbol, (mx, bottom + sp * 4.5 - dy), sp, ink);
                                }
                                ScoreSymbol::Note | ScoreSymbol::Rest | ScoreSymbol::Text => {}
                                s => symbol(cv, s, (mx, ty), sp, ink),
                            }
                        }
                    }
                }
            }
        }
        // Pedale dal controller Sustain (CC 64): "Ped." alla pressione e ✱ al rilascio, sotto
        // l'ultimo rigo di ogni parte (il rigo di basso del pianoforte).
        if p.score_settings.pedal_pos > 0 {
            let sys_bars: Vec<BarBox> = lay.bars.iter().filter(|b| b.y0 >= sys_top - sp * 5.0).cloned().collect();
            let mut si = 0usize;
            for pt in parts {
                si += pt.staves.len();
                let bottom = bottoms[si - 1];
                let Some(t) = p.track(pt.track) else { continue };
                let mut evs: Vec<(u64, bool)> = Vec::new();
                for r in t.regions.iter().filter(|r| !r.muted) {
                    for e in r.ctrl.iter().filter(|e| e.kind == engine::CtrlKind::Control && e.num == 64 && e.tick < r.length) {
                        evs.push((r.start + e.tick, e.value >= 64));
                    }
                }
                evs.sort_by_key(|e| e.0);
                let mut down = false;
                for (tick, d) in evs {
                    if d == down {
                        continue;
                    }
                    down = d;
                    let Some(bb) = sys_bars.iter().find(|b| tick >= b.start && tick < b.start + b.len) else { continue };
                    let x = bb.x0 + PAD + (tick - bb.start) as f32 / bb.len.max(1) as f32 * (bb.x1 - bb.x0 - PAD * 1.5);
                    symbol(cv, if d { ScoreSymbol::PedalDown } else { ScoreSymbol::PedalUp }, (x, bottom + sp * 4.5), sp, ink);
                }
            }
        }
        // Testi e lyrics del sistema.
        for st in &p.score_texts {
            let Some(bb) = lay.bars.iter().rev().find(|b| st.tick >= b.start && st.tick < b.start + b.len && b.y0 >= sys_top - sp * 5.0) else { continue };
            let x = bb.x0 + PAD + (st.tick - bb.start) as f32 / bb.len.max(1) as f32 * (bb.x1 - bb.x0 - PAD * 1.5);
            let first_bottom = bottoms[0];
            let ty = if st.is_lyric { first_bottom + sp * 4.0 } else { first_bottom - 4.0 * sp - sp * 3.0 };
            cv.text((x, ty), &st.text, sp * 1.6, Anchor::Left, ink, false);
        }
        y = sys_bottom + sp * 8.0;
        let _ = staff_count;
    }
    lay.width = max_x + 20.0;
    lay.height = y;
    lay
}

/// Cambi di chiave, pause inserite a mano e abbellimenti di un rigo in una misura.
#[allow(clippy::too_many_arguments)]
fn draw_staff_marks(cv: &mut dyn Canvas, lay: &mut Layout, p: &Project, pt: &Part, k: usize, sd: &StaffDef, sc: &StaffCtx, m: &Measure, bx: f32, bw: f32, bottom: f32, sp: f32, xpos: &dyn Fn(u64) -> f32, bbox: &BarBox, ll: bool, o: &Opts, ink: Col) {
    let inside = |t: u64| t >= m.start && t < m.start + m.len;
    let mcol = |mi: usize| if o.sel_marks.contains(&mi) { sel_color() } else { ink };
    // Cambi di chiave (più piccoli, come «Smaller Clef Changes»): all'inizio della misura nello
    // spazio dopo la stanghetta, altrimenti subito prima della nota.
    for &(t, clef, mi) in sc.clefs.iter().filter(|c| inside(c.0)) {
        let pos = t - m.start;
        let x = if pos == 0 { bbox.x0 + sp * if ll { 0.3 } else { 0.6 } } else { xpos(pos) - sp * 2.6 };
        clef_glyph_k(cv, clef, x, bottom, sp, 0.78, mcol(mi));
        lay.marks.push(((x, bottom - 5.0 * sp, x + sp * 2.2, bottom + sp), mi));
    }
    // Pause inserite a mano.
    for &(mi, a, z, bars) in sc.rests.iter().filter(|r| inside(r.1)) {
        let mk = &o.marks[mi];
        let col = mcol(mi);
        let dy = mk.dy * sp;
        if bars > 0 {
            // Pausa di più misure: moderna (barra spessa con le stanghette ai lati e il numero
            // sopra) o «da chiesa» (blocchi da 4 e 2 misure e pause di semibreve, fino a 8).
            let (x0, x1) = (bx + sp * 1.4, bx + bw - sp * 1.4);
            let mid = bottom - 2.0 * sp - dy;
            if mk.var == 1 && bars <= 8 {
                let mut n = bars;
                let mut blocks = Vec::new();
                while n >= 4 { blocks.push(4); n -= 4; }
                while n >= 2 { blocks.push(2); n -= 2; }
                if n == 1 { blocks.push(1); }
                let step = sp * 1.3;
                let mut x = (x0 + x1) / 2.0 - (blocks.len() as f32 - 1.0) * step / 2.0;
                for bl in blocks {
                    let (t, b) = match bl { 4 => (mid - sp, mid + sp), 2 => (mid - sp, mid), _ => (mid - sp, mid - sp * 0.5) };
                    cv.fill(&[(x - sp * 0.3, t), (x + sp * 0.3, t), (x + sp * 0.3, b), (x - sp * 0.3, b)], col);
                    x += step;
                }
            } else {
                cv.fill(&[(x0, mid - sp * 0.4), (x1, mid - sp * 0.4), (x1, mid + sp * 0.4), (x0, mid + sp * 0.4)], col);
                cv.line((x0, mid - sp), (x0, mid + sp), sp * 0.14, col);
                cv.line((x1, mid - sp), (x1, mid + sp), sp * 0.14, col);
            }
            cv.text(((x0 + x1) / 2.0, bottom - 5.6 * sp - dy), &bars.to_string(), sp * 2.0, Anchor::Center, col, true);
            lay.marks.push(((x0, mid - sp * 3.0, x1, mid + sp), mi));
            let _ = z;
            continue;
        }
        let len = z - a;
        let x = xpos(a - m.start);
        draw_rest(cv, x, bottom - dy, sp, len, col);
        lay.marks.push(((x - sp, bottom - 4.0 * sp - dy, x + sp, bottom - dy), mi));
    }
    // Abbellimenti che portano a una nota di questa misura.
    let mut graces: Vec<&Grace> = pt.graces.iter().filter(|g| g.pitch >= sd.lo && g.pitch <= sd.hi && g.end > m.start && g.end <= m.start + m.len).collect();
    graces.sort_by_key(|g| (g.end, std::cmp::Reverse(g.start), g.pitch));
    let fifths = m.fifths;
    let kalt = key_alters(fifths);
    let mut prev: Option<(u64, f32)> = None;
    for g in graces {
        let end = g.end.min(m.start + m.len - 1);
        let target = if g.end < m.start + m.len { xpos(end - m.start) } else { bbox.x1 - sp };
        // Abbellimenti consecutivi sulla stessa nota: uno dopo l'altro verso sinistra.
        let x = match prev {
            Some((e, px)) if e == g.end => px - sp * 1.5,
            _ => target - sp * 2.0,
        };
        prev = Some((g.end, x));
        let clef = sc.clef_at(sd.clef, g.start);
        let spl = if clef == Clef::Perc { drum_spell(g.pitch) } else { written_spell(g.pitch, g.sattr, spell(g.pitch, fifths)) };
        let col = if o.selected.contains(&g.r) { sel_color() } else { ink };
        let ny = bottom - (spl.step - clef.bottom_step()) as f32 * sp / 2.0;
        let gs = sp * 0.62;
        // Tagli addizionali.
        let mut ls = clef.bottom_step() - 2;
        while ls >= spl.step {
            let ly = bottom - (ls - clef.bottom_step()) as f32 * sp / 2.0;
            cv.line((x - gs, ly), (x + gs, ly), 1.0, ink);
            ls -= 2;
        }
        let mut ls = clef.bottom_step() + 10;
        while ls <= spl.step {
            let ly = bottom - (ls - clef.bottom_step()) as f32 * sp / 2.0;
            cv.line((x - gs, ly), (x + gs, ly), 1.0, ink);
            ls += 2;
        }
        let head = engine::sattr::get(g.sattr, engine::sattr::HEAD) as u8;
        note_head(cv, (x, ny), gs, true, if head > 0 { head } else { spl.head }, col);
        lay.heads.push(((x - gs, ny - gs * 0.6, x + gs, ny + gs * 0.6), g.r));
        if clef != Clef::Perc && spl.alter != kalt[spl.step.rem_euclid(7) as usize] {
            accidental(cv, spl.alter, x - gs * 0.9, ny, gs, col);
        }
        let stx = x + gs * 0.58;
        let top = ny - sp * 2.6;
        cv.line((stx, ny), (stx, top), 1.0, col);
        let kind = engine::sattr::get(g.sattr, engine::sattr::GRACE);
        let flags = if kind == 2 { 2 } else { 1 };
        for f in 0..flags {
            note_flag(cv, stx, top + f as f32 * gs * 0.85, gs, 1.0, col);
        }
        if kind == 0 {
            // Acciaccatura: barra obliqua sul gambo.
            cv.line((stx - gs * 0.9, top + sp * 1.5), (stx + gs * 1.3, top + sp * 0.4), 1.0, col);
        }
    }
    let _ = (p, k);
}

#[allow(clippy::too_many_arguments)]
fn draw_measure(cv: &mut dyn Canvas, lay: &mut Layout, m: &Measure, clef: Clef, sc: &StaffCtx, bottom: f32, sp: f32, xpos: &dyn Fn(u64) -> f32, o: &Opts, ink: Col) {
    let count = m.voices.len().max(1);
    for v in &m.voices {
        // Pause delle voci inferiori spostate in basso (e della terza in alto), come in Logic.
        let rest_dy = if count < 2 {
            0.0
        } else {
            match v.index {
                0 => 0.0,
                2 => -sp * 1.2,
                _ => sp * 1.2,
            }
        };
        draw_voice(cv, lay, m, &v.events, v.index, count, clef, sc, bottom, rest_dy, sp, xpos, o, ink);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_voice(cv: &mut dyn Canvas, lay: &mut Layout, m: &Measure, events: &[Event], voice: u8, voice_count: usize, base_clef: Clef, sc: &StaffCtx, bottom: f32, rest_dy: f32, sp: f32, xpos: &dyn Fn(u64) -> f32, o: &Opts, ink: Col) {
    // Movimento per le travature (in 6/8, 9/8, 12/8 la semiminima puntata).
    let beat = if m.sig.1 == 8 && m.sig.0 % 3 == 0 { PPQ * 3 / 2 } else { PPQ };
    // Gambi: direzione e estremo per ogni evento.
    struct Stem {
        x: f32,
        up: bool,
        y_end: f32,
        y_head: f32,
        flags: u8,
        beam: bool,
    }
    let mut stems: Vec<Option<Stem>> = Vec::new();
    // La chiave della misura per le travature (quella all'inizio).
    let clef = sc.clef_at(base_clef, m.start);
    for ev in events {
        let x = xpos(ev.pos);
        // Chiave in vigore sull'evento (cambi di chiave del Riquadro parti).
        let clef = sc.clef_at(base_clef, m.start + ev.pos);
        let ref_step = clef.bottom_step();
        let y_of = |step: i32| bottom - (step - ref_step) as f32 * sp / 2.0;
        let mid_step = ref_step + 4;
        if ev.is_rest() {
            if ev.hidden {
                stems.push(None);
                continue;
            }
            let rx = if ev.base >= PPQ * 4 && events.len() == 1 { xpos(m.len / 2) } else { x };
            draw_rest(cv, rx, bottom + rest_dy, sp, ev.base, ink);
            if ev.dotted {
                cv.fill(&ellipse((rx + sp * 1.1, bottom + rest_dy - 2.5 * sp), sp * 0.18, sp * 0.18), ink);
            }
            stems.push(None);
            continue;
        }
        let lo = ev.notes.iter().map(|n| n.0.step).min().unwrap();
        let hi = ev.notes.iter().map(|n| n.0.step).max().unwrap();
        // Gambi: in polifonia la voce 1 in su e la voce 2 in giu (poi alternate); altrimenti automatici.
        let up = match ev.stem {
            1 => true,
            2 => false,
            _ => {
                if clef == Clef::Perc {
                    true
                } else if voice_count > 1 {
                    voice % 2 == 0
                } else {
                    (lo + hi) / 2 < mid_step
                }
            }
        };
        let filled = ev.base < PPQ * 2;
        for (i, (s, show, _, r)) in ev.notes.iter().enumerate() {
            let ny = y_of(s.step);
            // Seconde nell'accordo: la testa si sposta dall'altra parte del gambo.
            let shift = if i > 0 && s.step - ev.notes[i - 1].0.step == 1 { if up { sp * 1.2 } else { -sp * 1.2 } } else { 0.0 };
            let hx = x + shift;
            let col = if o.selected.contains(r) { sel_color() } else { ink };
            // Tagli addizionali.
            let mut ls = ref_step - 2;
            while ls >= s.step {
                let ly = y_of(ls);
                cv.line((hx - sp * 1.0, ly), (hx + sp * 1.0, ly), 1.0, ink);
                ls -= 2;
            }
            let mut ls = ref_step + 10;
            while ls <= s.step {
                let ly = y_of(ls);
                cv.line((hx - sp * 1.0, ly), (hx + sp * 1.0, ly), 1.0, ink);
                ls += 2;
            }
            note_head(cv, (hx, ny), sp, filled, s.head, col);
            lay.heads.push(((hx - sp, ny - sp * 0.6, hx + sp, ny + sp * 0.6), *r));
            if let Some(a) = show {
                accidental(cv, *a, hx - sp * 0.9, ny, sp, col);
            }
            if ev.dotted {
                let dy = if (s.step - ref_step) % 2 == 0 { -sp * 0.5 } else { 0.0 };
                cv.fill(&ellipse((hx + sp * 1.2, ny + dy), sp * 0.18, sp * 0.18), col);
            }
            // Legatura di valore verso l'evento seguente.
            if ev.tie_start {
                let next_x = events.iter().find(|e| e.pos > ev.pos).map(|e| xpos(e.pos)).unwrap_or(xpos(m.len) + sp);
                let dir = if up { 1.0 } else { -1.0 };
                let pts: Vec<(f32, f32)> = (0..=10).map(|k| {
                    let f = k as f32 / 10.0;
                    (hx + sp * 0.8 + f * (next_x - hx - sp * 1.6), ny + dir * (sp * 0.7 + (f * std::f32::consts::PI).sin() * sp * 0.6))
                }).collect();
                cv.polyline(&pts, 1.0, col);
            }
        }
        if ev.base >= PPQ * 4 || ev.stem == 3 {
            stems.push(None);
            continue;
        }
        let sx = if up { x + sp * 0.58 } else { x - sp * 0.58 };
        let y_head = if up { y_of(lo) } else { y_of(hi) };
        let far = if up { y_of(hi) } else { y_of(lo) };
        let len = sp * 3.5;
        let y_end = if up { far - len } else { far + len };
        let flags = if ev.base <= PPQ / 8 { 3 } else if ev.base <= PPQ / 4 { 2 } else if ev.base <= PPQ / 2 { 1 } else { 0 };
        stems.push(Some(Stem { x: sx, up, y_end, y_head, flags, beam: false }));
    }
    // Travature: note brevi consecutive nello stesso movimento.
    let mut k = 0;
    while k < events.len() {
        let in_group = |j: usize| stems[j].as_ref().is_some_and(|s| s.flags > 0);
        if !in_group(k) {
            k += 1;
            continue;
        }
        let beat_n = events[k].pos / beat;
        let mut e = k;
        while e + 1 < events.len() && in_group(e + 1) && events[e + 1].pos / beat == beat_n {
            e += 1;
        }
        if e > k {
            let up = clef == Clef::Perc || {
                let ups = (k..=e).filter(|&j| stems[j].as_ref().unwrap().up).count();
                ups * 2 >= e - k + 1
            };
            // Estremo comune della travatura.
            let ys: Vec<f32> = (k..=e).map(|j| {
                let s = stems[j].as_ref().unwrap();
                if s.up == up { s.y_end } else if up { s.y_head - sp * 3.5 } else { s.y_head + sp * 3.5 }
            }).collect();
            let yb = if up { ys.iter().cloned().fold(f32::MAX, f32::min) } else { ys.iter().cloned().fold(f32::MIN, f32::max) };
            for j in k..=e {
                let s = stems[j].as_mut().unwrap();
                if s.up != up {
                    s.x += if up { sp * 1.16 } else { -sp * 1.16 };
                    s.up = up;
                }
                s.y_end = yb;
                s.beam = true;
            }
            let x0 = stems[k].as_ref().unwrap().x;
            let x1 = stems[e].as_ref().unwrap().x;
            let th = sp * 0.5;
            let dir = if up { 1.0 } else { -1.0 };
            cv.fill(&[(x0, yb), (x1, yb), (x1, yb + dir * th), (x0, yb + dir * th)], ink);
            // Travi secondarie (semicrome) fra note vicine.
            for lvl in 2..=3u8 {
                for j in k..e {
                    let a = stems[j].as_ref().unwrap();
                    let b = stems[j + 1].as_ref().unwrap();
                    if a.flags >= lvl && b.flags >= lvl {
                        let yy = yb + dir * (lvl - 1) as f32 * th * 1.6;
                        cv.fill(&[(a.x, yy), (b.x, yy), (b.x, yy + dir * th), (a.x, yy + dir * th)], ink);
                    }
                }
            }
        }
        k = e + 1;
    }
    for s in stems.iter().flatten() {
        cv.line((s.x, s.y_head), (s.x, s.y_end), 1.2, ink);
        if !s.beam {
            for f in 0..s.flags {
                let dir = if s.up { 1.0 } else { -1.0 };
                let y0 = s.y_end + dir * f as f32 * sp * 0.9;
                note_flag(cv, s.x, y0, sp, dir, ink);
            }
        }
    }
}

// ================================================================== SVG (stampa)

#[derive(Default)]
pub struct Svg {
    pub body: String,
}

fn col(c: Col) -> String {
    format!("rgb({},{},{})", c[0], c[1], c[2])
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

impl Canvas for Svg {
    fn print(&self) -> bool {
        true
    }
    fn line(&mut self, a: (f32, f32), b: (f32, f32), w: f32, c: Col) {
        self.body += &format!("<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{}\" stroke-width=\"{:.2}\"/>\n", a.0, a.1, b.0, b.1, col(c), w);
    }
    fn polyline(&mut self, pts: &[(f32, f32)], w: f32, c: Col) {
        let p: Vec<String> = pts.iter().map(|p| format!("{:.1},{:.1}", p.0, p.1)).collect();
        self.body += &format!("<polyline points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\"/>\n", p.join(" "), col(c), w);
    }
    fn fill(&mut self, pts: &[(f32, f32)], c: Col) {
        let p: Vec<String> = pts.iter().map(|p| format!("{:.1},{:.1}", p.0, p.1)).collect();
        self.body += &format!("<polygon points=\"{}\" fill=\"{}\"/>\n", p.join(" "), col(c));
    }
    fn text(&mut self, p: (f32, f32), s: &str, size: f32, anchor: Anchor, c: Col, bold: bool) {
        let a = match anchor {
            Anchor::Left => "start",
            Anchor::Center => "middle",
            Anchor::Right => "end",
        };
        self.body += &format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"{:.1}\" text-anchor=\"{}\" dominant-baseline=\"central\" fill=\"{}\"{} font-family=\"Bravura Text, Noto Music, Segoe UI Symbol, serif\">{}</text>\n",
            p.0,
            p.1,
            size,
            a,
            col(c),
            if bold { " font-weight=\"bold\"" } else { "" },
            esc(s)
        );
    }
}

/// Partitura impaginata (A4 verticale) come SVG, pronta da stampare.
pub fn score_svg(p: &Project, tracks: &[u64], from: u64, to: u64, lead_sheet: bool) -> String {
    let parts = build_parts(p, tracks, from, to);
    let mut svg = Svg::default();
    let title = if p.score_settings.title.is_empty() { p.name.clone() } else { p.score_settings.title.clone() };
    let width = 760.0;
    let o = Opts { zoom: 0.9, wrap: Some(width), lead_sheet, selected: &[], title: Some((title, p.score_settings.composer.clone())), ink: INK, marks: &p.score_marks, sel_marks: &[], logic: false };
    let lay = render(p, &parts, &o, &mut svg);
    let h = lay.height + 40.0;
    let copy = if p.score_settings.copyright.is_empty() { String::new() } else { format!("<text x=\"{:.0}\" y=\"{:.0}\" font-size=\"9\" text-anchor=\"middle\" fill=\"#444\">{}</text>", width / 2.0, h - 12.0, esc(&p.score_settings.copyright)) };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h:.0}\" viewBox=\"0 0 {w} {h:.0}\">\n<rect width=\"100%\" height=\"100%\" fill=\"white\"/>\n<style>@page {{ size: A4; margin: 12mm; }}</style>\n{}{}\n</svg>\n",
        svg.body,
        copy,
        w = width
    )
}

// ================================================================== MusicXML

fn xml_type(base: u64) -> &'static str {
    match base {
        b if b >= PPQ * 4 => "whole",
        b if b >= PPQ * 2 => "half",
        b if b >= PPQ => "quarter",
        b if b >= PPQ / 2 => "eighth",
        b if b >= PPQ / 4 => "16th",
        b if b >= PPQ / 8 => "32nd",
        _ => "64th",
    }
}

/// Partitura in formato MusicXML 3.1 (partwise): una parte per traccia, con i righi del pianoforte.
pub fn musicxml(p: &Project, tracks: &[u64], from: u64, to: u64) -> String {
    let parts = build_parts(p, tracks, from, to);
    let div = PPQ / 16; // divisioni per semiminima = 16
    let divisions = PPQ / div;
    let title = if p.score_settings.title.is_empty() { p.name.clone() } else { p.score_settings.title.clone() };
    let mut x = String::new();
    x += "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n<!DOCTYPE score-partwise PUBLIC \"-//Recordare//DTD MusicXML 3.1 Partwise//EN\" \"http://www.musicxml.org/dtds/partwise.dtd\">\n<score-partwise version=\"3.1\">\n";
    x += &format!("  <work><work-title>{}</work-title></work>\n", esc(&title));
    x += "  <identification>\n";
    if !p.score_settings.composer.is_empty() {
        x += &format!("    <creator type=\"composer\">{}</creator>\n", esc(&p.score_settings.composer));
    }
    if !p.score_settings.copyright.is_empty() {
        x += &format!("    <rights>{}</rights>\n", esc(&p.score_settings.copyright));
    }
    x += "    <encoding><software>Sonora</software></encoding>\n  </identification>\n  <part-list>\n";
    for (i, pt) in parts.iter().enumerate() {
        x += &format!("    <score-part id=\"P{}\"><part-name>{}</part-name></score-part>\n", i + 1, esc(&pt.name));
    }
    x += "  </part-list>\n";
    for (i, pt) in parts.iter().enumerate() {
        x += &format!("  <part id=\"P{}\">\n", i + 1);
        let nbars = pt.measures.first().map(|m| m.len()).unwrap_or(0);
        for b in 0..nbars {
            let m0 = &pt.measures[0][b];
            x += &format!("    <measure number=\"{}\">\n", b + 1);
            let changed = b == 0 || pt.measures[0][b - 1].sig != m0.sig || pt.measures[0][b - 1].fifths != m0.fifths;
            if changed {
                x += "      <attributes>\n";
                if b == 0 {
                    x += &format!("        <divisions>{divisions}</divisions>\n");
                }
                x += &format!("        <key><fifths>{}</fifths></key>\n", m0.fifths);
                x += &format!("        <time><beats>{}</beats><beat-type>{}</beat-type></time>\n", m0.sig.0, m0.sig.1);
                if b == 0 {
                    if pt.staves.len() > 1 {
                        x += &format!("        <staves>{}</staves>\n", pt.staves.len());
                    }
                    for (k, sd) in pt.staves.iter().enumerate() {
                        let (sign, line) = sd.clef.xml();
                        x += &format!("        <clef number=\"{}\"><sign>{sign}</sign><line>{line}</line></clef>\n", k + 1);
                    }
                    if pt.transpose != 0 {
                        x += &format!("        <transpose><chromatic>{}</chromatic></transpose>\n", -pt.transpose);
                    }
                }
                x += "      </attributes>\n";
            }
            for c in p.chords.iter().filter(|c| c.tick >= m0.start && c.tick < m0.start + m0.len) {
                if let Some(cs) = engine::model::parse_chord_spec(&c.name) {
                    let s = spell(60 + cs.root % 12, m0.fifths);
                    x += &format!("      <harmony><root><root-step>{}</root-step><root-alter>{}</root-alter></root><kind text=\"{}\">other</kind><offset>{}</offset></harmony>\n", ["C", "D", "E", "F", "G", "A", "B"][s.step.rem_euclid(7) as usize], s.alter, esc(&c.name), (c.tick - m0.start) / div);
                }
            }
            for (k, ms) in pt.measures.iter().enumerate() {
                let m = &ms[b];
                if k > 0 {
                    x += &format!("      <backup><duration>{}</duration></backup>\n", m.len / div);
                }
                let voice_count = m.voices.len();
                for (vi, v) in m.voices.iter().enumerate() {
                    // Ogni voce riparte dall'inizio della misura.
                    if vi > 0 {
                        x += &format!("      <backup><duration>{}</duration></backup>\n", m.len / div);
                    }
                    let voice_tag = if voice_count > 1 { format!("<voice>{}</voice>", v.index + 1) } else { String::new() };
                    for ev in &v.events {
                        let dur = ev.dur() / div;
                        if ev.is_rest() {
                            let whole = ev.base >= PPQ * 4 && v.events.len() == 1;
                            x += &format!("      <note>{}<duration>{}</duration>{}{}{}{}</note>\n", if whole { "<rest measure=\"yes\"/>" } else { "<rest/>" }, if whole { m.len / div } else { dur }, if whole { String::new() } else { format!("<type>{}</type>", xml_type(ev.base)) }, if ev.dotted { "<dot/>" } else { "" }, voice_tag, if pt.staves.len() > 1 { format!("<staff>{}</staff>", k + 1) } else { String::new() });
                            continue;
                        }
                        for (j, (s, show, pitch, _)) in ev.notes.iter().enumerate() {
                            x += "      <note>";
                            if j > 0 {
                                x += "<chord/>";
                            }
                            if pt.staves[k].clef == Clef::Perc {
                                let ds = drum_spell(*pitch);
                                x += &format!("<unpitched><display-step>{}</display-step><display-octave>{}</display-octave></unpitched>", ["C", "D", "E", "F", "G", "A", "B"][ds.step.rem_euclid(7) as usize], ds.step.div_euclid(7));
                            } else {
                                x += &format!("<pitch><step>{}</step>{}<octave>{}</octave></pitch>", ["C", "D", "E", "F", "G", "A", "B"][s.step.rem_euclid(7) as usize], if s.alter != 0 { format!("<alter>{}</alter>", s.alter) } else { String::new() }, s.step.div_euclid(7));
                            }
                            x += &format!("<duration>{dur}</duration>");
                            if ev.tie_stop {
                                x += "<tie type=\"stop\"/>";
                            }
                            if ev.tie_start {
                                x += "<tie type=\"start\"/>";
                            }
                            x += &voice_tag;
                            x += &format!("<type>{}</type>", xml_type(ev.base));
                            if ev.dotted {
                                x += "<dot/>";
                            }
                            if let Some(a) = show {
                                x += ["<accidental>flat</accidental>", "<accidental>natural</accidental>", "<accidental>sharp</accidental>"][(*a + 1) as usize];
                            }
                            if pt.staves[k].clef == Clef::Perc && s.x_head {
                                x += "<notehead>x</notehead>";
                            }
                            if pt.staves.len() > 1 {
                                x += &format!("<staff>{}</staff>", k + 1);
                            }
                            if ev.tie_start || ev.tie_stop {
                                x += "<notations>";
                                if ev.tie_stop {
                                    x += "<tied type=\"stop\"/>";
                                }
                                if ev.tie_start {
                                    x += "<tied type=\"start\"/>";
                                }
                                x += "</notations>";
                            }
                            x += "</note>\n";
                        }
                    }
                }
            }
            for st in p.score_texts.iter().filter(|s| s.is_lyric && s.tick >= m0.start && s.tick < m0.start + m0.len) {
                x += &format!("      <direction placement=\"below\"><direction-type><words>{}</words></direction-type><offset>{}</offset></direction>\n", esc(&st.text), (st.tick - m0.start) / div);
            }
            if b + 1 == nbars {
                x += "      <barline location=\"right\"><bar-style>light-heavy</bar-style></barline>\n";
            }
            x += "    </measure>\n";
        }
        x += "  </part>\n";
    }
    x += "</score-partwise>\n";
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grafia_e_armature() {
        // Fa diesis in Sol maggiore: nessuna alterazione da mostrare (è in armatura).
        assert_eq!(key_fifths(7, false), 1);
        let s = spell(66, 1);
        assert_eq!((s.step, s.alter), (4 * 7 + 3, 1));
        // Si bemolle in Fa maggiore.
        let s = spell(70, -1);
        assert_eq!((s.step, s.alter), (4 * 7 + 6, -1));
        // Do diesis in Do maggiore e Re bemolle in Fa maggiore.
        assert_eq!(spell(61, 0).alter, 1);
        assert_eq!(spell(61, -1).alter, -1);
        // Mi e Fa sono gradi vicini, Fa e Sol anche (non semitoni).
        assert_eq!(spell(65, 0).step - spell(64, 0).step, 1);
        assert_eq!(spell(67, 0).step - spell(65, 0).step, 1);
        assert_eq!(step_to_pitch(4 * 7 + 3, 1), 66);
        // La minore = Do maggiore.
        assert_eq!(key_fifths(9, true), 0);
    }

    #[test]
    fn scomposizione_dei_valori() {
        // Semiminima puntata al primo movimento.
        assert_eq!(decompose(0, PPQ * 3 / 2, PPQ * 4), vec![(0, PPQ, true)]);
        // Una nota da 5 ottavi: minima + croma legate.
        assert_eq!(decompose(0, PPQ * 5 / 2, PPQ * 4), vec![(0, PPQ * 2, false), (PPQ * 2, PPQ / 2, false)]);
        // Sincope: croma sul levare poi semiminima.
        let d = decompose(PPQ / 2, PPQ * 3 / 2, PPQ * 4);
        assert_eq!(d[0], (PPQ / 2, PPQ / 2, false));
    }

    #[test]
    fn misure_con_pause_e_legature() {
        let mut p = Project::default();
        let id = p.add_track(engine::InstrumentKind::Synth);
        let t = p.track_mut(id).unwrap();
        let notes = vec![engine::Note::new(72, PPQ, PPQ * 4, 100)];
        t.regions.push(engine::Region::new(9, "r", 0, PPQ * 8, notes));
        let parts = build_parts(&p, &[id], 0, PPQ * 8);
        let m = &parts[0].measures[0];
        assert_eq!(m.len(), 2);
        // Battuta 1: pausa da un quarto, poi la nota legata alla battuta 2.
        assert!(m[0].voices[0].events[0].is_rest());
        assert!(m[0].events().any(|e| e.tie_start));
        assert!(m[1].voices[0].events[0].tie_stop);
        let xml = musicxml(&p, &[id], 0, PPQ * 8);
        assert!(xml.contains("<tie type=\"start\"/>") && xml.contains("<step>C</step>"));
        assert_eq!(xml.matches("<measure ").count(), 2);
    }
}

#[cfg(test)]
mod svg_preview {
    /// `SONORA_SVG=percorso cargo test svg_demo` scrive la partitura del progetto dimostrativo.
    #[test]
    fn svg_demo() {
        let Ok(path) = std::env::var("SONORA_SVG") else { return };
        let mut p = engine::Project::demo();
        p.score_settings.title = "Demo".into();
        p.score_settings.composer = "Sonora".into();
        let tracks: Vec<u64> = p.tracks.iter().filter(|t| t.regions.iter().any(|r| !r.notes.is_empty())).map(|t| t.id).collect();
        let svg = super::score_svg(&p, &tracks, 0, p.ticks_per_bar() * 4, false);
        std::fs::write(&path, svg).unwrap();
        std::fs::write(format!("{path}.musicxml"), super::musicxml(&p, &tracks, 0, p.ticks_per_bar() * 4)).unwrap();
    }
}

#[cfg(test)]
mod svg_glyphs {
    use super::*;
    /// `SONORA_SVG2=percorso cargo test svg_simboli`: chiavi, armatura, alterazioni e simboli.
    #[test]
    fn svg_simboli() {
        let Ok(path) = std::env::var("SONORA_SVG2") else { return };
        use engine::{InstrumentKind, Note, Region, PPQ};
        let mut p = engine::Project::default();
        p.key_changes.push(engine::model::KeyChange { tick: 0, root: 2, minor: false });
        let mut ids = Vec::new();
        for (k, style) in [(0u8, 2u8), (1, 3), (2, 1)] {
            let id = p.add_track(InstrumentKind::Synth);
            let base = [72u8, 48, 60][k as usize];
            let notes = vec![Note::new(base, 0, PPQ, 90), Note::new(base + 1, PPQ, PPQ, 90), Note::new(base + 5, PPQ * 2, PPQ, 90), Note::new(base - 2, PPQ * 3, PPQ, 90), Note::new(base - 10, PPQ * 4, PPQ * 2, 90)];
            let t = p.track_mut(id).unwrap();
            t.params.staff_style = style;
            t.regions.push(Region::new(100 + k as u64, "r", 0, PPQ * 8, notes));
            ids.push(id);
        }
        p.staff_styles.push(engine::model::StaffStyleDef { clef: 2, name: "Alto".into(), ..Default::default() });
        let id = p.add_track(InstrumentKind::Synth);
        p.track_mut(id).unwrap().params.staff_style = 5;
        p.track_mut(id).unwrap().regions.push(Region::new(200, "r", 0, PPQ * 8, vec![Note::new(60, 0, PPQ * 4, 90)]));
        ids.push(id);
        for (i, s) in [engine::ScoreSymbol::Fermata, engine::ScoreSymbol::Segno, engine::ScoreSymbol::Coda, engine::ScoreSymbol::Mordent, engine::ScoreSymbol::Turn, engine::ScoreSymbol::Accent, engine::ScoreSymbol::Staccato, engine::ScoreSymbol::PedalUp].iter().enumerate() {
            p.score_marks.push(engine::model::ScoreMark { track: ids[0], tick: i as u64 * PPQ, symbol: *s, length: 0, dy: 0.0, staff: 0, var: 0 });
        }
        std::fs::write(&path, super::score_svg(&p, &ids, 0, PPQ * 8, false)).unwrap();
    }

    #[test]
    fn voci_separate_sullo_stesso_rigo() {
        let mut p = Project::default();
        let id = p.add_track(engine::InstrumentKind::Synth);
        let mut a = engine::Note::new(72, 0, PPQ * 4, 100);
        a.channel = 1; // voce 1
        let mut b = engine::Note::new(67, 0, PPQ * 4, 100);
        b.channel = 2; // voce 2
        p.track_mut(id).unwrap().regions.push(engine::Region::new(11, "r", 0, PPQ * 8, vec![a, b]));
        // Voce 2 solo nella seconda battuta: nella prima non deve comparire.
        let mut c = engine::Note::new(65, PPQ * 4, PPQ * 2, 100);
        c.channel = 2;
        p.track_mut(id).unwrap().regions[0].notes.push(c);
        let parts = build_parts(&p, &[id], 0, PPQ * 8);
        let m0 = &parts[0].measures[0][0];
        assert_eq!(m0.voices.len(), 2, "due voci sullo stesso rigo");
        assert_eq!((m0.voices[0].index, m0.voices[1].index), (0, 1));
        assert_eq!(m0.voices[0].events[0].notes[0].2, 72);
        assert_eq!(m0.voices[1].events[0].notes[0].2, 67);
        assert!(!m0.voices[0].events[0].is_rest() && !m0.voices[1].events[0].is_rest());
        // Nella seconda battuta la voce 1 ha solo pause (la nota e finita): resta la voce 2.
        let m1 = &parts[0].measures[0][1];
        assert_eq!(m1.voices.len(), 1);
        assert_eq!(m1.voices[0].index, 1);
        assert!(m1.voices[0].events.iter().any(|e| e.notes.iter().any(|n| n.2 == 65)));
        // Esportazione MusicXML: la seconda voce usa <voice>2</voice> e un <backup>.
        let xml = musicxml(&p, &[id], 0, PPQ * 8);
        assert!(xml.contains("<voice>1</voice>"));
        assert!(xml.contains("<voice>2</voice>"));
        assert!(xml.contains("<backup>"));
        // Disegno: due teste alla stessa x (stesso attacco) ma a due altezze diverse.
        let mut svg = Svg::default();
        let o = Opts { zoom: 1.0, wrap: None, lead_sheet: false, selected: &[], title: None, ink: INK, marks: &[], sel_marks: &[], logic: false };
        let lay = render(&p, &parts, &o, &mut svg);
        let h0 = lay.heads.iter().find(|(_, r)| r.index == 0).map(|h| h.0).expect("testa della voce 1");
        let h1 = lay.heads.iter().find(|(_, r)| r.index == 1).map(|h| h.0).expect("testa della voce 2");
        assert!((h0.0 - h1.0).abs() < 0.1, "le due voci attaccano insieme");
        assert!((h0.1 - h1.1).abs() > 1.0, "le due voci stanno su altezze diverse");
    }

    #[test]
    fn canale_zero_e_voce_uno() {
        // Canale 0 (predefinito) e canale 1 finiscono nella stessa voce 1; canale 3 = voce 3.
        let mut p = Project::default();
        let id = p.add_track(engine::InstrumentKind::Synth);
        let mut a = engine::Note::new(60, 0, PPQ, 90);
        a.channel = 0;
        let mut b = engine::Note::new(62, PPQ, PPQ, 90);
        b.channel = 1;
        let mut c = engine::Note::new(64, PPQ * 2, PPQ, 90);
        c.channel = 3;
        p.track_mut(id).unwrap().regions.push(engine::Region::new(12, "r", 0, PPQ * 4, vec![a, b, c]));
        let parts = build_parts(&p, &[id], 0, PPQ * 4);
        let m = &parts[0].measures[0][0];
        let ids: Vec<u8> = m.voices.iter().map(|v| v.index).collect();
        assert_eq!(ids, vec![0, 2], "canali 0 e 1 = voce 1; canale 3 = voce 3");
        assert_eq!(m.voices[0].events.iter().filter(|e| !e.is_rest()).count(), 2);
        assert_eq!(m.voices[1].events.iter().filter(|e| !e.is_rest()).count(), 1);
    }
}

#[cfg(test)]
mod column_tests {
    /// Bug 28/11: nella vista lineare chiave, armatura e metro non si sovrappongono a nessuno
    /// zoom; a zoom normale la colonna resta di 100 pt.
    #[test]
    fn chiave_armatura_e_metro_non_si_sovrappongono() {
        assert!((super::logic_column_width(0, 11.0) - 100.0).abs() < 1e-3);
        for zoom in [0.6f32, 1.0, 11.0 / 7.0, 2.0, 2.737] {
            let sp = 7.0 * zoom;
            for fifths in [0i8, 3, -7, 7] {
                let w = super::logic_column_width(fifths, sp);
                let left = 20.0;
                // Chiave di violino: da left + 0,5 sp, larga circa 3 sp.
                let clef_right = left + 0.5 * sp + 3.0 * sp;
                // Armatura: alterazioni con il bordo destro a left + 5,8 sp + i·1,1 sp (larghe ~1 sp).
                let n = fifths.unsigned_abs() as f32;
                let key_left = left + 5.8 * sp - 1.0 * sp;
                let key_right = if n > 0.0 { left + 5.8 * sp + (n - 1.0) * 1.1 * sp } else { clef_right };
                // Metro centrato a w − 1,55 sp, largo circa 2 sp.
                let time_left = w - 1.55 * sp - 1.0 * sp;
                assert!(clef_right < time_left, "zoom {zoom}: chiave {clef_right} sul metro {time_left}");
                if n > 0.0 {
                    assert!(clef_right <= key_left + 0.01, "zoom {zoom}: chiave sull'armatura");
                }
                assert!(key_right < time_left, "zoom {zoom}, {fifths}: armatura {key_right} sul metro {time_left}");
            }
        }
    }
}
