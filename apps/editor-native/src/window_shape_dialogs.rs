//! Opens Hangul's 글자 모양 (Alt+L) and 문단 모양 (Alt+T) dialogs for the body text.

use super::*;

impl WindowState {
    pub(super) fn open_character_shape(&self, hwnd: HWND) {
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 입력 조합을 마친 뒤 글자 모양을 바꾸세요.");
        }
        let target = match self.preview.try_borrow().map(|preview| preview.character_shape_target()) {
            Ok(Ok(target)) => target,
            _ => return self.set_notice(hwnd, "글자 모양을 바꿀 본문에 캐럿을 놓으세요."),
        };
        if !self.begin_file_prompt(hwnd) {
            return;
        }
        let result = crate::character_shape_dialog::edit_character_shape(hwnd, target.clone());
        self.end_file_prompt(hwnd);
        if let Some(shape) = result {
            self.run_edit_key(hwnd, |preview| preview.apply_character_shape(&target, &shape));
        }
    }

    pub(super) fn open_paragraph_shape(&self, hwnd: HWND) {
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 입력 조합을 마친 뒤 문단 모양을 바꾸세요.");
        }
        let target = match self.preview.try_borrow().map(|preview| preview.paragraph_shape_target()) {
            Ok(Ok(target)) => target,
            _ => return self.set_notice(hwnd, "문단 모양을 바꿀 본문 문단에 캐럿을 놓으세요."),
        };
        if !self.begin_file_prompt(hwnd) {
            return;
        }
        let result = crate::paragraph_shape_dialog::edit_paragraph_shape(hwnd, target);
        self.end_file_prompt(hwnd);
        if let Some(shape) = result {
            self.run_edit_key(hwnd, |preview| preview.apply_paragraph_shape(&target, &shape));
        }
    }
}
