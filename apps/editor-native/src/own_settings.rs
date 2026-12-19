//! Jueony's own small choices that Hangul's 환경 설정 has no row for (PDF and picture output, the
//! print watermark, 문서 시작 도우미, 문서마당's folder), kept as `key<TAB>value` lines in
//! `output_settings.tsv` beside the other user data. Tests never read or write the user's file.

use std::cell::RefCell;
use std::collections::BTreeMap;

thread_local! {
    static CACHE: RefCell<Option<BTreeMap<String, String>>> = const { RefCell::new(None) };
}

fn unescape(value: &str) -> String {
    let mut out = String::new();
    let mut units = value.chars();
    while let Some(unit) = units.next() {
        if unit != '\\' {
            out.push(unit);
            continue;
        }
        match units.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

fn parse(source: &str) -> BTreeMap<String, String> {
    source.trim_start_matches('\u{feff}').lines().filter_map(|line| {
        let (key, value) = line.split_once('\t')?;
        Some((key.to_owned(), unescape(value)))
    }).collect()
}

fn format(values: &BTreeMap<String, String>) -> String {
    values.iter().map(|(key, value)| {
        format!("{key}\t{}\n", value.replace('\\', "\\\\").replace('\t', "\\t").replace('\r', "").replace('\n', "\\n"))
    }).collect()
}

fn file() -> Option<std::path::PathBuf> {
    if cfg!(test) { None } else { crate::phrases::named_file("output_settings.tsv") }
}

/// The kept value of `key`, empty when none is kept.
pub(crate) fn text(key: &str) -> String {
    CACHE.with_borrow_mut(|cache| {
        cache.get_or_insert_with(|| file().and_then(|path| std::fs::read_to_string(path).ok()).map(|source| parse(&source)).unwrap_or_default())
            .get(key).cloned().unwrap_or_default()
    })
}

pub(crate) fn number(key: &str) -> Option<i64> {
    text(key).trim().parse().ok()
}

/// A kept switch, `start` until the user sets it.
pub(crate) fn switch(key: &str, start: bool) -> bool {
    match text(key).trim() { "1" => true, "0" => false, _ => start }
}

/// Keeps `values` beside the others. False when the file cannot be written.
pub(crate) fn save(values: &[(&str, String)]) -> bool {
    let _ = text("");
    CACHE.with_borrow_mut(|cache| {
        let kept = cache.get_or_insert_with(BTreeMap::new);
        // Another Jueony window may have saved since.
        if let Some(source) = file().and_then(|path| std::fs::read_to_string(path).ok()) {
            *kept = parse(&source);
        }
        for (key, value) in values {
            kept.insert((*key).to_owned(), value.clone());
        }
        match file() {
            Some(path) => std::fs::write(path, format(kept)).is_ok(),
            None => cfg!(test),
        }
    })
}
