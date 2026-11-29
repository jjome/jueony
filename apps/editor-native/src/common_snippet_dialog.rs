use jueony_editor_native::view_preferences::CommonSnippet;
use windows::{
    Win32::{
        Foundation::{E_FAIL, HINSTANCE, HWND, LPARAM, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::EM_SETLIMITTEXT,
            WindowsAndMessaging::{
                BS_DEFPUSHBUTTON, DS_CENTER, DS_MODALFRAME, DS_SETFONT, DialogBoxIndirectParamW,
                ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_WANTRETURN, EndDialog,
                GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, IDCANCEL, IDOK,
                IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO, MessageBoxW, SendMessageW,
                SetDlgItemTextW, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND,
                WM_INITDIALOG, WS_BORDER, WS_CAPTION, WS_CHILD, WS_POPUP, WS_SYSMENU, WS_TABSTOP,
                WS_VISIBLE, WS_VSCROLL,
            },
        },
    },
    core::{Error, PCWSTR, Result, w},
};

pub(crate) const TITLE: &str = "상용구 편집";
pub(crate) const NAME: u16 = 610;
pub(crate) const TEXT: u16 = 611;
const STATUS: u16 = 612;
pub(crate) const DELETE: u16 = 613;
pub(crate) const DELETE_TITLE: &str = "상용구 삭제 확인";
const FAILED: isize = 3;
const NAME_UNITS: usize = 100;
// An astral character uses two UTF-16 units and a displayed line ending uses CRLF.
const TEXT_UNITS: usize = 16_200;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((2 * size_of::<isize>()) as i32);

pub(crate) enum SnippetRevision {
    Save(CommonSnippet),
    Delete,
}

struct EditState<'a> {
    original: &'a CommonSnippet,
    replacement: Option<CommonSnippet>,
}

pub(crate) fn edit(owner: HWND, original: &CommonSnippet) -> Result<Option<SnippetRevision>> {
    let mut state = EditState { original, replacement: None };
    let template = template();
    let instance = unsafe { GetModuleHandleW(None)? };
    let result = unsafe {
        DialogBoxIndirectParamW(Some(HINSTANCE(instance.0)), template.as_ptr().cast(), Some(owner),
            Some(dialog_proc), LPARAM((&mut state as *mut EditState<'_>) as isize))
    };
    match result {
        response if response == IDOK.0 as isize => state.replacement.map(SnippetRevision::Save).map(Some)
            .ok_or_else(|| Error::from_hresult(E_FAIL)),
        response if response == DELETE as isize => Ok(Some(SnippetRevision::Delete)),
        response if response == IDCANCEL.0 as isize => Ok(None),
        FAILED => Err(Error::from_hresult(E_FAIL)),
        _ => Err(Error::from_thread()),
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let ready = unsafe { (parameter.0 as *const EditState<'_>).as_ref() }
            .is_some_and(|state| initialize(window, state.original).is_ok());
        if !ready { let _ = unsafe { EndDialog(window, FAILED) }; }
        return 1;
    }
    let command = word.0 as u16;
    if message == WM_CLOSE || (message == WM_COMMAND && command == IDCANCEL.0 as u16) {
        let _ = unsafe { EndDialog(window, IDCANCEL.0 as isize) };
        return 1;
    }
    if message != WM_COMMAND || (command != IDOK.0 as u16 && command != DELETE)
        || !unsafe { GetDlgItem(Some(window), i32::from(command)) }.is_ok_and(|button| button.0 as isize == parameter.0)
    {
        return 0;
    }
    let state = unsafe { (GetWindowLongPtrW(window, STATE) as *mut EditState<'_>).as_mut() };
    let Some(state) = state else { return 0 };
    if command == DELETE {
        let question: Vec<_> = format!("‘{}’ 상용구를 삭제할까요?", state.original.name()).encode_utf16().chain([0]).collect();
        let title: Vec<_> = DELETE_TITLE.encode_utf16().chain([0]).collect();
        let answer = unsafe { MessageBoxW(Some(window), PCWSTR(question.as_ptr()), PCWSTR(title.as_ptr()),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING) };
        if answer == IDYES { let _ = unsafe { EndDialog(window, DELETE as isize) }; }
        return 1;
    }
    if let Some(snippet) = read_replacement(window) {
        state.replacement = Some(snippet);
        let _ = unsafe { EndDialog(window, IDOK.0 as isize) };
    } else {
        let _ = unsafe { SetDlgItemTextW(window, i32::from(STATUS), w!("이름과 본문을 확인하세요. 본문은 8,000자·200줄까지 저장할 수 있습니다.")) };
    }
    1
}

fn initialize(window: HWND, original: &CommonSnippet) -> Result<()> {
    let body = original.text().replace('\n', "\r\n");
    for (id, value, limit) in [(NAME, original.name(), NAME_UNITS), (TEXT, body.as_str(), TEXT_UNITS)] {
        let field = unsafe { GetDlgItem(Some(window), i32::from(id))? };
        let units: Vec<_> = value.encode_utf16().chain([0]).collect();
        if units.len() > limit + 1 { return Err(Error::from_hresult(E_FAIL)); }
        unsafe {
            SendMessageW(field, EM_SETLIMITTEXT, Some(WPARAM(limit)), None);
            SetDlgItemTextW(window, i32::from(id), PCWSTR(units.as_ptr()))?;
        }
    }
    Ok(())
}

fn field_value(window: HWND, id: u16, limit: usize) -> Option<String> {
    let field = unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()?;
    let length = usize::try_from(unsafe { GetWindowTextLengthW(field) }).ok()?;
    if length > limit { return None; }
    let mut units = vec![0; length + 1];
    let read = usize::try_from(unsafe { GetWindowTextW(field, &mut units) }).ok()?;
    if read != length { return None; }
    String::from_utf16(&units[..read]).ok()
}

fn read_replacement(window: HWND) -> Option<CommonSnippet> {
    let name = field_value(window, NAME, NAME_UNITS)?;
    let text = field_value(window, TEXT, TEXT_UNITS)?;
    CommonSnippet::new(&name, &text).ok()
}

fn template() -> Vec<u32> {
    const BUTTON: u16 = 0x0080;
    const EDIT: u16 = 0x0081;
    const STATIC: u16 = 0x0082;
    const TAB: u32 = WS_TABSTOP.0;
    let controls = [
        (u16::MAX, STATIC, [10, 12, 48, 12], 0, "이름"),
        (NAME, EDIT, [64, 9, 239, 16], TAB | WS_BORDER.0 | ES_AUTOHSCROLL as u32, ""),
        (u16::MAX, STATIC, [10, 32, 292, 12], 0, "본문"),
        (TEXT, EDIT, [10, 46, 293, 94], TAB | WS_BORDER.0 | WS_VSCROLL.0
            | (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32, ""),
        (STATUS, STATIC, [10, 146, 293, 23], 0, ""),
        (DELETE, BUTTON, [10, 172, 64, 17], TAB, "삭제…"),
        (IDOK.0 as u16, BUTTON, [166, 172, 64, 17], TAB | BS_DEFPUSHBUTTON as u32, "저장"),
        (IDCANCEL.0 as u16, BUTTON, [239, 172, 64, 17], TAB, "취소"),
    ];
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, controls.len() as u16, 0, 0, 313, 199, 0, 0];
    units.extend(TITLE.encode_utf16().chain([0, 9]));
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
