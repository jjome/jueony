use super::*;

impl WindowState {
    pub(super) fn confirm_saved_key_deletion(&self, hwnd: HWND, provider: ProviderId) {
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        let busy = || self.model_session.has_request() || self.model_session.has_review();
        let busy_notice = "진행 중인 AI 요청 또는 편집 검토가 끝난 뒤 저장 키를 삭제하세요.";
        if busy() {
            return self.set_notice(hwnd, busy_notice);
        }
        let label = provider_label(provider);
        let question: Vec<u16> = format!("{label}에 저장된 모델 키를 이 Windows 프로필에서 삭제할까요?")
            .encode_utf16().chain([0]).collect();
        self.file_prompt.set(true);
        let answer = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(question.as_ptr()), w!("저장 모델 키 삭제"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING)
        };
        self.file_prompt.set(false);
        if answer.0 == 0 {
            return self.set_notice(hwnd, "저장 키 삭제 확인 창을 열 수 없습니다.");
        }
        if answer != IDYES {
            return self.set_notice(hwnd, "저장 키 삭제를 취소했습니다.");
        }
        if self.tsf_is_composing() {
            return;
        }
        if busy() {
            return self.set_notice(hwnd, busy_notice);
        }
        match delete_saved_key(provider) {
            Ok(deleted) => {
                let mut preferences = self.model_preferences.borrow_mut();
                let previous = preferences.len();
                preferences.retain(|saved| saved.provider != provider);
                let cleared_session = preferences.len() != previous;
                drop(preferences);
                let outcome = match (deleted, cleared_session) {
                    (true, true) => "저장 키를 삭제하고 이 창의 세션 키를 지웠습니다.",
                    (true, false) => "저장 키를 삭제했습니다.",
                    (false, true) => "저장된 키가 없어 이 창의 세션 키만 지웠습니다.",
                    (false, false) => "저장된 키가 없습니다.",
                };
                self.set_notice(hwnd, format!("{label} {outcome}"));
            }
            Err(error) => self.set_notice(hwnd, format!("{label} 저장 키를 삭제하지 못했습니다. {error}")),
        }
    }
}
