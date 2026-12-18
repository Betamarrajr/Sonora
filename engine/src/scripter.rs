//! Interprete JavaScript ridotto per il plug-in Scripter (API MIDI di Logic).
//!
//! Copre il linguaggio usato dagli script del Scripter: dichiarazioni `var`,
//! funzioni, `if`/`while`/`for`/`for…in`, operatori aritmetici e logici, array,
//! oggetti, `new`, `instanceof`, più gli oggetti e le funzioni dell'API MIDI
//! (`NoteOn`, `NoteOff`, `ControlChange`, `PitchBend`, `ChannelPressure`,
//! `PolyPressure`, `ProgramChange`, `HandleMIDI`, `ProcessMIDI`,
//! `ParameterChanged`, `Reset`, `GetParameter`, `SetParameter`, `GetTimingInfo`,
//! `Trace`, `Math`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::plugin::MidiMsg;

// ───────────────────────────── valori ─────────────────────────────

pub type Scope = Rc<RefCell<HashMap<String, Val>>>;

/// Valore del linguaggio.
#[derive(Clone)]
pub enum Val {
    Undef,
    Null,
    Num(f64),
    Str(Rc<String>),
    Bool(bool),
    Arr(Rc<RefCell<Vec<Val>>>),
    Obj(Rc<RefCell<HashMap<String, Val>>>),
    Ev(Rc<RefCell<EventObj>>),
    Fn(Rc<Func>),
    /// Funzione dell'ambiente (identificata dal nome).
    Native(String),
    /// Classe di evento (`new NoteOn`).
    Class(&'static str),
}

impl Val {
    pub fn num(n: f64) -> Val {
        Val::Num(n)
    }
    pub fn str(s: impl Into<String>) -> Val {
        Val::Str(Rc::new(s.into()))
    }
    fn truthy(&self) -> bool {
        match self {
            Val::Undef | Val::Null => false,
            Val::Bool(b) => *b,
            Val::Num(n) => *n != 0.0 && !n.is_nan(),
            Val::Str(s) => !s.is_empty(),
            _ => true,
        }
    }
    fn number(&self) -> f64 {
        match self {
            Val::Num(n) => *n,
            Val::Bool(b) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            Val::Str(s) => s.trim().parse::<f64>().unwrap_or(f64::NAN),
            Val::Null => 0.0,
            _ => f64::NAN,
        }
    }
    fn display(&self) -> String {
        match self {
            Val::Undef => "undefined".into(),
            Val::Null => "null".into(),
            Val::Num(n) => fmt_num(*n),
            Val::Str(s) => (**s).clone(),
            Val::Bool(b) => b.to_string(),
            Val::Arr(a) => {
                let items: Vec<String> = a.borrow().iter().map(|v| v.display()).collect();
                items.join(",")
            }
            Val::Obj(_) => "[object Object]".into(),
            Val::Ev(e) => e.borrow().to_string(),
            Val::Fn(f) => format!("function {}() {{ [codice] }}", f.name),
            Val::Native(n) => format!("function {n}() {{ [nativa] }}"),
            Val::Class(c) => format!("function {c}() {{ [classe] }}"),
        }
    }
}

fn fmt_num(n: f64) -> String {
    if n == n.trunc() && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        let s = format!("{n:.6}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Funzione definita dallo script.
pub struct Func {
    pub name: String,
    pub params: Vec<String>,
    pub body: Rc<Stmt>,
    pub scope: Scope,
}

/// Evento MIDI visto dallo script.
pub struct EventObj {
    pub class: &'static str,
    pub fields: HashMap<String, Val>,
    pub sent: bool,
    pub children: Vec<EventObj>,
}

impl EventObj {
    fn new(class: &'static str) -> EventObj {
        EventObj { class, fields: HashMap::new(), sent: false, children: Vec::new() }
    }
    fn get(&self, k: &str) -> Option<Val> {
        match k {
            "data1" => self.fields.get("number").cloned().or_else(|| self.fields.get("pitch").cloned()),
            "data2" => self.fields.get("value").cloned().or_else(|| self.fields.get("velocity").cloned()),
            "isRealtime" => Some(Val::Bool(false)),
            "beatPos" => self.fields.get("beatPos").cloned().or(Some(Val::Num(0.0))),
            _ => self.fields.get(k).cloned(),
        }
    }
    fn set(&mut self, k: &str, v: Val) {
        let key = match k {
            "data1" => "number",
            "data2" => "value",
            _ => k,
        };
        self.fields.insert(key.to_string(), v);
    }
    fn to_string(&self) -> String {
        let mut keys: Vec<&String> = self.fields.keys().collect();
        keys.sort();
        let body: Vec<String> = keys.iter().map(|k| format!("{k}:{}", self.fields[*k].display())).collect();
        format!("[{}{}]", self.class, if body.is_empty() { String::new() } else { format!(" {{{}}}", body.join(", ")) })
    }
    fn number(&self) -> f64 {
        self.fields.get("number").map(|v| v.number()).unwrap_or(0.0)
    }
    fn value(&self) -> f64 {
        self.fields.get("value").or_else(|| self.fields.get("velocity")).map(|v| v.number()).unwrap_or(0.0)
    }
    fn pitch(&self) -> f64 {
        self.fields.get("pitch").map(|v| v.number()).unwrap_or(60.0)
    }
}

// ───────────────────────────── AST ─────────────────────────────

pub enum Stmt {
    Expr(Rc<Expr>),
    Var(Vec<(String, Option<Rc<Expr>>)>),
    Func(String, Vec<String>, Rc<Stmt>),
    Return(Option<Rc<Expr>>),
    If(Rc<Expr>, Rc<Stmt>, Option<Rc<Stmt>>),
    While(Rc<Expr>, Rc<Stmt>),
    DoWhile(Rc<Stmt>, Rc<Expr>),
    For(Option<Rc<Stmt>>, Option<Rc<Expr>>, Option<Rc<Expr>>, Rc<Stmt>),
    ForIn(String, Rc<Expr>, Rc<Stmt>),
    Block(Vec<Rc<Stmt>>),
    Break,
    Continue,
    Empty,
}

pub enum Expr {
    Lit(Val),
    Ident(String),
    Arr(Vec<Rc<Expr>>),
    Obj(Vec<(String, Rc<Expr>)>),
    Member(Rc<Expr>, String),
    Index(Rc<Expr>, Rc<Expr>),
    Call(Rc<Expr>, Vec<Rc<Expr>>),
    New(Rc<Expr>, Vec<Rc<Expr>>),
    Assign(Rc<Expr>, Rc<Expr>),
    Compound(String, Rc<Expr>, Rc<Expr>),
    Bin(String, Rc<Expr>, Rc<Expr>),
    Un(String, Rc<Expr>),
    Cond(Rc<Expr>, Rc<Expr>, Rc<Expr>),
    InstanceOf(Rc<Expr>, Rc<Expr>),
    /// `x++` / `x--` (0 = prefisso, 1 = suffisso).
    Inc(Rc<Expr>, f64, u8),
}

// ───────────────────────────── lessico ─────────────────────────────

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Ident(String),
    Num(f64),
    Str(String),
    Punct(String),
    Eof,
}

fn lex(src: &str) -> Result<Vec<Tok>, String> {
    let b: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < b.len() {
        let c = b[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '/' && i + 1 < b.len() && b[i + 1] == '/' {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && i + 1 < b.len() && b[i + 1] == '*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(b.len());
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && i + 1 < b.len() && b[i + 1].is_ascii_digit()) {
            let start = i;
            if c == '0' && i + 1 < b.len() && (b[i + 1] == 'x' || b[i + 1] == 'X') {
                i += 2;
                while i < b.len() && b[i].is_ascii_hexdigit() {
                    i += 1;
                }
                let s: String = b[start + 2..i].iter().collect();
                let v = u64::from_str_radix(&s, 16).map_err(|_| format!("numero esadecimale non valido: {s}"))?;
                out.push(Tok::Num(v as f64));
                continue;
            }
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == '.') {
                i += 1;
            }
            if i < b.len() && (b[i] == 'e' || b[i] == 'E') {
                i += 1;
                if i < b.len() && (b[i] == '+' || b[i] == '-') {
                    i += 1;
                }
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let s: String = b[start..i].iter().collect();
            out.push(Tok::Num(s.parse().map_err(|_| format!("numero non valido: {s}"))?));
            continue;
        }
        if c == '"' || c == '\'' {
            let quote = c;
            i += 1;
            let mut s = String::new();
            while i < b.len() && b[i] != quote {
                if b[i] == '\\' && i + 1 < b.len() {
                    i += 1;
                    s.push(match b[i] {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        '0' => '\0',
                        other => other,
                    });
                } else {
                    s.push(b[i]);
                }
                i += 1;
            }
            if i >= b.len() {
                return Err("stringa non chiusa".into());
            }
            i += 1;
            out.push(Tok::Str(s));
            continue;
        }
        if c == '`' {
            i += 1;
            let mut s = String::new();
            while i < b.len() && b[i] != '`' {
                s.push(b[i]);
                i += 1;
            }
            i += 1;
            out.push(Tok::Str(s));
            continue;
        }
        if c.is_alphabetic() || c == '_' || c == '$' {
            let start = i;
            while i < b.len() && (b[i].is_alphanumeric() || b[i] == '_' || b[i] == '$') {
                i += 1;
            }
            out.push(Tok::Ident(b[start..i].iter().collect()));
            continue;
        }
        // Operatori (i più lunghi per primi).
        let rest: String = b[i..].iter().take(4).collect();
        let mut matched = None;
        for op in ["===", "!==", "**=", ">>>", "<<=", ">>=", "==", "!=", "<=", ">=", "&&", "||", "++", "--", "+=", "-=", "*=", "/=", "%=", "<<", ">>", "=>", "**"] {
            if rest.starts_with(op) {
                matched = Some(op);
                break;
            }
        }
        if let Some(op) = matched {
            i += op.len();
            out.push(Tok::Punct(op.into()));
            continue;
        }
        i += 1;
        out.push(Tok::Punct(c.to_string()));
    }
    out.push(Tok::Eof);
    Ok(out)
}

// ───────────────────────────── sintassi ─────────────────────────────

struct Parser {
    t: Vec<Tok>,
    p: usize,
}

impl Parser {
    fn peek(&self) -> &Tok {
        self.t.get(self.p).unwrap_or(&Tok::Eof)
    }
    fn peek2(&self) -> &Tok {
        self.t.get(self.p + 1).unwrap_or(&Tok::Eof)
    }
    fn next(&mut self) -> Tok {
        let t = self.peek().clone();
        self.p += 1;
        t
    }
    fn eat(&mut self, s: &str) -> bool {
        if let Tok::Punct(p) = self.peek() {
            if p == s {
                self.p += 1;
                return true;
            }
        }
        false
    }
    fn eat_kw(&mut self, s: &str) -> bool {
        if let Tok::Ident(p) = self.peek() {
            if p == s {
                self.p += 1;
                return true;
            }
        }
        false
    }
    fn expect(&mut self, s: &str) -> Result<(), String> {
        if self.eat(s) {
            Ok(())
        } else {
            Err(format!("atteso «{s}», trovato {:?}", self.peek()))
        }
    }
    fn ident(&mut self) -> Result<String, String> {
        match self.next() {
            Tok::Ident(s) => Ok(s),
            t => Err(format!("atteso un nome, trovato {t:?}")),
        }
    }

    fn program(&mut self) -> Result<Vec<Rc<Stmt>>, String> {
        let mut out = Vec::new();
        while *self.peek() != Tok::Eof {
            out.push(self.stmt()?);
        }
        Ok(out)
    }

    fn block(&mut self) -> Result<Rc<Stmt>, String> {
        self.expect("{")?;
        let mut v = Vec::new();
        while !self.eat("}") {
            if *self.peek() == Tok::Eof {
                return Err("blocco non chiuso".into());
            }
            v.push(self.stmt()?);
        }
        Ok(Rc::new(Stmt::Block(v)))
    }

    fn stmt(&mut self) -> Result<Rc<Stmt>, String> {
        if self.eat(";") {
            return Ok(Rc::new(Stmt::Empty));
        }
        if self.eat("{") {
            self.p -= 1;
            return self.block();
        }
        if self.eat_kw("var") || self.eat_kw("let") || self.eat_kw("const") {
            let mut list = Vec::new();
            loop {
                let name = self.ident()?;
                let init = if self.eat("=") { Some(self.expr()?) } else { None };
                list.push((name, init));
                if !self.eat(",") {
                    break;
                }
            }
            self.eat(";");
            return Ok(Rc::new(Stmt::Var(list)));
        }
        if self.eat_kw("function") {
            let name = self.ident()?;
            self.expect("(")?;
            let mut params = Vec::new();
            if !self.eat(")") {
                loop {
                    params.push(self.ident()?);
                    if !self.eat(",") {
                        break;
                    }
                }
                self.expect(")")?;
            }
            let body = self.block()?;
            return Ok(Rc::new(Stmt::Func(name, params, body)));
        }
        if self.eat_kw("return") {
            let e = if self.eat(";") || *self.peek() == Tok::Eof || matches!(self.peek(), Tok::Punct(p) if p == "}") {
                None
            } else {
                let e = self.expr()?;
                self.eat(";");
                Some(e)
            };
            return Ok(Rc::new(Stmt::Return(e)));
        }
        if self.eat_kw("if") {
            self.expect("(")?;
            let cond = self.expr()?;
            self.expect(")")?;
            let then = self.stmt()?;
            let els = if self.eat_kw("else") { Some(self.stmt()?) } else { None };
            return Ok(Rc::new(Stmt::If(cond, then, els)));
        }
        if self.eat_kw("while") {
            self.expect("(")?;
            let cond = self.expr()?;
            self.expect(")")?;
            let body = self.stmt()?;
            return Ok(Rc::new(Stmt::While(cond, body)));
        }
        if self.eat_kw("do") {
            let body = self.stmt()?;
            if !self.eat_kw("while") {
                return Err("atteso «while» dopo «do»".into());
            }
            self.expect("(")?;
            let cond = self.expr()?;
            self.expect(")")?;
            self.eat(";");
            return Ok(Rc::new(Stmt::DoWhile(body, cond)));
        }
        if self.eat_kw("for") {
            self.expect("(")?;
            // for (var x in y)
            if let Tok::Ident(k) = self.peek().clone() {
                if k == "var" || k == "let" {
                    if let Tok::Ident(n) = self.peek2().clone() {
                        // guarda oltre il nome
                        let save = self.p;
                        self.p += 2;
                        if self.eat_kw("in") {
                            let obj = self.expr()?;
                            self.expect(")")?;
                            let body = self.stmt()?;
                            return Ok(Rc::new(Stmt::ForIn(n, obj, body)));
                        }
                        self.p = save;
                    }
                }
            }
            let init = if self.eat(";") {
                None
            } else {
                Some(self.stmt()?)
            };
            let cond = if self.eat(";") {
                None
            } else {
                let c = self.expr()?;
                self.expect(";")?;
                Some(c)
            };
            let step = if self.eat(")") {
                None
            } else {
                let s = self.expr()?;
                self.expect(")")?;
                Some(s)
            };
            let body = self.stmt()?;
            return Ok(Rc::new(Stmt::For(init, cond, step, body)));
        }
        if self.eat_kw("break") {
            self.eat(";");
            return Ok(Rc::new(Stmt::Break));
        }
        if self.eat_kw("continue") {
            self.eat(";");
            return Ok(Rc::new(Stmt::Continue));
        }
        let e = self.expr()?;
        self.eat(";");
        Ok(Rc::new(Stmt::Expr(e)))
    }

    fn expr(&mut self) -> Result<Rc<Expr>, String> {
        let mut e = self.assign()?;
        if self.eat("?") {
            let a = self.assign()?;
            self.expect(":")?;
            let b = self.assign()?;
            e = Rc::new(Expr::Cond(e, a, b));
        }
        Ok(e)
    }

    fn assign(&mut self) -> Result<Rc<Expr>, String> {
        let lhs = self.ternary_ops()?;
        for op in ["=", "+=", "-=", "*=", "/=", "%=", "**=", "<<=", ">>="] {
            if self.eat(op) {
                let rhs = self.assign()?;
                if op == "=" {
                    return Ok(Rc::new(Expr::Assign(lhs, rhs)));
                }
                return Ok(Rc::new(Expr::Compound(op.trim_end_matches('=').to_string(), lhs, rhs)));
            }
        }
        Ok(lhs)
    }

    fn ternary_ops(&mut self) -> Result<Rc<Expr>, String> {
        self.binary(0)
    }

    fn binary(&mut self, min_prec: u8) -> Result<Rc<Expr>, String> {
        let mut lhs = self.unary()?;
        loop {
            let op = match self.peek() {
                Tok::Punct(p) => p.clone(),
                Tok::Ident(k) if k == "in" => "in".to_string(),
                Tok::Ident(k) if k == "instanceof" => "instanceof".to_string(),
                _ => break,
            };
            let prec = match op.as_str() {
                "||" => 1,
                "&&" => 2,
                "|" => 3,
                "^" => 4,
                "&" => 5,
                "==" | "!=" | "===" | "!==" => 6,
                "<" | ">" | "<=" | ">=" | "in" | "instanceof" => 7,
                "<<" | ">>" | ">>>" => 8,
                "+" | "-" => 9,
                "*" | "/" | "%" => 10,
                "**" => 11,
                _ => break,
            };
            if prec < min_prec {
                break;
            }
            self.p += 1;
            let rhs = self.binary(prec + 1)?;
            lhs = if op == "instanceof" {
                Rc::new(Expr::InstanceOf(lhs, rhs))
            } else {
                Rc::new(Expr::Bin(op, lhs, rhs))
            };
        }
        Ok(lhs)
    }

    fn unary(&mut self) -> Result<Rc<Expr>, String> {
        for op in ["!", "-", "+", "~", "typeof", "void"] {
            if self.eat(op) {
                let e = self.unary()?;
                return Ok(Rc::new(Expr::Un(op.to_string(), e)));
            }
        }
        for op in ["++", "--"] {
            if self.eat(op) {
                let e = self.unary()?;
                let d = if op == "++" { 1.0 } else { -1.0 };
                return Ok(Rc::new(Expr::Inc(e, d, 0)));
            }
        }
        self.postfix()
    }

    fn postfix(&mut self) -> Result<Rc<Expr>, String> {
        let mut e = self.primary()?;
        loop {
            if self.eat(".") {
                let k = self.ident()?;
                e = Rc::new(Expr::Member(e, k));
            } else if self.eat("[") {
                let i = self.expr()?;
                self.expect("]")?;
                e = Rc::new(Expr::Index(e, i));
            } else if self.eat("(") {
                let mut args = Vec::new();
                if !self.eat(")") {
                    loop {
                        args.push(self.assign()?);
                        if !self.eat(",") {
                            break;
                        }
                    }
                    self.expect(")")?;
                }
                e = Rc::new(Expr::Call(e, args));
            } else if self.eat("++") {
                e = Rc::new(Expr::Inc(e, 1.0, 1));
            } else if self.eat("--") {
                e = Rc::new(Expr::Inc(e, -1.0, 1));
            } else {
                break;
            }
        }
        Ok(e)
    }

    fn primary(&mut self) -> Result<Rc<Expr>, String> {
        match self.next() {
            Tok::Num(n) => Ok(Rc::new(Expr::Lit(Val::Num(n)))),
            Tok::Str(s) => Ok(Rc::new(Expr::Lit(Val::str(s)))),
            Tok::Ident(k) => match k.as_str() {
                "true" => Ok(Rc::new(Expr::Lit(Val::Bool(true)))),
                "false" => Ok(Rc::new(Expr::Lit(Val::Bool(false)))),
                "null" => Ok(Rc::new(Expr::Lit(Val::Null))),
                "undefined" => Ok(Rc::new(Expr::Lit(Val::Undef))),
                "new" => {
                    let ctor = self.postfix()?;
                    match &*ctor {
                        Expr::Call(f, args) => Ok(Rc::new(Expr::New(f.clone(), args.clone()))),
                        _ => Err("«new» richiede un costruttore".into()),
                    }
                }
                "function" => {
                    // Espressione di funzione anonima.
                    self.expect("(")?;
                    let mut params = Vec::new();
                    if !self.eat(")") {
                        loop {
                            params.push(self.ident()?);
                            if !self.eat(",") {
                                break;
                            }
                        }
                        self.expect(")")?;
                    }
                    let body = self.block()?;
                    Ok(Rc::new(Expr::Lit(Val::Fn(Rc::new(Func { name: "anonima".into(), params, body, scope: Rc::new(RefCell::new(HashMap::new())) })))))
                }
                _ => Ok(Rc::new(Expr::Ident(k))),
            },
            Tok::Punct(p) => match p.as_str() {
                "(" => {
                    let e = self.expr()?;
                    self.expect(")")?;
                    Ok(e)
                }
                "[" => {
                    let mut v = Vec::new();
                    if !self.eat("]") {
                        loop {
                            v.push(self.assign()?);
                            if !self.eat(",") {
                                break;
                            }
                            if self.eat("]") {
                                break;
                            }
                        }
                        if !self.eat("]") {
                            self.expect("]")?;
                        }
                    }
                    Ok(Rc::new(Expr::Arr(v)))
                }
                "{" => {
                    let mut v: Vec<(String, Rc<Expr>)> = Vec::new();
                    if !self.eat("}") {
                        loop {
                            let k = match self.next() {
                                Tok::Ident(s) => s,
                                Tok::Str(s) => s,
                                Tok::Num(n) => fmt_num(n),
                                t => return Err(format!("chiave non valida: {t:?}")),
                            };
                            let val = if self.eat(":") { self.assign()? } else { Rc::new(Expr::Ident(k.clone())) };
                            v.push((k, val));
                            if !self.eat(",") {
                                break;
                            }
                            if self.eat("}") {
                                return Ok(Rc::new(Expr::Obj(v)));
                            }
                        }
                        self.expect("}")?;
                    }
                    Ok(Rc::new(Expr::Obj(v)))
                }
                t => Err(format!("espressione non attesa: «{t}»")),
            },
            t => Err(format!("espressione non attesa: {t:?}")),
        }
    }
}

// ───────────────────────────── esecuzione ─────────────────────────────

enum Flow {
    Normal,
    Return(Val),
    Break,
    Continue,
}

/// Informazioni di tempo fornite dal trasporto.
#[derive(Clone, Copy, Default)]
pub struct TimingInfo {
    pub playing: bool,
    pub block_start_beat: f64,
    pub block_end_beat: f64,
    pub block_length: f64,
    pub tempo: f64,
    pub meter_num: u32,
    pub meter_den: u32,
    pub tps: f64,
}

/// Collegamento con il motore: raccoglie gli eventi e i valori dei parametri.
pub struct Host<'a> {
    pub sr: f64,
    pub timing: TimingInfo,
    pub out: Vec<(f64, MidiMsg)>,
    pub trace: Vec<String>,
    pub values: &'a mut Vec<f32>,
    pub params: &'a [ScriptParam],
    /// Frame corrente dentro il blocco (per `sendAfterMilliseconds`).
    pub frame: f64,
    /// Limite di cicli dell'interpretazione.
    pub steps: u64,
}

impl Host<'_> {
    fn param_index(&self, name: &str) -> Option<usize> {
        self.params.iter().position(|p| p.name == name)
    }
}

struct Interp<'h, 'a> {
    host: &'h mut Host<'a>,
    scopes: Vec<Scope>,
    flow: Flow,
}

impl<'h, 'a> Interp<'h, 'a> {
    fn lookup(&self, name: &str) -> Option<Val> {
        for s in self.scopes.iter().rev() {
            if let Some(v) = s.borrow().get(name) {
                return Some(v.clone());
            }
        }
        native_fn(name).or_else(|| native_class(name))
    }
    fn declare(&mut self, name: &str, v: Val) {
        if let Some(s) = self.scopes.last() {
            s.borrow_mut().insert(name.to_string(), v);
        }
    }
    fn assign_name(&mut self, name: &str, v: Val) {
        for s in self.scopes.iter().rev() {
            if s.borrow().contains_key(name) {
                s.borrow_mut().insert(name.to_string(), v);
                return;
            }
        }
        self.declare(name, v);
    }

