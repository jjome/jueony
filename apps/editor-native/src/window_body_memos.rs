use super::*;

impl WindowState {
    pub(super) fn find_body_memo(&self, hwnd: HWND) {
        let source = self.preview.borrow().body_insertion();
        let Ok(source) = source else {
            return self.set_notice(hwnd, "본문에 캐럿을 놓고 메모를 찾으세요.");
        };
        let query = crate::story_dialog::edit_single_line(
            hwnd, "본문 메모 찾기", "메모 내용 또는 작성자에 포함된 텍스트", "",
        );
        let _ = unsafe { SetFocus(Some(hwnd)) };
        match query {
            Ok(Some(query)) if !query.trim().is_empty() => {
                if self.preview.borrow().body_insertion() != Ok(source) {
                    return self.set_notice(hwnd, "본문 위치가 바뀌어 메모 찾기를 적용할 수 없습니다.");
                }
                self.navigate_body_memo(hwnd, Some(&query), true);
            }
            Ok(Some(_)) => self.set_notice(hwnd, "찾을 메모 내용이나 작성자를 입력하세요."),
            Ok(None) => {}
            Err(_) => self.set_notice(hwnd, "메모 찾기 창을 열 수 없습니다."),
        }
    }

    pub(super) fn navigate_body_memo(&self, hwnd: HWND, query: Option<&str>, forward: bool) {
        let result = self.preview.borrow_mut().navigate_body_memo(query, forward);
        match result {
            Ok(Some(bounds)) => {
                let _ = unsafe { SetFocus(Some(hwnd)) };
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.reveal_search_match(hwnd, bounds.page_index, [bounds; 2]);
                self.refresh_file_view(hwnd);
            }
            Ok(None) => self.set_notice(hwnd, match query {
                Some(_) => "일치하는 본문 메모가 없습니다.",
                None if forward => "다음 본문 메모가 없습니다.",
                None => "이전 본문 메모가 없습니다.",
            }),
            Err(_) => self.set_notice(hwnd, "본문 메모의 위치를 하나로 확인할 수 없습니다."),
        }
    }

    pub(super) fn delete_body_memo(&self, hwnd: HWND) {
        let target = self.preview.borrow().body_memo_at_caret();
        let Ok(Some((version, memo))) = target else {
            return self.set_notice(hwnd, "삭제할 하나의 본문 메모 위치에 캐럿을 놓으세요.");
        };
        let answer = unsafe {
            MessageBoxW(Some(hwnd), w!("캐럿 위치의 본문 메모를 삭제할까요?"), w!("메모 삭제"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING)
        };
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if answer != IDYES {
            return;
        }
        let result = self.preview.borrow_mut().delete_body_memo(version, memo);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "현재 메모를 삭제할 수 없습니다."),
        }
    }

    pub(super) fn edit_body_memo(&self, hwnd: HWND) {
        let target = self.preview.borrow().body_memo_at_caret();
        let Ok(Some((version, memo))) = target else {
            return self.set_notice(hwnd, "편집할 하나의 본문 메모 위치에 캐럿을 놓으세요.");
        };
        let text = crate::story_dialog::edit_single_line(hwnd, "본문 메모 편집", "캐럿 위치의 메모에 적용", &memo.text);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let text = match text {
            Ok(Some(text)) => text,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "한 줄의 메모 편집 창을 열 수 없습니다."),
        };
        let result = self.preview.borrow_mut().update_body_memo(version, memo, &text);
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "현재 메모에 이 내용을 적용할 수 없습니다."),
        }
    }
}
