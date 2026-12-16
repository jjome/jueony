use std::cell::{Cell, RefCell};
use std::fmt;

use jueony_editor_native::{PageBinding, PageLength, PageMargins, PageOrientation, SectionPageSetup};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, EM_SETLIMITTEXT, EM_SETSEL};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IDCANCEL, IDOK, SendMessageW,
    SetDlgItemTextW, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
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
    edit_page_setup_with_title(owner, initial, "편집 용지")
}

pub(crate) fn edit_page_setup_with_title(
    owner: HWND, initial: SectionPageSetup, title: &str,
) -> Result<Option<SectionPageSetup>, PageSetupDialogError> {
    Ok(run(owner, initial, title, None, None)?.map(|(setup, _, _, _)| setup))
}

/// 편집 용지 with 제본 open to choice: returns the page setup, the chosen 제본 and whether
/// 현재 설정 값을 새 문서에 적용 was ticked.
/// `grid` is the section's 줄 격자 and 글자 격자 pitches (HWPUNIT, 0 off) where they can be changed;
/// the chosen pitches come back last.
pub(crate) fn edit_page_setup_with_binding(
    owner: HWND, initial: SectionPageSetup, binding: PageBinding, grid: Option<(i16, i16)>,
) -> Result<Option<(SectionPageSetup, PageBinding, bool, Option<(i16, i16)>)>, PageSetupDialogError> {
    Ok(run(owner, initial, "편집 용지", Some(binding), grid)?
        .map(|(setup, chosen, new_document, grid)| (setup, chosen.unwrap_or(binding), new_document, grid)))
}

