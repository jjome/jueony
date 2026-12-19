//! 각주/미주 in a cell of a table inside a table cell (Hangul 2024, 12-18: `InsertFootnote` with the
//! caret in an inner cell puts the note in that inner cell paragraph and takes the caret into it).
//! The nested cell caret works around the mark as a table cell's does: it has a place on each side
//! of it, text typed in front goes in front and text typed after goes after, Delete in front and
//! BackSpace after ask before taking the note away, and a new note's box opens right after it goes
//! in.

use super::*;
use jueony_editor_native::note_editing::BodyNoteKind;
use jueony_editor_native::NestedCellAddress;

impl Preview {
    /// The 각주/미주 mark at the nested cell caret (nothing selected): its kind.
    fn nested_note_at_caret(&self) -> Option<BodyNoteKind> {
        let (address, byte) = self.nested_overlap_caret()?;
        self.editor.nested_cell_notes(self.version, &address).ok()?.into_iter()
            .find(|(at, _)| *at == byte).map(|(_, kind)| kind)
    }

    /// The caret drawn on each side of the mark at the nested cell caret.
    fn nested_note_sides(&self) -> Option<(BodyCaretRect, BodyCaretRect)> {
        self.nested_note_at_caret()?;
        let focus = self.active_cell_view()?;
        let drawn = self.editor.cell_view_resolver(self.version).ok()?.caret(&focus.path, focus.location)?;
        self.editor.note_mark_caret_sides(self.version, drawn).ok().flatten()
    }

    /// Whether the nested cell caret is after (`true`) or in front of (`false`) the mark at its
    /// position: the side its drawn caret is on.
    pub(crate) fn nested_note_side(&self) -> Option<bool> {
        let (before, after) = self.nested_note_sides()?;
        let drawn = self.active_cell_view()?.caret?;
        Some((drawn.x - after.x).abs() <= (drawn.x - before.x).abs())
    }

    /// Puts the nested cell caret on one side of the mark at its position; false when none is
    /// there.
    pub(super) fn set_nested_note_side(&mut self, after: bool) -> bool {
        let Some((before, behind)) = self.nested_note_sides() else { return false };
        let version = self.version;
        let Some(focus) = self.cell_view.as_mut().filter(|focus| focus.version == version) else { return false };
        focus.caret = Some(if after { behind } else { before });
        true
    }

    /// ← and → cross a mark in a nested cell in two steps, as in a table cell (12-17: 0, 1, 9, 10
    /// over `가[각주]나`). True when the key only changed sides.
    pub(super) fn step_across_nested_note(&mut self, right: bool) -> bool {
        match (right, self.nested_note_side()) {
            (true, Some(false)) => self.set_nested_note_side(true),
            (false, Some(true)) => self.set_nested_note_side(false),
            _ => false,
        }
    }

    /// A click that put the nested cell caret where a mark is leaves it on the side clicked.
    pub(super) fn click_beside_nested_note(&mut self, x: f64) {
        if let Some((before, after)) = self.nested_note_sides() {
            self.set_nested_note_side(x >= (before.x + after.x) / 2.0);
        }
    }

    /// The nested cell caret again at `byte` of its paragraph after an edit, on `side` of a mark
    /// there.
    fn place_nested_caret(&mut self, version: DocumentVersion, byte: usize, side: Option<bool>) -> Result<(), DocumentError> {
        self.place_nested_caret_in(version, 0, byte, side)
    }

    /// [`Self::place_nested_caret`] in the paragraph `down` paragraphs below the caret's.
    fn place_nested_caret_in(&mut self, version: DocumentVersion, down: u32, byte: usize, side: Option<bool>) -> Result<(), DocumentError> {
        let focus = self.active_cell_view().or(self.cell_view.as_ref()).ok_or(DocumentError::InvalidRange)?;
        let CellViewLocation::Caret { cell, paragraph, .. } = focus.location else { return Err(DocumentError::InvalidRange) };
        let paragraph = paragraph + down;
        let path = focus.path.clone();
        self.cancel_pending_input();
        self.version = version;
        self.cell_view = None;
        let location = CellViewLocation::Caret { cell, paragraph, byte: u32::try_from(byte).map_err(|_| DocumentError::InvalidRange)? };
        if self.set_cell_view(path, location).is_none() {
            self.refresh_story_page(version);
            return Ok(());
        }
        if let Some(after) = side {
            self.set_nested_note_side(after);
        }
        Ok(())
    }

