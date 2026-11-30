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
