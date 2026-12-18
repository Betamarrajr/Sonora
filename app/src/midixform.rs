use engine::{Note, PPQ};
use rand::Rng;
/// Velocity fissa: imposta tutte le note alla velocity indicata.
pub fn fixed_velocity(notes: &mut [Note], sel: &[usize], value: u8) {
    for &i in sel {
        if let Some(n) = notes.get_mut(i) {
            n.velocity = value.clamp(1, 127);
        }
    }
}

/// Tono casuale: ogni nota riceve un pitch casuale nell'intervallo.
pub fn random_pitch(notes: &mut [Note], sel: &[usize], lo: u8, hi: u8) {
    let mut rng = rand::thread_rng();
    let (lo, hi) = (lo.min(hi), lo.max(hi));
    for &i in sel {
        if let Some(n) = notes.get_mut(i) {
            n.pitch = rng.gen_range(lo..=hi);
        }
    }
}

/// Velocity casuale: ogni nota riceve una velocity casuale nell'intervallo.
pub fn random_velocity(notes: &mut [Note], sel: &[usize], lo: u8, hi: u8) {
    let mut rng = rand::thread_rng();
    let (lo, hi) = (lo.max(1).min(hi.max(1)), lo.max(hi).min(127));
    for &i in sel {
        if let Some(n) = notes.get_mut(i) {
            n.velocity = rng.gen_range(lo..=hi);
        }
    }
}

/// Tono, velocity, lunghezza casuali.
pub fn random_all(notes: &mut [Note], sel: &[usize], pitch_lo: u8, pitch_hi: u8, vel_lo: u8, vel_hi: u8, len_lo: u64, len_hi: u64) {
    let mut rng = rand::thread_rng();
    let (plo, phi) = (pitch_lo.min(pitch_hi), pitch_lo.max(pitch_hi));
    let (vlo, vhi) = (vel_lo.max(1).min(vel_hi.max(1)), vel_lo.max(vel_hi).min(127));
    let (llo, lhi) = (len_lo.min(len_hi).max(1), len_lo.max(len_hi));
    for &i in sel {
        if let Some(n) = notes.get_mut(i) {
            n.pitch = rng.gen_range(plo..=phi);
            n.velocity = rng.gen_range(vlo..=vhi);
            n.length = rng.gen_range(llo..=lhi);
        }
    }
}

/// Crescendo: la velocity va linearmente dal valore iniziale a quello finale,
/// ordinando le note per posizione.
pub fn crescendo(notes: &mut [Note], sel: &[usize], vel_start: u8, vel_end: u8) {
    if sel.is_empty() { return; }
    let mut sorted: Vec<usize> = sel.to_vec();
    sorted.sort_by_key(|&i| notes.get(i).map(|n| n.start).unwrap_or(0));
    let count = sorted.len();
    for (k, &i) in sorted.iter().enumerate() {
        let t = if count > 1 { k as f64 / (count - 1) as f64 } else { 1.0 };
        let v = vel_start as f64 + (vel_end as f64 - vel_start as f64) * t;
        if let Some(n) = notes.get_mut(i) {
            n.velocity = (v.round() as u8).clamp(1, 127);
        }
    }
}

/// Scala pitch bend 14 bit: riscala le velocity come se fossero pitch bend.
/// Per ora applica un fattore di scala alla velocity (proxy).
pub fn scale_14bit_pitch_bend(notes: &mut [Note], sel: &[usize], factor: f64) {
    for &i in sel {
        if let Some(n) = notes.get_mut(i) {
            n.velocity = ((n.velocity as f64 * factor).round() as u8).clamp(1, 127);
        }
    }
}

/// Velocità doppia: dimezza la posizione di inizio e la lunghezza.
pub fn double_speed(notes: &mut [Note], sel: &[usize]) {
    for &i in sel {
        if let Some(n) = notes.get_mut(i) {
            n.start /= 2;
            n.length = (n.length / 2).max(1);
        }
    }
}

/// Velocità al 50%: raddoppia la posizione di inizio e la lunghezza.
pub fn half_speed(notes: &mut [Note], sel: &[usize]) {
    for &i in sel {
        if let Some(n) = notes.get_mut(i) {
            n.start *= 2;
            n.length *= 2;
        }
    }
}

