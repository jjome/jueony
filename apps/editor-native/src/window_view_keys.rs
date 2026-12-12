//! Hangul 2024's 보기 and 도구 keys that open no document dialog: 전체 화면 (Ctrl+G,Z), 모두
//! 아이콘으로 (Ctrl+W,M), 프레젠테이션 실행 (Ctrl+K,P), the dictionaries (Shift+F9, Shift+F6 · F12,
//! Ctrl+F12) and the keyboard layout (Alt+F1, Alt+F2).

use super::*;
use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, DEFAULT_CHARSET, DeleteObject, GetMonitorInfoW, HFONT, HGDIOBJ, LOGFONTW, MONITOR_DEFAULTTONEAREST,
    MONITORINFO, MonitorFromWindow,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BS_PUSHBUTTON, EnumWindows, GetClassNameW, GetWindowPlacement, HWND_TOP, IsWindowVisible, IsZoomed, SW_MINIMIZE,
    SW_SHOWNORMAL, SWP_FRAMECHANGED, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SendMessageW, SetWindowPlacement,
    ShowWindowAsync, WINDOWPLACEMENT, WINDOW_STYLE, WM_SETFONT, WS_CHILD, WS_VISIBLE,
};

/// The child ID of the floating 전체 화면 닫기 button.
const FULL_SCREEN_BUTTON_ID: usize = 0x2610;
/// The button's size and its gap from the document's top right corner, in DIPs.
const BUTTON_SIZE: (f32, f32) = (112.0, 28.0);
const BUTTON_GAP: f32 = 10.0;

/// 전체 화면: the frame to return to and the floating button that leaves it.
pub(super) struct FullScreen {
    placement: WINDOWPLACEMENT,
    button: Option<HWND>,
    font: HFONT,
}

fn scaled(dip: f32, dpi: u32) -> i32 {
    (dip * dpi.max(1) as f32 / 96.0).round() as i32
}

/// Every visible top-level Jueony window, in every Jueony process (Alt+N opens its own).
pub(super) fn jueony_windows() -> Vec<HWND> {
    unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> windows::core::BOOL {
        let mut class = [0_u16; 64];
        let length = unsafe { GetClassNameW(window, &mut class) }.max(0) as usize;
        if unsafe { IsWindowVisible(window) }.as_bool() && String::from_utf16_lossy(&class[..length]) == "JueonyNativeWindow" {
            unsafe { (*(list.0 as *mut Vec<HWND>)).push(window) };
        }
        windows::core::BOOL(1)
    }
    let mut found: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&mut found as *mut Vec<HWND> as isize)) };
    found
}

impl WindowState {
    pub(super) fn is_full_screen(&self) -> bool {
        self.full_screen.try_borrow().is_ok_and(|state| state.is_some())
    }