fn run(
    owner: HWND, initial: SectionPageSetup, title: &str, binding: Option<PageBinding>, grid: Option<(i16, i16)>,
) -> Result<Option<(SectionPageSetup, Option<PageBinding>, bool, Option<(i16, i16)>)>, PageSetupDialogError> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut process)) };
    if thread == 0 || thread != unsafe { GetCurrentThreadId() } || process != std::process::id() {
        return Err(PageSetupDialogError::InvalidOwner);
    }
    let state = DialogState {
        initial,
        binding: Cell::new(binding),
        new_document: Cell::new(false),
        applied: Cell::new(None),
        failure: RefCell::new(None),
        tab: Cell::new(0),
        grid: Cell::new(grid),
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
        result if result == APPLY as isize => Ok(state.applied.get().map(|setup| (setup, state.binding.get(), state.new_document.get(), state.grid.get()))),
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
    /// The chosen 제본; `None` where the caller keeps it fixed at 한쪽.
    binding: Cell<Option<PageBinding>>,
    /// 현재 설정 값을 새 문서에 적용, read when 설정 is pressed.
    new_document: Cell<bool>,
    applied: Cell<Option<SectionPageSetup>>,
    failure: RefCell<Option<Error>>,
    /// The shown tab: 0 기본, 1 줄 격자.
    tab: Cell<usize>,
    /// 줄 격자 and 글자 격자 pitches (HWPUNIT, 0 off); `None` where they cannot be changed.
    grid: Cell<Option<(i16, i16)>>,
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        let state = unsafe { &*(parameter.0 as *const DialogState) };
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        initialize_hangul(window, state.initial);
        show_binding(window, state.binding.get());
        show_grid(window, state.grid.get());
        if let Err(error) = initialize(window, state.initial) {
            fail(window, state, error);
        }
        return 1;
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == 0x0201 {
        // WM_LBUTTONDOWN on the tab strip switches pages.
        let (x, y) = ((parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32);
        let state = unsafe { (GetWindowLongPtrW(window, STATE) as *const DialogState).as_ref() };
        if let (Some(tab), Some(state)) = (hd::tab_at(window, x, y), state) {
            if tab != state.tab.get() {
                state.tab.set(tab);
                show_tab(window, tab);
            }
        }
        return 1;
    }
    if message == WM_COMMAND && hangul_command(window, word) {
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
    if state.grid.get().is_some() {
        match read_grid(window) {
            Some(grid) => state.grid.set(Some(grid)),
            None => {
                use windows::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MessageBoxW};
                unsafe { MessageBoxW(Some(window), windows::core::w!("격자 간격에 1~300 pt 사이의 수를 입력하세요."), windows::core::w!("편집 용지"), MB_ICONWARNING) };
                return 1;
            }
        }
    }
    let result = match read_setup(window, state.initial) {
        Ok(candidate) => {
            let ticked = control(window, NEW_DOCUMENT)
                .is_ok_and(|check| unsafe { SendMessageW(check, BM_GETCHECK, None, None) }.0 == BST_CHECKED.0 as isize);
            state.new_document.set(ticked);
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
        set_text(window, id, &display_mm(length))?;
    }
    Ok(())
}

/// Hangul shows one decimal; an unchanged field keeps its exact stored length (see read_setup).
fn display_mm(PageLength(units): PageLength) -> String {
    format!("{:.1}", f64::from(units) * 25.4 / 7200.0)
}

fn initial_lengths(setup: SectionPageSetup) -> [PageLength; 9] {
    let margins = setup.margins;
    [
        setup.paper_width, setup.paper_height, margins.left, margins.right, margins.top,
        margins.bottom, margins.header, margins.footer, margins.gutter,
    ]
}

/// The raw text of a field.
fn field_text(window: HWND, id: u16) -> Option<String> {
    let edit = control(window, id).ok()?;
    let mut buffer = [0; MAX_FIELD_UNITS + 1];
    let read = unsafe { GetWindowTextW(edit, &mut buffer) } as usize;
    String::from_utf16(&buffer[..read]).ok()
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
    let originals = initial_lengths(initial);
    for ((value, (id, label)), original) in lengths.iter_mut().zip(FIELDS).zip(originals) {
        if field_text(window, id).is_some_and(|text| text.trim() == display_mm(original)) {
            *value = original;
            continue;
        }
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

const PAPER_KIND: u16 = 572;
const PORTRAIT_ICON: u16 = 575;
const LANDSCAPE_ICON: u16 = 576;
const BIND_ONE: u16 = 577;
const BIND_TWO: u16 = 578;
const BIND_TOP: u16 = 579;
const SCOPE: u16 = 580;
const NEW_DOCUMENT: u16 = 581;
/// The 줄 격자 tab's controls use 590–609.
const GRID: u16 = 590;
const GRID_LINES_OFF: u16 = 600;
const GRID_CHARS_OFF: u16 = 603;
const GRID_LAST: u16 = 609;
const GRID_LINES_PITCH: u16 = 602;
const GRID_CHARS_PITCH: u16 = 605;

/// 대화 상자 설정: the sets are saved under this dialog name.
const PRESETS: &str = "page-setup";
/// What a set keeps: the paper, its direction and binding, the margins and the line grid (적용
/// 범위 and 새 문서에 적용 belong to this document and this time). 종류 comes before 폭 and 길이,
/// which it fills.
pub(crate) const KEPT: [presets::Kept; 22] = [
    (PAPER_KIND, "paper"), (PAPER_SHORT, "width"), (PAPER_LONG, "length"),
    (PORTRAIT_ICON, "portrait"), (LANDSCAPE_ICON, "landscape"),
    (BIND_ONE, "bind.one_side"), (BIND_TWO, "bind.facing"), (BIND_TOP, "bind.top"),
    (TOP, "top"), (HEADER, "header"), (LEFT, "left"), (GUTTER, "gutter"), (RIGHT, "right"), (FOOTER, "footer"), (BOTTOM, "bottom"),
    (GRID_LINES_OFF, "grid.none"), (601, "grid.lines"), (604, "grid.lines_and_chars"),
    (606, "grid.line_count"), (GRID_LINES_PITCH, "grid.line_pitch"), (607, "grid.char_count"), (GRID_CHARS_PITCH, "grid.char_pitch"),
];

fn pressed(window: HWND) -> impl Fn(u16) -> bool {
    move |id| hd::pressed(window, id)
}

fn grid_checked(window: HWND, id: u16) -> bool {
    let checked = |id: u16| control(window, id).is_ok_and(|radio| unsafe { SendMessageW(radio, BM_GETCHECK, None, None) }.0 == BST_CHECKED.0 as isize);
    // 줄 격자와 글자 격자 설정 (604) turns the line grid on as well as the character grid.
    checked(id) || (id == GRID_LINES_OFF + 1 && checked(GRID_CHARS_OFF + 1))
}

/// Enables each pitch field while its grid is in use.
fn enable_grid_fields(window: HWND) {
    for (radio, field) in [(GRID_LINES_OFF + 1, GRID_LINES_PITCH), (GRID_CHARS_OFF + 1, GRID_CHARS_PITCH)] {
        if let Ok(field) = control(window, field) {
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(field, grid_checked(window, radio)) };
        }
    }
}

/// Shows the section's grids; without a value to change the page keeps its notice and stays off.
fn show_grid(window: HWND, grid: Option<(i16, i16)>) {
    let (lines, characters) = grid.unwrap_or((0, 0));
    for (off, pitch, value, usual) in [(GRID_LINES_OFF, GRID_LINES_PITCH, lines, 1600), (GRID_CHARS_OFF, GRID_CHARS_PITCH, characters, 1000)] {
        let on = value > 0;
        let _ = unsafe { CheckRadioButton(window, i32::from(off), i32::from(off + 1), i32::from(off + u16::from(on))) };
        let shown = if on { value } else { usual };
        let _ = set_text(window, pitch, &format!("{:.1}", f64::from(shown) / 100.0));
        if grid.is_some() {
            if let Ok(radio) = control(window, off + 1) {
                let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(radio, true) };
            }
        }
    }
    // With both grids on only the third choice is marked.
    if lines > 0 && characters > 0 {
        let _ = unsafe { windows::Win32::UI::Controls::CheckDlgButton(window, 601, windows::Win32::UI::Controls::DLG_BUTTON_CHECK_STATE(0)) };
    }
    if grid.is_some() {
        enable_grid_fields(window);
    }
}

/// The chosen pitches in HWPUNIT, or `None` when a used grid's pitch is not 1–300 pt.
fn read_grid(window: HWND) -> Option<(i16, i16)> {
    let pitch = |radio: u16, field: u16| -> Option<i16> {
        if !grid_checked(window, radio) {
            return Some(0);
        }
        let edit = control(window, field).ok()?;
        let mut buffer = [0_u16; 16];
        let read = unsafe { GetWindowTextW(edit, &mut buffer) } as usize;
        let points = String::from_utf16_lossy(&buffer[..read]).trim().parse::<f64>().ok()?;
        (1.0..=300.0).contains(&points).then(|| (points * 100.0).round() as i16)
    };
    Some((pitch(GRID_LINES_OFF + 1, GRID_LINES_PITCH)?, pitch(GRID_CHARS_OFF + 1, GRID_CHARS_PITCH)?))
}

/// Shows the controls of tab `tab`: 0 기본, 1 줄 격자. 적용 범위 and the buttons stay on both.
fn show_tab(window: HWND, tab: usize) {
    use windows::Win32::UI::WindowsAndMessaging::{GW_CHILD, GW_HWNDNEXT, GetDlgCtrlID, GetWindow, SW_HIDE, SW_SHOW, ShowWindow};
    let mut child = unsafe { GetWindow(window, GW_CHILD) };
    while let Ok(control) = child {
        let id = unsafe { GetDlgCtrlID(control) } as u16;
        let mut buffer = [0_u16; 16];
        let length = unsafe { GetWindowTextW(control, &mut buffer) } as usize;
        let text = String::from_utf16_lossy(&buffer[..length]);
        let shared = matches!(id, APPLY | CANCEL | SCOPE | PORTRAIT | LANDSCAPE | 0x73F0 | 0x73F1)
            || text == "대화 상자 설정" || text == "적용 범위";
        // 적용 범위 sits under the page's own controls: lower on 기본 than on 줄 격자.
        if id == SCOPE || text == "적용 범위" {
            let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) } as i32;
            let px = |value: i32| value * dpi.max(96) / 96;
            let (left, width) = if id == SCOPE { (86, 150) } else { (32, 52) };
            let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::MoveWindow(control, px(left), px(if tab == 0 { 557 } else { 281 }), px(width), px(23), true) };
        }
        if !shared {
            let page = usize::from((GRID..=GRID_LAST).contains(&id));
            let _ = unsafe { ShowWindow(control, if page == tab { SW_SHOW } else { SW_HIDE }) };
        }
        child = unsafe { GetWindow(control, GW_HWNDNEXT) };
    }
    hd::set_active_tab(window, tab);
}