    fn tick(&mut self) -> Result<(), String> {
        if self.host.steps == 0 {
            return Err("script interrotto (troppi passi)".into());
        }
        self.host.steps -= 1;
        Ok(())
    }

    fn exec(&mut self, s: &Rc<Stmt>) -> Result<(), String> {
        self.tick()?;
        match &**s {
            Stmt::Empty => {}
            Stmt::Block(v) => {
                self.scopes.push(Rc::new(RefCell::new(HashMap::new())));
                for st in v {
                    self.exec(st)?;
                    if !matches!(self.flow, Flow::Normal) {
                        break;
                    }
                }
                self.scopes.pop();
            }
            Stmt::Expr(e) => {
                self.eval(e)?;
            }
            Stmt::Var(list) => {
                for (n, init) in list {
                    let v = match init {
                        Some(e) => self.eval(e)?,
                        None => Val::Undef,
                    };
                    self.declare(n, v);
                }
            }
            Stmt::Func(n, p, body) => {
                let f = Val::Fn(Rc::new(Func {
                    name: n.clone(),
                    params: p.clone(),
                    body: body.clone(),
                    scope: self.scopes.last().cloned().unwrap_or_default(),
                }));
                self.declare(n, f);
            }
            Stmt::Return(e) => {
                let v = match e {
                    Some(e) => self.eval(e)?,
                    None => Val::Undef,
                };
                self.flow = Flow::Return(v);
            }
            Stmt::If(c, t, e) => {
                if self.eval(c)?.truthy() {
                    self.exec(t)?;
                } else if let Some(e) = e {
                    self.exec(e)?;
                }
            }
            Stmt::While(c, b) => {
                while self.eval(c)?.truthy() {
                    self.exec(b)?;
                    match self.flow {
                        Flow::Break => {
                            self.flow = Flow::Normal;
                            break;
                        }
                        Flow::Continue => self.flow = Flow::Normal,
                        Flow::Return(_) => break,
                        Flow::Normal => {}
                    }
                }
            }
            Stmt::DoWhile(b, c) => {
                loop {
                    self.exec(b)?;
                    match self.flow {
                        Flow::Break => {
                            self.flow = Flow::Normal;
                            break;
                        }
                        Flow::Continue => self.flow = Flow::Normal,
                        Flow::Return(_) => break,
                        Flow::Normal => {}
                    }
                    if !self.eval(c)?.truthy() {
                        break;
                    }
                }
            }
            Stmt::For(init, cond, step, body) => {
                self.scopes.push(Rc::new(RefCell::new(HashMap::new())));
                if let Some(i) = init {
                    self.exec(i)?;
                }
                loop {
                    if let Some(c) = cond {
                        if !self.eval(c)?.truthy() {
                            break;
                        }
                    }
                    self.exec(body)?;
                    match self.flow {
                        Flow::Break => {
                            self.flow = Flow::Normal;
                            break;
                        }
                        Flow::Continue => self.flow = Flow::Normal,
                        Flow::Return(_) => break,
                        Flow::Normal => {}
                    }
                    if let Some(s) = step {
                        self.eval(s)?;
                    }
                }
                self.scopes.pop();
            }
            Stmt::ForIn(name, obj, body) => {
                let v = self.eval(obj)?;
                let keys: Vec<Val> = match &v {
                    Val::Arr(a) => (0..a.borrow().len()).map(|i| Val::Num(i as f64)).collect(),
                    Val::Obj(o) => o.borrow().keys().map(|k| Val::str(k.clone())).collect(),
                    _ => Vec::new(),
                };
                for k in keys {
                    self.assign_name(name, k);
                    self.exec(body)?;
                    match self.flow {
                        Flow::Break => {
                            self.flow = Flow::Normal;
                            break;
                        }
                        Flow::Continue => self.flow = Flow::Normal,
                        Flow::Return(_) => break,
                        Flow::Normal => {}
                    }
                }
            }
            Stmt::Break => self.flow = Flow::Break,
            Stmt::Continue => self.flow = Flow::Continue,
        }
        Ok(())
    }

