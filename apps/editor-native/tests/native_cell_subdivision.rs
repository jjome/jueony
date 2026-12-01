#![cfg(windows)]
use jueony_editor_native::{CellParagraph, DocumentError, DocumentFormat, open};
#[path = "support/cell_subdivision_fixture.rs"]
mod fixture;
use fixture::{BODY, fixture};

#[test]
fn cell_subdivision_same_format_reopen_and_single_undo() {
    let mut editor = open();
    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join("original.hwpx");
    let bytes = fixture(3500, false);
    std::fs::write(&input, &bytes).unwrap();
    for (rows, columns) in [(1, 2), (2, 1), (2, 2), (1, 3)] {
        let before = editor.open_file(input.clone()).unwrap();
        let table = editor.tables(before, BODY).unwrap()[0];
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let original = editor.page_layout(before, 0..1).unwrap();
        let original_bounds = original.pages[0].table_cells.iter()
            .find(|region| (region.row, region.column) == (0, 0)).unwrap().bounds;
        let original_run = original.pages[0].text.iter().find(|run| run.text.contains('한')).unwrap();
        assert_eq!(original_run.font_weight, jueony_editor_native::FontWeight::Bold);
        let wrong = CellParagraph { table: jueony_editor_native::TableAddress { control: table.control + 1, ..table }, ..cell };
        assert_eq!(editor.subdivide_body_cell(before, wrong, rows, columns), Err(DocumentError::InvalidRange));
        assert_eq!(editor.subdivide_body_cell(before, cell, 1, 1), Err(DocumentError::Unsupported));
        assert_eq!(editor.page_layout(before, 0..1).unwrap(), original);
        let changed = editor.subdivide_body_cell(before, cell, rows, columns).unwrap();
        assert_eq!(changed.revision, before.revision + 1);
        assert_eq!(editor.subdivide_body_cell(before, cell, rows, columns), Err(DocumentError::StaleVersion));
        let output = scratch.path().join(format!("split-{rows}-{columns}.hwpx"));
        editor.save_new_file(changed, output.clone()).unwrap();
        let mut reader = open();
        let saved = reader.open_file(output).unwrap();
        let layout = reader.page_layout(saved, 0..1).unwrap();
        assert_eq!(layout.pages[0].tables, original.pages[0].tables);
        assert_eq!(reader.cell_paragraph(saved, cell).unwrap(), "한😀");
        let saved_run = layout.pages[0].text.iter().find(|run| run.text.contains('한')).unwrap();
        assert_eq!((saved_run.font_weight, saved_run.font_size), (original_run.font_weight, original_run.font_size));
        let neighbor_before = original.pages[0].table_cells.iter()
            .find(|cell| (cell.row, cell.column) == (0, 1)).unwrap();
        let neighbor_after = layout.pages[0].table_cells.iter().chain(&layout.pages[0].merged_cells)
            .find(|cell| (cell.row, cell.column) == (0, columns)).unwrap();
        assert_eq!(neighbor_after.bounds, neighbor_before.bounds);
        assert_eq!(layout.pages[0].table_cells.len() + layout.pages[0].merged_cells.len(),
            usize::from(rows * columns) + 3);
        for row in 0..rows {
            for column in 0..columns {
                if (rows, columns) == (1, 3) {
                    let bounds = layout.pages[0].table_cells.iter()
                        .find(|region| (region.row, region.column) == (row, column)).unwrap().bounds;
                    let units = |value: f64| (value * 75.0).round() as i64;
                    let width = units(original_bounds.width);
                    assert_eq!(units(bounds.height), units(original_bounds.height));
                    assert_eq!(units(bounds.width), width / 3 + if column == 0 { width % 3 } else { 0 });
                }
                if (row, column) != (0, 0) {
                    assert_eq!(reader.cell_paragraph(saved, CellParagraph { row, column, ..cell }).unwrap(), "");
                }
            }
        }
        let undone = editor.undo(changed).unwrap();
        assert_eq!(editor.page_layout(undone, 0..1).unwrap(), original);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert!(std::fs::read(&input).unwrap() == bytes);
    }
    for source in [fixture(200, false), fixture(3500, true)] {
        let version = editor.open_document(&source).unwrap();
        let table = editor.tables(version, BODY).unwrap()[0];
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        assert_eq!(editor.subdivide_body_cell(version, cell, 2, 2), Err(DocumentError::Unsupported));
        assert_eq!(editor.subdivide_body_cell(version, cell, 1, 3), Err(DocumentError::Unsupported));
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
    }
    let version = editor.open_document(&bytes).unwrap();
    let hwp = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
    let version = editor.open_document(&hwp).unwrap();
    let table = editor.tables(version, BODY).unwrap()[0];
    let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    // Since the verified HWP subdivision (`d8861f779`), the HWP copy of this table subdivides
    // too, as one undoable edit that restores the original layout.
    let original = editor.page_layout(version, 0..1).unwrap();
    let changed = editor.subdivide_body_cell(version, cell, 1, 3).unwrap();
    assert_ne!(editor.page_layout(changed, 0..1).unwrap(), original);
    let undone = editor.undo(changed).unwrap();
    assert_eq!(editor.page_layout(undone, 0..1).unwrap(), original);
    assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
}
