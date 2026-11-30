use super::*;

impl WindowState {
    pub(super) fn edit_body_input_field(&self, hwnd: HWND) {
        let cell = self.preview.borrow().cell_input_field_view()
            .map(|(focus, value)| (focus, value.to_owned()));
        if let Some((focus, value)) = cell {
            let tab = self.active_document_tab();
            let opened = self.open_cell_input_field_view(&focus);
            let initial = opened.as_ref().and_then(|view| view.range).unwrap_or(focus.range);
            let selected = crate::story_dialog::inspect_cell_input_field(hwnd, &value, initial);
            if self.active_document_tab() == tab {
                let _ = unsafe { SetFocus(Some(hwnd)) };
                match selected {
                    Ok(Some(range)) => {
                        let captured = self.preview.borrow_mut().capture_cell_input_field_view(&focus, &value, range);
                        if let (true, Some(opened)) = (captured, opened) {
                            if self.persist_cell_input_field_view(opened, &focus, range).is_err() {
                                self.set_notice(hwnd, "누름틀 선택 위치를 저장할 수 없습니다.");
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(_) => self.set_notice(hwnd, "표 셀 누름틀 값 보기 창을 열 수 없습니다."),
                }
            }
            return;
        }
        let target = self.preview.borrow().input_field_at_caret();
        let Ok(Some((version, field))) = target else {
            return self.set_notice(hwnd, "편집할 하나의 본문 누름틀에 캐럿을 놓으세요.");
        };
        let label = field.name.as_deref().unwrap_or("현재 본문 누름틀");
        let opened = self.open_input_field_view(version, &field);
        let value = crate::story_dialog::edit_tracked_single_line(
            hwnd, "누름틀 값 편집", label, &field.value, opened.as_ref().map(|view| view.range),
        );
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let value = match value {
            Ok((value, range)) => {
                if let (Some(opened), Some(range)) = (opened, range) {
                    self.persist_input_field_view(opened, version, &field, range);
                }
                let Some(value) = value else { return };
                value
            }
            Err(_) => return self.set_notice(hwnd, "누름틀 값 편집 창을 열 수 없습니다."),
        };
        let result = self.preview.borrow_mut().replace_input_field_value(version, field, &value);
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "현재 누름틀에 이 값을 적용할 수 없습니다."),
        }
    }
}