/// Paper kinds offered by Hangul's 종류 list, with their short and long edges in millimetres.
const PAPER_KINDS: [(&str, f64, f64); 7] = [
    ("A4(국배판) [210 x 297 mm]", 210.0, 297.0),
    ("A3(국배2배판) [297 x 420 mm]", 297.0, 420.0),
    ("A5(국배반판) [148 x 210 mm]", 148.0, 210.0),
    ("B4(타블로이드) [257 x 364 mm]", 257.0, 364.0),
    ("B5(46배판) [182 x 257 mm]", 182.0, 257.0),
    ("Letter [215.9 x 279.4 mm]", 215.9, 279.4),
    ("Legal [215.9 x 355.6 mm]", 215.9, 355.6),
];
const CUSTOM_KIND: &str = "사용자 정의";
const PAPER_REGISTER: u16 = 582;
const PAPER_DELETE: u16 = 583;

/// Hangul's paper kinds followed by the ones the user registered.
fn paper_kinds() -> Vec<(String, f64, f64)> {
    PAPER_KINDS.iter().map(|(name, short, long)| ((*name).to_owned(), *short, *long))
        .chain(crate::phrases::load_papers()).collect()
}

/// Refills 종류 and selects the kind with these edges, or 사용자 정의; 삭제 works on registered kinds only.
fn show_paper_kinds(window: HWND, short: f64, long: f64) {
    let kinds = paper_kinds();
    let mut names: Vec<&str> = kinds.iter().map(|(name, _, _)| name.as_str()).collect();
    names.push(CUSTOM_KIND);
    let selected = kinds.iter()
        .position(|(_, kind_short, kind_long)| (kind_short - short).abs() < 0.06 && (kind_long - long).abs() < 0.06)
        .unwrap_or(kinds.len());
    if let Ok(combo) = control(window, PAPER_KIND) {
        // CB_RESETCONTENT
        unsafe { SendMessageW(combo, 0x014B, None, None) };
    }
    hd::fill_combo(window, PAPER_KIND, &names, selected);
    enable_paper_delete(window);
}

