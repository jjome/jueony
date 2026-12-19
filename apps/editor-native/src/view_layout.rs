//! What the editing window shows around the document, kept between runs: 쪽 배열, 화면 잠금, the
//! rulers and scroll bars, the task panes and the docked tool bars. One `key=value` line each in
//! `view_layout.txt`, with Jueony's other data files.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

const FILE: &str = "view_layout.txt";

thread_local! {
    static VALUES: RefCell<Option<BTreeMap<String, String>>> = const { RefCell::new(None) };
    /// The four bars' states, read on every layout: 가로·세로 눈금자, 가로·세로 이동 막대.
    static BARS: Cell<Option<[bool; 4]>> = const { Cell::new(None) };
}

fn parse(text: &str) -> BTreeMap<String, String> {
    text.lines().filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim().to_owned(), value.trim().to_owned())).collect()
}

fn with_values<T>(use_values: impl FnOnce(&mut BTreeMap<String, String>) -> T) -> T {
    VALUES.with_borrow_mut(|values| {
        use_values(values.get_or_insert_with(|| {
            // Tests never read the user's file.
            let text = if cfg!(test) { None } else {
                crate::phrases::named_file(FILE).and_then(|path| std::fs::read_to_string(path).ok())
            };
            parse(&text.unwrap_or_default())
        }))
    })
}

pub(crate) fn value(key: &str) -> Option<String> {
    with_values(|values| values.get(key).cloned())
}

/// Keeps `value` under `key`, also for the next run. A file that cannot be written leaves the
/// choice for this run only.
pub(crate) fn set_value(key: &str, value: &str) {
    let text = with_values(|values| {
        if values.get(key).is_some_and(|kept| kept == value) {
            return None;
        }
        values.insert(key.to_owned(), value.replace(['\r', '\n'], " "));
        Some(values.iter().map(|(key, value)| format!("{key}={value}\n")).collect::<String>())
    });
    if let Some(text) = text.filter(|_| !cfg!(test)) {
        if let Some(path) = crate::phrases::named_file(FILE) {
            let _ = std::fs::write(path, text);
        }
    }
}

pub(crate) fn flag(key: &str, start: bool) -> bool {
    value(key).map_or(start, |value| value == "1")
}

pub(crate) fn set_flag(key: &str, on: bool) {
    set_value(key, if on { "1" } else { "0" });
}

/// A bar around the document that can be shown or hidden by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bar {
    HorizontalRuler,
    VerticalRuler,
    HorizontalScroll,
    VerticalScroll,
}

impl Bar {
    const ALL: [Self; 4] = [Self::HorizontalRuler, Self::VerticalRuler, Self::HorizontalScroll, Self::VerticalScroll];

    const fn key(self) -> &'static str {
        match self {
            Self::HorizontalRuler => "ruler-horizontal",
            Self::VerticalRuler => "ruler-vertical",
            Self::HorizontalScroll => "scroll-horizontal",
            Self::VerticalScroll => "scroll-vertical",
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|bar| *bar == self).unwrap_or(0)
    }
}

pub(crate) fn shown(bar: Bar) -> bool {
    BARS.get().unwrap_or_else(|| {
        let bars = Bar::ALL.map(|bar| flag(bar.key(), true));
        BARS.set(Some(bars));
        bars
    })[bar.index()]
}

pub(crate) fn toggle(bar: Bar) {
    let on = !shown(bar);
    set_flag(bar.key(), on);
    BARS.set(None);
}

/// 화면 잠금: the zoom stays as it is, whatever the wheel or a jump in the document asks for.
pub(crate) fn zoom_locked() -> bool {
    flag("zoom-locked", false)
}

/// Takes the kept 쪽 배열 up when a window opens.
pub(crate) fn restore_arrangement() {
    if let Some(text) = value("page-arrangement") {
        crate::page_arrangement::set_arrangement(crate::page_arrangement::Arrangement::from_text(&text));
    }
}
