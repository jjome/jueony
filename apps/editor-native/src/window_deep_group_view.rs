//! N014: the read-only line view of a text box three or more group levels below a root body
//! group. The confirmed selection is saved for the clean file, workspace, root group, child
//! path and line, and offered again when the same line is viewed after reopening.
use super::*;
use jueony_editor_native::view_preferences::deep_group_text_box_view::DeepGroupTextBoxView;

impl WindowState {
    /// Returns false when no deep group line is selected, so the caller keeps its own path.
    pub(super) fn view_deep_group_text_box(&self, hwnd: HWND) -> bool {
        let Some((hit, text)) = self.preview.borrow().selected_deep_group_text_box_view() else { return false };
        let tab = self.active_document_tab();
        let version = self.preview.borrow().document_version();
        let opened = {
            let binding = self.document_view.borrow();
            binding.as_ref().and_then(|binding| {
                let fingerprint = binding.story_fingerprint(&self.preview.borrow())?;
                let snapshot = binding.store.load_deep_group_text_box_view().ok()?;
                let range = snapshot.value().and_then(|saved| saved.restore(fingerprint, &hit, &text));
                Some((fingerprint, snapshot, range))
            })
        };
        let initial = opened.as_ref().and_then(|(_, _, range)| *range);
        self.file_prompt.set(true);
        let result = crate::story_dialog::inspect_nested_group_text_box(hwnd, &text, initial);
        self.file_prompt.set(false);
        restore_story_owner_focus(hwnd);
        let range = match result {
            Ok(range) => range,
            Err(error) => {
                self.set_notice(hwnd, error.to_string());
                return true;
            }
        };
        // Save only when the same tab, revision and line are still selected.
        let current = tab == self.active_document_tab()
            && self.preview.borrow().document_version() == version
            && self.preview.borrow().selected_deep_group_text_box_view()
                .is_some_and(|(current, line)| current == hit && line == text);
        if let (true, Some(range), Some((fingerprint, snapshot, _))) = (current, range, opened)
            && let Some(selection) = DeepGroupTextBoxView::capture(fingerprint, &hit, &text, range)
        {
            let binding = self.document_view.borrow();
            if let Some(binding) = binding.as_ref() {
                let _ = binding.store.save_deep_group_text_box_view(&snapshot, selection);
            }
        }
        true
    }
}

impl WindowState {
    /// N014·G091: edits the selected deep group line. The dialog opens with the saved view
    /// selection or the caret recorded by the last edit of this line, keeps the view selection
    /// when the line is confirmed unchanged, and applies a change only after a same-format check
    /// and approval. Returns false when no deep group line is selected.
    pub(crate) fn edit_selected_deep_group_text_line(&self, hwnd: HWND) -> bool {
        let Some((hit, original)) = self.preview.borrow().selected_deep_group_text_box_view() else { return false };
        let Some(point) = self.preview.borrow().selected_deep_group_point() else { return false };
        if !self.active_document_allows_cell_edit() {
            self.set_notice(hwnd, "이 문서에서는 깊은 그룹 글상자를 편집할 수 없습니다.");
            return true;
        }
        let tab = self.active_document_tab();
        let version = self.preview.borrow().document_version();
        let owner = self.preview.borrow().story_view_owner();
        let opened = {
            let binding = self.document_view.borrow();
            binding.as_ref().and_then(|binding| {
                let fingerprint = binding.story_fingerprint(&self.preview.borrow())?;
                let snapshot = binding.store.load_deep_group_text_box_view().ok()?;
                let range = snapshot.value().and_then(|saved| saved.restore(fingerprint, &hit, &original));
                Some((fingerprint, snapshot, range))
            })
        };
        let initial = opened.as_ref().and_then(|(_, _, range)| *range)
            .or_else(|| self.preview.borrow().deep_group_draft_range(&hit, &original));
        self.file_prompt.set(true);
        let input = crate::story_dialog::edit_tracked_group_line(
            hwnd, "깊은 그룹 글상자 한 줄 편집", "원래 줄의 글자 수와 UTF-16 경계를 유지하세요.", &original, initial,
        );
        self.file_prompt.set(false);
        restore_story_owner_focus(hwnd);
        let (edited, range) = match input {
            Ok(result) => result,
            Err(error) => {
                self.set_notice(hwnd, error.to_string());
                return true;
            }
        };
        let Some(replacement) = edited else { return true };
        let is_current = || {
            let preview = self.preview.borrow();
            tab == self.active_document_tab() && Arc::ptr_eq(&owner, &preview.story_view_owner())
                && preview.document_version() == version && self.active_document_allows_cell_edit()
                && preview.selected_deep_group_text_box_view().is_some_and(|(current, line)| current == hit && line == original)
        };
        if replacement == original {
            // An unchanged confirmation keeps the selection like the read-only view.
            if let (true, Some(range), Some((fingerprint, snapshot, _))) = (is_current(), range, opened)
                && let Some(selection) = DeepGroupTextBoxView::capture(fingerprint, &hit, &original, range)
                && let Some(binding) = self.document_view.borrow().as_ref()
            {
                let _ = binding.store.save_deep_group_text_box_view(&snapshot, selection);
            }
            return true;
        }
        if !is_current() {
            self.set_notice(hwnd, "원본이나 선택이 바뀌어 편집을 적용하지 않았습니다.");
            return true;
        }
        let staged = self.preview.borrow_mut().replace_deep_group_text_line(point, &hit, &original, &replacement, true);
        if staged != Ok(true) {
            self.set_notice(hwnd, "같은 형식의 사본에서 글상자 변경을 확인할 수 없습니다.");
            return true;
        }
        let question: Vec<_> = format!("이 깊은 그룹 글상자의 한 줄을 바꿀까요?\n\n기존: {original}\n변경: {replacement}")
            .encode_utf16().chain([0]).collect();
        self.file_prompt.set(true);
        let approved = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(question.as_ptr()), w!("깊은 그룹 글상자 편집 확인"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION)
        };
        self.file_prompt.set(false);
        if approved != IDYES {
            return true;
        }
        if !is_current() {
            self.set_notice(hwnd, "원본이나 선택이 바뀌어 편집을 적용하지 않았습니다.");
            return true;
        }
        let result = self.preview.borrow_mut().replace_deep_group_text_line(point, &hit, &original, &replacement, false);
        match result {
            Ok(true) => {
                if let Some(range) = range {
                    self.preview.borrow_mut().set_group_draft_range(range);
                }
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "깊은 그룹 글상자에 변경을 적용할 수 없습니다."),
        }
        true
    }
}