fn enable_paper_delete(window: HWND) {
    let registered = hd::combo_selection(window, PAPER_KIND)
        .is_some_and(|index| index >= PAPER_KINDS.len() && index < paper_kinds().len());
    if let Ok(button) = control(window, PAPER_DELETE) {
        let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(button, registered) };
    }
}

/// The 폭 and 길이 fields in millimetres, when both hold a size.
fn typed_paper(window: HWND) -> Option<(f64, f64)> {
    let read = |id: u16| -> Option<f64> {
        let edit = control(window, id).ok()?;
        let mut buffer = [0_u16; MAX_FIELD_UNITS + 1];
        let length = unsafe { GetWindowTextW(edit, &mut buffer) } as usize;
        String::from_utf16_lossy(&buffer[..length]).trim().parse::<f64>().ok().filter(|value| *value > 0.0)
    };
    Some((read(PAPER_SHORT)?, read(PAPER_LONG)?))
}

use crate::dialog_presets as presets;
use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field, off};
use crate::hangul_chrome::icons::Icon;

/// Hangul 2024's 편집 용지 dialog, measured at 100% scale (client pixels).
static LAYOUT: Layout = Layout {
    width: 659,
    height: 640,
    controls: &CONTROLS,
    decor: &[
        Decor::Tabs { x: 26, y: 11, labels: &["기본", "줄 격자"] },
        Decor::Frame([16, 40, 541, 556]),
        Decor::Rule([32, 547, 508]),
        Decor::PagePreview([211, 319, 150, 150]),
    ],
};

