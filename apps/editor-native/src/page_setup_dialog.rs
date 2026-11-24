use std::cell::{Cell, RefCell};
use std::fmt;

use jueony_editor_native::{PageLength, PageMargins, PageOrientation, SectionPageSetup};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, EM_SETLIMITTEXT, EM_SETSEL};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BS_AUTORADIOBUTTON, BS_DEFPUSHBUTTON, DLGTEMPLATE, DS_CENTER, DS_MODALFRAME,
    DS_SETFONT, DialogBoxIndirectParamW, ES_AUTOHSCROLL, EndDialog, GetDlgItem, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IDCANCEL, IDOK, SendMessageW,
    SetDlgItemTextW, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
    WS_BORDER, WS_CAPTION, WS_CHILD, WS_GROUP, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{Error, PCWSTR, Result as WinResult};

const PORTRAIT: u16 = 560;
const LANDSCAPE: u16 = 561;
const PAPER_SHORT: u16 = 562;
const PAPER_LONG: u16 = 563;
const LEFT: u16 = 564;
const RIGHT: u16 = 565;
const TOP: u16 = 566;
const BOTTOM: u16 = 567;
const HEADER: u16 = 568;
const FOOTER: u16 = 569;
const GUTTER: u16 = 570;
const STATUS: u16 = 571;
const APPLY: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const FAILED: isize = 3;
const MAX_FIELD_UNITS: usize = 24;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

const FIELDS: [(u16, &str); 9] = [
    (PAPER_SHORT, "용지의 짧은 변"), (PAPER_LONG, "용지의 긴 변"),
    (LEFT, "왼쪽 여백"), (RIGHT, "오른쪽 여백"), (TOP, "위쪽 여백"), (BOTTOM, "아래쪽 여백"),
    (HEADER, "머리말 여백"), (FOOTER, "꼬리말 여백"), (GUTTER, "제본 여백"),
];

#[derive(Debug)]
pub(crate) enum PageSetupDialogError {
    InvalidOwner,
    Windows(Error),
}

impl fmt::Display for PageSetupDialogError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str("용지 설정 대화상자를 열 수 없습니다.")
    }
}

impl std::error::Error for PageSetupDialogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidOwner => None,
            Self::Windows(error) => Some(error),
        }
    }
}

/// Returns a candidate page setup on Apply or `None` on Cancel.
pub(crate) fn edit_page_setup(
    owner: HWND, initial: SectionPageSetup,
) -> Result<Option<SectionPageSetup>, PageSetupDialogError> {
    edit_page_setup_with_title(owner, initial, "용지 설정")
}

pub(crate) fn edit_page_setup_with_title(
    owner: HWND, initial: SectionPageSetup, title: &str,
) -> Result<Option<SectionPageSetup>, PageSetupDialogError> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut process)) };
    if thread == 0 || thread != unsafe { GetCurrentThreadId() } || process != std::process::id() {
        return Err(PageSetupDialogError::InvalidOwner);
    }
    let state = DialogState {
        initial,
        applied: Cell::new(None),
        failure: RefCell::new(None),
    };
    let instance = unsafe { GetModuleHandleW(None) }.map_err(PageSetupDialogError::Windows)?;
    let template = native_template(title);
    // Both the aligned template and the state live through the synchronous modal loop.
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const DialogState) as isize),
        )
    };
    if let Some(error) = state.failure.into_inner() {
        return Err(PageSetupDialogError::Windows(error));
    }
    match result {
        result if result == APPLY as isize => Ok(state.applied.get()),
        result if result == CANCEL as isize => Ok(None),
        _ => Err(PageSetupDialogError::Windows(Error::from_thread())),
    }
}

