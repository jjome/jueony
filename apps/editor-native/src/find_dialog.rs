use std::cell::{Cell, UnsafeCell};

use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Controls::Dialogs::{
    COMMON_DLG_ERRORS, CommDlgExtendedError, FINDMSGSTRINGW, FINDREPLACE_FLAGS, FINDREPLACEW, FR_DIALOGTERM, FR_DOWN,
    FR_ENABLETEMPLATEHANDLE,
    FR_ENABLEHOOK, FR_FINDNEXT, FR_HIDEMATCHCASE, FR_HIDEWHOLEWORD, FR_MATCHCASE, FR_REPLACE,
    FR_REPLACEALL, FindTextW, ReplaceTextW,
};
use windows::Win32::UI::Controls::{EM_SETLIMITTEXT, chx1, edt1, edt2};
use windows::Win32::UI::WindowsAndMessaging::{
    CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CBS_DROPDOWNLIST, CreateWindowExW, DestroyWindow,
    BM_GETCHECK, BM_SETCHECK, GetDlgItem, GetWindowRect, GetWindowTextLengthW, HMENU, IsWindow, RegisterWindowMessageW,
    SendMessageW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_GETFONT, WM_INITDIALOG, WM_SETFONT,
    WS_CHILD, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use jueony_editor_native::search::SearchOptions;
use windows::core::{Error, PWSTR, Result, w};

const MAX_FIELD_UNITS: usize = 4096;
const FIELD_CAPACITY: usize = MAX_FIELD_UNITS + 1;
type Field = [u16; FIELD_CAPACITY];
const SCOPE_CONTROL: i32 = 1901;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum FindScope {
    #[default]
    Body,
    DirectCells,
    NestedCells,
    Notes,
    HeadersFooters,
    TextBoxes,
    Everywhere,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FindDialogMode {
    Find,
    Replace,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FindDirection {
    Forward,
    Backward,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum FindDialogEvent {
    Find { query: String, direction: FindDirection },
    Replace { query: String, replacement: String },
    ReplaceAll { query: String, replacement: String },
    Closed,
    InvalidText,
}

#[derive(Debug)]
pub(crate) enum FindDialogError {
    InvalidSeed,
    RegisterMessage(Error),
    Create(COMMON_DLG_ERRORS),
    ScopeControl(Error),
}

impl std::fmt::Display for FindDialogError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidSeed => write!(out, "찾기 대화상자의 초기 문구가 올바르지 않습니다."),
            Self::RegisterMessage(error) => write!(out, "찾기 메시지를 등록하지 못했습니다. {error}"),
            Self::Create(error) => write!(out, "찾기 대화상자를 열지 못했습니다. ({:#x})", error.0),
            Self::ScopeControl(error) => write!(out, "찾기 범위를 표시하지 못했습니다. {error}"),
        }
    }
}

struct DialogStorage {
    request: UnsafeCell<FINDREPLACEW>,
    query: UnsafeCell<Field>,
    replacement: UnsafeCell<Field>,
    /// Fixed global memory holding the Hangul-style dialog template.
    template: windows::Win32::Foundation::HGLOBAL,
}

impl Drop for DialogStorage {
    fn drop(&mut self) {
        if !self.template.is_invalid() {
            let _ = unsafe { windows::Win32::Foundation::GlobalFree(Some(self.template)) };
        }
    }
}

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field};
use windows::Win32::UI::Controls::{chx2, psh1, psh2, rad1, rad2};

const OK: u16 = 1;
const CLOSE: u16 = 2;

// Hangul's 선택 사항 and 문서 전체; Windows' own find controls use lower IDs.
const OPTION_CASE: u16 = 1910;
const OPTION_WORDS: u16 = 1911;
const OPTION_WILDCARDS: u16 = 1912;
const OPTION_JAMO: u16 = 1913;
const OPTION_WHOLE_WORD: u16 = 1914;
const OPTION_SPACES: u16 = 1915;
const OPTION_HANJA: u16 = 1916;
const OPTION_PARTICLES: u16 = 1917;
const OPTION_EXPRESSION: u16 = 1918;
const WHOLE_DOCUMENT: u16 = 1918;
const FIND_ALL: u16 = 1919;
/// 찾기's 바꾸기 button: goes on to 찾아 바꾸기.
const TO_REPLACE: u16 = 1920;
/// 서식 beside 찾을 내용 and 바꿀 내용: special characters and 서식 찾기.
const FIND_FORMAT: u16 = 1921;
const REPLACE_FORMAT: u16 = 1922;
/// Posted to the dialog after Windows has set its buttons by the text.
const ENABLE_BUTTONS: u32 = 0x8000 + 0x77;

