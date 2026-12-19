//! 찾기 and 찾아 바꾸기's 서식 찾기 menu: special characters, and the 글자 모양, 문단 모양 and 스타일
//! to look for and to give. They stay set between openings, as Hangul keeps their check marks.

use std::cell::RefCell;

use jueony_editor_native::story_edits::StoryFormat;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::Controls::{edt1, edt2, psh1, psh2};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetDlgItem, GetWindowRect, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING, SendMessageW,
    TPM_LEFTALIGN, TPM_RETURNCMD, TPM_TOPALIGN, TrackPopupMenu,
};
use windows::core::PCWSTR;

use crate::find_format_dialog as dialogs;

/// What 찾기 looks for besides the text, and what 바꾸기 gives.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Formats {
    pub(crate) find: StoryFormat,
    /// 찾을 내용 무시: every text with the format is found.
    pub(crate) any_text: bool,
    pub(crate) replace: StoryFormat,
    /// 바꿀 내용 무시: only the format changes.
    pub(crate) keep_text: bool,
}

#[derive(Default)]
struct Choices {
    fonts: Vec<String>,
    styles: Vec<(u8, String, bool)>,
}

thread_local! {
    static FORMATS: RefCell<Formats> = RefCell::new(Formats::default());
    static CHOICES: RefCell<Choices> = RefCell::new(Choices::default());
}

/// The formats set now.
pub(crate) fn current() -> Formats {
    FORMATS.with_borrow(Clone::clone)
}

/// Whether a search or a replacement goes by format.
pub(crate) fn active() -> bool {
    FORMATS.with_borrow(|formats| formats.find != StoryFormat::default() || formats.replace != StoryFormat::default())
}

/// What the dialogs offer: the document's fonts and styles. A style number of another document
/// is let go.
pub(crate) fn offer(fonts: Vec<String>, styles: Vec<(u8, String, bool)>) {
    let changed = CHOICES.with_borrow(|choices| !choices.styles.is_empty() && choices.styles != styles);
    if changed {
        FORMATS.with_borrow_mut(|formats| {
            formats.find.style = None;
            formats.replace.style = None;
        });
    }
    CHOICES.set(Choices { fonts, styles });
}

/// The special characters' names, what they are typed as and what they stand for.
const SPECIALS: [(&str, &str); 5] = [("탭", "^t"), ("문단 끝", "^n"), ("강제 줄 나눔", "^l"), ("고정 폭 빈칸", "^s"), ("묶음 빈칸", "^r")];

/// Whether `text` names a special character.
pub(crate) fn has_specials(text: &str) -> bool {
    !expressions() && SPECIALS.iter().any(|(_, code)| text.contains(code))
}

/// 조건식 사용: `^` is a paragraph's start there.
fn expressions() -> bool {
    jueony_editor_native::search::active_search_options().expression
}

/// `text` with its special characters, and whether it asks for a paragraph's end (`^n` last).
pub(crate) fn expanded(text: &str) -> (String, bool) {
    if expressions() {
        return (text.to_owned(), false);
    }
    let (text, at_end) = match text.strip_suffix("^n") {
        Some(rest) => (rest, true),
        None => (text, false),
    };
    let text = text.replace("^t", "\t").replace("^l", "\n").replace("^s", "\u{2007}").replace("^r", "\u{a0}");
    (text, at_end)
}

/// 다음 찾기 and 바꾸기 work without text while a format is set. Windows greys them when 찾을 내용
/// is empty.
pub(crate) fn enable_buttons(window: HWND) {
    if !active() {
        return;
    }
    for id in [1, psh1 as i32, psh2 as i32] {
        if let Ok(button) = unsafe { GetDlgItem(Some(window), id) } {
            let _ = unsafe { EnableWindow(button, true) };
        }
    }
}

/// The menu under 서식 beside 찾을 내용 (or 바꿀 내용 with `replace`).
pub(crate) fn menu(window: HWND, button: u16, replace: bool) {
    let formats = current();
    let format = if replace { &formats.replace } else { &formats.find };
    let what = if replace { "바꿀" } else { "찾을" };
    let ignored = if replace { formats.keep_text } else { formats.any_text };
    let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return };
    let add = |id: usize, text: &str, checked: bool, on: bool| {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let mut flags = MF_STRING;
        if checked {
            flags |= MF_CHECKED;
        }
        if !on {
            flags |= MF_GRAYED;
        }
        let _ = unsafe { AppendMenuW(menu, flags, id, PCWSTR(wide.as_ptr())) };
    };
    for (index, (name, code)) in SPECIALS.iter().enumerate() {
        // 바꿀 내용 keeps paragraphs apart as they are.
        add(index + 1, &format!("{name} ({code})"), false, !(replace && *code == "^n"));
    }
    let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
    add(11, &format!("{what} 글자 모양..."), format.character != Default::default(), true);
    add(12, &format!("{what} 문단 모양..."), format.paragraph != Default::default(), true);
    add(13, &format!("{what} 스타일..."), format.style.is_some(), true);
    let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
    add(14, &format!("{what} 내용 무시"), ignored, *format != StoryFormat::default());
    add(15, "서식 모두 해제", false, *format != StoryFormat::default());
    let mut area = RECT::default();
    if let Ok(button) = unsafe { GetDlgItem(Some(window), i32::from(button)) } {
        let _ = unsafe { GetWindowRect(button, &mut area) };
    }
    let chosen = unsafe { TrackPopupMenu(menu, TPM_RETURNCMD | TPM_LEFTALIGN | TPM_TOPALIGN, area.left, area.bottom, None, window, None) }.0;
    let _ = unsafe { DestroyMenu(menu) };
    let mut format = format.clone();
    let mut ignored = ignored;
    match chosen {
        1..=5 => {
            let code = SPECIALS[chosen as usize - 1].1;
            insert_text(window, if replace { edt2 } else { edt1 }, code);
            return;
        }
        11 => {
            let fonts = CHOICES.with_borrow(|choices| choices.fonts.clone());
            let Some(picked) = dialogs::characters(window, &format!("{what} 글자 모양"), &fonts, &format.character) else { return };
            format.character = picked;
        }
        12 => {
            let Some(picked) = dialogs::paragraphs(window, &format!("{what} 문단 모양"), &format.paragraph) else { return };
            format.paragraph = picked;
        }
        13 => {
            let styles = CHOICES.with_borrow(|choices| choices.styles.clone());
            let Some(picked) = dialogs::style(window, &format!("{what} 스타일"), &styles, format.style) else { return };
            format.style = picked;
        }
        14 => ignored = !ignored,
        15 => {
            format = StoryFormat::default();
            ignored = false;
        }
        _ => return,
    }
    if format == StoryFormat::default() {
        ignored = false;
    }
    FORMATS.with_borrow_mut(|formats| {
        if replace {
            formats.replace = format;
            formats.keep_text = ignored;
        } else {
            formats.find = format;
            formats.any_text = ignored;
        }
    });
    enable_buttons(window);
}

/// Types `text` into the box `id` where its caret is.
fn insert_text(window: HWND, id: u32, text: &str) {
    const EM_REPLACESEL: u32 = 0x00C2;
    if let Ok(edit) = unsafe { GetDlgItem(Some(window), id as i32) } {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(edit, EM_REPLACESEL, Some(WPARAM(1)), Some(LPARAM(wide.as_ptr() as isize))) };
    }
}
