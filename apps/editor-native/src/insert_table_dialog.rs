use std::cell::{Cell, RefCell};
use std::fmt;

use jueony_editor_native::{PageLength, TableDimensions};
use windows::Win32::Foundation::{E_UNEXPECTED, HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{EM_SETLIMITTEXT, EM_SETSEL};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IDCANCEL, IDOK, SendMessageW, SetDlgItemTextW, SetWindowLongPtrW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::{Error, PCWSTR, Result as WinResult, w};

use crate::page_setup_dialog::parse_mm;

const ROWS: u16 = 580;
const COLUMNS: u16 = 581;
const STATUS: u16 = 582;
const WIDTH: u16 = 583;
const ACCEPT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const FAILED: isize = 3;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const MAX_FIELD_LENGTH: usize = 16;
// Keep the existing explicit table dialog's bounds on synchronous cell creation.
const MAX_AXIS: u16 = 256;
const MAX_CELLS: u32 = 4096;

#[derive(Debug)]
pub(crate) enum InsertTableDialogError {
    InvalidOwner,
    Windows(Error),
}

impl fmt::Display for InsertTableDialogError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str("표 만들기 대화상자를 열 수 없습니다.")
    }
}

impl std::error::Error for InsertTableDialogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidOwner => None,
            Self::Windows(error) => Some(error),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct InsertTableOptions {
    pub(crate) dimensions: TableDimensions,
    pub(crate) width: Option<PageLength>,
    /// 높이: the whole table's height when 임의 값 is chosen.
    pub(crate) height: Option<PageLength>,
    pub(crate) treat_as_char: bool,
}

/// Prompts for dimensions and optional width using this UI thread's owned modal.
pub(crate) fn insert_table_options(owner: HWND) -> Result<Option<InsertTableOptions>, InsertTableDialogError> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut process)) };
    if thread == 0 || thread != unsafe { GetCurrentThreadId() } || process != std::process::id() {
        return Err(InsertTableDialogError::InvalidOwner);
    }
    let state = DialogState::default();
    // 단위 표시: the width and height fields take the chosen unit.
    let _units = crate::hangul_dialog::LengthUnits::enter();
    let template = native_template();
    let instance = unsafe { GetModuleHandleW(None) }.map_err(InsertTableDialogError::Windows)?;
    // The aligned template and its state both live through the synchronous modal call.
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const DialogState) as isize),
        )
    };
    if let Some(error) = state.failure.into_inner() {
        return Err(InsertTableDialogError::Windows(error));
    }
    match result {
        result if result == ACCEPT as isize => state.accepted.get().map(Some)
            .ok_or_else(|| InsertTableDialogError::Windows(Error::from_hresult(E_UNEXPECTED))),
        result if result == CANCEL as isize => Ok(None),
        _ => Err(InsertTableDialogError::Windows(Error::from_thread())),
    }
}

#[derive(Default)]
struct DialogState {
    accepted: Cell<Option<InsertTableOptions>>,
    failure: RefCell<Option<Error>>,
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        let state = unsafe { &*(parameter.0 as *const DialogState) };
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        hd::fill_combo(window, WIDTH_MODE, &["단에 맞춤", "임의 값"], 0);
        hd::fill_combo(window, HEIGHT_MODE, &["자동", "임의 값"], 0);
        let _ = unsafe { SetDlgItemTextW(window, HEIGHT.into(), w!("22.6")) };
        if let Err(error) = initialize(window) {
            fail(window, state, error);
        }
        return 1;
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    // CBN_SELCHANGE on the width mode.
    if message == WM_COMMAND && word.0 as u16 == WIDTH_MODE && word.0 >> 16 == 1 {
        width_mode_changed(window);
        return 1;
    }
    if message == WM_COMMAND && word.0 as u16 == HEIGHT_MODE && word.0 >> 16 == 1 {
        height_mode_changed(window);
        return 1;
    }
    let command = (message == WM_COMMAND && word.0 >> 16 == 0).then_some(word.0 as u16);
    if command == Some(TABLE_LOOK) {
        if let Some(look) = crate::table_look_dialog::choose_table_look(window) {
            CHOSEN_LOOK.set(Some(look));
        }
        return 1;
    }
    if command == Some(CANCEL) || message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if command != Some(ACCEPT) {
        return 0;
    }
    let state = unsafe { (GetWindowLongPtrW(window, STATE) as *const DialogState).as_ref() };
    let Some(state) = state else { return 0 };
    if let Err(error) = accept(window, state) {
        fail(window, state, error);
    }
    1
}