    /// 각주 (Ctrl+N,N) or 미주 (Ctrl+N,E) at the caret of a cell of a table inside a table cell, as
    /// one undo step; the caret stays in front of the new mark. `None` when the caret is not there.
    pub(crate) fn add_nested_cell_note(&mut self, kind: BodyNoteKind) -> Option<Result<(), DocumentError>> {
        let focus = self.active_cell_view()?;
        if focus.path.owners().is_empty() || !matches!(focus.location, CellViewLocation::Caret { .. }) {
            return None;
        }
        let Some((address, byte)) = self.nested_overlap_caret() else {
            return Some(Err(DocumentError::Unsupported));
        };
        // Beside a 글자 겹치기 the note goes on the caret's side of it (Hangul 2024, 12-19).
        let after_overlap = self.nested_overlap_side().unwrap_or(true);
        Some(self.editor.add_nested_cell_note(self.version, &address, byte, kind, after_overlap)
            .and_then(|(version, byte)| self.place_nested_caret(version, byte, Some(false))))
    }

    /// Text typed with the nested cell caret on the back side of a mark goes after it (as in a
    /// table cell, 12-17). `None` when the caret is not there.
    pub(super) fn type_after_nested_note(&mut self, text: &str) -> Option<Result<(), DocumentError>> {
        if text.is_empty() || self.nested_note_side() != Some(true) {
            return None;
        }
        let (address, byte) = self.nested_overlap_caret()?;
        Some(self.editor.type_after_nested_cell_note(self.version, &address, byte, text)
            .and_then(|(version, byte)| self.place_nested_caret(version, byte, None)))
    }

    /// The 각주/미주 Delete (`back` false, the caret in front of the mark) or BackSpace (`back`,
    /// the caret after it) meets in a nested cell; Hangul asks before taking it (12-17).
    pub(crate) fn nested_note_to_delete(&self, back: bool) -> Option<BodyNoteKind> {
        let kind = self.nested_note_at_caret()?;
        (self.nested_note_side()? == back).then_some(kind)
    }

    /// 지움 for the note at the nested cell caret, as one undo step; the text and caret stay.
    pub(crate) fn delete_nested_note_at_caret(&mut self) -> Result<(), DocumentError> {
        let (address, byte) = self.nested_overlap_caret().ok_or(DocumentError::InvalidRange)?;
        let version = self.editor.delete_nested_cell_note(self.version, &address, byte)?;
        self.place_nested_caret(version, byte, None)
    }

    /// The 각주/미주 at the nested cell caret, for its box: the version, its kind, where it is and
    /// the text of its first paragraph.
    pub(crate) fn nested_cell_note_for_edit(&self) -> Option<(DocumentVersion, BodyNoteKind, NestedCellAddress, usize, String)> {
        let kind = self.nested_note_at_caret()?;
        let (address, byte) = self.nested_overlap_caret()?;
        let text = self.editor.nested_cell_note_text(self.version, &address, byte).ok()?;
        Some((self.version, kind, address, byte, text))
    }

    /// What the note box gave back for the note at the nested cell caret, as one undo step; the
    /// caret goes after the mark, as Hangul leaves it. False when nothing changed.
    pub(crate) fn apply_nested_cell_note_text(
        &mut self, version: DocumentVersion, address: &NestedCellAddress, at: usize, original: &str, edited: &str,
    ) -> Result<bool, DocumentError> {
        let current = self.nested_cell_note_for_edit();
        if !current.is_some_and(|(found, _, place, byte, text)| found == version && place == *address && byte == at && text == original) {
            return Err(DocumentError::StaleVersion);
        }
        if original == edited {
            return Ok(false);
        }
        let (bytes, replacement) = story_difference(original, edited);
        let updated = self.editor.replace_nested_cell_note_text(version, address, at, bytes, replacement)?;
        self.place_nested_caret(updated, at, Some(true))?;
        Ok(true)
    }

