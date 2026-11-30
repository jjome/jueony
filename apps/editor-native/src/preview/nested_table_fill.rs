//! Date, integer and fixed-value fills of a cell block inside a nested table.

use super::*;
use jueony_editor_native::{NestedCellAddress, NestedTableFill};

fn nested_fill(kind: TableFillKind) -> NestedTableFill {
    match kind {
        TableFillKind::Integers => NestedTableFill::Integers,
        TableFillKind::Dates(step) => NestedTableFill::Dates(step),
        TableFillKind::Copies => NestedTableFill::Copies,
    }
}

impl Preview {
    /// A row, column or rectangle block selected inside a nested table, with its first cell's full path.
    /// The coordinates of the selection are those of the nested table.
    pub(crate) fn nested_fill_selection(&self, kind: TableFillKind) -> Option<(TableFillSelection, NestedCellAddress)> {
        let selected = self.active_cell_view()?;
        let CellViewLocation::Block { anchor, focus } = selected.location else { return None };
        if selected.path.owners().is_empty() || anchor == focus {
            return None;
        }
        let rows = anchor.row.abs_diff(focus.row);
        let columns = anchor.column.abs_diff(focus.column);
        // A rectangle continues each row from its left cells, so its width sets the distance.
        let distance = if rows != 0 && columns != 0 { columns } else { rows.max(columns) };
        if distance < kind.minimum_distance() || (usize::from(rows) + 1) * (usize::from(columns) + 1) > 200 {
            return None;
        }
        let first_cell = CellViewLocation::Caret { cell: anchor, paragraph: 0, byte: 0 };
        let (first, _) = super::body_style_selection::nested_text_position(&selected.path, first_cell)?;
        let selection = TableFillSelection {
            version: self.version, page: selected.page,
            first: CellParagraph { table: selected.path.root(), row: anchor.row, column: anchor.column, paragraph: 0 },
            through: (focus.row, focus.column),
        };
        Some((selection, first))
    }

    pub(super) fn preview_nested_table_fill(
        &self, kind: TableFillKind, selection: TableFillSelection, first: NestedCellAddress,
    ) -> Result<TableFillPreview, DocumentError> {
        let values = self.editor.preview_nested_table_fill(selection.version, &first, selection.through, nested_fill(kind))?;
        Ok(TableFillPreview { kind, editor: self.editor.review_identity(), selection, values, nested: Some(first) })
    }

    /// Applies a reviewed nested fill when the same block of the same document revision is still selected.
    pub(super) fn apply_nested_table_fill(&mut self, proposal: TableFillPreview) -> Result<bool, DocumentError> {
        let Some(first) = proposal.nested.as_ref() else { return Err(DocumentError::InvalidRange) };
        let current = self.nested_fill_selection(proposal.kind);
        if !Arc::ptr_eq(&proposal.editor, &self.editor.review_identity())
            || current.as_ref().map(|(selection, address)| (*selection, address)) != Some((proposal.selection, first))
        {
            return Err(DocumentError::StaleVersion);
        }
        let view = self.active_cell_view().map(|view| (view.path.clone(), view.location));
        let receipt = self.editor.edit_table_values(proposal.selection.version, TableValueEdit::FillNested {
            first, through: proposal.selection.through, fill: nested_fill(proposal.kind),
        })?;
        let TableValueOutcome::NestedFilled(changed) = receipt.outcome else {
            return Err(DocumentError::EngineFailure);
        };
        if changed == 0 {
            return Ok(false);
        }
        let caret = TextPosition { paragraph: first.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version: receipt.version, caret }));
        if let Some((path, location)) = view {
            self.set_cell_view(path, location);
        }
        Ok(true)
    }
}