static CONTROLS: [Control; 71] = {
    let [settings_label, settings_combo, settings_button] = hd::settings_row(605, 562);
    [
        c(APPLY, Kind::DefaultButton, [568, 11, 80, 28], "설정(&D)"),
        c(CANCEL, Kind::Button, [568, 45, 80, 28], "취소"),
        c(0, Kind::Section, [32, 57, 508, 16], "용지 종류"),
        c(0, Kind::Label, [44, 80, 26, 23], "종류"),
        c(PAPER_KIND, Kind::Combo, [72, 80, 362, 23], ""),
        c(PAPER_REGISTER, Kind::Button, [441, 80, 46, 23], "등록..."),
        c(PAPER_DELETE, Kind::Button, [492, 80, 39, 23], "삭제"),
        c(0, Kind::Label, [44, 112, 24, 23], "폭"),
        field(PAPER_SHORT, [77, 115, 44, 18], "mm"),
        c(PAPER_SHORT + SPIN, Kind::Spin, [150, 111, 15, 25], ""),
        c(0, Kind::Label, [184, 112, 28, 23], "길이"),
        field(PAPER_LONG, [216, 115, 44, 18], "mm"),
        c(PAPER_LONG + SPIN, Kind::Spin, [289, 111, 15, 25], ""),
        c(0, Kind::Section, [32, 143, 198, 16], "용지 방향"),
        c(0, Kind::Section, [250, 143, 290, 16], "제본"),
        c(PORTRAIT, Kind::HiddenRadio, [0, 0, 0, 0], "세로"),
        c(LANDSCAPE, Kind::HiddenRadio, [0, 0, 0, 0], "가로"),
        c(PORTRAIT_ICON, Kind::IconButton(Icon::Portrait), [65, 163, 44, 44], "세로"),
        c(0, Kind::Caption, [57, 209, 60, 18], "세로"),
        c(LANDSCAPE_ICON, Kind::IconButton(Icon::Landscape), [155, 163, 44, 44], "가로"),
        c(0, Kind::Caption, [147, 209, 60, 18], "가로"),
        c(BIND_ONE, Kind::IconButton(Icon::BindOne), [283, 163, 44, 44], "한쪽"),
        c(0, Kind::Caption, [275, 209, 60, 18], "한쪽"),
        c(BIND_TWO, Kind::IconButton(Icon::BindTwo), [373, 163, 44, 44], "맞쪽"),
        c(0, Kind::Caption, [365, 209, 60, 18], "맞쪽"),
        c(BIND_TOP, Kind::IconButton(Icon::BindTop), [463, 163, 44, 44], "위로"),
        c(0, Kind::Caption, [455, 209, 60, 18], "위로"),
        c(0, Kind::Section, [32, 237, 508, 16], "용지 여백"),
        c(0, Kind::LabelRight, [190, 259, 64, 23], "위쪽"),
        field(TOP, [263, 262, 44, 18], "mm"),
        c(TOP + SPIN, Kind::Spin, [336, 258, 15, 25], ""),
        c(0, Kind::LabelRight, [190, 289, 64, 23], "머리말"),
        field(HEADER, [263, 292, 44, 18], "mm"),
        c(HEADER + SPIN, Kind::Spin, [336, 288, 15, 25], ""),
        c(0, Kind::LabelRight, [120, 337, 84, 22], "왼쪽"),
        field(LEFT, [119, 370, 44, 18], "mm"),
        c(LEFT + SPIN, Kind::Spin, [192, 366, 15, 25], ""),
        c(0, Kind::LabelRight, [120, 396, 84, 22], "제본"),
        field(GUTTER, [119, 429, 44, 18], "mm"),
        c(GUTTER + SPIN, Kind::Spin, [192, 425, 15, 25], ""),
        c(0, Kind::Label, [367, 337, 60, 22], "오른쪽"),
        field(RIGHT, [371, 370, 44, 18], "mm"),
        c(RIGHT + SPIN, Kind::Spin, [444, 366, 15, 25], ""),
        c(0, Kind::LabelRight, [190, 477, 64, 23], "꼬리말"),
        field(FOOTER, [263, 480, 44, 18], "mm"),
        c(FOOTER + SPIN, Kind::Spin, [336, 476, 15, 25], ""),
        c(0, Kind::LabelRight, [190, 507, 64, 23], "아래쪽"),
        field(BOTTOM, [263, 510, 44, 18], "mm"),
        c(BOTTOM + SPIN, Kind::Spin, [336, 506, 15, 25], ""),
        c(STATUS, Kind::Status, [370, 290, 175, 44], ""),
        c(0, Kind::Label, [32, 557, 52, 23], "적용 범위"),
        c(SCOPE, Kind::Combo, [86, 557, 150, 23], ""),
        c(NEW_DOCUMENT, Kind::Check, [257, 557, 220, 23], "현재 설정 값을 새 문서에 적용"),
        c(GRID_LINES_OFF, Kind::Radio, [33, 58, 150, 20], "격자 설정 안함(&N)"),
        off(601, Kind::Radio, [33, 82, 150, 20], "줄 격자 설정"),
        off(604, Kind::Radio, [33, 106, 220, 20], "줄 격자와 글자 격자 설정"),
        c(GRID_CHARS_OFF, Kind::HiddenRadio, [0, 0, 0, 0], ""),
        c(GRID, Kind::Section, [35, 129, 505, 16], "줄 수 지정"),
        off(GRID + 1, Kind::Label, [45, 152, 70, 23], "한 쪽의 줄 수"),
        Control { enabled: false, ..field(606, [121, 155, 64, 18], "") },
        off(GRID + 3, Kind::Label, [226, 152, 42, 23], "줄 간격"),
        Control { enabled: false, ..field(GRID_LINES_PITCH, [273, 155, 44, 18], "pt") },
        c(GRID + 2, Kind::Section, [35, 184, 505, 16], "글자 수 지정"),
        off(GRID + 4, Kind::Label, [45, 207, 82, 23], "한 줄당 눈금 수"),
        Control { enabled: false, ..field(607, [132, 210, 64, 18], "") },
        off(608, Kind::Label, [237, 207, 52, 23], "글자 간격"),
        Control { enabled: false, ..field(GRID_CHARS_PITCH, [295, 210, 44, 18], "pt") },
        off(609, Kind::Check, [33, 240, 170, 20], "원고지 정서법 적용"),
        settings_label,
        settings_combo,
        settings_button,
    ]
};

