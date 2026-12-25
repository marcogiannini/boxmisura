//! Lingua dell'interfaccia: italiano, oppure inglese per tutti gli altri sistemi.

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn detect() -> bool {
    let l = std::env::var("BOXMISURA_LANG").ok().or_else(sys_locale::get_locale).unwrap_or_default();
    !l.to_lowercase().starts_with("it")
}
pub fn set_english(v: bool) {
    ENGLISH.store(v, Ordering::Relaxed);
}
pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}
/// Sceglie il testo nella lingua in uso.
pub fn tr(it: &'static str, en: &'static str) -> &'static str {
    if english() { en } else { it }
}
/// Numero con la virgola in italiano e il punto in inglese.
pub fn num(v: f64, dec: usize) -> String {
    let v = if v.abs() < 0.5 * 10f64.powi(-(dec as i32)) { 0.0 } else { v };
    let s = format!("{v:.dec$}");
    if english() { s } else { s.replace('.', ",") }
}
pub fn parse(s: &str) -> Option<f64> {
    s.trim().trim_end_matches("m²").trim_end_matches('m').trim().replace(',', ".").parse().ok()
}
