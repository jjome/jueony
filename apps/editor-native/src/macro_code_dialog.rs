//! 코드 편집 of a macro slot, and the view of the scripts an open document carries. A document's
//! script is only shown until the user chooses one of its functions that uses supported calls.

use std::cell::{Cell, RefCell};

use jueony_editor_native::document_security::DocumentScript;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, SendMessageW, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND,
    WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c};
use crate::macro_script::{Script, Step, slot_steps};

const OK: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const CODE: u16 = 2860;
const CHECK: u16 = 2861;
const STATUS: u16 = 2862;
const FUNCTIONS: u16 = 2863;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const EM_LIMITTEXT: u32 = 0x00C5;
const EM_SETREADONLY: u32 = 0x00CF;
const EM_SETSEL: u32 = 0x00B1;
const CBN_SELCHANGE: u16 = 1;
const MAX_CODE: usize = 256 * 1024;

static EDIT_LAYOUT: Layout = Layout { width: 700, height: 520, controls: &EDIT_CONTROLS, decor: &[] };
static EDIT_CONTROLS: [Control; 6] = [
    c(OK, Kind::DefaultButton, [602, 14, 86, 28], "저장(&S)"),
    c(CANCEL, Kind::Button, [602, 48, 86, 28], "취소"),
    c(CHECK, Kind::Button, [602, 96, 86, 28], "검사(&K)"),
    c(CODE, Kind::TextArea, [16, 18, 568, 400], ""),
    c(STATUS, Kind::Status, [12, 430, 676, 36], ""),
    c(0, Kind::Status, [12, 470, 676, 40],
        "Key(\"Ctrl+B\"), Key(\"Right\", 3), InsertText(\"글\"), HAction.Run(\"MoveRight\"), HAction.Execute(\"CharShape\", …)와 변수, if, for, while, 함수를 쓸 수 있습니다."),
];

static VIEW_LAYOUT: Layout = Layout { width: 700, height: 520, controls: &VIEW_CONTROLS, decor: &[] };
static VIEW_CONTROLS: [Control; 6] = [
    c(OK, Kind::DefaultButton, [602, 14, 86, 28], "실행(&R)"),
    c(CANCEL, Kind::Button, [602, 48, 86, 28], "닫기"),
    c(0, Kind::Label, [12, 14, 90, 24], "실행할 함수"),
    c(FUNCTIONS, Kind::Combo, [106, 14, 478, 24], ""),
    c(CODE, Kind::TextArea, [16, 52, 568, 400], ""),
    c(STATUS, Kind::Status, [12, 468, 676, 40], ""),
];

/// A function of a document's script: its name and what it does, or why it cannot run.
struct Runnable {
    name: String,
    steps: Result<Vec<Step>, String>,
}

struct State {
    code: String,
    /// The functions of a document's scripts; None when a slot's own code is edited.
    functions: Option<Vec<Runnable>>,
    selected: Cell<usize>,
    saved: RefCell<Option<String>>,
    run: Cell<bool>,
}

/// 코드 편집: the changed script, which was read and can run; None when nothing is to be kept.
pub(crate) fn edit(owner: HWND, title: &str, code: &str) -> Option<String> {
    let state = State {
        code: code.to_owned(), functions: None, selected: Cell::new(0), saved: RefCell::new(None), run: Cell::new(false),
    };
    show(owner, &format!("코드 편집 - {title}"), &EDIT_LAYOUT, &state)?;
    state.saved.into_inner()
}

/// The scripts of a document; the function chosen to run with what it does.
pub(crate) fn view(owner: HWND, scripts: &[DocumentScript]) -> Option<(String, Vec<Step>)> {
    let mut code = String::new();
    let mut functions = Vec::new();
    for script in scripts {
        code.push_str(&format!("// ── {} ──\r\n{}\r\n\r\n", script.name, lines(&script.source)));
        match Script::read(&script.source) {
            Ok(read) => functions.extend(read.macros().into_iter().map(|name| Runnable {
                name: name.to_owned(), steps: read.steps(name).map_err(|error| error.to_string()),
            })),
            Err(error) => functions.push(Runnable { name: script.name.clone(), steps: Err(error.to_string()) }),
        }
    }
    let state = State { code, functions: Some(functions), selected: Cell::new(0), saved: RefCell::new(None), run: Cell::new(false) };
    show(owner, "문서에 든 매크로", &VIEW_LAYOUT, &state)?;
    if !state.run.get() {
        return None;
    }
    let chosen = state.functions?.into_iter().nth(state.selected.get())?;
    Some((chosen.name, chosen.steps.ok()?))
}

