//! N014: edit the single line of a text box two group levels below a root body group.
//! The dialog opens with the selection saved for the read-only nested view, keeps it when the
//! line is confirmed unchanged, and applies a change only after a same-format check and approval.
use super::*;
use jueony_editor_native::view_preferences::text_box_view::NestedGroupTextBoxView;

impl WindowState {
    pub(crate) fn edit_selected_nested_group_text_line(&self, hwnd: HWND) {
        let tab_epoch = self.manual_model_tab_epoch.get();
        let selected = self.current_group_text_box_highlight(hwnd, &self.preview.borrow())
            .filter(|selected| selected.frame.page == 0 && !selected.root_selected)
            .filter(|_| self.active_document_allows_cell_edit());
        let Some(selected) = selected else {
            return self.set_notice(hwnd, "편집할 수 있는 중첩 그룹 안의 한 줄 글상자를 선택하세요.");
        };
        let GroupTextHit::Nested(hit) = selected.hit.clone() else {
            return self.set_notice(hwnd, "편집할 수 있는 중첩 그룹 안의 한 줄 글상자를 선택하세요.");
        };
        let Some(original) = self.selected_nested_group_text_box_view(hwnd, &self.preview.borrow()) else {
            return self.set_notice(hwnd, "중첩 그룹 글상자의 현재 내용을 확인할 수 없습니다.");
        };
        let Ok(source) = self.preview.borrow().view_source() else {
            return self.set_notice(hwnd, "그룹 글상자의 원본 파일을 확인할 수 없습니다.");
        };
        let Some(workspace) = self.model_workspace_environment() else {
            return self.set_notice(hwnd, "현재 업무를 확인할 수 없습니다.");
        };
        let owner = self.preview.borrow().story_view_owner();
        let scope = self.verified_story_view_source();
        let opened = scope.as_ref().and_then(|(_, verified, fingerprint)| {
            let binding = self.document_view.borrow();
            let snapshot = binding.as_ref()?.store.load_nested_group_text_box_view().ok()?;
            let range = snapshot.value().and_then(|saved|
                saved.restore(*fingerprint, verified.generation, selected.frame.page, &hit, &original));
            Some((snapshot, range))
        });
        let is_current = || {
            if unsafe { GetFocus() } != hwnd || self.manual_model_tab_epoch.get() != tab_epoch
                || !self.active_document_allows_cell_edit()
            {
                return false;
            }
            invalidate(hwnd);
            let _ = unsafe { UpdateWindow(hwnd) };
            let preview = self.preview.borrow();
            self.model_workspace_environment().as_ref() == Some(&workspace)
                && Arc::ptr_eq(&owner, &preview.story_view_owner())
                && self.group_paint_frame.get() == Some(selected.frame)
                && self.current_group_frame(hwnd, &preview) == Some(selected.frame)
                && preview.view_source().as_ref() == Ok(&source)
                && !self.model_session.has_request() && !self.model_session.has_review()
                && preview.nested_group_text_view(selected.point.0, selected.point.1).as_ref()
                    .is_some_and(|(current, text)| current == &hit && text == &original)
        };

        // The saved view selection, otherwise the caret recorded by the last edit of this child.
        let initial = opened.as_ref().and_then(|(_, range)| *range)
            .or_else(|| self.preview.borrow().group_draft_range(&GroupTextHit::Nested(hit.clone()), &original));
        self.file_prompt.set(true);
        let input = crate::story_dialog::edit_tracked_group_line(
            hwnd, "중첩 그룹 글상자 한 줄 편집", "원래 줄의 글자 수와 UTF-16 경계를 유지하세요.", &original, initial,
        );
        self.file_prompt.set(false);
        restore_story_owner_focus(hwnd);
        let (edited, range) = match input {
            Ok(result) => result,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let Some(replacement) = edited else { return };
        if replacement == original {
            // An unchanged confirmation keeps the selection like the read-only view.
            if let (Some(range), Some((_, verified, fingerprint)), Some((snapshot, _))) = (range, &scope, opened)
                && is_current() && self.verified_story_view_source() == scope
                && let Some(selection) = NestedGroupTextBoxView::capture(
                    *fingerprint, verified.generation, selected.frame.page, &hit, &original, range)
                && let Some(binding) = self.document_view.borrow().as_ref()
            {
                let _ = binding.store.save_nested_group_text_box_view(&snapshot, selection);
            }
            return;
        }
        if !is_current() {
            return self.set_notice(hwnd, "원본이나 선택이 바뀌어 편집을 적용하지 않았습니다.");
        }
        let staged = self.preview.borrow_mut().replace_nested_group_text_line(
            selected.point, &hit, &original, &replacement, true,
        );
        if staged != Ok(true) {
            return self.set_notice(hwnd, "같은 형식의 사본에서 글상자 변경을 확인할 수 없습니다.");
        }
        let question: Vec<_> = format!("이 중첩 그룹 글상자의 한 줄을 바꿀까요?\n\n기존: {original}\n변경: {replacement}")
            .encode_utf16().chain([0]).collect();
        self.file_prompt.set(true);
        let approved = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(question.as_ptr()), w!("중첩 그룹 글상자 편집 확인"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION)
        };
        self.file_prompt.set(false);
        if approved != IDYES {
            return;
        }
        if !is_current() {
            return self.set_notice(hwnd, "원본이나 선택이 바뀌어 편집을 적용하지 않았습니다.");
        }
        let result = self.preview.borrow_mut().replace_nested_group_text_line(
            selected.point, &hit, &original, &replacement, false,
        );
        match result {
            Ok(true) => {
                if let Some(range) = range {
                    self.preview.borrow_mut().set_group_draft_range(range);
                }
                self.clear_group_text_highlight();
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "중첩 그룹 글상자에 변경을 적용할 수 없습니다."),
        }
    }
}