fn initialize(window: HWND) -> WinResult<()> {
    CHOSEN_LOOK.set(None);
    for (id, initial) in [(ROWS, w!("5")), (COLUMNS, w!("5")), (WIDTH, w!(""))] {
        let field = unsafe { GetDlgItem(Some(window), id.into())? };
        unsafe {
            SendMessageW(field, EM_SETLIMITTEXT, Some(WPARAM(MAX_FIELD_LENGTH)), None);
            SetDlgItemTextW(window, id.into(), initial)?;
        }
    }
    Ok(())
}

fn accept(window: HWND, state: &DialogState) -> WinResult<()> {
    let width = read_field(window, WIDTH)?;
    let height = read_field(window, HEIGHT)?;
    let custom_height = hd::combo_selection(window, HEIGHT_MODE) == Some(1);
    let chosen = options(read_axis(window, ROWS)?, read_axis(window, COLUMNS)?, width.as_deref())
        .and_then(|result| with_height(result, custom_height.then_some(height.as_deref().unwrap_or(""))))
        .map(|result| InsertTableOptions { treat_as_char: is_checked(window, TREAT_AS_CHAR), ..result });
    match chosen {
        Ok(result) => {
            state.accepted.set(Some(result));
            unsafe { EndDialog(window, ACCEPT as isize) }
        }
        Err((id, message)) => unsafe {
            SetDlgItemTextW(window, STATUS.into(), message)?;
            let field = GetDlgItem(Some(window), id.into())?;
            let _ = SetFocus(Some(field));
            SendMessageW(field, EM_SETSEL, None, Some(LPARAM(-1)));
            Ok(())
        },
    }
}

fn read_axis(window: HWND, id: u16) -> WinResult<Option<u16>> {
    Ok(read_field(window, id)?.as_deref().and_then(parse_axis))
}

fn read_field(window: HWND, id: u16) -> WinResult<Option<String>> {
    let field = unsafe { GetDlgItem(Some(window), id.into())? };
    let length = unsafe { GetWindowTextLengthW(field) } as usize;
    if length > MAX_FIELD_LENGTH {
        return Ok(None);
    }
    let mut text = [0; MAX_FIELD_LENGTH + 1];
    let read = unsafe { GetWindowTextW(field, &mut text) } as usize;
    if read != length {
        return Ok(None);
    }
    Ok(String::from_utf16(&text[..read]).ok())
}

/// A typed width or height in 단위 표시's unit (millimetres until one is chosen).
fn dialog_length(text: &str) -> Option<PageLength> {
    if crate::phrases::shown_unit().is_none() {
        return parse_mm(text);
    }
    crate::phrases::parse_length(text, "mm").filter(|value| *value >= 0.0 && *value < f64::from(u32::MAX))
        .map(|value| PageLength(value.round() as u32))
}

/// A typed 높이: Hangul 2024 drops the part of a HWPUNIT a length in millimetres leaves (12-19:
/// 40.0 mm makes an 11338 table, 11338.58 units).
fn dialog_height(text: &str) -> Option<PageLength> {
    let units = if crate::phrases::shown_unit().is_none() {
        parse_mm(text)?;
        text.trim().parse::<f64>().ok()? * 7200.0 / 25.4
    } else {
        crate::phrases::parse_length(text, "mm")?
    };
    (units >= 0.0 && units < f64::from(u32::MAX)).then(|| PageLength((units + 1e-6).floor() as u32))
}

fn parse_axis(text: &str) -> Option<u16> {
    let text = text.trim();
    if !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok().filter(|count| (1..=MAX_AXIS).contains(count))
}

fn dimensions(rows: Option<u16>, columns: Option<u16>) -> Result<TableDimensions, (u16, PCWSTR)> {
    let rows = rows.ok_or((ROWS, w!("줄 수에 1~256 사이의 정수를 입력하세요.")))?;
    let columns = columns.ok_or((COLUMNS, w!("칸 수에 1~256 사이의 정수를 입력하세요.")))?;
    if u32::from(rows) * u32::from(columns) > MAX_CELLS {
        return Err((COLUMNS, w!("한 표에는 4,096칸까지 만들 수 있습니다. 줄 수나 칸 수를 줄여 주세요.")));
    }
    Ok(TableDimensions { rows, columns })
}

