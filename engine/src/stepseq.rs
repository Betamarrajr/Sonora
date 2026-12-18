//! Modello dello Step Sequencer (regioni e celle motivo), come nel manuale di Logic Pro 12
//! («Use Step Sequencer», pp. 695–731): step, righe, motivo, modalità di modifica, riproduzione
//! (direzioni, frequenza step per motivo/riga/step, Salta, Legatura, Gate, Scarto, Ripetizione
//! nota con rampa/curva/distribuzione, Probabilità fissata alla modifica, Condizione, Swing,
//! Legato), lunghezza musicale e funzioni di modifica (ruota, cancella, casuale, incrementa).

use crate::mix::{AutoLane, AutoParam, AutoPoint, RowAutoType};
use crate::model::PPQ;

fn is_false(b: &bool) -> bool {
    !*b
}
fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}
fn is_zero_i8(v: &i8) -> bool {
    *v == 0
}
fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}
fn default_velocity() -> u8 {
    100
}
fn default_chance() -> u8 {
    100
}
fn default_gate_pct() -> u8 {
    75
}
fn default_step_count() -> u8 {
    16
}
fn default_true() -> bool {
    true
}
fn default_pattern_length() -> u8 {
    1
}
fn default_one() -> u8 {
    1
}
fn default_show_values() -> u8 {
    1
}
fn default_sort() -> u8 {
    3
}

/// Modalità di modifica (indici del selettore, ordine dei comandi da tastiera di Logic).
pub mod em {
    pub const VEL: u8 = 0;
    pub const GATE: u8 = 1;
    pub const TIE: u8 = 2;
    pub const NOTE: u8 = 3;
    pub const OCT: u8 = 4;
    pub const LOOP: u8 = 5;
    pub const REPEAT: u8 = 6;
    pub const CHANCE: u8 = 7;
    pub const OFFSET: u8 = 8;
    pub const RATE: u8 = 9;
    pub const SKIP: u8 = 10;
    /// Attivo/Non attivo (pulsante sinistro del selettore; nelle sotto-righe una modalità come le altre).
    pub const ONOFF: u8 = 11;
    /// Modalità valide per le righe di nota (le righe di automazione non hanno Gate, Nota,
    /// Ottava e Ripetizione nota).
    pub fn for_row(auto: bool) -> Vec<u8> {
        if auto { vec![ONOFF, VEL, TIE, LOOP, CHANCE, OFFSET, RATE, SKIP] } else { vec![ONOFF, VEL, GATE, TIE, NOTE, OCT, LOOP, REPEAT, CHANCE, OFFSET, RATE, SKIP] }
    }
    /// Modalità a due stati (clic = alterna).
    pub fn is_toggle(m: u8) -> bool {
        matches!(m, TIE | SKIP | ONOFF)
    }
}

/// Uno step in una riga del pattern.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Step {
    pub on: bool,
    #[serde(default = "default_velocity")]
    pub velocity: u8,
    #[serde(default = "default_gate_pct")]
    pub gate_pct: u8,
    #[serde(default, skip_serializing_if = "is_false")]
    pub tie: bool,
    /// Probabilità (1–100 %); 0 nei file vecchi vale 100.
    #[serde(default = "default_chance")]
    pub chance: u8,
    #[serde(default)]
    pub offset: i8,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub note_repeat: u8,
    #[serde(default, skip_serializing_if = "is_false")]
    pub skip: bool,
    #[serde(default)]
    pub octave: i8,
    #[serde(default)]
    pub transpose: i8,
    /// Frequenza step propria dello step (None = quella della riga o del motivo).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate: Option<StepRate>,
    /// Estrazione della Probabilità, fissata quando si modifica il valore (manuale p. 705:
    /// «The active state of the step is determined when you edit the Chance value»).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub chance_seed: u32,
    /// Condizione (Step inspector): 0 Sempre, 1 Ricorrenza, 2 Primo loop, 3 Ultimo loop.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub condition: u8,
    #[serde(default = "default_one")]
    pub rec_iter: u8,
    #[serde(default = "default_one")]
    pub rec_cycles: u8,
    /// Canale MIDI dello step (0 = quello della riga).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub channel: u8,
    /// Articolazione 0–255.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub articulation: u8,
    /// Ripetizione nota: rampa di velocity (−100…100 %), curva (−100…100 %), distribuzione
    /// (−100…100 %: positiva = divisioni più lunghe all'inizio, accelerando).
    #[serde(default, skip_serializing_if = "is_zero_i8")]
    pub vel_ramp: i8,
    #[serde(default, skip_serializing_if = "is_zero_i8")]
    pub vel_curve: i8,
    #[serde(default, skip_serializing_if = "is_zero_i8")]
    pub distribution: i8,
}

impl Default for Step {
    fn default() -> Self {
        Self {
            on: false,
            velocity: 100,
            gate_pct: 75,
            tie: false,
            chance: 100,
            offset: 0,
            note_repeat: 0,
            skip: false,
            octave: 0,
            transpose: 0,
            rate: None,
            chance_seed: 0,
            condition: 0,
            rec_iter: 1,
            rec_cycles: 1,
            channel: 0,
            articulation: 0,
            vel_ramp: 0,
            vel_curve: 0,
            distribution: 0,
        }
    }
}

/// Riga del pattern: una nota (o un elemento del kit, o un parametro di automazione) con i suoi step.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StepRow {
    pub pitch: u8,
    pub name: String,
    pub steps: Vec<Step>,
    #[serde(default = "default_step_count")]
    pub step_count: u8,
    #[serde(default, skip_serializing_if = "is_false")]
    pub muted: bool,
    #[serde(default)]
    pub loop_start: u8,
    #[serde(default)]
    pub loop_end: u8,
    /// Rotazione in riproduzione dei file vecchi (le rotazioni nuove spostano gli step).
    #[serde(default)]
    pub rotation: i8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub auto_rows: Vec<RowAutoType>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub solo: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate: Option<StepRate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<StepPlayMode>,
    #[serde(default)]
    pub octave: i8,
    /// Sotto-righe aperte (freccia della riga): una modalità di modifica ciascuna (`em`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub open: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subrows: Vec<u8>,
    /// Riga di automazione: parametro controllato (valore 0–127) e modalità Slide invece di Latch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto: Option<AutoParam>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub auto_slide: bool,
    /// Nome personalizzato (Row inspector ▸ Nome riga): sostituisce l'etichetta dell'assegnazione.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// Canale MIDI della riga (0 = quello del motivo).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub channel: u8,
    /// Elemento del kit della batteria elettronica (icona e colore; 0 = riga di nota normale).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub kit: u8,
    /// Colore personalizzato (Vista ▸ Mostra Colori righe).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
}

impl StepRow {
    pub fn new(pitch: u8, name: String, steps: u8) -> Self {
        Self {
            pitch,
            name,
            steps: (0..steps).map(|_| Step::default()).collect(),
            step_count: steps,
            muted: false,
            loop_start: 0,
            loop_end: steps,
            rotation: 0,
            auto_rows: Vec::new(),
            solo: false,
            rate: None,
            dir: None,
            octave: 0,
            open: false,
            subrows: Vec::new(),
            auto: None,
            auto_slide: false,
            label: String::new(),
            channel: 0,
            kit: 0,
            color: None,
        }
    }

