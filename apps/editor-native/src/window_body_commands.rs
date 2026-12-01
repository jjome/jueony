use super::*;

impl WindowState {
    pub(super) fn insert_page_break(&self, hwnd: HWND) {
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 조합을 마친 뒤 쪽을 나누세요.");
        }
        self.cancel_text_drag(hwnd);
        self.run_body_format_shortcut(hwnd, |preview| {
            if self.document_protection.get() != document_tab_session::TabProtection::Unprotected
                || window_tabs::document_protection(&self.tab_protection_store(), preview.file_path())
                    != document_tab_session::TabProtection::Unprotected
            {
                return;
            }
            if preview.insert_page_break() {
                let mut view = self.view.get();
                view.reset_scroll();
                self.view.set(view);
            }
        });
    }

    pub(super) fn run_character_format(&self, hwnd: HWND, command: CharacterCommand) {
        if self.cell_view_active() {
            return;
        }
        if self.tsf_is_composing() {
            self.set_notice(hwnd, "한글 입력 조합을 마친 뒤 글자 서식을 바꾸세요.");
            return;
        }
        self.run_edit_key(hwnd, |preview| preview.toggle_character_format(command));
    }

    pub(super) fn align_body_paragraph(&self, hwnd: HWND, alignment: ParagraphAlignment) {
        // 글자를 받는 셀 캐럿은 셀 문단을 정렬한다. 캐럿 없는 셀 보기·셀 블록은 받지 않는다.
        let cell_caret = self.cell_has_focus();
        if self.cell_view_active() && !cell_caret {
            return;
        }
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 조합을 마친 뒤 문단을 정렬하세요.");
        }
        self.cancel_text_drag(hwnd);
        if cell_caret {
            return self.apply_cell_alignment_shortcut(hwnd, alignment);
        }
        self.run_edit_key(hwnd, |preview| preview.align_body_paragraph(alignment));
    }

    pub(super) fn navigate_document_page(&self, hwnd: HWND, direction: PageDirection) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        self.cancel_text_drag(hwnd);
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return };
        match preview.browse_page(direction) {
            Ok(true) => {
                let mut view = self.view.get();
                view.reset_scroll();
                self.view.set(view);
            }
            Ok(false) => preview.show_notice(match direction {
                PageDirection::Previous => "첫 쪽입니다.",
                PageDirection::Next => "마지막 쪽입니다.",
            }),
            Err(_) => preview.show_notice("해당 쪽을 표시할 수 없습니다."),
        }
        invalidate(hwnd);
    }
}
