use jueony_editor_native::view_preferences::{NewDocumentFontChoices, new_document_font_choices};
use windows::{
    Win32::{
        Foundation::{E_FAIL, HINSTANCE, HWND, LPARAM, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            BS_DEFPUSHBUTTON, CBS_DROPDOWNLIST, CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL,
            DS_CENTER, DS_MODALFRAME, DS_SETFONT, DialogBoxIndirectParamW, EndDialog,
            GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, SendMessageW, SetWindowLongPtrW,
            WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG, WS_CAPTION, WS_CHILD,
            WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
        },
    },
    core::{Error, Result},
};

const LANGUAGES: [&str; 7] = ["한글", "라틴", "한자", "일본어", "기타", "기호", "사용자"];
pub(crate) const FIRST_FONT_COMBO: u16 = 680;
pub(crate) const RESET: u16 = 687;
const FAILED: isize = 3;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((2 * size_of::<isize>()) as i32);

pub(crate) enum FontDefaultsChange {
    Apply([u16; 7]),
    Reset,
}

struct DialogState {
    fonts: NewDocumentFontChoices,
    selected: [u16; 7],
}

pub(crate) fn edit(owner: HWND, current: Option<[u16; 7]>) -> std::result::Result<Option<FontDefaultsChange>, String> {
    let fonts = new_document_font_choices().map_err(|_| "빈 문서의 글꼴 목록을 확인할 수 없습니다.".to_owned())?;
    let mut state = DialogState { selected: current.unwrap_or(fonts.template), fonts };
    let template = dialog_template();
    let module = unsafe { GetModuleHandleW(None) }.map_err(dialog_error)?;
    let response = unsafe {
        DialogBoxIndirectParamW(Some(HINSTANCE(module.0)), template.as_ptr().cast(), Some(owner),
            Some(dialog_proc), LPARAM((&mut state as *mut DialogState) as isize))
    };
    match response {
        response if response == IDOK.0 as isize => Ok(Some(FontDefaultsChange::Apply(state.selected))),
        response if response == IDCANCEL.0 as isize => Ok(None),
        response if response == RESET as isize => Ok(Some(FontDefaultsChange::Reset)),
        FAILED => Err("글꼴 기본값을 확인할 수 없습니다.".into()),
        _ => Err(dialog_error(Error::from_thread())),
    }
}

fn dialog_error(error: Error) -> String {
    format!("Windows에서 새 문서 글꼴 기본값 창을 열 수 없습니다. {error}")
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let ready = unsafe { (parameter.0 as *const DialogState).as_ref() }
            .is_some_and(|state| initialize(window, state).is_ok());
        if !ready { let _ = unsafe { EndDialog(window, FAILED) }; }
        return 1;
    }
    let command = word.0 as u16;
    if message == WM_CLOSE || (message == WM_COMMAND && command == IDCANCEL.0 as u16) {
        let _ = unsafe { EndDialog(window, IDCANCEL.0 as isize) };
        return 1;
    }
    if message != WM_COMMAND { return 0; }
    if command == RESET {
        let _ = unsafe { EndDialog(window, RESET as isize) };
        return 1;
    }
    if command != IDOK.0 as u16 { return 0; }
    let state = unsafe { (GetWindowLongPtrW(window, STATE) as *mut DialogState).as_mut() };
    let response = if state.is_some_and(|state| collect_fonts(window, state).is_ok()) { IDOK.0 as isize } else { FAILED };
    let _ = unsafe { EndDialog(window, response) };
    1
}

fn initialize(window: HWND, state: &DialogState) -> Result<()> {
    for (language, fonts) in state.fonts.by_language.iter().enumerate() {
        let combo = unsafe { GetDlgItem(Some(window), i32::from(FIRST_FONT_COMBO) + language as i32)? };
        let row = |id| fonts.iter().position(|(candidate, _)| *candidate == id);
        let selected = row(state.selected[language]).or_else(|| row(state.fonts.template[language])).unwrap_or(0);
        for (index, (_, name)) in fonts.iter().enumerate() {
            let label: Vec<_> = name.encode_utf16().chain([0]).collect();
            let inserted = unsafe { SendMessageW(combo, CB_ADDSTRING, None, Some(LPARAM(label.as_ptr() as isize))) };
            if inserted.0 != index as isize { return Err(Error::from_hresult(E_FAIL)); }
        }
        let activated = unsafe { SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(selected)), None) };
        if activated.0 != selected as isize { return Err(Error::from_hresult(E_FAIL)); }
    }
    Ok(())
}

fn collect_fonts(window: HWND, state: &mut DialogState) -> Result<()> {
    let mut selected = state.selected;
    for (language, (id, choices)) in selected.iter_mut().zip(&state.fonts.by_language).enumerate() {
        let combo = unsafe { GetDlgItem(Some(window), i32::from(FIRST_FONT_COMBO) + language as i32)? };
        let row = unsafe { SendMessageW(combo, CB_GETCURSEL, None, None) }.0;
        *id = choices.get(row as usize).map(|(id, _)| *id).ok_or_else(|| Error::from_hresult(E_FAIL))?;
    }
    state.selected = selected;
    Ok(())
}

fn dialog_template() -> Vec<u32> {
    const BUTTON: u16 = 0x0080;
    const STATIC: u16 = 0x0082;
    const COMBO: u16 = 0x0085;
    let mut fields = Vec::new();
    for (language, label) in LANGUAGES.into_iter().enumerate() {
        let y = 10 + language as u16 * 18;
        fields.push((u16::MAX, STATIC, [10, y + 2, 52, 12], 0, label));
        fields.push((FIRST_FONT_COMBO + language as u16, COMBO, [68, y, 176, 84],
            (WS_TABSTOP | WS_VSCROLL).0 | CBS_DROPDOWNLIST as u32, ""));
    }
    fields.extend([
        (RESET, BUTTON, [10, 145, 88, 16], WS_TABSTOP.0, "템플릿 기본값 복원"),
        (IDOK.0 as u16, BUTTON, [128, 145, 54, 16], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "적용"),
        (IDCANCEL.0 as u16, BUTTON, [190, 145, 54, 16], WS_TABSTOP.0, "취소"),
    ]);
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, fields.len() as u16, 0, 0, 254, 172, 0, 0];
    units.extend("새 문서 글꼴 기본값".encode_utf16().chain([0, 9]));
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