    /// Numero di step della riga.
    pub fn len(&self, pat_len: u8) -> usize {
        (if self.step_count > 0 { self.step_count } else { pat_len } as usize).clamp(1, self.steps.len().max(1))
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// Intervallo del loop della riga (Inizio/fine loop).
    pub fn loop_range(&self, pat_len: u8) -> (usize, usize) {
        let n = self.len(pat_len);
        let (ls, le) = (self.loop_start as usize, self.loop_end as usize);
        if le > ls && le <= n { (ls, le) } else { (ls.min(n.saturating_sub(1)), n) }
    }

    /// Riga melodica: una riga di nota (non del kit) con step trasposti (manuale p. 705: l'intestazione diventa «Melodic»).
    pub fn is_melodic(&self) -> bool {
        self.auto.is_none() && self.kit == 0 && self.steps.iter().any(|s| s.transpose != 0 || s.octave != 0)
    }

    /// Riga usata: almeno uno step attivo.
    pub fn is_used(&self) -> bool {
        self.steps.iter().any(|s| s.on)
    }
}

/// Modalità di riproduzione del motivo o della riga.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StepPlayMode {
    #[default]
    Forward,
    Backward,
    PingPong,
    Random,
    Shuffle,
    Pendulum,
    Wander,
}

impl StepPlayMode {
    /// Ordine del menu di Logic 13 (popup_IT_stepsequencer_riga_direzione con i titoli: Avanti,
    /// Inverti, Ping pong, Pendolo, Vagare, Mescola, Casuale; nella 12.3 le voci erano senza titolo e
    /// le descrizioni AX avevano un altro ordine).
    pub const ALL: &'static [StepPlayMode] = &[
        StepPlayMode::Forward,
        StepPlayMode::Backward,
        StepPlayMode::PingPong,
        StepPlayMode::Pendulum,
        StepPlayMode::Wander,
        StepPlayMode::Shuffle,
        StepPlayMode::Random,
    ];
    pub fn label(&self) -> &'static str {
        match self {
            StepPlayMode::Forward => "Forward",
            StepPlayMode::Backward => "Reverse",
            StepPlayMode::PingPong => "Ping Pong",
            StepPlayMode::Random => "Random",
            StepPlayMode::Shuffle => "Shuffle",
            StepPlayMode::Pendulum => "Pendulum",
            StepPlayMode::Wander => "Wander",
        }
    }
}

/// Vecchia impostazione di vista (file vecchi).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StepEditMode {
    #[default]
    Normal,
    Compact,
}

/// Frequenza step (durata musicale dello step), tabella del manuale p. 703 e menu di Logic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum StepRate {
    #[default]
    Sixteenth,
    Eighth,
    Quarter,
    ThirtySecond,
    /// File vecchi: equivale a 8T.
    TwelfthTriplet,
    SixteenthTriplet,
    EighthTriplet,
    Four,
    Two,
    One,
    Half,
    SixtyFourth,
    T1,
    T2,
    T4,
    T32,
    T64,
    D1,
    D2,
    D4,
    D8,
    D16,
    D32,
    D64,
}

impl StepRate {
    /// Voci del menu nell'ordine di Logic (separatori prima di 1T e di 1P).
    pub const ALL: &'static [StepRate] = &[
        StepRate::Four,
        StepRate::Two,
        StepRate::One,
        StepRate::Half,
        StepRate::Quarter,
        StepRate::Eighth,
        StepRate::Sixteenth,
        StepRate::ThirtySecond,
        StepRate::SixtyFourth,
        StepRate::T1,
        StepRate::T2,
        StepRate::T4,
        StepRate::EighthTriplet,
        StepRate::SixteenthTriplet,
        StepRate::T32,
        StepRate::T64,
        StepRate::D1,
        StepRate::D2,
        StepRate::D4,
        StepRate::D8,
        StepRate::D16,
        StepRate::D32,
        StepRate::D64,
    ];
    /// Indici dopo i quali il menu ha un separatore.
    pub const SEPS: [usize; 2] = [9, 16];

    /// Voce del popup Risoluzione di Logic 13 («4 misure», «1/16», «Terzina da 1/8», «1/8 puntata»).
    pub fn menu_label(&self) -> String {
        let en = crate::lang::english();
        let frac = |d: u32| if d == 1 { "1/1".to_string() } else { format!("1/{d}") };
        match self {
            StepRate::Four => if en { "4 Bars".into() } else { "4 misure".into() },
            StepRate::Two => if en { "2 Bars".into() } else { "2 misure".into() },
            StepRate::One => if en { "1 Bar".into() } else { "1 misura".into() },
            StepRate::Half => frac(2),
            StepRate::Quarter => frac(4),
            StepRate::Eighth => frac(8),
            StepRate::Sixteenth => frac(16),
            StepRate::ThirtySecond => frac(32),
            StepRate::SixtyFourth => frac(64),
            StepRate::T1 | StepRate::T2 | StepRate::T4 | StepRate::EighthTriplet | StepRate::TwelfthTriplet | StepRate::SixteenthTriplet | StepRate::T32 | StepRate::T64 => {
                let d = match self {
                    StepRate::T1 => 1,
                    StepRate::T2 => 2,
                    StepRate::T4 => 4,
                    StepRate::SixteenthTriplet => 16,
                    StepRate::T32 => 32,
                    StepRate::T64 => 64,
                    _ => 8,
                };
                if en { format!("1/{d} Triplet") } else { format!("Terzina da {}", frac(d)) }
            }
            _ => {
                let d = match self {
                    StepRate::D1 => 1,
                    StepRate::D2 => 2,
                    StepRate::D4 => 4,
                    StepRate::D8 => 8,
                    StepRate::D16 => 16,
                    StepRate::D32 => 32,
                    _ => 64,
                };
                if en { format!("1/{d} Dotted") } else { format!("{} puntata", frac(d)) }
            }
        }
    }

    /// Etichetta di Logic («/16», «8T»; puntate «P» in italiano, «D» in inglese).
    pub fn label(&self) -> String {
        let dotted = if crate::lang::english() { "D" } else { "P" };
        match self {
            StepRate::Four => "4".into(),
            StepRate::Two => "2".into(),
            StepRate::One => "1".into(),
            StepRate::Half => "/2".into(),
            StepRate::Quarter => "/4".into(),
            StepRate::Eighth => "/8".into(),
            StepRate::Sixteenth => "/16".into(),
            StepRate::ThirtySecond => "/32".into(),
            StepRate::SixtyFourth => "/64".into(),
            StepRate::T1 => "1T".into(),
            StepRate::T2 => "2T".into(),
            StepRate::T4 => "4T".into(),
            StepRate::EighthTriplet | StepRate::TwelfthTriplet => "8T".into(),
            StepRate::SixteenthTriplet => "16T".into(),
            StepRate::T32 => "32T".into(),
            StepRate::T64 => "64T".into(),
            StepRate::D1 => format!("1{dotted}"),
            StepRate::D2 => format!("2{dotted}"),
            StepRate::D4 => format!("4{dotted}"),
            StepRate::D8 => format!("8{dotted}"),
            StepRate::D16 => format!("16{dotted}"),
            StepRate::D32 => format!("32{dotted}"),
            StepRate::D64 => format!("64{dotted}"),
        }
    }

    /// Durata in tick (PPQ 960: semibreve 3840).
    pub fn ticks(&self) -> u64 {
        let w = PPQ * 4;
        match self {
            StepRate::Four => w * 4,
            StepRate::Two => w * 2,
            StepRate::One => w,
            StepRate::Half => w / 2,
            StepRate::Quarter => w / 4,
            StepRate::Eighth => w / 8,
            StepRate::Sixteenth => w / 16,
            StepRate::ThirtySecond => w / 32,
            StepRate::SixtyFourth => w / 64,
            StepRate::T1 => w * 2 / 3,
            StepRate::T2 => w / 3,
            StepRate::T4 => w / 6,
            StepRate::EighthTriplet | StepRate::TwelfthTriplet => w / 12,
            StepRate::SixteenthTriplet => w / 24,
            StepRate::T32 => w / 48,
            StepRate::T64 => w / 96,
            StepRate::D1 => w * 3 / 2,
            StepRate::D2 => w * 3 / 4,
            StepRate::D4 => w * 3 / 8,
            StepRate::D8 => w * 3 / 16,
            StepRate::D16 => w * 3 / 32,
            StepRate::D32 => w * 3 / 64,
            StepRate::D64 => w * 3 / 128,
        }
    }

    /// Posizione nel menu.
    pub fn index(&self) -> usize {
        let s = if *self == StepRate::TwelfthTriplet { StepRate::EighthTriplet } else { *self };
        StepRate::ALL.iter().position(|r| *r == s).unwrap_or(6)
    }

    pub fn from_index(i: usize) -> StepRate {
        StepRate::ALL[i.min(StepRate::ALL.len() - 1)]
    }
}

