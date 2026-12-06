use super::*;

impl WindowState {
    /// Hangul's 누름틀 넣기: an empty field with a prompt at the caret, ready to fill in.
    pub(super) fn insert_body_input_field(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let result = self.preview.borrow_mut().insert_input_field("여기에 내용을 입력하세요.");
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, "누름틀을 넣었습니다. 누름틀 바로 옆을 뺀 나머지 글자는 그대로 입력할 수 있습니다.");
                self.refresh_file_view(hwnd);
                // The caret sits in the new field, so its value can be typed straight away.
                self.edit_body_input_field(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "본문의 이 위치에는 누름틀을 넣을 수 없습니다. 선택을 풀고 본문 문단에 커서를 놓으세요."),
        }
    }

    /// Hangul's 양식 개체 menu: puts a 명령 단추 (0), 선택 상자 (1), 콤보 상자 (2), 라디오 단추 (3)
    /// or 입력 상자 (4) at the caret.
    pub(super) fn insert_body_form_object(&self, hwnd: HWND, kind: u8) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let name = ["명령 단추", "선택 상자", "콤보 상자", "라디오 단추", "입력 상자"][usize::from(kind.min(4))];
        let result = self.preview.borrow_mut().insert_form_object(kind);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, &format!("{name}를 넣었습니다."));
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, &format!("본문의 이 위치에는 {name}를 넣을 수 없습니다. 선택을 풀고 본문 문단에 커서를 놓으세요.")),
        }
    }

    /// Hangul's 새 번호로 시작: asks which numbering restarts and from which number.
    pub(super) fn insert_body_new_number(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        self.file_prompt.set(true);
        let choice = crate::new_number_dialog::choose_new_number(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some((kind, start)) = choice else { return };
        let name = ["쪽 번호", "각주 번호", "미주 번호", "그림 번호", "표 번호", "수식 번호"][usize::from(kind.min(5))];
        let result = self.preview.borrow_mut().insert_new_number(kind, start);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, &format!("{name}를 {start}부터 새로 시작합니다."));
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 위치에는 새 번호를 넣을 수 없습니다. 선택을 풀고 본문 문단에 커서를 놓으세요."),
        }
    }

    /// Hangul's 하이퍼링크: asks what to show and where it leads, then links it at the caret.
    pub(super) fn insert_body_hyperlink(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let selected = self.preview.borrow().selected_body_text().unwrap_or_default();
        self.file_prompt.set(true);
        let choice = crate::hyperlink_dialog::choose_hyperlink(hwnd, &selected);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(choice) = choice else { return };
        let result = self.preview.borrow_mut().insert_hyperlink(&choice.display, &choice.address);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, &format!("{} 주소로 하이퍼링크를 넣었습니다.", choice.address));
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 위치에는 하이퍼링크를 넣을 수 없습니다. 본문 한 문단 안에서 누름틀이나 다른 링크와 떨어진 곳을 고르세요."),
        }
    }

    /// Hangul's 새 메모: asks for the memo text and attaches it at the caret.
    pub(super) fn insert_body_memo(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if self.preview.borrow().body_insertion().is_err() {
            return self.set_notice(hwnd, "메모는 선택을 풀고 본문 문단에 커서를 놓은 뒤 넣을 수 있습니다.");
        }
        self.file_prompt.set(true);
        let text = crate::story_dialog::edit_single_line(hwnd, "새 메모", "메모 내용", "");
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let text = match text {
            Ok(Some(text)) if !text.trim().is_empty() => text,
            Ok(_) => return,
            Err(_) => return self.set_notice(hwnd, "새 메모 창을 열 수 없습니다."),
        };
        let result = self.preview.borrow_mut().insert_memo(text.trim());
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, "메모를 넣었습니다. 메모 바로 옆을 뺀 나머지 글자는 그대로 입력할 수 있습니다.");
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "본문의 이 위치에는 메모를 넣을 수 없습니다."),
        }
    }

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
