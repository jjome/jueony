use std::{cell::Cell, fmt};

use jueony_editor_native::{
    DocumentSourceLocation,
    reference_transfer::{ApprovedReferenceTransfer, ReferenceTransferReview},
    temporary_references::{ApprovedExcelReference, ApprovedPdfReferences, ApprovedWordReference, ExcelReferenceReview, PdfReferenceReview, WordReferenceReview},
};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, RECT, WPARAM},
        Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::EM_SETLIMITTEXT,
            WindowsAndMessaging::{
                BS_DEFPUSHBUTTON, DLGTEMPLATE, DS_CENTER, DS_MODALFRAME, DS_SETFONT,
                DialogBoxIndirectParamW, ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY, ES_WANTRETURN,
                EndDialog, GetClientRect, GetDlgItem, GetWindowLongPtrW, GetWindowRect,
                GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IDCANCEL, IDOK,
                MapDialogRect, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetDlgItemTextW,
                SetWindowLongPtrW, SetWindowPos, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
                WS_BORDER, WS_CAPTION, WS_CHILD, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
                WS_VSCROLL,
            },
        },
    },
    core::{Error, PCWSTR},
};

const CANCEL: u16 = IDCANCEL.0 as u16;
const APPROVE: u16 = IDOK.0 as u16;
const MODEL: u16 = 100;
const DESTINATION: u16 = 101;
const EXCERPTS: u16 = 102;
const MODEL_LABEL: u16 = 103;
const DESTINATION_LABEL: u16 = 104;
const EXCERPTS_LABEL: u16 = 105;
const FAILED: isize = 3;
const MAX_DISPLAY_UNITS: usize = 72 * 1024;
// DWLP_USER follows the dialog result and callback in the dialog's extra data.
const DIALOG_STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((2 * size_of::<isize>()) as i32);

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
thread_local! {
    pub(crate) static TEST_REVIEW_WORK_AREA: Cell<Option<RECT>> = const { Cell::new(None) };
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ReferenceReviewDialogError {
    InvalidOwner,
    TextUnavailable,
    Windows(i32),
}

impl fmt::Display for ReferenceReviewDialogError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::InvalidOwner => "현재 편집기 창에서 인용문을 검토할 수 없습니다.",
            Self::TextUnavailable => "인용문 검토 화면에 표시할 내용을 확인할 수 없습니다.",
            Self::Windows(_) => "Windows에서 인용문 검토 창을 열 수 없습니다.",
        })
    }
}

impl std::error::Error for ReferenceReviewDialogError {}

pub(crate) fn confirm_reference_transfer(
    owner: HWND,
    review: ReferenceTransferReview,
) -> Result<Option<ApprovedReferenceTransfer>, ReferenceReviewDialogError> {
    let approved = confirm(owner, review.model().name(), review.destination(), &review_text(&review)?)?;
    Ok(approved.then(|| review.approve()))
}

pub(crate) fn confirm_temporary_reference_transfer(
    owner: HWND, review: jueony_editor_native::temporary_references::TemporaryReferenceReview,
) -> Result<Option<jueony_editor_native::temporary_references::ApprovedTemporaryReferences>, ReferenceReviewDialogError> {
    let displayed = review.review();
    let approved = confirm(owner, displayed.model().name(), displayed.destination(), &review_text(displayed)?)?;
    Ok(approved.then(|| review.approve()))
}

pub(crate) fn confirm_pdf_reference_transfer(
    owner: HWND, review: PdfReferenceReview,
) -> Result<Option<ApprovedPdfReferences>, ReferenceReviewDialogError> {
    let text = location_review_text(review.entries().iter().map(|entry| {
        (entry.label.as_str(), format!("{}쪽", entry.page), &entry.bytes, entry.excerpt.as_str())
    }))?;
    let approved = confirm(owner, review.model().name(), review.destination(), &text)?;
    Ok(approved.then(|| review.approve()))
}