/// Impostazioni del dialogo Rendi casuale (manuale p. 709): probabilità per Attivo/Non attivo,
/// Legatura e Salta; per le altre modalità Scarto (offset % del valore) o Intervallo.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Randomize {
    pub probability: u8,
    /// false = Scarto, true = Intervallo.
    pub range_mode: bool,
    pub offset: u8,
    pub lo: i32,
    pub hi: i32,
}

impl Default for Randomize {
    fn default() -> Self {
        Randomize { probability: 50, range_mode: true, offset: 50, lo: i32::MIN, hi: i32::MAX }
    }
}

/// Pattern completo dello Step Sequencer.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StepPattern {
    pub rows: Vec<StepRow>,
    #[serde(default = "default_step_count")]
    pub step_count: u8,
    #[serde(default)]
    pub step_rate: StepRate,
    #[serde(default)]
    pub play_mode: StepPlayMode,
    #[serde(default)]
    pub edit_mode: StepEditMode,
    #[serde(default = "default_pattern_length")]
    pub length_bars: u8,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Selettore della modalità di modifica: Attivo/Non attivo acceso (`onoff`) o la modalità del menu (`em`).
    #[serde(default = "default_true")]
    pub onoff: bool,
    #[serde(default)]
    pub edit_param: u8,
    /// Scala del motivo: sorgente (false = Non attiva, true = progetto), tonica e scala.
    #[serde(default)]
    pub key_source: bool,
    #[serde(default)]
    pub scale_root: u8,
    #[serde(default)]
    pub scale: u8,
    /// Swing (Pattern inspector): percentuale e valore di nota (true = 1/16, false = 1/8).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub swing: u8,
    #[serde(default = "default_true")]
    pub swing16: bool,
    /// Legato: un Gate del 100 % sfora di un tick nello step seguente.
    #[serde(default, skip_serializing_if = "is_false")]
    pub legato: bool,
    /// Canale MIDI del motivo (0 = quello della traccia).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub channel: u8,
    /// Tonalità del motivo: Nessuna trasposizione.
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_transpose: bool,
    /// Vista ▸ Mostra valori modalità di modifica: 0 solo durante la modifica, 1 sempre per le
    /// righe selezionate (default di Logic), 2 sempre per tutte le righe.
    #[serde(default = "default_show_values")]
    pub show_values: u8,
    /// Vista ▸ Imposta colore dello step: per regione (true) o per riga (default).
    #[serde(default, skip_serializing_if = "is_false")]
    pub step_color_region: bool,
    /// Vista ▸ Ordina righe: 0 per tipo, 1 tipo e nota, 2 tipo e nome, 3 tipo e sottotraccia
    /// (default); `sort_desc` = Decrescente.
    #[serde(default = "default_sort")]
    pub sort: u8,
    #[serde(default, skip_serializing_if = "is_false")]
    pub sort_desc: bool,
    /// Impostazioni dei dialoghi Rendi casuale per modalità di modifica.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub randomize: Vec<(u8, Randomize)>,
}

impl Default for StepPattern {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            step_count: 16,
            step_rate: StepRate::default(),
            play_mode: StepPlayMode::default(),
            edit_mode: StepEditMode::default(),
            length_bars: 1,
            name: String::new(),
            onoff: true,
            edit_param: 0,
            key_source: false,
            scale_root: 0,
            scale: 0,
            swing: 0,
            swing16: true,
            legato: false,
            channel: 0,
            no_transpose: false,
            show_values: 1,
            step_color_region: false,
            // Logic 13: «Per tipo e componente di percussioni GM» (spunta nel dump stepsequencer_Vista).
            sort: 4,
            sort_desc: false,
            randomize: Vec::new(),
        }
    }
}

/// Evento della linea temporale di una riga: step suonato, inizio, durata, giro del loop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepEvent {
    pub slot: usize,
    pub start: u64,
    pub dur: u64,
    pub pass: usize,
}

fn hash32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Lo step suona con la sua Probabilità? L'estrazione è fissata da `chance_seed`.
pub fn chance_plays(st: &Step) -> bool {
    let c = if st.chance == 0 { 100 } else { st.chance };
    c >= 100 || (hash32(st.chance_seed) % 100) < c as u32
}

impl StepPattern {
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Modalità di modifica corrente (`em`).
    pub fn mode(&self) -> u8 {
        if self.onoff { em::ONOFF } else { self.edit_param.min(em::SKIP) }
    }

    pub fn set_mode(&mut self, m: u8) {
        if m == em::ONOFF {
            self.onoff = true;
        } else {
            self.onoff = false;
            self.edit_param = m.min(em::SKIP);
        }
    }

    /// Durata dello step `s` della riga `r` (step → riga → motivo).
    pub fn step_ticks(&self, row: &StepRow, s: usize) -> u64 {
        row.steps.get(s).and_then(|st| st.rate).or(row.rate).unwrap_or(self.step_rate).ticks().max(1)
    }