fn options(rows: Option<u16>, columns: Option<u16>, width: Option<&str>) -> Result<InsertTableOptions, (u16, PCWSTR)> {
    let dimensions = dimensions(rows, columns)?;
    let width = match width.map(str::trim) {
        Some("") => None,
        input => Some(input.and_then(dialog_length).filter(|width| width.0 > 0)
            .ok_or((WIDTH, w!("너비에 0보다 큰 길이를 입력하세요. 예 75.85")))?),
    };
    Ok(InsertTableOptions { dimensions, width, height: None, treat_as_char: false })
}

fn fail(window: HWND, state: &DialogState, error: Error) {
    *state.failure.borrow_mut() = Some(error);
    let _ = unsafe { EndDialog(window, FAILED) };
}

const WIDTH_MODE: u16 = 584;
const HEIGHT_MODE: u16 = 0x7480;
const HEIGHT: u16 = 0x7481;
const TREAT_AS_CHAR: u16 = 586;
const TABLE_LOOK: u16 = 0x7482;

thread_local! {
    /// The 표마당 look picked in the dialog, for the table 만들기 is about to make.
    static CHOSEN_LOOK: Cell<Option<crate::table_look_dialog::TableLook>> = const { Cell::new(None) };
}

/// The look picked with 표마당 in the dialog that just closed, once.
pub(crate) fn take_table_look() -> Option<crate::table_look_dialog::TableLook> {
    CHOSEN_LOOK.take()
}

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field, off};

/// Hangul 2024's 표 만들기 dialog (client pixels at 100%).
static LAYOUT: Layout = Layout { width: 438, height: 284, controls: &CONTROLS, decor: &[Decor::Frame([16, 10, 321, 262])] };

static CONTROLS: [Control; 24] = [
    c(ACCEPT, Kind::DefaultButton, [346, 11, 82, 28], "만들기(&D)"),
    c(CANCEL, Kind::Button, [346, 46, 82, 28], "취소"),
    c(TABLE_LOOK, Kind::Button, [346, 94, 82, 28], "표마당(&A)..."),
    off(0, Kind::Button, [346, 129, 82, 28], "표속성(&P)..."),
    c(0, Kind::Section, [32, 24, 290, 16], "줄/칸"),
    c(0, Kind::Label, [44, 46, 44, 23], "줄 개수"),
    field(ROWS, [89, 49, 64, 18], ""),
    c(ROWS + SPIN, Kind::Spin, [160, 45, 15, 25], ""),
    c(0, Kind::Label, [44, 77, 44, 23], "칸 개수"),
    field(COLUMNS, [89, 80, 64, 18], ""),
    c(COLUMNS + SPIN, Kind::Spin, [160, 76, 15, 25], ""),
    c(0, Kind::Section, [32, 111, 290, 16], "크기 지정"),
    c(0, Kind::Label, [44, 133, 24, 23], "너비"),
    c(WIDTH_MODE, Kind::Combo, [69, 133, 141, 23], ""),
    Control { enabled: false, ..field(WIDTH, [222, 136, 44, 18], "mm") },
    Control { enabled: false, ..c(WIDTH + SPIN, Kind::Spin, [295, 132, 15, 25], "") },
    c(0, Kind::Label, [44, 164, 24, 23], "높이"),
    c(HEIGHT_MODE, Kind::Combo, [69, 164, 141, 23], ""),
    Control { enabled: false, ..field(HEIGHT, [222, 167, 44, 18], "mm") },
    off(HEIGHT + SPIN, Kind::Spin, [295, 163, 15, 25], ""),
    c(0, Kind::Section, [32, 199, 290, 16], "기타"),
    c(TREAT_AS_CHAR, Kind::Check, [44, 218, 130, 20], "글자처럼 취급"),
    off(0, Kind::Check, [44, 242, 200, 20], "마우스 끌기로 만들기"),
    c(STATUS, Kind::Status, [180, 218, 150, 44], ""),
];

fn native_template() -> Vec<u32> {
    hd::template("표 만들기", &LAYOUT)
}


