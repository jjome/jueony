//! 글자 방향: 가로쓰기 and 세로쓰기 (영문 눕힘, 영문 세움) of the caret's section, of the cell or cell
//! block, and of the text box being edited; and whether the caret stands in vertical text.

use jueony_editor_native::{
    CellPathStep, DocumentError, DocumentVersion, EditReceipt, NestedCellAddress, TextDirection, TextDirectionTarget, TextPosition,
};

use super::{CellViewLocation, Preview};

impl Preview {
    /// Whether the caret stands in text written down the page, where ↓ goes to the next letter
    /// and ← to the next line.
    pub(crate) fn caret_is_turned(&self) -> bool {
        if let Some(target) = self.text_box_direction_target() {
            return self.editor.text_direction(self.version, &target).is_ok_and(|(direction, _)| direction != TextDirection::Horizontal);
        }
        if self.has_picture_focus() || self.has_rectangle_focus() || self.equation_focus.is_some() {
            return false;
        }
        if let Some(focus) = self.active_cell_view() {
            return matches!(focus.location, CellViewLocation::Caret { .. }) && focus.caret.is_some_and(|caret| caret.turned);
        }
        let byte = self.cell_focus.map_or(self.caret.byte, |cell| cell.caret.byte);
        self.active_caret_at(byte).is_ok_and(|caret| caret.turned)
    }

    fn text_box_direction_target(&self) -> Option<TextDirectionTarget> {
        if let Some((_, _, owner)) = self.cell_text_box_focus.filter(|(version, _, _)| *version == self.version) {
            return Some(TextDirectionTarget::CellTextBox(owner));
        }
        self.text_box_focus.filter(|(version, _, _)| *version == self.version)
            .map(|(_, _, owner)| TextDirectionTarget::TextBox(owner))
    }

    /// The cells under the caret or in the block, as 셀 글자 방향 writes them.
    fn cell_direction_target(&self) -> Option<TextDirectionTarget> {
        if let Some(cell) = self.selected_merged_cell() {
            let step = CellPathStep { control: cell.table.control, row: cell.row, column: cell.column, paragraph: 0 };
            return Some(TextDirectionTarget::Cells(vec![NestedCellAddress { anchor: cell.table.anchor, path: vec![step] }]));
        }
        let (path, location) = self.cell_view_location()?;
        let root = path.root();
        let mut steps = Vec::new();
        let mut control = root.control;
        for owner in path.owners() {
            steps.push(CellPathStep {
                control, row: owner.cell.row, column: owner.cell.column, paragraph: owner.paragraph as usize,
            });
            control = owner.control as usize;
        }
        let (from, to) = match location {
            CellViewLocation::Caret { cell, .. } => (cell, cell),
            CellViewLocation::Block { anchor, focus } => (anchor, focus),
        };
        let mut cells = Vec::new();
        for row in from.row.min(to.row)..=from.row.max(to.row) {
            for column in from.column.min(to.column)..=from.column.max(to.column) {
                let mut path = steps.clone();
                path.push(CellPathStep { control, row, column, paragraph: 0 });
                let address = NestedCellAddress { anchor: root.anchor, path };
                // A place a merged cell covers is no cell of its own.
                if self.editor.text_direction(self.version, &TextDirectionTarget::Cells(vec![address.clone()])).is_ok() {
                    cells.push(address);
                }
            }
        }
        (!cells.is_empty()).then_some(TextDirectionTarget::Cells(cells))
    }

    /// The text box or the cells 글자 방향 writes while the caret is in them.
    pub(crate) fn story_direction_target(&self) -> Option<TextDirectionTarget> {
        self.text_box_direction_target().or_else(|| self.cell_direction_target())
    }

    /// 글자 방향 where the caret is, as the list and the window show it.
    pub(crate) fn current_text_direction(&self) -> Result<(TextDirection, bool), DocumentError> {
        let section = self.caret.paragraph.section;
        let target = self.story_direction_target().unwrap_or(TextDirectionTarget::Sections(section, section));
        self.editor.text_direction(self.version, &target)
    }

    pub(crate) fn text_direction_version(&self) -> DocumentVersion {
        self.version
    }

    /// The caret's place and section, for the scopes of 글자 방향 설정.
    pub(crate) fn text_direction_caret(&self) -> TextPosition {
        self.caret
    }

    /// Writes `target` in `direction` in one undo step. Returns whether anything changed.
    pub(crate) fn apply_text_direction(
        &mut self, target: &TextDirectionTarget, direction: TextDirection, vertical_headers: bool,
    ) -> Result<bool, DocumentError> {
        let before = self.version;
        let (updated, caret) = self.editor.set_text_direction(before, target, direction, vertical_headers)?;
        if updated == before {
            return Ok(false);
        }
        if let Some(caret) = caret {
            self.cancel_pending_input();
            self.cancel_read_only_body_span();
            self.apply_edit(Ok(EditReceipt { version: updated, caret }));
            return Ok(true);
        }
        self.cancel_pending_input();
        self.refresh_formatted_body(updated);
        let page = self.page().map(|page| page.index);
        if let Some(focus) = self.text_box_focus.as_mut().filter(|focus| focus.0 == before) {
            *focus = (updated, page.unwrap_or(focus.1), focus.2);
        }
        if let Some(focus) = self.cell_text_box_focus.as_mut().filter(|focus| focus.0 == before) {
            *focus = (updated, page.unwrap_or(focus.1), focus.2);
        }
        self.keep_cell_view(before, updated);
        self.clear_wrapped_line_end();
        self.body_span_overlay = None;
        if let Some(anchor) = self.selection.anchor().filter(|_| self.cell_focus.is_none() && self.text_box_focus.is_none()) {
            let caret = self.caret;
            let _ = self.set_body_selection(caret, anchor, true);
        }
        Ok(true)
    }

    /// The cell block (or nested cell caret) shown before the edit, on the edited document.
    fn keep_cell_view(&mut self, before: DocumentVersion, updated: DocumentVersion) {
        let Some(mut focus) = self.cell_view.take_if(|focus| focus.version == before) else { return };
        let Ok(resolver) = self.editor.cell_view_resolver(updated) else { return };
        match focus.location {
            CellViewLocation::Block { anchor, focus: to } => {
                let Some((page, block)) = resolver.block(&focus.path, anchor, to) else { return };
                (focus.page, focus.block) = (page, block);
            }
            location @ CellViewLocation::Caret { .. } => {
                let Some(caret) = resolver.caret(&focus.path, location) else { return };
                (focus.page, focus.caret) = (caret.page_index, Some(caret));
            }
        }
        drop(resolver);
        focus.version = updated;
        self.cell_view = Some(focus);
    }
}
