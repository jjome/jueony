//! A borderless one-line editor laid over a region of the page, for typing header and footer
//! text where it appears, as Hangul does. Enter or clicking elsewhere applies; Esc cancels.

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateFontIndirectW, DEFAULT_CHARSET, DeleteObject, HFONT, HGDIOBJ, LOGFONTW};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::EM_SETSEL;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GWLP_USERDATA, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW,
    GetWindowTextW, IDCANCEL, IDOK, PostMessageW, SWP_NOZORDER, SendMessageW, SetWindowLongPtrW, SetWindowPos, SetWindowTextW,
    WM_ACTIVATE, WM_APP, WM_COMMAND, WM_DESTROY, WM_INITDIALOG, WM_SETFONT, WM_TIMER,
};
use windows::core::PCWSTR;

pub(crate) const EDIT: u16 = 100;
const RESTORE_SELECTION: u32 = WM_APP + 42;

struct State {
    rect: RECT,
    initial: String,
    /// Where the caret starts (UTF-16 offset); the whole text is selected without one.
    caret: Option<usize>,
    /// An (anchor, focus) UTF-16 selection put back once the box is active, its caret on the focus side.
    selection: Option<(usize, usize)>,
    /// The (anchor, focus) selection the box closed with while its text was still `initial`.
    closing: std::cell::Cell<Option<(usize, usize)>>,
    font_pixels: i32,
    result: RefCell<Option<String>>,
    font: RefCell<Option<HFONT>>,
    done: std::cell::Cell<bool>,
    /// The context menu or a 글자 바꾸기 dialog is open: losing the mouse or the activation to it
    /// does not close the box.
    busy: std::cell::Cell<bool>,
    /// Enter splits the paragraph instead of applying: the box gives back its text with a line
    /// break in place of the selection, and the caret (UTF-16) right after it.
    enter_splits: bool,
    split: std::cell::Cell<Option<usize>>,
}

/// Edits `initial` in a borderless box over `rect` (screen pixels), giving back the new text, or
/// None when cancelled. With `caret` (a UTF-16 offset) the caret starts there; the box also opens
/// with an (anchor, focus) UTF-16 `selection`, its caret on the focus side, and gives back the selection the box closed with while its text was unchanged, so
/// a one-line header keeps its selection across visits and restarts as the separate box does (G099).
pub(crate) fn edit_in_place_tracked(
    owner: HWND, rect: RECT, initial: &str, font_pixels: i32, caret: Option<usize>, selection: Option<(usize, usize)>,
) -> (Option<String>, Option<(usize, usize)>) {
    let (text, closing, _) = show_in_place(owner, rect, initial, font_pixels, caret, selection, false);
    (text, closing)
}

/// [`edit_in_place_tracked`] whose Enter splits the paragraph at the caret, as Hangul 2024 does in a
/// 머리말 holding a 숨은 설명 (12-18): Enter gives back the text with a line break in place of the
/// selection, and the caret (UTF-16) right after the break, so the caller can go on editing.
pub(crate) fn edit_in_place_splitting(
    owner: HWND, rect: RECT, initial: &str, font_pixels: i32, caret: Option<usize>,
) -> (Option<String>, Option<usize>) {
    let (text, _, split) = show_in_place(owner, rect, initial, font_pixels, caret, None, true);
    (text, split)
}

/// The text with a line break in place of the UTF-16 selection `start..end` and the UTF-16
/// caret right after it.
pub(crate) fn split_text_at(text: &str, start: usize, end: usize) -> (String, usize) {
    let units: Vec<u16> = text.encode_utf16().collect();
    let (start, end) = (start.min(end).min(units.len()), start.max(end).min(units.len()));
    let mut joined = units[..start].to_vec();
    joined.push(u16::from(b'\n'));
    joined.extend_from_slice(&units[end..]);
    (String::from_utf16_lossy(&joined), start + 1)
}

fn show_in_place(
    owner: HWND, rect: RECT, initial: &str, font_pixels: i32, caret: Option<usize>, selection: Option<(usize, usize)>,
    enter_splits: bool,
) -> (Option<String>, Option<(usize, usize)>, Option<usize>) {
    let state = State {
        rect, initial: initial.to_owned(), caret, selection, closing: std::cell::Cell::new(None), font_pixels,
        result: RefCell::new(None), font: RefCell::new(None),
        done: std::cell::Cell::new(false), busy: std::cell::Cell::new(false),
        enter_splits, split: std::cell::Cell::new(None),
    };
    let template = template();
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return (None, None, None) };
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    if let Some(font) = state.font.borrow_mut().take() {
        let _ = unsafe { DeleteObject(HGDIOBJ(font.0)) };
    }
    let closing = state.closing.get();
    let split = state.split.get();
    (state.result.into_inner(), closing, split)
}