thread_local! {
    /// The text 모두 찾기 asked to list, until the window's find pane takes it.
    static FIND_ALL_QUERY: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// The 찾을 내용 of a 모두 찾기 press, once.
pub(crate) fn take_find_all_query() -> Option<String> {
    FIND_ALL_QUERY.take()
}

/// Whether a 모두 찾기 press is waiting for the find pane, so 찾기 lists matches instead of
/// opening the 찾기 dialog again.
pub(crate) fn find_all_pending() -> bool {
    FIND_ALL_QUERY.with_borrow(Option::is_some)
}

/// 모두 찾기: hands 찾을 내용 to the owner's find pane, which lists every match.
fn find_all(window: HWND) {
    let Ok(edit) = (unsafe { GetDlgItem(Some(window), edt1 as i32) }) else { return };
    let mut buffer = vec![0_u16; MAX_FIELD_UNITS + 1];
    let read = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(edit, &mut buffer) }.max(0) as usize;
    let query = String::from_utf16_lossy(&buffer[..read]);
    if query.is_empty() {
        return;
    }
    // Stores the 선택 사항 so the list is searched the way the dialog shows.
    read_options(window);
    FIND_ALL_QUERY.set(Some(query));
    if let Ok(owner) = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) } {
        let find = crate::document_menu::MenuCommand::Find as usize;
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(owner), 0x0111, WPARAM(find), LPARAM(0)) };
    }
}

thread_local! {
    /// The last 선택 사항, kept between openings as Hangul does. 조사 자동 교정 starts on.
    static LAST_OPTIONS: Cell<SearchOptions> = const { Cell::new(SearchOptions {
        match_case: false, whole_word: false, multiple_words: false, wildcards: false, ignore_spaces: false,
        hanja_by_reading: false, by_jamo: false, correct_particles: true, expression: false,
    }) };
}

/// The 선택 사항 last used, for repeating a search after the dialog has closed.
pub(crate) fn last_options() -> SearchOptions {
    LAST_OPTIONS.with(Cell::get)
}

fn option_boxes(options: &mut SearchOptions) -> [(u16, &mut bool); 9] {
    [
        (OPTION_CASE, &mut options.match_case),
        (OPTION_WORDS, &mut options.multiple_words),
        (OPTION_WILDCARDS, &mut options.wildcards),
        (OPTION_WHOLE_WORD, &mut options.whole_word),
        (OPTION_SPACES, &mut options.ignore_spaces),
        (OPTION_HANJA, &mut options.hanja_by_reading),
        (OPTION_JAMO, &mut options.by_jamo),
        (OPTION_PARTICLES, &mut options.correct_particles),
        (OPTION_EXPRESSION, &mut options.expression),
    ]
}

fn is_checked(window: HWND, id: u16) -> bool {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }
        .is_ok_and(|control| unsafe { SendMessageW(control, BM_GETCHECK, None, None) }.0 == 1)
}

fn show_options(window: HWND) {
    let mut options = LAST_OPTIONS.with(Cell::get);
    for (id, on) in option_boxes(&mut options) {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            unsafe { SendMessageW(control, BM_SETCHECK, Some(WPARAM(usize::from(*on))), None) };
        }
    }
}

fn read_options(window: HWND) -> SearchOptions {
    let mut options = LAST_OPTIONS.with(Cell::get);
    for (id, on) in option_boxes(&mut options) {
        // 찾기 has no 조사 자동 교정, which keeps its state; 찾아 바꾸기 takes no expression.
        if id == OPTION_EXPRESSION || unsafe { GetDlgItem(Some(window), i32::from(id)) }.is_ok() {
            *on = is_checked(window, id);
        }
    }
    LAST_OPTIONS.with(|last| last.set(options));
    options
}

/// Hangul 2024's 찾아 바꾸기 dialog (client pixels at 100%).
static REPLACE_LAYOUT: Layout = Layout { width: 548, height: 271, controls: &REPLACE_CONTROLS, decor: &[Decor::Frame([16, 10, 417, 258])] };