    /// Ordine deterministico degli step in un giro (Avanti, Inverti, Ping pong, Pendolo).
    fn pass_order(mode: StepPlayMode, fwd: &[usize]) -> Vec<usize> {
        match mode {
            StepPlayMode::Backward => fwd.iter().rev().copied().collect(),
            // Ping pong: avanti e indietro ripetendo gli estremi (raddoppia la lunghezza, p. 702).
            StepPlayMode::PingPong => fwd.iter().copied().chain(fwd.iter().rev().copied()).collect(),
            // Pendolo: come Ping pong ma il primo e l'ultimo step non si ripetono (p. 719).
            StepPlayMode::Pendulum => {
                let mut v = fwd.to_vec();
                if fwd.len() > 2 {
                    v.extend(fwd[1..fwd.len() - 1].iter().rev());
                } else if fwd.len() == 2 {
                    v.truncate(2);
                }
                v
            }
            _ => fwd.to_vec(),
        }
    }

    /// Linea temporale di una riga fino a `len` tick: gli step Salta non occupano tempo.
    pub fn row_timeline(&self, row: &StepRow, len: u64, seed: u64) -> Vec<StepEvent> {
        use rand::{Rng, SeedableRng};
        let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
        let mut out = Vec::new();
        if row.steps.is_empty() {
            return out;
        }
        let n = row.len(self.step_count);
        let (ls, le) = row.loop_range(self.step_count);
        let idx = |slot: usize| (slot as i64 - row.rotation as i64).rem_euclid(n as i64) as usize;
        let fwd: Vec<usize> = (ls..le).collect();
        if fwd.is_empty() || fwd.iter().all(|&s| row.steps[idx(s)].skip) {
            return out;
        }
        let mode = row.dir.unwrap_or(self.play_mode);
        let order = Self::pass_order(mode, &fwd);
        let mut t = 0u64;
        let mut k = 0usize;
        let mut pass = 0usize;
        let mut shuffled = fwd.clone();
        let mut wpos = 0usize;
        let mut guard = 0usize;
        while t < len && guard < 1_000_000 {
            guard += 1;
            let (slot, last_of_pass) = match mode {
                StepPlayMode::Random => (fwd[rng.gen_range(0..fwd.len())], (k + 1) % fwd.len() == 0),
                StepPlayMode::Shuffle => {
                    if k % fwd.len() == 0 {
                        use rand::seq::SliceRandom;
                        shuffled.shuffle(&mut rng);
                    }
                    (shuffled[k % fwd.len()], (k + 1) % fwd.len() == 0)
                }
                StepPlayMode::Wander => {
                    if k > 0 {
                        let m = fwd.len();
                        wpos = if rng.gen_bool(0.5) { (wpos + 1) % m } else { (wpos + m - 1) % m };
                    }
                    (fwd[wpos], (k + 1) % fwd.len() == 0)
                }
                _ => (order[k % order.len()], (k + 1) % order.len() == 0),
            };
            let s = idx(slot);
            k += 1;
            if !row.steps[s].skip {
                let dur = self.step_ticks(row, s);
                out.push(StepEvent { slot: s, start: t, dur, pass });
                t += dur;
            }
            if last_of_pass {
                pass += 1;
            }
        }
        out
    }

    /// Lunghezza di un giro della riga (tick).
    pub fn row_pass_ticks(&self, row: &StepRow) -> u64 {
        let (ls, le) = row.loop_range(self.step_count);
        let n = row.len(self.step_count);
        let idx = |slot: usize| (slot as i64 - row.rotation as i64).rem_euclid(n as i64) as usize;
        let fwd: Vec<usize> = (ls..le).collect();
        let order = Self::pass_order(row.dir.unwrap_or(self.play_mode), &fwd);
        order.iter().map(|&s| idx(s)).filter(|&s| !row.steps[s].skip).map(|s| self.step_ticks(row, s)).sum()
    }

    /// Ritardo di Swing per un inizio (sugli ottavi o sedicesimi in levare).
    fn swing_delay(&self, start: u64) -> u64 {
        if self.swing == 0 {
            return 0;
        }
        let unit = if self.swing16 { PPQ / 4 } else { PPQ / 2 };
        if start % unit == 0 && (start / unit) % 2 == 1 { unit * self.swing as u64 / 200 } else { 0 }
    }

    fn row_playing(&self, row: &StepRow) -> bool {
        let any_solo = self.rows.iter().any(|r| r.solo);
        !row.muted && !row.steps.is_empty() && (!any_solo || row.solo)
    }

    /// Note del pattern ripetuto per `region_len` tick, come una regione Motivo di Logic.
    pub fn to_notes(&self, region_len: u64, seed: u64) -> Vec<crate::model::Note> {
        let mut notes = Vec::new();
        for (ri, row) in self.rows.iter().enumerate() {
            if !self.row_playing(row) || row.auto.is_some() {
                continue;
            }
            let evs = self.row_timeline(row, region_len, seed.wrapping_add(ri as u64 * 7919));
            let pass_len = self.row_pass_ticks(row).max(1);
            let passes = region_len.div_ceil(pass_len) as usize;
            let mut tied_from_prev = false;
            for (i, e) in evs.iter().enumerate() {
                let st = &row.steps[e.slot];
                let continuation = tied_from_prev;
                tied_from_prev = st.tie;
                if continuation || !st.on {
                    continue;
                }
                let cond_ok = match st.condition {
                    1 => e.pass % st.rec_cycles.max(1) as usize == (st.rec_iter.max(1) as usize - 1) % st.rec_cycles.max(1) as usize,
                    2 => e.pass == 0,
                    3 => e.pass + 1 >= passes,
                    _ => true,
                };
                if !cond_ok || !chance_plays(st) {
                    continue;
                }
                // Durata: legature (lo step dura anche gli step legati) e Gate dell'ultimo.
                let mut len = 0u64;
                let mut j = i;
                loop {
                    let sj = &row.steps[evs[j].slot];
                    if sj.tie && j + 1 < evs.len() {
                        len += evs[j].dur;
                        j += 1;
                    } else {
                        let mut g = evs[j].dur * sj.gate_pct.clamp(1, 100) as u64 / 100;
                        if self.legato && sj.gate_pct >= 100 {
                            g += 1;
                        }
                        len += g.max(1);
                        break;
                    }
                }
                let off = st.offset.clamp(-50, 50) as i64 * e.dur as i64 / 100;
                let start = (e.start as i64 + self.swing_delay(e.start) as i64 + off).max(0) as u64;
                if start >= region_len {
                    continue;
                }
                let pitch = (row.pitch as i16 + (st.octave as i16 + row.octave as i16) * 12 + st.transpose as i16).clamp(0, 127) as u8;
                let ch = if st.channel > 0 { st.channel } else if row.channel > 0 { row.channel } else { self.channel };
                let reps = st.note_repeat.clamp(1, 16) as usize;
                if reps <= 1 {
                    let mut n = crate::model::Note::new(pitch, start, len.min(region_len - start).max(1), st.velocity.max(1));
                    n.channel = ch;
                    n.art = st.articulation;
                    notes.push(n);
                    continue;
                }
                // Ripetizione nota: divisioni pesate dalla distribuzione, velocity con rampa e curva.
                let d = st.distribution.clamp(-100, 100) as f32 / 100.0;
                let w: Vec<f32> = (0..reps).map(|k| (1.0 + d * (1.0 - 2.0 * k as f32 / (reps - 1) as f32)).max(0.05)).collect();
                let tot: f32 = w.iter().sum();
                let mut acc = 0.0f32;
                let curve_exp = 2f32.powf(-(st.vel_curve.clamp(-100, 100) as f32) / 50.0);
                for k in 0..reps {
                    let s0 = start + (e.dur as f32 * acc / tot) as u64;
                    let sub = ((e.dur as f32 * w[k] / tot) as u64).max(1);
                    acc += w[k];
                    if s0 >= region_len {
                        break;
                    }
                    let x = (k as f32 / (reps - 1) as f32).powf(curve_exp);
                    let ramp = st.vel_ramp.clamp(-100, 100) as f32 / 100.0;
                    let v = (st.velocity as f32 * (1.0 + ramp * x)).round().clamp(1.0, 127.0) as u8;
                    let l = (sub * st.gate_pct.clamp(1, 100) as u64 / 100).max(1);
                    let mut n = crate::model::Note::new(pitch, s0, l.min(region_len - s0).max(1), v);
                    n.channel = ch;
                    n.art = st.articulation;
                    notes.push(n);
                }
            }
        }
        notes.sort_by_key(|n| (n.start, n.pitch));
        notes
    }

