use std::cell::{Cell, RefCell};
use std::fmt;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    BS_DEFPUSHBUTTON, DLGTEMPLATE, DS_CENTER, DS_MODALFRAME, DS_SETFONT, DialogBoxIndirectParamW,
    EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IDCANCEL, IDOK, LBN_SELCANCEL, LBN_SELCHANGE, LBS_NOINTEGRALHEIGHT,
    LBS_NOTIFY, LB_ADDSTRING, LB_ERR, LB_GETCURSEL, LB_GETTEXT, LB_GETTEXTLEN, LB_SETCURSEL,
    SendMessageW, SetDlgItemTextW, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND,
    WM_INITDIALOG, WS_BORDER, WS_CAPTION, WS_CHILD, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
    WS_VSCROLL,
};
use windows::core::{Error, PCWSTR};

const SYMBOLS_LIST: u16 = 610;
const PREVIEW: u16 = 611;
const CODE: u16 = 612;
const FIND_CODE: u16 = 613;
const CODE_CHANGED: u32 = 0x0300; // EN_CHANGE
const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const FAILED: isize = 3;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const NO_SELECTION: &str = "삽입할 문자를 선택하세요.";

// Store one scalar and one label per row, in the same order as the unsorted native list.
const SYMBOLS: &[(char, &str)] = &[
    ('→', "오른쪽 화살표"), ('←', "왼쪽 화살표"), ('↑', "위쪽 화살표"),
    ('↓', "아래쪽 화살표"), ('↔', "양방향 화살표"), ('⇒', "오른쪽 겹화살표"),
    ('•', "글머리표"), ('※', "참조 표시"), ('✓', "확인 표시"), ('□', "빈 사각형"),
    ('§', "조항 표시"), ('¶', "문단 표시"), ('㉠', "동그라미 기역"),
    ('±', "더하기 또는 빼기"), ('×', "곱하기"), ('÷', "나누기"),
    ('≤', "작거나 같음"), ('≥', "크거나 같음"), ('≠', "같지 않음"), ('∑', "합계"), ('∞', "무한대"),
    ('₩', "원화"), ('$', "달러"), ('€', "유로"), ('£', "파운드"), ('¥', "엔·위안"),
    ('ㄱ', "한글 항목 기호 기역"), ('📝', "메모 표시"),
];

#[derive(Debug)]
pub(crate) enum SymbolDialogError {
    InvalidOwner,
    DisplayUnavailable,
    Windows(Error),
}

impl From<Error> for SymbolDialogError {
    fn from(error: Error) -> Self { Self::Windows(error) }
}

impl fmt::Display for SymbolDialogError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::InvalidOwner => "현재 편집기 창에서 특수 문자 선택을 열 수 없습니다.",
            Self::DisplayUnavailable => "선택한 특수 문자의 표시를 확인할 수 없습니다.",
            Self::Windows(_) => "특수 문자 선택 창을 표시할 수 없습니다.",
        })
    }
}

impl std::error::Error for SymbolDialogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self { Self::Windows(error) => Some(error), _ => None }
    }
}

/// Returns the single scalar explicitly chosen in the owner thread's modal dialog.
pub(crate) fn choose_symbol(owner: HWND) -> Result<Option<char>, SymbolDialogError> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut process)) };
    if thread == 0 || thread != unsafe { GetCurrentThreadId() } || process != std::process::id() {
        return Err(SymbolDialogError::InvalidOwner);
    }
    let state = DialogState { displayed: Cell::new(None), selected: Cell::new(None), failure: RefCell::new(None) };
    let instance = unsafe { GetModuleHandleW(None)? };
    let template = native_template();
    // The title template and state outlive the synchronous owned dialog.
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&raw const state) as isize),
        )
    };
    if let Some(error) = state.failure.into_inner() { return Err(error); }
    match result {
        result if result == INSERT as isize => state.selected.get().map(Some).ok_or(SymbolDialogError::DisplayUnavailable),
        result if result == CANCEL as isize => Ok(None),
        _ => Err(SymbolDialogError::Windows(Error::from_thread())),
    }
}