static REPLACE_CONTROLS: [Control; 26] = [
    c(psh1 as u16, Kind::Button, [443, 11, 94, 28], "바꾸기(&R)"),
    c(OK, Kind::DefaultButton, [443, 45, 94, 28], "다음 찾기(&F)"),
    c(psh2 as u16, Kind::Button, [443, 79, 94, 28], "모두 바꾸기(&A)"),
    c(CLOSE, Kind::Button, [443, 113, 94, 28], "닫기"),
    c(0, Kind::Label, [32, 24, 52, 23], "찾을 내용"),
    field(edt1 as u16, [88, 27, 276, 18], ""),
    c(0, Kind::Label, [32, 55, 52, 23], "바꿀 내용"),
    field(edt2 as u16, [88, 58, 276, 18], ""),
    c(0, Kind::Section, [32, 88, 384, 16], "선택 사항"),
    c(OPTION_CASE, Kind::Check, [44, 106, 110, 20], "대소문자 구별"),
    c(OPTION_WORDS, Kind::Check, [44, 130, 110, 20], "여러 단어 찾기"),
    c(OPTION_WILDCARDS, Kind::Check, [44, 154, 110, 20], "아무개 문자"),
    c(OPTION_JAMO, Kind::Check, [44, 178, 110, 20], "자소 단위 찾기"),
    c(OPTION_WHOLE_WORD, Kind::Check, [160, 106, 120, 20], "온전한 낱말"),
    c(OPTION_SPACES, Kind::Check, [160, 130, 120, 20], "띄어쓰기 무시"),
    c(OPTION_HANJA, Kind::Check, [160, 154, 120, 20], "한글로 한자 찾기"),
    c(OPTION_PARTICLES, Kind::Check, [160, 178, 120, 20], "조사 자동 교정"),
    c(0, Kind::Section, [32, 208, 384, 16], "찾을 방향"),
    c(rad2 as u16, Kind::Radio, [44, 228, 66, 20], "아래로"),
    c(rad1 as u16, Kind::Radio, [120, 228, 56, 20], "위로"),
    c(WHOLE_DOCUMENT, Kind::Radio, [186, 228, 76, 20], "문서 전체"),
    // chx1 marks where Jueony's search scope list goes; Windows hides both checkboxes.
    c(chx1 as u16, Kind::Check, [300, 227, 110, 23], ""),
    c(chx2 as u16, Kind::Check, [0, 0, 0, 0], ""),
    c(0, Kind::Label, [272, 227, 26, 23], "범위"),
    c(FIND_FORMAT, Kind::Button, [370, 24, 52, 24], "서식 ▾"),
    c(REPLACE_FORMAT, Kind::Button, [370, 55, 52, 24], "서식 ▾"),
];

/// The 찾기 dialog: the same layout without the replacement row and buttons.
static FIND_LAYOUT: Layout = Layout { width: 548, height: 241, controls: &FIND_CONTROLS, decor: &[Decor::Frame([16, 10, 427, 228])] };

static FIND_CONTROLS: [Control; 23] = [
    c(OK, Kind::DefaultButton, [453, 11, 84, 28], "다음 찾기(&F)"),
    c(FIND_ALL, Kind::Button, [453, 45, 84, 28], "모두 찾기(&D)"),
    c(TO_REPLACE, Kind::Button, [453, 79, 84, 28], "바꾸기(&R)"),
    c(CLOSE, Kind::Button, [453, 113, 84, 28], "닫기"),
    c(0, Kind::Label, [32, 24, 52, 23], "찾을 내용"),
    field(edt1 as u16, [88, 27, 276, 18], ""),
    c(0, Kind::Section, [32, 57, 384, 16], "선택 사항"),
    c(OPTION_CASE, Kind::Check, [44, 75, 110, 20], "대소문자 구별"),
    c(OPTION_WORDS, Kind::Check, [44, 99, 110, 20], "여러 단어 찾기"),
    c(OPTION_WILDCARDS, Kind::Check, [44, 123, 110, 20], "아무개 문자"),
    c(OPTION_JAMO, Kind::Check, [44, 147, 110, 20], "자소 단위 찾기"),
    c(OPTION_WHOLE_WORD, Kind::Check, [160, 75, 120, 20], "온전한 낱말"),
    c(OPTION_SPACES, Kind::Check, [160, 99, 120, 20], "띄어쓰기 무시"),
    c(OPTION_HANJA, Kind::Check, [160, 123, 120, 20], "한글로 한자 찾기"),
    c(OPTION_EXPRESSION, Kind::Check, [160, 147, 120, 20], "조건식 사용"),
    c(0, Kind::Section, [32, 177, 384, 16], "찾을 방향"),
    c(rad2 as u16, Kind::Radio, [44, 197, 66, 20], "아래로"),
    c(rad1 as u16, Kind::Radio, [120, 197, 56, 20], "위로"),
    c(WHOLE_DOCUMENT, Kind::Radio, [186, 197, 76, 20], "문서 전체"),
    c(chx1 as u16, Kind::Check, [300, 196, 110, 23], ""),
    c(chx2 as u16, Kind::Check, [0, 0, 0, 0], ""),
    c(0, Kind::Label, [272, 196, 26, 23], "범위"),
    c(FIND_FORMAT, Kind::Button, [370, 24, 52, 24], "서식 ▾"),
];

