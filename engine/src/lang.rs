//! Lingua dell'interfaccia (italiano / inglese), condivisa da tutti i moduli.
//!
//! I testi sono scritti in coppia nel codice: `tx("Salva", "Save")`, così nessuna
//! traduzione può mancare. Per i testi con valori: `tf!("{n} note", "{n} notes")`.

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Italian,
    English,
}

pub fn set(lang: Lang) {
    ENGLISH.store(lang == Lang::English, Ordering::Relaxed);
}

pub fn current() -> Lang {
    if english() { Lang::English } else { Lang::Italian }
}

#[inline]
pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// Sceglie il testo nella lingua corrente.
#[inline]
pub fn tx(it: &'static str, en: &'static str) -> &'static str {
    if english() { en } else { it }
}

/// Come `format!`, con il modello nella lingua corrente.
#[macro_export]
macro_rules! tf {
    ($it:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::lang::english() { format!($en $(, $arg)*) } else { format!($it $(, $arg)*) }
    };
}