/// Umanizza: aggiunge una variazione casuale a posizione, velocity e lunghezza.
pub fn humanize(notes: &mut [Note], sel: &[usize], pos_range: u64, vel_range: u8, len_range: u64) {
    let mut rng = rand::thread_rng();
    for &i in sel {
        if let Some(n) = notes.get_mut(i) {
            let pos_delta: i64 = rng.gen_range(-(pos_range as i64)..=(pos_range as i64));
            n.start = (n.start as i64 + pos_delta).max(0) as u64;
            let vel_delta: i16 = rng.gen_range(-(vel_range as i16)..=(vel_range as i16));
            n.velocity = (n.velocity as i16 + vel_delta).clamp(1, 127) as u8;
            let len_delta: i64 = rng.gen_range(-(len_range as i64)..=(len_range as i64));
            n.length = (n.length as i64 + len_delta).max(1) as u64;
        }
    }
}

/// Inverti posizione: le note vengono specchiate nel tempo rispetto all'intervallo selezionato.
pub fn reverse_position(notes: &mut [Note], sel: &[usize]) {
    if sel.is_empty() { return; }
    let (mut mn, mut mx) = (u64::MAX, 0u64);
    for &i in sel {
        if let Some(n) = notes.get(i) {
            mn = mn.min(n.start);
            mx = mx.max(n.start + n.length);
        }
    }
    for &i in sel {
        if let Some(n) = notes.get_mut(i) {
            let end = n.start + n.length;
            n.start = mn + mx.saturating_sub(end);
        }
    }
}

/// Inverti tono: specchia i pitch attorno alla mediana.
pub fn reverse_pitch(notes: &mut [Note], sel: &[usize]) {
    if sel.is_empty() { return; }
    let (mut lo, mut hi) = (127u8, 0u8);
    for &i in sel {
        if let Some(n) = notes.get(i) {
            lo = lo.min(n.pitch);
            hi = hi.max(n.pitch);
        }
    }
    let sum = lo as u16 + hi as u16;
    for &i in sel {
        if let Some(n) = notes.get_mut(i) {
            n.pitch = (sum.saturating_sub(n.pitch as u16)).min(127) as u8;
        }
    }
}

/// Trasposizione: sposta tutte le note di N semitoni.
pub fn transposition(notes: &mut [Note], sel: &[usize], semitones: i32) {
    for &i in sel {
        if let Some(n) = notes.get_mut(i) {
            n.pitch = (n.pitch as i32 + semitones).clamp(0, 127) as u8;
        }
    }
}

/// Velocity esponenziale: applica una curva esponenziale alla velocity.
/// `curve` > 1 comprime verso il basso, < 1 espande verso l'alto.
pub fn exponential_velocity(notes: &mut [Note], sel: &[usize], curve: f64) {
    for &i in sel {
        if let Some(n) = notes.get_mut(i) {
            let norm = n.velocity as f64 / 127.0;
            let shaped = norm.powf(curve);
            n.velocity = (shaped * 127.0).round().clamp(1.0, 127.0) as u8;
        }
    }
}

/// Limitatore velocity: vincola la velocity all'intervallo [lo, hi].
pub fn velocity_limiter(notes: &mut [Note], sel: &[usize], lo: u8, hi: u8) {
    let (lo, hi) = (lo.max(1), hi.max(lo).min(127));
    for &i in sel {
        if let Some(n) = notes.get_mut(i) {
            n.velocity = n.velocity.clamp(lo, hi);
        }
    }
}

/// Lunghezza nota fissa: tutte le note alla lunghezza indicata (in tick).
pub fn fixed_note_length(notes: &mut [Note], sel: &[usize], length: u64) {
    let length = length.max(1);
    for &i in sel {
        if let Some(n) = notes.get_mut(i) {
            n.length = length;
        }
    }
}

/// Lunghezza massima nota: tronca le note più lunghe del limite.
pub fn maximum_note_length(notes: &mut [Note], sel: &[usize], max_len: u64) {
    let max_len = max_len.max(1);
    for &i in sel {
        if let Some(n) = notes.get_mut(i) {
            if n.length > max_len {
                n.length = max_len;
            }
        }
    }
}

