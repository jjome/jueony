//! Hangul 2024's 글자 바꾸기 dialogs (편집 메뉴): 대문자/소문자 바꾸기, 전각/반각 바꾸기, 일어
//! 바꾸기 and 간체/번체 바꾸기. Positions follow Hangul's own (314 x 336, 379 x 264, 429 x 169 and
//! 350 x 120 with their title bars), read through UI Automation on 12-14. Hangul draws its choices
//! as picture buttons; Jueony uses radio buttons with the same words in the same places. Each
//! dialog starts with the last choice while Jueony runs; the first time it starts with Hangul's
//! defaults (모두 대문자로; 모두 반각으로 with 숫자, 영문자 and 기호; 히라가나를 가타카나로;
//! 간체를 번체로).

use std::cell::Cell;

use jueony_editor_native::CharacterConversion;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetParent, GetWindowLongPtrW, IDCANCEL, IDOK,
    SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c};

const CONVERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
/// 대문자/소문자 바꾸기's six ways, in Hangul's order.
const CASE_FIRST: u16 = 2800;
const HALF: u16 = 2810;
const FULL: u16 = 2811;
/// 바꿀 대상 boxes: 숫자, 영문자, 기호, 가타카나, 한글 자모 (bit n of the targets).
const TARGET_FIRST: u16 = 2820;
const HIRAGANA_TO_KATAKANA: u16 = 2830;
const KATAKANA_TO_HIRAGANA: u16 = 2831;
const SIMPLIFIED_TO_TRADITIONAL: u16 = 2840;
const TRADITIONAL_TO_SIMPLIFIED: u16 = 2841;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static CASE: Layout = Layout { width: 312, height: 305, controls: &CASE_CONTROLS, decor: &[] };

static CASE_CONTROLS: [Control; 8] = [
    c(CONVERT, Kind::DefaultButton, [220, 11, 80, 28], "바꾸기(&D)"),
    c(CANCEL, Kind::Button, [220, 45, 80, 28], "취소"),
    c(CASE_FIRST, Kind::Radio, [29, 24, 165, 38], "모두 대문자로(&U)"),
    c(CASE_FIRST + 1, Kind::Radio, [29, 68, 165, 38], "모두 소문자로(&L)"),
    c(CASE_FIRST + 2, Kind::Radio, [29, 112, 165, 38], "대/소문자 서로 바꿈(&X)"),
    c(CASE_FIRST + 3, Kind::Radio, [29, 156, 175, 38], "단어 첫 글자만 대문자로(&W)"),
    c(CASE_FIRST + 4, Kind::Radio, [29, 200, 175, 38], "문장 첫 글자를 대문자로(&S)"),
    c(CASE_FIRST + 5, Kind::Radio, [29, 244, 175, 38], "문장 첫 글자만 대문자로(&C)"),
];

static WIDTH: Layout = Layout { width: 377, height: 233, controls: &WIDTH_CONTROLS, decor: &[] };

static WIDTH_CONTROLS: [Control; 11] = [
    c(CONVERT, Kind::DefaultButton, [285, 11, 80, 28], "바꾸기(&D)"),
    c(CANCEL, Kind::Button, [285, 45, 80, 28], "취소"),
    c(0, Kind::Section, [30, 21, 230, 16], "바꿀 방법"),
    c(HALF, Kind::Radio, [41, 68, 104, 20], "모두 반각으로(&H)"),
    c(FULL, Kind::Radio, [147, 68, 104, 20], "모두 전각으로(&F)"),
    c(0, Kind::Section, [30, 116, 230, 16], "바꿀 대상"),
    c(TARGET_FIRST, Kind::Check, [41, 141, 70, 18], "숫자(&N)"),
    c(TARGET_FIRST + 1, Kind::Check, [135, 141, 80, 18], "영문자(&A)"),
    c(TARGET_FIRST + 2, Kind::Check, [41, 165, 70, 18], "기호(&S)"),
    c(TARGET_FIRST + 3, Kind::Check, [135, 165, 90, 18], "가타카나(&G)"),
    c(TARGET_FIRST + 4, Kind::Check, [41, 189, 94, 18], "한글 자모(&K)"),
];