/// Copies a dialog template into fixed global memory, as FR_ENABLETEMPLATEHANDLE requires.
fn template_handle(title: &str, layout: &Layout) -> windows::Win32::Foundation::HGLOBAL {
    use windows::Win32::System::Memory::{GMEM_FIXED, GlobalAlloc};
    let template = hd::template(title, layout);
    let bytes = template.len() * size_of::<u32>();
    match unsafe { GlobalAlloc(GMEM_FIXED, bytes) } {
        Ok(memory) => {
            unsafe { std::ptr::copy_nonoverlapping(template.as_ptr().cast::<u8>(), memory.0.cast::<u8>(), bytes) };
            memory
        }
        Err(_) => windows::Win32::Foundation::HGLOBAL::default(),
    }
}

pub(crate) struct FindDialog {
    mode: FindDialogMode,
    message: u32,
    window: Cell<Option<HWND>>,
    // The modeless HWND uses this allocation until the native close completes.
    storage: Option<Box<DialogStorage>>,
}

impl FindDialog {
    pub(crate) fn open(
        owner: HWND, mode: FindDialogMode, query: &str, replacement: &str,
    ) -> std::result::Result<Self, FindDialogError> {
        let query = encode_field(query).ok_or(FindDialogError::InvalidSeed)?;
        let replacement = match mode {
            FindDialogMode::Find => [0; FIELD_CAPACITY],
            FindDialogMode::Replace => encode_field(replacement).ok_or(FindDialogError::InvalidSeed)?,
        };
        let message = unsafe { RegisterWindowMessageW(FINDMSGSTRINGW) };
        if message == 0 {
            return Err(FindDialogError::RegisterMessage(Error::from_thread()));
        }
        let (title, layout): (&str, &'static Layout) = match mode {
            FindDialogMode::Find => ("찾기", &FIND_LAYOUT),
            FindDialogMode::Replace => ("찾아 바꾸기", &REPLACE_LAYOUT),
        };
        let template = template_handle(title, layout);
        let storage = Box::new(DialogStorage {
            request: UnsafeCell::new(FINDREPLACEW::default()),
            query: UnsafeCell::new(query),
            replacement: UnsafeCell::new(replacement),
            template,
        });
        let request = storage.request.get();
        let hangul = if template.is_invalid() { FINDREPLACE_FLAGS(0) } else { FR_ENABLETEMPLATEHANDLE };
        unsafe {
            // Windows writes both the request flags and the two fixed, heap-backed fields.
            request.write(FINDREPLACEW {
                lStructSize: size_of::<FINDREPLACEW>() as u32,
                hwndOwner: owner,
                hInstance: windows::Win32::Foundation::HINSTANCE(template.0),
                Flags: FR_DOWN | FR_MATCHCASE | FR_HIDEMATCHCASE | FR_HIDEWHOLEWORD | FR_ENABLEHOOK | hangul,
                lpstrFindWhat: PWSTR(storage.query.get().cast()),
                lpstrReplaceWith: PWSTR(storage.replacement.get().cast()),
                wFindWhatLen: FIELD_CAPACITY as u16,
                wReplaceWithLen: FIELD_CAPACITY as u16,
                lCustData: LPARAM(std::ptr::from_ref(layout) as isize),
                lpfnHook: Some(limit_edit_fields),
                ..Default::default()
            });
        }
        let window = unsafe {
            match mode {
                FindDialogMode::Find => FindTextW(request),
                FindDialogMode::Replace => ReplaceTextW(request),
            }
        };
        if window.0.is_null() {
            return Err(FindDialogError::Create(unsafe { CommDlgExtendedError() }));
        }
        let dialog = Self { mode, message, window: Cell::new(Some(window)), storage: Some(storage) };
        unsafe { GetDlgItem(Some(window), SCOPE_CONTROL) }.map_err(FindDialogError::ScopeControl)?;
        Ok(dialog)
    }