/// Windows edit controls break lines only at CR LF.
fn lines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n").replace('\n', "\r\n")
}

fn show(owner: HWND, title: &str, layout: &'static Layout, state: &State) -> Option<()> {
    let template = hd::template(title, layout);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((state as *const State) as isize),
        )
    };
    (result == OK as isize).then_some(())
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
        let wide: Vec<u16> = value.encode_utf16().filter(|unit| *unit != 0).chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

/// Says whether the chosen function of a document's script can run, and why not.
fn show_function(window: HWND, state: &State) {
    let Some(functions) = &state.functions else { return };
    let chosen = functions.get(state.selected.get());
    let runs = chosen.is_some_and(|function| function.steps.is_ok());
    set_text(window, STATUS, &match chosen {
        None => "실행할 수 있는 함수가 없습니다. 내용만 볼 수 있습니다.".to_owned(),
        Some(Runnable { steps: Ok(steps), .. }) => format!("지원하는 명령만 쓰는 매크로입니다. 하는 일 {}개. 실행은 매크로 보안 수준을 따릅니다.", steps.len()),
        Some(Runnable { steps: Err(reason), .. }) => format!("실행할 수 없어 내용만 보여 줍니다. {reason}"),
    });
    if let Ok(button) = unsafe { GetDlgItem(Some(window), i32::from(OK)) } {
        let _ = unsafe { EnableWindow(button, runs) };
        let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(button), None, true) };
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let Some(state) = (unsafe { (parameter.0 as *const State).as_ref() }) else { return 1 };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, if state.functions.is_some() { &VIEW_LAYOUT } else { &EDIT_LAYOUT });
        if let Ok(code) = unsafe { GetDlgItem(Some(window), i32::from(CODE)) } {
            unsafe { SendMessageW(code, EM_LIMITTEXT, Some(WPARAM(MAX_CODE)), None) };
            set_text(window, CODE, &state.code);
            unsafe { SendMessageW(code, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(0))) };
            if state.functions.is_some() {
                unsafe { SendMessageW(code, EM_SETREADONLY, Some(WPARAM(1)), None) };
            }
        }
        if let Some(functions) = &state.functions {
            let names: Vec<&str> = functions.iter().map(|function| function.name.as_str()).collect();
            hd::fill_combo(window, FUNCTIONS, &names, 0);
            show_function(window, state);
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
        (OK, 0) if state.functions.is_some() => {
            let runs = state.functions.as_ref().and_then(|functions| functions.get(state.selected.get()))
                .is_some_and(|function| function.steps.is_ok());
            if runs {
                state.run.set(true);
                let _ = unsafe { EndDialog(window, OK as isize) };
            }
        }
        (id @ (OK | CHECK), 0) => {
            let code = text(window, CODE);
            match slot_steps(&code) {
                // A script that cannot run is not kept, so a slot never holds a broken macro.
                Err(error) => set_text(window, STATUS, &error.to_string()),
                Ok(steps) if id == CHECK => set_text(window, STATUS, &format!("문제가 없습니다. 하는 일 {}개입니다.", steps.len())),
                Ok(_) => {
                    *state.saved.borrow_mut() = Some(code);
                    let _ = unsafe { EndDialog(window, OK as isize) };
                }
            }
        }
        (FUNCTIONS, CBN_SELCHANGE) => {
            state.selected.set(hd::combo_selection(window, FUNCTIONS).unwrap_or(0));
            show_function(window, state);
        }
        _ => return 0,
    }
    1
}
