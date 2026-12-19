//! What the choices of 환경 설정 do in the window: 시작 설정, 붙이기 옵션 단추, 개인 정보 검색 before a save,
//! 검색 기록 지우기 and 입력기 언어 표시.

use super::*;
use crate::clipboard::{ClipboardError, TextClipboard};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, BS_PUSHBUTTON, CreatePopupMenu, DestroyMenu, MF_CHECKED, MF_STRING, PostMessageW, SendMessageW, TPM_NONOTIFY,
    TPM_RETURNCMD, TrackPopupMenu, WINDOW_STYLE, WM_KEYUP, WM_SETFONT, WM_SYSKEYDOWN, WS_CHILD, WS_VISIBLE,
};

const PASTE_BUTTON_ID: usize = 0x2630;

thread_local! {
    /// The 붙이기 옵션 단추 and the document as the paste left it.
    static PASTE_BUTTON: Cell<Option<(isize, DocumentVersion)>> = const { Cell::new(None) };
}

/// The clipboard's text without its look.
struct PlainText(String);

impl TextClipboard for PlainText {
    fn read(&mut self) -> std::result::Result<Option<String>, ClipboardError> {
        Ok(Some(self.0.clone()))
    }

    fn write(&mut self, _text: &str) -> std::result::Result<(), ClipboardError> {
        Err(ClipboardError::UnsupportedFormat)
    }
}