    pub(crate) fn mode(&self) -> FindDialogMode {
        self.mode
    }

    pub(crate) fn window(&self) -> Option<HWND> {
        self.window.get()
    }

    pub(crate) fn scope(&self) -> FindScope {
        let control = self.window().and_then(|window| unsafe { GetDlgItem(Some(window), SCOPE_CONTROL) }.ok());
        match control.map(|control| unsafe { SendMessageW(control, CB_GETCURSEL, None, None).0 }) {
            Some(1) => FindScope::DirectCells,
            Some(2) => FindScope::NestedCells,
            Some(3) => FindScope::Notes,
            Some(4) => FindScope::HeadersFooters,
            Some(5) => FindScope::TextBoxes,
            Some(6) => FindScope::Everywhere,
            _ => FindScope::Body,
        }
    }

    /// The 선택 사항 ticked now; they also become the defaults of the next opening.
    pub(crate) fn options(&self) -> SearchOptions {
        match self.window() {
            Some(window) => read_options(window),
            None => LAST_OPTIONS.with(Cell::get),
        }
    }

    pub(crate) fn set_scope(&self, scope: FindScope) {
        if let Some(control) = self.window().and_then(|window| unsafe { GetDlgItem(Some(window), SCOPE_CONTROL) }.ok()) {
            unsafe { SendMessageW(control, CB_SETCURSEL, Some(WPARAM(scope as usize)), None) };
        }
    }

    pub(crate) fn notification(&self, message: u32, data: LPARAM) -> Option<FindDialogEvent> {
        if message != self.message {
            return None;
        }
        let window = self.window()?;
        let storage = self.storage.as_ref()?;
        let request = storage.request.get();
        if data.0 != request as isize {
            return None;
        }
        let flags = unsafe { (*request).Flags };
        if flags.contains(FR_DIALOGTERM) {
            self.window.set(None);
            return Some(FindDialogEvent::Closed);
        }
        let action = flags & (FR_FINDNEXT | FR_REPLACE | FR_REPLACEALL);
        let event = match action {
            FR_FINDNEXT => read_field(window, edt1, &storage.query).and_then(|query| {
                let direction = if self.mode == FindDialogMode::Replace || flags.contains(FR_DOWN)
                    || is_checked(window, WHOLE_DOCUMENT)
                {
                    FindDirection::Forward
                } else {
                    FindDirection::Backward
                };
                (!query.is_empty() || crate::find_formats::active()).then_some(FindDialogEvent::Find { query, direction })
            }),
            FR_REPLACE | FR_REPLACEALL if self.mode == FindDialogMode::Replace => {
                read_field(window, edt1, &storage.query).filter(|query| !query.is_empty() || crate::find_formats::active())
                    .zip(read_field(window, edt2, &storage.replacement))
                    .map(|(query, replacement)| match action {
                        FR_REPLACE => FindDialogEvent::Replace { query, replacement },
                        _ => FindDialogEvent::ReplaceAll { query, replacement },
                    })
            }
            _ => return None,
        };
        Some(event.unwrap_or(FindDialogEvent::InvalidText))
    }

    pub(crate) fn close(&self) -> Result<()> {
        if let Some(window) = self.window() {
            if unsafe { IsWindow(Some(window)) }.as_bool() {
                unsafe { DestroyWindow(window)? };
            }
            self.window.set(None);
        }
        Ok(())
    }
}

impl Drop for FindDialog {
    fn drop(&mut self) {
        if self.close().is_err() && self.window().is_some_and(|window| unsafe { IsWindow(Some(window)) }.as_bool()) {
            // Keep native pointers valid if Windows fails to destroy a still-active dialog.
            if let Some(storage) = self.storage.take() {
                Box::leak(storage);
            }
        }
    }
}

fn encode_field(text: &str) -> Option<Field> {
    let mut field = [0; FIELD_CAPACITY];
    for (index, unit) in text.encode_utf16().enumerate() {
        if unit == 0 || index >= MAX_FIELD_UNITS {
            return None;
        }
        field[index] = unit;
    }
    Some(field)
}

