use std::cell::Cell;

use windows::{
    Win32::{
        Foundation::{E_FAIL, E_INVALIDARG, HINSTANCE, HWND, LPARAM, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::EM_SETLIMITTEXT,
            Input::KeyboardAndMouse::EnableWindow,
            WindowsAndMessaging::{
                BS_DEFPUSHBUTTON, DS_CENTER, DS_MODALFRAME, DS_SETFONT, DialogBoxIndirectParamW,
                ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY, ES_WANTRETURN, EndDialog, GetDlgItem,
                GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
                IDCANCEL, IDOK, LB_ADDSTRING, LB_ERR, LB_GETCURSEL, LBN_SELCHANGE, LBS_NOINTEGRALHEIGHT,
                LBS_NOTIFY, SendMessageW, SetDlgItemTextW, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX,
                WM_CLOSE, WM_COMMAND, WM_INITDIALOG, WS_BORDER, WS_CAPTION, WS_CHILD, WS_POPUP,
                WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
            },
        },
    },
    core::{Error, PCWSTR, Result},
};

pub(crate) const CATALOG_TITLE: &str = "기관 양식 업무 템플릿";
pub(crate) const DEFAULTS_TITLE: &str = "기관 기본값 편집";

const WORKSPACE: u16 = 700;
pub(crate) const TEMPLATES: u16 = 701;
const DETAIL: u16 = 702;
pub(crate) const STATUS: u16 = 703;
pub(crate) const FILL: u16 = 704;
pub(crate) const DEFAULTS: u16 = 705;
pub(crate) const VIEW: u16 = 706;
pub(crate) const RELABEL: u16 = 707;
pub(crate) const REGISTER: u16 = 708;
pub(crate) const RELINK: u16 = 709;
pub(crate) const REMOVE: u16 = 710;
pub(crate) const SAMPLE: u16 = 711;
pub(crate) const FILL_IN_TAB: u16 = 712;
pub(crate) const IMPORT_MACRO_FORMS: u16 = 713;
pub(crate) const LINES: u16 = 720;
const LINES_LABEL: u16 = 721;
const LINES_STATUS: u16 = 722;
const CANCEL: u16 = IDCANCEL.0 as u16;
const ACCEPT: u16 = IDOK.0 as u16;
const SELECTED: isize = IDOK.0 as isize;
const FAILED: isize = 3;
// DWLP_USER follows the dialog message result and dialog procedure in window extra data.
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const LINE_UNITS: usize = 16 * 1024;

const STATIC: u16 = 0x0082;
const EDIT: u16 = 0x0081;
const BUTTON: u16 = 0x0080;
const LIST: u16 = 0x0083;
const LABEL: u16 = u16::MAX;
type ControlSpec<'a> = (u16, u16, [u16; 4], u32, &'a str);

/// One catalog line. The dialog shows exactly the text the caller prepared.
pub(crate) struct TemplateRow {
    pub(crate) label: String,
    pub(crate) detail: String,
    /// Whether the registered form file can be read right now.
    pub(crate) usable: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BusinessTemplateAction {
    Register,
    CreateSample,
    ImportMacroForms,
    Fill(usize),
    FillInTab(usize),
    EditDefaults(usize),
    ViewOriginal(usize),
    Relabel(usize),
    Relink(usize),
    Remove(usize),
}

struct Catalog<'a> {
    workspace: &'a str,
    rows: &'a [TemplateRow],
    notice: Option<&'a str>,
    displayed: Cell<Option<usize>>,
    action: Cell<Option<BusinessTemplateAction>>,
}