    fn eval(&mut self, e: &Rc<Expr>) -> Result<Val, String> {
        self.tick()?;
        match &**e {
            Expr::Lit(v) => Ok(v.clone()),
            Expr::Ident(n) => Ok(self.lookup(n).unwrap_or(Val::Undef)),
            Expr::Arr(items) => {
                let mut v = Vec::with_capacity(items.len());
                for i in items {
                    v.push(self.eval(i)?);
                }
                Ok(Val::Arr(Rc::new(RefCell::new(v))))
            }
            Expr::Obj(fields) => {
                let mut m = HashMap::new();
                for (k, ex) in fields {
                    let v = self.eval(ex)?;
                    m.insert(k.clone(), v);
                }
                Ok(Val::Obj(Rc::new(RefCell::new(m))))
            }
            Expr::Member(o, k) => {
                let base = self.eval(o)?;
                self.get_member(&base, k)
            }
            Expr::Index(o, i) => {
                let base = self.eval(o)?;
                let idx = self.eval(i)?;
                self.get_index(&base, &idx)
            }
            Expr::Call(f, args) => {
                // `o.m(...)` deve ricevere l'oggetto come ricevente.
                if let Expr::Member(o, k) = &**f {
                    let recv = self.eval(o)?;
                    let mut argv = Vec::with_capacity(args.len());
                    for a in args {
                        argv.push(self.eval(a)?);
                    }
                    return self.call_method(&recv, k, argv);
                }
                let target = self.eval(f)?;
                let mut argv = Vec::with_capacity(args.len());
                for a in args {
                    argv.push(self.eval(a)?);
                }
                self.call(&target, argv)
            }
            Expr::New(f, args) => {
                let cls = match &**f {
                    Expr::Ident(n) => n.clone(),
                    other => match other {
                        Expr::Member(_, k) => k.clone(),
                        _ => return Err("costruttore non valido".into()),
                    },
                };
                let mut argv = Vec::with_capacity(args.len());
                for a in args {
                    argv.push(self.eval(a)?);
                }
                Ok(self.make_event(&cls, argv))
            }
            Expr::Assign(l, r) => {
                let v = self.eval(r)?;
                self.set(l, v.clone())?;
                Ok(v)
            }
            Expr::Compound(op, l, r) => {
                let old = self.eval(l)?;
                let v = self.eval(r)?;
                let res = binop(op, old, v);
                self.set(l, res.clone())?;
                Ok(res)
            }
            Expr::Bin(op, l, r) => {
                if op == "&&" {
                    let a = self.eval(l)?;
                    return if a.truthy() { self.eval(r) } else { Ok(a) };
                }
                if op == "||" {
                    let a = self.eval(l)?;
                    return if a.truthy() { Ok(a) } else { self.eval(r) };
                }
                let a = self.eval(l)?;
                let b = self.eval(r)?;
                if op == "in" {
                    return Ok(Val::Bool(match &b {
                        Val::Arr(arr) => {
                            let i = a.number();
                            i >= 0.0 && (i as usize) < arr.borrow().len()
                        }
                        Val::Obj(o) => o.borrow().contains_key(&a.display()),
                        _ => false,
                    }));
                }
                Ok(binop(op, a, b))
            }
            Expr::Un(op, x) => {
                let v = self.eval(x)?;
                Ok(match op.as_str() {
                    "!" => Val::Bool(!v.truthy()),
                    "-" => Val::Num(-v.number()),
                    "+" => Val::Num(v.number()),
                    "~" => Val::Num(!(v.number() as i64) as f64),
                    "typeof" => Val::str(match v {
                        Val::Undef => "undefined",
                        Val::Null => "object",
                        Val::Num(_) => "number",
                        Val::Str(_) => "string",
                        Val::Bool(_) => "boolean",
                        Val::Fn(_) | Val::Native(_) | Val::Class(_) => "function",
                        _ => "object",
                    }),
                    "void" => Val::Undef,
                    _ => Val::Undef,
                })
            }
            Expr::Cond(c, a, b) => {
                if self.eval(c)?.truthy() {
                    self.eval(a)
                } else {
                    self.eval(b)
                }
            }
            Expr::InstanceOf(a, b) => {
                let v = self.eval(a)?;
                let cls = self.eval(b)?;
                let want = match cls {
                    Val::Class(c) => c,
                    _ => "",
                };
                let got = match &v {
                    Val::Ev(e) => e.borrow().class,
                    _ => "",
                };
                Ok(Val::Bool(want == "Note" && (got == "NoteOn" || got == "NoteOff") || want == got))
            }
            Expr::Inc(target, d, post) => {
                let old = self.eval(target)?.number();
                let new = old + d;
                self.set(target, Val::Num(new))?;
                Ok(Val::Num(if *post == 1 { old } else { new }))
            }
        }
    }