    /// Enter at the caret of a cell of a table inside a table cell: the paragraph splits there and
    /// the caret goes to the new paragraph's start; a 각주/미주 mark at the caret goes along from
    /// its front side and stays from its back side (as in a table cell, 12-17). `None` when the
    /// caret is not in a nested cell.
    pub(super) fn split_nested_cell_paragraph(&mut self) -> Option<bool> {
        let focus = self.active_cell_view()?;
        if focus.path.owners().is_empty() {
            return None;
        }
        let CellViewLocation::Caret { byte, .. } = focus.location else { return None };
        let (address, _) = super::body_style_selection::nested_text_position(&focus.path, focus.location)?;
        // Enter over a block takes it away and splits where it began, as Hangul types a paragraph
        // break over a block (12-18); one begun on a mark's back side leaves the mark.
        let (bytes, after) = match focus.text_anchor.filter(|&anchor| anchor != byte) {
            Some(anchor) => {
                let bytes = anchor.min(byte) as usize..anchor.max(byte) as usize;
                let after = self.nested_block_keeps_mark(anchor as usize, bytes.start);
                (bytes, after)
            }
            None => {
                // A mark or 글자 겹치기 at the caret goes down from its front side and stays from
                // its back side.
                let after = self.nested_note_side().or_else(|| self.nested_overlap_side()) == Some(true);
                (byte as usize..byte as usize, after)
            }
        };
        self.nested_block_after_mark = None;
        let result = self.editor.split_nested_cell_paragraph(self.version, &address, bytes, after)
            .and_then(|version| self.place_nested_caret_in(version, 1, 0, Some(false)));
        if result.is_err() {
            self.show_notice("이 셀에서는 문단을 나눌 수 없습니다.");
        }
        Some(true)
    }

    /// Whether the nested cell block anchored at byte `anchor` and starting at `start` was begun
    /// on the back side of a 각주/미주 mark there: Hangul 2024 (12-18) erased such a block over the
    /// letter after the mark and kept the note.
    pub(super) fn nested_block_keeps_mark(&self, anchor: usize, start: usize) -> bool {
        anchor == start && self.nested_block_after_mark
            .is_some_and(|(version, byte)| version == self.version && byte as usize == anchor)
    }

    /// 표 셀 각주 보기 on a page holding notes of cells of tables inside table cells: the one in the
    /// caret's nested cell, otherwise (unless `caret_cell_only`) the first drawn on the displayed
    /// page, with the nested cell caret put right after its mark for its box, as Hangul's caret
    /// stands after a note it leaves. False when none is there.
    pub(crate) fn go_to_page_nested_cell_footnote(&mut self, caret_cell_only: bool) -> bool {
        use jueony_editor_native::view_preferences::NestedTableOwner;
        let Some(page) = self.page().map(|page| page.index) else { return false };
        let Ok(notes) = self.editor.page_nested_cell_footnotes(self.version, page) else { return false };
        let current = self.active_cell_view()
            .and_then(|focus| super::body_style_selection::nested_text_position(&focus.path, focus.location))
            .map(|(address, _)| address);
        let mine = notes.iter().find(|(address, _)| Some(address) == current.as_ref());
        let chosen = if caret_cell_only { mine } else { mine.or(notes.first()) };
        let Some((address, byte)) = chosen.cloned() else { return false };
        let (Some(first), Some(leaf)) = (address.path.first(), address.path.last()) else { return false };
        let owners = address.path.windows(2).map(|pair| Some(NestedTableOwner {
            cell: CellCoordinate { row: pair[0].row, column: pair[0].column },
            paragraph: u32::try_from(pair[0].paragraph).ok()?, control: u32::try_from(pair[1].control).ok()?,
        })).collect::<Option<Vec<_>>>();
        let table = jueony_editor_native::TableAddress { anchor: address.anchor, control: first.control };
        let Some(path) = owners.and_then(|owners| CellTablePath::new(table, &owners).ok()) else { return false };
        let (Ok(paragraph), Ok(byte)) = (u32::try_from(leaf.paragraph), u32::try_from(byte)) else { return false };
        let location = CellViewLocation::Caret { cell: CellCoordinate { row: leaf.row, column: leaf.column }, paragraph, byte };
        self.cancel_pending_input();
        self.cell_view = None;
        if self.set_cell_view(path, location).is_none() {
            return false;
        }
        self.set_nested_note_side(true);
        true
    }

    /// The caret after the note box closes: right after the mark (Hangul's `CloseEx`).
    pub(crate) fn leave_nested_cell_note(&mut self) {
        if self.nested_note_at_caret().is_some() {
            self.set_nested_note_side(true);
        }
    }
}