static KANA: Layout = Layout { width: 427, height: 138, controls: &KANA_CONTROLS, decor: &[] };

static KANA_CONTROLS: [Control; 5] = [
    c(CONVERT, Kind::DefaultButton, [335, 11, 80, 28], "바꾸기(&D)"),
    c(CANCEL, Kind::Button, [335, 45, 80, 28], "취소"),
    c(HIRAGANA_TO_KATAKANA, Kind::Radio, [29, 24, 170, 18], "히라가나를 가타카나로(&K)"),
    c(KATAKANA_TO_HIRAGANA, Kind::Radio, [29, 48, 170, 18], "가타카나를 히라가나로(&H)"),
    c(0, Kind::Label, [29, 79, 280, 36], "블록 안의 히라가나와 가타카나를 서로 바꿉니다. 반각 가타카나는 바꾸지 않습니다."),
];

static CHINESE: Layout = Layout { width: 348, height: 89, controls: &CHINESE_CONTROLS, decor: &[] };

static CHINESE_CONTROLS: [Control; 4] = [
    c(CONVERT, Kind::DefaultButton, [256, 11, 80, 28], "바꾸기(&D)"),
    c(CANCEL, Kind::Button, [256, 45, 80, 28], "취소"),
    c(SIMPLIFIED_TO_TRADITIONAL, Kind::Radio, [29, 24, 126, 18], "간체를 번체로(&T)"),
    c(TRADITIONAL_TO_SIMPLIFIED, Kind::Radio, [29, 48, 126, 18], "번체를 간체로(&S)"),
];

/// Which of the four dialogs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dialog {
    Case,
    Width,
    Kana,
    Chinese,
}

/// What a dialog chose: one of the wrapper's conversions, or 간체/번체 바꾸기 (`traditional` for
/// 간체를 번체로), which Jueony plans itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Characters(CharacterConversion),
    Chinese { traditional: bool },
}

thread_local! {
    static LAST_CASE: Cell<Choice> = const { Cell::new(Choice::Characters(CharacterConversion::Case(0))) };
    static LAST_WIDTH: Cell<Choice> = const { Cell::new(Choice::Characters(CharacterConversion::Width { full: false, targets: 0b111 })) };
    static LAST_KANA: Cell<Choice> = const { Cell::new(Choice::Characters(CharacterConversion::Kana { katakana: true })) };
    static LAST_CHINESE: Cell<Choice> = const { Cell::new(Choice::Chinese { traditional: true }) };
    /// Answers the next dialog instead of showing it, for window tests.
    #[cfg(test)]
    pub(crate) static SCRIPTED: std::cell::RefCell<Option<Option<CharacterConversion>>> = const { std::cell::RefCell::new(None) };
    /// Answers the next 간체/번체 바꾸기 instead of showing it, for window tests.
    #[cfg(test)]
    pub(crate) static SCRIPTED_CHINESE: std::cell::RefCell<Option<Option<bool>>> = const { std::cell::RefCell::new(None) };
}

fn last(dialog: Dialog) -> &'static std::thread::LocalKey<Cell<Choice>> {
    match dialog {
        Dialog::Case => &LAST_CASE,
        Dialog::Width => &LAST_WIDTH,
        Dialog::Kana => &LAST_KANA,
        Dialog::Chinese => &LAST_CHINESE,
    }
}

struct State {
    choice: Cell<Choice>,
    chosen: Cell<bool>,
}

/// Shows one of the 글자 바꾸기 dialogs (not 간체/번체 바꾸기); returns the conversion for 바꾸기.
pub(crate) fn choose(owner: HWND, dialog: Dialog) -> Option<CharacterConversion> {
    #[cfg(test)]
    if let Some(scripted) = SCRIPTED.take() {
        return scripted;
    }
    match show(owner, dialog)? {
        Choice::Characters(conversion) => Some(conversion),
        Choice::Chinese { .. } => None,
    }
}

/// Shows 간체/번체 바꾸기; returns true for 간체를 번체로 and false for 번체를 간체로.
pub(crate) fn choose_chinese(owner: HWND) -> Option<bool> {
    #[cfg(test)]
    if let Some(scripted) = SCRIPTED_CHINESE.take() {
        return scripted;
    }
    match show(owner, Dialog::Chinese)? {
        Choice::Chinese { traditional } => Some(traditional),
        Choice::Characters(_) => None,
    }
}

