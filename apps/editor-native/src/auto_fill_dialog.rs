//! 자동 채우기 내용 (입력 > 채우기): Jueony's own lists and the user's, with 채우기 at the caret, and
//! 추가, 고치기, 지우기 and the order of the user's lists. The user's lists are kept with Jueony's
//! settings and 표 자동 채우기 looks in them first.
use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, IDCANCEL,
    LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, LBN_SELCHANGE, SendMessageW, SetDlgItemTextW, SetWindowLongPtrW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::auto_fill::{FillList, known_lists, load_lists, save_lists};
use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};

const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const CLOSE: u16 = IDCANCEL.0 as u16;
const LIST: u16 = 3410;
const TITLE: u16 = 3411;
const ITEMS: u16 = 3412;
const FILL: u16 = 3413;
const ADD: u16 = 3414;
const CHANGE: u16 = 3415;
const REMOVE: u16 = 3416;
const UP: u16 = 3417;
const DOWN: u16 = 3418;

static LAYOUT: Layout = Layout { width: 620, height: 392, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 13] = [
    c(FILL, Kind::DefaultButton, [526, 14, 82, 28], "채우기(&D)"),
    c(CLOSE, Kind::Button, [526, 48, 82, 28], "닫기"),
    c(0, Kind::Section, [16, 14, 300, 16], "자동 채우기 목록"),
    c(LIST, Kind::List, [16, 38, 300, 310], ""),
    c(UP, Kind::Button, [16, 356, 60, 25], "위로"),
    c(DOWN, Kind::Button, [82, 356, 76, 25], "아래로"),
    c(REMOVE, Kind::Button, [240, 356, 76, 25], "지우기"),
    c(0, Kind::Label, [330, 16, 60, 22], "제목(&T):"),
    field(TITLE, [330, 38, 184, 23], ""),
    c(0, Kind::Label, [330, 70, 184, 22], "내용(&C), 한 줄에 하나씩:"),
    c(ITEMS, Kind::TextArea, [330, 94, 184, 254], ""),
    c(ADD, Kind::Button, [330, 356, 88, 25], "추가(&A)"),
    c(CHANGE, Kind::Button, [426, 356, 88, 25], "고치기(&E)"),
];

struct State {
    known: Vec<FillList>,
    own: RefCell<Vec<FillList>>,
    chosen: RefCell<Option<Vec<String>>>,
    filling: Cell<bool>,
}

/// Shows 자동 채우기 내용; the items 채우기 asks to put in.
pub(crate) fn choose(owner: HWND) -> Option<Vec<String>> {
    let state = State { known: known_lists(), own: RefCell::new(load_lists()), chosen: RefCell::new(None), filling: Cell::new(false) };
    let template = hd::template("자동 채우기 내용", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc),
            LPARAM((&state as *const State) as isize),
        )
    };
    state.chosen.take()
}

fn list_message(window: HWND, message: u32, word: usize) -> isize {
    unsafe { GetDlgItem(Some(window), i32::from(LIST)) }.map_or(-1, |list| unsafe { SendMessageW(list, message, Some(WPARAM(word)), None) }.0)
}

fn text_of(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let mut buffer = vec![0_u16; unsafe { GetWindowTextLengthW(control) }.max(0) as usize + 1];
    let length = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..length])
}

fn set_text(window: HWND, id: u16, text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let _ = unsafe { SetDlgItemTextW(window, i32::from(id), PCWSTR(wide.as_ptr())) };
}

impl State {
    /// The user's lists come first, then Jueony's.
    fn at(&self, index: usize) -> Option<FillList> {
        let own = self.own.borrow();
        own.get(index).or_else(|| self.known.get(index.checked_sub(own.len())?)).cloned()
    }

    fn selected(&self, window: HWND) -> Option<usize> {
        usize::try_from(list_message(window, LB_GETCURSEL, 0)).ok()
    }

    fn fill_list(&self, window: HWND, select: usize) {
        self.filling.set(true);
        list_message(window, LB_RESETCONTENT, 0);
        if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(LIST)) } {
            let own = self.own.borrow();
            for (index, entry) in own.iter().chain(&self.known).enumerate() {
                let mark = if index < own.len() { "[사용자] " } else { "" };
                let label = format!("{mark}{}: {}", entry.title, entry.items.iter().take(12).map(String::as_str).collect::<Vec<_>>().join(", "));
                let wide: Vec<u16> = label.encode_utf16().chain([0]).collect();
                unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
            }
        }
        list_message(window, LB_SETCURSEL, select);
        self.filling.set(false);
        self.show(window);
    }

    fn show(&self, window: HWND) {
        let selected = self.selected(window);
        if let Some(entry) = selected.and_then(|index| self.at(index)) {
            set_text(window, TITLE, &entry.title);
            set_text(window, ITEMS, &entry.items.join("\r\n"));
        }
        let count = self.own.borrow().len();
        let own = selected.is_some_and(|index| index < count);
        for (id, on) in [
            (CHANGE, own), (REMOVE, own), (UP, own && selected > Some(0)), (DOWN, own && selected.is_some_and(|index| index + 1 < count)),
        ] {
            if let Ok(button) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                let _ = unsafe { EnableWindow(button, on) };
            }
        }
    }

    /// The list typed on the right: Hangul takes a title of 100 letters and 1000 letters of items.
    fn typed(window: HWND) -> Option<FillList> {
        let items: Vec<String> = text_of(window, ITEMS).chars().take(1000).collect::<String>()
            .lines().map(str::trim).filter(|item| !item.is_empty()).map(str::to_owned).collect();
        let title: String = text_of(window, TITLE).trim().chars().take(100).collect();
        (!items.is_empty()).then(|| FillList { title: if title.is_empty() { items[0].clone() } else { title }, items })
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = unsafe { (parameter.0 as *const State).as_ref() } {
            state.fill_list(window, 0);
        }
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, 0) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    let selected = state.selected(window);
    match (word.0 as u16, (word.0 >> 16) as u32) {
        (CLOSE, 0) => {
            let _ = unsafe { EndDialog(window, 0) };
        }
        (LIST, LBN_SELCHANGE) if !state.filling.get() => state.show(window),
        (FILL | 1, 0) => {
            if let Some(entry) = State::typed(window) {
                state.chosen.replace(Some(entry.items));
                let _ = unsafe { EndDialog(window, 1) };
            }
        }
        (ADD, 0) => {
            if let Some(entry) = State::typed(window) {
                state.own.borrow_mut().push(entry);
                let last = state.own.borrow().len() - 1;
                save_lists(&state.own.borrow());
                state.fill_list(window, last);
            }
        }
        (id @ (CHANGE | REMOVE | UP | DOWN), 0) => {
            let Some(index) = selected.filter(|&index| index < state.own.borrow().len()) else { return 1 };
            let next = {
                let mut own = state.own.borrow_mut();
                match id {
                    CHANGE => {
                        let Some(entry) = State::typed(window) else { return 1 };
                        own[index] = entry;
                        index
                    }
                    REMOVE => {
                        own.remove(index);
                        index.saturating_sub(1)
                    }
                    UP if index > 0 => {
                        own.swap(index, index - 1);
                        index - 1
                    }
                    DOWN if index + 1 < own.len() => {
                        own.swap(index, index + 1);
                        index + 1
                    }
                    _ => index,
                }
            };
            save_lists(&state.own.borrow());
            state.fill_list(window, next);
        }
        _ => return 0,
    }
    1
}