    /// Automazione delle righe di automazione (Latch: gradini; Slide: rampe tra gli step).
    pub fn to_automation(&self, region_len: u64) -> Vec<AutoLane> {
        let mut lanes: Vec<AutoLane> = Vec::new();
        for row in self.rows.iter().filter(|r| r.auto.is_some() && self.row_playing(r)) {
            let mut points = Vec::new();
            for e in self.row_timeline(row, region_len, 0) {
                let st = &row.steps[e.slot];
                if st.on && chance_plays(st) {
                    let mut pt = AutoPoint::new(e.start + self.swing_delay(e.start), st.velocity.min(127) as f32 / 127.0);
                    pt.step = !row.auto_slide;
                    points.push(pt);
                }
            }
            if let Some(p) = row.auto {
                lanes.push(AutoLane { param: p, points });
            }
        }
        lanes
    }

    /// Lunghezza musicale del pattern (p. 702): righe di lunghezze non divisibili fra loro
    /// allungano il motivo fino a quando ripartono insieme (minimo comune multiplo, massimo 64 battute).
    pub fn natural_length(&self) -> u64 {
        let cap = PPQ * 4 * 64;
        let mut l = 0u64;
        for row in self.rows.iter().filter(|r| !r.steps.is_empty()) {
            let p = self.row_pass_ticks(row);
            if p == 0 {
                continue;
            }
            l = if l == 0 { p } else { (l / gcd(l, p) * p).min(cap) };
        }
        if l == 0 { self.step_rate.ticks() * self.step_count as u64 } else { l }
    }

    // ---------------------------------------------------------------- valori delle modalità

    /// Intervallo dei valori di una modalità (riga di automazione: Velocity/Valore 0–127).
    pub fn mode_range(mode: u8, auto: bool) -> (i32, i32) {
        match mode {
            em::VEL => (if auto { 0 } else { 1 }, 127),
            em::GATE => (1, 100),
            em::NOTE => (-12, 12),
            em::OCT => (-2, 8),
            em::REPEAT => (1, 16),
            em::CHANCE => (1, 100),
            em::OFFSET => (-50, 50),
            em::RATE => (0, StepRate::ALL.len() as i32 - 1),
            _ => (0, 1),
        }
    }

    /// Ottava di partenza della riga (Do centrale 60 = C3, come in Logic).
    pub fn base_octave(row: &StepRow) -> i32 {
        (row.pitch as i32 + row.octave as i32 * 12) / 12 - 2
    }

    /// Valore dello step nella modalità (Ottava: ottava assoluta −2…8; Frequenza step: indice del menu).
    pub fn value(&self, row: &StepRow, s: usize, mode: u8) -> i32 {
        let Some(st) = row.steps.get(s) else { return 0 };
        match mode {
            em::ONOFF => st.on as i32,
            em::VEL => st.velocity as i32,
            em::GATE => st.gate_pct as i32,
            em::TIE => st.tie as i32,
            em::NOTE => st.transpose as i32,
            em::OCT => Self::base_octave(row) + st.octave as i32,
            em::REPEAT => st.note_repeat.max(1) as i32,
            em::CHANCE => (if st.chance == 0 { 100 } else { st.chance }) as i32,
            em::OFFSET => st.offset as i32,
            em::RATE => st.rate.or(row.rate).unwrap_or(self.step_rate).index() as i32,
            em::SKIP => st.skip as i32,
            em::LOOP => {
                let (ls, le) = row.loop_range(self.step_count);
                (s >= ls && s < le) as i32
            }
            _ => 0,
        }
    }

    /// Imposta il valore (limitato all'intervallo) e accende lo step per le modalità di valore.
    pub fn set_value(&mut self, r: usize, s: usize, mode: u8, v: i32) {
        let auto = self.rows.get(r).is_some_and(|x| x.auto.is_some());
        let (lo, hi) = Self::mode_range(mode, auto);
        let v = v.clamp(lo, hi);
        let base = self.rows.get(r).map(Self::base_octave).unwrap_or(3);
        let Some(row) = self.rows.get_mut(r) else { return };
        let Some(st) = row.steps.get_mut(s) else { return };
        match mode {
            em::ONOFF => st.on = v != 0,
            em::VEL => st.velocity = v as u8,
            em::GATE => st.gate_pct = v as u8,
            em::TIE => st.tie = v != 0,
            em::NOTE => st.transpose = v as i8,
            em::OCT => st.octave = (v - base).clamp(-10, 10) as i8,
            em::REPEAT => st.note_repeat = v as u8,
            em::CHANCE => {
                if st.chance != v as u8 {
                    st.chance = v as u8;
                    st.chance_seed = hash32(st.chance_seed ^ 0x9e37_79b9 ^ (s as u32).wrapping_mul(2654435761) ^ (v as u32) << 8).max(1);
                }
            }
            em::OFFSET => st.offset = v as i8,
            em::RATE => st.rate = Some(StepRate::from_index(v as usize)),
            em::SKIP => st.skip = v != 0,
            _ => {}
        }
    }

    /// Valore di default di una modalità (Cancella; per la frequenza step: quella della riga).
    pub fn reset_value(&mut self, r: usize, s: usize, mode: u8) {
        let d = Step::default();
        let Some(st) = self.rows.get_mut(r).and_then(|x| x.steps.get_mut(s)) else { return };
        match mode {
            em::ONOFF => st.on = false,
            em::VEL => st.velocity = d.velocity,
            em::GATE => st.gate_pct = d.gate_pct,
            em::TIE => st.tie = false,
            em::NOTE => st.transpose = 0,
            em::OCT => st.octave = 0,
            em::REPEAT => st.note_repeat = 0,
            em::CHANCE => {
                st.chance = 100;
                st.chance_seed = 0;
            }
            em::OFFSET => st.offset = 0,
            em::RATE => st.rate = None,
            em::SKIP => st.skip = false,
            _ => {}
        }
    }

