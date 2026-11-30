//! N014: the read-only story view of a text box in a direct table cell. The confirmed
//! selection is saved for the clean file, workspace and exact cell owner and offered again
//! when the same box is viewed after reopening.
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