struct DialogState {
    displayed: Cell<Option<usize>>,
    selected: Cell<Option<char>>,
    failure: RefCell<Option<SymbolDialogError>>,
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
    }
    let state = unsafe { (GetWindowLongPtrW(window, STATE) as *const DialogState).as_ref() };
    let Some(state) = state else { return 0 };
    let id = word.0 as u16;
    let notification = (word.0 >> 16) as u32;
    let result = match message {
        WM_INITDIALOG => match initialize(window, state) {
            Ok(()) => return 0, // We set focus to the list explicitly.
            Err(error) => Err(error),
        },
        WM_CLOSE => unsafe { EndDialog(window, CANCEL as isize) }.map_err(Into::into),
        WM_COMMAND => match (id, notification) {
            (CANCEL, 0) => unsafe { EndDialog(window, CANCEL as isize) }.map_err(Into::into),
            (SYMBOLS_LIST, LBN_SELCHANGE | LBN_SELCANCEL) => refresh(window, state),
            (CODE, CODE_CHANGED) => select_code_row(window, state, None),
            (FIND_CODE, 0) => find_code(window, state),
            (INSERT, 0) => insert_displayed(window, state),
            _ => return 0,
        },
        _ => return 0,
    };
    if let Err(error) = result {
        state.failure.replace(Some(error));
        let _ = unsafe { EndDialog(window, FAILED) };
    }
    1
}

fn initialize(window: HWND, state: &DialogState) -> Result<(), SymbolDialogError> {
    let list = control(window, SYMBOLS_LIST)?;
    for (index, &entry) in SYMBOLS.iter().enumerate() {
        let text = terminated(&row_text(entry));
        let row = unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(text.as_ptr() as isize))) }.0;
        if usize::try_from(row).ok() != Some(index) { return Err(SymbolDialogError::DisplayUnavailable); }
    }
    unsafe {
        let _ = SetFocus(Some(list));
        SendMessageW(list, LB_SETCURSEL, Some(WPARAM(usize::MAX)), None);
    }
    refresh(window, state)
}

fn code_index(query: &str) -> Option<usize> {
    let query = query.trim();
    let digits = query.strip_prefix("U+").or_else(|| query.strip_prefix("u+")).unwrap_or(query);
    if !(1..=6).contains(&digits.len()) || !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    SYMBOLS.iter().position(|&(symbol, _)| u32::from(symbol) == value)
}

fn find_code(window: HWND, state: &DialogState) -> Result<(), SymbolDialogError> {
    let field = control(window, CODE)?;
    let mut text = [0u16; 17];
    let length = unsafe { GetWindowTextLengthW(field) };
    let index = if (1..17).contains(&length) {
        let copied = unsafe { GetWindowTextW(field, &mut text) };
        if copied != length { return Err(SymbolDialogError::DisplayUnavailable); }
        String::from_utf16(&text[..length as usize]).ok().and_then(|query| code_index(&query))
    } else {
        None
    };
    select_code_row(window, state, index)
}

fn select_code_row(window: HWND, state: &DialogState, index: Option<usize>) -> Result<(), SymbolDialogError> {
    let list = control(window, SYMBOLS_LIST)?;
    unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(index.unwrap_or(usize::MAX))), None) };
    if selected_index(window)? != index { return Err(SymbolDialogError::DisplayUnavailable); }
    refresh(window, state)?;
    if index.is_some() {
        let _ = unsafe { SetFocus(Some(list)) };
    }
    Ok(())
}

fn row_text((symbol, label): (char, &str)) -> String { format!("{symbol}    {label}") }

fn preview_text((symbol, label): (char, &str)) -> String {
    format!("{symbol}    U+{:04X}    {label}", u32::from(symbol))
}