fn read_field(window: HWND, id: u32, field: &UnsafeCell<Field>) -> Option<String> {
    let edit = unsafe { GetDlgItem(Some(window), id as i32) }.ok()?;
    let actual_length = unsafe { GetWindowTextLengthW(edit) } as usize;
    // Read a snapshot synchronously, without calling back into Windows while borrowing it.
    let written = unsafe { &*field.get() };
    let length = written.iter().position(|&unit| unit == 0)?;
    if length != actual_length {
        return None;
    }
    String::from_utf16(&written[..length]).ok()
}

unsafe extern "system" fn limit_edit_fields(
    window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM,
) -> usize {
    if message == 0x0111 && (wparam.0 == usize::from(FIND_FORMAT) || wparam.0 == usize::from(REPLACE_FORMAT)) {
        crate::find_formats::menu(window, wparam.0 as u16, wparam.0 == usize::from(REPLACE_FORMAT));
        return 1;
    }
    if message == ENABLE_BUTTONS {
        crate::find_formats::enable_buttons(window);
        return 1;
    }
    if message == 0x0111 && wparam.0 >> 16 == 0x0300 {
        // EN_CHANGE: Windows greys the buttons when 찾을 내용 is empty; a format still finds.
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(window), ENABLE_BUTTONS, WPARAM(0), LPARAM(0)) };
    }
    if message == 0x0111 && wparam.0 == usize::from(FIND_ALL) {
        find_all(window);
        return 1;
    }
    if message == 0x0111 && wparam.0 == usize::from(TO_REPLACE) {
        // 찾기 closes and the owner opens 찾아 바꾸기.
        use windows::Win32::UI::WindowsAndMessaging::{GetParent, PostMessageW};
        let owner = unsafe { GetParent(window) }.ok();
        let _ = unsafe { PostMessageW(Some(window), 0x0111, WPARAM(usize::from(CLOSE)), LPARAM(0)) };
        if let Some(owner) = owner {
            let replace = crate::document_menu::MenuCommand::Replace as usize;
            let _ = unsafe { PostMessageW(Some(owner), 0x0111, WPARAM(replace), LPARAM(0)) };
        }
        return 1;
    }
    if message != WM_INITDIALOG {
        // Hangul look: white background, painted field boxes and section rules.
        return match hd::handle(window, message, wparam, lparam) {
            Some(0) => 1,
            Some(result) => result as usize,
            None => 0,
        };
    }
    if message == WM_INITDIALOG {
        let request = unsafe { (lparam.0 as *const FINDREPLACEW).as_ref() };
        let layout = request.and_then(|request| unsafe { (request.lCustData.0 as *const Layout).as_ref() });
        if let (Some(request), Some(layout)) = (request, layout) {
            if request.Flags.contains(FR_ENABLETEMPLATEHANDLE) {
                hd::place(window, Some(request.hwndOwner), layout);
            }
        }
        for id in [edt1, edt2] {
            if let Ok(edit) = unsafe { GetDlgItem(Some(window), id as i32) } {
                unsafe { SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(MAX_FIELD_UNITS)), None) };
            }
        }
        let _ = add_scope_control(window);
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(window), ENABLE_BUTTONS, WPARAM(0), LPARAM(0)) };
        show_options(window);
        // Hangul starts searching downwards; Windows only sets the radios in the find dialog.
        let _ = unsafe { windows::Win32::UI::Controls::CheckRadioButton(window, rad1 as i32, rad2 as i32, rad2 as i32) };        // Returning FALSE here would leave the modeless dialog hidden until a second activation.
        // TRUE lets the default procedure show it and focus the first field.
        return 1;
    }
    0
}

