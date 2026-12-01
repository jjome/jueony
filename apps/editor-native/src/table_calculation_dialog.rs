use std::cell::{Cell, RefCell};

use crate::preview::CalculationFormat;
use jueony_editor_native::TablePrecision;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::EM_SETLIMITTEXT;
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON, BS_DEFPUSHBUTTON,
    DLGTEMPLATE, DS_CENTER, DS_MODALFRAME, DS_SETFONT, DialogBoxIndirectParamW,
    ES_AUTOHSCROLL, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IDCANCEL, IDOK, SendMessageW, SetDlgItemTextW, SetWindowLongPtrW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG, WS_BORDER, WS_CAPTION, WS_CHILD,
    WS_GROUP, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{Error, HRESULT, PCWSTR, Result};
use super::FormulaFillOutput;

pub(super) const FORMULA: u16 = 610;
pub(super) const RESULT: u16 = 611;
pub(super) const PREVIEW: u16 = 612;
pub(super) const INTEGER: u16 = 613;
pub(super) const ONE_DECIMAL: u16 = 614;
const TWO_DECIMALS: u16 = 615;
pub(super) const REFRESH_STORED: u16 = 617;
pub(super) const STORED_SUMMARY: u16 = 618;
pub(super) const GROUP_THOUSANDS: u16 = 616;
const APPLY: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const MAX_UNITS: usize = 512;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

pub(super) struct CalculationApproval {
    pub formula: String,
    pub value: String,
    pub format: CalculationFormat,
}

struct DialogState<'a> {
    result_label: &'static str,
    evaluate: &'a dyn Fn(&str, CalculationFormat) -> std::result::Result<String, &'static str>,
    format_options: bool,
    compare: Option<&'a dyn Fn(&str, CalculationFormat, &str) -> Option<bool>>,
    initial_formula: Option<&'a str>,
    preview: RefCell<Option<CalculationApproval>>,
}

pub(super) fn approve_calculation(
    owner: HWND, evaluate: &dyn Fn(&str, CalculationFormat) -> std::result::Result<String, &'static str>,
    compare: Option<&dyn Fn(&str, CalculationFormat, &str) -> Option<bool>>,
    initial_formula: Option<&str>,
    refresh: Option<(&str, &Cell<bool>)>,
) -> Result<Option<CalculationApproval>> {
    approve_formula(owner, "표 계산", "수식 입력   예: =SUM(A1:A3)", "결과", true, evaluate, compare, initial_formula, refresh)
}

pub(super) fn approve_formula_fill(
    owner: HWND, output: FormulaFillOutput,
    evaluate: &dyn Fn(&str, CalculationFormat) -> std::result::Result<String, &'static str>,
) -> Result<Option<CalculationApproval>> {
    let (title, result_label) = match output {
        FormulaFillOutput::StoredFormula => ("수식 채우기", "적용할 수식"),
        FormulaFillOutput::PlainValue => ("계산값 채우기", "적용할 계산값"),
    };
    approve_formula(owner, title, "첫 셀의 수식 입력   예: =A1+$A$1", result_label,
        true, evaluate, None, None, None)
}

pub(super) fn approve_stored_formula_edit(
    owner: HWND, initial: &str,
    evaluate: &dyn Fn(&str, CalculationFormat) -> std::result::Result<String, &'static str>,
) -> Result<Option<CalculationApproval>> {
    approve_formula(owner, "왼쪽 저장 수식과 표시 형식 편집", "직접 참조 수식   예: =AVERAGE(A1:A2)",
        "저장값 → 결과", true, evaluate, None, Some(initial), None)
}