fn terminated(value: &str) -> Vec<u16> { value.encode_utf16().chain([0]).collect() }

fn control(window: HWND, id: u16) -> windows::core::Result<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }
}

fn selected_index(window: HWND) -> Result<Option<usize>, SymbolDialogError> {
    let list = control(window, SYMBOLS_LIST)?;
    let row = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
    if row == LB_ERR as isize { return Ok(None); }
    let index = usize::try_from(row).map_err(|_| SymbolDialogError::DisplayUnavailable)?;
    let expected = terminated(&row_text(*SYMBOLS.get(index).ok_or(SymbolDialogError::DisplayUnavailable)?));
    let count = (expected.len() - 1) as isize;
    if unsafe { SendMessageW(list, LB_GETTEXTLEN, Some(WPARAM(index)), None) }.0 != count {
        return Err(SymbolDialogError::DisplayUnavailable);
    }
    let mut actual = vec![0; expected.len()];
    let units = unsafe {
        SendMessageW(list, LB_GETTEXT, Some(WPARAM(index)), Some(LPARAM(actual.as_mut_ptr() as isize)))
    }.0;
    if units != count || actual != expected { return Err(SymbolDialogError::DisplayUnavailable); }
    Ok(Some(index))
}

fn verify_preview(window: HWND, expected: &[u16]) -> Result<(), SymbolDialogError> {
    let label = control(window, PREVIEW)?;
    let count = (expected.len() - 1) as i32;
    if unsafe { GetWindowTextLengthW(label) } != count { return Err(SymbolDialogError::DisplayUnavailable); }
    let mut actual = vec![0; expected.len()];
    if unsafe { GetWindowTextW(label, &mut actual) } != count || actual != expected {
        return Err(SymbolDialogError::DisplayUnavailable);
    }
    Ok(())
}

fn refresh(window: HWND, state: &DialogState) -> Result<(), SymbolDialogError> {
    let index = selected_index(window)?;
    let preview = index.map_or_else(|| NO_SELECTION.to_owned(), |index| preview_text(SYMBOLS[index]));
    let expected = terminated(&preview);
    unsafe { SetDlgItemTextW(window, i32::from(PREVIEW), PCWSTR(expected.as_ptr()))? };
    verify_preview(window, &expected)?;
    state.displayed.set(index);
    let _ = unsafe { EnableWindow(control(window, INSERT)?, index.is_some()) };
    Ok(())
}

fn insert_displayed(window: HWND, state: &DialogState) -> Result<(), SymbolDialogError> {
    let index = selected_index(window)?;
    if index != state.displayed.get() {
        // A different row must first become visible and receive an explicit activation of its own.
        return refresh(window, state);
    }
    let Some(index) = index else { return Ok(()) };
    let entry = SYMBOLS[index];
    verify_preview(window, &terminated(&preview_text(entry)))?;
    state.selected.set(Some(entry.0));
    Ok(unsafe { EndDialog(window, INSERT as isize)? })
}

