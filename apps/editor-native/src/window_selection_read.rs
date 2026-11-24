use windows::{
    Win32::{Foundation::HWND, UI::WindowsAndMessaging::{IDOK, MB_DEFBUTTON2, MB_OKCANCEL, MessageBoxW}},
    core::{PCWSTR, w},
};
use super::WindowState;

impl WindowState {
    pub(super) fn confirm_local_selection_read(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        let prepared = self.preview.borrow().review_local_selection_read();
        let Some((review, description)) = prepared else {
            self.set_notice(hwnd, "한 본문 문단에서 1~4,000자를 선택하세요.");
            return;
        };
        if description.contains('\0') {
            self.set_notice(hwnd, "이 본문 범위를 표시할 수 없습니다.");
            return;
        }
        self.file_prompt.set(true);
        let approved = review.respond(show(hwnd, w!("문서 읽기 승인"), &description));
        if let Some(approval) = approved {
            let result = self.preview.borrow().finish_local_selection_read(approval);
            match result {
                Some(text) => { show(hwnd, w!("문서 읽기 결과"), &text); }
                None => self.set_notice(hwnd, "문서나 선택이 바뀌었습니다. 다시 선택하세요."),
            }
        }
        self.file_prompt.set(false);
    }
}

fn show(owner: HWND, title: PCWSTR, text: &str) -> bool {
    let wide: Vec<_> = text.encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(Some(owner), PCWSTR(wide.as_ptr()), title, MB_OKCANCEL | MB_DEFBUTTON2) == IDOK }
}