/// 높이: 자동 leaves the rows to their content; 임의 값 enables the millimetre field for the table.
fn height_mode_changed(window: HWND) {
    let custom = hd::combo_selection(window, HEIGHT_MODE) == Some(1);
    for id in [HEIGHT, HEIGHT + SPIN] {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), id.into()) } {
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, custom) };
        }
    }
}

fn is_checked(window: HWND, id: u16) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::BM_GETCHECK;
    unsafe { GetDlgItem(Some(window), id.into()) }
        .is_ok_and(|control| unsafe { SendMessageW(control, BM_GETCHECK, None, None) }.0 == 1)
}

/// Adds a 임의 값 높이 (millimetres) to the chosen options.
fn with_height(options: InsertTableOptions, height: Option<&str>) -> Result<InsertTableOptions, (u16, PCWSTR)> {
    let Some(text) = height else { return Ok(options) };
    let rows = u32::from(options.dimensions.rows);
    let height = dialog_height(text.trim()).filter(|height| height.0 >= rows * 283)
        .ok_or((HEIGHT, w!("높이는 줄마다 1mm 이상이 되도록 입력하세요.")))?;
    Ok(InsertTableOptions { height: Some(height), ..options })
}
/// 너비: 단에 맞춤 leaves the width to the editor's default; 임의 값 enables the millimetre field.
fn width_mode_changed(window: HWND) {
    let custom = hd::combo_selection(window, WIDTH_MODE) == Some(1);
    for id in [WIDTH, WIDTH + SPIN] {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), id.into()) } {
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, custom) };
        }
    }
    if !custom {
        let _ = unsafe { SetDlgItemTextW(window, WIDTH.into(), w!("")) };
    } else if read_field(window, WIDTH).ok().flatten().is_none_or(|text| text.trim().is_empty()) {
        let _ = unsafe { SetDlgItemTextW(window, WIDTH.into(), w!("148.0")) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn table_axes_and_total_are_bounded() {
        assert_eq!(parse_axis(" 2 "), Some(2));
        for invalid in ["", "0", "-1", "+1", "1.5", "한", "２", "257", "9999999999999999"] {
            assert_eq!(parse_axis(invalid), None, "{invalid:?}");
        }
        assert_eq!(dimensions(Some(1), Some(1)).unwrap(), TableDimensions { rows: 1, columns: 1 });
        assert_eq!(dimensions(parse_axis("256"), parse_axis("16")).unwrap(), TableDimensions { rows: 256, columns: 16 });
        assert_eq!(dimensions(parse_axis("256"), parse_axis("17")).unwrap_err().0, COLUMNS);
        assert_eq!(dimensions(parse_axis("257"), parse_axis("1")).unwrap_err().0, ROWS);
        assert_eq!(dimensions(parse_axis("1"), parse_axis("257")).unwrap_err().0, COLUMNS);
    }

    #[test]
    fn rejects_a_missing_owner() {
        assert!(matches!(insert_table_options(HWND::default()), Err(InsertTableDialogError::InvalidOwner)));
    }

    #[test]
    fn a_custom_height_needs_a_millimetre_per_row() {
        let base = options(Some(5), Some(5), Some("")).unwrap();
        assert_eq!(with_height(base, None).unwrap().height, None);
        let tall = with_height(base, Some(" 22.6 ")).unwrap().height.unwrap();
        assert_eq!(tall, PageLength(6_406));
        // Hangul 2024 (12-19): 40.0 mm → 11338, 50.0 mm → 14173 (the part of a unit dropped).
        assert_eq!(with_height(base, Some("40.0")).unwrap().height, Some(PageLength(11_338)));
        assert_eq!(with_height(base, Some("50")).unwrap().height, Some(PageLength(14_173)));
        for invalid in ["", "4.9", "높이", "-3"] {
            assert_eq!(with_height(base, Some(invalid)).unwrap_err().0, HEIGHT, "{invalid:?}");
        }
    }

    #[test]
    fn an_optional_width_uses_exact_hwp_units_and_rejects_invalid_values() {
        assert_eq!(options(Some(2), Some(2), Some(" ")).unwrap().width, None);
        assert_eq!(options(Some(2), Some(2), Some("75.851")).unwrap().width, Some(PageLength(21_501)));
        for invalid in [None, Some("0"), Some("-30"), Some("35.0002"), Some("너비")] {
            assert_eq!(options(Some(2), Some(2), invalid).unwrap_err().0, WIDTH);
        }
    }

}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod desktop_tests {
    use super::*;
    use std::ffi::c_void;
    use std::ptr::null;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::Input::KeyboardAndMouse::{IsWindowEnabled, VIRTUAL_KEY, VK_ESCAPE, VK_RETURN};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GW_ENABLEDPOPUP, GW_OWNER, GWLP_USERDATA, GetDlgItemTextW,
        GetWindow, IsDialogMessageW, KillTimer, MSG, PostQuitMessage, SetTimer, WINDOW_EX_STYLE,
        WM_KEYDOWN, WS_OVERLAPPEDWINDOW,
    };
    use windows::core::BOOL;

    #[test]
    #[ignore = "requires Windows permission to create an inactive test desktop"]
    fn owned_modal_accepts_only_valid_values_and_handles_native_cancel_keys() {
        on_test_desktop(|| {
            assert_eq!(fixture(Action::Key(VK_RETURN), check_defaults), Some(InsertTableOptions {
                dimensions: TableDimensions { rows: 2, columns: 2 }, width: None, height: None, treat_as_char: false,
            }));
            assert_eq!(fixture(Action::Key(VK_RETURN), correct_invalid_input), Some(InsertTableOptions {
                dimensions: TableDimensions { rows: 256, columns: 16 }, width: None, height: None, treat_as_char: false,
            }));
            assert_eq!(fixture(Action::Key(VK_RETURN), correct_invalid_width), Some(InsertTableOptions {
                dimensions: TableDimensions { rows: 2, columns: 2 }, width: Some(PageLength(21_501)), height: None, treat_as_char: false,
            }));
            assert_eq!(fixture(Action::Key(VK_ESCAPE), set_nine_rows), None);
            assert_eq!(fixture(Action::Cancel, set_nine_rows), None);
            assert_eq!(fixture(Action::Close, set_nine_rows), None);
        });
    }

    fn on_test_desktop(exercise: impl FnOnce() + Send + 'static) {
        windows::core::link!("user32.dll" "system" fn CreateDesktopW(name: PCWSTR, device: PCWSTR,
            mode: *const c_void, flags: u32, access: u32, attributes: *const c_void) -> HANDLE);
        windows::core::link!("user32.dll" "system" fn CloseDesktop(desktop: HANDLE) -> BOOL);
        // DESKTOP_READOBJECTS | CREATEWINDOW | CREATEMENU | WRITEOBJECTS.
        const DIALOG_ACCESS: u32 = 0x0087;
        let (address, result) = std::thread::spawn(move || {
            let name: Vec<_> = format!("Jueony-Table-Dialog-{}", std::process::id()).encode_utf16().chain([0]).collect();
            // CreateDesktop associates this thread with the test desktop without displaying it.
            let desktop = unsafe {
                CreateDesktopW(PCWSTR(name.as_ptr()), PCWSTR::null(), null(), 0, DIALOG_ACCESS, null())
            };
            assert!(!desktop.is_invalid(), "{}", Error::from_thread());
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(exercise));
            (desktop.0.addr(), result)
        }).join().unwrap();
        // The UI thread, including any Windows-owned helper windows, has exited.
        assert!(unsafe { CloseDesktop(HANDLE(address as *mut c_void)) }.as_bool(), "{}", Error::from_thread());
        result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    }

    #[derive(Clone, Copy)]
    enum Action {
        Key(VIRTUAL_KEY),
        Cancel,
        Close,
    }

    struct Driver {
        action: Action,
        prepare: fn(HWND) -> Result<(), String>,
        attempts: Cell<u16>,
        result: RefCell<Option<Result<(), String>>>,
    }

    fn fixture(action: Action, prepare: fn(HWND) -> Result<(), String>) -> Option<InsertTableOptions> {
        let driver = Driver { action, prepare, attempts: Cell::new(0), result: RefCell::new(None) };
        let owner = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Table sizing fixture"), WS_OVERLAPPEDWINDOW,
                0, 0, 320, 180, None, None, Some(HINSTANCE(GetModuleHandleW(None).unwrap().0)), None,
            ).unwrap()
        };
        let result = unsafe {
            SetWindowLongPtrW(owner, GWLP_USERDATA, (&raw const driver) as isize);
            assert_ne!(SetTimer(Some(owner), 1, 25, Some(drive)), 0);
            let result = insert_table_options(owner);
            let _ = KillTimer(Some(owner), 1);
            let enabled = IsWindowEnabled(owner).as_bool();
            DestroyWindow(owner).unwrap();
            assert!(enabled);
            result
        };
        driver.result.into_inner().expect("the modal fixture ran").unwrap();
        result.unwrap()
    }

    unsafe extern "system" fn drive(owner: HWND, _message: u32, timer: usize, _tick: u32) {
        let driver = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const Driver).as_ref() };
        let Some(driver) = driver else { return };
        let dialog = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|&dialog| {
            dialog != owner && unsafe { GetWindow(dialog, GW_OWNER) }.ok() == Some(owner)
        });
        driver.attempts.set(driver.attempts.get() + 1);
        if driver.attempts.get() >= 120 {
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                *driver.result.borrow_mut() = Some(Err("owned modal fixture timed out".into()));
                if let Some(dialog) = dialog {
                    SendMessageW(dialog, WM_CLOSE, None, None);
                } else {
                    PostQuitMessage(1);
                }
            }
            return;
        }
        let Some(dialog) = dialog else { return };
        if driver.result.borrow().is_some() {
            return;
        }
        let result = if unsafe { IsWindowEnabled(owner) }.as_bool() {
            Err("the modal did not disable its owner".into())
        } else {
            (driver.prepare)(dialog).and_then(|()| match driver.action {
                Action::Key(key) => press(dialog, key),
                Action::Cancel => {
                    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(CANCEL.into())), None) };
                    Ok(())
                }
                Action::Close => {
                    unsafe { SendMessageW(dialog, WM_CLOSE, None, None) };
                    Ok(())
                }
            })
        };
        if result.is_err() {
            unsafe { SendMessageW(dialog, WM_CLOSE, None, None) };
        }
        *driver.result.borrow_mut() = Some(result);
    }

    fn check_defaults(dialog: HWND) -> Result<(), String> {
        let counts = [ROWS, COLUMNS].map(|id| read_axis(dialog, id).ok().flatten());
        (counts == [Some(2), Some(2)]).then_some(()).ok_or_else(|| format!("unexpected initial values {counts:?}"))
    }

    fn correct_invalid_input(dialog: HWND) -> Result<(), String> {
        set_value(dialog, ROWS, w!("-1"))?;
        press(dialog, VK_RETURN)?;
        if !status_text(dialog).contains("줄 수") {
            return Err("invalid row count did not report a row error".into());
        }
        set_value(dialog, ROWS, w!("256"))?;
        set_value(dialog, COLUMNS, w!("17"))?;
        press(dialog, VK_RETURN)?;
        if !status_text(dialog).contains("4,096") {
            return Err("the invalid cell product did not report the cap".into());
        }
        set_value(dialog, COLUMNS, w!("16"))
    }

    fn set_nine_rows(dialog: HWND) -> Result<(), String> {
        set_value(dialog, ROWS, w!("9"))
    }

    fn correct_invalid_width(dialog: HWND) -> Result<(), String> {
        set_value(dialog, WIDTH, w!("0"))?;
        press(dialog, VK_RETURN)?;
        if !status_text(dialog).contains("너비") {
            return Err("the invalid width did not report a width error".into());
        }
        set_value(dialog, WIDTH, w!("75.851"))
    }

    fn set_value(dialog: HWND, id: u16, value: PCWSTR) -> Result<(), String> {
        unsafe { SetDlgItemTextW(dialog, id.into(), value) }.map_err(|error| error.to_string())
    }

    fn status_text(dialog: HWND) -> String {
        let mut text = [0; 128];
        let size = unsafe { GetDlgItemTextW(dialog, STATUS.into(), &mut text) } as usize;
        String::from_utf16_lossy(&text[..size])
    }

    fn press(dialog: HWND, key: VIRTUAL_KEY) -> Result<(), String> {
        let field = unsafe { GetDlgItem(Some(dialog), ROWS.into()) }.map_err(|error| error.to_string())?;
        let message = MSG { hwnd: field, message: WM_KEYDOWN, wParam: WPARAM(key.0.into()), ..Default::default() };
        unsafe { IsDialogMessageW(dialog, &message) }.as_bool().then_some(())
            .ok_or_else(|| format!("dialog manager rejected virtual key {}", key.0))
    }
}