    /// La riga ha valori diversi dal default nella modalità (pulsante Cancella attivo).
    pub fn row_has_values(&self, r: usize, mode: u8) -> bool {
        let Some(row) = self.rows.get(r) else { return false };
        if mode == em::LOOP {
            let n = row.len(self.step_count);
            return row.loop_range(self.step_count) != (0, n);
        }
        let mut probe = self.clone();
        (0..row.steps.len()).any(|s| {
            let before = probe.value(row, s, mode);
            probe.reset_value(r, s, mode);
            let after = probe.value(&probe.rows[r], s, mode);
            before != after
        })
    }

    /// Cancella i valori della modalità nella riga (Loop: loop intero).
    pub fn clear_row_mode(&mut self, r: usize, mode: u8) {
        if mode == em::LOOP {
            if let Some(row) = self.rows.get_mut(r) {
                row.loop_start = 0;
                row.loop_end = row.len(self.step_count) as u8;
            }
            return;
        }
        let n = self.rows.get(r).map(|x| x.steps.len()).unwrap_or(0);
        for s in 0..n {
            self.reset_value(r, s, mode);
        }
    }

    /// Cancella step: tutti i valori dello step tornano al default (p. 721).
    pub fn clear_step(&mut self, r: usize, s: usize) {
        if let Some(st) = self.rows.get_mut(r).and_then(|x| x.steps.get_mut(s)) {
            *st = Step::default();
        }
    }

    /// Cancella riga: tutti gli step della riga al default.
    pub fn clear_row(&mut self, r: usize) {
        if let Some(row) = self.rows.get_mut(r) {
            row.steps.iter_mut().for_each(|s| *s = Step::default());
        }
    }

    /// Cancella motivo.
    pub fn clear_pattern(&mut self) {
        self.rows.iter_mut().flat_map(|r| r.steps.iter_mut()).for_each(|s| *s = Step::default());
    }

    /// Accende o spegne uno step; con Mono attivo spegne gli altri step di nota nella stessa posizione (p. 700).
    pub fn set_on(&mut self, r: usize, s: usize, on: bool, mono: bool) {
        if on && mono && self.rows.get(r).is_some_and(|x| x.auto.is_none()) {
            for (k, row) in self.rows.iter_mut().enumerate() {
                if k != r && row.auto.is_none() {
                    if let Some(st) = row.steps.get_mut(s) {
                        st.on = false;
                    }
                }
            }
        }
        if let Some(st) = self.rows.get_mut(r).and_then(|x| x.steps.get_mut(s)) {
            st.on = on;
        }
    }

    /// Incrementa (+) o riduce (−) i valori della riga (p. 720): Attivo/Non attivo accende o spegne
    /// tutti gli step, Legatura lega tutti gli step tranne l'ultimo o li slega.
    pub fn step_values(&mut self, r: usize, mode: u8, delta: i32) {
        let Some(row) = self.rows.get(r) else { return };
        let n = row.len(self.step_count);
        match mode {
            em::ONOFF => {
                for s in 0..n {
                    self.rows[r].steps[s].on = delta > 0;
                }
            }
            em::TIE => {
                for s in 0..n {
                    self.rows[r].steps[s].tie = delta > 0 && s + 1 < n;
                }
            }
            em::SKIP => {
                for s in 0..n {
                    self.rows[r].steps[s].skip = delta > 0;
                }
            }
            em::LOOP => {
                let (ls, le) = self.rows[r].loop_range(self.step_count);
                let le = (le as i32 + delta).clamp(ls as i32 + 1, n as i32);
                self.rows[r].loop_end = le as u8;
            }
            _ => {
                for s in 0..n {
                    let v = self.value(&self.rows[r], s, mode);
                    self.set_value(r, s, mode, v + delta);
                }
            }
        }
    }

    /// Ruota la riga di `by` step (positivo = a destra, in senso orario): con `mode` ruota solo i
    /// valori di quella modalità (sotto-riga), altrimenti gli step interi con tutti i valori.
    pub fn rotate(&mut self, r: usize, by: i32, mode: Option<u8>) {
        let Some(row) = self.rows.get(r) else { return };
        let n = row.len(self.step_count);
        if n == 0 {
            return;
        }
        let k = by.rem_euclid(n as i32) as usize;
        match mode {
            None | Some(em::LOOP) => self.rows[r].steps[..n].rotate_right(k),
            Some(m) => {
                let vals: Vec<i32> = (0..n).map(|s| self.value(&self.rows[r], s, m)).collect();
                let rates: Vec<Option<StepRate>> = self.rows[r].steps[..n].iter().map(|s| s.rate).collect();
                for s in 0..n {
                    let from = (s + n - k) % n;
                    if m == em::RATE {
                        self.rows[r].steps[s].rate = rates[from];
                    } else {
                        self.set_value(r, s, m, vals[from]);
                    }
                }
            }
        }
    }

    /// Rampa (⌥⇧ trascinamento): valori in progressione lineare fra lo step `a` e lo step `b`.
    pub fn ramp(&mut self, r: usize, a: usize, b: usize, mode: u8) {
        let Some(row) = self.rows.get(r) else { return };
        let (va, vb) = (self.value(row, a, mode), self.value(row, b, mode));
        let (lo, hi) = (a.min(b), a.max(b));
        if hi == lo {
            return;
        }
        for s in lo..=hi {
            let t = (s - a.min(b)) as f32 / (hi - lo) as f32;
            let (v0, v1) = if a <= b { (va, vb) } else { (vb, va) };
            let v = (v0 as f32 + (v1 - v0) as f32 * t).round() as i32;
            self.set_value(r, s, mode, v);
        }
    }

    /// Lega gli step da `a` a `b` (⌘⌥ trascinamento): tutti legati al seguente tranne l'ultimo.
    pub fn tie_range(&mut self, r: usize, a: usize, b: usize) {
        let (lo, hi) = (a.min(b), a.max(b));
        if let Some(row) = self.rows.get_mut(r) {
            for s in lo..=hi.min(row.steps.len().saturating_sub(1)) {
                row.steps[s].tie = s < hi;
            }
        }
    }

    /// Valori casuali della modalità nella riga (manuale p. 708–709).
    pub fn randomize_row(&mut self, r: usize, mode: u8, set: &Randomize, mono: bool, rng: &mut impl rand::Rng) {
        let Some(row) = self.rows.get(r) else { return };
        let n = row.len(self.step_count);
        let auto = row.auto.is_some();
        match mode {
            em::ONOFF | em::TIE | em::SKIP => {
                for s in 0..n {
                    let on = rng.gen_range(0..100) < set.probability as u32;
                    match mode {
                        em::ONOFF => {
                            if on {
                                self.set_on(r, s, true, mono);
                            } else {
                                self.rows[r].steps[s].on = false;
                            }
                        }
                        em::TIE => self.rows[r].steps[s].tie = on && s + 1 < n,
                        _ => self.rows[r].steps[s].skip = on,
                    }
                }
            }
            em::LOOP => {
                let a = rng.gen_range(0..n);
                let b = rng.gen_range(a + 1..=n);
                self.rows[r].loop_start = a as u8;
                self.rows[r].loop_end = b as u8;
            }
            _ => {
                let (lo0, hi0) = Self::mode_range(mode, auto);
                let (lo, hi) = (set.lo.max(lo0), set.hi.min(hi0).max(set.lo.max(lo0)));
                for s in 0..n {
                    let v = if set.range_mode {
                        rng.gen_range(lo..=hi)
                    } else {
                        let cur = self.value(&self.rows[r], s, mode);
                        let span = (cur.abs().max(1) as f32 * set.offset as f32 / 100.0).round() as i32;
                        cur + rng.gen_range(-span..=span)
                    };
                    self.set_value(r, s, mode, v);
                }
            }
        }
    }