fn native_template(title: &str) -> Vec<u32> {
    hd::template(title, &LAYOUT)
}

/// Shows the orientation on the icon buttons and selects the matching paper kind.
fn initialize_hangul(window: HWND, setup: SectionPageSetup) {
    let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
    hd::place(window, owner, &LAYOUT);
    presets::attach(window, PRESETS);
    hd::set_first_page_decor(window, 3);
    show_tab(window, 0);
    hd::fill_combo(window, SCOPE, &["문서 전체"], 0);
    let short = f64::from(setup.paper_width.0) * 25.4 / 7200.0;
    let long = f64::from(setup.paper_height.0) * 25.4 / 7200.0;
    show_paper_kinds(window, short, long);
    show_orientation(window, setup.orientation);
}

/// Presses the chosen 제본 button; with no choice on offer only 한쪽 stays available.
fn show_binding(window: HWND, binding: Option<PageBinding>) {
    let chosen = binding.unwrap_or(PageBinding::OneSide);
    for (id, value) in [(BIND_ONE, PageBinding::OneSide), (BIND_TWO, PageBinding::Facing), (BIND_TOP, PageBinding::Top)] {
        hd::set_pressed(window, id, value == chosen);
        if binding.is_none() {
            // Only the 편집 용지 command itself stores a new-document default.
            if let Ok(check) = unsafe { GetDlgItem(Some(window), i32::from(NEW_DOCUMENT)) } {
                let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(check, false) };
            }
        }
        if binding.is_none() && id != BIND_ONE {
            if let Ok(button) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(button, false) };
            }
        }
    }
}

fn show_orientation(window: HWND, orientation: PageOrientation) {
    hd::set_pressed(window, PORTRAIT_ICON, orientation == PageOrientation::Portrait);
    hd::set_pressed(window, LANDSCAPE_ICON, orientation == PageOrientation::Landscape);
}

