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

fn region_bounds(page: &jueony_editor_native::DocumentPage, row: u16, column: u16) -> jueony_editor_native::PageRect {
    page.table_cells.iter().chain(&page.merged_cells)
        .find(|region| (region.row, region.column) == (row, column))
        .unwrap_or_else(|| panic!("no cell at {row},{column}")).bounds
}

/// A051: dividing one unmerged body cell keeps the table frame, every other cell at its moved
/// address with the same rectangle and the span that now crosses the new rows or columns, the
/// divided cell's row height, one page, and the source file. A refused division changes nothing.
/// HWPX is the fixture's own format and HWP its same-format copy. HWP divides columns only here,
/// because its row division needs a top-aligned cell.
#[test]
fn a051_division_keeps_addresses_spans_row_height_page_and_source_in_both_formats() {
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let hwpx = fixture(3500, false);
    let hwp = {
        let version = editor.open_document(&hwpx).unwrap();
        editor.encode_document(version, DocumentFormat::Hwp).unwrap()
    };
    let close = |a: f64, b: f64| (a - b).abs() < 0.05;
    for (format, extension, bytes, shapes) in [
        (DocumentFormat::Hwp, "hwp", hwp, &[(1_u16, 3_u16)][..]),
        (DocumentFormat::Hwpx, "hwpx", hwpx, &[(1, 3), (2, 2)][..]),
    ] {
        let input = scratch.path().join(format!("a051.{extension}"));
        std::fs::write(&input, &bytes).unwrap();
        for &(rows, columns) in shapes {
            let label = format!("{format:?} {rows}x{columns}");
            let before = editor.open_file(input.clone()).unwrap();
            let table = editor.tables(before, BODY).unwrap()[0];
            let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
            let original = editor.page_layout(before, 0..1).unwrap();
            assert_eq!(original.total_pages, 1, "{label}");
            let page = &original.pages[0];
            let (target, right, below, corner) =
                (region_bounds(page, 0, 0), region_bounds(page, 0, 1), region_bounds(page, 1, 0), region_bounds(page, 1, 1));

            // Refusals keep the document and make no history.
            let foreign = CellParagraph { table: jueony_editor_native::TableAddress { control: table.control + 1, ..table }, ..cell };
            assert_eq!(editor.subdivide_body_cell(before, foreign, rows, columns), Err(DocumentError::InvalidRange), "{label}");
            assert_eq!(editor.subdivide_body_cell(before, cell, 1, 1), Err(DocumentError::Unsupported), "{label}");
            assert_eq!(editor.page_layout(before, 0..1).unwrap(), original, "{label}");
            assert_eq!(editor.undo(before), Err(DocumentError::HistoryUnavailable), "{label}");

            let divided = editor.subdivide_body_cell(before, cell, rows, columns)
                .unwrap_or_else(|error| panic!("{label}: divide: {error:?}"));
            assert_eq!(divided.revision, before.revision + 1, "{label}");
            let output = scratch.path().join(format!("a051-{rows}x{columns}.{extension}"));
            editor.save_new_file(divided, output.clone()).unwrap();
            let mut reader = open();
            let saved = reader.open_file(output).unwrap();
            for (side, layout, version, editor) in [
                ("edited", editor.page_layout(divided, 0..1).unwrap(), divided, &editor),
                ("reopened", reader.page_layout(saved, 0..1).unwrap(), saved, &reader),
            ] {
                assert_eq!(layout.total_pages, 1, "{label} {side}: one page");
                let page = &layout.pages[0];
                assert_eq!(page.tables, original.pages[0].tables, "{label} {side}: table frame");
                // The pieces tile the divided cell, so its row height and width are kept.
                let first = region_bounds(page, 0, 0);
                assert!(close(first.x, target.x) && close(first.y, target.y), "{label} {side}");
                let width: f64 = (0..columns).map(|column| region_bounds(page, 0, column).width).sum();
                let height: f64 = (0..rows).map(|row| region_bounds(page, row, 0).height).sum();
                assert!(close(width, target.width) && close(height, target.height), "{label} {side}: {width} x {height}");
                // Every other cell moved to its new address with the same rectangle.
                assert_eq!(region_bounds(page, 0, columns), right, "{label} {side}");
                assert_eq!(region_bounds(page, rows, 0), below, "{label} {side}");
                assert_eq!(region_bounds(page, rows, columns), corner, "{label} {side}");
                // The neighbours that cross the new tracks are now merged cells.
                let mut merged: Vec<_> = page.merged_cells.iter().filter(|region| region.table == table)
                    .map(|region| (region.row, region.column)).collect();
                merged.sort_unstable();
                let mut expected = Vec::new();
                if rows > 1 { expected.push((0, columns)); }
                if columns > 1 { expected.push((rows, 0)); }
                expected.sort_unstable();
                assert_eq!(merged, expected, "{label} {side}: merged cells");
                // The first piece keeps the content.
                assert_eq!(editor.cell_paragraph(version, cell).unwrap(), "한😀", "{label} {side}");
                for row in 0..rows {
                    for column in 0..columns {
                        if (row, column) != (0, 0) {
                            assert_eq!(editor.cell_paragraph(version, CellParagraph { row, column, ..cell }).unwrap(), "", "{label} {side}");
                        }
                    }
                }
            }
            let undone = editor.undo(divided).unwrap();
            assert_eq!(editor.page_layout(undone, 0..1).unwrap(), original, "{label}");
            assert!(std::fs::read(&input).unwrap() == bytes, "{label}: the source file is unchanged");
        }
    }
}
