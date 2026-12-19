//! 각주/미주 in table cells and merged cells (Hangul 2024, 12-17: `InsertFootnote` and
//! `InsertEndnote` with the caret in a cell, a cell merged over columns or one merged over rows
//! put the note there, and the caret walks over its mark as in the body). The cell caret has a
//! place on each side of a mark, as Hangul's (0, 1, 9, 10 over `가[각주]나`): → stops in front of
//! the mark and after it, text typed in front goes in front and text typed after goes after,
//! Delete in front and BackSpace after ask before taking the note away, and Enter in front takes
//! the mark into the new paragraph while Enter after it leaves it.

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

    /// 각주 (Ctrl+N,N) or 미주 (Ctrl+N,E) at the cell caret, as one undo step; the caret stays in
    /// front of the new mark. `None` when the caret is not in a table cell.
    pub(crate) fn add_cell_note(&mut self, kind: BodyNoteKind) -> Option<Result<(), DocumentError>> {
        self.cell_focus?;
        let Some(caret) = self.plain_cell_caret() else {
            return Some(Err(DocumentError::Unsupported));
        };
        Some(self.editor.add_cell_note(self.version, caret, kind).map(|version| {
            self.cancel_pending_input();
            self.publish_cell_caret(version, caret);
        }))
    }

    /// The kind of the 각주/미주 mark standing at the plain cell caret.
    fn cell_note_at_caret(&self) -> Option<BodyNoteKind> {
        let caret = self.plain_cell_caret()?;
        if self.merged_cell.is_some() {
            return None;
        }
        self.editor.cell_notes(self.version, caret.paragraph).ok()?.into_iter()
            .find(|(byte, _)| *byte == caret.byte).map(|(_, kind)| kind)
    }

    /// Whether the plain cell caret stands where a 각주/미주 mark is (it has a place on each side).
    pub(super) fn note_here(&self) -> bool {
        self.cell_note_at_caret().is_some()
    }

    /// The cell caret drawn in front of and after the mark at the caret.
    pub(super) fn cell_note_sides(&self) -> Option<(BodyCaretRect, BodyCaretRect)> {
        let caret = self.plain_cell_caret()?;
        self.editor.cell_note_caret_sides(self.version, caret).ok().flatten()
    }

    /// The 각주/미주 Delete (`back` false, the caret in front of the mark) or BackSpace (`back`,
    /// the caret after it) meets at the cell caret; Hangul asks before taking it (12-17).
    pub(crate) fn cell_note_to_delete(&self, back: bool) -> Option<BodyNoteKind> {
        let kind = self.cell_note_at_caret()?;
        (self.caret_ruby_side()? == back).then_some(kind)
    }

    /// 지움 for the note at the cell caret, as one undo step; the text and caret stay.
    pub(crate) fn delete_cell_note_at_caret(&mut self) -> Result<(), DocumentError> {
        let caret = self.plain_cell_caret().ok_or(DocumentError::InvalidRange)?;
        let version = self.editor.delete_cell_note(self.version, caret)?;
        self.cancel_pending_input();
        self.publish_cell_caret(version, caret);
        Ok(())
    }

    /// The 각주/미주 standing at the plain cell caret, for its box: the version, the caret and the
    /// text of its first paragraph. Hangul 2024 takes the caret into a note it puts in a cell
    /// (12-17/12-18), and Jueony opens the note's box right after putting it there.
    pub(crate) fn cell_note_for_edit(&self) -> Option<(DocumentVersion, BodyNoteKind, CellTextPosition, String)> {
        let kind = self.cell_note_at_caret()?;
        let caret = self.plain_cell_caret()?;
        let text = self.editor.cell_note_text(self.version, caret).ok()?;
        Some((self.version, kind, caret, text))
    }

    /// What the note box gave back for the note at the cell caret, as one undo step; the caret
    /// goes after the mark, as Hangul leaves it. False when nothing changed.
    pub(crate) fn apply_cell_note_text(
        &mut self, version: DocumentVersion, at: CellTextPosition, original: &str, edited: &str,
    ) -> Result<bool, DocumentError> {
        if !self.cell_note_for_edit().is_some_and(|(current, _, caret, text)| current == version && caret == at && text == original) {
            return Err(DocumentError::StaleVersion);
        }
        if original == edited {
            return Ok(false);
        }
        let (bytes, replacement) = story_difference(original, edited);
        let updated = self.editor.replace_cell_note_text(version, at, bytes, replacement)?;
        self.cancel_pending_input();
        self.publish_cell_caret(updated, at);
        self.leave_cell_note();
        Ok(true)
    }

    /// The caret after the note box closes: right after the mark, where Hangul's `CloseEx` leaves
    /// it (12-17: position 9 after `가[각주]`).
    pub(crate) fn leave_cell_note(&mut self) {
        if self.note_here() {
            self.keep_ruby_side(Some(true));
        }
    }

    /// One character erased in a cell right after a 각주/미주 mark — BackSpace after the letter that
    /// follows the mark, or Delete on the mark's back side — leaves the mark (Hangul 2024, 12-18: a
    /// block from the mark's back side over the next letter went without the note). False when no
    /// mark stands at `bytes.start` or something is selected.
    pub(super) fn erase_after_cell_note(&mut self, bytes: std::ops::Range<usize>) -> bool {
        let Some(caret) = self.plain_cell_caret() else { return false };
        let marked = self.editor.cell_notes(self.version, caret.paragraph)
            .is_ok_and(|notes| notes.iter().any(|(byte, _)| *byte == bytes.start));
        if !marked || bytes.is_empty() {
            return false;
        }
        let range = CellTextRange { paragraph: caret.paragraph, bytes };
        let result = self.editor.replace_cell_text_after_marks(self.version, range, "");
        self.cancel_pending_input();
        self.apply_cell_edit(result, None);
        true
    }

    /// Text typed at the cell caret on the back side of a mark goes after it (Hangul 2024, 12-17:
    /// Y typed there in `가[각주]나` gives `가[각주]Y나`); false when the caret is not there.
    pub(super) fn type_after_cell_note(&mut self, bytes: &std::ops::Range<usize>, text: &str) -> bool {
        let Some(cell) = self.cell_focus else { return false };
        if !bytes.is_empty() || bytes.start != cell.caret.byte || text.is_empty() || !self.note_here() || self.caret_ruby_side() != Some(true) {
            return false;
        }
        let Ok((version, caret)) = self.editor.type_after_cell_note(self.version, cell.caret, text) else { return false };
        self.publish_cell_caret(version, caret);
        true
    }

    /// Shift+→ (or ←) starting a block at the plain cell caret: whether it starts on the back
    /// side of a 각주/미주 mark there, as `nested_block_after_mark` records it in a nested cell.
    pub(super) fn note_cell_block_side(&mut self) {
        let after = self.note_here() && self.caret_ruby_side() == Some(true);
        self.cell_block_after_mark = self.plain_cell_caret().filter(|_| after).map(|caret| (self.version, caret));
    }

    /// Whether the cell block from `start` to `end` (one paragraph) was begun on the back side of
    /// a 각주/미주 mark at its start: Enter over it then leaves the mark (12-19), as in a nested cell.
    pub(super) fn cell_block_begun_behind_note(&self, start: CellTextPosition, end: CellTextPosition) -> bool {
        let Some(cell) = self.cell_focus else { return false };
        start.paragraph == end.paragraph && start.byte < end.byte
            && cell.anchor == Some(start.byte) && cell.caret.paragraph == start.paragraph
            && self.cell_block_after_mark == Some((self.version, start))
    }

    /// Delete, BackSpace or typing over a cell block begun on a 각주/미주 mark's back side: the
    /// mark stays and the typed text goes after it (Hangul 2024, 12-18: a block from the mark's
    /// back side over the next letter went without the note). False for any other block.
    pub(super) fn replace_cell_block_after_note(&mut self, bytes: &std::ops::Range<usize>, replacement: &str) -> bool {
        let Some(cell) = self.cell_focus else { return false };
        let Some(anchor) = cell.anchor.filter(|&anchor| anchor != cell.caret.byte) else { return false };
        let start = CellTextPosition { paragraph: cell.caret.paragraph, byte: bytes.start };
        if bytes.is_empty() || anchor != bytes.start || self.cell_block_after_mark != Some((self.version, start)) {
            return false;
        }
        let range = CellTextRange { paragraph: cell.caret.paragraph, bytes: bytes.clone() };
        let result = self.editor.replace_cell_text_after_marks(self.version, range, replacement);
        self.cancel_pending_input();
        self.cell_block_after_mark = None;
        self.apply_cell_edit(result, None);
        if replacement.is_empty() {
            // The caret stays where the block began, on the mark's back side.
            self.keep_ruby_side(Some(true));
        }
        true
    }
}