    fn get_member(&mut self, base: &Val, k: &str) -> Result<Val, String> {
        match base {
            Val::Str(s) => match k {
                "length" => Ok(Val::Num(s.chars().count() as f64)),
                _ => Ok(Val::Native("string_method".to_string())),
            },
            Val::Arr(a) => match k {
                "length" => Ok(Val::Num(a.borrow().len() as f64)),
                _ => Ok(Val::Native("array_method".to_string())),
            },
            Val::Ev(e) => Ok(e.borrow().get(k).unwrap_or(Val::Undef)),
            Val::Obj(o) => Ok(o.borrow().get(k).cloned().unwrap_or(Val::Undef)),
            Val::Fn(f) => match k {
                "name" => Ok(Val::str(f.name.clone())),
                _ => Ok(Val::Undef),
            },
            Val::Native(n) if n == "Math" => Ok(Val::Native(format!("Math.{k}"))),
            _ => Ok(Val::Undef),
        }
    }

    fn get_index(&mut self, base: &Val, idx: &Val) -> Result<Val, String> {
        match base {
            Val::Arr(a) => {
                let i = idx.number();
                if i < 0.0 {
                    return Ok(Val::Undef);
                }
                Ok(a.borrow().get(i as usize).cloned().unwrap_or(Val::Undef))
            }
            Val::Str(s) => {
                let i = idx.number();
                Ok(s.chars().nth(i as usize).map(|c| Val::str(c.to_string())).unwrap_or(Val::Undef))
            }
            Val::Obj(o) => Ok(o.borrow().get(&idx.display()).cloned().unwrap_or(Val::Undef)),
            Val::Ev(e) => Ok(e.borrow().get(&idx.display()).unwrap_or(Val::Undef)),
            _ => Ok(Val::Undef),
        }
    }

