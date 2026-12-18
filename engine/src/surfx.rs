//! Effetti multicanale (Fase 17): formati dei plug-in (Mono, Stereo, Mono→Surround,
//! Stereo→Surround, Surround nativo, Dual Mono, Multi Mono), up/downmix automatico quando il
//! formato del plug-in non corrisponde a quello del canale, modalità multi-mono (gruppi A–E,
//! Couple, Effect On/Off, rilevamento collegato), Surround Compressor (fino a 7.1), misuratori
//! di livello e loudness multicanale e monitoraggio binaurale del mix surround.
//!
//! Gli effetti stanno negli insert del canale surround master (`SurFx::Multi`); gli algoritmi
//! sono di Sonora.

use crate::lang::tx;
use crate::model::db_to_gain;
use crate::surround::{self as sur, NSPK, Spk, SurroundFormat};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

// ------------------------------------------------------------------ formati dei plug-in

/// Formato del canale nel punto d'inserimento.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChanFmt {
    Mono,
    Stereo,
    Surround(SurroundFormat),
}

/// Formati surround nativi di un plug-in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurCap {
    None,
    /// "fino a 7.1": formati senza canali in alto.
    UpTo71,
    /// Tutti i formati fino a 7.1.4.
    All,
}

impl SurCap {
    pub fn supports(self, f: SurroundFormat) -> bool {
        match self {
            SurCap::None => false,
            SurCap::UpTo71 => !f.has_height(),
            SurCap::All => true,
        }
    }
}

/// Capacità di un plug-in (formati d'ingresso e d'uscita che sa elaborare).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caps {
    pub mono: bool,
    pub stereo: bool,
    pub mono_to_stereo: bool,
    /// Uscita surround da un ingresso mono/stereo (es. riverberi).
    pub to_surround: bool,
    pub surround: SurCap,
    pub instrument: bool,
}

impl Caps {
    pub const EFFECT: Caps = Caps { mono: true, stereo: true, mono_to_stereo: false, to_surround: false, surround: SurCap::None, instrument: false };
}

/// Formato del plug-in (sottomenu del plug-in nel menu degli insert).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlugFormat {
    Mono,
    Stereo,
    MonoToStereo,
    MonoToSurround(SurroundFormat),
    StereoToSurround(SurroundFormat),
    Surround(SurroundFormat),
    DualMono,
    MultiMono(SurroundFormat),
}

impl PlugFormat {
    pub fn name(self) -> String {
        match self {
            PlugFormat::Mono => "Mono".into(),
            PlugFormat::Stereo => "Stereo".into(),
            PlugFormat::MonoToStereo => "Mono→Stereo".into(),
            PlugFormat::MonoToSurround(f) => format!("Mono→{}", f.short()),
            PlugFormat::StereoToSurround(f) => format!("Stereo→{}", f.short()),
            PlugFormat::Surround(f) => f.short().into(),
            PlugFormat::DualMono => "Dual Mono".into(),
            PlugFormat::MultiMono(_) => "Multi Mono".into(),
        }
    }
    /// Formato del canale dopo il plug-in.
    pub fn output(self, input: ChanFmt) -> ChanFmt {
        match self {
            PlugFormat::Mono => ChanFmt::Mono,
            PlugFormat::Stereo | PlugFormat::MonoToStereo | PlugFormat::DualMono => ChanFmt::Stereo,
            PlugFormat::MonoToSurround(f) | PlugFormat::StereoToSurround(f) => ChanFmt::Surround(f),
            // Un formato surround diverso da quello del canale passa per down/upmix: il canale
            // resta nel suo formato.
            PlugFormat::Surround(f) | PlugFormat::MultiMono(f) => match input {
                ChanFmt::Surround(g) => ChanFmt::Surround(g),
                _ => ChanFmt::Surround(f),
            },
        }
    }
}

/// Formati offerti nel sottomenu del plug-in. Il primo è quello predefinito (scelto quando si
/// rilascia il puntatore sul nome del plug-in). `surround_out`: l'uscita del canale va già su un
/// bus/uscita surround. `all`: Opzione-clic sull'insert (tutti i formati, anche non corrispondenti).
pub fn formats(caps: Caps, strip: ChanFmt, project: SurroundFormat, surround_out: bool, all: bool) -> Vec<PlugFormat> {
    let mut v = Vec::new();
    let natives: Vec<SurroundFormat> = SurroundFormat::ALL.iter().copied().filter(|f| caps.surround.supports(*f) && f.channels() <= project.channels()).collect();
    if caps.instrument {
        // Strumenti: stereo (se disponibile), poi mono e il formato surround del progetto.
        if caps.stereo {
            v.push(PlugFormat::Stereo);
        }
        if caps.mono {
            v.push(PlugFormat::Mono);
        }
        if caps.surround.supports(project) {
            v.push(PlugFormat::Surround(project));
        }
        return v;
    }
    let sur_ok = surround_out || all;
    match strip {
        ChanFmt::Mono => {
            if caps.mono {
                v.push(PlugFormat::Mono);
            }
            if caps.mono_to_stereo {
                v.push(PlugFormat::MonoToStereo);
            }
            if sur_ok && (caps.to_surround || caps.surround.supports(project)) {
                v.push(PlugFormat::MonoToSurround(project));
            }
            if all {
                if caps.stereo && !caps.mono_to_stereo {
                    v.push(PlugFormat::MonoToStereo);
                }
                for f in natives.iter().filter(|f| **f != project) {
                    v.push(PlugFormat::MonoToSurround(*f));
                }
            }
        }
        ChanFmt::Stereo => {
            if caps.stereo {
                v.push(PlugFormat::Stereo);
            }
            if caps.mono {
                v.push(PlugFormat::DualMono);
            }
            if sur_ok && (caps.to_surround || caps.surround.supports(project)) {
                v.push(PlugFormat::StereoToSurround(project));
            }
            if all {
                for f in natives.iter().filter(|f| **f != project) {
                    v.push(PlugFormat::StereoToSurround(*f));
                }
            }
        }
        ChanFmt::Surround(f) => {
            if caps.surround.supports(f) {
                v.push(PlugFormat::Surround(f));
            }
            if caps.mono || caps.stereo {
                v.push(PlugFormat::MultiMono(f));
            }
            if all {
                for g in natives.iter().filter(|g| **g != f) {
                    v.push(PlugFormat::Surround(*g));
                }
            }
        }
    }
    v
}

/// Up/downmix automatico: `from` → `to` (canali omonimi, poi ripiegamento sugli altoparlanti
/// più vicini). `bufs` indicizzati per `Spk::idx`.
pub fn conform(from: &[Spk], to: &[Spk], bufs: &mut [Vec<f32>], tmp: &mut [Vec<f32>], n: usize) {
    if from == to {
        return;
    }
    for t in tmp.iter_mut() {
        t[..n].iter_mut().for_each(|v| *v = 0.0);
    }
    for (s, g) in sur::convert_matrix(from, to, true) {
        for &d in to {
            let k = g[d.idx()];
            if k != 0.0 {
                let (src, dst) = (&bufs[s.idx()], &mut tmp[d.idx()]);
                for i in 0..n {
                    dst[i] += src[i] * k;
                }
            }
        }
    }
    for s in sur::ALL_SPK {
        let k = s.idx();
        if to.contains(&s) {
            bufs[k][..n].copy_from_slice(&tmp[k][..n]);
        } else {
            bufs[k][..n].iter_mut().for_each(|v| *v = 0.0);
        }
    }
}

// ------------------------------------------------------------------ multi-mono

/// Coppie stereo possibili (il canale sinistro è sempre il master della coppia).
pub const PAIRS: [(Spk, Spk); 7] = [(Spk::L, Spk::R), (Spk::Lc, Spk::Rc), (Spk::Lm, Spk::Rm), (Spk::Ls, Spk::Rs), (Spk::Ltm, Spk::Rtm), (Spk::Lt, Spk::Rt), (Spk::Lts, Spk::Rts)];

/// Ordine dei canali nelle etichette dei pulsanti (L-R|Ls-Rs|C).
const LABEL_ORDER: [Spk; NSPK] = [Spk::L, Spk::R, Spk::Lc, Spk::Rc, Spk::Lm, Spk::Rm, Spk::Ls, Spk::Rs, Spk::S, Spk::Ltm, Spk::Rtm, Spk::Lt, Spk::Rt, Spk::Lts, Spk::Rts, Spk::C, Spk::Lfe];

/// Lettere dei gruppi del menu Link ("-" = nessun gruppo).
pub const GROUPS: [&str; 6] = ["-", "A", "B", "C", "D", "E"];

/// Numero di parametri di un'istanza mono.
pub const MP: usize = 6;

