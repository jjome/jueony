//! 한자 사전 (Shift+F9). Hangul opens its dictionary program on the 한자 dictionary: a word box
//! and 찾기 at the top, the headword list on the left and the explanation on the right. Jueony lays
//! its window out the same way and answers only from the tables it ships: readings and
//! radicals from the Unicode Unihan database, words and 새김 from libhangul's Hanja dictionary.

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, SendMessageW, SetWindowLongPtrW,
    SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};
use crate::{hanja, hanja_dictionary};

const FIND: u16 = IDOK.0 as u16;
const CLOSE: u16 = IDCANCEL.0 as u16;
const QUERY: u16 = 2960;
const LIST: u16 = 2961;
const EXPLAIN: u16 = 2962;
const STATUS: u16 = 2963;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// Headwords shown for one search, and words listed under one Hanja.
const MAX_ENTRIES: usize = 300;
const MAX_WORDS: usize = 40;

static LAYOUT: Layout = Layout { width: 640, height: 424, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 10] = [
    c(0, Kind::Label, [16, 12, 120, 20], "찾는 낱말"),
    field(QUERY, [20, 36, 290, 22], ""),
    c(FIND, Kind::DefaultButton, [324, 34, 80, 26], "찾기(&F)"),
    c(CLOSE, Kind::Button, [544, 12, 84, 26], "닫기"),
    c(0, Kind::Section, [16, 74, 200, 16], "표제어"),
    c(LIST, Kind::List, [16, 98, 200, 280], ""),
    c(0, Kind::Section, [232, 74, 396, 16], "설명"),
    c(EXPLAIN, Kind::TextArea, [236, 98, 388, 280], ""),
    c(STATUS, Kind::Status, [16, 388, 612, 28], ""),
    c(0, Kind::Label, [420, 38, 120, 20], "한자 · 한글 낱말"),
];

/// One headword: a Hanja or a Hanja word, and its reading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) written: String,
    pub(crate) reading: String,
}

fn is_hanja(ch: char) -> bool {
    hanja::reading(ch).is_some()
}

/// The headwords for what was typed. Hanja are looked up as a word and one by one; a Hangul word
/// lists its Hanja words, and one syllable also the Hanja read so.
pub(crate) fn lookup(query: &str) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut push = |written: String, reading: String| {
        if !entries.iter().any(|entry| entry.written == written) {
            entries.push(Entry { written, reading });
        }
    };
    let written: String = query.chars().filter(|ch| is_hanja(*ch)).collect();
    if !written.is_empty() {
        if written.chars().count() > 1 {
            let reading = hanja_dictionary::word_reading(&written).map(str::to_owned)
                .unwrap_or_else(|| written.chars().filter_map(hanja::reading).collect());
            push(written.clone(), reading);
        }
        for ch in written.chars() {
            push(ch.to_string(), hanja::reading(ch).map(String::from).unwrap_or_default());
        }
    } else {
        let hangul: String = query.chars().filter(|ch| hanja::is_syllable(*ch)).collect();
        for word in hanja_dictionary::words(&hangul) {
            push((*word).to_owned(), hangul.clone());
        }
        let mut syllables = hangul.chars();
        if let (Some(syllable), None) = (syllables.next(), syllables.next()) {
            for candidate in hanja::candidates(syllable) {
                push(candidate.hanja.to_string(), syllable.to_string());
            }
        }
    }
    entries.truncate(MAX_ENTRIES);
    entries
}

/// The explanation of a headword, as the 설명 box shows it.
pub(crate) fn describe(entry: &Entry) -> String {
    let mut lines = vec![format!("{}  [{}]", entry.written, entry.reading), String::new()];
    let mut chars = entry.written.chars();
    if let (Some(single), None) = (chars.next(), chars.next()) {
        lines.push(format!("새김: {}", hanja_dictionary::meaning(single).unwrap_or("(자료에 없음)")));
        if let Some(radical) = hanja_dictionary::radical_of(single) {
            let glyph = hanja_dictionary::radical_glyph(radical.radical).map(String::from).unwrap_or_default();
            lines.push(format!("부수: {glyph} ({}번), 부수 밖 {}획, 총 {}획", radical.radical, radical.extra, radical.total));
        }
        if let Some(candidate) = hanja::reading(single)
            .and_then(|reading| hanja::candidates(reading).iter().find(|candidate| candidate.hanja == single))
        {
            let mut sets = Vec::new();
            if candidate.education { sets.push("교육용"); }
            if candidate.ks { sets.push("KS 한자"); }
            if candidate.name { sets.push("인명용"); }
            if !sets.is_empty() {
                lines.push(format!("분류: {}", sets.join(" · ")));
            }
        }
        let words = hanja_dictionary::words_with(single, MAX_WORDS);
        if !words.is_empty() {
            lines.push(String::new());
            lines.push("이 한자가 쓰인 낱말".to_owned());
            lines.extend(words.iter().map(|(hangul, written)| format!("{written}  {hangul}")));
        }
    } else {
        lines.push("글자별 새김".to_owned());
        for ch in entry.written.chars() {
            let reading = hanja::reading(ch).map(String::from).unwrap_or_default();
            lines.push(format!("{ch} {reading}: {}", hanja_dictionary::meaning(ch).unwrap_or("(자료에 없음)")));
        }
    }
    lines.join("\r\n")
}