    fn set(&mut self, target: &Rc<Expr>, v: Val) -> Result<(), String> {
        match &**target {
            Expr::Ident(n) => {
                self.assign_name(n, v);
                Ok(())
            }
            Expr::Member(o, k) => {
                let base = self.eval(o)?;
                match base {
                    Val::Ev(e) => {
                        let mut b = e.borrow_mut();
                        b.set(k, v);
                        Ok(())
                    }
                    Val::Obj(o) => {
                        o.borrow_mut().insert(k.clone(), v);
                        Ok(())
                    }
                    _ => Err(format!("impossibile assegnare la proprietà «{k}»")),
                }
            }
            Expr::Index(o, i) => {
                let base = self.eval(o)?;
                let idx = self.eval(i)?;
                match base {
                    Val::Arr(a) => {
                        let k = idx.number() as usize;
                        let mut a = a.borrow_mut();
                        if k >= a.len() {
                            a.resize(k + 1, Val::Undef);
                        }
                        a[k] = v;
                        Ok(())
                    }
                    Val::Obj(o) => {
                        o.borrow_mut().insert(idx.display(), v);
                        Ok(())
                    }
                    _ => Err("indice non assegnabile".into()),
                }
            }
            _ => Err("destinazione di assegnazione non valida".into()),
        }
    }

    fn call(&mut self, f: &Val, args: Vec<Val>) -> Result<Val, String> {
        match f {
            Val::Fn(func) => self.call_fn(func.clone(), args),
            Val::Native(name) => self.call_native(name, args),
            Val::Class(c) => Ok(self.make_event(c, args)),
            _ => Err("valore non richiamabile".into()),
        }
    }

    fn call_method(&mut self, recv: &Val, name: &str, args: Vec<Val>) -> Result<Val, String> {
        if let Val::Native(n) = recv {
            if n == "Math" {
                return self.call_native(&format!("Math.{name}"), args);
            }
        }
        match recv {
            Val::Ev(e) => {
                match name {
                    "send" => {
                        let msg = msg_from_vals(&e.borrow());
                        e.borrow_mut().sent = true;
                        if let Some(m) = msg {
                            self.host.out.push((self.host.frame, m));
                        }
                        Ok(Val::Undef)
                    }
                    "sendAfterMilliseconds" => {
                        let ms = args.first().map(|v| v.number()).unwrap_or(0.0);
                        let msg = msg_from_vals(&e.borrow());
                        e.borrow_mut().sent = true;
                        if let Some(m) = msg {
                            let f = self.host.frame + ms / 1000.0 * self.host.sr;
                            self.host.out.push((f.max(0.0), m));
                        }
                        Ok(Val::Undef)
                    }
                    "sendAtBeat" => {
                        let beat = args.first().map(|v| v.number()).unwrap_or(0.0);
                        let msg = msg_from_vals(&e.borrow());
                        e.borrow_mut().sent = true;
                        if let Some(m) = msg {
                            let f = (beat - self.host.timing.block_start_beat) * self.host.timing.tps.max(1e-6);
                            self.host.out.push((f.max(0.0), m));
                        }
                        Ok(Val::Undef)
                    }
                    "sendAfterBeats" => {
                        let beats = args.first().map(|v| v.number()).unwrap_or(0.0);
                        let msg = msg_from_vals(&e.borrow());
                        e.borrow_mut().sent = true;
                        if let Some(m) = msg {
                            let f = self.host.frame + beats * self.host.timing.tps;
                            self.host.out.push((f.max(0.0), m));
                        }
                        Ok(Val::Undef)
                    }
                    "trace" => {
                        let s = e.borrow().to_string();
                        self.host.trace.push(s);
                        Ok(Val::Undef)
                    }
                    "toString" => Ok(Val::str(e.borrow().to_string())),
                    _ => Err(format!("metodo sconosciuto dell'evento: {name}")),
                }
            }
            Val::Arr(a) => {
                let mut arr = a.borrow_mut();
                Ok(match name {
                    "push" => {
                        for v in args {
                            arr.push(v);
                        }
                        Val::Num(arr.len() as f64)
                    }
                    "pop" => arr.pop().unwrap_or(Val::Undef),
                    "shift" => {
                        if arr.is_empty() {
                            Val::Undef
                        } else {
                            arr.remove(0)
                        }
                    }
                    "unshift" => {
                        for (i, v) in args.into_iter().enumerate() {
                            arr.insert(i, v);
                        }
                        Val::Num(arr.len() as f64)
                    }
                    "indexOf" => {
                        let k = args.first().cloned().unwrap_or(Val::Undef);
                        Val::Num(arr.iter().position(|v| val_eq(v, &k)).map(|i| i as f64).unwrap_or(-1.0))
                    }
                    "join" => {
                        let sep = args.first().map(|v| v.display()).unwrap_or_else(|| ",".into());
                        Val::str(arr.iter().map(|v| v.display()).collect::<Vec<_>>().join(&sep))
                    }
                    "reverse" => {
                        arr.reverse();
                        Val::Arr(a.clone())
                    }
                    "slice" => {
                        let n = arr.len() as f64;
                        let norm = |x: f64| -> usize {
                            let y = if x < 0.0 { (n + x).max(0.0) } else { x.min(n) };
                            y as usize
                        };
                        let s = args.first().map(|v| v.number()).unwrap_or(0.0);
                        let e = args.get(1).map(|v| v.number()).unwrap_or(n);
                        Val::Arr(Rc::new(RefCell::new(arr[norm(s)..norm(e).max(norm(s))].to_vec())))
                    }
                    "splice" => {
                        let s = args.first().map(|v| v.number()).unwrap_or(0.0).max(0.0) as usize;
                        let d = args.get(1).map(|v| v.number()).unwrap_or(arr.len() as f64 - s as f64).max(0.0) as usize;
                        let s = s.min(arr.len());
                        let d = d.min(arr.len() - s);
                        let removed: Vec<Val> = arr.splice(s..s + d, args.into_iter().skip(2)).collect();
                        Val::Arr(Rc::new(RefCell::new(removed)))
                    }
                    "sort" => {
                        arr.sort_by(|a, b| a.number().partial_cmp(&b.number()).unwrap_or(std::cmp::Ordering::Equal));
                        Val::Arr(a.clone())
                    }
                    "concat" => {
                        let mut v = arr.clone();
                        for x in args {
                            match x {
                                Val::Arr(o) => v.extend(o.borrow().iter().cloned()),
                                other => v.push(other),
                            }
                        }
                        Val::Arr(Rc::new(RefCell::new(v)))
                    }
                    _ => Val::Undef,
                })
            }
            Val::Str(s) => Ok(match name {
                "charAt" => {
                    let i = args.first().map(|v| v.number()).unwrap_or(0.0) as usize;
                    Val::str(s.chars().nth(i).map(|c| c.to_string()).unwrap_or_default())
                }
                "indexOf" => {
                    let needle = args.first().map(|v| v.display()).unwrap_or_default();
                    Val::Num(s.find(&needle).map(|i| i as f64).unwrap_or(-1.0))
                }
                "substring" | "substr" | "slice" => {
                    let a = args.first().map(|v| v.number()).unwrap_or(0.0).max(0.0) as usize;
                    let b = args.get(1).map(|v| v.number()).map(|v| v as usize).unwrap_or(usize::MAX);
                    let chars: Vec<char> = s.chars().collect();
                    let b = b.min(chars.len());
                    if a >= b {
                        Val::str("")
                    } else {
                        Val::str(chars[a..b].iter().collect::<String>())
                    }
                }
                "toUpperCase" => Val::str(s.to_uppercase()),
                "toLowerCase" => Val::str(s.to_lowercase()),
                "toString" => Val::str((**s).clone()),
                _ => Val::Undef,
            }),
            _ => Err(format!("metodo sconosciuto: {name}")),
        }
    }

