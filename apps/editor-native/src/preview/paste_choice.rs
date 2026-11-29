use super::Preview;
use jueony_editor_native::FileError;

impl Preview {
    pub(crate) fn common_snippet_selection(&self) -> Option<&str> {
        if !self.can_paste_choice() { return None; }
        let range = self.selected_bytes().ok()??;
        self.text_snapshot().ok()?.text.get(range)
    }

    pub(crate) fn can_paste_choice(&self) -> bool {
        !self.cell_has_focus() && !self.cell_view_active() && !self.has_body_span()
            && !self.block_selection_active() && !self.has_picture_focus()
            && !self.has_rectangle_focus()
            && self.equation_focus.is_none() && self.text_box_focus.is_none() && self.merged_cell.is_none()
            && self.pending_high_surrogate.is_none() && self.selected_bytes().is_ok()
            && self.editor.check_document_edit_policy(self.version).is_ok()
            && matches!(self.view_source(), Ok(_) | Err(FileError::NoFileBinding))
    }

    pub(crate) fn apply_paste_choice(&mut self, text: &str) {
        let anchor = self.selection.anchor().unwrap_or(self.caret);
        let edit = self.editor.paste_body(self.version, anchor, self.caret, text);
        self.apply_edit(edit);
    }
}
