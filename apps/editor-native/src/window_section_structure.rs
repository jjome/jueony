use super::*;

impl WindowState {
    pub(super) fn insert_section_break(&self, hwnd: HWND) {
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 조합을 마친 뒤 구역을 나누세요.");
        }
        self.cancel_text_drag(hwnd);
        self.run_edit_key(hwnd, |preview| {
            if preview.insert_section_break() {
                let mut view = self.view.get();
                view.reset_scroll();
                self.view.set(view);
            }
        });
    }

    pub(super) fn merge_body_section(&self, hwnd: HWND) {
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 조합을 마친 뒤 구역을 합치세요.");
        }
        self.cancel_text_drag(hwnd);
        self.run_edit_key(hwnd, |preview| {
            if preview.merge_current_body_section() {
                let mut view = self.view.get();
                view.reset_scroll();
                self.view.set(view);
            }
        });
    }

    pub(super) fn apply_section_columns(&self, hwnd: HWND, count: u8, gap: jueony_editor_native::PageLength) {
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 조합을 마친 뒤 단을 설정하세요.");
        }
        self.cancel_text_drag(hwnd);
        self.run_edit_key(hwnd, |preview| preview.apply_section_columns(count, gap));
    }
}