    fn call_fn(&mut self, func: Rc<Func>, args: Vec<Val>) -> Result<Val, String> {
        let scope = Rc::new(RefCell::new(HashMap::new()));
        for (i, p) in func.params.iter().enumerate() {
            let v = args.get(i).cloned().unwrap_or(Val::Undef);
            scope.borrow_mut().insert(p.clone(), v);
        }
        let saved = std::mem::take(&mut self.scopes);
        self.scopes = vec![func.scope.clone(), scope];
        let saved_flow = std::mem::replace(&mut self.flow, Flow::Normal);
        self.exec(&func.body)?;
        let ret = match std::mem::replace(&mut self.flow, saved_flow) {
            Flow::Return(v) => v,
            _ => Val::Undef,
        };
        self.scopes = saved;
        Ok(ret)
    }

    fn call_native(&mut self, name: &str, args: Vec<Val>) -> Result<Val, String> {
        let a0 = args.first().cloned().unwrap_or(Val::Undef);
        if let Some(f) = name.strip_prefix("Math.") {
            return Ok(math_call(f, &args));
        }
        match name {
            "GetParameter" => {
                let idx = match &a0 {
                    Val::Str(s) => self.host.param_index(s),
                    other => Some(other.number() as usize),
                };
                let v = idx.and_then(|i| self.host.values.get(i).copied()).unwrap_or(0.0);
                Ok(Val::Num(v as f64))
            }
            "SetParameter" => {
                let idx = match &a0 {
                    Val::Str(s) => self.host.param_index(s),
                    other => Some(other.number() as usize),
                };
                let val = args.get(1).map(|v| v.number()).unwrap_or(0.0);
                if let Some(i) = idx {
                    let p = self.host.params.get(i);
                    let v = match p {
                        Some(p) => clamp_param(val as f32, p),
                        None => val as f32,
                    };
                    if let Some(slot) = self.host.values.get_mut(i) {
                        *slot = v;
                    }
                }
                Ok(Val::Undef)
            }
            "Trace" => {
                self.host.trace.push(a0.display());
                Ok(Val::Undef)
            }
            "GetTimingInfo" => Ok(timing_object(&self.host.timing)),
            "Math" => Ok(Val::Obj(Rc::new(RefCell::new(math_obj())))),
            "parseInt" => Ok(Val::Num(match &a0 {
                Val::Str(s) => s.trim().parse::<i64>().map(|v| v as f64).unwrap_or(f64::NAN),
                v => v.number().trunc(),
            })),
            "parseFloat" | "Number" => Ok(Val::Num(match &a0 {
                Val::Str(s) => s.trim().parse::<f64>().unwrap_or(f64::NAN),
                v => v.number(),
            })),
            "String" => Ok(Val::str(a0.display())),
            "Boolean" => Ok(Val::Bool(a0.truthy())),
            "isNaN" => Ok(Val::Bool(a0.number().is_nan())),
            "isFinite" => Ok(Val::Bool(a0.number().is_finite())),
            "alert" | "trace" => {
                self.host.trace.push(a0.display());
                Ok(Val::Undef)
            }
            _ => Err(format!("funzione sconosciuta: {name}")),
        }
    }