/// Icon buttons and the paper kind list. Returns true when the command was handled.
fn hangul_command(window: HWND, word: WPARAM) -> bool {
    let id = word.0 as u16;
    let code = (word.0 >> 16) as u16;
    match id {
        // 대화 상자 설정: a chosen set fills the dialog; 구성 saves what it shows.
        presets::COMBO if code == 1 => {
            if let Some(values) = presets::chosen(window, PRESETS) {
                presets::restore(window, &values, &KEPT, &pressed(window));
            }
            true
        }
        presets::CONFIGURE if code == 0 => {
            presets::configure(window, PRESETS, &presets::capture(window, &KEPT, &pressed(window)));
            true
        }
        GRID_LINES_OFF | GRID_CHARS_OFF | 601 | 604 => {
            // One choice of three, as Hangul shows them: none, lines, or lines and characters.
            for radio in [GRID_LINES_OFF, 601, 604] {
                let _ = unsafe { windows::Win32::UI::Controls::CheckDlgButton(window, i32::from(radio), windows::Win32::UI::Controls::DLG_BUTTON_CHECK_STATE(u32::from(radio == id))) };
            }
            enable_grid_fields(window);
            true
        }
        PORTRAIT_ICON | LANDSCAPE_ICON => {
            let (selected, orientation) = if id == PORTRAIT_ICON {
                (PORTRAIT, PageOrientation::Portrait)
            } else {
                (LANDSCAPE, PageOrientation::Landscape)
            };
            let _ = unsafe { CheckRadioButton(window, i32::from(PORTRAIT), i32::from(LANDSCAPE), i32::from(selected)) };
            show_orientation(window, orientation);
            true
        }
        BIND_ONE | BIND_TWO | BIND_TOP => {
            let state = unsafe { (GetWindowLongPtrW(window, STATE) as *const DialogState).as_ref() };
            if let Some(state) = state.filter(|state| state.binding.get().is_some()) {
                state.binding.set(Some(match id {
                    BIND_TWO => PageBinding::Facing,
                    BIND_TOP => PageBinding::Top,
                    _ => PageBinding::OneSide,
                }));
                show_binding(window, state.binding.get());
            }
            true
        }
        // CBN_SELCHANGE
        PAPER_KIND if code == 1 => {
            if let Some((_, short, long)) = hd::combo_selection(window, PAPER_KIND).and_then(|index| paper_kinds().into_iter().nth(index)) {
                let _ = set_text(window, PAPER_SHORT, &format!("{short:.1}"));
                let _ = set_text(window, PAPER_LONG, &format!("{long:.1}"));
            }
            enable_paper_delete(window);
            true
        }
        // 등록: keeps the typed 폭 and 길이 as a kind of its own.
        PAPER_REGISTER if code == 0 => {
            match typed_paper(window) {
                Some((short, long)) => {
                    let known = paper_kinds().iter().any(|(_, kind_short, kind_long)| (kind_short - short).abs() < 0.06 && (kind_long - long).abs() < 0.06);
                    if !known {
                        let mut papers = crate::phrases::load_papers();
                        papers.push((format!("사용자 용지 [{short:.1} x {long:.1} mm]"), short, long));
                        if !crate::phrases::save_papers(&papers) {
                            let _ = set_text(window, STATUS, "용지를 등록할 수 없습니다.");
                        }
                    }
                    show_paper_kinds(window, short, long);
                }
                None => {
                    let _ = set_text(window, STATUS, "등록할 용지의 폭과 길이를 입력하세요.");
                }
            }
            true
        }
        PAPER_DELETE if code == 0 => {
            if let Some(index) = hd::combo_selection(window, PAPER_KIND).and_then(|index| index.checked_sub(PAPER_KINDS.len())) {
                let mut papers = crate::phrases::load_papers();
                if index < papers.len() {
                    papers.remove(index);
                    let _ = crate::phrases::save_papers(&papers);
                }
            }
            // The size stays in the fields; with its kind gone it reads as 사용자 정의 or a built-in one.
            let (short, long) = typed_paper(window).unwrap_or((0.0, 0.0));
            show_paper_kinds(window, short, long);
            true
        }
        _ => false,
    }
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

    /// Hangul 2024 offers 대화 상자 설정 구성 in 편집 용지 (its help, 12-16).
    #[test]
    fn settings_keep_the_paper_margins_and_grid() {
        crate::dialog_presets::tests::assert_kept(&KEPT, &CONTROLS);
        assert!(KEPT.iter().position(|(id, _)| *id == PAPER_KIND) < KEPT.iter().position(|(id, _)| *id == PAPER_SHORT), "종류 fills 폭 and 길이");
        assert!(!KEPT.iter().any(|(id, _)| matches!(*id, SCOPE | NEW_DOCUMENT)), "적용 범위 belongs to the document");
    }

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