    /// Impostazioni del dialogo Rendi casuale della modalità.
    pub fn randomize_settings(&self, mode: u8) -> Randomize {
        self.randomize.iter().find(|(m, _)| *m == mode).map(|x| x.1).unwrap_or_default()
    }

    pub fn set_randomize_settings(&mut self, mode: u8, s: Randomize) {
        match self.randomize.iter_mut().find(|(m, _)| *m == mode) {
            Some(x) => x.1 = s,
            None => self.randomize.push((mode, s)),
        }
    }

    /// Lunghezza del motivo (p. 703): gli step aggiunti duplicano il motivo esistente.
    pub fn set_length(&mut self, n: u8) {
        let n = n.clamp(1, 64);
        let old = self.step_count.max(1);
        for r in self.rows.iter_mut() {
            let src_n = (r.len(old)).max(1);
            let src: Vec<Step> = r.steps[..src_n.min(r.steps.len())].to_vec();
            if r.steps.len() < n as usize {
                r.steps.resize(n as usize, Step::default());
            }
            if n > old && !src.is_empty() {
                for s in old as usize..n as usize {
                    r.steps[s] = src[s % src.len()].clone();
                }
            }
            if r.loop_end == 0 || r.loop_end == r.step_count || r.loop_end > n {
                r.loop_end = n;
            }
            r.loop_start = r.loop_start.min(n - 1);
            r.step_count = n;
        }
        self.step_count = n;
    }

    /// Sposta l'inizio o la fine del loop di tutte le righe (Pattern inspector).
    pub fn set_pattern_loop(&mut self, start: u8, end: u8) {
        let n = self.step_count;
        for r in self.rows.iter_mut() {
            r.loop_start = start.min(n.saturating_sub(1));
            r.loop_end = end.clamp(r.loop_start + 1, n);
        }
    }

    /// Loop (modalità Inizio/fine loop): clic su uno step = sposta l'estremo più vicino (p. 705).
    pub fn loop_click(&mut self, r: usize, s: usize) {
        let n = self.step_count;
        let Some(row) = self.rows.get_mut(r) else { return };
        let (ls, le) = row.loop_range(n);
        let to_start = (s as i32 - ls as i32).abs();
        let to_end = (s as i32 - (le as i32 - 1)).abs();
        if to_start <= to_end && s < le {
            row.loop_start = s as u8;
        } else {
            row.loop_end = (s as u8 + 1).max(ls as u8 + 1);
        }
        if row.loop_end == 0 {
            row.loop_end = row.len(n) as u8;
        }
    }

    /// Ordina le righe (Vista ▸ Ordina righe): tipo (note, melodiche, automazione), poi nota o nome
    /// o ordine del kit; decrescente al contrario.
    pub fn sort_rows(&mut self) {
        let kind = |r: &StepRow| if r.auto.is_some() { 2 } else if r.is_melodic() { 1 } else { 0 };
        let sort = self.sort;
        let desc = self.sort_desc;
        self.rows.sort_by(|a, b| {
            let o = kind(a).cmp(&kind(b));
            let o = o.then(match sort {
                1 => a.pitch.cmp(&b.pitch),
                2 => a.display_name().to_lowercase().cmp(&b.display_name().to_lowercase()),
                3 => (a.kit == 0).cmp(&(b.kit == 0)).then(a.pitch.cmp(&b.pitch)),
                4 => gm_component(a.pitch).cmp(&gm_component(b.pitch)).then(a.pitch.cmp(&b.pitch)),
                _ => std::cmp::Ordering::Equal,
            });
            if desc { o.reverse() } else { o }
        });
    }

    /// Trasponi (Funzioni ▸ Trasponi): righe di nota fisse spostate di `d` semitoni.
    pub fn transpose(&mut self, d: i32) {
        for r in self.rows.iter_mut().filter(|r| r.auto.is_none() && r.kit == 0) {
            r.pitch = (r.pitch as i32 + d).clamp(0, 127) as u8;
        }
    }

    /// Il motivo ha righe di nota trasponibili (Trasponi attivo: niente righe del kit).
    pub fn can_transpose(&self) -> bool {
        self.rows.iter().any(|r| r.auto.is_none() && r.kit == 0)
    }

    /// Duplica la riga con l'assegnazione successiva (nota seguente non usata).
    pub fn duplicate_row(&mut self, r: usize) {
        let Some(mut row) = self.rows.get(r).cloned() else { return };
        if row.auto.is_none() {
            let used: Vec<u8> = self.rows.iter().filter(|x| x.auto.is_none()).map(|x| x.pitch).collect();
            let mut p = row.pitch;
            for _ in 0..127 {
                p = (p + 1) % 128;
                if !used.contains(&p) {
                    break;
                }
            }
            row.pitch = p;
            if row.kit == 0 {
                row.name = note_name(p);
            }
            row.label.clear();
        }
        self.rows.insert(r + 1, row);
    }

    /// Elimina le righe senza step attivi.
    pub fn delete_unused_rows(&mut self) {
        self.rows.retain(|r| r.is_used());
    }

    /// Incolla riga (p. 722): fra righe di nota fisse Nota e Ottava non si copiano; da una riga
    /// melodica si conservano.
    pub fn paste_row(&mut self, r: usize, src: &StepRow) {
        let Some(dst) = self.rows.get_mut(r) else { return };
        let keep_pitch = !src.is_melodic();
        let mut steps = src.steps.clone();
        if keep_pitch {
            for (k, s) in steps.iter_mut().enumerate() {
                let old = dst.steps.get(k);
                s.transpose = old.map(|o| o.transpose).unwrap_or(0);
                s.octave = old.map(|o| o.octave).unwrap_or(0);
            }
        }
        steps.resize(dst.steps.len().max(steps.len()), Step::default());
        dst.steps = steps;
    }

    /// Incolla impostazioni riga: frequenza, direzione, loop, canale, automazione, colore.
    pub fn paste_row_settings(&mut self, r: usize, src: &StepRow) {
        let Some(dst) = self.rows.get_mut(r) else { return };
        dst.rate = src.rate;
        dst.dir = src.dir;
        dst.loop_start = src.loop_start;
        dst.loop_end = src.loop_end;
        dst.channel = src.channel;
        dst.auto_slide = src.auto_slide;
        dst.subrows = src.subrows.clone();
        dst.color = src.color;
    }

    /// Incolla step (p. 720): tutti i valori; se la frequenza dello step non era stata cambiata
    /// lo step incollato prende quella dello step che sostituisce.
    pub fn paste_step(&mut self, r: usize, s: usize, src: &Step) {
        if let Some(st) = self.rows.get_mut(r).and_then(|x| x.steps.get_mut(s)) {
            let rate = st.rate;
            *st = src.clone();
            if src.rate.is_none() {
                st.rate = rate;
            }
        }
    }

