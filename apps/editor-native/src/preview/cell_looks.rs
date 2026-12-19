//! The cells and captions the 셀 테두리, 셀 배경, 셀 정렬, 여백, 표마당 and 캡션 commands work on.

use super::*;
use jueony_editor_native::{BodyObjectAddress, TableAddress};
use jueony_editor_native::cell_looks::{CaptionEdit, CaptionPlace, CellsEdit, CellsOwner, CellsRange, CellsState};

/// The cells, and the document version, a dialog was opened on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CellsTarget {
    version: DocumentVersion,
    range: CellsRange,
    /// Whether the cells are an F5 cell block (선택된 셀).
    pub(crate) block: bool,
}

fn whole(range: &CellsRange) -> CellsRange {
    CellsRange { rows: (0, u16::MAX - 1), columns: (0, u16::MAX - 1), ..range.clone() }
}

impl CellsTarget {
    /// The same table with every cell of it (모든 셀).
    pub(crate) fn whole(&self) -> Self {
        Self { range: whole(&self.range), ..self.clone() }
    }
}

impl Preview {
    /// The F5 cell block, the cell holding the caret, a chosen merged cell, or every cell of a
    /// chosen table; tables inside cells too.
    pub(crate) fn cells_range(&self) -> Option<(CellsRange, bool)> {
        if let Some(table) = self.boxed_table() {
            return Some((whole(&CellsRange { table, owners: Vec::new(), rows: (0, 0), columns: (0, 0) }), false));
        }
        if let Some((path, location)) = self.cell_view_location() {
            let (first, last, block) = match location {
                CellViewLocation::Block { anchor, focus } => (anchor, focus, true),
                CellViewLocation::Caret { cell, .. } => (cell, cell, false),
            };
            let owners = path.owners().iter().map(|owner| CellsOwner {
                row: owner.cell.row, column: owner.cell.column, paragraph: owner.paragraph as usize, control: owner.control as usize,
            }).collect();
            return Some((CellsRange {
                table: path.root(), owners,
                rows: (first.row.min(last.row), first.row.max(last.row)),
                columns: (first.column.min(last.column), first.column.max(last.column)),
            }, block));
        }
        let cell = self.selected_merged_cell()?;
        Some((CellsRange { table: cell.table, owners: Vec::new(), rows: (cell.row, cell.row), columns: (cell.column, cell.column) }, false))
    }

    pub(crate) fn cells_target(&self) -> Option<CellsTarget> {
        let (range, block) = self.cells_range()?;
        Some(CellsTarget { version: self.version, range, block })
    }

    pub(crate) fn cells_state(&self, target: &CellsTarget) -> Option<CellsState> {
        self.editor.cells_state(target.version, &target.range).ok()
    }

    /// Applies `edits` as one Undo step and keeps the block, the caret or the chosen table.
    pub(crate) fn edit_cells(&mut self, target: &CellsTarget, edits: &[CellsEdit]) -> Result<bool, DocumentError> {
        let current = self.cells_range().ok_or(DocumentError::StaleVersion)?.0;
        if target.version != self.version || (current.table, &current.owners) != (target.range.table, &target.range.owners) {
            return Err(DocumentError::StaleVersion);
        }
        let version = self.editor.edit_cells(self.version, &target.range, edits)?;
        if version == self.version {
            return Ok(false);
        }
        self.show_cells_again(version, target.range.table);
        Ok(true)
    }

    pub(super) fn show_cells_again(&mut self, version: DocumentVersion, table: TableAddress) {
        let chosen = self.boxed_table().is_some();
        let view = self.cell_view_location();
        let caret = self.cell_focus.map(|focus| focus.caret);
        let merged = self.chosen_merged_cell();
        self.cancel_pending_input();
        self.box_selection = None;
        self.refresh_formatted_body(version);
        if chosen {
            self.choose_table_again(table);
        } else if let Some(cell) = merged {
            self.merged_cell = Some((version, cell));
        } else if let Some((path, location)) = view {
            if self.set_cell_view(path, location).is_none() {
                if let Some(caret) = caret {
                    self.set_cell_selection(caret, caret.byte);
                }
            }
        }
    }

    /// The caption of the object 캡션 works on: `Some(None)` for an object that can take one and
    /// has none.
    pub(crate) fn caption_state(&self) -> Option<Option<(CaptionPlace, Vec<String>)>> {
        self.editor.caption_state(self.version, self.caption_owner()?).ok()
    }

    /// [`Preview::caption_target`], or the body table a cell block or cell view is in.
    fn caption_owner(&self) -> Option<BodyObjectAddress> {
        self.caption_target().or_else(|| {
            let (path, _) = self.cell_view_location()?;
            let table = path.root();
            path.owners().is_empty().then_some(BodyObjectAddress { anchor: table.anchor, control: table.control })
        })
    }

    /// Changes the caption of the chosen object or of the table holding the caret.
    pub(crate) fn edit_caption(&mut self, edit: &CaptionEdit) -> Result<bool, DocumentError> {
        let owner = self.caption_owner().ok_or(DocumentError::Unsupported)?;
        let version = self.editor.edit_caption(self.version, owner, edit)?;
        if version == self.version {
            return Ok(false);
        }
        let picture = self.picture_focus;
        if self.cells_range().is_some() {
            self.show_cells_again(version, TableAddress { anchor: owner.anchor, control: owner.control });
        } else {
            self.cancel_pending_input();
            self.box_selection = None;
            self.clear_pointer_object_focus();
            self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: owner.anchor, byte: 0 } }));
            if let (Some((_, _, picture)), Some(page)) = (picture, self.page().map(|page| page.index)) {
                self.picture_focus = Some((version, page, picture));
            }
        }
        Ok(true)
    }
}