impl WindowState {
    /// 시작 설정: what a Jueony started without a document shows first. A recovered draft goes before it.
    pub(super) fn run_start_setting(&self, hwnd: HWND) {
        let untouched = self.preview.try_borrow().is_ok_and(|preview| preview.file_path().is_none() && !preview.has_unsaved_changes());
        if cfg!(test) || !untouched {
            return;
        }
        let command = match crate::phrases::start_setting() {
            1 => MenuCommand::StartAssistant,
            2 => {
                let last = self.recent_profile.borrow().as_ref().and_then(|profile| profile.existing().ok().flatten())
                    .and_then(|folder| RecentDocuments::open(&folder).ok())
                    .and_then(|store| store.paths().ok())
                    .and_then(|paths| paths.into_iter().next());
                if let Some(path) = last.filter(|path| path.is_file()) {
                    self.open_document_path(hwnd, path);
                }
                return;
            }
            3 => MenuCommand::DocumentMadang,
            _ => return,
        };
        // The window is shown before the dialog opens over it.
        let _ = unsafe { PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(command as usize), LPARAM(0)) };
    }

    /// 붙이기 옵션 단추: a small button beside what was just pasted.
    pub(super) fn show_paste_button(&self, hwnd: HWND) {
        self.drop_paste_button();
        if !crate::phrases::preference(crate::phrases::PASTE_BUTTON) {
            return;
        }
        // The caret's place is right once the pasted page has been painted.
        invalidate(hwnd);
        let _ = unsafe { UpdateWindow(hwnd) };
        let Some(mut point) = self.caret_screen_point(hwnd) else { return };
        if !unsafe { windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut point) }.as_bool() {
            return;
        }
        let scale = |dip: i32| dip * dpi(hwnd) as i32 / 96;
        let made = unsafe {
            CreateWindowExW(WINDOW_EX_STYLE::default(), w!("BUTTON"), w!("붙이기 ▾"), WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_PUSHBUTTON as u32),
                point.x + scale(6), point.y + scale(20), scale(66), scale(24), Some(hwnd),
                Some(HMENU(std::ptr::without_provenance_mut(PASTE_BUTTON_ID))), None, None)
        };
        let Ok(button) = made else { return };
        let font = unsafe { windows::Win32::Graphics::Gdi::GetStockObject(windows::Win32::Graphics::Gdi::DEFAULT_GUI_FONT) };
        unsafe { SendMessageW(button, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1))) };
        PASTE_BUTTON.set(Some((button.0 as isize, self.preview.borrow().document_version())));
    }

    pub(super) fn drop_paste_button(&self) {
        if let Some((button, _)) = PASTE_BUTTON.take() {
            let _ = unsafe { DestroyWindow(HWND(button as *mut c_void)) };
        }
    }

    /// Sees every message of the document window first: a key or click lets the button go, and the
    /// 한/영 key changes the language shown.
    pub(super) fn watch_input(&self, hwnd: HWND, message: &MSG) {
        if message.hwnd != hwnd {
            return;
        }
        if matches!(message.message, WM_KEYDOWN | WM_SYSKEYDOWN | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MOUSEWHEEL) {
            self.drop_paste_button();
        }
        if message.message == WM_KEYUP && matches!(message.wParam.0, 0x15 | 0x19 | 0x20)
            && crate::phrases::preference(crate::phrases::INPUT_LANGUAGE)
        {
            self.refresh_chrome();
        }
    }

    /// A press on the button: keep the look, or paste the text alone.
    pub(super) fn paste_button_command(&self, hwnd: HWND, word: WPARAM, parameter: LPARAM) -> bool {
        let Some((button, version)) = PASTE_BUTTON.get() else { return false };
        if word.0 & 0xFFFF != PASTE_BUTTON_ID || parameter.0 != button {
            return false;
        }
        let mut place = RECT::default();
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowRect(HWND(button as *mut c_void), &mut place) };
        let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return true };
        unsafe {
            let _ = AppendMenuW(menu, MF_STRING | MF_CHECKED, 1, w!("원본 모양 유지(&K)"));
            let _ = AppendMenuW(menu, MF_STRING, 2, w!("텍스트만 붙이기(&T)"));
        }
        let chosen = unsafe { TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, place.left, place.bottom, None, hwnd, None) };
        let _ = unsafe { DestroyMenu(menu) };
        self.drop_paste_button();
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if chosen.0 != 2 || !self.preview.borrow().is_current_version(version) {
            return true;
        }
        let text = WindowsClipboard(hwnd).read().ok().flatten().filter(|text| !text.is_empty());
        let Some(text) = text else {
            self.set_notice(hwnd, "클립보드에 텍스트가 없어 모양만 뺄 수 없습니다.");
            return true;
        };
        self.menu_command(hwnd, WPARAM(MenuCommand::Undo as usize), LPARAM(0));
        self.run_edit_key(hwnd, |preview| preview.clipboard(ClipboardCommand::Paste, &mut PlainText(text)));
        true
    }

    /// 개인 정보 검색 before a save: says how much is in the document; false stops the save.
    pub(super) fn privacy_check_before_save(&self, hwnd: HWND) -> bool {
        if !crate::phrases::preference(crate::phrases::PRIVACY_ON_SAVE) {
            return true;
        }
        let found = self.preview.borrow().privacy_details(&crate::privacy::KINDS, None);
        if found.is_empty() {
            return true;
        }
        let message: Vec<u16> = format!(
            "문서에 보호하지 않은 개인 정보가 {}개 있습니다.\n그대로 저장할까요?\n\n아니요를 고르면 저장하지 않습니다. 보안 › 개인 정보 보호에서 찾아 보호할 수 있습니다.", found.len(),
        ).encode_utf16().chain([0]).collect();
        unsafe { MessageBoxW(Some(hwnd), PCWSTR(message.as_ptr()), w!("개인 정보 검색"), MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING) == IDYES }
    }

    /// 검색 기록 지우기: the queries kept by 찾기 and the 탐색 pane.
    pub(super) fn clear_search_history(&self) {
        self.find_inputs.replace(FindInputs::default());
        self.forget_pane_queries();
    }

    /// The status bar's input field: 문자 입력, or with 입력기 언어 표시 what typing gives now.
    pub(super) fn input_language_field(&self, hwnd: HWND) -> String {
        if !crate::phrases::preference(crate::phrases::INPUT_LANGUAGE) {
            return "문자 입력".to_owned();
        }
        if crate::own_keyboard::choice().on {
            return crate::own_keyboard::layout_name();
        }
        use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
        let language = (unsafe { GetKeyboardLayout(0) }.0 as usize & 0xFFFF) as u16;
        if language != 0x0412 {
            return crate::keyboard_layout::language_name(language);
        }
        windows::core::link!("imm32.dll" "system" fn ImmGetDefaultIMEWnd(hwnd: HWND) -> HWND);
        let method = unsafe { ImmGetDefaultIMEWnd(hwnd) };
        // WM_IME_CONTROL, IMC_GETCONVERSIONMODE; IME_CMODE_NATIVE is the Hangul mode.
        let native = !method.is_invalid() && unsafe { SendMessageW(method, 0x0283, Some(WPARAM(1)), Some(LPARAM(0))) }.0 & 1 != 0;
        if native { "한글".to_owned() } else { "영문".to_owned() }
    }
}