/// Configurazione di un plug-in in multi-mono (intestazione estesa e pannello Configurazione).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MultiMono {
    /// Gruppo di ogni canale (indice `Spk::idx`): 0 nessuno, 1…5 = A…E.
    pub link: [u8; NSPK],
    /// Effetto spento (Effect On/Off grigio) per canale.
    pub off: u32,
    /// Couple: le modifiche di un pannello valgono per tutte le istanze.
    pub couple: bool,
    /// Pannello mostrato (indice del pulsante di canale).
    pub pane: u8,
    /// Pannello Configurazione aperto.
    pub config: bool,
    /// Il plug-in ha istanze stereo (altrimenti solo mono).
    pub stereo: bool,
    /// Parametri per canale (i canali di un gruppo hanno gli stessi valori).
    pub params: Vec<[f32; MP]>,
}

impl Default for MultiMono {
    fn default() -> Self {
        MultiMono { link: [0; NSPK], off: 0, couple: false, pane: 0, config: false, stereo: true, params: Vec::new() }
    }
}

fn order_of(s: Spk) -> usize {
    LABEL_ORDER.iter().position(|x| *x == s).unwrap_or(NSPK)
}

impl MultiMono {
    /// Preconfigurazione al primo inserimento: coppie stereo collegate (gruppi A, B, …) e canali
    /// mono (centrale, LFE…) separati; senza istanze stereo tutti i canali sono separati.
    pub fn preconfigured(lay: &[Spk], stereo: bool, defaults: [f32; MP]) -> MultiMono {
        let mut m = MultiMono { stereo, params: vec![defaults; NSPK], ..Default::default() };
        if stereo {
            let mut g = 1u8;
            for (a, b) in PAIRS {
                if g > 5 {
                    break;
                }
                if lay.contains(&a) && lay.contains(&b) {
                    m.link[a.idx()] = g;
                    m.link[b.idx()] = g;
                    g += 1;
                }
            }
        }
        m
    }

    fn ensure(&mut self, defaults: [f32; MP]) {
        if self.params.len() < NSPK {
            self.params.resize(NSPK, defaults);
        }
    }

    /// Pulsanti di canale dell'intestazione estesa: gruppi usati e canali non collegati.
    pub fn panes(&self, lay: &[Spk]) -> Vec<Vec<Spk>> {
        let mut chans: Vec<Spk> = lay.to_vec();
        chans.sort_by_key(|s| order_of(*s));
        let mut out: Vec<(Option<u8>, Vec<Spk>)> = Vec::new();
        for s in chans {
            let g = self.link[s.idx()];
            if g == 0 {
                out.push((None, vec![s]));
            } else if let Some(p) = out.iter_mut().find(|p| p.0 == Some(g)) {
                p.1.push(s);
            } else {
                out.push((Some(g), vec![s]));
            }
        }
        out.into_iter().map(|p| p.1).collect()
    }

    /// Istanze del plug-in in un pannello: coppie stereo (L-R) e canali mono.
    pub fn instances(&self, pane: &[Spk]) -> Vec<Vec<Spk>> {
        let mut v: Vec<Vec<Spk>> = Vec::new();
        let mut used: Vec<Spk> = Vec::new();
        if self.stereo && pane.len() > 1 {
            for (a, b) in PAIRS {
                if pane.contains(&a) && pane.contains(&b) {
                    v.push(vec![a, b]);
                    used.extend([a, b]);
                }
            }
        }
        let mut monos: Vec<Spk> = pane.iter().copied().filter(|s| !used.contains(s)).collect();
        monos.sort_by_key(|s| order_of(*s));
        v.extend(monos.into_iter().map(|s| vec![s]));
        v
    }

    /// Etichetta del pulsante: istanze stereo unite da "-", mono separate da "|"; "Surround"
    /// se tutti i canali sono nello stesso gruppo.
    pub fn pane_label(&self, pane: &[Spk], lay: &[Spk]) -> String {
        if pane.len() == lay.len() && lay.len() > 1 && self.link[pane[0].idx()] != 0 {
            return "Surround".into();
        }
        self.instances(pane).iter().map(|i| i.iter().map(|s| s.label()).collect::<Vec<_>>().join("-")).collect::<Vec<_>>().join("|")
    }

    /// Master di un gruppo: il canale (anteriore) sinistro, cioè il primo nell'ordine canonico.
    fn master(&self, g: u8, lay: &[Spk]) -> Option<Spk> {
        let mut v: Vec<Spk> = lay.iter().copied().filter(|s| self.link[s.idx()] == g).collect();
        v.sort();
        v.first().copied()
    }

    /// Menu Link di un canale. Chi entra in un gruppo esistente ne adotta i valori; se il
    /// gruppo era libero (o con un solo canale) vale l'impostazione del canale sinistro.
    pub fn set_link(&mut self, s: Spk, g: u8, lay: &[Spk], defaults: [f32; MP]) {
        self.ensure(defaults);
        let g = g.min(5);
        let before = lay.iter().filter(|x| self.link[x.idx()] == g && **x != s).count();
        self.link[s.idx()] = g;
        if g == 0 {
            return;
        }
        let src = if before >= 2 {
            lay.iter().copied().filter(|x| self.link[x.idx()] == g && *x != s).min()
        } else {
            self.master(g, lay)
        };
        if let Some(m) = src {
            let v = self.params[m.idx()];
            let off = self.off & (1 << m.idx()) != 0;
            for x in lay.iter().filter(|x| self.link[x.idx()] == g) {
                self.params[x.idx()] = v;
                if off {
                    self.off |= 1 << x.idx();
                } else {
                    self.off &= !(1 << x.idx());
                }
            }
        }
        self.pane = 0;
    }

    pub fn is_on(&self, s: Spk) -> bool {
        self.off & (1 << s.idx()) == 0
    }

    /// Pulsante Effect On/Off: vale per tutti i canali del gruppo.
    pub fn toggle_on(&mut self, s: Spk, lay: &[Spk]) {
        let on = !self.is_on(s);
        let g = self.link[s.idx()];
        for x in lay.iter().filter(|x| **x == s || (g != 0 && self.link[x.idx()] == g)) {
            if on {
                self.off &= !(1 << x.idx());
            } else {
                self.off |= 1 << x.idx();
            }
        }
    }

    /// Valori mostrati nel pannello (quelli del primo canale).
    pub fn pane_values(&self, pane: &[Spk], defaults: [f32; MP]) -> [f32; MP] {
        let mut v: Vec<Spk> = pane.to_vec();
        v.sort();
        v.first().and_then(|s| self.params.get(s.idx()).copied()).unwrap_or(defaults)
    }

    /// Modifica dal pannello: i parametri cambiati vanno a tutti i canali del pannello o, con
    /// Couple attivo, a tutte le istanze (i parametri non toccati restano com'erano).
    pub fn edit(&mut self, pane: &[Spk], lay: &[Spk], old: [f32; MP], new: [f32; MP], defaults: [f32; MP]) {
        self.ensure(defaults);
        let targets: Vec<Spk> = if self.couple { lay.to_vec() } else { pane.to_vec() };
        for j in 0..MP {
            if old[j] != new[j] {
                for s in &targets {
                    self.params[s.idx()][j] = new[j];
                }
            }
        }
    }
}

/// Effetti mono/stereo caricabili in multi-mono sul canale surround.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MonoKind {
    /// Compressore (rilevamento collegato all'interno di ogni gruppo).
    Compressor,
    /// EQ passa-alto/passa-basso con guadagno (es. passa-basso a 120 Hz sull'LFE).
    Filter,
}

/// Descrizione di un parametro: nome, minimo, massimo, predefinito, unità.
pub type ParamDesc = (&'static str, &'static str, f32, f32, f32, &'static str);

impl MonoKind {
    pub fn name(self) -> &'static str {
        match self {
            MonoKind::Compressor => tx("Compressore", "Compressor"),
            MonoKind::Filter => tx("Filtro EQ", "EQ Filter"),
        }
    }
    pub fn params(self) -> [ParamDesc; MP] {
        match self {
            MonoKind::Compressor => [
                ("Soglia", "Threshold", -60.0, 0.0, -20.0, "dB"),
                ("Rapporto", "Ratio", 1.0, 20.0, 4.0, ":1"),
                ("Attacco", "Attack", 0.1, 200.0, 10.0, "ms"),
                ("Rilascio", "Release", 5.0, 2000.0, 100.0, "ms"),
                ("Guadagno", "Make Up", 0.0, 30.0, 0.0, "dB"),
                ("Knee", "Knee", 0.0, 1.0, 0.2, ""),
            ],
            MonoKind::Filter => [
                ("Passa-alto", "High Pass", 0.0, 1.0, 0.0, ""),
                ("Freq. passa-alto", "High Pass Freq", 20.0, 2000.0, 80.0, "Hz"),
                ("Passa-basso", "Low Pass", 0.0, 1.0, 0.0, ""),
                ("Freq. passa-basso", "Low Pass Freq", 40.0, 20000.0, 120.0, "Hz"),
                ("Guadagno", "Gain", -24.0, 24.0, 0.0, "dB"),
                ("Q", "Q", 0.3, 4.0, 0.707, ""),
            ],
        }
    }
    pub fn defaults(self) -> [f32; MP] {
        let p = self.params();
        std::array::from_fn(|i| p[i].4)
    }
}