/// Returns an intent against exactly the caller's immutable template list.
pub(crate) fn show_catalog(
    owner: HWND, workspace: &str, rows: &[TemplateRow], notice: Option<&str>,
) -> Result<Option<BusinessTemplateAction>> {
    check_owner(owner)?;
    let state = Catalog { workspace, rows, notice, displayed: Cell::new(None), action: Cell::new(None) };
    const TAB: u32 = WS_TABSTOP.0;
    const READ_ONLY: u32 = TAB | WS_BORDER.0 | WS_VSCROLL.0 | (ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY) as u32;
    const LIST_STYLE: u32 = TAB | WS_BORDER.0 | WS_VSCROLL.0 | (LBS_NOINTEGRALHEIGHT | LBS_NOTIFY) as u32;
    let controls: [ControlSpec<'_>; 16] = [
        (LABEL, STATIC, [12, 10, 28, 12], 0, "업무"),
        (WORKSPACE, STATIC, [42, 10, 346, 12], 0, ""),
        (TEMPLATES, LIST, [12, 26, 150, 150], LIST_STYLE, ""),
        (DETAIL, EDIT, [170, 26, 218, 150], READ_ONLY, ""),
        (STATUS, STATIC, [12, 180, 376, 12], 0, ""),
        (FILL, BUTTON, [12, 196, 96, 17], TAB, "채워서 사본 저장…"),
        (FILL_IN_TAB, BUTTON, [112, 196, 90, 17], TAB, "채워서 새 탭에 열기…"),
        (DEFAULTS, BUTTON, [206, 196, 84, 17], TAB, "기관 기본값 편집…"),
        (VIEW, BUTTON, [294, 196, 94, 17], TAB, "등록 원본 읽기 전용 열기"),
        (REGISTER, BUTTON, [12, 217, 96, 17], TAB, "새 양식 등록…"),
        (RELINK, BUTTON, [112, 217, 90, 17], TAB, "양식 다시 연결…"),
        (RELABEL, BUTTON, [206, 217, 84, 17], TAB, "이름·기관·종류…"),
        (REMOVE, BUTTON, [294, 217, 94, 17], TAB, "템플릿 삭제…"),
        (SAMPLE, BUTTON, [12, 238, 130, 17], TAB, "합성 연습 양식 만들기…"),
        (IMPORT_MACRO_FORMS, BUTTON, [146, 238, 144, 17], TAB, "매크로 정의 양식 가져오기…"),
        (CANCEL, BUTTON, [318, 238, 70, 17], TAB | BS_DEFPUSHBUTTON as u32, "닫기"),
    ];
    let template = native_template(CATALOG_TITLE, 400, 262, &controls);
    let instance = unsafe { GetModuleHandleW(None)? };
    // The aligned template and the borrowed list live through the synchronous modal loop.
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast(), Some(owner),
            Some(catalog_proc), LPARAM((&state as *const Catalog<'_>) as isize),
        )
    };
    match result {
        SELECTED => state.action.get().map(Some).ok_or_else(|| Error::from_hresult(E_FAIL)),
        result if result == CANCEL as isize => Ok(None),
        FAILED => Err(Error::from_hresult(E_FAIL)),
        _ => Err(Error::from_thread()),
    }
}

unsafe extern "system" fn catalog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let ready = unsafe { (parameter.0 as *const Catalog<'_>).as_ref() }
            .is_some_and(|state| initialize_catalog(window, state).is_ok());
        if !ready {
            let _ = unsafe { EndDialog(window, FAILED) };
        }
        return 1;
    }
    let id = word.0 as u16;
    let notification = (word.0 >> 16) as u32;
    if message == WM_CLOSE || (message == WM_COMMAND && id == CANCEL && notification == 0) {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    let state = unsafe { (GetWindowLongPtrW(window, STATE) as *const Catalog<'_>).as_ref() };
    let Some(state) = state else { return 0 };
    let result = match (id, notification) {
        (TEMPLATES, LBN_SELCHANGE) => refresh_catalog(window, state),
        (REGISTER, 0) => close_with(window, state, BusinessTemplateAction::Register),
        (SAMPLE, 0) => close_with(window, state, BusinessTemplateAction::CreateSample),
        (IMPORT_MACRO_FORMS, 0) => close_with(window, state, BusinessTemplateAction::ImportMacroForms),
        (FILL | FILL_IN_TAB | DEFAULTS | VIEW | RELABEL | RELINK | REMOVE, 0) => choose_displayed(window, state, id),
        _ => return 0,
    };
    if result.is_err() {
        let _ = unsafe { EndDialog(window, FAILED) };
    }
    1
}

fn initialize_catalog(window: HWND, state: &Catalog<'_>) -> Result<()> {
    set_text(window, WORKSPACE, state.workspace)?;
    let list = unsafe { GetDlgItem(Some(window), TEMPLATES.into())? };
    for (index, row) in state.rows.iter().enumerate() {
        let label = terminated(&row.label);
        let added = unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(label.as_ptr() as isize))) };
        if usize::try_from(added.0).ok() != Some(index) {
            return Err(Error::from_hresult(E_FAIL));
        }
    }
    refresh_catalog(window, state)
}

fn selected_row(window: HWND, state: &Catalog<'_>) -> Result<Option<usize>> {
    let list = unsafe { GetDlgItem(Some(window), TEMPLATES.into())? };
    let row = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
    if row == LB_ERR as isize {
        return Ok(None);
    }
    usize::try_from(row).ok().filter(|index| *index < state.rows.len()).map(Some)
        .ok_or_else(|| Error::from_hresult(E_FAIL))
}