    fn make_event(&mut self, cls: &str, args: Vec<Val>) -> Val {
        let n = |i: usize, d: f64| args.get(i).map(|v| v.number()).unwrap_or(d);
        let mut e = EventObj::new(match cls {
            "NoteOn" | "Note" => "NoteOn",
            "NoteOff" => "NoteOff",
            "ControlChange" => "ControlChange",
            "PitchBend" => "PitchBend",
            "ChannelPressure" | "Aftertouch" => "ChannelPressure",
            "PolyPressure" => "PolyPressure",
            "ProgramChange" => "ProgramChange",
            other => match other {
                "NoteOn" => "NoteOn",
                _ => "NoteOn",
            },
        });
        e.fields.insert("channel".into(), Val::Num(1.0));
        match cls {
            "NoteOn" | "Note" => {
                e.fields.insert("pitch".into(), Val::Num(n(0, 60.0)));
                e.fields.insert("velocity".into(), Val::Num(n(1, 100.0)));
            }
            "NoteOff" => {
                e.fields.insert("pitch".into(), Val::Num(n(0, 60.0)));
                e.fields.insert("velocity".into(), Val::Num(n(1, 0.0)));
            }
            "ControlChange" => {
                e.fields.insert("number".into(), Val::Num(n(0, 1.0)));
                e.fields.insert("value".into(), Val::Num(n(1, 0.0)));
            }
            "PitchBend" => {
                e.fields.insert("value".into(), Val::Num(n(0, 0.0)));
            }
            "ChannelPressure" | "Aftertouch" => {
                e.fields.insert("value".into(), Val::Num(n(0, 0.0)));
            }
            "PolyPressure" => {
                e.fields.insert("pitch".into(), Val::Num(n(0, 60.0)));
                e.fields.insert("value".into(), Val::Num(n(1, 0.0)));
            }
            "ProgramChange" => {
                e.fields.insert("number".into(), Val::Num(n(0, 0.0)));
            }
            _ => {}
        }
        Val::Ev(Rc::new(RefCell::new(e)))
    }
}

fn clamp_param(v: f32, p: &ScriptParam) -> f32 {
    let v = if p.kind == ParamKind::Linear && p.steps > 1 {
        let step = (p.max - p.min) / (p.steps as f32 - 1.0);
        if step > 0.0 {
            p.min + ((v - p.min) / step).round() * step
        } else {
            v
        }
    } else {
        v
    };
    v.clamp(p.min.min(p.max), p.min.max(p.max))
}

fn math_obj() -> HashMap<String, Val> {
    let mut m = HashMap::new();
    m.insert("PI".into(), Val::Num(std::f64::consts::PI));
    m.insert("E".into(), Val::Num(std::f64::consts::E));
    m
}

fn native_fn(name: &str) -> Option<Val> {
    let n = match name {
        "GetParameter" | "SetParameter" | "Trace" | "GetTimingInfo" | "Math" | "parseInt" | "parseFloat" | "Number" | "String" | "Boolean" | "isNaN" | "isFinite" | "alert" => name,
        _ => return None,
    };
    Some(Val::Native(n.to_string()))
}

fn native_class(name: &str) -> Option<Val> {
    match name {
        "NoteOn" => Some(Val::Class("NoteOn")),
        "NoteOff" => Some(Val::Class("NoteOff")),
        "Note" => Some(Val::Class("Note")),
        "ControlChange" => Some(Val::Class("ControlChange")),
        "PitchBend" => Some(Val::Class("PitchBend")),
        "ChannelPressure" => Some(Val::Class("ChannelPressure")),
        "PolyPressure" => Some(Val::Class("PolyPressure")),
        "ProgramChange" => Some(Val::Class("ProgramChange")),
        "Aftertouch" => Some(Val::Class("Aftertouch")),
        "TargetEvent" => Some(Val::Class("NoteOn")),
        _ => None,
    }
}

/// Funzioni di `Math`.
fn math_call(f: &str, args: &[Val]) -> Val {
    let a = |i: usize| args.get(i).map(|v| v.number()).unwrap_or(f64::NAN);
    match f {
        "abs" => Val::Num(a(0).abs()),
        "floor" => Val::Num(a(0).floor()),
        "ceil" => Val::Num(a(0).ceil()),
        "round" => Val::Num(a(0).round()),
        "sin" => Val::Num(a(0).sin()),
        "cos" => Val::Num(a(0).cos()),
        "tan" => Val::Num(a(0).tan()),
        "atan" => Val::Num(a(0).atan()),
        "atan2" => Val::Num(a(0).atan2(a(1))),
        "asin" => Val::Num(a(0).asin()),
        "acos" => Val::Num(a(0).acos()),
        "sqrt" => Val::Num(a(0).sqrt()),
        "exp" => Val::Num(a(0).exp()),
        "log" => Val::Num(a(0).ln()),
        "pow" => Val::Num(a(0).powf(a(1))),
        "min" => Val::Num(a(0).min(a(1))),
        "max" => Val::Num(a(0).max(a(1))),
        "random" => Val::Num(pseudo_random()),
        _ => Val::Undef,
    }
}

/// Generatore pseudo-casuale (xorshift) per `Math.random`.
fn pseudo_random() -> f64 {
    use std::cell::Cell;
    thread_local! {
        static SEED: Cell<u64> = const { Cell::new(0x2545_F491_4F6C_DD1D) };
    }
    SEED.with(|s| {
        let mut x = s.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        s.set(x);
        ((x >> 11) as f64) / ((1u64 << 53) as f64)
    })
}

fn val_eq(a: &Val, b: &Val) -> bool {
    match (a, b) {
        (Val::Num(x), Val::Num(y)) => x == y,
        (Val::Str(x), Val::Str(y)) => x == y,
        (Val::Bool(x), Val::Bool(y)) => x == y,
        (Val::Null, Val::Null) | (Val::Undef, Val::Undef) => true,
        (Val::Arr(x), Val::Arr(y)) => Rc::ptr_eq(x, y),
        (Val::Obj(x), Val::Obj(y)) => Rc::ptr_eq(x, y),
        (Val::Ev(x), Val::Ev(y)) => Rc::ptr_eq(x, y),
        _ => false,
    }
}

fn loosely_eq(a: &Val, b: &Val) -> bool {
    if val_eq(a, b) {
        return true;
    }
    match (a, b) {
        (Val::Num(x), Val::Str(_)) | (Val::Str(_), Val::Num(x)) => {
            let other = if matches!(a, Val::Num(_)) { b } else { a };
            *x == other.number()
        }
        (Val::Bool(x), other) | (other, Val::Bool(x)) => other.truthy() == *x,
        _ => a.number() == b.number() && !a.number().is_nan(),
    }
}

fn binop(op: &str, a: Val, b: Val) -> Val {
    match op {
        "+" => match (&a, &b) {
            (Val::Str(_), _) | (_, Val::Str(_)) => Val::str(format!("{}{}", a.display(), b.display())),
            _ => Val::Num(a.number() + b.number()),
        },
        "-" => Val::Num(a.number() - b.number()),
        "*" => Val::Num(a.number() * b.number()),
        "/" => Val::Num(a.number() / b.number()),
        "%" => Val::Num(a.number() % b.number()),
        "**" => Val::Num(a.number().powf(b.number())),
        "==" => Val::Bool(loosely_eq(&a, &b)),
        "!=" => Val::Bool(!loosely_eq(&a, &b)),
        "===" => Val::Bool(val_eq(&a, &b)),
        "!==" => Val::Bool(!val_eq(&a, &b)),
        "<" => Val::Bool(a.number() < b.number()),
        ">" => Val::Bool(a.number() > b.number()),
        "<=" => Val::Bool(a.number() <= b.number()),
        ">=" => Val::Bool(a.number() >= b.number()),
        "&" => Val::Num(((a.number() as i64) & (b.number() as i64)) as f64),
        "|" => Val::Num(((a.number() as i64) | (b.number() as i64)) as f64),
        "^" => Val::Num(((a.number() as i64) ^ (b.number() as i64)) as f64),
        "<<" => Val::Num(((a.number() as i64) << (b.number() as i64 & 31)) as f64),
        ">>" => Val::Num(((a.number() as i64) >> (b.number() as i64 & 31)) as f64),
        ">>>" => Val::Num(((a.number() as u64) >> (b.number() as u64 & 63)) as f64),
        _ => Val::Undef,
    }
}

/// Parametro dichiarato dallo script in `PluginParameters`.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptParam {
    pub name: String,
    pub kind: ParamKind,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub steps: u32,
    pub unit: String,
    /// Voci di un parametro di tipo menu.
    pub options: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamKind {
    Linear,
    Log,
    Menu,
}

impl ScriptParam {
    fn from_obj(o: &HashMap<String, Val>) -> Option<ScriptParam> {
        let name = o.get("name")?.display();
        let get = |k: &str| o.get(k).map(|v| v.number());
        let kind = match o.get("type") {
            Some(Val::Str(t)) if t.as_str() == "log" => ParamKind::Log,
            Some(Val::Str(t)) if t.as_str() == "menu" => ParamKind::Menu,
            _ => ParamKind::Linear,
        };
        let mut steps = get("numberOfSteps").unwrap_or(0.0) as u32;
        let mut options: Vec<String> = Vec::new();
        if kind == ParamKind::Menu {
            if let Some(Val::Arr(a)) = o.get("valueStrings") {
                options = a.borrow().iter().map(|v| v.display()).collect();
                steps = options.len() as u32 + 1;
            }
        }
        Some(ScriptParam {
            name,
            kind,
            min: get("minValue").unwrap_or(0.0) as f32,
            max: get("maxValue").unwrap_or(1.0) as f32,
            default: get("defaultValue").unwrap_or(0.0) as f32,
            steps,
            unit: o.get("unit").map(|v| v.display()).unwrap_or_default(),
            options,
        })
    }
}

/// Programma compilato.
pub struct Program {
    pub stmts: Vec<Rc<Stmt>>,
    pub params: Vec<ScriptParam>,
    pub needs_timing: bool,
    pub has_handle_midi: bool,
    pub has_process_midi: bool,
    pub has_reset: bool,
    pub has_param_changed: bool,
    pub globals: Scope,
    pub errors: Vec<String>,
}

/// Compila uno script (le funzioni di dichiarazione dei parametri sono eseguite
/// subito per raccogliere `PluginParameters`).
pub fn compile(src: &str) -> Result<Program, String> {
    let toks = lex(src)?;
    let stmts = Parser { t: toks, p: 0 }.program()?;
    let globals: Scope = Rc::new(RefCell::new(HashMap::new()));
    let mut host = Host {
        sr: 48000.0,
        timing: TimingInfo { tps: 960.0, meter_num: 4, meter_den: 4, ..Default::default() },
        out: Vec::new(),
        trace: Vec::new(),
        values: &mut Vec::new(),
        params: &[],
        frame: 0.0,
        steps: 2_000_000,
    };
    let mut interp = Interp { host: &mut host, scopes: vec![globals.clone()], flow: Flow::Normal };
    let mut errors = Vec::new();
    for s in &stmts {
        if let Err(e) = interp.exec(s) {
            errors.push(e);
            break;
        }
    }
    let scope = globals.borrow();
    let mut params = Vec::new();
    if let Some(Val::Arr(a)) = scope.get("PluginParameters") {
        for v in a.borrow().iter() {
            if let Val::Obj(o) = v {
                if let Some(p) = ScriptParam::from_obj(&o.borrow()) {
                    params.push(p);
                }
            }
        }
    }
    let needs_timing = scope.get("NeedsTimingInfo").map(|v| v.truthy()).unwrap_or(false);
    Ok(Program {
        stmts,
        params,
        needs_timing,
        has_handle_midi: scope.contains_key("HandleMIDI"),
        has_process_midi: scope.contains_key("ProcessMIDI"),
        has_reset: scope.contains_key("Reset"),
        has_param_changed: scope.contains_key("ParameterChanged"),
        globals: globals.clone(),
        errors,
    })
}

/// Stato di un'istanza dello Scripter (script compilato, valori e ambiente).
pub struct ScripterState {
    pub prog: Option<Program>,
    pub src: String,
    pub values: Vec<f32>,
    pub trace: Vec<String>,
    pub errors: Vec<String>,
    sr: f64,
    timing: TimingInfo,
    frame: f64,
    /// Valori precedenti, per segnalare `ParameterChanged`.
    last: Vec<f32>,
}

impl Default for ScripterState {
    fn default() -> Self {
        ScripterState {
            prog: None,
            src: String::new(),
            values: Vec::new(),
            trace: Vec::new(),
            errors: Vec::new(),
            sr: 48000.0,
            timing: TimingInfo { tps: 960.0, meter_num: 4, meter_den: 4, ..Default::default() },
            frame: 0.0,
            last: Vec::new(),
        }
    }
}

// Sicurezza: l'interprete usa `Rc` (mono-thread). Ogni `ScripterState` è posseduto in
// esclusiva da un solo `MidiFxState`, che viene *spostato* (mai condiviso) sul thread audio:
// nessun `Rc` è quindi mai aliasing fra thread diversi.
unsafe impl Send for ScripterState {}

impl ScripterState {
    /// Compila lo script se è cambiato e riconcilia i valori dei parametri.
    pub fn ensure(&mut self, src: &str, values_in: &[f32]) {
        if self.src != src {
            self.src = src.to_string();
            match compile(src) {
                Ok(p) => {
                    self.errors.clear();
                    self.values = p.params.iter().map(|p| p.default).collect();
                    self.last = self.values.clone();
                    self.prog = Some(p);
                }
                Err(e) => {
                    self.errors = vec![e];
                    self.prog = None;
                }
            }
        }
        if let Some(p) = &self.prog {
            if self.values.len() != p.params.len() {
                self.values = p.params.iter().map(|p| p.default).collect();
                self.last = self.values.clone();
            }
            for (i, v) in values_in.iter().enumerate() {
                if i < self.values.len() {
                    self.values[i] = *v;
                }
            }
            self.errors = p.errors.clone();
        }
    }