// ------------------------------------------------------------------ Surround Compressor

/// Parametri di una sezione del compressore (principale o LFE).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CompSection {
    pub ratio: f32,
    pub knee: f32,
    pub attack: f32,
    pub release: f32,
    pub auto: bool,
    pub limiter: bool,
    pub lim_db: f32,
}

impl Default for CompSection {
    fn default() -> Self {
        CompSection { ratio: 2.0, knee: 0.2, attack: 15.0, release: 150.0, auto: false, limiter: false, lim_db: -0.1 }
    }
}

/// Tipi di circuito emulati.
pub const CIRCUITS: [&str; 6] = ["Platinum", "Classic A_R", "Classic A_U", "VCA", "FET", "Opto"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SurComp {
    pub circuit: u8,
    /// Rilevamento: false Max (ogni canale/gruppo), true Sum (somma di tutti i canali).
    pub sum: bool,
    /// Gruppo di ogni canale: 0 "-", 1…3 = A…C.
    pub group: [u8; NSPK],
    /// Bypass per canale (un canale di un gruppo bypassa tutto il gruppo).
    pub bypass: u32,
    pub main: CompSection,
    pub lfe: CompSection,
    /// Soglia del compressore e livello d'uscita per canale (dB).
    pub thr: [f32; NSPK],
    pub out: [f32; NSPK],
}

impl Default for SurComp {
    fn default() -> Self {
        SurComp { circuit: 0, sum: false, group: [0; NSPK], bypass: 0, main: CompSection::default(), lfe: CompSection::default(), thr: [-20.0; NSPK], out: [0.0; NSPK] }
    }
}

impl SurComp {
    /// Soglia o uscita di un canale: i canali dello stesso gruppo si muovono insieme
    /// (`unlink` = Ctrl+Alt: solo quel canale).
    pub fn set_thr(&mut self, s: Spk, v: f32, unlink: bool) {
        let g = self.group[s.idx()];
        for k in 0..NSPK {
            if k == s.idx() || (!unlink && g != 0 && self.group[k] == g) {
                self.thr[k] = v;
            }
        }
    }
    pub fn set_out(&mut self, s: Spk, v: f32, unlink: bool) {
        let g = self.group[s.idx()];
        for k in 0..NSPK {
            if k == s.idx() || (!unlink && g != 0 && self.group[k] == g) {
                self.out[k] = v;
            }
        }
    }
    pub fn bypassed(&self, s: Spk) -> bool {
        self.bypass & (1 << s.idx()) != 0
    }
    pub fn toggle_bypass(&mut self, s: Spk) {
        let on = !self.bypassed(s);
        let g = self.group[s.idx()];
        for k in 0..NSPK {
            if k == s.idx() || (g != 0 && self.group[k] == g) {
                if on {
                    self.bypass |= 1 << k;
                } else {
                    self.bypass &= !(1 << k);
                }
            }
        }
    }
}

// ------------------------------------------------------------------ effetti

/// Effetti multicanale di Sonora per il canale surround master.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum MultiFx {
    /// Surround Compressor (nativo fino a 7.1). `fmt`: formato del plug-in se diverso dal canale
    /// (down/upmix automatico).
    SurroundCompressor { uid: u64, p: SurComp, fmt: Option<SurroundFormat> },
    /// Effetto mono/stereo in multi-mono.
    MultiMono { uid: u64, kind: MonoKind, cfg: MultiMono },
    /// Level Meter multicanale (picco e true peak per canale).
    LevelMeter { uid: u64 },
    /// Loudness Meter (BS.1770: Momentary, Short-Term, Integrated, Range, true peak).
    LoudnessMeter { uid: u64 },
    /// Monitoraggio binaurale del mix surround in cuffia (renderer di Sonora). `mode`:
    /// 0 Musica, 1 Film.
    SpatialMonitor { uid: u64, mode: u8 },
}

/// Voci del menu degli insert (categoria, effetto).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxChoice {
    SurroundCompressor,
    MultiMono(MonoKind),
    LevelMeter,
    LoudnessMeter,
    SpatialMonitor,
}

impl FxChoice {
    pub const ALL: [FxChoice; 6] = [FxChoice::SurroundCompressor, FxChoice::MultiMono(MonoKind::Compressor), FxChoice::MultiMono(MonoKind::Filter), FxChoice::LevelMeter, FxChoice::LoudnessMeter, FxChoice::SpatialMonitor];
    pub fn category(self) -> &'static str {
        match self {
            FxChoice::SurroundCompressor | FxChoice::MultiMono(MonoKind::Compressor) => tx("Dinamica", "Dynamics"),
            FxChoice::MultiMono(MonoKind::Filter) => "EQ",
            FxChoice::LevelMeter | FxChoice::LoudnessMeter => tx("Misurazione", "Metering"),
            FxChoice::SpatialMonitor => tx("Immagine", "Imaging"),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            FxChoice::SurroundCompressor => "Surround Compressor",
            FxChoice::MultiMono(k) => k.name(),
            FxChoice::LevelMeter => "Level Meter",
            FxChoice::LoudnessMeter => "Loudness Meter",
            FxChoice::SpatialMonitor => tx("Monitoraggio audio spaziale", "Spatial Audio Monitoring"),
        }
    }
    pub fn caps(self) -> Caps {
        match self {
            FxChoice::SurroundCompressor => Caps { mono: false, stereo: false, mono_to_stereo: false, to_surround: false, surround: SurCap::UpTo71, instrument: false },
            FxChoice::MultiMono(_) => Caps::EFFECT,
            FxChoice::LevelMeter | FxChoice::LoudnessMeter => Caps { mono: true, stereo: true, mono_to_stereo: false, to_surround: false, surround: SurCap::All, instrument: false },
            FxChoice::SpatialMonitor => Caps { mono: false, stereo: false, mono_to_stereo: false, to_surround: false, surround: SurCap::All, instrument: false },
        }
    }
    /// Nuovo effetto nel formato scelto, per il canale con layout `lay`.
    pub fn make(self, uid: u64, fmt: PlugFormat, lay: &[Spk]) -> MultiFx {
        match self {
            FxChoice::SurroundCompressor => {
                let f = match fmt {
                    PlugFormat::Surround(f) if Some(f) != sur::layout_format(lay) => Some(f),
                    _ => None,
                };
                MultiFx::SurroundCompressor { uid, p: SurComp::default(), fmt: f }
            }
            FxChoice::MultiMono(k) => MultiFx::MultiMono { uid, kind: k, cfg: MultiMono::preconfigured(lay, true, k.defaults()) },
            FxChoice::LevelMeter => MultiFx::LevelMeter { uid },
            FxChoice::LoudnessMeter => MultiFx::LoudnessMeter { uid },
            FxChoice::SpatialMonitor => MultiFx::SpatialMonitor { uid, mode: 0 },
        }
    }
}

impl MultiFx {
    pub fn uid(&self) -> u64 {
        match self {
            MultiFx::SurroundCompressor { uid, .. } | MultiFx::MultiMono { uid, .. } | MultiFx::LevelMeter { uid } | MultiFx::LoudnessMeter { uid } | MultiFx::SpatialMonitor { uid, .. } => *uid,
        }
    }
    pub fn name(&self) -> String {
        match self {
            MultiFx::SurroundCompressor { .. } => FxChoice::SurroundCompressor.name().into(),
            MultiFx::MultiMono { kind, .. } => format!("{} (Multi Mono)", kind.name()),
            MultiFx::LevelMeter { .. } => FxChoice::LevelMeter.name().into(),
            MultiFx::LoudnessMeter { .. } => FxChoice::LoudnessMeter.name().into(),
            MultiFx::SpatialMonitor { .. } => FxChoice::SpatialMonitor.name().into(),
        }
    }
    /// Layout del canale dopo l'effetto.
    pub fn out_layout(&self, lay: &[Spk]) -> Vec<Spk> {
        match self {
            MultiFx::SpatialMonitor { .. } => vec![Spk::L, Spk::R],
            _ => lay.to_vec(),
        }
    }
}

// ------------------------------------------------------------------ letture per la UI

/// Valori pubblicati dal motore per le finestre dei misuratori.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    pub layout: Vec<Spk>,
    pub peak: [f32; NSPK],
    pub true_peak: [f32; NSPK],
    /// Massimo true peak dall'ultimo azzeramento (lineare).
    pub max_tp: [f32; NSPK],
    /// Riduzione di guadagno (dB, ≤ 0) del compressore per canale.
    pub gr: [f32; NSPK],
    pub momentary: f32,
    pub short_term: f32,
    pub integrated: f32,
    pub range: f32,
}

static READINGS: Mutex<Vec<(u64, Reading)>> = Mutex::new(Vec::new());
static RESETS: Mutex<Vec<u64>> = Mutex::new(Vec::new());