fn add_scope_control(window: HWND) -> Result<()> {
    let hidden = unsafe { GetDlgItem(Some(window), chx1 as i32) }?;
    let mut rect = RECT::default();
    unsafe { GetWindowRect(hidden, &mut rect)? };
    let mut origin = POINT { x: rect.left, y: rect.top };
    if !unsafe { ScreenToClient(window, &mut origin) }.as_bool() {
        return Err(Error::from_thread());
    }
    let control = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(), w!("COMBOBOX"), w!(""),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
            origin.x, origin.y, rect.right - rect.left, (rect.bottom - rect.top) * 6,
            Some(window), Some(HMENU(SCOPE_CONTROL as usize as *mut _)), None, None,
        )
    }?;
    unsafe {
        let font = SendMessageW(window, WM_GETFONT, None, None);
        SendMessageW(control, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        for label in [w!("본문"), w!("표 셀"), w!("중첩 표 셀"), w!("각주/미주"), w!("머리말/꼬리말"), w!("글상자"), w!("모든 곳")] {
            SendMessageW(control, CB_ADDSTRING, None, Some(LPARAM(label.as_ptr() as isize)));
        }
        SendMessageW(control, CB_SETCURSEL, Some(WPARAM(0)), None);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    use windows::Win32::Foundation::{HINSTANCE, LRESULT};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Controls::{CheckRadioButton, EM_GETLIMITTEXT, psh1, psh2, rad1, rad2};
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, GWLP_USERDATA, GetWindowLongPtrW,
        IDOK, IsDialogMessageW, IsWindowVisible, MSG, RegisterClassW, SetDlgItemTextW, SetWindowLongPtrW,
        UnregisterClassW, WINDOW_EX_STYLE, WM_COMMAND, WM_KEYDOWN, WNDCLASSW, WS_OVERLAPPEDWINDOW,
    };
    use windows::core::{PCWSTR, w};

    const TEST_CLASS: PCWSTR = w!("JueonyFindDialogProbe");

    #[test]
    fn field_limit_counts_utf16_units_with_room_for_the_terminator() {
        let max = "📝".repeat(MAX_FIELD_UNITS / 2);
        let encoded = encode_field(&max).unwrap();
        assert_eq!(encoded[MAX_FIELD_UNITS], 0);
        assert_eq!(String::from_utf16(&encoded[..MAX_FIELD_UNITS]).unwrap(), max);
        assert!(encode_field(&(max + "한")).is_none());
        assert!(encode_field("한\0글").is_none());
        assert_eq!(encode_field("").unwrap()[0], 0);
    }

    #[test]
    fn find_all_stays_pending_until_the_pane_takes_the_query() {
        // 찾기 opens the dialog unless 모두 찾기 has left text for the find pane.
        assert!(!find_all_pending());
        FIND_ALL_QUERY.set(Some("가🙂".into()));
        assert!(find_all_pending());
        assert_eq!(take_find_all_query().as_deref(), Some("가🙂"));
        assert!(!find_all_pending());
    }

    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn native_find_and_replace_publish_unicode_notifications_and_close() {
        let probe = Box::new(Probe::default());
        let owner = ProbeWindow::new(&probe).unwrap();
        let find = FindDialog::open(owner.window, FindDialogMode::Find, "한📝글", "").unwrap();
        assert_eq!(find.mode(), FindDialogMode::Find);
        let window = find.window().unwrap();
        assert!(unsafe { IsWindowVisible(window) }.as_bool(), "find dialog must show on first open");
        let message = find.message;
        *probe.dialog.borrow_mut() = Some(find);
        let edit = unsafe { GetDlgItem(Some(window), edt1 as i32) }.unwrap();
        let limit = unsafe { SendMessageW(edit, EM_GETLIMITTEXT, None, None) };
        assert_eq!(limit.0 as usize, MAX_FIELD_UNITS);

        unsafe { SendMessageW(owner.window, message, None, Some(LPARAM(1))) };
        assert!(probe.events.borrow().is_empty());
        command(window, IDOK.0 as u32);
        assert_eq!(probe.next(), FindDialogEvent::Find {
            query: "한📝글".into(), direction: FindDirection::Forward,
        });
        unsafe { CheckRadioButton(window, rad1 as i32, rad2 as i32, rad1 as i32).unwrap() };
        command(window, IDOK.0 as u32);
        assert_eq!(probe.next(), FindDialogEvent::Find {
            query: "한📝글".into(), direction: FindDirection::Backward,
        });
        let oversized: Vec<_> = "한".repeat(MAX_FIELD_UNITS + 1)
            .encode_utf16().chain(std::iter::once(0)).collect();
        unsafe { SetDlgItemTextW(window, edt1 as i32, PCWSTR(oversized.as_ptr())).unwrap() };
        assert_eq!(unsafe { GetWindowTextLengthW(edit) } as usize, MAX_FIELD_UNITS + 1);
        command(window, IDOK.0 as u32);
        assert_eq!(probe.next(), FindDialogEvent::InvalidText);

        let escape = MSG { hwnd: edit, message: WM_KEYDOWN, wParam: WPARAM(VK_ESCAPE.0.into()), ..Default::default() };
        assert!(unsafe { IsDialogMessageW(window, &escape) }.as_bool());
        assert_eq!(probe.next(), FindDialogEvent::Closed);
        assert!(probe.dialog.borrow().as_ref().unwrap().window().is_none());
        assert!(!unsafe { IsWindow(Some(window)) }.as_bool());

        let replace = FindDialog::open(owner.window, FindDialogMode::Replace, "한📝글", "새 말").unwrap();
        let window = replace.window().unwrap();
        assert!(unsafe { IsWindowVisible(window) }.as_bool(), "replace dialog must show on first open");
        *probe.dialog.borrow_mut() = Some(replace);
        command(window, IDOK.0 as u32);
        assert_eq!(probe.next(), FindDialogEvent::Find { query: "한📝글".into(), direction: FindDirection::Forward });
        command(window, psh1);
        assert_eq!(probe.next(), FindDialogEvent::Replace { query: "한📝글".into(), replacement: "새 말".into() });
        unsafe { SetDlgItemTextW(window, edt2 as i32, w!("")).unwrap() };
        command(window, psh2);
        assert_eq!(probe.next(), FindDialogEvent::ReplaceAll { query: "한📝글".into(), replacement: String::new() });
        probe.dialog.borrow().as_ref().unwrap().close().unwrap();
        assert!(!unsafe { IsWindow(Some(window)) }.as_bool());
        assert!(probe.dialog.borrow().as_ref().unwrap().window().is_none());

        let dropped = FindDialog::open(owner.window, FindDialogMode::Find, "", "").unwrap();
        let window = dropped.window().unwrap();
        drop(dropped);
        assert!(!unsafe { IsWindow(Some(window)) }.as_bool());
    }

    fn command(window: HWND, control: u32) {
        let button = unsafe { GetDlgItem(Some(window), control as i32) }.unwrap();
        unsafe { SendMessageW(window, WM_COMMAND, Some(WPARAM(control as usize)), Some(LPARAM(button.0 as isize))) };
    }

    #[derive(Default)]
    struct Probe {
        dialog: RefCell<Option<FindDialog>>,
        events: RefCell<Vec<FindDialogEvent>>,
    }

    impl Probe {
        fn next(&self) -> FindDialogEvent {
            let mut events = self.events.borrow_mut();
            assert_eq!(events.len(), 1, "{events:?}");
            events.pop().unwrap()
        }
    }

    struct ProbeWindow {
        window: HWND,
        instance: HINSTANCE,
    }

    impl ProbeWindow {
        fn new(probe: &Probe) -> Result<Self> {
            let instance = HINSTANCE(unsafe { GetModuleHandleW(None)? }.0);
            let class = WNDCLASSW {
                lpfnWndProc: Some(probe_proc), hInstance: instance, lpszClassName: TEST_CLASS,
                ..Default::default()
            };
            if unsafe { RegisterClassW(&class) } == 0 {
                return Err(Error::from_thread());
            }
            let mut owner = Self { window: HWND::default(), instance };
            owner.window = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(), TEST_CLASS, w!("Jueony find dialog probe"),
                    WS_OVERLAPPEDWINDOW, 40, 40, 480, 320, None, None, Some(instance), None,
                )?
            };
            unsafe { SetWindowLongPtrW(owner.window, GWLP_USERDATA, probe as *const Probe as isize) };
            Ok(owner)
        }
    }

    impl Drop for ProbeWindow {
        fn drop(&mut self) {
            unsafe {
                if !self.window.0.is_null() {
                    let _ = DestroyWindow(self.window);
                }
                let _ = UnregisterClassW(TEST_CLASS, Some(self.instance));
            }
        }
    }

    unsafe extern "system" fn probe_proc(
        window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM,
    ) -> LRESULT {
        let probe = unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const Probe).as_ref() };
        if let Some(probe) = probe {
            let event = probe.dialog.borrow().as_ref().and_then(|dialog| dialog.notification(message, lparam));
            if let Some(event) = event {
                probe.events.borrow_mut().push(event);
                return LRESULT(0);
            }
        }
        unsafe { DefWindowProcW(window, message, wparam, lparam) }
    }
}