/// Lunghezza minima nota: estende le note più corte del limite.
pub fn minimum_note_length(notes: &mut [Note], sel: &[usize], min_len: u64) {
    let min_len = min_len.max(1);
    for &i in sel {
        if let Some(n) = notes.get_mut(i) {
            if n.length < min_len {
                n.length = min_len;
            }
        }
    }
}

/// Quantizza lunghezza note: arrotonda la lunghezza alla griglia più vicina.
pub fn quantize_note_length(notes: &mut [Note], sel: &[usize], grid: u64) {
    let grid = grid.max(1);
    for &i in sel {
        if let Some(n) = notes.get_mut(i) {
            let q = ((n.length as f64 / grid as f64).round() as u64).max(1) * grid;
            n.length = q;
        }
    }
}

// ------------------------------------------------------------------ defaults

/// Valori predefiniti ragionevoli per i parametri dei preset.
pub struct Defaults;

impl Defaults {
    pub const VELOCITY: u8 = 80;
    pub const VEL_LO: u8 = 40;
    pub const VEL_HI: u8 = 100;
    pub const PITCH_LO: u8 = 36;
    pub const PITCH_HI: u8 = 84;
    pub const HUMANIZE_POS: u64 = PPQ / 48;   // ±20 tick
    pub const HUMANIZE_VEL: u8 = 10;
    pub const HUMANIZE_LEN: u64 = PPQ / 48;
    pub const CRESC_START: u8 = 40;
    pub const CRESC_END: u8 = 110;
    pub const EXP_CURVE: f64 = 0.7;
    pub const TRANSPOSE: i32 = 0;
    pub const NOTE_LEN: u64 = PPQ;            // 1/4
    pub const NOTE_LEN_MAX: u64 = PPQ * 4;    // 1 battuta 4/4
    pub const NOTE_LEN_MIN: u64 = PPQ / 4;    // 1/16
    pub const GRID: u64 = PPQ / 4;            // 1/16
}

// ------------------------------------------------------------------ finestra Trasforma (⌘9)

use crate::app::SonoraApp;
use crate::theme;
use eframe::egui::{self, Color32, RichText, Stroke};
use engine::lang::tx;

/// Condizione di una colonna: 0 Tutto, 1 =, 2 ≠, 3 <, 4 >, 5 Dentro, 6 Fuori.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cond {
    pub op: u8,
    pub a: i64,
    pub b: i64,
}

/// Operazione: 0 Nessuna modifica, 1 Fissa, 2 Aggiungi, 3 Sottrai, 4 Min, 5 Max, 6 Moltiplica (%),
/// 7 Casuale (a…b), 8 +/- casuale, 9 Inverti, 10 Quantizza, 11 Crescendo (a→b), 12 Esponenziale (%).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oper {
    pub op: u8,
    pub a: i64,
    pub b: i64,
}

const ALL: Cond = Cond { op: 0, a: 0, b: 127 };
const THRU: Oper = Oper { op: 0, a: 0, b: 0 };

/// Colonne: Posizione, Stato, Canale, Byte dati 1 (tono), Byte dati 2 (velocity), Durata, Sottoposizione.
#[derive(Clone, Debug, PartialEq)]
pub struct TransformSet {
    pub name: String,
    pub mode: u8,
    pub cond: [Cond; 7],
    pub ops: [Oper; 7],
}

#[derive(Clone, Debug)]
pub struct TransformWin {
    pub set: TransformSet,
    pub preset: usize,
}

impl Default for TransformWin {
    fn default() -> Self {
        TransformWin { set: preset(usize::MAX), preset: usize::MAX }
    }
}

pub fn preset_names() -> [&'static str; 18] {
    [
        tx("Velocity fissa", "Fixed Velocity"),
        tx("Tono casuale", "Random Pitch"),
        tx("Velocity casuale", "Random Velocity"),
        tx("Tono, velocity, lunghezza casuali", "Random Pitch, Velocity, Length"),
        tx("Crescendo", "Crescendo"),
        tx("Scala pitch bend 14 bit", "Scale 14bit PitchBd"),
        tx("Velocità doppia", "Double Speed"),
        tx("Velocità al 50%", "Half Speed"),
        tx("Umanizza", "Humanize"),
        tx("Inverti posizione", "Reverse Position"),
        tx("Inverti tono", "Reverse Pitch"),
        tx("Trasposizione", "Transposition"),
        tx("Velocity esponenziale", "Exponential Velocity"),
        tx("Limitatore velocity", "Velocity Limiter"),
        tx("Lunghezza nota fissa", "Fixed Note Length"),
        tx("Lunghezza massima nota", "Maximum Note Length"),
        tx("Lunghezza minima nota", "Minimum Note Length"),
        tx("Quantizza lunghezza note", "Quantize Note Length"),
    ]
}

