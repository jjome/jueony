//! 문서 보안 설정 and 스크립트 매크로 보안 설정: how far an opened document may act on its own, and the
//! dialog that chooses it. The levels govern the document's links to other files, its linked
//! (outside) objects and its scripts; `window_security.rs` asks them before each of those.
//!
//! The levels are kept in Jueony's data folder as `security_levels.txt`. A missing or unreadable
//! file means 보통, never 낮음.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetWindowLongPtrW, IDCANCEL, IDOK, SetWindowLongPtrW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c};

/// 보안 수준, from the most open one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    Low,
    #[default]
    Normal,
    High,
}

/// What the document wants to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    /// A web or mail address opens in the browser or mail program.
    WebLink,
    /// A file that is not a Hangul document opens in its own program.
    FileLink,
    /// A linked object's file opens, or its picture is read again from that file.
    OutsideObject,
    /// A script of the document runs.
    DocumentScript,
    /// A macro of the user's own, kept by Jueony, runs.
    OwnMacro,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Allow,
    Ask,
    Block,
}

/// Both chosen levels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Levels {
    pub(crate) document: Level,
    pub(crate) macros: Level,
}

impl Levels {
    /// What happens when a document wants `act`.
    pub(crate) fn decide(self, act: Act) -> Decision {
        let by_level = |level| match level {
            Level::Low => Decision::Allow,
            Level::Normal => Decision::Ask,
            Level::High => Decision::Block,
        };
        match act {
            Act::WebLink => match self.document {
                Level::Low | Level::Normal => Decision::Allow,
                Level::High => Decision::Ask,
            },
            Act::FileLink | Act::OutsideObject => by_level(self.document),
            // The stricter of the two levels governs a document's own script.
            Act::DocumentScript => by_level(self.document.max(self.macros)),
            Act::OwnMacro => if self.macros == Level::High { Decision::Block } else { Decision::Allow },
        }
    }
}

/// Kinds of files that run when they are opened; no level lets a document's link open them.
pub(crate) fn runs_when_opened(file: &str) -> bool {
    let name = file.trim().trim_end_matches(['.', ' ']);
    let extension = std::path::Path::new(name).extension().and_then(|extension| extension.to_str()).unwrap_or("").to_ascii_lowercase();
    const RUNNABLE: [&str; 36] = [
        "exe", "com", "bat", "cmd", "pif", "scr", "cpl", "msi", "msp", "msc", "ps1", "psm1", "psd1", "vbs", "vbe", "vb", "js", "jse",
        "ws", "wsf", "wsc", "wsh", "hta", "lnk", "url", "reg", "inf", "jar", "dll", "ocx", "sct", "scf", "application", "gadget",
        "appref-ms", "chm",
    ];
    extension.is_empty() || RUNNABLE.contains(&extension.as_str())
}

const FILE: &str = "security_levels.txt";

fn parse(text: &str) -> Levels {
    let level = |key: &str| text.lines().find_map(|line| line.trim().strip_prefix(key)?.strip_prefix('=')).and_then(|value| match value.trim() {
        "low" => Some(Level::Low),
        "normal" => Some(Level::Normal),
        "high" => Some(Level::High),
        _ => None,
    }).unwrap_or_default();
    Levels { document: level("document"), macros: level("macros") }
}

fn render(levels: Levels) -> String {
    let name = |level| match level {
        Level::Low => "low",
        Level::Normal => "normal",
        Level::High => "high",
    };
    format!("document={}\nmacros={}\n", name(levels.document), name(levels.macros))
}

/// The chosen levels, read each time so every Jueony window follows a change at once.
pub(crate) fn levels() -> Levels {
    if cfg!(test) {
        return TEST_LEVELS.with(Cell::get);
    }
    crate::phrases::named_file(FILE).and_then(|path| std::fs::read_to_string(path).ok()).map(|text| parse(&text)).unwrap_or_default()
}

pub(crate) fn save(levels: Levels) -> bool {
    if cfg!(test) {
        TEST_LEVELS.with(|kept| kept.set(levels));
        return true;
    }
    let saved = crate::phrases::named_file(FILE).is_some_and(|path| std::fs::write(path, render(levels)).is_ok());
    if saved {
        // The files allowed under the old level are asked about again.
        jueony_editor_native::read_linked_pictures_on_open(levels.decide(Act::OutsideObject) == Decision::Allow, true);
    }
    saved
}

/// Before a document opens: its linked pictures are read by themselves only at 낮음.
pub(crate) fn follow_for_linked_pictures() {
    if !cfg!(test) {
        jueony_editor_native::read_linked_pictures_on_open(levels().decide(Act::OutsideObject) == Decision::Allow, false);
    }
}

thread_local! {
    static TEST_LEVELS: Cell<Levels> = const { Cell::new(Levels { document: Level::Normal, macros: Level::Normal }) };
}

const OK: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const FIRST: u16 = 2840;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

const fn note(y: i32, text: &'static str) -> Control {
    c(0, Kind::Status, [48, y, 396, 40], text)
}