fn refresh_catalog(window: HWND, state: &Catalog<'_>) -> Result<()> {
    let index = selected_row(window, state)?;
    let row = index.and_then(|index| state.rows.get(index));
    set_text(window, DETAIL, row.map_or("", |row| row.detail.as_str()))?;
    let status = match row {
        Some(row) if !row.usable => "등록한 양식 파일을 지금 읽을 수 없습니다. ‘양식 다시 연결’로 파일을 다시 지정하세요.",
        Some(_) => "",
        None => state.notice.unwrap_or(if state.rows.is_empty() {
            "등록한 업무 템플릿이 없습니다. ‘새 양식 등록’으로 {{항목}}이 들어 있는 HWP·HWPX 양식을 연결하세요."
        } else {
            "업무 템플릿을 선택하세요."
        }),
    };
    set_text(window, STATUS, status)?;
    for id in [FILL, FILL_IN_TAB, DEFAULTS, VIEW] {
        enable(window, id, row.is_some_and(|row| row.usable))?;
    }
    for id in [RELABEL, RELINK, REMOVE] {
        enable(window, id, row.is_some())?;
    }
    state.displayed.set(index);
    Ok(())
}

fn choose_displayed(window: HWND, state: &Catalog<'_>, command: u16) -> Result<()> {
    let index = selected_row(window, state)?;
    if index != state.displayed.get() {
        // The new row needs its own explicit action after its details become visible.
        return refresh_catalog(window, state);
    }
    let Some(index) = index else { return Ok(()) };
    let usable = state.rows[index].usable;
    let action = match command {
        FILL if usable => BusinessTemplateAction::Fill(index),
        FILL_IN_TAB if usable => BusinessTemplateAction::FillInTab(index),
        DEFAULTS if usable => BusinessTemplateAction::EditDefaults(index),
        VIEW if usable => BusinessTemplateAction::ViewOriginal(index),
        RELABEL => BusinessTemplateAction::Relabel(index),
        RELINK => BusinessTemplateAction::Relink(index),
        REMOVE => BusinessTemplateAction::Remove(index),
        _ => return Ok(()),
    };
    close_with(window, state, action)
}

fn close_with(window: HWND, state: &Catalog<'_>, action: BusinessTemplateAction) -> Result<()> {
    state.action.set(Some(action));
    unsafe { EndDialog(window, SELECTED) }
}

struct LinesState<'a> {
    label: &'a str,
    initial: &'a str,
    edited: Option<String>,
}

/// Edits `항목=값` lines. Cancel, Esc and close return no text.
pub(crate) fn edit_lines(owner: HWND, title: &str, label: &str, initial: &str) -> Result<Option<String>> {
    check_owner(owner)?;
    if initial.encode_utf16().count() > LINE_UNITS || initial.contains('\0') {
        return Err(Error::from_hresult(E_INVALIDARG));
    }
    let mut state = LinesState { label, initial, edited: None };
    const TAB: u32 = WS_TABSTOP.0;
    let controls: [ControlSpec<'_>; 5] = [
        (LINES_LABEL, STATIC, [10, 8, 300, 22], 0, ""),
        (LINES, EDIT, [10, 34, 300, 110], TAB | WS_BORDER.0 | WS_VSCROLL.0
            | (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32, ""),
        (LINES_STATUS, STATIC, [10, 148, 300, 12], 0, ""),
        (ACCEPT, BUTTON, [176, 164, 64, 17], TAB | BS_DEFPUSHBUTTON as u32, "저장"),
        (CANCEL, BUTTON, [246, 164, 64, 17], TAB, "취소"),
    ];
    let template = native_template(title, 320, 188, &controls);
    let instance = unsafe { GetModuleHandleW(None)? };
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast(), Some(owner),
            Some(lines_proc), LPARAM((&mut state as *mut LinesState<'_>) as isize),
        )
    };
    match result {
        SELECTED => state.edited.map(Some).ok_or_else(|| Error::from_hresult(E_FAIL)),
        result if result == CANCEL as isize => Ok(None),
        FAILED => Err(Error::from_hresult(E_FAIL)),
        _ => Err(Error::from_thread()),
    }
}

unsafe extern "system" fn lines_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let ready = unsafe { (parameter.0 as *const LinesState<'_>).as_ref() }
            .is_some_and(|state| initialize_lines(window, state).is_ok());
        if !ready {
            let _ = unsafe { EndDialog(window, FAILED) };
        }
        return 1;
    }
    let id = word.0 as u16;
    let notification = (word.0 >> 16) as u32;
    if message == WM_CLOSE || (message == WM_COMMAND && id == CANCEL && notification == 0) {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message != WM_COMMAND || id != ACCEPT || notification != 0 {
        return 0;
    }
    let state = unsafe { (GetWindowLongPtrW(window, STATE) as *mut LinesState<'_>).as_mut() };
    let Some(state) = state else { return 0 };
    match read_text(window, LINES, LINE_UNITS) {
        Some(text) => {
            state.edited = Some(text);
            let _ = unsafe { EndDialog(window, SELECTED) };
        }
        None => {
            let _ = set_text(window, LINES_STATUS, "입력한 내용이 너무 깁니다. 줄 수와 값을 줄이세요.");
        }
    }
    1
}

fn initialize_lines(window: HWND, state: &LinesState<'_>) -> Result<()> {
    set_text(window, LINES_LABEL, state.label)?;
    let field = unsafe { GetDlgItem(Some(window), LINES.into())? };
    unsafe { SendMessageW(field, EM_SETLIMITTEXT, Some(WPARAM(LINE_UNITS)), None) };
    set_text(window, LINES, state.initial)
}

fn check_owner(owner: HWND) -> Result<()> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut process)) };
    if thread == 0 || thread != unsafe { GetCurrentThreadId() } || process != std::process::id() {
        return Err(Error::from_hresult(E_INVALIDARG));
    }
    Ok(())
}

