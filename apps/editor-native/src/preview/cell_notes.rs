//! 각주 in table cells and merged cells (Hangul 2024, 12-17: `InsertFootnote` with the caret in a
//! cell, a cell merged over columns or one merged over rows puts the footnote there, and the
//! caret walks over its mark as in the body). Jueony's cell caret has one place at the mark, in
//! front of it, as its body caret does: Ctrl+N,N puts a footnote there, text typed there goes in
//! front of the mark, and Delete there asks before taking the footnote away.

use super::*;
use jueony_editor_native::note_editing::BodyNoteKind;

impl Preview {
    /// The plain cell caret (nothing chosen, no cell view), for putting in or taking away a note.
    fn plain_cell_caret(&self) -> Option<CellTextPosition> {
        let cell = self.cell_focus?;
        if self.active_cell_view().is_some() || self.has_ordered_object_selection() || cell.anchor.is_some_and(|anchor| anchor != cell.caret.byte) {
            return None;
        }
        Some(cell.caret)
    }

    /// 각주 (Ctrl+N,N) at the cell caret, as one undo step; the caret stays in front of the new
    /// mark. `None` when the caret is not in a table cell.
    pub(crate) fn add_cell_note(&mut self, kind: BodyNoteKind) -> Option<Result<(), DocumentError>> {
        self.cell_focus?;
        let Some(caret) = self.plain_cell_caret().filter(|_| kind == BodyNoteKind::Footnote) else {
            return Some(Err(DocumentError::Unsupported));
        };
        Some(self.editor.add_cell_footnote(self.version, caret).map(|version| {
            self.cancel_pending_input();
            self.publish_cell_caret(version, caret);
        }))
    }

    /// The 각주/미주 whose mark stands right after the cell caret (Delete in front of it meets it;
    /// Hangul asks before taking it).
    pub(crate) fn cell_note_to_delete(&self) -> Option<BodyNoteKind> {
        let caret = self.plain_cell_caret()?;
        self.editor.cell_notes(self.version, caret.paragraph).ok()?.into_iter()
            .find(|(byte, _)| *byte == caret.byte).map(|(_, kind)| kind)
    }

    /// 지움 for the note right after the cell caret, as one undo step; the text and caret stay.
    pub(crate) fn delete_cell_note_at_caret(&mut self) -> Result<(), DocumentError> {
        let caret = self.plain_cell_caret().ok_or(DocumentError::InvalidRange)?;
        let version = self.editor.delete_cell_note(self.version, caret)?;
        self.cancel_pending_input();
        self.publish_cell_caret(version, caret);
        Ok(())
    }
}