/// Impostazioni di un preset (usize::MAX = set vuoto).
pub fn preset(k: usize) -> TransformSet {
    let note = Cond { op: 1, a: 0, b: 0 };
    let mut s = TransformSet { name: tx("Senza nome", "Untitled").into(), mode: 0, cond: [ALL; 7], ops: [THRU; 7] };
    if k < 18 {
        s.name = preset_names()[k].into();
        s.cond[1] = note;
    }
    let o = |op, a, b| Oper { op, a, b };
    let q = PPQ as i64;
    match k {
        0 => s.ops[4] = o(1, 100, 0),
        1 => s.ops[3] = o(7, 36, 96),
        2 => s.ops[4] = o(7, 40, 127),
        3 => {
            s.ops[3] = o(7, 36, 96);
            s.ops[4] = o(7, 40, 127);
            s.ops[5] = o(7, q / 4, q);
        }
        4 => s.ops[4] = o(11, 40, 110),
        5 => s.ops[4] = o(6, 100, 0),
        6 => {
            s.ops[0] = o(6, 50, 0);
            s.ops[5] = o(6, 50, 0);
        }
        7 => {
            s.ops[0] = o(6, 200, 0);
            s.ops[5] = o(6, 200, 0);
        }
        8 => {
            s.ops[0] = o(8, 10, 0);
            s.ops[4] = o(8, 10, 0);
            s.ops[5] = o(8, 10, 0);
        }
        9 => s.ops[0] = o(9, 0, 0),
        10 => s.ops[3] = o(9, 0, 0),
        11 => s.ops[3] = o(2, 12, 0),
        12 => s.ops[4] = o(12, 70, 0),
        13 => s.ops[4] = o(5, 100, 0),
        14 => s.ops[5] = o(1, q, 0),
        15 => s.ops[5] = o(5, q * 4, 0),
        16 => s.ops[5] = o(4, q / 4, 0),
        17 => s.ops[5] = o(10, q / 4, 0),
        _ => {}
    }
    s
}

fn values(n: &Note, ch: i64) -> [i64; 7] {
    [n.start as i64, 1, ch, n.pitch as i64, n.velocity as i64, n.length as i64, (n.start % PPQ) as i64]
}

fn cond_ok(c: &Cond, v: i64) -> bool {
    match c.op {
        1 => v == c.a,
        2 => v != c.a,
        3 => v <= c.a,
        4 => v >= c.a,
        5 => v >= c.a.min(c.b) && v <= c.a.max(c.b),
        6 => v < c.a.min(c.b) || v > c.a.max(c.b),
        _ => true,
    }
}

/// Note che soddisfano le condizioni.
pub fn matching(set: &TransformSet, notes: &[Note], ch: i64) -> Vec<usize> {
    notes.iter().enumerate().filter(|(_, n)| {
        let v = values(n, ch);
        (0..7).all(|k| if k == 1 { set.cond[1].op == 0 || set.cond[1].op == 1 } else { cond_ok(&set.cond[k], v[k]) })
    }).map(|(i, _)| i).collect()
}