static DOCUMENT: Layout = Layout { width: 560, height: 290, controls: &DOCUMENT_CONTROLS, decor: &[] };
static DOCUMENT_CONTROLS: [Control; 10] = [
    c(OK, Kind::DefaultButton, [462, 14, 86, 26], "설정(&D)"),
    c(CANCEL, Kind::Button, [462, 46, 86, 26], "취소"),
    c(0, Kind::Section, [16, 14, 428, 16], "보안 수준"),
    c(FIRST + 2, Kind::Radio, [28, 40, 200, 22], "높음(&H)"),
    note(64, "다른 파일 링크, 연결된 외부 개체와 문서의 스크립트를 모두 막고, 웹 주소도 물어본 뒤에 엽니다."),
    c(FIRST + 1, Kind::Radio, [28, 112, 200, 22], "보통(&M)"),
    note(136, "다른 파일 링크, 연결된 외부 개체와 문서의 스크립트는 쓸 때마다 물어봅니다. 웹 주소는 바로 엽니다."),
    c(FIRST, Kind::Radio, [28, 184, 200, 22], "낮음(&L)"),
    note(208, "묻지 않고 모두 허용합니다. 출처를 믿을 수 있는 문서만 쓸 때 고르세요."),
    c(0, Kind::Status, [16, 256, 530, 24], "실행 파일로 가는 링크는 어느 수준에서도 열지 않습니다."),
];

static MACROS: Layout = Layout { width: 560, height: 290, controls: &MACROS_CONTROLS, decor: &[] };
static MACROS_CONTROLS: [Control; 10] = [
    c(OK, Kind::DefaultButton, [462, 14, 86, 26], "설정(&D)"),
    c(CANCEL, Kind::Button, [462, 46, 86, 26], "취소"),
    c(0, Kind::Section, [16, 14, 428, 16], "매크로 보안 수준"),
    c(FIRST + 2, Kind::Radio, [28, 40, 200, 22], "높음(&H)"),
    note(64, "매크로를 실행하지 않습니다. 직접 정의한 매크로와 문서에 든 매크로가 모두 해당합니다."),
    c(FIRST + 1, Kind::Radio, [28, 112, 200, 22], "보통(&M)"),
    note(136, "직접 정의한 매크로는 바로 실행하고, 문서에 든 매크로는 실행할 때마다 물어봅니다."),
    c(FIRST, Kind::Radio, [28, 184, 200, 22], "낮음(&L)"),
    note(208, "문서에 든 매크로도 묻지 않고 실행합니다. 문서 보안 수준이 더 높으면 그 수준을 따릅니다."),
    c(0, Kind::Status, [16, 256, 530, 24], "문서에 든 매크로는 Jueony가 지원하는 명령만 쓸 때 실행할 수 있습니다."),
];

struct State {
    layout: &'static Layout,
    level: Level,
    chosen: RefCell<Option<Level>>,
}

/// 문서 보안 설정 (`macros` false) or 스크립트 매크로 보안 설정; the level chosen with 설정.
pub(crate) fn ask(owner: HWND, macros: bool, level: Level) -> Option<Level> {
    let layout = if macros { &MACROS } else { &DOCUMENT };
    let state = State { layout, level, chosen: RefCell::new(None) };
    let template = hd::template(if macros { "스크립트 매크로 보안 설정" } else { "문서 보안 설정" }, layout);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.chosen.into_inner()
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let Some(state) = (unsafe { (parameter.0 as *const State).as_ref() }) else { return 1 };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, state.layout);
        for (offset, level) in [Level::Low, Level::Normal, Level::High].into_iter().enumerate() {
            let check = if level == state.level { BST_CHECKED } else { BST_UNCHECKED };
            let _ = unsafe { CheckDlgButton(window, i32::from(FIRST) + offset as i32, check) };
        }
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }) else { return 0 };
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
        (OK, 0) => {
            let level = [Level::Low, Level::Normal, Level::High].into_iter().enumerate()
                .find(|(offset, _)| unsafe { IsDlgButtonChecked(window, i32::from(FIRST) + *offset as i32) } == BST_CHECKED.0)
                .map(|(_, level)| level);
            *state.chosen.borrow_mut() = level;
            let _ = unsafe { EndDialog(window, OK as isize) };
        }
        // Radios apart from each other in the template are not one group, so they are cleared here.
        (id, 0) if (FIRST..FIRST + 3).contains(&id) => {
            for other in FIRST..FIRST + 3 {
                let _ = unsafe { CheckDlgButton(window, i32::from(other), if other == id { BST_CHECKED } else { BST_UNCHECKED }) };
            }
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::{Act, Decision, Level, Levels, parse, render, runs_when_opened};

    #[test]
    fn levels_decide_and_survive_their_file() {
        let levels = Levels { document: Level::Low, macros: Level::High };
        assert_eq!(parse(&render(levels)), levels);
        assert_eq!(parse("document=?"), Levels::default());
        assert_eq!(levels.decide(Act::DocumentScript), Decision::Block, "the stricter level governs");
        assert_eq!(levels.decide(Act::FileLink), Decision::Allow);
        assert_eq!(Levels::default().decide(Act::FileLink), Decision::Ask);
        assert_eq!(Levels::default().decide(Act::OwnMacro), Decision::Allow);
        assert!(runs_when_opened(r"C:\a\b.EXE") && runs_when_opened(r"C:\a\b") && !runs_when_opened(r"C:\a\b.pdf"));
    }
}
