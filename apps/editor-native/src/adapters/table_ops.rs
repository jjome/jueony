//! [`crate::table_ops`] on the engine's own types.
use crate::DocumentError;
use crate::table_ops::{TableGrid, TableGridCell, TableOp, TableOpOutcome, TableResize};
use crate::view_preferences::CellTablePath;

use super::cell_view::engine_path;
use super::{Document, edit_error};

pub(super) fn grid(document: &Document, path: &CellTablePath) -> Result<TableGrid, DocumentError> {
    let (root, owners) = engine_path(path);
    let grid = document.table_grid(root, &owners).ok_or(DocumentError::Unsupported)?;
    Ok(TableGrid {
        rows: grid.rows, columns: grid.columns, fixed: grid.fixed,
        cells: grid.cells.into_iter().map(|cell| TableGridCell {
            row: cell.row, column: cell.column, row_span: cell.row_span, column_span: cell.column_span,
            width: cell.width, height: cell.height, text: cell.text, blank: cell.blank, formula: cell.formula,
        }).collect(),
    })
}

pub(super) fn sort_rows(
    document: &Document, path: &CellTablePath, first: (u16, u16), last: (u16, u16),
) -> Result<Vec<Vec<String>>, DocumentError> {
    let (root, owners) = engine_path(path);
    document.table_sort_rows(root, &owners, first, last).ok_or(DocumentError::Unsupported)
}

pub(super) fn apply(document: &mut Document, path: &CellTablePath, op: &TableOp) -> Result<TableOpOutcome, DocumentError> {
    let (root, owners) = engine_path(path);
    let outcome = document.apply_table_op(root, &owners, &engine_op(op)?).map_err(edit_error)?;
    Ok(TableOpOutcome { changed: outcome.changed, deleted: outcome.deleted, first: outcome.first, last: outcome.last })
}

fn engine_way(way: TableResize) -> rhwp_wrap::TableResize {
    match way {
        TableResize::Table => rhwp_wrap::TableResize::Table,
        TableResize::Neighbour => rhwp_wrap::TableResize::Neighbour,
        TableResize::Cells => rhwp_wrap::TableResize::Cells,
    }
}

fn engine_op(op: &TableOp) -> Result<rhwp_wrap::TableOp, DocumentError> {
    use rhwp_wrap::TableFlip::{Columns, Rows, Transpose, TurnHalf, TurnLeft, TurnRight};
    use rhwp_wrap::TableOp as Engine;
    Ok(match op.clone() {
        TableOp::Insert { first, last, rows, after, count } => Engine::Insert { first, last, rows, after, count },
        TableOp::Delete { first, last, rows } => Engine::Delete { first, last, rows },
        TableOp::Clear { first, last } => Engine::Clear { first, last },
        TableOp::Split { first, last, rows, columns, equal, merge } => Engine::Split { first, last, rows, columns, equal, merge },
        TableOp::Equalize { first, last, rows } => Engine::Equalize { first, last, rows },
        TableOp::Flip { flip, margins } => Engine::Flip {
            flip: [Rows, Columns, Transpose, TurnLeft, TurnHalf, TurnRight].get(usize::from(flip)).copied().ok_or(DocumentError::InvalidRange)?,
            margins,
        },
        TableOp::Resize { first, last, rows, delta, way } => Engine::Resize { first, last, rows, delta, way: engine_way(way) },
        TableOp::Drag { cell, side, delta, way } => Engine::Drag { cell, side, delta, way: engine_way(way) },
        TableOp::DrawLine { rows, cells } => Engine::DrawLine { rows, cells },
        TableOp::DrawDiagonal { cell, down } => Engine::DrawDiagonal { cell, down },
        TableOp::Erase { edges } => Engine::Erase { edges },
        TableOp::Reorder { first, last, order } => Engine::Reorder { first, last, order },
        TableOp::Texts { texts, like } => Engine::Texts { texts, like },
        TableOp::Formulas { formulas, format } => Engine::Formulas { formulas, format },
    })
}
