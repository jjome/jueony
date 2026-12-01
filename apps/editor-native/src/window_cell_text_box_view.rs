//! N014: the read-only story view of a text box in a direct table cell. The confirmed
//! selection is saved for the clean file, workspace and exact cell owner and offered again
//! when the same box is viewed or its last paragraph is edited after reopening.
use super::*;
use jueony_editor_native::view_preferences::cell_text_box_view::CellTextBoxView;

impl WindowState {
    /// Returns false when no supported cell text box is selected, so the caller keeps its own path.
    pub(super) fn view_cell_text_box(&self, hwnd: HWND) -> bool {
        let Some((owner, text)) = self.preview.borrow().selected_cell_text_box_view() else { return false };
        let tab = self.active_document_tab();
        let version = self.preview.borrow().document_version();
        let opened = {
            let binding = self.document_view.borrow();
            binding.as_ref().and_then(|binding| {
                let fingerprint = binding.story_fingerprint(&self.preview.borrow())?;
                let snapshot = binding.store.load_cell_text_box_view().ok()?;
                let range = snapshot.value().and_then(|saved| saved.restore(fingerprint, owner, &text));
                Some((fingerprint, snapshot, range))
            })
        };
        let initial = opened.as_ref().and_then(|(_, _, range)| *range);
        let result = crate::story_dialog::inspect_cell_text_box(hwnd, &text, initial);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let range = match result {
            Ok(range) => range,
            Err(error) => {
                self.set_notice(hwnd, error.to_string());
                return true;
            }
        };
        // Save only when the same tab, revision, owner and story are still shown.
        let current = tab == self.active_document_tab()
            && self.preview.borrow().document_version() == version
            && self.preview.borrow().selected_cell_text_box_view().is_some_and(|(current, story)| current == owner && story == text);
        if let (true, Some(range), Some((fingerprint, snapshot, _))) = (current, range, opened)
            && let Some(selection) = CellTextBoxView::capture(fingerprint, owner, &text, range)
        {
            let binding = self.document_view.borrow();
            if let Some(binding) = binding.as_ref() {
                let _ = binding.store.save_cell_text_box_view(&snapshot, selection);
            }
        }
        true
    }
}

impl WindowState {
    /// N014·G091: edits the last paragraph of the selected cell text box. The dialog opens with
    /// the unsaved draft range, or with the saved read-only selection when it lies inside the
    /// last paragraph. Returns false when no supported cell text box is selected.
    pub(crate) fn edit_selected_cell_text_box(&self, hwnd: HWND) -> bool {
        let Some(capture) = self.preview.borrow().selected_cell_text_box_for_edit() else { return false };
        let Some((_, joined)) = self.preview.borrow().selected_cell_text_box_view() else { return false };
        let tab = self.active_document_tab();
        let owner = self.preview.borrow().story_view_owner();
        let prefix = capture.view_prefix();
        let opened = {
            let binding = self.document_view.borrow();
            binding.as_ref().and_then(|binding| {
                let fingerprint = binding.story_fingerprint(&self.preview.borrow())?;
                let snapshot = binding.store.load_cell_text_box_view().ok()?;
                let range = snapshot.value().and_then(|saved| saved.restore(fingerprint, capture.owner, &joined));
                Some((fingerprint, snapshot, range))
            })
        };
        let saved = opened.as_ref().and_then(|(_, _, range)| *range)
            .filter(|&(anchor, focus)| anchor.min(focus) >= prefix)
            .map(|(anchor, focus)| (anchor - prefix, focus - prefix));
        let initial = self.preview.borrow().cell_text_box_draft_range(&capture).or(saved);
        let (edited, range) = match crate::story_dialog::edit_text_box(hwnd, &capture.original, initial, true) {
            Ok(result) => result,
            Err(error) => {
                self.set_notice(hwnd, error.to_string());
                return true;
            }
        };
        if tab != self.active_document_tab() || !Arc::ptr_eq(&owner, &self.preview.borrow().story_view_owner()) {
            self.set_notice(hwnd, "선택한 문서 탭이 바뀌어 글상자 편집을 적용하지 않았습니다.");
            return true;
        }
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(edited) = edited else { return true };
        if edited == capture.original {
            // An unchanged confirmation keeps the selection like the read-only view.
            let current = self.preview.borrow().selected_cell_text_box_for_edit().as_ref() == Some(&capture);
            if let (true, Some((anchor, focus)), Some((fingerprint, snapshot, _))) = (current, range, opened)
                && let Some(selection) = CellTextBoxView::capture(fingerprint, capture.owner, &joined, (anchor + prefix, focus + prefix))
                && let Some(binding) = self.document_view.borrow().as_ref()
            {
                let _ = binding.store.save_cell_text_box_view(&snapshot, selection);
            }
            return true;
        }
        let result = self.preview.borrow_mut().apply_selected_cell_text_box_text(&capture, &edited);
        match result {
            Ok(true) => {
                let mut preview = self.preview.borrow_mut();
                if let Some(range) = range {
                    preview.remember_cell_text_box_draft(capture.owner, range);
                }
                self.sync_active_tsf(&mut preview);
                drop(preview);
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "선택한 표 셀 글상자에 변경을 적용할 수 없습니다."),
        }
        true
    }
}