fn approve_formula(
    owner: HWND, title: &str, label: &str, result_label: &'static str,
    format_options: bool,
    evaluate: &dyn Fn(&str, CalculationFormat) -> std::result::Result<String, &'static str>,
    compare: Option<&dyn Fn(&str, CalculationFormat, &str) -> Option<bool>>,
    initial_formula: Option<&str>,
    refresh: Option<(&str, &Cell<bool>)>,
) -> Result<Option<CalculationApproval>> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut process)) };
    if thread == 0 || thread != unsafe { GetCurrentThreadId() } || process != std::process::id() {
        return Err(Error::from_hresult(HRESULT::from_win32(1400)));
    }
    let state = DialogState { result_label, evaluate, format_options, compare, initial_formula, preview: RefCell::new(None) };
    let template = native_template(title, label, format_options, refresh.map(|(summary, _)| summary));
    let instance = unsafe { GetModuleHandleW(None)? };
    let answer = unsafe {
        DialogBoxIndirectParamW(Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(),
            Some(owner), Some(dialog_proc), LPARAM((&state as *const DialogState<'_>) as isize))
    };
    match answer {
        n if n == APPLY as isize => Ok(state.preview.into_inner()),
        n if n == CANCEL as isize => Ok(None),
        n if n == REFRESH_STORED as isize && refresh.is_some() => {
            if let Some((_, approved)) = refresh { approved.set(true); }
            Ok(None)
        }
        _ => Err(Error::from_thread()),
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, data: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, data.0) };
        let state = unsafe { &*(data.0 as *const DialogState<'_>) };
        if let Some(formula) = state.initial_formula.filter(|formula| formula.len() <= MAX_UNITS) {
            let wide: Vec<u16> = formula.encode_utf16().chain([0]).collect();
            let _ = unsafe { SetDlgItemTextW(window, FORMULA.into(), PCWSTR(wide.as_ptr())) };
        }
        if let Ok(field) = unsafe { GetDlgItem(Some(window), FORMULA.into()) } {
            unsafe { SendMessageW(field, EM_SETLIMITTEXT, Some(WPARAM(MAX_UNITS)), None) };
        }
        if let Ok(button) = unsafe { GetDlgItem(Some(window), TWO_DECIMALS.into()) } {
            unsafe { SendMessageW(button, BM_SETCHECK, Some(WPARAM(1)), None) };
        }
        return 1;
    }
    if message == WM_CLOSE || message == WM_COMMAND && word.0 == usize::from(CANCEL) {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message == WM_COMMAND && word.0 == usize::from(REFRESH_STORED)
        && unsafe { GetDlgItem(Some(window), REFRESH_STORED.into()) }.is_ok()
    {
        let _ = unsafe { EndDialog(window, REFRESH_STORED as isize) };
        return 1;
    }
    if message != WM_COMMAND || !matches!(word.0 as u16, PREVIEW | APPLY) || word.0 > usize::from(u16::MAX) {
        return 0;
    }
    let pointer = unsafe { GetWindowLongPtrW(window, STATE) } as *const DialogState<'_>;
    let Some(state) = (unsafe { pointer.as_ref() }) else { return 0 };
    let Some(formula) = read_formula(window) else {
        state.preview.replace(None);
        set_result(window, "512자 이하의 수식을 = 기호로 시작하세요.");
        return 1;
    };
    let format = if state.format_options { read_format(window) } else { CalculationFormat::default() };
    if word.0 == usize::from(PREVIEW) {
        match (state.evaluate)(&formula, format) {
            Ok(value) => {
                let comparison = match state.compare.and_then(|compare| compare(&formula, format, &value)) {
                    Some(true) => " · 기존 값과 같음",
                    Some(false) => " · 기존 값과 다름",
                    None => "",
                };
                let displayed = set_result(window, &format!("{}  {value}{comparison}", state.result_label));
                state.preview.replace(displayed.then_some(CalculationApproval { formula, value, format }));
            }
            Err(message) => {
                state.preview.replace(None);
                set_result(window, message);
            }
        }
    } else if state.preview.borrow().as_ref().is_some_and(|preview| preview.formula == formula && preview.format == format) {
        let _ = unsafe { EndDialog(window, APPLY as isize) };
    } else {
        set_result(window, "현재 수식의 결과를 먼저 미리 보세요.");
    }
    1
}

fn read_format(window: HWND) -> CalculationFormat {
    let checked = |id: u16| unsafe { GetDlgItem(Some(window), id.into()) }.ok()
        .is_some_and(|button| unsafe { SendMessageW(button, BM_GETCHECK, None, None) }.0 == 1);
    let precision = if checked(INTEGER) {
        TablePrecision::Integer
    } else if checked(ONE_DECIMAL) {
        TablePrecision::OneDecimal
    } else {
        TablePrecision::TwoDecimals
    };
    CalculationFormat { precision, group_thousands: checked(GROUP_THOUSANDS) }
}

fn read_formula(window: HWND) -> Option<String> {
    let field = unsafe { GetDlgItem(Some(window), FORMULA.into()) }.ok()?;
    let length = unsafe { GetWindowTextLengthW(field) } as usize;
    if !(2..=MAX_UNITS).contains(&length) {
        return None;
    }
    let mut units = vec![0; length + 1];
    let read = unsafe { GetWindowTextW(field, &mut units) } as usize;
    if read != length { return None; }
    let formula = String::from_utf16(&units[..read]).ok()?;
    let formula = formula.trim();
    (formula.starts_with('=') && !formula.chars().any(char::is_control)).then(|| formula.to_owned())
}

fn set_result(window: HWND, text: &str) -> bool {
    let wide: Vec<_> = text.encode_utf16().chain([0]).collect();
    unsafe { SetDlgItemTextW(window, RESULT.into(), PCWSTR(wide.as_ptr())) }.is_ok()
}

fn native_template(title: &str, label: &str, format_options: bool, refresh: Option<&str>) -> Vec<u32> {
    const BUTTON: u16 = 0x80;
    const FIELD: u16 = 0x81;
    const STATIC: u16 = 0x82;
    let offset = if format_options { 23 } else { 0 };
    let mut fields = vec![
        (FORMULA, FIELD, [10, 29, 282, 17], WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32, ""),
        (u16::MAX, STATIC, [10, 12, 282, 12], 0, label),
    ];
    if format_options {
        fields.extend([
            (INTEGER, BUTTON, [10, 53, 40, 14], (WS_GROUP | WS_TABSTOP).0 | BS_AUTORADIOBUTTON as u32, "정수"),
            (ONE_DECIMAL, BUTTON, [52, 53, 76, 14], BS_AUTORADIOBUTTON as u32, "소수 한 자리"),
            (TWO_DECIMALS, BUTTON, [130, 53, 76, 14], BS_AUTORADIOBUTTON as u32, "소수 두 자리"),
            (GROUP_THOUSANDS, BUTTON, [210, 53, 82, 14], (WS_GROUP | WS_TABSTOP).0 | BS_AUTOCHECKBOX as u32, "천 단위 쉼표"),
        ]);
    }
    fields.extend([
        (RESULT, STATIC, [10, 53 + offset, 282, 14], 0, ""),
        (PREVIEW, BUTTON, [90, 75 + offset, 62, 16], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "미리 보기"),
        (APPLY, BUTTON, [160, 75 + offset, 62, 16], WS_TABSTOP.0, "적용"),
        (CANCEL, BUTTON, [230, 75 + offset, 62, 16], WS_TABSTOP.0, "취소"),
    ]);
    if let Some(summary) = refresh {
        fields.extend([
            (STORED_SUMMARY, STATIC, [10, 99 + offset, 282, 28], 0, summary),
            (REFRESH_STORED, BUTTON, [160, 132 + offset, 132, 17], WS_TABSTOP.0, "왼쪽 저장 수식 결과 갱신"),
        ]);
    }
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let height = if refresh.is_some() { 158 } else { 100 };
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, fields.len() as u16, 0, 0, 304, height + offset, 0, 0];
    units.extend(title.encode_utf16().chain([0, 9]));
    units.extend("Segoe UI".encode_utf16().chain([0]));
    for (id, class, bounds, style, text) in fields {
        if units.len() % 2 != 0 { units.push(0); }
        let style = style | (WS_CHILD | WS_VISIBLE).0;
        units.extend([style as u16, (style >> 16) as u16, 0, 0]);
        units.extend(bounds);
        units.extend([id, 0xffff, class]);
        units.extend(text.encode_utf16().chain([0, 0]));
    }
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}