#[cfg(test)]
pub(crate) unsafe extern "system" fn apply_landscape_in_test(
    owner: HWND, _message: u32, timer: usize, _tick: u32,
) {
    use windows::Win32::UI::WindowsAndMessaging::{GW_ENABLEDPOPUP, GetWindow, KillTimer, PostQuitMessage};
    use windows::core::w;

    thread_local! { static ATTEMPTS: Cell<u32> = const { Cell::new(0) }; }
    let popup = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|&dialog| dialog != owner);
    let Some(dialog) = popup.filter(|&dialog| unsafe { GetDlgItem(Some(dialog), LANDSCAPE.into()) }.is_ok()) else {
        let attempts = ATTEMPTS.with(|n| { let count = n.get() + 1; n.set(count); count });
        if attempts >= 160 {
            let _ = unsafe { KillTimer(Some(owner), timer) };
            if let Some(popup) = popup {
                unsafe { SendMessageW(popup, WM_CLOSE, None, None) };
            } else {
                unsafe { PostQuitMessage(1) };
            }
        }
        return;
    };
    let _ = unsafe { KillTimer(Some(owner), timer) };
    unsafe {
        let _ = CheckRadioButton(dialog, PORTRAIT.into(), LANDSCAPE.into(), LANDSCAPE.into());
        let _ = SetDlgItemTextW(dialog, LEFT.into(), w!("25.4"));
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(APPLY.into())), Some(LPARAM(0)));
        let state = GetWindowLongPtrW(dialog, STATE) as *const DialogState;
        if state.as_ref().is_some_and(|state| state.applied.get().is_none()) {
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(CANCEL.into())), Some(LPARAM(0)));
        }
    }
}

struct DialogState {
    initial: SectionPageSetup,
    applied: Cell<Option<SectionPageSetup>>,
    failure: RefCell<Option<Error>>,
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        let state = unsafe { &*(parameter.0 as *const DialogState) };
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        if let Err(error) = initialize(window, state.initial) {
            fail(window, state, error);
        }
        return 1;
    }
    let id = word.0 as u16;
    if message == WM_CLOSE || message == WM_COMMAND && id == CANCEL {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message != WM_COMMAND || id != APPLY || word.0 >> 16 != 0 {
        return 0;
    }
    let pointer = unsafe { GetWindowLongPtrW(window, STATE) } as *const DialogState;
    let Some(state) = (unsafe { pointer.as_ref() }) else { return 0 };
    let result = match read_setup(window, state.initial) {
        Ok(candidate) => {
            state.applied.set(Some(candidate));
            unsafe { EndDialog(window, APPLY as isize) }
        }
        Err(InputError::Field { id, message }) => show_input_error(window, id, &message),
        Err(InputError::Native(error)) => Err(error),
    };
    if let Err(error) = result {
        fail(window, state, error);
    }
    1
}

fn initialize(window: HWND, setup: SectionPageSetup) -> WinResult<()> {
    let orientation = match setup.orientation {
        PageOrientation::Portrait => PORTRAIT,
        PageOrientation::Landscape => LANDSCAPE,
    };
    unsafe { CheckRadioButton(window, i32::from(PORTRAIT), i32::from(LANDSCAPE), i32::from(orientation))? };
    let margins = setup.margins;
    let lengths = [
        setup.paper_width, setup.paper_height, margins.left, margins.right, margins.top,
        margins.bottom, margins.header, margins.footer, margins.gutter,
    ];
    for ((id, _), length) in FIELDS.into_iter().zip(lengths) {
        let edit = control(window, id)?;
        unsafe { SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(MAX_FIELD_UNITS)), None) };
        set_text(window, id, &format_mm(length))?;
    }
    Ok(())
}

enum InputError {
    Field { id: u16, message: String },
    Native(Error),
}

impl From<Error> for InputError {
    fn from(error: Error) -> Self {
        Self::Native(error)
    }
}

fn read_setup(window: HWND, initial: SectionPageSetup) -> Result<SectionPageSetup, InputError> {
    let mut lengths = [PageLength(0); FIELDS.len()];
    for (value, (id, label)) in lengths.iter_mut().zip(FIELDS) {
        *value = read_number(window, id)?.ok_or_else(|| InputError::Field {
            id, message: format!("{label}에 0 이상의 수를 입력하세요. 소수점 아래는 세 자리까지 입력할 수 있습니다."),
        })?;
    }
    let [paper_width, paper_height, left, right, top, bottom, header, footer, gutter] = lengths;
    let portrait = checked(window, PORTRAIT)?;
    let landscape = checked(window, LANDSCAPE)?;
    let orientation = match (portrait, landscape) {
        (true, false) => PageOrientation::Portrait,
        (false, true) => PageOrientation::Landscape,
        _ => return Err(InputError::Field { id: PORTRAIT, message: "용지 방향을 선택하세요.".to_owned() }),
    };
    let candidate = SectionPageSetup { paper_width, paper_height, orientation,
        margins: PageMargins { left, right, top, bottom, header, footer, gutter } };
    if candidate != initial {
        if let Some((id, message)) = geometry_error(candidate) {
            return Err(InputError::Field { id, message: message.to_owned() });
        }
    }
    Ok(candidate)
}