    /// 전체 화면 (Ctrl+G,Z): the title row, menu row and toolbox give way and the window covers
    /// its monitor; the document tab row and the status bar stay, as in Hangul. The same key or
    /// the floating 전체 화면 닫기 button returns.
    pub(super) fn toggle_full_screen(&self, hwnd: HWND) {
        if self.file_prompt.get() {
            return;
        }
        if self.is_full_screen() {
            self.end_full_screen(hwnd);
            let _ = unsafe { SetFocus(Some(hwnd)) };
            return;
        }
        let mut placement = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        if unsafe { GetWindowPlacement(hwnd, &mut placement) }.is_err() {
            return self.set_notice(hwnd, "창 위치를 읽을 수 없어 전체 화면으로 바꾸지 못했습니다.");
        }
        let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            return self.set_notice(hwnd, "화면 크기를 읽을 수 없어 전체 화면으로 바꾸지 못했습니다.");
        }
        let button = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(), w!("BUTTON"), w!("전체 화면 닫기"),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_PUSHBUTTON as u32), 0, 0, 0, 0, Some(hwnd),
                Some(HMENU(FULL_SCREEN_BUTTON_ID as *mut _)), None, None,
            )
        }.ok();
        let mut face = LOGFONTW { lfHeight: -scaled(12.0, dpi(hwnd)), lfCharSet: DEFAULT_CHARSET, ..Default::default() };
        for (out, unit) in face.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
            *out = unit;
        }
        let font = unsafe { CreateFontIndirectW(&face) };
        if let Some(button) = button {
            unsafe { let _ = SendMessageW(button, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1))); }
        }
        self.full_screen.replace(Some(FullScreen { placement, button, font }));
        let screen = info.rcMonitor;
        unsafe {
            if IsZoomed(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
            }
            let _ = SetWindowPos(
                hwnd, Some(HWND_TOP), screen.left, screen.top, screen.right - screen.left, screen.bottom - screen.top,
                SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );
        }
        self.layout_chrome(hwnd);
        self.refresh_chrome();
        invalidate(hwnd);
        let _ = unsafe { SetFocus(Some(hwnd)) };
    }

    /// Leaves 전체 화면 without a notice: the toggle, and the window closing.
    pub(super) fn end_full_screen(&self, hwnd: HWND) {
        let Some(state) = self.full_screen.try_borrow_mut().ok().and_then(|mut slot| slot.take()) else { return };
        if let Some(button) = state.button {
            if unsafe { GetFocus() } == button {
                let _ = unsafe { SetFocus(Some(hwnd)) };
            }
            let _ = unsafe { DestroyWindow(button) };
        }
        if !state.font.is_invalid() {
            let _ = unsafe { DeleteObject(HGDIOBJ(state.font.0)) };
        }
        unsafe {
            let _ = SetWindowPlacement(hwnd, &state.placement);
            let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        self.layout_chrome(hwnd);
        self.refresh_chrome();
        invalidate(hwnd);
    }

    /// Keeps the floating button at the document's top right corner, below the ruler.
    pub(super) fn place_full_screen_button(&self, owner: HWND, top: i32, document_right: i32) {
        let Some(button) = self.full_screen.try_borrow().ok().and_then(|slot| slot.as_ref().and_then(|state| state.button)) else {
            return;
        };
        let dpi = dpi(owner);
        let (width, height) = (scaled(BUTTON_SIZE.0, dpi), scaled(BUTTON_SIZE.1, dpi));
        let gap = scaled(BUTTON_GAP, dpi);
        let _ = unsafe {
            SetWindowPos(button, Some(HWND_TOP), document_right - width - gap, top + gap, width, height, SWP_NOACTIVATE)
        };
    }

    pub(super) fn full_screen_button_command(&self, hwnd: HWND, word: WPARAM, parameter: LPARAM) -> bool {
        let button = self.full_screen.try_borrow().ok().and_then(|slot| slot.as_ref().and_then(|state| state.button));
        if word.0 & 0xffff != FULL_SCREEN_BUTTON_ID || button.is_none_or(|button| button.0 as isize != parameter.0) {
            return false;
        }
        self.toggle_full_screen(hwnd);
        true
    }

    /// 모두 아이콘으로 (Ctrl+W,M): every Jueony document window goes to the taskbar.
    pub(super) fn minimize_all_windows(&self, hwnd: HWND) {
        let mut windows = jueony_windows();
        if !windows.contains(&hwnd) {
            windows.push(hwnd);
        }
        for window in windows {
            // Another process's window is minimized without waiting for it.
            let _ = unsafe { ShowWindowAsync(window, SW_MINIMIZE) };
        }
    }

    /// 프레젠테이션 실행 (Ctrl+K,P): the pages, full screen, from the one shown. 현재 쪽 편집
    /// (Ctrl+Enter) comes back to the page on screen.
    pub(super) fn run_presentation(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let (count, current) = {
            let preview = self.preview.borrow();
            (preview.page_count().unwrap_or(0), preview.page().map_or(0, |page| page.index))
        };
        if count == 0 {
            return self.set_notice(hwnd, "프레젠테이션으로 보일 쪽이 없습니다.");
        }
        let pages: Vec<u32> = (0..count).collect();
        let source = match self.preview.borrow().hold_pdf_output_source() {
            Ok(source) => source,
            Err(error) => return show_file_error(hwnd, file_error_message(error)),
        };
        let pdf = self.preview.borrow().print_preview_pdf(&pages);
        drop(source);
        let Ok(pdf) = pdf else {
            return self.set_notice(hwnd, "프레젠테이션으로 보일 쪽을 만들 수 없습니다.");
        };
        self.file_prompt.set(true);
        let result = crate::presentation::run(hwnd, pdf, count, current.min(count - 1));
        self.end_file_prompt(hwnd);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        match result {
            Ok(Some(page)) => {
                let moved = {
                    let mut preview = self.preview.borrow_mut();
                    preview.page_start_position(page).and_then(|at| preview.go_to_body_position(at)).map(|()| true)
                };
                match moved {
                    Err(_) => self.set_notice(hwnd, "그 쪽으로 갈 수 없습니다."),
                    moved => self.finish_bookmark_navigation(hwnd, moved),
                }
            }
            Ok(None) => {}
            Err(message) => self.set_notice(hwnd, message),
        }
    }

    /// The selected text, or else the word before the caret: what a dictionary key looks up.
    fn dictionary_word(&self) -> String {
        let Ok(preview) = self.preview.try_borrow() else { return String::new() };
        preview.selected_body_text().or_else(|| {
            let before = preview.text_before_caret().map(|(_, text)| text)?;
            before.split_whitespace().last().map(str::to_owned)
        }).unwrap_or_default().trim().to_owned()
    }

    /// 한자 사전 (Shift+F9): the selection or the word before the caret, looked up in the shipped
    /// Hanja tables.
    pub(super) fn open_hanja_dictionary(&self, hwnd: HWND) {
        if self.file_prompt.get() {
            return;
        }
        let word = self.dictionary_word();
        self.show_hanja_dictionary(hwnd, &word);
    }

    fn show_hanja_dictionary(&self, hwnd: HWND, word: &str) {
        self.file_prompt.set(true);
        crate::hanja_lookup_dialog::show(hwnd, word);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
    }

    /// 한컴 사전 (Shift+F6 · F12) and 유의어/반의어 사전 (Ctrl+F12). Hangul starts its own
    /// dictionary program; Jueony has no Korean, English or thesaurus data, and Windows offers no
    /// offline dictionary to ask, so the window says that and offers the Hanja dictionary and the
    /// Internet dictionary (표준국어대사전 in the browser, only when pressed).
    pub(super) fn open_hancom_dictionary(&self, hwnd: HWND, thesaurus: bool) {
        use crate::hancom_dictionary_dialog::Choice;
        if self.file_prompt.get() {
            return;
        }
        let word = self.dictionary_word();
        self.file_prompt.set(true);
        let chosen = crate::hancom_dictionary_dialog::show(hwnd, &word, thesaurus);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        match chosen {
            Some(Choice::Hanja(word)) => self.show_hanja_dictionary(hwnd, &word),
            Some(Choice::Internet(word)) => {
                if !super::window_google_account::launch_default_browser(hwnd, &crate::dictionary_dialog::lookup_url(&word)) {
                    self.set_notice(hwnd, "브라우저를 열 수 없습니다.");
                }
            }
            None => {}
        }
    }

    /// 글자판 보기 (Alt+F1): the keys of the current input layout in a floating window that leaves
    /// the focus in the document. The key closes it again.
    pub(super) fn show_keyboard_layout(&self, hwnd: HWND) {
        if let Some(view) = self.keyboard_view.get().filter(|view| unsafe { IsWindow(Some(*view)) }.as_bool()) {
            let _ = unsafe { DestroyWindow(view) };
            self.keyboard_view.set(None);
            return;
        }
        match crate::keyboard_layout::open_view(hwnd) {
            Some(view) => self.keyboard_view.set(Some(view)),
            None => self.set_notice(hwnd, "글자판 보기 창을 열 수 없습니다."),
        }
    }

    /// 글자판 바꾸기 (Alt+F2): one of the input layouts Windows already has, for Jueony only.
    pub(super) fn change_keyboard_layout(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        self.file_prompt.set(true);
        let changed = crate::keyboard_layout::choose(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if let Some(name) = changed {
            self.set_notice(hwnd, format!("글자판을 {name}(으)로 바꾸었습니다."));
            if let Some(view) = self.keyboard_view.get() {
                let _ = unsafe { InvalidateRect(Some(view), None, true) };
            }
        }
    }
}
