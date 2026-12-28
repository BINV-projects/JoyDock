//! Язык программы и перевод тех надписей, которые рисует сама программа, а не окно
use crate::config;
use serde_json::{Map, Value};
use std::sync::Mutex;

macro_rules! dict { ($($c:literal),*) => { &[$(($c, include_str!(concat!("../../ui/lang/", $c, ".js")))),*] } }
const DICTS: &[(&str, &str)] = dict!("en", "kk", "uk", "uz", "tr", "de", "fr", "es", "pt", "pl");
static CUR: Mutex<Option<(&'static str, Map<String, Value>)>> = Mutex::new(None);

fn known(s: &str) -> Option<&'static str> { let s = s.to_lowercase(); let s = s.split(['-', '_']).next().unwrap_or(""); if s == "ru" { Some("ru") } else { DICTS.iter().find(|d| d.0 == s).map(|d| d.0) } }
fn system() -> &'static str {
    let mut b = [0u16; 85];
    let id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    let n = unsafe { windows::Win32::Globalization::LCIDToLocaleName(id as u32, Some(&mut b), 0) };
    known(&String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize])).unwrap_or("en")
}
/// Выбранный язык. Кто пользовался JoyDock до появления языков, остаётся на русском.
pub fn lang() -> &'static str {
    match config::get("lang").as_str().unwrap_or("") { "" if config::on("tourDone") => "ru", "" | "auto" => system(), l => known(l).unwrap_or("en") }
}
fn parse(s: &str) -> Map<String, Value> { serde_json::from_str(s.trim().trim_start_matches("window.DICT=").trim_end_matches(';')).unwrap_or_default() }

pub fn tr(s: &str) -> String {
    let l = lang();
    if l == "ru" { return s.into() }
    let Ok(mut g) = CUR.lock() else { return s.into() };
    if g.as_ref().is_none_or(|c| c.0 != l) { *g = DICTS.iter().find(|d| d.0 == l).map(|d| (d.0, parse(d.1))) }
    g.as_ref().map(|c| find(&c.1, s)).unwrap_or_else(|| s.into())
}
/// Целая фраза или «начало: подробности»
fn find(d: &Map<String, Value>, s: &str) -> String {
    if let Some(v) = d.get(s).and_then(|v| v.as_str()) { return v.into() }
    if let Some((a, b)) = s.split_once(": ") { if let Some(v) = d.get(&format!("{a}: {{0}}")).and_then(|v| v.as_str()) { return v.replace("{0}", &find(d, b)) } }
    s.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn dictionaries_are_complete() {
        let n = parse(DICTS[0].1).len();
        assert!(n > 650, "{n}");
        for (c, t) in DICTS { let d = parse(t); assert_eq!(d.len(), n, "{c}"); assert_ne!(find(&d, "Скриншот сохранён"), "Скриншот сохранён"); assert!(find(&d, "Запись не получилась: 5").contains('5'), "{c}") }
        assert_eq!((known("pt-BR"), known("RU"), known("zh-CN")), (Some("pt"), Some("ru"), None));
    }
}