fn geometry_error(setup: SectionPageSetup) -> Option<(u16, &'static str)> {
    let PageLength(short) = setup.paper_width;
    let PageLength(long) = setup.paper_height;
    if short == 0 || short > i32::MAX as u32 {
        return Some((PAPER_SHORT, "용지의 짧은 변에 지원하는 양의 치수를 입력하세요."));
    }
    if long == 0 || long > i32::MAX as u32 {
        return Some((PAPER_LONG, "용지의 긴 변에 지원하는 양의 치수를 입력하세요."));
    }
    if short > long {
        return Some((PAPER_SHORT, "짧은 변은 긴 변보다 클 수 없습니다. 가로 용지는 방향에서 선택하세요."));
    }
    let (width, height) = match setup.orientation {
        PageOrientation::Portrait => (short, long),
        PageOrientation::Landscape => (long, short),
    };
    let margins = setup.margins;
    let horizontal = u64::from(margins.left.0) + u64::from(margins.right.0) + u64::from(margins.gutter.0);
    if horizontal >= u64::from(width) {
        return Some((LEFT, "왼쪽·오른쪽·제본 여백을 줄여 본문 너비를 확보하세요."));
    }
    let vertical = u64::from(margins.top.0) + u64::from(margins.bottom.0)
        + u64::from(margins.header.0) + u64::from(margins.footer.0);
    (vertical >= u64::from(height)).then_some((TOP, "위쪽·아래쪽·머리말·꼬리말 여백을 줄여 본문 높이를 확보하세요."))
}

fn checked(window: HWND, id: u16) -> WinResult<bool> {
    let radio = control(window, id)?;
    Ok(unsafe { SendMessageW(radio, BM_GETCHECK, None, None) }.0 == BST_CHECKED.0 as isize)
}

fn read_number(window: HWND, id: u16) -> WinResult<Option<PageLength>> {
    let edit = control(window, id)?;
    let length = unsafe { GetWindowTextLengthW(edit) } as usize;
    if length == 0 || length > MAX_FIELD_UNITS {
        return Ok(None);
    }
    let mut buffer = [0; MAX_FIELD_UNITS + 1];
    let read = unsafe { GetWindowTextW(edit, &mut buffer) } as usize;
    if read != length {
        return Ok(None);
    }
    Ok(String::from_utf16(&buffer[..length]).ok().and_then(|text| parse_mm(&text)))
}

// One HWP unit is 127/36 thousandths of a millimetre. Three decimals retain every unit.
pub(crate) fn format_mm(PageLength(units): PageLength) -> String {
    let thousandths = (u64::from(units) * 127 + 18) / 36;
    format!("{}.{:03}", thousandths / 1000, thousandths % 1000)
}

pub(crate) fn parse_mm(text: &str) -> Option<PageLength> {
    let text = text.trim();
    let (whole, fraction) = text.split_once('.').map_or((text, None), |(whole, fraction)| (whole, Some(fraction)));
    if whole.is_empty() || !whole.bytes().all(|unit| unit.is_ascii_digit()) {
        return None;
    }
    let whole = whole.parse::<u64>().ok()?.checked_mul(1000)?;
    let fractional = match fraction {
        None => 0,
        Some(fraction) if (1..=3).contains(&fraction.len()) && fraction.bytes().all(|unit| unit.is_ascii_digit()) => {
            let scale = 10_u64.pow(3 - fraction.len() as u32);
            fraction.parse::<u64>().ok()? * scale
        }
        Some(_) => return None,
    };
    let thousandths = whole.checked_add(fractional)?;
    let units = thousandths.checked_mul(36)?.checked_add(63)? / 127;
    u32::try_from(units).ok().map(PageLength)
}

fn show_input_error(window: HWND, id: u16, message: &str) -> WinResult<()> {
    set_text(window, STATUS, message)?;
    let field = control(window, id)?;
    let _ = unsafe { SetFocus(Some(field)) };
    if FIELDS.iter().any(|(field, _)| *field == id) {
        unsafe { SendMessageW(field, EM_SETSEL, None, Some(LPARAM(-1))) };
    }
    Ok(())
}

fn fail(window: HWND, state: &DialogState, error: Error) {
    *state.failure.borrow_mut() = Some(error);
    let _ = unsafe { EndDialog(window, FAILED) };
}

fn control(window: HWND, id: u16) -> WinResult<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }
}