pub(crate) fn confirm_excel_reference_transfer(
    owner: HWND, review: ExcelReferenceReview,
) -> Result<Option<ApprovedExcelReference>, ReferenceReviewDialogError> {
    use fmt::Write;
    let citation = review.citation();
    let mut text = "인용문 1\r\n자료 이름\r\n".to_owned();
    append_quote(&mut text, review.label())?;
    let _ = write!(text, "셀 위치\r\n");
    append_quote(&mut text, &format!("{}!{}", citation.sheet(), citation.cell()))?;
    let range = citation.bytes();
    let _ = write!(text, "UTF-8 바이트 {}~{} (끝 제외)\r\n원문\r\n", range.start, range.end);
    append_quote(&mut text, review.excerpt())?;
    let approved = confirm(owner, review.model().name(), review.destination(), &text)?;
    Ok(approved.then(|| review.approve()))
}

pub(crate) fn confirm_word_reference_transfer(
    owner: HWND, review: WordReferenceReview,
) -> Result<Option<ApprovedWordReference>, ReferenceReviewDialogError> {
    let text = location_review_text(review.entries().iter().map(|entry| {
        (entry.label.as_str(), format!("{}번째 문단", entry.paragraph), &entry.bytes, entry.excerpt.as_str())
    }))?;
    let approved = confirm(owner, review.model().name(), review.destination(), &text)?;
    Ok(approved.then(|| review.approve()))
}

fn location_review_text<'a>(
    entries: impl Iterator<Item = (&'a str, String, &'a std::ops::Range<usize>, &'a str)>,
) -> Result<String, ReferenceReviewDialogError> {
    use fmt::Write;
    let mut text = String::new();
    for (number, (label, location, bytes, excerpt)) in entries.enumerate() {
        let _ = write!(text, "인용문 {}\r\n자료 이름\r\n", number + 1);
        append_quote(&mut text, label)?;
        let _ = write!(text, "문서 위치  {location}  ·  UTF-8 바이트 {}~{} (끝 제외)\r\n원문\r\n",
            bytes.start, bytes.end);
        append_quote(&mut text, excerpt)?;
    }
    Ok(text)
}

fn confirm(owner: HWND, model: &str, destination: &str, excerpts: &str) -> Result<bool, ReferenceReviewDialogError> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut process)) };
    if thread == 0 || thread != unsafe { GetCurrentThreadId() } || process != std::process::id() {
        return Err(ReferenceReviewDialogError::InvalidOwner);
    }

    let state = DialogState {
        owner,
        fields: [
            (MODEL, checked_units(model)?),
            (DESTINATION, checked_units(destination)?),
            (EXCERPTS, checked_units(excerpts)?),
        ],
        approved: Cell::new(false),
        failure: Cell::new(None),
    };
    let template = dialog_template();
    let instance = unsafe { GetModuleHandleW(None) }.map_err(windows_error)?;
    // The synchronous call keeps the aligned template and callback state alive.
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)),
            template.as_ptr().cast::<DLGTEMPLATE>(),
            Some(owner),
            Some(dialog_proc),
            LPARAM((&state as *const DialogState) as isize),
        )
    };
    if let Some(error) = state.failure.get() {
        return Err(error);
    }
    match result {
        result if result == CANCEL as isize => Ok(false),
        result if result == APPROVE as isize && state.approved.get() => Ok(true),
        -1 => Err(windows_error(Error::from_thread())),
        _ => Err(ReferenceReviewDialogError::TextUnavailable),
    }
}

struct DialogState {
    owner: HWND,
    fields: [(u16, Vec<u16>); 3],
    approved: Cell<bool>,
    failure: Cell<Option<ReferenceReviewDialogError>>,
}

