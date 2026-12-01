//! N004: edits of primary cells that cover more than one row, beyond the 2×2 HWPX case.

use super::*;
use crate::{BodyParagraph, CellParagraph, DocumentFormat, NewDocument};

/// Builds a one-page table, writes text into the given model cells, then merges one rectangle.
/// Returns the saved bytes in `format` and the primary cell.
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

/// A replacement long enough to wrap and grow the merged rows of these tables.
fn wrapping() -> String {
    "가나다라마바사아자차카타파하".repeat(8)
}

/// Replaces the primary once and checks refusals, the saved copy, the merge and rollback.
fn exercise(format: DocumentFormat, bytes: &[u8], target: CellParagraph, covered: CellParagraph,
    neighbors: &[(CellParagraph, &str)], replacement: &str)
{
    let mut document = EngineDocument::open(bytes).unwrap();
    assert_eq!(document.merged_primary_paragraph(target), Ok("앞 셀"), "{format:?}");
    assert!(document.merged_primary_paragraph(covered).is_err(), "{format:?}: covered cell");
    let original = document.encode(format).unwrap();
    let undo = document.core.save_snapshot_native();
    // Growing the merged rows, a covered address and an empty paragraph are refused without change.
    let wrapping = wrapping();
    for (cell, text) in [(target, wrapping.as_str()), (covered, "뒤 셀"), (target, "")] {
        assert!(document.replace_merged_primary_paragraph(cell, "앞 셀", text).is_err(), "{format:?}: {text}");
        assert_eq!(document.encode(format).unwrap(), original, "{format:?}: {text}");
    }
    let shapes = document.merged_primary_paragraph_shape_ids(target).unwrap();
    document.replace_merged_primary_paragraph(target, "앞 셀", replacement)
        .unwrap_or_else(|error| panic!("{format:?} spanning primary edit to {replacement}: {error:?}"));
    let edited = document.encode(format).unwrap();
    let reopened = EngineDocument::open(&edited).unwrap();
    assert_eq!(reopened.merged_primary_paragraph(target), Ok(replacement), "{format:?}");
    assert_eq!(reopened.merged_primary_paragraph_shape_ids(target), Ok(shapes), "{format:?}");
    assert_eq!(reopened.core.page_count(), document.core.page_count(), "{format:?}");
    for &(cell, text) in neighbors {
        assert_eq!(reopened.cell_paragraph_text(cell), Ok(text), "{format:?}: {cell:?}");
    }
    let table = body_table(&reopened.core, target.table).unwrap();
    let owner = &table.cells[table.cell_index_at(target.row, target.column).unwrap()];
    let before = EngineDocument::open(bytes).unwrap();
    let source = body_table(&before.core, target.table).unwrap();
    let source_owner = &source.cells[source.cell_index_at(target.row, target.column).unwrap()];
    assert_eq!((owner.row_span, owner.col_span), (source_owner.row_span, source_owner.col_span), "{format:?}: merge");
    assert_eq!(table.cells.len(), source.cells.len(), "{format:?}");
    // The saved copy before and after differs only in the target paragraph.
    assert_eq!(spanning::saved_difference_is_target_only(&before, &reopened, target), Ok(true), "{format:?}");
    let neighbor = neighbors[0].0;
    assert_eq!(spanning::saved_difference_is_target_only(&before, &reopened, CellParagraph { ..neighbor }), Ok(false),
        "{format:?}: the contract must name the edited paragraph");
    document.core.restore_snapshot_native(undo).unwrap();
    assert_eq!(document.encode(format).unwrap(), original, "{format:?}: undo");
}

fn vertical_in_three_rows(format: DocumentFormat, replacement: &str) {
    let texts = [(0, 0, "앞 셀"), (0, 1, "이웃"), (1, 1, "둘째"), (2, 0, "아래"), (2, 1, "끝")];
    let (bytes, target) = merged_seed(format, 3, 2, &texts, (0, 0, 1, 0));
    let cell = |row, column| CellParagraph { row, column, ..target };
    exercise(format, &bytes, target, cell(1, 0),
        &[(cell(0, 1), "이웃"), (cell(1, 1), "둘째"), (cell(2, 0), "아래"), (cell(2, 1), "끝")], replacement);
}

fn rectangle_in_three_by_three(format: DocumentFormat, replacement: &str) {
    let texts = [(0, 0, "앞 셀"), (0, 2, "오른쪽"), (2, 0, "아래"), (2, 2, "끝")];
    let (bytes, target) = merged_seed(format, 3, 3, &texts, (0, 0, 1, 1));
    let cell = |row, column| CellParagraph { row, column, ..target };
    exercise(format, &bytes, target, cell(1, 1),
        &[(cell(0, 2), "오른쪽"), (cell(2, 0), "아래"), (cell(2, 2), "끝")], replacement);
}

#[test]
fn n004_vertical_primary_in_three_rows_hwpx() {
    vertical_in_three_rows(DocumentFormat::Hwpx, "앞 칸");
}

#[test]
fn n004_vertical_primary_in_three_rows_hwp() {
    vertical_in_three_rows(DocumentFormat::Hwp, "앞 칸");
}

#[test]
fn n004_vertical_primary_changes_length_within_its_rows_hwpx() {
    vertical_in_three_rows(DocumentFormat::Hwpx, "앞쪽 병합 칸");
}

#[test]
fn n004_vertical_primary_changes_length_within_its_rows_hwp() {
    vertical_in_three_rows(DocumentFormat::Hwp, "앞");
}

#[test]
fn n004_rectangle_primary_in_three_by_three_hwpx() {
    rectangle_in_three_by_three(DocumentFormat::Hwpx, "앞 칸");
}

#[test]
fn n004_rectangle_primary_in_three_by_three_hwp() {
    rectangle_in_three_by_three(DocumentFormat::Hwp, "앞 칸");
}

#[test]
fn n004_rectangle_primary_changes_length_within_its_rows_in_both_formats() {
    rectangle_in_three_by_three(DocumentFormat::Hwpx, "앞쪽 칸");
    rectangle_in_three_by_three(DocumentFormat::Hwp, "앞쪽 칸");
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

#[test]
fn n004_page_frames_refuse_text_outside_the_primary_and_cover_every_page() {
    let (bytes, target) = merged_seed(DocumentFormat::Hwpx, 3, 2, &[(0, 0, "앞 셀")], (0, 0, 1, 0));
    let document = EngineDocument::open(&bytes).unwrap();
    let frames = spanning::page_frames(&document.core, target).unwrap();
    assert_eq!(frames.len() as u32, document.core.page_count());
    // A horizontal or plain cell is not a spanning primary.
    assert!(spanning::page_frames(&document.core, CellParagraph { row: 2, ..target }).is_err());
    assert_eq!(spanning::first_table_page(&document.core, target.table), Ok(0));
    assert_eq!(spanning::same_pages(&document.core, &document.core), Ok(true));
}