fn set_text(window: HWND, id: u16, text: &str) -> WinResult<()> {
    let terminated: Vec<_> = text.encode_utf16().chain([0]).collect();
    unsafe { SetDlgItemTextW(window, i32::from(id), PCWSTR(terminated.as_ptr())) }
}

fn native_template(title: &str) -> Vec<u32> {
    const STATIC: u16 = 0x0082;
    const EDIT: u16 = 0x0081;
    const BUTTON: u16 = 0x0080;
    const LABEL: u16 = u16::MAX;
    const TAB: u32 = WS_TABSTOP.0;
    const NUMBER: u32 = TAB | WS_BORDER.0 | ES_AUTOHSCROLL as u32;
    const RADIO: u32 = BS_AUTORADIOBUTTON as u32;
    let controls = [
        (LABEL, STATIC, [12, 12, 58, 11], 0, "용지 방향"),
        (PORTRAIT, BUTTON, [75, 10, 62, 14], RADIO | WS_GROUP.0 | TAB, "세로"),
        (LANDSCAPE, BUTTON, [143, 10, 62, 14], RADIO, "가로"),
        (LABEL, STATIC, [12, 33, 330, 11], WS_GROUP.0, "용지 규격 (mm)"),
        (LABEL, STATIC, [12, 50, 85, 11], 0, "짧은 변"),
        (PAPER_SHORT, EDIT, [103, 48, 66, 14], NUMBER, ""),
        (LABEL, STATIC, [183, 50, 85, 11], 0, "긴 변"),
        (PAPER_LONG, EDIT, [274, 48, 66, 14], NUMBER, ""),
        (LABEL, STATIC, [12, 72, 330, 11], 0, "여백 (mm)"),
        (LABEL, STATIC, [12, 90, 85, 11], 0, "왼쪽"),
        (LEFT, EDIT, [103, 88, 66, 14], NUMBER, ""),
        (LABEL, STATIC, [183, 90, 85, 11], 0, "오른쪽"),
        (RIGHT, EDIT, [274, 88, 66, 14], NUMBER, ""),
        (LABEL, STATIC, [12, 110, 85, 11], 0, "위쪽"),
        (TOP, EDIT, [103, 108, 66, 14], NUMBER, ""),
        (LABEL, STATIC, [183, 110, 85, 11], 0, "아래쪽"),
        (BOTTOM, EDIT, [274, 108, 66, 14], NUMBER, ""),
        (LABEL, STATIC, [12, 130, 85, 11], 0, "머리말"),
        (HEADER, EDIT, [103, 128, 66, 14], NUMBER, ""),
        (LABEL, STATIC, [183, 130, 85, 11], 0, "꼬리말"),
        (FOOTER, EDIT, [274, 128, 66, 14], NUMBER, ""),
        (LABEL, STATIC, [12, 150, 85, 11], 0, "제본"),
        (GUTTER, EDIT, [103, 148, 66, 14], NUMBER, ""),
        (STATUS, STATIC, [12, 171, 328, 22], 0, ""),
        (APPLY, BUTTON, [194, 199, 68, 17], TAB | BS_DEFPUSHBUTTON as u32, "적용"),
        (CANCEL, BUTTON, [272, 199, 68, 17], TAB, "취소"),
    ];
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, controls.len() as u16, 0, 0, 352, 227, 0, 0];
    units.extend(title.encode_utf16().chain([0, 9]));
    units.extend("Segoe UI".encode_utf16().chain([0]));
    for (id, class, bounds, style, text) in controls {
        if units.len() % 2 != 0 {
            units.push(0);
        }
        let style = style | (WS_CHILD | WS_VISIBLE).0;
        units.extend([style as u16, (style >> 16) as u16, 0, 0]);
        units.extend(bounds);
        units.extend([id, 0xffff, class]);
        units.extend(text.encode_utf16().chain([0, 0]));
    }
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GW_ENABLEDPOPUP, GWLP_USERDATA, GetDlgItemTextW, GetWindow,
        KillTimer, PostQuitMessage, SetTimer, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
    };
    use windows::core::w;

    const ORIGINAL: SectionPageSetup = SectionPageSetup {
        paper_width: PageLength(59_528),
        paper_height: PageLength(84_186),
        orientation: PageOrientation::Portrait,
        margins: PageMargins {
            left: PageLength(5_677), right: PageLength(5_651), top: PageLength(4_783), bottom: PageLength(4_735),
            header: PageLength(1_221), footer: PageLength(1_198), gutter: PageLength(17),
        },
    };

    #[test]
    fn three_millimetre_decimals_round_trip_exact_units() {
        // Every residue modulo 36 is included in each range, including at both integer limits.
        for base in [0, 17_001, 59_500, 84_180, i32::MAX as u32 - 36, u32::MAX - 36] {
            for offset in 0..=36 {
                let length = PageLength(base + offset);
                assert_eq!(parse_mm(&format_mm(length)), Some(length), "{length:?}");
            }
        }
        assert_eq!(parse_mm(" 25.4 "), Some(PageLength(7_200)));
        assert_eq!(parse_mm("210"), Some(ORIGINAL.paper_width));
        assert_eq!(parse_mm("0.001"), Some(PageLength(0)));
        assert_eq!(parse_mm("0.002"), Some(PageLength(1)));
        for bad in ["", "-1", "+5", "1e2", "1,000", "1.", ".4", "1.0001", "１.００１", "18446744073709551615"] {
            assert_eq!(parse_mm(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn geometry_checks_effective_axes_without_overflow() {
        let wide_margins = SectionPageSetup {
            margins: PageMargins { left: PageLength(65_000), ..ORIGINAL.margins },
            ..ORIGINAL
        };
        assert_eq!(geometry_error(wide_margins).unwrap().0, LEFT);
        assert!(geometry_error(SectionPageSetup { orientation: PageOrientation::Landscape, ..wide_margins }).is_none());
        let tall_margins = SectionPageSetup {
            margins: PageMargins { header: PageLength(60_000), ..ORIGINAL.margins },
            ..ORIGINAL
        };
        assert!(geometry_error(tall_margins).is_none());
        assert_eq!(geometry_error(SectionPageSetup { orientation: PageOrientation::Landscape, ..tall_margins }).unwrap().0, TOP);
        let overflow = SectionPageSetup {
            margins: PageMargins { left: PageLength(u32::MAX), right: PageLength(u32::MAX), ..ORIGINAL.margins },
            ..ORIGINAL
        };
        assert_eq!(geometry_error(overflow).unwrap().0, LEFT);
        assert_eq!(geometry_error(SectionPageSetup { paper_width: PageLength(0), ..ORIGINAL }).unwrap().0, PAPER_SHORT);
        assert_eq!(geometry_error(SectionPageSetup { paper_width: PageLength(90_000), ..ORIGINAL }).unwrap().0, PAPER_SHORT);
    }

    #[test]
    fn rejects_a_missing_owner() {
        assert!(matches!(edit_page_setup(HWND::default(), ORIGINAL), Err(PageSetupDialogError::InvalidOwner)));
    }

    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn native_setup_validates_then_applies_or_cancels_without_mutating_the_input() {
        let untouched = run_fixture(ORIGINAL, APPLY, |dialog| verify_initial(dialog, ORIGINAL));
        assert_eq!(untouched, Some(ORIGINAL));
        let cancelled = run_fixture(ORIGINAL, CANCEL, |dialog| {
            choose_landscape(dialog)?;
            set_value(dialog, PAPER_SHORT, "bad number")
        });
        assert_eq!(cancelled, None);
        let changed = run_fixture(ORIGINAL, APPLY, edit_fixture).unwrap();
        assert_eq!(changed, SectionPageSetup {
            paper_width: PageLength(57_600),
            orientation: PageOrientation::Landscape,
            margins: PageMargins { left: PageLength(7_200), ..ORIGINAL.margins },
            ..ORIGINAL
        });
    }

    struct Driver {
        close_with: u16,
        exercise: fn(HWND) -> Result<(), String>,
        attempts: Cell<u32>,
        result: RefCell<Option<Result<(), String>>>,
    }

    struct Owner<'a> {
        hwnd: HWND,
        _driver: &'a Driver,
    }

    impl<'a> Owner<'a> {
        fn open(driver: &'a Driver) -> WinResult<Self> {
            let instance = unsafe { GetModuleHandleW(None)? };
            let hwnd = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Page setup fixture owner"),
                    WS_OVERLAPPEDWINDOW, 20, 20, 430, 310, None, None, Some(HINSTANCE(instance.0)), None,
                )?
            };
            let owner = Self { hwnd, _driver: driver };
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, driver as *const Driver as isize) };
            if unsafe { SetTimer(Some(hwnd), 1, 30, Some(drive)) } == 0 {
                return Err(Error::from_thread());
            }
            Ok(owner)
        }
    }

    impl Drop for Owner<'_> {
        fn drop(&mut self) {
            let _ = unsafe { KillTimer(Some(self.hwnd), 1) };
            let _ = unsafe { DestroyWindow(self.hwnd) };
        }
    }

    fn run_fixture(
        initial: SectionPageSetup, close_with: u16, exercise: fn(HWND) -> Result<(), String>,
    ) -> Option<SectionPageSetup> {
        let driver = Driver {
            close_with, exercise, attempts: Cell::new(0), result: RefCell::new(None),
        };
        let owner = Owner::open(&driver).unwrap();
        let outcome = edit_page_setup(owner.hwnd, initial).unwrap();
        driver.result.borrow_mut().take().expect("run native page setup fixture").unwrap();
        assert!(unsafe { IsWindowEnabled(owner.hwnd) }.as_bool());
        outcome
    }

    unsafe extern "system" fn drive(owner: HWND, _message: u32, timer: usize, _tick: u32) {
        let driver = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const Driver).as_ref() };
        let Some(driver) = driver else { return };
        if let Some(dialog) = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|&popup| popup != owner) {
            let _ = unsafe { KillTimer(Some(owner), timer) };
            let result = if unsafe { IsWindowEnabled(owner) }.as_bool() {
                Err("the page setup did not disable its owner".to_owned())
            } else {
                (driver.exercise)(dialog)
            };
            let command = if result.is_ok() { driver.close_with } else { CANCEL };
            *driver.result.borrow_mut() = Some(result);
            command_window(dialog, command);
            if command == APPLY {
                // A failed validation must not leave the smoke's modal waiting for a person.
                let pointer = unsafe { GetWindowLongPtrW(dialog, STATE) } as *const DialogState;
                if unsafe { pointer.as_ref() }.is_some_and(|state| state.applied.get().is_none()) {
                    *driver.result.borrow_mut() = Some(Err("final Apply was rejected".to_owned()));
                    command_window(dialog, CANCEL);
                }
            }
        } else if driver.attempts.get() >= 40 {
            let _ = unsafe { KillTimer(Some(owner), timer) };
            *driver.result.borrow_mut() = Some(Err("the page setup did not open".to_owned()));
            unsafe { PostQuitMessage(1) };
        } else {
            driver.attempts.set(driver.attempts.get() + 1);
        }
    }

    fn verify_initial(dialog: HWND, expected: SectionPageSetup) -> Result<(), String> {
        match read_setup(dialog, expected) {
            Ok(setup) if setup == expected => Ok(()),
            _ => Err("initial form lost an exact HWP value or orientation".to_owned()),
        }
    }

    fn edit_fixture(dialog: HWND) -> Result<(), String> {
        verify_initial(dialog, ORIGINAL)?;
        set_value(dialog, PAPER_SHORT, "not numeric")?;
        command_window(dialog, APPLY);
        status_contains(dialog, "소수점 아래")?;
        set_value(dialog, PAPER_SHORT, "0")?;
        command_window(dialog, APPLY);
        status_contains(dialog, "양의 치수")?;
        set_value(dialog, PAPER_SHORT, "203.200")?;
        choose_landscape(dialog)?;
        set_value(dialog, LEFT, "999")?;
        command_window(dialog, APPLY);
        status_contains(dialog, "본문 너비")?;
        set_value(dialog, LEFT, "25.4")
    }

    fn choose_landscape(dialog: HWND) -> Result<(), String> {
        unsafe { CheckRadioButton(dialog, i32::from(PORTRAIT), i32::from(LANDSCAPE), i32::from(LANDSCAPE)) }
            .map_err(|error| error.to_string())
    }

    fn command_window(dialog: HWND, id: u16) {
        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(usize::from(id))), None) };
    }

    fn set_value(dialog: HWND, id: u16, value: &str) -> Result<(), String> {
        set_text(dialog, id, value).map_err(|error| error.to_string())
    }

    fn status_contains(dialog: HWND, required: &str) -> Result<(), String> {
        let mut text = [0_u16; 256];
        let length = unsafe { GetDlgItemTextW(dialog, i32::from(STATUS), &mut text) } as usize;
        let status = String::from_utf16_lossy(&text[..length]);
        status.contains(required).then_some(()).ok_or_else(|| format!("expected {required:?}; got {status:?}"))
    }
}