fn template() -> Vec<u32> {
    // WS_POPUP | WS_BORDER | DS_SETFONT; one auto-scrolling edit, no caption or buttons.
    let style: u32 = 0x8000_0000 | 0x0080_0000 | 0x40;
    let mut units: Vec<u16> = vec![style as u16, (style >> 16) as u16, 0, 0, 1, 0, 0, 100, 12, 0, 0];
    units.extend("".encode_utf16().chain([0]));
    units.extend([9]);
    units.extend("맑은 고딕".encode_utf16().chain([0]));
    if units.len() % 2 != 0 {
        units.push(0);
    }
    // WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL
    let edit: u32 = 0x4000_0000 | 0x1000_0000 | 0x0001_0000 | 0x0080;
    units.extend([edit as u16, (edit >> 16) as u16, 0, 0, 0, 0, 100, 12, EDIT, 0xFFFF, 0x0081, 0, 0]);
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const State).as_ref() }
}

fn finish(window: HWND, apply: bool) {
    let Some(state) = state(window) else { return };
    // Closing can deactivate the box after Esc; the first decision stands.
    if state.done.replace(true) {
        return;
    }
    if let Ok(edit) = unsafe { GetDlgItem(Some(window), i32::from(EDIT)) } {
        if unsafe { GetFocus() } == edit && read_text(edit) == state.initial {
            state.closing.set(crate::story_dialog::line_selection_direction(edit));
        }
    }
    if apply && state.result.borrow().is_none() {
        if let Ok(edit) = unsafe { GetDlgItem(Some(window), i32::from(EDIT)) } {
            // Its block stays for 편집 > 글자 바꾸기 once the box is gone.
            crate::edit_box_conversion::remember_block(edit);
            *state.result.borrow_mut() = Some(read_text(edit));
        }
    }
    let _ = unsafe { EndDialog(window, if apply { IDOK.0 as isize } else { IDCANCEL.0 as isize }) };
}