/// Applica le operazioni alle note `sel` secondo la modalità.
pub fn operate(set: &TransformSet, notes: &mut Vec<Note>, sel: &[usize]) {
    let mut rng = rand::thread_rng();
    if set.mode == 2 {
        let mut s = sel.to_vec();
        s.sort_unstable();
        for i in s.into_iter().rev() {
            if i < notes.len() {
                notes.remove(i);
            }
        }
        return;
    }
    let first = sel.iter().filter_map(|&i| notes.get(i)).map(|n| n.start).min().unwrap_or(0);
    let last = sel.iter().filter_map(|&i| notes.get(i)).map(|n| n.start).max().unwrap_or(0);
    let (plo, phi) = (sel.iter().filter_map(|&i| notes.get(i)).map(|n| n.pitch).min().unwrap_or(60), sel.iter().filter_map(|&i| notes.get(i)).map(|n| n.pitch).max().unwrap_or(60));
    let mut out: Vec<Note> = Vec::new();
    for &i in sel {
        let Some(orig) = notes.get(i).copied() else { continue };
        let mut v = values(&orig, 1);
        for k in [0usize, 3, 4, 5] {
            let o = set.ops[k];
            let x = v[k];
            let span = (last.saturating_sub(first)).max(1) as f64;
            v[k] = match o.op {
                1 => o.a,
                2 => x + o.a,
                3 => x - o.a,
                // Min: i valori sotto diventano il minimo; Max: quelli sopra il massimo (manuale).
                4 => x.max(o.a),
                5 => x.min(o.a),
                6 => if k == 0 { first as i64 + (x - first as i64) * o.a / 100 } else { x * o.a / 100 },
                7 => rng.gen_range(o.a.min(o.b)..=o.a.max(o.b)),
                8 => x + rng.gen_range(-o.a.abs()..=o.a.abs()),
                9 => match k {
                    0 => first as i64 + last as i64 - x,
                    3 => plo as i64 + phi as i64 - x,
                    4 => 128 - x,
                    _ => x,
                },
                10 => {
                    let g = o.a.max(1);
                    ((x + g / 2) / g * g).max(g)
                }
                11 => o.a + ((o.b - o.a) as f64 * (orig.start - first) as f64 / span) as i64,
                12 => (127.0 * (x as f64 / 127.0).powf(o.a.max(1) as f64 / 100.0)) as i64,
                13 => 2 * o.a - x,
                14 => x / o.a.max(1),
                15 => x * o.a / 100 + o.b,
                16 => x.clamp(o.a.min(o.b), o.a.max(o.b)),
                17 => x + o.a + ((o.b - o.a) as f64 * (orig.start - first) as f64 / span) as i64,
                _ => x,
            };
        }
        let mut n = orig;
        n.start = v[0].max(0) as u64;
        n.pitch = v[3].clamp(0, 127) as u8;
        n.velocity = v[4].clamp(1, 127) as u8;
        n.length = v[5].max(1) as u64;
        if set.mode == 3 {
            out.push(n);
        } else {
            notes[i] = n;
        }
    }
    if set.mode == 1 {
        let keep: std::collections::HashSet<usize> = sel.iter().copied().collect();
        let mut k = 0;
        notes.retain(|_| {
            let r = keep.contains(&k);
            k += 1;
            r
        });
    }
    notes.extend(out);
    notes.sort_by_key(|n| (n.start, n.pitch));
}

fn mode_names() -> [&'static str; 4] {
    [
        tx("Applica le operazioni agli eventi selezionati", "Apply operations to selected events"),
        tx("Applica le operazioni ed elimina gli eventi non selezionati", "Apply operations and delete unselected events"),
        tx("Elimina eventi selezionati", "Delete selected events"),
        tx("Copia gli eventi selezionati, quindi applica le operazioni", "Copy selected events, then apply operations"),
    ]
}

fn cond_names() -> [&'static str; 7] {
    [tx("Tutto", "All"), "=", tx("Diverso", "Unequal"), "≤", "≥", tx("Dentro", "Inside"), tx("Fuori", "Outside")]
}

fn op_names() -> [&'static str; 18] {
    [
        tx("Nessuna modifica", "Thru"),
        tx("Fissa", "Fix"),
        tx("Aggiungi", "Add"),
        tx("Sottrai", "Sub"),
        "Min",
        "Max",
        tx("Moltiplica %", "Mul %"),
        tx("Casuale", "Rand"),
        tx("+/- casuale", "+/- Rand"),
        tx("Inverti", "Reverse"),
        tx("Quantizza", "Quantize"),
        tx("Crescendo", "Crescendo"),
        tx("Esponenziale", "Exponent"),
        tx("Ribalta", "Flip"),
        tx("Dividi", "Div"),
        tx("Scala", "Scale"),
        tx("Intervallo", "Range"),
        tx("Crescendo relativo", "Rel. Cres"),
    ]
}