fn enable(window: HWND, id: u16, enabled: bool) -> Result<()> {
    let control = unsafe { GetDlgItem(Some(window), id.into())? };
    let _ = unsafe { EnableWindow(control, enabled) };
    Ok(())
}

fn terminated(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

fn set_text(window: HWND, id: u16, value: &str) -> Result<()> {
    let units = terminated(value);
    unsafe { SetDlgItemTextW(window, id.into(), PCWSTR(units.as_ptr())) }
}

fn read_text(window: HWND, id: u16, limit: usize) -> Option<String> {
    let field = unsafe { GetDlgItem(Some(window), id.into()) }.ok()?;
    let length = usize::try_from(unsafe { GetWindowTextLengthW(field) }).ok()?;
    if length > limit {
        return None;
    }
    let mut units = vec![0; length + 1];
    let read = usize::try_from(unsafe { GetWindowTextW(field, &mut units) }).ok()?;
    if read != length {
        return None;
    }
    String::from_utf16(&units[..read]).ok()
}

fn native_template(title: &str, width: u16, height: u16, controls: &[ControlSpec<'_>]) -> Vec<u32> {
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, controls.len() as u16, 0, 0, width, height, 0, 0];
    units.extend(title.encode_utf16().chain([0, 9]));
    units.extend("Segoe UI".encode_utf16().chain([0]));
    for &(id, class, bounds, style, text) in controls {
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

    #[test]
    fn n040_template_dialogs_refuse_a_missing_owner() {
        assert!(show_catalog(HWND::default(), "업무", &[], None).is_err());
        assert!(edit_lines(HWND::default(), DEFAULTS_TITLE, "항목=값", "기관명=").is_err());
    }

    #[test]
    fn n040_template_dialog_templates_are_dword_aligned_and_count_their_controls() {
        let controls: [ControlSpec<'_>; 2] = [
            (LABEL, STATIC, [1, 2, 3, 4], 0, "홀"),
            (CANCEL, BUTTON, [5, 6, 7, 8], WS_TABSTOP.0, "닫기"),
        ];
        let template = native_template("제목", 100, 50, &controls);
        let units: Vec<u16> = template.iter().flat_map(|pair| [*pair as u16, (*pair >> 16) as u16]).collect();
        assert_eq!(units[4], 2);
        assert_eq!(&units[7..9], [100, 50]);
        let title: Vec<u16> = "제목".encode_utf16().collect();
        assert_eq!(&units[11..13], title);
        // Header (11), title and its terminator (3), point size (1), "Segoe UI" and its terminator (9).
        // Each control item starts on a DWORD boundary and carries its identifier before the class atom.
        let first = 11 + 3 + 1 + 9;
        assert_eq!(first % 2, 0);
        let style = (WS_CHILD | WS_VISIBLE).0;
        assert_eq!(&units[first..first + 2], [style as u16, (style >> 16) as u16]);
        assert_eq!(&units[first + 4..first + 8], [1, 2, 3, 4]);
        assert_eq!(&units[first + 8..first + 11], [LABEL, 0xffff, STATIC]);
    }
}