struct State {
    query: String,
    entries: RefCell<Vec<Entry>>,
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

fn set_text(window: HWND, id: u16, value: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

/// Shows 한자 사전, looking `query` up at once when it is not empty.
pub(crate) fn show(owner: HWND, query: &str) {
    let state = State { query: query.to_owned(), entries: RefCell::new(Vec::new()) };
    let template = hd::template("한자 사전", &LAYOUT);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return };
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
}

fn search(window: HWND, state: &State) {
    let query = text(window, QUERY);
    let entries = lookup(&query);
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(LIST)) }) else { return };
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for entry in &entries {
        let wide: Vec<u16> = format!("{}\t{}", entry.written, entry.reading).encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    let status = if query.trim().is_empty() {
        "한자나 한글 낱말을 넣고 찾기를 누르세요.".to_owned()
    } else if entries.is_empty() {
        format!("'{}'은(는) 한자 사전에 없습니다.", query.trim())
    } else {
        format!("표제어 {}개", entries.len())
    };
    set_text(window, STATUS, &format!("{status}  자료: Unicode Unihan, libhangul 한자 사전"));
    if !entries.is_empty() {
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None) };
    }
    *state.entries.borrow_mut() = entries;
    explain(window, state);
}

fn explain(window: HWND, state: &State) {
    let chosen = unsafe { GetDlgItem(Some(window), i32::from(LIST)) }.ok()
        .and_then(|list| usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok());
    let value = chosen.and_then(|index| state.entries.borrow().get(index).map(describe)).unwrap_or_default();
    set_text(window, EXPLAIN, &value);
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Ok(explain) = unsafe { GetDlgItem(Some(window), i32::from(EXPLAIN)) } {
            // EM_SETREADONLY: the explanation is read, not edited.
            unsafe { SendMessageW(explain, 0x00CF, Some(WPARAM(1)), None) };
        }
        if let Some(state) = unsafe { (parameter.0 as *const State).as_ref() } {
            set_text(window, QUERY, &state.query);
            search(window, state);
        }
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CLOSE as isize) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CLOSE, 0) => {
            let _ = unsafe { EndDialog(window, CLOSE as isize) };
        }
        (FIND, 0) => search(window, state),
        // LBN_SELCHANGE
        (LIST, 1) => explain(window, state),
        // LBN_DBLCLK on a headword looks the headword itself up, as following a word in Hangul's list.
        (LIST, 2) => {
            let chosen = unsafe { GetDlgItem(Some(window), i32::from(LIST)) }.ok()
                .and_then(|list| usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok())
                .and_then(|index| state.entries.borrow().get(index).cloned());
            if let Some(entry) = chosen {
                set_text(window, QUERY, &entry.written);
                search(window, state);
            }
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::{Entry, describe, lookup};

    #[test]
    fn hanja_dictionary_looks_up_hanja_and_hangul_words() {
        let found = lookup("韓國");
        assert_eq!(found[0], Entry { written: "韓國".into(), reading: "한국".into() });
        assert!(found.iter().any(|entry| entry.written == "韓" && entry.reading == "한"));
        assert!(found.iter().any(|entry| entry.written == "國" && entry.reading == "국"));
        let words = lookup("한국");
        assert!(words.iter().any(|entry| entry.written == "韓國" && entry.reading == "한국"));
        let syllable = lookup(" 한 ");
        assert!(syllable.iter().any(|entry| entry.written == "韓"));
        assert!(syllable.len() <= 300);
        assert!(lookup("abc").is_empty());
        assert!(lookup("").is_empty());
    }

    #[test]
    fn hanja_explanation_gives_meaning_radical_and_words() {
        let single = describe(&Entry { written: "韓".into(), reading: "한".into() });
        assert!(single.starts_with("韓  [한]"));
        assert!(single.contains("새김: 나라 이름 한, 한나라 한"));
        assert!(single.contains("(178번), 부수 밖 8획, 총 17획"));
        assert!(single.contains("韓國  한국"));
        let word = describe(&Entry { written: "韓國".into(), reading: "한국".into() });
        assert!(word.contains("글자별 새김"));
        assert!(word.contains("韓 한: 나라 이름 한"));
    }
}
