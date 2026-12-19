use super::*;

impl WindowState {
    pub(super) fn edit_selected_object_caption(&self, hwnd: HWND, first: bool) {
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서의 캡션은 편집할 수 없습니다.");
        }
        if !first && self.edit_numbered_caption(hwnd) {
            return;
        }
        let tab = self.active_document_tab();
        let capture = if first { self.preview.borrow().first_table_caption_for_edit() }
            else { self.preview.borrow().selected_caption_for_edit() };
        let Ok(capture) = capture else {
            return self.set_notice(hwnd, if first { "두 문단 캡션이 있는 본문 표의 셀을 선택하세요." }
                else { "기존 캡션이 있는 그림이나 본문 표의 셀을 선택하세요." });
        };
        let input = if first {
            crate::story_dialog::edit_single_line(hwnd, "표 캡션 첫 문단 편집",
                "같은 길이의 글자 하나를 바꾸거나 짧은 영문·숫자 끝에 숫자 하나를 붙입니다.", &capture.original)
        } else { crate::story_dialog::edit_object_caption(hwnd, &capture.original) };
        let edited = match input {
            Ok(Some(edited)) => edited,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if tab != self.active_document_tab() {
            return self.set_notice(hwnd, "선택한 문서 탭이 바뀌어 캡션 편집을 적용하지 않았습니다.");
        }
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "문서 보호가 바뀌어 캡션 편집을 적용하지 않았습니다.");
        }
        let result = if first { self.preview.borrow_mut().apply_first_table_caption_character(capture, &edited) }
            else { self.preview.borrow_mut().apply_selected_caption_text(capture, &edited) };
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(DocumentError::StaleVersion) => self.set_notice(hwnd, "선택한 개체가 바뀌어 캡션 편집을 적용하지 않았습니다."),
            Err(_) if first => self.set_notice(hwnd, "표 캡션 첫 문단의 한 글자 변경을 적용할 수 없습니다."),
            Err(_) => self.set_notice(hwnd, "개체 캡션의 마지막 문단에 변경을 적용할 수 없습니다."),
        }
    }
}