/// Finestra "<progetto> - Trasforma" (K.7).
pub fn window(app: &mut SonoraApp, ctx: &egui::Context) {
    let Some(mut w) = app.win.transform.take() else { return };
    let mut open = true;
    let mut action: Option<(bool, bool)> = None;
    egui::Window::new(engine::tf!("{} - Trasforma", "{} - Transform", app.project.name)).open(&mut open).resizable(false).default_width(760.0).show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(tx("Preset:", "Presets:"));
            let names = preset_names();
            let user: Vec<TransformSet> = app.transform_sets.clone();
            egui::ComboBox::from_id_salt("xf_preset").width(260.0).selected_text(w.set.name.clone()).show_ui(ui, |ui| {
                for (k, n) in names.iter().enumerate() {
                    if crate::theme::sel_label(ui, w.preset == k, *n).clicked() {
                        w.preset = k;
                        w.set = preset(k);
                    }
                }
                if !user.is_empty() {
                    ui.separator();
                    for (k, s) in user.iter().enumerate() {
                        if crate::theme::sel_label(ui, w.preset == 100 + k, &s.name).clicked() {
                            w.preset = 100 + k;
                            w.set = s.clone();
                        }
                    }
                }
                ui.separator();
                if crate::theme::btn(ui, tx("Crea nuovo set di trasformazioni", "Create New Transform Set")).clicked() {
                    let mut s = preset(usize::MAX);
                    s.name = engine::tf!("Set {}", "Set {}", app.transform_sets.len() + 1);
                    app.transform_sets.push(s.clone());
                    w.preset = 100 + app.transform_sets.len() - 1;
                    w.set = s;
                }
                if ui.add_enabled(w.preset >= 100, crate::theme::btnw(ui, tx("Elimina set di trasformazioni attuale", "Delete Current Transform Set"))).clicked() {
                    let k = w.preset - 100;
                    if k < app.transform_sets.len() {
                        app.transform_sets.remove(k);
                    }
                    w.preset = usize::MAX;
                    w.set = preset(usize::MAX);
                }
            });
            if w.preset >= 100 {
                ui.text_edit_singleline(&mut w.set.name);
            }
        });
        ui.horizontal(|ui| {
            ui.label(tx("Modalità:", "Mode:"));
            let m = mode_names();
            egui::ComboBox::from_id_salt("xf_mode").width(420.0).selected_text(m[w.set.mode as usize % 4]).show_ui(ui, |ui| {
                for (k, n) in m.iter().enumerate() {
                    crate::theme::sel_value(ui, &mut w.set.mode, k as u8, *n);
                }
            });
        });
        ui.separator();
        let note_status = w.set.cond[1].op == 1;
        let heads = [
            tx("Posizione", "Position"),
            tx("Stato", "Status"),
            tx("Canale", "Channel"),
            if note_status { tx("Tono", "Pitch") } else { tx("Byte dati 1", "Data Byte 1") },
            if note_status { "Velocity" } else { tx("Byte dati 2", "Data Byte 2") },
            tx("Durata", "Length"),
            tx("Sottoposizione", "Subposition"),
        ];
        let col_w = 100.0;
        ui.label(RichText::new(tx("Seleziona eventi in base alle condizioni", "Select Events by Conditions")).strong());
        let top = ui.cursor().top();
        ui.horizontal(|ui| {
            for (k, h) in heads.iter().enumerate() {
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    ui.label(RichText::new(*h).size(11.0).color(theme::TEXT_DIM));
                    let c = &mut w.set.cond[k];
                    if k == 1 {
                        egui::ComboBox::from_id_salt(("xf_c", k)).width(col_w - 6.0).selected_text(if c.op == 1 { tx("= Nota", "= Note") } else { tx("Tutto", "All") }).show_ui(ui, |ui| {
                            crate::theme::sel_value(ui, &mut c.op, 0, tx("Tutto", "All"));
                            crate::theme::sel_value(ui, &mut c.op, 1, tx("= Nota", "= Note"));
                        });
                        return;
                    }
                    let cn = cond_names();
                    egui::ComboBox::from_id_salt(("xf_c", k)).width(col_w - 6.0).selected_text(cn[c.op as usize % 7]).show_ui(ui, |ui| {
                        for (j, n) in cn.iter().enumerate() {
                            crate::theme::sel_value(ui, &mut c.op, j as u8, *n);
                        }
                    });
                    if c.op > 0 {
                        ui.add(egui::DragValue::new(&mut c.a));
                    }
                    if c.op >= 5 {
                        ui.add(egui::DragValue::new(&mut c.b));
                    }
                });
            }
        });
        ui.add_space(30.0);
        let mid = ui.cursor().top();
        ui.label(RichText::new(tx("Operazioni sugli eventi selezionati", "Operations on Selected Events")).strong());
        ui.horizontal(|ui| {
            for k in 0..7 {
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    let o = &mut w.set.ops[k];
                    if matches!(k, 1 | 2 | 6) {
                        ui.label(RichText::new(tx("Nessuna modifica", "Thru")).size(11.0).color(theme::TEXT_DIM));
                        return;
                    }
                    let on = op_names();
                    egui::ComboBox::from_id_salt(("xf_o", k)).width(col_w - 6.0).selected_text(on[o.op as usize % 18]).show_ui(ui, |ui| {
                        for (j, n) in on.iter().enumerate() {
                            crate::theme::sel_value(ui, &mut o.op, j as u8, *n);
                        }
                    });
                    if !matches!(o.op, 0 | 9) {
                        ui.add(egui::DragValue::new(&mut o.a));
                    }
                    if matches!(o.op, 7 | 11 | 15 | 16 | 17) {
                        ui.add(egui::DragValue::new(&mut o.b));
                    }
                });
            }
        });
        // Linee blu che collegano le condizioni alle operazioni.
        let left = ui.min_rect().left() + 8.0;
        let p = ui.painter();
        for k in [0usize, 3, 4] {
            let x = left + k as f32 * (col_w + ui.spacing().item_spacing.x) + col_w * 0.5;
            p.line_segment([egui::pos2(x, top + 60.0), egui::pos2(x, mid)], Stroke::new(2.0, theme::ACCENT));
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            crate::theme::menu_btn(ui, "…", |ui| {
                if crate::theme::btn(ui, tx("Crea nuovo set di trasformazioni", "Create New Transform Set")).clicked() {
                    let mut s = w.set.clone();
                    s.name = engine::tf!("Set {}", "Set {}", app.transform_sets.len() + 1);
                    app.transform_sets.push(s.clone());
                    w.preset = 100 + app.transform_sets.len() - 1;
                    w.set = s;
                    ui.close();
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::theme::btn(ui, tx("Seleziona ed esegui", "Select and Operate")).clicked() {
                    action = Some((true, true));
                }
                if crate::theme::btn(ui, tx("Esegui solamente", "Operate Only")).clicked() {
                    action = Some((false, true));
                }
                if crate::theme::btn(ui, tx("Seleziona solamente", "Select Only")).clicked() {
                    action = Some((true, false));
                }
            });
        });
    });
    if let Some((select, op)) = action {
        let ch = app.selected_track.and_then(|t| app.project.track(t)).map(|t| t.params.midi_out_channel.max(1) as i64).unwrap_or(1);
        let current = app.selected_notes.clone();
        if let Some(r) = app.selected_region_mut() {
            let sel = if select { matching(&w.set, &r.notes, ch) } else { current };
            if op {
                operate(&w.set, &mut r.notes, &sel);
            }
            let n = r.notes.len();
            app.selected_notes = if op { Vec::new() } else { sel.into_iter().filter(|i| *i < n).collect() };
            app.status = tx("Trasformazione applicata", "Transform applied").into();
        } else {
            app.status = tx("Seleziona una regione MIDI", "Select a MIDI region").into();
        }
    }
    if w.preset >= 100 && w.preset - 100 < app.transform_sets.len() {
        app.transform_sets[w.preset - 100] = w.set.clone();
    }
    if open {
        app.win.transform = Some(w);
    }
    let _ = Color32::WHITE;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trasforma_velocity_e_trasposizione() {
        let mut notes = vec![Note::new(60, 0, PPQ, 50), Note::new(64, PPQ, PPQ, 90)];
        let s = preset(0);
        let sel = matching(&s, &notes, 1);
        operate(&s, &mut notes, &sel);
        assert!(notes.iter().all(|n| n.velocity == 100));
        let mut s = preset(11);
        s.cond[3] = Cond { op: 4, a: 62, b: 0 };
        let sel = matching(&s, &notes, 1);
        assert_eq!(sel, vec![1]);
        operate(&s, &mut notes, &sel);
        assert_eq!(notes[1].pitch, 76);
    }
}