/// Ultima lettura di un effetto.
pub fn reading(uid: u64) -> Option<Reading> {
    READINGS.lock().ok()?.iter().find(|r| r.0 == uid).map(|r| r.1.clone())
}

/// Azzera i misuratori di un effetto (clic sul display).
pub fn reset(uid: u64) {
    if let Ok(mut v) = RESETS.lock() {
        v.push(uid);
    }
}

fn publish(uid: u64, r: &Reading) {
    // Mai bloccare il thread audio.
    if let Ok(mut v) = READINGS.try_lock() {
        match v.iter_mut().find(|x| x.0 == uid) {
            Some(x) => x.1.clone_from(r),
            None => v.push((uid, r.clone())),
        }
    }
}

fn take_reset(uid: u64) -> bool {
    if let Ok(mut v) = RESETS.try_lock() {
        if let Some(i) = v.iter().position(|x| *x == uid) {
            v.swap_remove(i);
            return true;
        }
    }
    false
}

// ------------------------------------------------------------------ DSP

#[derive(Clone, Copy, Default, Debug)]
pub struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Biquad {
    fn coeffs(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Biquad {
        Biquad { b: [(b0 / a0) as f32, (b1 / a0) as f32, (b2 / a0) as f32], a: [(a1 / a0) as f32, (a2 / a0) as f32], z: [0.0; 2] }
    }
    pub fn lowpass(sr: f32, f: f32, q: f32) -> Biquad {
        let w = 2.0 * std::f64::consts::PI * (f as f64 / sr as f64).min(0.49);
        let (c, al) = (w.cos(), w.sin() / (2.0 * q as f64));
        Biquad::coeffs((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn highpass(sr: f32, f: f32, q: f32) -> Biquad {
        let w = 2.0 * std::f64::consts::PI * (f as f64 / sr as f64).min(0.49);
        let (c, al) = (w.cos(), w.sin() / (2.0 * q as f64));
        Biquad::coeffs((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    /// Filtri della ponderazione K (BS.1770): shelving acuto e passa-alto RLB.
    pub fn k_shelf(sr: f32) -> Biquad {
        let (f0, g, q) = (1681.974450955533f64, 3.999843853973347f64, 0.7071752369554196f64);
        let k = (std::f64::consts::PI * f0 / sr as f64).tan();
        let vh = 10f64.powf(g / 20.0);
        let vb = vh.powf(0.4996667741545416);
        Biquad::coeffs(vh + vb * k / q + k * k, 2.0 * (k * k - vh), vh - vb * k / q + k * k, 1.0 + k / q + k * k, 2.0 * (k * k - 1.0), 1.0 - k / q + k * k)
    }
    pub fn k_rlb(sr: f32) -> Biquad {
        let (f0, q) = (38.13547087602444f64, 0.5003270373238773f64);
        let k = (std::f64::consts::PI * f0 / sr as f64).tan();
        Biquad::coeffs(1.0, -2.0, 1.0, 1.0 + k / q + k * k, 2.0 * (k * k - 1.0), 1.0 - k / q + k * k)
    }
    #[inline]
    pub fn run(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

fn coef(ms: f32, sr: f32) -> f32 {
    if ms <= 0.0 { 1.0 } else { 1.0 - (-1.0 / (ms * 0.001 * sr)).exp() }
}

/// Curva del compressore (dB in → riduzione dB, ≤ 0) con knee morbido.
pub fn comp_curve(x_db: f32, thr: f32, ratio: f32, knee: f32) -> f32 {
    let w = knee.max(0.0) * 20.0;
    let r = ratio.max(1.0);
    let d = x_db - thr;
    if w > 0.0 && d.abs() <= w / 2.0 {
        (1.0 / r - 1.0) * (d + w / 2.0).powi(2) / (2.0 * w)
    } else if d > 0.0 {
        (1.0 / r - 1.0) * d
    } else {
        0.0
    }
}

fn lin_db(x: f32) -> f32 {
    if x <= 1e-9 { -180.0 } else { 20.0 * x.log10() }
}

/// Stato di un canale di compressione.
#[derive(Clone, Copy, Debug)]
struct CompCh {
    env: f32,
    gr: f32,
    lim: f32,
}

impl Default for CompCh {
    fn default() -> Self {
        CompCh { env: 0.0, gr: 0.0, lim: 1.0 }
    }
}

/// Un passo di compressione: `det` livello del rilevatore (lineare), restituisce il guadagno.
fn comp_step(st: &mut CompCh, det: f32, thr: f32, s: &CompSection, circuit: u8, sr: f32) -> f32 {
    // Caratteristiche dei circuiti: tempi e knee.
    let (am, rm, km) = match circuit {
        1 => (1.0, 1.0, 1.5),
        2 => (1.0, 1.5, 1.5),
        3 => (0.7, 1.0, 0.25),
        4 => (0.3, 0.8, 0.5),
        5 => (2.0, 1.0, 2.0),
        _ => (1.0, 1.0, 1.0),
    };
    let x = if circuit == 1 || circuit == 2 { det * det } else { det };
    let a = coef(s.attack * am, sr);
    let mut rel = s.release * rm;
    if s.auto || circuit == 5 {
        // Rilascio dipendente dal programma: più lungo con molta riduzione.
        rel *= (0.5 + (-st.gr) / 12.0).clamp(0.5, 2.5);
    }
    let r = coef(rel, sr);
    st.env += (x - st.env) * if x > st.env { a } else { r };
    let lvl = if circuit == 1 || circuit == 2 { st.env.max(0.0).sqrt() } else { st.env };
    st.gr = comp_curve(lin_db(lvl), thr, s.ratio, (s.knee * km).min(1.0));
    db_to_gain(st.gr.max(-95.0))
}

fn limit(st: &mut CompCh, y: f32, s: &CompSection, sr: f32) -> f32 {
    if !s.limiter {
        return y;
    }
    let ceil = db_to_gain(s.lim_db);
    let need = if y.abs() * st.lim > ceil { ceil / y.abs() } else { 1.0 };
    if need < st.lim {
        st.lim = need;
    } else {
        st.lim += (1.0 - st.lim) * coef(50.0, sr);
        st.lim = st.lim.min(1.0);
        if y.abs() * st.lim > ceil {
            st.lim = ceil / y.abs();
        }
    }
    y * st.lim
}

/// Loudness BS.1770 di un canale per i misuratori.
#[derive(Clone)]
struct KCh {
    a: Biquad,
    b: Biquad,
}

/// Stato del Loudness Meter.
#[derive(Clone)]
struct Loud {
    k: Vec<KCh>,
    /// Energie pesate dei blocchi di 100 ms.
    sub: Vec<f64>,
    acc: f64,
    cnt: usize,
    /// Blocchi di 400 ms per l'integrato e valori short-term per il range.
    blocks: Vec<f64>,
    st: Vec<f64>,
}

impl Loud {
    fn new(sr: f32) -> Loud {
        Loud { k: (0..NSPK).map(|_| KCh { a: Biquad::k_shelf(sr), b: Biquad::k_rlb(sr) }).collect(), sub: Vec::new(), acc: 0.0, cnt: 0, blocks: Vec::new(), st: Vec::new() }
    }
}

/// Peso del canale (BS.1770): LFE escluso, canali surround laterali/posteriori 1,41.
pub fn loudness_weight(s: Spk) -> f64 {
    match s {
        Spk::Lfe => 0.0,
        _ if s.is_top() => 1.0,
        _ => {
            let a = s.real_angle().0.abs();
            if a >= 60.0 { 1.41 } else { 1.0 }
        }
    }
}

fn lufs(e: f64) -> f32 {
    if e <= 1e-12 { -100.0 } else { (-0.691 + 10.0 * e.log10()) as f32 }
}

/// Integrato con le soglie assoluta (−70) e relativa (−10 LU).
pub fn gated_integrated(blocks: &[f64]) -> f32 {
    let abs: Vec<f64> = blocks.iter().copied().filter(|e| lufs(*e) > -70.0).collect();
    if abs.is_empty() {
        return -100.0;
    }
    let m = abs.iter().sum::<f64>() / abs.len() as f64;
    let rel = lufs(m) - 10.0;
    let g: Vec<f64> = abs.into_iter().filter(|e| lufs(*e) > rel).collect();
    if g.is_empty() {
        return -100.0;
    }
    lufs(g.iter().sum::<f64>() / g.len() as f64)
}

/// Loudness Range (EBU Tech 3342): P95 − P10 dei valori short-term (soglie −70 e −20 LU).
pub fn loudness_range(st: &[f64]) -> f32 {
    let abs: Vec<f64> = st.iter().copied().filter(|e| lufs(*e) > -70.0).collect();
    if abs.len() < 2 {
        return 0.0;
    }
    let m = abs.iter().sum::<f64>() / abs.len() as f64;
    let rel = lufs(m) - 20.0;
    let mut v: Vec<f32> = abs.into_iter().map(lufs).filter(|l| *l > rel).collect();
    if v.len() < 2 {
        return 0.0;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let at = |p: f32| v[((v.len() - 1) as f32 * p).round() as usize];
    at(0.95) - at(0.10)
}

/// True peak stimato: sovracampionamento 4× con interpolazione sinc a finestra (16 campioni).
const TP_TAPS: usize = 16;

#[derive(Clone, Copy, Default)]
struct Tp {
    h: [f32; TP_TAPS],
}

fn tp_kernel() -> &'static [[f32; TP_TAPS]; 3] {
    static K: std::sync::OnceLock<[[f32; TP_TAPS]; 3]> = std::sync::OnceLock::new();
    K.get_or_init(|| {
        let mut k = [[0f32; TP_TAPS]; 3];
        let c = (TP_TAPS / 2 - 1) as f64;
        for (p, row) in k.iter_mut().enumerate() {
            let t = (p + 1) as f64 * 0.25;
            for (j, v) in row.iter_mut().enumerate() {
                let x = j as f64 - c - t;
                let sinc = if x.abs() < 1e-9 { 1.0 } else { (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x) };
                let w = 0.5 + 0.5 * (std::f64::consts::PI * x / (TP_TAPS as f64 / 2.0 + 0.5)).cos();
                *v = (sinc * w) as f32;
            }
        }
        k
    })
}

impl Tp {
    fn run(&mut self, x: f32) -> f32 {
        self.h.copy_within(1.., 0);
        self.h[TP_TAPS - 1] = x;
        let mut m = x.abs();
        for row in tp_kernel() {
            let v: f32 = row.iter().zip(self.h.iter()).map(|(a, b)| a * b).sum();
            m = m.max(v.abs());
        }
        m
    }
}

/// Linea di ritardo semplice.
#[derive(Clone)]
struct Line {
    b: Vec<f32>,
    w: usize,
}

impl Line {
    fn new(n: usize) -> Line {
        Line { b: vec![0.0; n.max(2)], w: 0 }
    }
    fn push(&mut self, x: f32) {
        self.b[self.w] = x;
        self.w = (self.w + 1) % self.b.len();
    }
    fn tap(&self, d: usize) -> f32 {
        let n = self.b.len();
        self.b[(self.w + n - 1 - d.min(n - 1)) % n]
    }
}

/// Parametri binaurali di un altoparlante virtuale: (ritardo vicino, ritardo lontano, guadagno
/// vicino, guadagno lontano, taglio dell'orecchio lontano Hz, sinistra?).
pub fn hrtf_params(s: Spk, sr: f32) -> (usize, usize, f32, f32, f32, bool) {
    let (az, el) = s.real_angle();
    hrtf_angle(az, el, sr)
}

/// Stessi parametri per una direzione qualsiasi (azimut ed elevazione in gradi): usata anche dal
/// panning binaurale dei canali (`binpan`).
pub fn hrtf_angle(az: f32, el: f32, sr: f32) -> (usize, usize, f32, f32, f32, bool) {
    let a = az.abs().to_radians();
    // Woodworth: ITD = r/c (θ + sin θ), con θ riportato al piano frontale per i posteriori.
    let th = if a > std::f32::consts::FRAC_PI_2 { std::f32::consts::PI - a } else { a };
    let cosel = el.to_radians().cos();
    let itd = 0.0875 / 343.0 * (th + th.sin()) * cosel;
    let far = (itd * sr).round() as usize;
    let lat = (a.sin() * cosel).abs();
    let g_near = 1.0;
    let g_far = db_to_gain(-9.0 * lat);
    let cut = 18000.0 - 15000.0 * lat;
    (0, far, g_near, g_far, cut.max(1500.0), az < 0.0)
}

#[derive(Clone)]
struct Bin {
    lines: Vec<Line>,
    lp: Vec<[Biquad; 2]>,
    rear: Vec<Biquad>,
}

impl Bin {
    fn new(sr: f32) -> Bin {
        Bin {
            lines: (0..NSPK).map(|_| Line::new((sr * 0.03) as usize + 4)).collect(),
            lp: sur::ALL_SPK.iter().map(|s| [Biquad::lowpass(sr, hrtf_params(*s, sr).4, 0.707), Biquad::lowpass(sr, hrtf_params(*s, sr).4, 0.707)]).collect(),
            rear: (0..NSPK).map(|_| Biquad::lowpass(sr, 9000.0, 0.707)).collect(),
        }
    }
}

/// Stato in esecuzione di un effetto.
enum State {
    Comp { ch: Vec<CompCh>, tmp: Vec<Vec<f32>>, sr: f32 },
    Mono { ch: Vec<CompCh>, filt: Vec<[Biquad; 2]>, key: Vec<[f32; MP]>, sr: f32 },
    Level { tp: Vec<Tp>, max: [f32; NSPK] },
    Loud { l: Loud, tp: Vec<Tp>, max: [f32; NSPK], sr: f32 },
    Bin { b: Bin, sr: f32 },
}

/// Parte del motore degli effetti multicanale (dentro `SurroundRt`).
#[derive(Default)]
pub struct FxRt {
    states: Vec<(u64, State)>,
    read: Reading,
}

impl FxRt {
    fn state(&mut self, uid: u64, make: impl FnOnce() -> State) -> &mut State {
        let i = match self.states.iter().position(|s| s.0 == uid) {
            Some(i) => i,
            None => {
                self.states.push((uid, make()));
                self.states.len() - 1
            }
        };
        &mut self.states[i].1
    }

    /// Elabora un effetto sui canali `lay` (buffer per `Spk::idx`); restituisce il nuovo layout.
    pub fn process(&mut self, fx: &MultiFx, lay: &[Spk], bufs: &mut [Vec<f32>], n: usize, sr: f32) -> Vec<Spk> {
        let uid = fx.uid();
        let reset = take_reset(uid);
        let mut read = std::mem::take(&mut self.read);
        read.layout.clear();
        read.layout.extend_from_slice(lay);
        match fx {
            MultiFx::SurroundCompressor { p, fmt, .. } => {
                let st = self.state(uid, || State::Comp { ch: vec![CompCh::default(); NSPK], tmp: vec![vec![0.0; n.max(crate::engine::BLOCK)]; NSPK * 2], sr });
                if let State::Comp { ch, tmp, sr: s0 } = st {
                    if *s0 != sr {
                        *s0 = sr;
                    }
                    for t in tmp.iter_mut() {
                        if t.len() < n {
                            t.resize(n, 0.0);
                        }
                    }
                    let plug: Vec<Spk> = fmt.map(|f| f.speakers().to_vec()).unwrap_or_else(|| lay.to_vec());
                    let (t1, _) = tmp.split_at_mut(NSPK);
                    conform(lay, &plug, bufs, t1, n);
                    surround_comp(p, &plug, bufs, ch, n, sr, &mut read.gr);
                    conform(&plug, lay, bufs, t1, n);
                }
            }
            MultiFx::MultiMono { kind, cfg, .. } => {
                let st = self.state(uid, || State::Mono { ch: vec![CompCh::default(); NSPK], filt: vec![[Biquad::default(); 2]; NSPK], key: vec![[f32::NAN; MP]; NSPK], sr });
                if let State::Mono { ch, filt, key, sr: s0 } = st {
                    if *s0 != sr {
                        *s0 = sr;
                        key.iter_mut().for_each(|k| *k = [f32::NAN; MP]);
                    }
                    multi_mono(*kind, cfg, lay, bufs, ch, filt, key, n, sr, &mut read.gr);
                }
            }
            MultiFx::LevelMeter { .. } => {
                let st = self.state(uid, || State::Level { tp: vec![Tp::default(); NSPK], max: [0.0; NSPK] });
                if let State::Level { tp, max } = st {
                    if reset {
                        *max = [0.0; NSPK];
                    }
                    for &s in lay {
                        let k = s.idx();
                        let (mut pk, mut t) = (0f32, 0f32);
                        for i in 0..n {
                            let x = bufs[k][i];
                            pk = pk.max(x.abs());
                            t = t.max(tp[k].run(x));
                        }
                        max[k] = max[k].max(t);
                        read.peak[k] = pk;
                        read.true_peak[k] = t;
                    }
                    read.max_tp = *max;
                }
            }
            MultiFx::LoudnessMeter { .. } => {
                let st = self.state(uid, || State::Loud { l: Loud::new(sr), tp: vec![Tp::default(); NSPK], max: [0.0; NSPK], sr });
                if let State::Loud { l, tp, max, sr: s0 } = st {
                    if reset || *s0 != sr {
                        *l = Loud::new(sr);
                        *max = [0.0; NSPK];
                        *s0 = sr;
                    }
                    let sub_len = (sr * 0.1) as usize;
                    for i in 0..n {
                        let mut e = 0f64;
                        for &s in lay {
                            let k = s.idx();
                            let x = bufs[k][i];
                            max[k] = max[k].max(tp[k].run(x));
                            let w = loudness_weight(s);
                            if w > 0.0 {
                                let kc = &mut l.k[k];
                                let y0 = kc.a.run(x);
                                let y = kc.b.run(y0);
                                e += w * (y as f64) * (y as f64);
                            }
                        }
                        l.acc += e;
                        l.cnt += 1;
                        if l.cnt >= sub_len.max(1) {
                            l.sub.push(l.acc / l.cnt as f64);
                            l.acc = 0.0;
                            l.cnt = 0;
                            let m = l.sub.len();
                            if m >= 4 {
                                l.blocks.push(l.sub[m - 4..].iter().sum::<f64>() / 4.0);
                            }
                            if m >= 30 {
                                l.st.push(l.sub[m - 30..].iter().sum::<f64>() / 30.0);
                            }
                            // Teniamo solo gli ultimi 3 s di sottoblocchi.
                            if m > 64 {
                                l.sub.drain(..m - 30);
                            }
                        }
                    }
                    let m = l.sub.len();
                    read.momentary = if m >= 4 { lufs(l.sub[m - 4..].iter().sum::<f64>() / 4.0) } else { -100.0 };
                    read.short_term = if m >= 30 { lufs(l.sub[m - 30..].iter().sum::<f64>() / 30.0) } else { read.momentary };
                    read.integrated = gated_integrated(&l.blocks);
                    read.range = loudness_range(&l.st);
                    read.max_tp = *max;
                }
            }
            MultiFx::SpatialMonitor { mode, .. } => {
                let st = self.state(uid, || State::Bin { b: Bin::new(sr), sr });
                if let State::Bin { b, sr: s0 } = st {
                    if *s0 != sr {
                        *b = Bin::new(sr);
                        *s0 = sr;
                    }
                    binaural(b, *mode, lay, bufs, n, sr);
                }
                publish(uid, &read);
                self.read = read;
                return vec![Spk::L, Spk::R];
            }
        }
        publish(uid, &read);
        self.read = read;
        lay.to_vec()
    }
}

/// Surround Compressor: rilevamento collegato per gruppo (Max) o di tutti i canali (Sum).
fn surround_comp(p: &SurComp, lay: &[Spk], bufs: &mut [Vec<f32>], ch: &mut [CompCh], n: usize, sr: f32, gr: &mut [f32; NSPK]) {
    let active: Vec<Spk> = lay.iter().copied().filter(|s| !p.bypassed(*s)).collect();
    for i in 0..n {
        let sum: f32 = if p.sum { active.iter().filter(|s| **s != Spk::Lfe).map(|s| bufs[s.idx()][i].abs()).sum() } else { 0.0 };
        // Livello del rilevatore per ogni gruppo (A…C) con Max.
        let mut gmax = [0f32; 4];
        for &s in &active {
            let g = p.group[s.idx()].min(3) as usize;
            if g > 0 {
                gmax[g] = gmax[g].max(bufs[s.idx()][i].abs());
            }
        }
        for &s in &active {
            let k = s.idx();
            let x = bufs[k][i];
            let g = p.group[k].min(3) as usize;
            let lfe = s == Spk::Lfe;
            let det = if p.sum && !lfe { sum } else if g > 0 { gmax[g] } else { x.abs() };
            let sec = if lfe { &p.lfe } else { &p.main };
            let gain = comp_step(&mut ch[k], det, p.thr[k], sec, p.circuit, sr);
            let mut y = x * gain * db_to_gain(p.out[k]);
            if p.circuit == 4 {
                // FET: leggera saturazione.
                y = y.tanh() * 0.98 + y * 0.02;
            }
            bufs[k][i] = limit(&mut ch[k], y, sec, sr);
        }
    }
    for &s in lay {
        gr[s.idx()] = if p.bypassed(s) { 0.0 } else { ch[s.idx()].gr };
    }
}

#[allow(clippy::too_many_arguments)]
fn multi_mono(kind: MonoKind, cfg: &MultiMono, lay: &[Spk], bufs: &mut [Vec<f32>], ch: &mut [CompCh], filt: &mut [[Biquad; 2]], key: &mut [[f32; MP]], n: usize, sr: f32, gr: &mut [f32; NSPK]) {
    let def = kind.defaults();
    for pane in cfg.panes(lay) {
        let on: Vec<Spk> = pane.iter().copied().filter(|s| cfg.is_on(*s)).collect();
        if on.is_empty() {
            continue;
        }
        match kind {
            MonoKind::Compressor => {
                let sec = |p: &[f32; MP]| CompSection { ratio: p[1], knee: p[5], attack: p[2], release: p[3], auto: false, limiter: false, lim_db: 0.0 };
                for i in 0..n {
                    // Il rilevatore dei canali collegati reagisce come un'unica unità.
                    let det = on.iter().map(|s| bufs[s.idx()][i].abs()).fold(0f32, f32::max);
                    for &s in &on {
                        let k = s.idx();
                        let p = cfg.params.get(k).copied().unwrap_or(def);
                        let g = comp_step(&mut ch[k], det, p[0], &sec(&p), 0, sr);
                        bufs[k][i] *= g * db_to_gain(p[4]);
                    }
                }
                for &s in &on {
                    gr[s.idx()] = ch[s.idx()].gr;
                }
            }
            MonoKind::Filter => {
                for &s in &on {
                    let k = s.idx();
                    let p = cfg.params.get(k).copied().unwrap_or(def);
                    if key[k] != p {
                        filt[k] = [Biquad::highpass(sr, p[1], p[5]), Biquad::lowpass(sr, p[3], p[5])];
                        key[k] = p;
                    }
                    let g = db_to_gain(p[4]);
                    let (hp, lp) = (p[0] >= 0.5, p[2] >= 0.5);
                    for v in bufs[k][..n].iter_mut() {
                        let mut x = *v;
                        if hp {
                            x = filt[k][0].run(x);
                        }
                        if lp {
                            x = filt[k][1].run(x);
                        }
                        *v = x * g;
                    }
                }
            }
        }
    }
}

/// Rendering binaurale del mix surround: ogni altoparlante diventa una sorgente virtuale
/// (ritardo interaurale, attenuazione e ombra acustica dell'orecchio lontano, ombra del
/// padiglione per i posteriori); Film aggiunge le prime riflessioni della stanza.
fn binaural(b: &mut Bin, mode: u8, lay: &[Spk], bufs: &mut [Vec<f32>], n: usize, sr: f32) {
    let mut l = vec![0f32; n];
    let mut r = vec![0f32; n];
    let refl = (sr * 0.011) as usize;
    let norm = 1.0 / (lay.iter().filter(|s| **s != Spk::Lfe).count().max(1) as f32).sqrt().max(1.0) * std::f32::consts::SQRT_2;
    for &s in lay {
        let k = s.idx();
        if s == Spk::Lfe {
            for i in 0..n {
                let v = bufs[k][i] * 0.707;
                l[i] += v;
                r[i] += v;
            }
            continue;
        }
        let (_, far, gn, gf, _, left) = hrtf_params(s, sr);
        let rear = s.real_angle().0.abs() > 100.0;
        for i in 0..n {
            let mut x = bufs[k][i] * norm;
            if rear {
                x = b.rear[k].run(x);
            }
            b.lines[k].push(x);
            let near = b.lines[k].tap(0) * gn;
            let farv = b.lp[k][0].run(b.lines[k].tap(far)) * gf;
            let mut room = 0.0;
            if mode == 1 {
                room = b.lines[k].tap(refl) * 0.25;
            }
            let (a, c) = if left { (near, farv) } else { (farv, near) };
            l[i] += a + room;
            r[i] += c + room;
        }
    }
    for s in sur::ALL_SPK {
        bufs[s.idx()][..n].iter_mut().for_each(|v| *v = 0.0);
    }
    bufs[Spk::L.idx()][..n].copy_from_slice(&l);
    bufs[Spk::R.idx()][..n].copy_from_slice(&r);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surround::SurroundFormat as F;

    fn bufs(n: usize) -> Vec<Vec<f32>> {
        vec![vec![0.0; n]; NSPK]
    }

    #[test]
    fn formati_dei_plugin() {
        let c = Caps::EFFECT;
        // Canale mono con uscita stereo: solo Mono; con uscita surround anche Mono→5.1 se il
        // plug-in sa uscire in surround.
        assert_eq!(formats(c, ChanFmt::Mono, F::F51, false, false), vec![PlugFormat::Mono]);
        let rev = Caps { to_surround: true, mono_to_stereo: true, ..c };
        assert_eq!(formats(rev, ChanFmt::Mono, F::F71, true, false), vec![PlugFormat::Mono, PlugFormat::MonoToStereo, PlugFormat::MonoToSurround(F::F71)]);
        assert_eq!(PlugFormat::StereoToSurround(F::F71).name(), "Stereo→7.1");
        // Canale surround: nativo se supportato, altrimenti Multi Mono.
        assert_eq!(formats(c, ChanFmt::Surround(F::F51), F::F51, true, false), vec![PlugFormat::MultiMono(F::F51)]);
        let sc = FxChoice::SurroundCompressor.caps();
        assert_eq!(formats(sc, ChanFmt::Surround(F::F71), F::F71, true, false), vec![PlugFormat::Surround(F::F71)]);
        // Fino a 7.1: niente 7.1.4 nativo; con Opzione-clic i formati inferiori (down/upmix).
        assert!(formats(sc, ChanFmt::Surround(F::F714), F::F714, true, false).is_empty());
        let all = formats(sc, ChanFmt::Surround(F::F714), F::F714, true, true);
        assert!(all.contains(&PlugFormat::Surround(F::F71)) && all.contains(&PlugFormat::Surround(F::Quad)));
        // Strumenti: stereo predefinito, poi mono e il formato del progetto.
        let ins = Caps { instrument: true, surround: SurCap::UpTo71, ..c };
        assert_eq!(formats(ins, ChanFmt::Stereo, F::F51, false, false), vec![PlugFormat::Stereo, PlugFormat::Mono, PlugFormat::Surround(F::F51)]);
        assert_eq!(PlugFormat::MultiMono(F::F51).output(ChanFmt::Surround(F::F51)), ChanFmt::Surround(F::F51));
        assert_eq!(PlugFormat::MonoToStereo.output(ChanFmt::Mono), ChanFmt::Stereo);
    }

    #[test]
    fn downmix_e_upmix_automatici() {
        // Plug-in quadrifonico in un bus 5.1: il centrale ripiega su L/R, l'LFE si perde.
        let n = 4;
        let mut b = bufs(n);
        let mut t = bufs(n);
        b[Spk::C.idx()] = vec![1.0; n];
        b[Spk::Ls.idx()] = vec![0.5; n];
        conform(F::F51.speakers(), F::Quad.speakers(), &mut b, &mut t, n);
        assert!(b[Spk::L.idx()][0] > 0.3 && b[Spk::R.idx()][0] > 0.3);
        assert_eq!(b[Spk::C.idx()][0], 0.0);
        assert!(b[Spk::Ls.idx()][0] >= 0.5 - 1e-6 && b[Spk::L.idx()][0] > b[Spk::Ls.idx()][0] - 0.5);
        let ls = b[Spk::Ls.idx()][0];
        conform(F::Quad.speakers(), F::F51.speakers(), &mut b, &mut t, n);
        assert!((b[Spk::Ls.idx()][0] - ls).abs() < 1e-6 && b[Spk::C.idx()][0] == 0.0 && b[Spk::Lfe.idx()][0] == 0.0);
    }

    #[test]
    fn multi_mono_preconfigurato_ed_etichette() {
        let lay = F::F51.speakers();
        let m = MultiMono::preconfigured(lay, true, MonoKind::Filter.defaults());
        let panes = m.panes(lay);
        let labels: Vec<String> = panes.iter().map(|p| m.pane_label(p, lay)).collect();
        assert_eq!(labels, vec!["L-R", "Ls-Rs", "C", "LFE"]);
        // Tutto nello stesso gruppo: un solo pulsante "Surround".
        let mut a = m.clone();
        for s in lay {
            a.set_link(*s, 1, lay, MonoKind::Filter.defaults());
        }
        assert_eq!(a.panes(lay).len(), 1);
        assert_eq!(a.pane_label(&a.panes(lay)[0], lay), "Surround");
        // Gruppo L R Ls Rs C: L-R|Ls-Rs|C; senza Ls: L-R|Rs|C.
        let mut b = MultiMono::preconfigured(lay, true, MonoKind::Filter.defaults());
        for s in [Spk::L, Spk::R, Spk::Ls, Spk::Rs, Spk::C] {
            b.set_link(s, 3, lay, MonoKind::Filter.defaults());
        }
        let p = b.panes(lay);
        assert_eq!(b.pane_label(&p[0], lay), "L-R|Ls-Rs|C");
        b.set_link(Spk::Ls, 0, lay, MonoKind::Filter.defaults());
        let p = b.panes(lay);
        assert_eq!(b.pane_label(&p[0], lay), "L-R|Rs|C");
        assert!(p.iter().any(|x| x == &vec![Spk::Ls]));
        // Senza istanze stereo: tutti mono.
        let mo = MultiMono::preconfigured(lay, false, MonoKind::Filter.defaults());
        assert_eq!(mo.panes(lay).len(), 6);
    }

    #[test]
    fn collegamento_couple_e_on_off() {
        let lay = F::F51.speakers();
        let d = MonoKind::Filter.defaults();
        let mut m = MultiMono::preconfigured(lay, true, d);
        // Valori diversi per C e LFE (canali separati).
        let pc = vec![Spk::C];
        let mut v = m.pane_values(&pc, d);
        v[4] = 6.0;
        m.edit(&pc, lay, m.pane_values(&pc, d), v, d);
        assert_eq!(m.params[Spk::C.idx()][4], 6.0);
        assert_eq!(m.params[Spk::L.idx()][4], 0.0);
        // Modifica del gruppo L-R: vale per L e R, non per gli altri.
        let plr = vec![Spk::L, Spk::R];
        let mut w = m.pane_values(&plr, d);
        w[3] = 500.0;
        m.edit(&plr, lay, m.pane_values(&plr, d), w, d);
        assert_eq!(m.params[Spk::R.idx()][3], 500.0);
        assert_eq!(m.params[Spk::Ls.idx()][3], 120.0);
        // Chi entra in un gruppo esistente ne adotta i valori.
        m.set_link(Spk::C, 1, lay, d);
        assert_eq!(m.params[Spk::C.idx()][3], 500.0);
        assert_eq!(m.params[Spk::C.idx()][4], 0.0);
        // Gruppo nuovo con due canali: vale il canale sinistro (anteriore).
        let mut q = MultiMono::preconfigured(lay, false, d);
        q.params[Spk::Ls.idx()][1] = 300.0;
        q.params[Spk::Rs.idx()][1] = 900.0;
        q.set_link(Spk::Rs, 4, lay, d);
        q.set_link(Spk::Ls, 4, lay, d);
        assert_eq!(q.params[Spk::Rs.idx()][1], 300.0);
        // Couple: solo il parametro cambiato va a tutte le istanze.
        m.couple = true;
        let pl = vec![Spk::Lfe];
        let mut z = m.pane_values(&pl, d);
        z[1] = 40.0;
        m.edit(&pl, lay, m.pane_values(&pl, d), z, d);
        assert!(lay.iter().all(|s| m.params[s.idx()][1] == 40.0));
        assert_eq!(m.params[Spk::L.idx()][3], 500.0);
        // Effect On/Off: grigio su tutti i canali del gruppo.
        m.toggle_on(Spk::R, lay);
        assert!(!m.is_on(Spk::L) && !m.is_on(Spk::C) && m.is_on(Spk::Ls));
    }

    #[test]
    fn multi_mono_elabora_per_gruppo() {
        let lay = F::F51.speakers();
        let k = MonoKind::Filter;
        let d = k.defaults();
        let mut m = MultiMono::preconfigured(lay, true, d);
        // Guadagno +6 dB solo sul centrale; LFE spento (bypass).
        m.params[Spk::C.idx()][4] = 6.0206;
        m.params[Spk::Lfe.idx()][4] = -24.0;
        m.toggle_on(Spk::Lfe, lay);
        let fx = MultiFx::MultiMono { uid: 9001, kind: k, cfg: m };
        let n = 64;
        let mut b = bufs(n);
        for s in lay {
            b[s.idx()] = vec![0.5; n];
        }
        let mut rt = FxRt::default();
        rt.process(&fx, lay, &mut b, n, 48000.0);
        assert!((b[Spk::C.idx()][10] - 1.0).abs() < 1e-3);
        assert!((b[Spk::L.idx()][10] - 0.5).abs() < 1e-6);
        assert!((b[Spk::Lfe.idx()][10] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn filtro_passa_basso_lfe() {
        // Suggerimento del manuale: passa-basso a 120 Hz sull'LFE.
        let lay = F::F51.speakers();
        let k = MonoKind::Filter;
        let mut m = MultiMono::preconfigured(lay, true, k.defaults());
        m.params[Spk::Lfe.idx()][2] = 1.0;
        let fx = MultiFx::MultiMono { uid: 9002, kind: k, cfg: m };
        let sr = 48000.0;
        let n = 4800;
        let mut b = bufs(n);
        for i in 0..n {
            let v = (i as f32 * 2.0 * std::f32::consts::PI * 2000.0 / sr).sin();
            b[Spk::Lfe.idx()][i] = v;
            b[Spk::L.idx()][i] = v;
        }
        FxRt::default().process(&fx, lay, &mut b, n, sr);
        let rms = |v: &[f32]| (v[n / 2..].iter().map(|x| x * x).sum::<f32>() / (n / 2) as f32).sqrt();
        assert!(rms(&b[Spk::Lfe.idx()]) < 0.01);
        assert!(rms(&b[Spk::L.idx()]) > 0.6);
    }

    fn sine(n: usize, f: f32, a: f32, sr: f32) -> Vec<f32> {
        (0..n).map(|i| a * (i as f32 * 2.0 * std::f32::consts::PI * f / sr).sin()).collect()
    }

    #[test]
    fn surround_compressor_gruppi_e_rilevamento() {
        let sr = 48000.0;
        let lay = F::F51.speakers();
        let n = 9600;
        let run = |p: &SurComp| {
            let mut b = bufs(n);
            b[Spk::L.idx()] = sine(n, 500.0, 1.0, sr);
            b[Spk::R.idx()] = sine(n, 500.0, 0.05, sr);
            b[Spk::C.idx()] = sine(n, 500.0, 0.05, sr);
            let fx = MultiFx::SurroundCompressor { uid: 0, p: p.clone(), fmt: None };
            FxRt::default().process(&fx, lay, &mut b, n, sr);
            let pk = |s: Spk| b[s.idx()][n - 2000..].iter().fold(0f32, |a, v| a.max(v.abs()));
            (pk(Spk::L), pk(Spk::R), pk(Spk::C))
        };
        let mut p = SurComp::default();
        p.main.ratio = 8.0;
        let (l, r, c) = run(&p);
        assert!(l < 0.6, "L compresso: {l}");
        assert!((r - 0.05).abs() < 0.005 && (c - 0.05).abs() < 0.005);
        // L e R nel gruppo A: il rilevatore collegato comprime anche R.
        p.group[Spk::L.idx()] = 1;
        p.group[Spk::R.idx()] = 1;
        let (_, r2, c2) = run(&p);
        assert!(r2 < 0.035, "R collegato: {r2}");
        assert!((c2 - 0.05).abs() < 0.005);
        // Sum: tutti i canali principali reagiscono al livello combinato.
        p.group = [0; NSPK];
        p.sum = true;
        let (_, _, c3) = run(&p);
        assert!(c3 < 0.035);
        // Soglia e uscita di un gruppo si muovono insieme; Ctrl+Alt sgancia.
        let mut q = SurComp::default();
        q.group[Spk::Ls.idx()] = 2;
        q.group[Spk::Rs.idx()] = 2;
        q.set_thr(Spk::Ls, -30.0, false);
        assert_eq!(q.thr[Spk::Rs.idx()], -30.0);
        q.set_out(Spk::Rs, 3.0, true);
        assert_eq!(q.out[Spk::Ls.idx()], 0.0);
        q.toggle_bypass(Spk::Ls);
        assert!(q.bypassed(Spk::Rs) && !q.bypassed(Spk::L));
        // Uscita e limitatore.
        let mut o = SurComp::default();
        o.thr = [0.0; NSPK];
        o.out[Spk::R.idx()] = 6.0206;
        let (_, r4, _) = run(&o);
        assert!((r4 - 0.1).abs() < 0.01);
        o.main.limiter = true;
        o.main.lim_db = -12.0;
        let (l5, _, _) = run(&o);
        assert!(l5 < 0.3);
        // Il tipo di circuito cambia il suono.
        let mut f = p.clone();
        f.circuit = 4;
        assert_ne!(run(&f).0, run(&p).0);
    }

    #[test]
    fn surround_compressor_in_formato_inferiore() {
        // 7.1 in un bus 7.1.4 (Opzione-clic): i canali in alto vengono ripiegati.
        let lay = F::F714.speakers();
        let n = 128;
        let mut b = bufs(n);
        b[Spk::Lt.idx()] = vec![0.1; n];
        let fx = FxChoice::SurroundCompressor.make(1, PlugFormat::Surround(F::F71), lay);
        assert!(matches!(fx, MultiFx::SurroundCompressor { fmt: Some(F::F71), .. }));
        FxRt::default().process(&fx, lay, &mut b, n, 48000.0);
        assert_eq!(b[Spk::Lt.idx()][n - 1], 0.0);
        assert!(b[Spk::L.idx()][n - 1].abs() > 0.01);
    }

    #[test]
    fn loudness_bs1770() {
        let sr = 48000.0;
        let n = (sr * 4.0) as usize;
        let lay = F::F51.speakers();
        // Sinusoide 997 Hz a 0 dBFS su un canale frontale: −3,01 LUFS.
        let mut b = bufs(n);
        b[Spk::L.idx()] = sine(n, 997.0, 1.0, sr);
        let fx = MultiFx::LoudnessMeter { uid: 777 };
        let mut rt = FxRt::default();
        for c in 0..n / 480 {
            let mut blk: Vec<Vec<f32>> = b.iter().map(|v| v[c * 480..(c + 1) * 480].to_vec()).collect();
            rt.process(&fx, lay, &mut blk, 480, sr);
        }
        let r = reading(777).unwrap();
        assert!((r.integrated + 3.01).abs() < 0.1, "I = {}", r.integrated);
        assert!((r.momentary + 3.01).abs() < 0.1 && (r.short_term + 3.01).abs() < 0.1);
        assert!(r.max_tp[Spk::L.idx()] > 0.99);
        // Surround posteriore pesato 1,41 (+1,5 dB); LFE escluso.
        assert!((loudness_weight(Spk::Ls) - 1.41).abs() < 1e-9 && loudness_weight(Spk::Lfe) == 0.0 && loudness_weight(Spk::C) == 1.0);
        // Gating: un silenzio non abbassa l'integrato.
        let blocks = vec![0.5, 0.5, 0.0, 0.0];
        assert!((gated_integrated(&blocks) - lufs(0.5)).abs() < 1e-4);
        // Range: P95 − P10.
        let st: Vec<f64> = (0..100).map(|i| 10f64.powf((-20.0 + i as f64 * 0.1 + 0.691) / 10.0)).collect();
        assert!((loudness_range(&st) - 8.5).abs() < 0.2);
        // Azzeramento.
        reset(777);
        let mut blk = bufs(480);
        rt.process(&fx, lay, &mut blk, 480, sr);
        assert!(reading(777).unwrap().integrated <= -70.0);
    }

    #[test]
    fn level_meter_true_peak() {
        let sr = 48000.0;
        let lay = F::F714.speakers();
        let n = 4800;
        let mut b = bufs(n);
        // Sinusoide a fs/4 sfasata di 45°: i campioni sono a 0,707 ma il picco reale è 1.
        b[Spk::Rts.idx()] = (0..n).map(|i| (i as f32 * std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_4).sin()).collect();
        let fx = MultiFx::LevelMeter { uid: 778 };
        FxRt::default().process(&fx, lay, &mut b, n, sr);
        let r = reading(778).unwrap();
        assert!((r.peak[Spk::Rts.idx()] - 0.7071).abs() < 1e-3);
        assert!(r.true_peak[Spk::Rts.idx()] > 0.9, "tp {}", r.true_peak[Spk::Rts.idx()]);
        assert_eq!(r.layout.len(), 12);
    }

    #[test]
    fn monitoraggio_binaurale() {
        let sr = 48000.0;
        let lay = F::F51.speakers();
        let n = 2400;
        let mut b = bufs(n);
        // Impulso sul surround sinistro: arriva prima e più forte all'orecchio sinistro.
        b[Spk::Ls.idx()][100] = 1.0;
        let fx = MultiFx::SpatialMonitor { uid: 779, mode: 0 };
        let mut rt = FxRt::default();
        let out = rt.process(&fx, lay, &mut b, n, sr);
        assert_eq!(out, vec![Spk::L, Spk::R]);
        let first = |v: &[f32]| v.iter().position(|x| x.abs() > 1e-4).unwrap();
        let (l, r) = (&b[Spk::L.idx()], &b[Spk::R.idx()]);
        assert!(first(l) < first(r));
        let e = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>();
        assert!(e(l) > e(r) * 2.0);
        assert_eq!(b[Spk::Ls.idx()][100], 0.0);
        // Film aggiunge le riflessioni.
        let mut b2 = bufs(n);
        b2[Spk::C.idx()][100] = 1.0;
        FxRt::default().process(&MultiFx::SpatialMonitor { uid: 780, mode: 1 }, lay, &mut b2, n, sr);
        let refl = 100 + (sr * 0.011) as usize;
        assert!(b2[Spk::L.idx()][refl].abs() > 0.05);
    }

    #[test]
    fn serializzazione() {
        let fx = FxChoice::MultiMono(MonoKind::Compressor).make(5, PlugFormat::MultiMono(F::F51), F::F51.speakers());
        let j = serde_json::to_string(&fx).unwrap();
        let b: MultiFx = serde_json::from_str(&j).unwrap();
        assert_eq!(b, fx);
        assert_eq!(fx.name(), format!("{} (Multi Mono)", MonoKind::Compressor.name()));
    }
}