unsafe extern "system" fn dialog_proc(
    window: HWND,
    message: u32,
    word: WPARAM,
    parameter: LPARAM,
) -> isize {
    if message == WM_INITDIALOG {
        // The pointer passed to the modal call is valid until that call returns.
        let state = unsafe { &*(parameter.0 as *const DialogState) };
        unsafe { SetWindowLongPtrW(window, DIALOG_STATE, parameter.0) };
        if let Err(error) = initialize(window, state) {
            fail_dialog(window, state, error);
        }
        return 1;
    }
    if message == WM_CLOSE || (message == WM_COMMAND && word.0 as u16 == CANCEL) {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message != WM_COMMAND || word.0 != usize::from(APPROVE) {
        return 0;
    }

    let source = unsafe { GetDlgItem(Some(window), i32::from(APPROVE)) };
    if !source.is_ok_and(|button| button.0 as isize == parameter.0) {
        return 0;
    }
    let pointer = unsafe { GetWindowLongPtrW(window, DIALOG_STATE) } as *const DialogState;
    let Some(state) = (unsafe { pointer.as_ref() }) else { return 0 };
    if let Err(error) = verify_display(window, state) {
        fail_dialog(window, state, error);
    } else {
        state.approved.set(true);
        if let Err(error) = unsafe { EndDialog(window, APPROVE as isize) } {
            fail_dialog(window, state, windows_error(error));
        }
    }
    1
}

fn fail_dialog(window: HWND, state: &DialogState, error: ReferenceReviewDialogError) {
    state.approved.set(false);
    state.failure.set(Some(error));
    let _ = unsafe { EndDialog(window, FAILED) };
}

fn initialize(window: HWND, state: &DialogState) -> Result<(), ReferenceReviewDialogError> {
    fit_review_dialog(window, state.owner)?;
    for (id, units) in &state.fields {
        let control = unsafe { GetDlgItem(Some(window), i32::from(*id)) }.map_err(windows_error)?;
        unsafe {
            SendMessageW(control, EM_SETLIMITTEXT, Some(WPARAM(units.len() - 1)), None);
            SetDlgItemTextW(window, i32::from(*id), PCWSTR(units.as_ptr()))
        }.map_err(windows_error)?;
    }
    verify_display(window, state)
}

fn review_work_area(owner: HWND) -> Result<RECT, ReferenceReviewDialogError> {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some(area) = TEST_REVIEW_WORK_AREA.get() {
        return Ok(area);
    }
    let monitor = unsafe { MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return Err(ReferenceReviewDialogError::TextUnavailable);
    }
    Ok(info.rcWork)
}

fn fit_review_dialog(window: HWND, owner: HWND) -> Result<(), ReferenceReviewDialogError> {
    let area = review_work_area(owner)?;
    let mut frame = RECT::default();
    unsafe { GetWindowRect(window, &mut frame) }.map_err(windows_error)?;
    let natural_width = frame.right - frame.left;
    let natural_height = frame.bottom - frame.top;
    let width = natural_width.min(area.right - area.left);
    let height = natural_height.min(area.bottom - area.top);
    if width <= 0 || height <= 0 {
        return Err(ReferenceReviewDialogError::TextUnavailable);
    }
    let left = frame.left.clamp(area.left, area.right - width);
    let top = frame.top.clamp(area.top, area.bottom - height);
    if (left, top, width, height) == (frame.left, frame.top, natural_width, natural_height) {
        return Ok(());
    }
    unsafe { SetWindowPos(window, None, left, top, width, height, SWP_NOACTIVATE | SWP_NOZORDER) }
        .map_err(windows_error)?;
    if (width, height) != (natural_width, natural_height) {
        let mut client = RECT::default();
        unsafe { GetClientRect(window, &mut client) }.map_err(windows_error)?;
        reflow_review_controls(window, client.right, client.bottom)?;
    }
    Ok(())
}

fn reflow_review_controls(window: HWND, width: i32, height: i32) -> Result<(), ReferenceReviewDialogError> {
    let pixels = |x, y| {
        let mut rect = RECT { right: x, bottom: y, ..Default::default() };
        unsafe { MapDialogRect(window, &mut rect) }.map_err(windows_error)?;
        Ok::<_, ReferenceReviewDialogError>((rect.right, rect.bottom))
    };
    let (margin_x, margin_y) = pixels(12, 10)?;
    let (button_gap, label_height) = pixels(4, 10)?;
    let (approve_width, button_height) = pixels(94, 16)?;
    let (cancel_width, edit_minimum) = pixels(76, 14)?;
    let (_, label_gap) = pixels(0, 2)?;
    let (_, row_gap) = pixels(0, 7)?;
    let (_, footer_gap) = pixels(0, 9)?;
    let (_, stack_gap) = pixels(0, 4)?;
    let (_, excerpt_minimum) = pixels(0, 26)?;
    let edit_width = width - 2 * margin_x;
    let stacked = edit_width < approve_width + button_gap + cancel_width;
    let footer_height = button_height + if stacked { button_height + stack_gap } else { 0 };
    let labels_height = 3 * (label_height + label_gap) + 2 * row_gap;
    let edit_space = height - 2 * margin_y - labels_height - footer_gap - footer_height;
    if edit_width < approve_width.max(cancel_width) || edit_space < 2 * edit_minimum + excerpt_minimum {
        return Err(ReferenceReviewDialogError::TextUnavailable);
    }
    let (_, model_ideal) = pixels(0, 25)?;
    let (_, destination_ideal) = pixels(0, 34)?;
    let model_height = model_ideal.min(edit_space - edit_minimum - excerpt_minimum);
    let destination_height = destination_ideal.min(edit_space - model_height - excerpt_minimum);
    let excerpt_height = edit_space - model_height - destination_height;
    let place = |id: u16, x, y, width, height| {
        let control = unsafe { GetDlgItem(Some(window), i32::from(id)) }.map_err(windows_error)?;
        unsafe { SetWindowPos(control, None, x, y, width, height, SWP_NOACTIVATE | SWP_NOZORDER) }
            .map_err(windows_error)
    };
    let mut y = margin_y;
    for (label, field, field_height) in [
        (MODEL_LABEL, MODEL, model_height),
        (DESTINATION_LABEL, DESTINATION, destination_height),
        (EXCERPTS_LABEL, EXCERPTS, excerpt_height),
    ] {
        place(label, margin_x, y, edit_width, label_height)?;
        y += label_height + label_gap;
        place(field, margin_x, y, edit_width, field_height)?;
        y += field_height + row_gap;
    }
    let right = width - margin_x;
    let cancel_top = height - margin_y - button_height;
    let (approve_x, approve_top) = if stacked {
        (right - approve_width, cancel_top - button_height - stack_gap)
    } else {
        (right - cancel_width - button_gap - approve_width, cancel_top)
    };
    place(APPROVE, approve_x, approve_top, approve_width, button_height)?;
    place(CANCEL, right - cancel_width, cancel_top, cancel_width, button_height)
}

fn verify_display(window: HWND, state: &DialogState) -> Result<(), ReferenceReviewDialogError> {
    for (id, expected) in &state.fields {
        let control = unsafe { GetDlgItem(Some(window), i32::from(*id)) }.map_err(windows_error)?;
        let length = unsafe { GetWindowTextLengthW(control) };
        if length != (expected.len() - 1) as i32 {
            return Err(ReferenceReviewDialogError::TextUnavailable);
        }
        let mut actual = vec![0; expected.len()];
        if unsafe { GetWindowTextW(control, &mut actual) } != length || actual != *expected {
            return Err(ReferenceReviewDialogError::TextUnavailable);
        }
    }
    Ok(())
}

fn review_text(review: &ReferenceTransferReview) -> Result<String, ReferenceReviewDialogError> {
    use fmt::Write;

    let mut text = String::new();
    for (number, entry) in review.entries().enumerate() {
        if number != 0 {
            text.push_str("\r\n");
        }
        let _ = write!(text, "인용문 {}\r\n자료 이름\r\n", number + 1);
        append_quote(&mut text, entry.label)?;
        let _ = write!(
            text,
            "문서 위치  {}  ·  UTF-8 바이트 {}~{} (끝 제외)\r\n원문\r\n",
            location_name(entry.location),
            entry.bytes.start,
            entry.bytes.end,
        );
        append_quote(&mut text, entry.excerpt)?;
    }
    Ok(text)
}

fn location_name(location: DocumentSourceLocation) -> String {
    match location {
        DocumentSourceLocation::Body(paragraph) => format!(
            "{}구역 본문 {}번째 문단", paragraph.section + 1, paragraph.index + 1,
        ),
        DocumentSourceLocation::Cell(cell) => format!(
            "{}구역 {}번째 문단의 표 {} · 행 {} · 열 {} · 셀 문단 {}",
            cell.table.anchor.section + 1,
            cell.table.anchor.index + 1,
            cell.table.control + 1,
            usize::from(cell.row) + 1,
            usize::from(cell.column) + 1,
            cell.paragraph + 1,
        ),
    }
}

fn append_quote(output: &mut String, value: &str) -> Result<(), ReferenceReviewDialogError> {
    output.push_str("│ ");
    let mut chars = value.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '\r' => {
                chars.next_if_eq(&'\n');
                output.push_str("\r\n│ ");
            }
            '\n' | '\u{2028}' | '\u{2029}' => output.push_str("\r\n│ "),
            '\t' => output.push(character),
            '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{206f}' => {
                return Err(ReferenceReviewDialogError::TextUnavailable);
            }
            character if character.is_control() => return Err(ReferenceReviewDialogError::TextUnavailable),
            character => output.push(character),
        }
    }
    output.push_str("\r\n");
    Ok(())
}