fn show(owner: HWND, dialog: Dialog) -> Option<Choice> {
    let state = State { choice: Cell::new(last(dialog).get()), chosen: Cell::new(false) };
    let (title, layout) = match dialog {
        Dialog::Case => ("대문자/소문자 바꾸기", &CASE),
        Dialog::Width => ("전각/반각 바꾸기", &WIDTH),
        Dialog::Kana => ("일어 바꾸기", &KANA),
        Dialog::Chinese => ("간체/번체 바꾸기", &CHINESE),
    };
    let template = hd::template(title, layout);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    if !state.chosen.get() {
        return None;
    }
    let choice = state.choice.get();
    last(dialog).set(choice);
    Some(choice)
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn checked(window: HWND, id: u16) -> bool {
    (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0
}

fn show_choice(window: HWND, choice: Choice) {
    let choice = match choice {
        Choice::Characters(conversion) => conversion,
        Choice::Chinese { traditional } => {
            let id = if traditional { SIMPLIFIED_TO_TRADITIONAL } else { TRADITIONAL_TO_SIMPLIFIED };
            let _ = unsafe { CheckRadioButton(window, i32::from(SIMPLIFIED_TO_TRADITIONAL), i32::from(TRADITIONAL_TO_SIMPLIFIED), i32::from(id)) };
            return;
        }
    };
    match choice {
        CharacterConversion::Case(kind) => {
            let _ = unsafe { CheckRadioButton(window, i32::from(CASE_FIRST), i32::from(CASE_FIRST + 5), i32::from(CASE_FIRST + u16::from(kind.min(5)))) };
        }
        CharacterConversion::Width { full, targets } => {
            let _ = unsafe { CheckRadioButton(window, i32::from(HALF), i32::from(FULL), i32::from(if full { FULL } else { HALF })) };
            for bit in 0..5 {
                let mark = if targets & (1 << bit) != 0 { BST_CHECKED } else { BST_UNCHECKED };
                let _ = unsafe { CheckDlgButton(window, i32::from(TARGET_FIRST + bit), mark) };
            }
        }
        CharacterConversion::Kana { katakana } => {
            let id = if katakana { HIRAGANA_TO_KATAKANA } else { KATAKANA_TO_HIRAGANA };
            let _ = unsafe { CheckRadioButton(window, i32::from(HIRAGANA_TO_KATAKANA), i32::from(KATAKANA_TO_HIRAGANA), i32::from(id)) };
        }
    }
}

fn read_choice(window: HWND, previous: Choice) -> Choice {
    let previous = match previous {
        Choice::Characters(conversion) => conversion,
        Choice::Chinese { .. } => return Choice::Chinese { traditional: !checked(window, TRADITIONAL_TO_SIMPLIFIED) },
    };
    Choice::Characters(match previous {
        CharacterConversion::Case(kind) => CharacterConversion::Case(
            (0..6).find(|&at| checked(window, CASE_FIRST + at)).map_or(kind, |at| at as u8),
        ),
        CharacterConversion::Width { .. } => CharacterConversion::Width {
            full: checked(window, FULL),
            targets: (0..5).filter(|&bit| checked(window, TARGET_FIRST + bit)).fold(0, |targets, bit| targets | (1 << bit)),
        },
        CharacterConversion::Kana { .. } => CharacterConversion::Kana { katakana: !checked(window, KATAKANA_TO_HIRAGANA) },
    })
}

/// 바꾸기 needs something to change: in 전각/반각 바꾸기 at least one 바꿀 대상.
fn refresh(window: HWND, choice: Choice) {
    let ready = !matches!(choice, Choice::Characters(CharacterConversion::Width { targets: 0, .. }));
    if let Ok(button) = unsafe { GetDlgItem(Some(window), i32::from(CONVERT)) } {
        let _ = unsafe { EnableWindow(button, ready) };
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let Some(state) = state(window) else { return 1 };
        let layout = match state.choice.get() {
            Choice::Characters(CharacterConversion::Case(_)) => &CASE,
            Choice::Characters(CharacterConversion::Width { .. }) => &WIDTH,
            Choice::Characters(CharacterConversion::Kana { .. }) => &KANA,
            Choice::Chinese { .. } => &CHINESE,
        };
        hd::place(window, unsafe { GetParent(window) }.ok(), layout);
        show_choice(window, state.choice.get());
        refresh(window, state.choice.get());
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CANCEL, 0) => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        (CONVERT, 0) => {
            state.choice.set(read_choice(window, state.choice.get()));
            state.chosen.set(true);
            let _ = unsafe { EndDialog(window, CONVERT as isize) };
        }
        (id, 0) if (TARGET_FIRST..TARGET_FIRST + 5).contains(&id) || id == HALF || id == FULL => {
            state.choice.set(read_choice(window, state.choice.get()));
            refresh(window, state.choice.get());
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dialogs_keep_hangul_positions_and_defaults() {
        // Hangul's 바꾸기 and 취소 sit 12 DIPs from the right edge of each dialog.
        for layout in [&CASE, &WIDTH, &KANA, &CHINESE] {
            let convert = layout.controls[0];
            assert_eq!(layout.width - (convert.rect[0] + convert.rect[2]), 12);
        }
        assert_eq!(LAST_CASE.get(), Choice::Characters(CharacterConversion::Case(0)));
        assert_eq!(LAST_WIDTH.get(), Choice::Characters(CharacterConversion::Width { full: false, targets: 0b111 }));
        assert_eq!(LAST_KANA.get(), Choice::Characters(CharacterConversion::Kana { katakana: true }));
        // 간체/번체 바꾸기 (350 x 120 in Hangul) starts with 간체를 번체로.
        assert_eq!(LAST_CHINESE.get(), Choice::Chinese { traditional: true });
        assert_eq!((CHINESE.width, CHINESE.height), (348, 89));
        assert_eq!(CHINESE_CONTROLS[2].text, "간체를 번체로(&T)");
        assert_eq!(CHINESE_CONTROLS[3].text, "번체를 간체로(&S)");
        // The six ways in the order of the engine's numbers.
        let labels: Vec<_> = CASE_CONTROLS[2..].iter().map(|control| control.text).collect();
        assert_eq!(labels[3], "단어 첫 글자만 대문자로(&W)");
        assert_eq!(labels[5], "문장 첫 글자만 대문자로(&C)");
    }

    /// The preview converts the body block and keeps it selected over the new characters, whose
    /// UTF-8 length differs ("abc d" → "ａｂｃ　ｄ"); without a block nothing is offered.
    #[test]
    fn the_preview_converts_the_block_and_keeps_it() {
        use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextPosition, TextRange};
        let scratch = tempfile::tempdir().unwrap();
        let mut seed = jueony_editor_native::open();
        let blank = seed.create_document().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let typed = seed.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "abc def",
        }).unwrap();
        let file = scratch.path().join("block.hwpx");
        std::fs::write(&file, seed.encode_document(typed, DocumentFormat::Hwpx).unwrap()).unwrap();
        let mut preview = crate::preview::Preview::new().unwrap();
        preview.open_file(file).unwrap();
        preview.return_from_story(TextPosition { paragraph, byte: 0 });
        assert!(preview.character_conversion_span().is_none());
        for _ in 0..5 {
            preview.move_horizontal(crate::selection::Direction::Right, true);
        }
        assert!(preview.character_conversion_span().is_some());
        assert_eq!(preview.convert_selected_characters(CharacterConversion::Width { full: true, targets: 0b10 }), Ok(true));
        assert_eq!(preview.selected_body_text().as_deref(), Some("ａｂｃ　ｄ"));
        assert_eq!(preview.convert_selected_characters(CharacterConversion::Case(0)), Ok(true));
        assert_eq!(preview.selected_body_text().as_deref(), Some("ＡＢＣ　Ｄ"));
        assert_eq!(preview.convert_selected_characters(CharacterConversion::Case(0)), Ok(false));
        assert_eq!(preview.convert_selected_characters(CharacterConversion::Width { full: false, targets: 0b11111 }), Ok(true));
        assert_eq!(preview.selected_body_text().as_deref(), Some("ABC D"));
    }
}