    /// Ripeti step: copia lo step nel successivo.
    pub fn repeat_step(&mut self, r: usize, s: usize) {
        let Some(row) = self.rows.get_mut(r) else { return };
        if s + 1 < row.steps.len() {
            row.steps[s + 1] = row.steps[s].clone();
        }
    }

    /// Registrazione dal vivo (p. 713): una nota ricevuta a `rel_tick` dall'inizio del motivo accende
    /// lo step più vicino della riga; `vel` se Velocity è attivo, Scarto se Quantizza è spento,
    /// Gate/Legatura dalla durata se Lunghezza nota è attivo.
    pub fn live_record(&mut self, r: usize, rel_tick: u64, vel: Option<u8>, quantize: bool, len_ticks: Option<u64>, mono: bool) -> Option<usize> {
        let row = self.rows.get(r)?;
        let n = row.len(self.step_count);
        let st_ticks = self.step_ticks(row, 0);
        let pass = (st_ticks * n as u64).max(1);
        let t = rel_tick % pass;
        let s = (((t + st_ticks / 2) / st_ticks) as usize) % n;
        self.set_on(r, s, true, mono);
        let st = &mut self.rows[r].steps[s];
        if let Some(v) = vel {
            st.velocity = v.max(1);
        }
        if !quantize {
            let nearest = s as i64 * st_ticks as i64;
            let mut d = t as i64 - nearest;
            if d > pass as i64 / 2 {
                d -= pass as i64;
            }
            st.offset = (d * 100 / st_ticks as i64).clamp(-50, 50) as i8;
        } else {
            st.offset = 0;
        }
        if let Some(l) = len_ticks {
            if l > st_ticks {
                st.tie = true;
                let rest = l - st_ticks;
                if s + 1 < self.rows[r].steps.len() {
                    self.rows[r].steps[s + 1].gate_pct = ((rest * 100 / st_ticks).clamp(1, 100)) as u8;
                }
            } else {
                st.gate_pct = ((l * 100 / st_ticks).clamp(1, 100)) as u8;
                st.tie = false;
            }
        }
        Some(s)
    }

    /// Riga di nota con l'altezza indicata (per Apprendi, registrazione dal vivo e step).
    pub fn row_for_pitch(&self, pitch: u8) -> Option<usize> {
        self.rows.iter().position(|r| r.auto.is_none() && r.pitch == pitch)
    }

    /// Aggiunge una riga di nota (Apprendi (aggiungi)) se non esiste; restituisce l'indice.
    pub fn learn_add(&mut self, pitch: u8, name: String) -> usize {
        if let Some(r) = self.row_for_pitch(pitch) {
            return r;
        }
        let mut row = StepRow::new(pitch, name, self.step_count);
        row.loop_end = self.step_count;
        self.rows.push(row);
        self.rows.len() - 1
    }

    /// Apprendi (assegna): la riga selezionata prende la nota, se nessun'altra riga la usa.
    pub fn learn_assign(&mut self, r: usize, pitch: u8, name: String) -> bool {
        if self.row_for_pitch(pitch).is_some() {
            return false;
        }
        match self.rows.get_mut(r) {
            Some(row) if row.auto.is_none() => {
                row.pitch = pitch;
                row.name = name;
                true
            }
            _ => false,
        }
    }

    // --- compatibilità con le API di prima ---------------------------------------------------

    pub fn randomize_velocities(&mut self) {
        let mut rng = rand::thread_rng();
        let set = Randomize { lo: 60, hi: 127, ..Default::default() };
        for r in 0..self.rows.len() {
            self.randomize_row(r, em::VEL, &set, false, &mut rng);
        }
    }

    pub fn randomize_steps(&mut self) {
        let mut rng = rand::thread_rng();
        let set = Randomize { probability: 35, ..Default::default() };
        for r in 0..self.rows.len() {
            self.randomize_row(r, em::ONOFF, &set, false, &mut rng);
        }
    }

    pub fn rotate_row(&mut self, row_idx: usize, amount: i8) {
        self.rotate(row_idx, amount as i32, None);
    }

    pub fn set_row_loop(&mut self, row_idx: usize, start: u8, end: u8) {
        if let Some(row) = self.rows.get_mut(row_idx) {
            row.loop_start = start;
            row.loop_end = end;
        }
    }
}

impl StepRow {
    /// Nome mostrato nell'intestazione: nome personalizzato, «Melodico» o l'assegnazione.
    pub fn display_name(&self) -> String {
        if !self.label.is_empty() {
            self.label.clone()
        } else if self.is_melodic() {
            crate::lang::tx("Melodico", "Melodic").to_string()
        } else {
            self.name.clone()
        }
    }
}

/// Nome della nota come in Logic (Do centrale 60 = C3).
pub fn note_name(pitch: u8) -> String {
    const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", NAMES[pitch as usize % 12], pitch as i32 / 12 - 2)
}

/// Elementi del kit della batteria elettronica (motivo nuovo su una traccia batteria): nome,
/// nota (General MIDI) e tipo dell'icona. Nomi e ordine dal dump AX del PNG
/// stepsequencer_motivo_libreria (righe Kick 1 … Perc 4); le note sono un'ipotesi.
/// Componente di percussioni GM di una nota (Logic 13, «Per tipo e componente di percussioni GM»):
/// 0 cassa, 1 rullante e battiti di mani, 2 tom, 3 hi-hat, 4 piatti, 5 altre percussioni.
pub fn gm_component(pitch: u8) -> u8 {
    match pitch {
        35 | 36 => 0,
        37..=40 => 1,
        41 | 43 | 45 | 47 | 48 | 50 => 2,
        42 | 44 | 46 => 3,
        49 | 51 | 52 | 53 | 55 | 57 | 59 => 4,
        _ => 5,
    }
}

pub const KIT_ROWS: [(&str, u8, u8); 23] = [
    ("Kick 1", 36, 1),
    ("Kick 2", 35, 1),
    ("Snare 1", 38, 2),
    ("Snare 2", 40, 2),
    ("Snare 3", 31, 2),
    ("Rim 1", 37, 3),
    ("Rim 2", 33, 3),
    ("Clap 1", 39, 4),
    ("Clap 2", 34, 4),
    ("Snap", 32, 4),
    ("Hi-Hat 1", 42, 5),
    ("Hi-Hat 2", 44, 5),
    ("Hi-Hat Open", 46, 6),
    ("Cymbal 1", 49, 7),
    ("Cymbal 2", 51, 8),
    ("Tom Low", 41, 9),
    ("Tom Mid", 45, 10),
    ("Conga", 63, 11),
    ("Shaker", 70, 12),
    ("Perc 1", 56, 13),
    ("Perc 2", 75, 14),
    ("Perc 3", 61, 15),
    ("Perc 4", 64, 11),
];

/// Motivo nuovo di una traccia batteria: una riga per elemento del kit.
pub fn kit_pattern() -> StepPattern {
    let mut p = StepPattern::default();
    for (name, pitch, kit) in KIT_ROWS {
        let mut r = StepRow::new(pitch, name.into(), 16);
        r.kit = kit;
        p.rows.push(r);
    }
    p
}
