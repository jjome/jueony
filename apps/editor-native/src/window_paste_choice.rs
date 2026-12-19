use super::{HWND, LPARAM, PREVIOUS_KEY_STATE, WPARAM, WM_KEYDOWN, WindowState, pressed};
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{VK_CONTROL, VK_MENU, VK_RMENU, VK_SHIFT, VK_V},
    WindowsAndMessaging::WM_SYSKEYDOWN,
};

pub(super) fn paste_choice_shortcut(message: u32, input: WPARAM) -> bool {
    matches!(message, WM_KEYDOWN | WM_SYSKEYDOWN)
        && input.0 == usize::from(VK_V.0)
        && pressed(VK_CONTROL.0) && pressed(VK_MENU.0)
        && !pressed(VK_SHIFT.0) && !pressed(VK_RMENU.0)
}

impl WindowState {
    pub(super) fn handle_paste_choice(&self, hwnd: HWND, message: u32, input: WPARAM, state: LPARAM) -> bool {
        if !paste_choice_shortcut(message, input) { return false; }
        if state.0 & PREVIOUS_KEY_STATE == 0 { self.open_paste_choice(hwnd); }
        true
    }

    pub(super) fn open_paste_choice(&self, hwnd: HWND) {
        // Tests that drive the window keep the text window their stand-in clipboard fills.
        if !cfg!(test) {
            return self.open_paste_special(hwnd);
        }
        if self.file_prompt.get() || self.tsf_is_composing() { return; }
        let Some(target) = self.capture_formatting_target(hwnd) else { return };
        let mut ready = false;
        self.run_body_format_shortcut(hwnd, |preview| {
            ready = self.formatting_target_matches(preview, &target) && preview.can_paste_choice();
        });
        if !ready { return; }
        // Hangul opens no 골라 붙이기 over an empty clipboard. Only the format count is read.
        if !paste_choice_opens(clipboard_format_count()) { return; }

        let initial = match paste_choice_clipboard(hwnd) {
            Ok(text) => text.unwrap_or_default(),
            Err(_) => return self.set_notice(hwnd, "클립보드의 Unicode 텍스트를 읽을 수 없습니다."),
        };
        self.file_prompt.set(true);
        let chosen = crate::story_dialog::edit_paste_choice_text(hwnd, &initial);
        self.file_prompt.set(false);
        let text = match chosen {
            Ok(Some(text)) if !text.is_empty() => text,
            Ok(_) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        self.run_body_format_shortcut(hwnd, |preview| {
            if self.formatting_target_matches(preview, &target) && preview.can_paste_choice() {
                preview.apply_paste_choice(&text);
            } else {
                preview.show_notice("골라 붙이기를 열었을 때의 대상이 변경되었습니다.");
            }
        });
    }
}

/// Whether 골라 붙이기 opens over a clipboard holding `formats` formats.
pub(super) fn paste_choice_opens(formats: i32) -> bool {
    formats > 0
}

/// How many formats the clipboard holds; the clipboard is neither opened nor changed.
#[cfg(not(test))]
fn clipboard_format_count() -> i32 {
    unsafe { windows::Win32::System::DataExchange::CountClipboardFormats() }
}

/// A test clipboard holds a format exactly when a synthetic text is set.
#[cfg(test)]
fn clipboard_format_count() -> i32 {
    let synthetic = SYNTHETIC_PASTE_CHOICE.take();
    let count = i32::from(synthetic.is_some());
    SYNTHETIC_PASTE_CHOICE.set(synthetic);
    count
}

#[cfg(not(test))]
fn paste_choice_clipboard(hwnd: HWND) -> Result<Option<String>, crate::clipboard::ClipboardError> {
    use crate::clipboard::{TextClipboard, WindowsClipboard};
    WindowsClipboard(hwnd).read()
}

#[cfg(test)]
fn paste_choice_clipboard(_: HWND) -> Result<Option<String>, crate::clipboard::ClipboardError> {
    SYNTHETIC_PASTE_CHOICE.take().unwrap_or(Ok(None))
}

#[cfg(test)]
thread_local! {
    static SYNTHETIC_PASTE_CHOICE: std::cell::Cell<Option<Result<Option<String>, crate::clipboard::ClipboardError>>> =
        const { std::cell::Cell::new(None) };
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_paste_choice_test.rs"]
mod tests;

#[cfg(test)]
mod empty_clipboard_tests {
    use super::*;

    #[test]
    fn an_empty_clipboard_opens_no_paste_choice() {
        assert!(!paste_choice_opens(0));
        assert!(paste_choice_opens(1));
        assert_eq!(clipboard_format_count(), 0, "no synthetic text");
        SYNTHETIC_PASTE_CHOICE.set(Some(Ok(Some("글자".into()))));
        assert_eq!(clipboard_format_count(), 1);
        assert_eq!(paste_choice_clipboard(HWND::default()), Ok(Some("글자".into())), "counting leaves the text");
    }
}