fn read_text(edit: HWND) -> String {
    let length = unsafe { GetWindowTextLengthW(edit) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(edit, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

/// The box's context menu with 글자 바꾸기 (see [`crate::edit_box_conversion`]); `box_window` is the
/// box, whose state keeps it open meanwhile.
unsafe extern "system" fn conversion_edit_proc(
    edit: HWND, message: u32, word: WPARAM, data: LPARAM, _: usize, box_window: usize,
) -> windows::Win32::Foundation::LRESULT {
    if message == windows::Win32::UI::WindowsAndMessaging::WM_CONTEXTMENU {
        let window = HWND(box_window as *mut core::ffi::c_void);
        if let Some(state) = state(window) {
            crate::edit_box_conversion::context_menu(edit, window, data, &state.busy);
            // Clicks on the menu or the dialog are not clicks outside the box.
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(i32::from(windows::Win32::UI::Input::KeyboardAndMouse::VK_LBUTTON.0)) };
            return windows::Win32::Foundation::LRESULT(0);
        }
    }
    // F9, Alt+F9 and Alt+Shift+F9 run 한자로, 한글로 and 간체/번체 바꾸기 on the box, as in the body.
    if message == windows::Win32::UI::WindowsAndMessaging::WM_SYSKEYDOWN || message == windows::Win32::UI::WindowsAndMessaging::WM_KEYDOWN {
        let window = HWND(box_window as *mut core::ffi::c_void);
        if let Some(state) = state(window) {
            // A 머리말 box runs it in the document and stays open (`shortcut` below).
            if let Some(command) = crate::edit_box_conversion::format_command(edit, word)
                .filter(|_| !crate::window::window_box_format::formats_open_box())
            {
                // Enter's IDOK would split a paragraph in some boxes, so this one closes here.
                finish(window, true);
                crate::edit_box_conversion::run_on_owner(window, command);
                return windows::Win32::Foundation::LRESULT(0);
            }
            if crate::edit_box_conversion::shortcut(edit, window, word, &state.busy) {
                let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(i32::from(windows::Win32::UI::Input::KeyboardAndMouse::VK_LBUTTON.0)) };
                return windows::Win32::Foundation::LRESULT(0);
            }
        }
    }
    unsafe { windows::Win32::UI::Shell::DefSubclassProc(edit, message, word, data) }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    match message {
        WM_INITDIALOG => {
            unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, parameter.0) };
            crate::edit_box_conversion::clear_block();
            let Some(state) = state(window) else { return 1 };
            let rect = state.rect;
            let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
            let _ = unsafe { SetWindowPos(window, None, rect.left, rect.top, width, height, SWP_NOZORDER) };
            if let Ok(edit) = unsafe { GetDlgItem(Some(window), i32::from(EDIT)) } {
                let mut face = LOGFONTW { lfHeight: -state.font_pixels.max(8), lfCharSet: DEFAULT_CHARSET, ..Default::default() };
                for (out, unit) in face.lfFaceName.iter_mut().zip("함초롬바탕".encode_utf16()) {
                    *out = unit;
                }
                let font = unsafe { CreateFontIndirectW(&face) };
                *state.font.borrow_mut() = Some(font);
                unsafe { SendMessageW(edit, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(0))) };
                let _ = unsafe { SetWindowPos(edit, None, 2, 1, width - 6, height - 4, SWP_NOZORDER) };
                let wide: Vec<u16> = state.initial.encode_utf16().chain([0]).collect();
                let _ = unsafe { SetWindowTextW(edit, PCWSTR(wide.as_ptr())) };
                let _ = unsafe { SetFocus(Some(edit)) };
                let (start, end) = state.caret.map_or((0, -1), |caret| (caret, caret as isize));
                unsafe { SendMessageW(edit, EM_SETSEL, Some(WPARAM(start)), Some(LPARAM(end))) };
                // A kept selection is put back once the box is active and its caret shown.
                if state.selection.is_some() {
                    let _ = unsafe { PostMessageW(Some(window), RESTORE_SELECTION, WPARAM(0), LPARAM(0)) };
                }
                // Its context menu offers 글자 바꾸기 on the block, as Hangul converts in a header.
                let _ = unsafe { windows::Win32::UI::Shell::SetWindowSubclass(edit, Some(conversion_edit_proc), 1, window.0 as usize) };
            }
            // The page behind a modal box takes no clicks, so watch for a press outside it. The
            // first read clears the "pressed since" bit left by the click that opened the box.
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(i32::from(windows::Win32::UI::Input::KeyboardAndMouse::VK_LBUTTON.0)) };
            let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::SetTimer(Some(window), 1, 50, None) };
            0
        }
        WM_TIMER => {
            if state(window).is_some_and(|state| state.busy.get()) {
                return 1;
            }
            use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
            // Held now, or pressed since the last check (a quick click between two ticks).
            let pressed = unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) } as u16 & 0x8001 != 0;
            if pressed {
                let mut point = windows::Win32::Foundation::POINT::default();
                let mut bounds = RECT::default();
                let located = unsafe {
                    windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut point).is_ok()
                        && windows::Win32::UI::WindowsAndMessaging::GetWindowRect(window, &mut bounds).is_ok()
                };
                let inside = (bounds.left..bounds.right).contains(&point.x) && (bounds.top..bounds.bottom).contains(&point.y);
                let outside = located && !inside;
                if outside {
                    let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::KillTimer(Some(window), 1) };
                    finish(window, true);
                }
            }
            1
        }
        // Enter sends IDOK and Esc IDCANCEL through the dialog manager.
        WM_COMMAND if word.0 & 0xFFFF == IDOK.0 as usize => {
            // Enter in a box that splits: the text with a line break at the caret.
            if let Some(state) = state(window).filter(|state| state.enter_splits && !state.done.get()) {
                if let Ok(edit) = unsafe { GetDlgItem(Some(window), i32::from(EDIT)) } {
                    let (mut start, mut end) = (0_u32, 0_u32);
                    unsafe {
                        SendMessageW(edit, windows::Win32::UI::Controls::EM_GETSEL,
                            Some(WPARAM(&mut start as *mut u32 as usize)), Some(LPARAM(&mut end as *mut u32 as isize)))
                    };
                    let (text, caret) = split_text_at(&read_text(edit), start as usize, end as usize);
                    *state.result.borrow_mut() = Some(text);
                    state.split.set(Some(caret));
                    state.done.set(true);
                    let _ = unsafe { EndDialog(window, IDOK.0 as isize) };
                    return 1;
                }
            }
            finish(window, true);
            1
        }
        WM_COMMAND if word.0 & 0xFFFF == IDCANCEL.0 as usize => {
            finish(window, false);
            1
        }
        // Clicking elsewhere leaves the header with what was typed, as in Hangul.
        WM_ACTIVATE if word.0 & 0xFFFF == 0 => {
            if state(window).is_some_and(|state| state.busy.get()) {
                return 0;
            }
            finish(window, true);
            0
        }
        RESTORE_SELECTION => {
            let edit = unsafe { GetDlgItem(Some(window), i32::from(EDIT)) };
            if let (Some((anchor, focus)), Ok(edit)) = (state(window).and_then(|state| state.selection), edit) {
                if unsafe { GetFocus() } != edit {
                    let _ = unsafe { SetFocus(Some(edit)) };
                }
                crate::story_dialog::restore_directed_selection(edit, anchor, focus);
            }
            1
        }
        WM_DESTROY => 0,
        _ => 0,
    }
}

#[cfg(test)]
#[test]
fn enter_in_a_splitting_box_puts_a_line_break_in_place_of_the_selection() {
    // `머리` + 숨은 설명 mark: Enter after the mark, as Hangul splits there (12-18).
    let header = "머리\u{24D8}";
    assert_eq!(split_text_at(header, 3, 3), ("머리\u{24D8}\n".to_owned(), 4));
    assert_eq!(split_text_at(header, 1, 1), ("머\n리\u{24D8}".to_owned(), 2));
    // A selection, either way round, goes; past the end stays at the end.
    assert_eq!(split_text_at("가😀나", 3, 1), ("가\n나".to_owned(), 2));
    assert_eq!(split_text_at("가", 9, 9), ("가\n".to_owned(), 2));
}
