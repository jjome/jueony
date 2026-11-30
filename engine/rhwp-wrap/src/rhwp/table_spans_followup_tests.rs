//! N004: equal-length edits of primary cells that cover more than one row, beyond the 2×2 HWPX case.

use super::*;
use crate::{BodyParagraph, CellParagraph, DocumentFormat, NewDocument};

/// Builds a one-page table, writes text into the given model cells, then merges one rectangle.
/// Returns the saved bytes in `format`, the table address and the primary cell.
fn merged_seed(
    format: DocumentFormat, rows: u16, columns: u16, texts: &[(u16, u16, &str)], merge: (u16, u16, u16, u16),
) -> (Vec<u8>, CellParagraph) {
    let mut seed = EngineDocument::create(NewDocument::default()).unwrap();
    seed.core.create_table_native(0, 0, 0, rows.into(), columns.into()).unwrap();
    let table = seed.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 0 }).unwrap()[0];
    for &(row, column, text) in texts {
        let index = usize::from(row) * usize::from(columns) + usize::from(column);
        seed.core.insert_text_in_cell_native(0, 0, table.control, index, 0, 0, text).unwrap();
    }
    let (top, left, bottom, right) = merge;
    seed.core.merge_table_cells_native(0, 0, table.control, top.into(), left.into(), bottom.into(), right.into()).unwrap();
    (seed.encode(format).unwrap(), CellParagraph { table, row: top, column: left, paragraph: 0 })
}

/// Replaces the primary once with an equal-length text and checks refusal, reopen and rollback.
fn exercise(format: DocumentFormat, bytes: &[u8], target: CellParagraph, covered: CellParagraph,
    neighbors: &[(CellParagraph, &str)])
{
    let mut document = EngineDocument::open(bytes).unwrap();
    assert_eq!(document.merged_primary_paragraph(target), Ok("앞 셀"), "{format:?}");
    assert!(document.merged_primary_paragraph(covered).is_err(), "{format:?}: covered cell");
    let original = document.encode(format).unwrap();
    let undo = document.core.save_snapshot_native();
    // A length change or a covered address is refused and leaves the document unchanged.
    for (cell, replacement) in [(target, "길어진 셀"), (target, "앞"), (covered, "뒤 셀")] {
        assert!(document.replace_merged_primary_paragraph(cell, "앞 셀", replacement).is_err(), "{format:?}: {replacement}");
        assert_eq!(document.encode(format).unwrap(), original, "{format:?}: {replacement}");
    }
    let shapes = document.merged_primary_paragraph_shape_ids(target).unwrap();
    document.replace_merged_primary_paragraph(target, "앞 셀", "앞 칸")
        .unwrap_or_else(|error| panic!("{format:?} spanning primary edit: {error:?}"));
    let edited = document.encode(format).unwrap();
    let reopened = EngineDocument::open(&edited).unwrap();
    assert_eq!(reopened.merged_primary_paragraph(target), Ok("앞 칸"), "{format:?}");
    assert_eq!(reopened.merged_primary_paragraph_shape_ids(target), Ok(shapes), "{format:?}");
    assert_eq!(reopened.core.page_count(), 1, "{format:?}");
    for &(cell, text) in neighbors {
        assert_eq!(reopened.cell_paragraph_text(cell), Ok(text), "{format:?}: {cell:?}");
    }
    let table = body_table(&reopened.core, target.table).unwrap();
    let owner = &table.cells[table.cell_index_at(target.row, target.column).unwrap()];
    let span = (owner.row_span, owner.col_span);
    let before = EngineDocument::open(bytes).unwrap();
    let source = body_table(&before.core, target.table).unwrap();
    let source_owner = &source.cells[source.cell_index_at(target.row, target.column).unwrap()];
    assert_eq!(span, (source_owner.row_span, source_owner.col_span), "{format:?}: merge structure");
    assert_eq!(table.cells.len(), source.cells.len(), "{format:?}");
    document.core.restore_snapshot_native(undo).unwrap();
    assert_eq!(document.encode(format).unwrap(), original, "{format:?}: undo");
}

fn vertical_in_three_rows(format: DocumentFormat) {
    let texts = [(0, 0, "앞 셀"), (0, 1, "이웃"), (1, 1, "둘째"), (2, 0, "아래"), (2, 1, "끝")];
    let (bytes, target) = merged_seed(format, 3, 2, &texts, (0, 0, 1, 0));
    let cell = |row, column| CellParagraph { row, column, ..target };
    exercise(format, &bytes, target, cell(1, 0),
        &[(cell(0, 1), "이웃"), (cell(1, 1), "둘째"), (cell(2, 0), "아래"), (cell(2, 1), "끝")]);
}

fn rectangle_in_three_by_three(format: DocumentFormat) {
    let texts = [(0, 0, "앞 셀"), (0, 2, "오른쪽"), (2, 0, "아래"), (2, 2, "끝")];
    let (bytes, target) = merged_seed(format, 3, 3, &texts, (0, 0, 1, 1));
    let cell = |row, column| CellParagraph { row, column, ..target };
    exercise(format, &bytes, target, cell(1, 1),
        &[(cell(0, 2), "오른쪽"), (cell(2, 0), "아래"), (cell(2, 2), "끝")]);
}

#[test]
fn n004_vertical_primary_in_three_rows_hwpx() {
    vertical_in_three_rows(DocumentFormat::Hwpx);
}

#[test]
fn n004_vertical_primary_in_three_rows_hwp() {
    vertical_in_three_rows(DocumentFormat::Hwp);
}

#[test]
fn n004_rectangle_primary_in_three_by_three_hwpx() {
    rectangle_in_three_by_three(DocumentFormat::Hwpx);
}

#[test]
fn n004_rectangle_primary_in_three_by_three_hwp() {
    rectangle_in_three_by_three(DocumentFormat::Hwp);
}

#[test]
fn n004_spanning_primary_is_refused_in_a_new_unsaved_document() {
    // Without an opened format there is no same-format reopen to prove the edit.
    let mut seed = EngineDocument::create(NewDocument::default()).unwrap();
    seed.core.create_table_native(0, 0, 0, 3, 2).unwrap();
    let table = seed.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 0 }).unwrap()[0];
    seed.core.insert_text_in_cell_native(0, 0, table.control, 0, 0, 0, "앞 셀").unwrap();
    seed.core.merge_table_cells_native(0, 0, table.control, 0, 0, 1, 0).unwrap();
    let target = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    assert!(seed.merged_primary_paragraph(target).is_err());
    assert!(seed.replace_merged_primary_paragraph(target, "앞 셀", "앞 칸").is_err());
}