fn checked_units(text: &str) -> Result<Vec<u16>, ReferenceReviewDialogError> {
    let mut units: Vec<_> = text.encode_utf16().collect();
    if units.is_empty() || units.len() > MAX_DISPLAY_UNITS || units.contains(&0) {
        return Err(ReferenceReviewDialogError::TextUnavailable);
    }
    units.push(0);
    Ok(units)
}

fn windows_error(error: Error) -> ReferenceReviewDialogError {
    ReferenceReviewDialogError::Windows(error.code().0)
}

struct Control {
    id: u16,
    class: u16,
    geometry: [u16; 4],
    style: u32,
    label: &'static str,
}

const BUTTON: u16 = 0x0080;
const EDIT: u16 = 0x0081;
const STATIC: u16 = 0x0082;
const TAB: u32 = WS_TABSTOP.0;
const VIEW: u32 = TAB | WS_BORDER.0 | WS_VSCROLL.0
    | (ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY | ES_WANTRETURN) as u32;
const CONTROLS: [Control; 8] = [
    Control { id: CANCEL, class: BUTTON, geometry: [306, 272, 76, 16], style: TAB | BS_DEFPUSHBUTTON as u32, label: "취소" },
    Control { id: MODEL_LABEL, class: STATIC, geometry: [12, 10, 370, 10], style: 0, label: "모델 ID" },
    Control { id: MODEL, class: EDIT, geometry: [12, 22, 370, 25], style: VIEW, label: "" },
    Control { id: DESTINATION_LABEL, class: STATIC, geometry: [12, 54, 370, 10], style: 0, label: "공식 외부 전송 주소" },
    Control { id: DESTINATION, class: EDIT, geometry: [12, 66, 370, 34], style: VIEW, label: "" },
    Control { id: EXCERPTS_LABEL, class: STATIC, geometry: [12, 107, 370, 10], style: 0, label: "전송할 참고 자료 인용문" },
    Control { id: EXCERPTS, class: EDIT, geometry: [12, 119, 370, 144], style: VIEW, label: "" },
    Control { id: APPROVE, class: BUTTON, geometry: [208, 272, 94, 16], style: TAB, label: "인용문 전송 승인" },
];

fn dialog_template() -> Vec<u32> {
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_SETFONT | DS_MODALFRAME | DS_CENTER) as u32;
    let mut units = Vec::new();
    append_dword(&mut units, style);
    append_dword(&mut units, 0);
    units.extend([CONTROLS.len() as u16, 0, 0, 394, 298, 0, 0]);
    append_string(&mut units, "참고 자료 인용문 전송 확인");
    units.push(9);
    append_string(&mut units, "Segoe UI");
    for control in &CONTROLS {
        if units.len() % 2 != 0 {
            units.push(0);
        }
        append_dword(&mut units, WS_CHILD.0 | WS_VISIBLE.0 | control.style);
        append_dword(&mut units, 0);
        units.extend(control.geometry);
        units.extend([control.id, 0xffff, control.class]);
        append_string(&mut units, control.label);
        units.push(0);
    }
    // Win32 requires DWORD alignment for the template and each control header.
    units.chunks(2).map(|pair| {
        u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)
    }).collect()
}

fn append_dword(units: &mut Vec<u16>, value: u32) {
    units.extend([value as u16, (value >> 16) as u16]);
}

fn append_string(units: &mut Vec<u16>, value: &str) {
    units.extend(value.encode_utf16());
    units.push(0);
}