    pub fn params(&self) -> &[ScriptParam] {
        self.prog.as_ref().map(|p| p.params.as_slice()).unwrap_or(&[])
    }

    pub fn error(&self) -> Option<&str> {
        self.errors.first().map(|s| s.as_str())
    }

    /// Imposta l'ambiente (frequenza di campionamento, tempo, posizione).
    pub fn set_env(&mut self, sr: f64, timing: TimingInfo, frame: f64) {
        self.sr = sr;
        self.timing = timing;
        self.frame = frame;
    }

    /// Richiama una funzione globale, restituendo gli eventi inviati.
    fn call_global(&mut self, fname: &str, setup: impl FnOnce() -> Vec<Val>) -> Result<Vec<(f64, MidiMsg)>, String> {
        let Some(p) = self.prog.take() else { return Ok(Vec::new()) };
        let mut values = std::mem::take(&mut self.values);
        let (out, mut trace) = {
            let mut host = Host {
                sr: self.sr,
                timing: self.timing,
                out: Vec::new(),
                trace: Vec::new(),
                values: &mut values,
                params: &p.params,
                frame: self.frame,
                steps: 400_000,
            };
            let res = {
                let mut interp = Interp { host: &mut host, scopes: vec![p.globals.clone(), Rc::new(RefCell::new(HashMap::new()))], flow: Flow::Normal };
                match interp.lookup(fname) {
                    Some(f) => {
                        let args = setup();
                        interp.call(&f, args)
                    }
                    None => Ok(Val::Undef),
                }
            };
            if let Err(e) = res {
                host.trace.push(format!("{fname}: {e}"));
            }
            (std::mem::take(&mut host.out), std::mem::take(&mut host.trace))
        };
        self.values = values;
        self.trace.append(&mut trace);
        if self.trace.len() > 200 {
            let extra = self.trace.len() - 200;
            self.trace.drain(0..extra);
        }
        self.prog = Some(p);
        Ok(out)
    }

    /// Elabora un evento con `HandleMIDI`.
    pub fn handle_midi(&mut self, msg: &MidiMsg, frame: f64) -> Vec<(f64, MidiMsg)> {
        let Some(p) = self.prog.as_ref() else { return vec![(frame, msg.clone())] };
        if !p.has_handle_midi {
            return vec![(frame, msg.clone())];
        }
        let ev = event_from_msg(msg);
        let out = self.call_global("HandleMIDI", move || vec![Val::Ev(ev)]).unwrap_or_default();
        if out.is_empty() {
            // Nessun `send()`: l'evento è scartato.
            Vec::new()
        } else {
            out
        }
    }

    /// Richiama `ProcessMIDI`.
    pub fn process_midi(&mut self) -> Vec<(f64, MidiMsg)> {
        let has = self.prog.as_ref().map(|p| p.has_process_midi).unwrap_or(false);
        if !has {
            return Vec::new();
        }
        self.call_global("ProcessMIDI", Vec::new).unwrap_or_default()
    }

    /// Richiama `Reset` (arresto del trasporto).
    pub fn reset_script(&mut self) {
        let has = self.prog.as_ref().map(|p| p.has_reset).unwrap_or(false);
        if has {
            let _ = self.call_global("Reset", Vec::new);
        }
    }

    /// Richiama `ParameterChanged(nome, valore)` per i parametri modificati.
    pub fn notify_changes(&mut self) {
        let has = self.prog.as_ref().map(|p| p.has_param_changed).unwrap_or(false);
        if !has {
            return;
        }
        let changed: Vec<(String, f32)> = {
            let Some(p) = &self.prog else { return };
            p.params
                .iter()
                .enumerate()
                .filter(|(i, _)| self.last.get(*i).copied() != self.values.get(*i).copied())
                .map(|(i, p)| (p.name.clone(), self.values[i]))
                .collect()
        };
        for (name, value) in changed {
            let n = name.clone();
            let _ = self.call_global("ParameterChanged", move || vec![Val::str(n.clone()), Val::Num(value as f64)]);
        }
        self.last = self.values.clone();
    }
}

fn timing_object(t: &TimingInfo) -> Val {
    let mut m = HashMap::new();
    m.insert("playing".into(), Val::Bool(t.playing));
    m.insert("blockStartBeat".into(), Val::Num(t.block_start_beat));
    m.insert("blockEndBeat".into(), Val::Num(t.block_end_beat));
    m.insert("blockLength".into(), Val::Num(t.block_length));
    m.insert("tempo".into(), Val::Num(t.tempo));
    m.insert("meterNumerator".into(), Val::Num(t.meter_num as f64));
    m.insert("meterDenominator".into(), Val::Num(t.meter_den as f64));
    Val::Obj(Rc::new(RefCell::new(m)))
}

/// Converte un messaggio MIDI nel corrispondente oggetto evento.
pub fn event_from_msg(m: &MidiMsg) -> Rc<RefCell<EventObj>> {
    let (cls, fields) = match m {
        MidiMsg::NoteOn { pitch, velocity } => ("NoteOn", vec![("pitch", *pitch as f64), ("velocity", *velocity as f64)]),
        MidiMsg::NoteOff { pitch, velocity } => ("NoteOff", vec![("pitch", *pitch as f64), ("velocity", *velocity as f64)]),
        MidiMsg::Cc { cc, value } => ("ControlChange", vec![("number", *cc as f64), ("value", *value as f64)]),
        MidiMsg::PitchBend(v) => ("PitchBend", vec![("value", *v as f64 - 8192.0)]),
        MidiMsg::Aftertouch(v) => ("ChannelPressure", vec![("value", *v as f64)]),
        MidiMsg::PolyAftertouch { pitch, value } => ("PolyPressure", vec![("pitch", *pitch as f64), ("value", *value as f64)]),
        MidiMsg::Program(v) => ("ProgramChange", vec![("number", *v as f64)]),
    };
    let mut e = EventObj::new(cls);
    e.fields.insert("channel".into(), Val::Num(1.0));
    for (k, v) in fields {
        e.fields.insert(k.into(), Val::Num(v));
    }
    Rc::new(RefCell::new(e))
}

/// Converte un oggetto evento in messaggio MIDI (se rappresenta un evento).
pub fn msg_from_vals(ev: &EventObj) -> Option<MidiMsg> {
    let n = |k: &str, d: f64| ev.fields.get(k).map(|v| v.number()).unwrap_or(d);
    let c = |v: f64| v.round().clamp(0.0, 127.0) as u8;
    match ev.class {
        "NoteOn" => Some(MidiMsg::NoteOn { pitch: c(n("pitch", 60.0)), velocity: c(n("velocity", 100.0)) }),
        "NoteOff" => Some(MidiMsg::NoteOff { pitch: c(n("pitch", 60.0)), velocity: c(n("velocity", 64.0)) }),
        "ControlChange" => Some(MidiMsg::Cc { cc: c(n("number", 1.0)), value: c(n("value", 0.0)) }),
        "PitchBend" => Some(MidiMsg::PitchBend((n("value", 0.0) + 8192.0).round().clamp(0.0, 16383.0) as u16)),
        "ChannelPressure" => Some(MidiMsg::Aftertouch(c(n("value", 0.0)))),
        "PolyPressure" => Some(MidiMsg::PolyAftertouch { pitch: c(n("pitch", 60.0)), value: c(n("value", 0.0)) }),
        "ProgramChange" => Some(MidiMsg::Program(c(n("number", 0.0)))),
        _ => None,
    }
}