fn native_template() -> Vec<u32> {
    const STATIC: u16 = 0x0082;
    const BUTTON: u16 = 0x0080;
    const LISTBOX: u16 = 0x0083;
    let list = (WS_TABSTOP | WS_BORDER | WS_VSCROLL).0 | (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32;
    let controls = [
        (0xffff, STATIC, [11, 12, 84, 12], 0, "Unicode 코드 (U+)"),
        (CODE, 0x0081, [97, 9, 130, 15], (WS_BORDER | WS_TABSTOP).0 | 0x0080, ""),
        (FIND_CODE, BUTTON, [233, 9, 74, 15], WS_TABSTOP.0, "코드 찾기"),
        (SYMBOLS_LIST, LISTBOX, [11, 29, 296, 125], list, ""),
        (PREVIEW, STATIC, [11, 165, 296, 17], 0, NO_SELECTION),
        (INSERT, BUTTON, [181, 188, 59, 17], WS_TABSTOP.0, "삽입"),
        (CANCEL, BUTTON, [248, 188, 59, 17], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
    ];
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, controls.len() as u16, 0, 0, 318, 216, 0, 0];
    units.extend("특수 문자 삽입".encode_utf16().chain([0, 9]));
    units.extend("Segoe UI".encode_utf16().chain([0]));
    for (id, class, bounds, style, text) in controls {
        if units.len() % 2 != 0 { units.push(0); }
        let style = style | (WS_CHILD | WS_VISIBLE).0;
        units.extend([style as u16, (style >> 16) as u16, 0, 0]);
        units.extend(bounds);
        units.extend([id, 0xffff, class]);
        units.extend(text.encode_utf16().chain([0, 0]));
    }
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::process::{Child, Command};
    use std::time::{Duration, Instant};
    use std::{env, thread};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetFocus, IsWindowEnabled, VIRTUAL_KEY, VK_END, VK_ESCAPE, VK_RETURN, VK_TAB, VK_UP,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GW_ENABLEDPOPUP, GW_OWNER, GWLP_USERDATA, GetWindow,
        KillTimer, LBN_DBLCLK, LB_RESETCONTENT, PostMessageW, PostQuitMessage, SetTimer,
        WINDOW_EX_STYLE, WM_KEYDOWN, WM_KEYUP, WS_OVERLAPPEDWINDOW,
    };
    use windows::core::w;

    const UI_TEST: &str = "symbol_dialog::tests::owned_symbol_dialog_keeps_default_cancel_and_exact_unicode_selection";
    const CHILD: &str = "JUEONY_SYMBOL_TEST_CHILD";
    const TIMER: usize = 622;

    #[test]
    fn catalog_rows_are_distinct_visible_scalars_with_exact_unicode_codes() {
        let unique = SYMBOLS.iter().map(|&(scalar, _)| scalar).collect::<HashSet<_>>();
        assert_eq!(unique.len(), SYMBOLS.len());
        assert!(SYMBOLS.iter().all(|(scalar, label)| !scalar.is_control() && !label.is_empty()));
        for (symbol, code, units) in [('ㄱ', "U+3131", 1), ('㉠', "U+3260", 1), ('📝', "U+1F4DD", 2)] {
            let &entry = SYMBOLS.iter().find(|(scalar, _)| *scalar == symbol).unwrap();
            assert!(preview_text(entry).contains(code));
            let row = terminated(&row_text(entry));
            assert_eq!(char::decode_utf16(row.into_iter().take(units)).collect::<Vec<_>>(), [Ok(symbol)]);
        }
        assert!(matches!(choose_symbol(HWND::default()), Err(SymbolDialogError::InvalidOwner)));
    }

    #[test]
    fn b090_exact_code_lookup_is_limited_to_displayed_scalars() {
        for (query, expected) in [("U+203B", '※'), ("u+1f4dd", '📝'), (" 3131 ", 'ㄱ')] {
            assert_eq!(code_index(query).map(|row| SYMBOLS[row].0), Some(expected));
        }
        for query in ["", "U+", "+203B", "U+00203B0", "U+D800", "110000", "0041", "203", "1F4DD 203B"] {
            assert_eq!(code_index(query), None, "{query}");
        }
    }

    #[test]
    fn b090_symbol_replaces_mixed_reverse_selection_and_undoes_once() {
        use crate::{preview::Preview, selection::Direction};
        use jueony_editor_native::{DocumentFormat, Paragraph, TextPosition, open};

        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let at = TextPosition { paragraph, byte: 0 };
        let original = "앞한📝A뒤";
        let blank = editor.create_document().unwrap();
        let version = editor.paste_body(blank, at, at, original).unwrap().version;
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = editor.encode_document(version, format).unwrap();
            let input = scratch.path().join(format!("input.{ext}"));
            std::fs::write(&input, &bytes).unwrap();
            let mut preview = Preview::new().unwrap();
            preview.open_file(input.clone()).unwrap();
            for _ in 0..4 { preview.move_horizontal(Direction::Right, false); }
            for _ in 0..3 { preview.move_horizontal(Direction::Left, true); }
            let before = preview.paragraph_snapshot().unwrap();
            assert_eq!((before.caret, before.anchor), ("앞".len(), Some("앞한📝A".len())));
            let revision = before.version.revision;

            assert!(preview.insert_character('※'));
            let after = preview.paragraph_snapshot().unwrap();
            assert_eq!((after.text, after.caret, after.anchor, after.version.revision),
                ("앞※뒤", "앞※".len(), None, revision + 1));
            let output = scratch.path().join(format!("output.{ext}"));
            preview.save_new_file(output.clone()).unwrap();
            let reopened = editor.open_document(&std::fs::read(output).unwrap()).unwrap();
            assert_eq!(editor.paragraph(reopened, paragraph), Ok("앞※뒤"));
            preview.restore_history(false);
            assert_eq!(preview.paragraph_snapshot().unwrap().text, original);
            preview.restore_history(false);
            assert_eq!(preview.paragraph_snapshot().unwrap().text, original);
            preview.restore_history(true);
            assert_eq!(preview.paragraph_snapshot().unwrap().text, "앞※뒤");
            assert_eq!(std::fs::read(input).unwrap(), bytes);
        }
    }

    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn owned_symbol_dialog_keeps_default_cancel_and_exact_unicode_selection() {
        if env::var_os(CHILD).is_some() {
            for case in [Case::Empty, Case::Korean, Case::Supplementary, Case::Code, Case::Stale, Case::ChangedRow]
            {
                exercise_modal(case);
            }
            return;
        }
        let mut child = TestChild(Command::new(env::current_exe().unwrap())
            .args(["--exact", UI_TEST, "--ignored", "--nocapture"])
            .env(CHILD, "1").spawn().unwrap());
        let deadline = Instant::now() + Duration::from_secs(25);
        loop {
            if let Some(status) = child.0.try_wait().unwrap() {
                assert!(status.success(), "the symbol dialog child failed: {status}");
                return;
            }
            assert!(Instant::now() < deadline, "the symbol dialog child timed out");
            thread::sleep(Duration::from_millis(25));
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Case { Empty, Korean, Supplementary, Code, Stale, ChangedRow }

    struct Driver {
        case: Case,
        phase: Cell<u8>,
        failure: Cell<Option<&'static str>>,
        start: Instant,
    }

    fn exercise_modal(case: Case) {
        let owner = Owner(unsafe {
            CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Symbol dialog test owner"),
                WS_OVERLAPPEDWINDOW, 0, 0, 160, 100, None, None, None, None)
        }.unwrap());
        thread::scope(|scope| {
            let address = owner.0.0.addr();
            scope.spawn(move || {
                let owner = HWND(std::ptr::without_provenance_mut(address));
                assert!(matches!(choose_symbol(owner), Err(SymbolDialogError::InvalidOwner)));
            }).join().unwrap();
        });

        let result = with_modal_driver(owner.0, case, || choose_symbol(owner.0));
        match case {
            Case::ChangedRow => assert!(matches!(result, Err(SymbolDialogError::DisplayUnavailable))),
            Case::Empty | Case::Stale => assert_eq!(result.unwrap(), None, "{case:?}"),
            Case::Korean => assert_eq!(result.unwrap(), Some('ㄱ')),
            Case::Supplementary | Case::Code => assert_eq!(result.unwrap(), Some('📝')),
        }
        assert!(unsafe { IsWindowEnabled(owner.0) }.as_bool());
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    pub(crate) fn with_code_selection(owner: HWND, open_modal: impl FnOnce()) {
        with_modal_driver(owner, Case::Code, open_modal);
    }

    fn with_modal_driver<T>(owner: HWND, case: Case, open_modal: impl FnOnce() -> T) -> T {
        let driver = Driver { case, phase: Cell::new(0), failure: Cell::new(None), start: Instant::now() };
        ACTIVE_DRIVER.with(|active| {
            assert!(active.get().is_null());
            active.set(&raw const driver);
        });
        let timer = ModalTimer(owner);
        assert_ne!(unsafe { SetTimer(Some(owner), TIMER, 25, Some(drive_modal)) }, 0);
        let result = open_modal();
        drop(timer);
        assert_eq!(driver.failure.get(), None, "{case:?} at phase {}", driver.phase.get());
        assert_eq!(driver.phase.get(), 4, "{case:?}");
        result
    }

    thread_local! {
        static ACTIVE_DRIVER: Cell<*const Driver> = const { Cell::new(std::ptr::null()) };
    }

    struct ModalTimer(HWND);

    impl Drop for ModalTimer {
        fn drop(&mut self) {
            let _ = unsafe { KillTimer(Some(self.0), TIMER) };
            ACTIVE_DRIVER.with(|active| active.set(std::ptr::null()));
        }
    }

    unsafe extern "system" fn drive_modal(owner: HWND, _: u32, timer: usize, _: u32) {
        let pointer = ACTIVE_DRIVER.with(Cell::get);
        let Some(driver) = (unsafe { pointer.as_ref() }) else { return };
        let dialog = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|&window| window != owner)
            .filter(|&window| unsafe { GetWindow(window, GW_OWNER) }.ok() == Some(owner))
            .filter(|&window| control(window, SYMBOLS_LIST).is_ok() && control(window, PREVIEW).is_ok());
        let result = if driver.start.elapsed() >= Duration::from_secs(4) {
            Err("the modal keyboard sequence timed out")
        } else if let Some(dialog) = dialog {
            check_phase(owner, dialog, driver)
        } else {
            Ok(())
        };
        if let Err(error) = result {
            driver.failure.set(Some(error));
            let _ = unsafe { KillTimer(Some(owner), timer) };
            if let Some(dialog) = dialog {
                let _ = unsafe { EndDialog(dialog, CANCEL as isize) };
            } else {
                unsafe { PostQuitMessage(1) };
            }
        }
    }

    fn check_phase(owner: HWND, dialog: HWND, driver: &Driver) -> Result<(), &'static str> {
        let list = control(dialog, SYMBOLS_LIST).map_err(|_| "missing symbol list")?;
        let insert = control(dialog, INSERT).map_err(|_| "missing Insert button")?;
        let row = selected_index(dialog).map_err(|_| "visible list row differs from the catalog")?;
        let result = unsafe { GetWindowLongPtrW(dialog, STATE) } as *const DialogState;
        let Some(state) = (unsafe { result.as_ref() }) else { return Ok(()) };
        if unsafe { IsWindowEnabled(owner) }.as_bool() || state.selected.get().is_some() {
            return Err("the owner is enabled or a symbol was accepted without explicit activation");
        }
        match driver.phase.get() {
            0 => {
                verify_preview(dialog, &terminated(NO_SELECTION)).map_err(|_| "missing blank preview")?;
                if row.is_some() || unsafe { IsWindowEnabled(insert) }.as_bool() || unsafe { GetFocus() } != list {
                    return Err("the dialog did not start focused on an empty selection");
                }
                command(dialog, insert, INSERT, 0);
                if driver.case == Case::Empty {
                    driver.phase.set(4);
                    return post_key(list, VK_RETURN);
                }
                if driver.case == Case::ChangedRow {
                    // Substitute the glyph at the same UTF-16 length to exercise full comparison.
                    let replacement = terminated("←    오른쪽 화살표");
                    unsafe {
                        SendMessageW(list, LB_RESETCONTENT, None, None);
                        SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(replacement.as_ptr() as isize)));
                        SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None);
                    }
                    driver.phase.set(4);
                    command(dialog, list, SYMBOLS_LIST, LBN_SELCHANGE);
                    return Ok(());
                }
                if driver.case == Case::Code {
                    unsafe { SetDlgItemTextW(dialog, i32::from(CODE), PCWSTR(terminated("u+1f4dd").as_ptr())) }
                        .map_err(|_| "could not set the code lookup input")?;
                    let find = control(dialog, FIND_CODE).map_err(|_| "code lookup button was missing")?;
                    driver.phase.set(2);
                    command(dialog, find, FIND_CODE, 0);
                    return Ok(());
                }
                driver.phase.set(1);
                post_key(list, VK_END)
            }
            1 if row == Some(SYMBOLS.len() - 1) => {
                driver.phase.set(2);
                if driver.case == Case::Supplementary { return Ok(()); }
                post_key(list, VK_UP)
            }
            2 => {
                let (index, preview) = if matches!(driver.case, Case::Supplementary | Case::Code) {
                    (SYMBOLS.len() - 1, "📝    U+1F4DD    메모 표시")
                } else {
                    (SYMBOLS.len() - 2, "ㄱ    U+3131    한글 항목 기호 기역")
                };
                if row != Some(index) { return Ok(()); }
                verify_preview(dialog, &terminated(preview)).map_err(|_| "the selected code and scalar did not reach the preview")?;
                if !unsafe { IsWindowEnabled(insert) }.as_bool() { return Err("Insert remained disabled"); }
                command(dialog, list, SYMBOLS_LIST, LBN_DBLCLK);
                if driver.case == Case::Stale {
                    // Win32 does not send a selection notification for LB_SETCURSEL.
                    unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(SYMBOLS.len() - 1)), None) };
                    verify_preview(dialog, &terminated(preview)).map_err(|_| "programmatic selection unexpectedly refreshed")?;
                    command(dialog, insert, INSERT, 0);
                    if state.selected.get().is_some() { return Err("Insert accepted an unpreviewed symbol"); }
                    verify_preview(dialog, &terminated("📝    U+1F4DD    메모 표시"))
                        .map_err(|_| "Insert failed to refresh the stale preview")?;
                    driver.phase.set(4);
                    return post_key(list, VK_ESCAPE);
                }
                driver.phase.set(3);
                post_key(list, VK_TAB)
            }
            3 if unsafe { GetFocus() } == insert => {
                driver.phase.set(4);
                post_key(insert, VK_RETURN)
            }
            _ => Ok(()),
        }
    }

    fn post_key(window: HWND, key: VIRTUAL_KEY) -> Result<(), &'static str> {
        let key = WPARAM(usize::from(key.0));
        unsafe {
            PostMessageW(Some(window), WM_KEYDOWN, key, LPARAM(1))
                .and_then(|()| PostMessageW(Some(window), WM_KEYUP, key, LPARAM(0xc0000001_u32 as isize)))
        }.map_err(|_| "posting a keyboard event to the owned test dialog failed")
    }

    fn command(dialog: HWND, control: HWND, id: u16, notification: u32) {
        let word = usize::from(id) | ((notification as usize) << 16);
        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(word)), Some(LPARAM(control.0 as isize))) };
    }

    struct Owner(HWND);

    impl Drop for Owner {
        fn drop(&mut self) { let _ = unsafe { DestroyWindow(self.0) }; }
    }

    struct TestChild(Child);

    impl Drop for TestChild {
        fn drop(&mut self) {
            if !matches!(self.0.try_wait(), Ok(Some(_))) {
                let _ = self.0.kill();
                let deadline = Instant::now() + Duration::from_secs(5);
                while Instant::now() < deadline && !matches!(self.0.try_wait(), Ok(Some(_))) {
                    thread::sleep(Duration::from_millis(25));
                }
            }
        }
    }
}
