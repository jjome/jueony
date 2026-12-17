use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentError, DocumentFormat, DocumentVersion, Jueony, Paragraph,
    ReplaceCellText, TextPosition, open,
};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };

#[path = "support/cell_subdivision_fixture.rs"]
mod row_fixture;

#[test]
fn r04_invalid_table_dimensions_are_invalid_range_in_both_formats() {
    use jueony_editor_native::PageLength;

    let at = TextPosition { paragraph: BODY, byte: 0 };
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let bytes = editor.encode_document(blank, format).unwrap();
        let saved = editor.open_document(&bytes).unwrap();
        let before = editor.encode_document(saved, format).unwrap();
        for (rows, columns) in [(0, 1), (1, 0), (1, 257)] {
            assert_eq!(editor.insert_table(saved, at, rows, columns), Err(DocumentError::InvalidRange), "{format:?}");
            assert_eq!(editor.insert_table_with_width(saved, at, rows, columns, PageLength(7200)).err(),
                Some(DocumentError::InvalidRange), "{format:?}");
        }
        assert_eq!(editor.encode_document(saved, format).unwrap(), before, "{format:?}");
        assert_eq!(editor.undo(saved), Err(DocumentError::HistoryUnavailable));
        let changed = editor.insert_table(saved, at, 1, 1).unwrap();
        assert_eq!(changed.revision, saved.revision + 1);
        assert!(editor.undo(changed).is_ok());
    }
}

fn first_cell(editor: &Jueony, version: DocumentVersion) -> CellParagraph {
    let tables = editor.tables(version, BODY).unwrap();
    assert_eq!(tables.len(), 1);
    CellParagraph { table: tables[0], row: 0, column: 0, paragraph: 0 }
}

#[test]
fn a037_empty_table_row_delete_is_guarded_in_both_formats() {
    use jueony_editor_native::{TablePageBreak, TablePagination, TableSpanEdit};
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: BODY, byte: 0 };
    let seed = editor.insert_table(blank, at, 3, 2).unwrap();
    let first = first_cell(&editor, seed);
    let mut version = seed;
    for (row, replacement) in [(0, "위 셀🙂"), (2, "아래 셀😀")] {
        version = editor.replace_cell_text(ReplaceCellText {
            version,
            range: CellTextRange { paragraph: CellParagraph { row, ..first }, bytes: 0..0 },
            replacement,
        }).unwrap().version;
    }
    let empty = editor.create_document().unwrap();
    let empty = editor.insert_table(empty, at, 3, 2).unwrap();
    let headings = editor.set_table_pagination(empty, first_cell(&editor, empty).table, TablePagination {
        page_break: TablePageBreak::Row, header_rows: 2, repeat_header: true,
    }).unwrap();
    let plain = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
    let protected = editor.open_document(&row_fixture::protect_first_cell(&plain)).unwrap();
    let merged = editor.open_document(&plain).unwrap();
    let merged = editor.edit_table_span(merged, first.table, TableSpanEdit::Merge { start: (1, 0), end: (1, 1) }).unwrap();
    let nested = editor.open_document(include_bytes!("fixtures/g132-nested-span.hwpx")).unwrap();
    for (format, ext, caption) in [
        (DocumentFormat::Hwp, "hwp", include_bytes!("fixtures/object-stories.hwp").as_slice()),
        (DocumentFormat::Hwpx, "hwpx", include_bytes!("fixtures/object-stories.hwpx").as_slice()),
    ] {
        let input = scratch.path().join(format!("input.{ext}"));
        let original = editor.encode_document(version, format).unwrap();
        std::fs::write(&input, &original).unwrap();
        let current = editor.open_file(input.clone()).unwrap();
        let table = first_cell(&editor, current).table;
        let layout = editor.page_layout(current, 0..1).unwrap();
        let bogus = jueony_editor_native::TableAddress { control: usize::MAX, ..table };
        assert_eq!(editor.delete_empty_table_row(current, bogus, 1), Err(DocumentError::InvalidRange));
        assert_eq!(editor.delete_empty_table_row(current, table, 0), Err(DocumentError::Unsupported));
        assert_eq!(editor.delete_empty_table_row(current, table, 2), Err(DocumentError::InvalidRange));
        assert_eq!(editor.undo(current), Err(DocumentError::HistoryUnavailable));
        let (edited, dimensions) = editor.delete_empty_table_row(current, table, 1).unwrap();
        assert_eq!((dimensions.rows, dimensions.columns), (2, 2));
        assert_eq!(editor.delete_empty_table_row(current, table, 1), Err(DocumentError::StaleVersion));
        assert_eq!(edited.revision, current.revision + 1);
        let output = scratch.path().join(format!("copy.{ext}"));
        editor.save_new_file(edited, output.clone()).unwrap();
        let mut reader = open();
        let reopened = reader.open_file(output).unwrap();
        let pages = reader.page_layout(reopened, 0..1).unwrap();
        assert_eq!(pages.total_pages, 1);
        assert_eq!(pages.pages[0].table_cells.len(), 4);
        assert!(pages.pages[0].table_cells.iter().all(|cell| cell.table == table));
        assert_eq!(reader.cell_paragraph(reopened, first), Ok("위 셀🙂"));
        assert_eq!(reader.cell_paragraph(reopened, CellParagraph { row: 1, ..first }), Ok("아래 셀😀"));
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.page_layout(undone, 0..1).unwrap(), layout);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(input).unwrap(), original);

        let captioned = editor.open_document(caption).unwrap();
        let table = editor.tables(captioned, Paragraph { section: 0, index: 1 }).unwrap()[0];
        let before = editor.encode_document(captioned, format).unwrap();
        assert!(editor.delete_empty_table_row(captioned, table, 0).is_err());
        assert_eq!(editor.encode_document(captioned, format).unwrap(), before);
        assert_eq!(editor.undo(captioned), Err(DocumentError::HistoryUnavailable));
        for (unsupported, row) in [(merged, 1), (protected, 1), (nested, 0), (headings, 1)] {
            let bytes = editor.encode_document(unsupported, format).unwrap();
            let input = editor.open_document(&bytes).unwrap();
            let page = editor.page_layout(input, 0..1).unwrap();
            let table = page.pages[0].table_cells[0].table;
            let before = editor.encode_document(input, format).unwrap();
            assert_eq!(editor.delete_empty_table_row(input, table, row), Err(DocumentError::Unsupported));
            assert_eq!(editor.encode_document(input, format).unwrap(), before);
            assert_eq!(editor.undo(input), Err(DocumentError::HistoryUnavailable));
        }
    }
}

#[test]
fn a038_empty_table_column_delete_is_guarded_in_both_formats() {
    use jueony_editor_native::{TablePageBreak, TablePagination, TableSpanEdit};
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: BODY, byte: 0 };
    let seed = editor.insert_table(blank, at, 2, 3).unwrap();
    let first = first_cell(&editor, seed);
    let mut version = seed;
    for (column, replacement) in [(0, "왼쪽 셀🙂"), (2, "오른쪽 셀😀")] {
        version = editor.replace_cell_text(ReplaceCellText {
            version,
            range: CellTextRange { paragraph: CellParagraph { column, ..first }, bytes: 0..0 },
            replacement,
        }).unwrap().version;
    }
    let empty = editor.create_document().unwrap();
    let empty = editor.insert_table(empty, at, 2, 3).unwrap();
    let headings = editor.set_table_pagination(empty, first_cell(&editor, empty).table, TablePagination {
        page_break: TablePageBreak::Row, header_rows: 1, repeat_header: true,
    }).unwrap();
    let plain = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
    let protected = editor.open_document(&row_fixture::protect_first_cell(&plain)).unwrap();
    let merged = editor.open_document(&plain).unwrap();
    let merged = editor.edit_table_span(merged, first.table, TableSpanEdit::Merge { start: (0, 1), end: (0, 2) }).unwrap();
    let nested = editor.open_document(include_bytes!("fixtures/g132-nested-span.hwpx")).unwrap();
    for (format, ext, caption) in [
        (DocumentFormat::Hwp, "hwp", include_bytes!("fixtures/object-stories.hwp").as_slice()),
        (DocumentFormat::Hwpx, "hwpx", include_bytes!("fixtures/object-stories.hwpx").as_slice()),
    ] {
        let input = scratch.path().join(format!("input.{ext}"));
        let original = editor.encode_document(version, format).unwrap();
        std::fs::write(&input, &original).unwrap();
        let current = editor.open_file(input.clone()).unwrap();
        let table = first_cell(&editor, current).table;
        let layout = editor.page_layout(current, 0..1).unwrap();
        let bogus = jueony_editor_native::TableAddress { control: usize::MAX, ..table };
        assert_eq!(editor.delete_empty_table_column(current, bogus, 1), Err(DocumentError::InvalidRange));
        assert_eq!(editor.delete_empty_table_column(current, table, 0), Err(DocumentError::Unsupported));
        assert_eq!(editor.delete_empty_table_column(current, table, 2), Err(DocumentError::InvalidRange));
        assert_eq!(editor.undo(current), Err(DocumentError::HistoryUnavailable));
        let (edited, dimensions) = editor.delete_empty_table_column(current, table, 1).unwrap();
        assert_eq!((dimensions.rows, dimensions.columns), (2, 2));
        assert_eq!(editor.delete_empty_table_column(current, table, 1), Err(DocumentError::StaleVersion));
        assert_eq!(edited.revision, current.revision + 1);
        let output = scratch.path().join(format!("copy.{ext}"));
        editor.save_new_file(edited, output.clone()).unwrap();
        let mut reader = open();
        let reopened = reader.open_file(output).unwrap();
        let pages = reader.page_layout(reopened, 0..1).unwrap();
        assert_eq!(pages.total_pages, 1);
        assert_eq!(pages.pages[0].table_cells.len(), 4);
        assert!(pages.pages[0].table_cells.iter().all(|cell| cell.table == table));
        assert_eq!(reader.cell_paragraph(reopened, first), Ok("왼쪽 셀🙂"));
        assert_eq!(reader.cell_paragraph(reopened, CellParagraph { column: 1, ..first }), Ok("오른쪽 셀😀"));
        for cell in &pages.pages[0].table_cells {
            let old_column = if cell.column == 0 { 0 } else { 2 };
            let previous = layout.pages[0].table_cells.iter()
                .find(|old| old.row == cell.row && old.column == old_column).unwrap();
            let units = |dip: f64| (dip * 75.0).round() as i64;
            assert_eq!(units(cell.bounds.width), units(previous.bounds.width));
            assert_eq!(units(cell.bounds.height), units(previous.bounds.height));
            assert_eq!(units(cell.bounds.y), units(previous.bounds.y));
        }
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.page_layout(undone, 0..1).unwrap(), layout);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(input).unwrap(), original);

        let captioned = editor.open_document(caption).unwrap();
        let table = editor.tables(captioned, Paragraph { section: 0, index: 1 }).unwrap()[0];
        let before = editor.encode_document(captioned, format).unwrap();
        assert!(editor.delete_empty_table_column(captioned, table, 0).is_err());
        assert_eq!(editor.encode_document(captioned, format).unwrap(), before);
        assert_eq!(editor.undo(captioned), Err(DocumentError::HistoryUnavailable));
        for (unsupported, column) in [(merged, 1), (protected, 1), (nested, 0), (headings, 1)] {
            let bytes = editor.encode_document(unsupported, format).unwrap();
            let input = editor.open_document(&bytes).unwrap();
            let page = editor.page_layout(input, 0..1).unwrap();
            let table = page.pages[0].table_cells[0].table;
            let before = editor.encode_document(input, format).unwrap();
            assert_eq!(editor.delete_empty_table_column(input, table, column), Err(DocumentError::Unsupported));
            assert_eq!(editor.encode_document(input, format).unwrap(), before);
            assert_eq!(editor.undo(input), Err(DocumentError::HistoryUnavailable));
        }
    }
}

#[test]
fn table_commands_bind_the_cell_edit_to_a_version_and_round_trip_it() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let table = editor.insert_table(blank, TextPosition { paragraph: BODY, byte: 0 }, 2, 2).unwrap();
    let address = first_cell(&editor, table);
    let edited = editor.replace_cell_text(ReplaceCellText {
        version: table,
        range: CellTextRange { paragraph: address, bytes: 0..0 },
        replacement: "표 셀🙂",
    }).unwrap();

    assert_eq!(edited.caret.paragraph, address);
    assert_eq!(edited.caret.byte, "표 셀🙂".len());
    assert_eq!(editor.cell_paragraph(table, address), Err(DocumentError::StaleVersion));
    let matching = editor.replace_cell_text(ReplaceCellText {
        version: edited.version,
        range: CellTextRange { paragraph: address, bytes: 0..edited.caret.byte },
        replacement: "표 셀🙂",
    }).unwrap();
    assert_eq!(matching.version, edited.version);
    assert_eq!(editor.cell_paragraph(edited.version, CellParagraph { column: 1, ..address }).unwrap(), "");
    let layout = editor.page_layout(edited.version, 0..1).unwrap();
    let page = &layout.pages[0];
    assert_eq!(page.tables.len(), 1);
    assert_eq!(page.table_cells.len(), 4);
    let bounds = page.table_cells.iter()
        .find(|cell| cell.table == address.table && cell.row == 0 && cell.column == 0)
        .unwrap().bounds;
    let hit = page.table_cell_at(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).unwrap();
    assert_eq!((hit.table, hit.row, hit.column), (address.table, 0, 0));
    assert!(page.table_cell_at(f64::NAN, bounds.y).is_none());

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(edited.version, format).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        let reopened_cell = first_cell(&editor, reopened);
        assert_eq!(editor.cell_paragraph(reopened, reopened_cell).unwrap(), "표 셀🙂");
        let neighbor = CellParagraph { column: 1, ..reopened_cell };
        assert_eq!(editor.cell_paragraph(reopened, neighbor).unwrap(), "");
    }

    let undone = editor.undo(edited.version).unwrap();
    assert_eq!(editor.cell_paragraph(undone, address).unwrap(), "");
    let redone = editor.redo(undone).unwrap();
    assert_eq!(editor.cell_paragraph(redone, address).unwrap(), "표 셀🙂");
}

#[test]
fn row_insertion_moves_the_existing_cell_and_restores_with_one_undo() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let version = editor.insert_table(blank, TextPosition { paragraph: BODY, byte: 0 }, 2, 2).unwrap();
    let first = first_cell(&editor, version);
    let original = CellParagraph { row: 1, column: 1, ..first };
    let filled = editor.replace_cell_text(ReplaceCellText {
        version,
        range: CellTextRange { paragraph: original, bytes: 0..0 },
        replacement: "기존 셀",
    }).unwrap().version;
    assert_eq!(editor.insert_table_row(version, first.table, 1), Err(DocumentError::StaleVersion));
    assert_eq!(editor.insert_table_row(filled, first.table, 3), Err(DocumentError::InvalidRange));
    let row = editor.insert_table_row(filled, first.table, 1).unwrap();
    assert_eq!(row.inserted_row, 1);
    assert_eq!((row.dimensions.rows, row.dimensions.columns), (3, 2));
    assert_eq!(row.table, first.table);
    assert_eq!(editor.cell_paragraph(row.version, original).unwrap(), "");
    let shifted = CellParagraph { row: 2, ..original };
    assert_eq!(editor.cell_paragraph(row.version, shifted).unwrap(), "기존 셀");

    let undone = editor.undo(row.version).unwrap();
    assert_eq!(editor.cell_paragraph(undone, original).unwrap(), "기존 셀");
    assert_eq!(editor.cell_paragraph(undone, shifted), Err(DocumentError::InvalidRange));
    let redone = editor.redo(undone).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(redone, format).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        assert_eq!(editor.cell_paragraph(reopened, shifted).unwrap(), "기존 셀");
        assert_eq!(editor.cell_paragraph(reopened, original).unwrap(), "");
    }
}

#[test]
fn a035_simple_row_insertion_preserves_both_formats() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let seed = editor.insert_table(blank, TextPosition { paragraph: BODY, byte: 0 }, 2, 2).unwrap();
    let old_cell = CellParagraph { row: 1, column: 1, ..first_cell(&editor, seed) };
    let seed = editor.replace_cell_text(ReplaceCellText {
        version: seed, range: CellTextRange { paragraph: old_cell, bytes: 0..0 }, replacement: "기존 한😀",
    }).unwrap().version;
    let plain = editor.encode_document(seed, DocumentFormat::Hwpx).unwrap();
    let merged = editor.open_document(&plain).unwrap();
    let merged = editor.edit_table_span(merged, old_cell.table, jueony_editor_native::TableSpanEdit::Merge {
        start: (0, 0), end: (0, 1),
    }).unwrap();
    let protected = editor.open_document(&row_fixture::protect_first_cell(&plain)).unwrap();
    let tall = editor.open_document(&row_fixture::fixture(24000, false)).unwrap();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let input = dir.path().join(format!("source.{ext}"));
        let bytes = editor.encode_document(seed, format).unwrap();
        std::fs::write(&input, &bytes).unwrap();
        let version = editor.open_file(input.clone()).unwrap();
        let table = first_cell(&editor, version).table;
        let before = editor.page_layout(version, 0..1).unwrap();
        let foreign = jueony_editor_native::TableAddress { control: table.control + 1, ..table };
        assert_eq!(editor.insert_simple_table_row(version, foreign, 1), Err(DocumentError::InvalidRange));
        assert_eq!(editor.insert_simple_table_row(version, table, 3), Err(DocumentError::InvalidRange));
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        for index in [1, 2] {
            let fresh = editor.open_file(input.clone()).unwrap();
            let row = editor.insert_simple_table_row(fresh, table, index).unwrap();
            assert_eq!(editor.insert_simple_table_row(fresh, table, index), Err(DocumentError::StaleVersion));
            assert_eq!((row.table, row.inserted_row, row.dimensions.rows, row.dimensions.columns), (table, index, 3, 2));
            let output = dir.path().join(format!("edited-{index}.{ext}"));
            editor.save_new_file(row.version, output.clone()).unwrap();
            let mut reader = open();
            let saved = reader.open_file(output).unwrap();
            let pages = reader.page_layout(saved, 0..1).unwrap();
            assert_eq!(pages.total_pages, 1);
            assert_eq!(pages.pages[0].table_cells.len(), 6);
            assert!(pages.pages[0].table_cells.iter().all(|cell| cell.table == table));
            assert_eq!(pages.pages[0].tables[0].width, before.pages[0].tables[0].width);
            assert_eq!(reader.cell_paragraph(saved, CellParagraph { row: if index == 1 { 2 } else { 1 }, ..old_cell }).unwrap(), "기존 한😀");
            for column in 0..2 {
                assert_eq!(reader.cell_paragraph(saved, CellParagraph { row: index, column, ..old_cell }).unwrap(), "");
            }
            let undone = editor.undo(row.version).unwrap();
            assert_eq!(editor.page_layout(undone, 0..1).unwrap(), before);
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        }
        assert_eq!(std::fs::read(input).unwrap(), bytes);
        let nested = editor.open_document(include_bytes!("fixtures/g132-nested-span.hwpx")).unwrap();
        for unsupported in [merged, protected, nested] {
            let bytes = editor.encode_document(unsupported, format).unwrap();
            let fresh = editor.open_document(&bytes).unwrap();
            let target = editor.page_layout(fresh, 0..1).unwrap().pages[0].table_cells[0].table;
            let snapshot = editor.encode_document(fresh, format).unwrap();
            assert_eq!(editor.insert_simple_table_row(fresh, target, 1), Err(DocumentError::Unsupported));
            assert_eq!(editor.encode_document(fresh, format).unwrap(), snapshot);
            assert_eq!(editor.undo(fresh), Err(DocumentError::HistoryUnavailable));
        }
        let tall_bytes = editor.encode_document(tall, format).unwrap();
        let fresh = editor.open_document(&tall_bytes).unwrap();
        let table = first_cell(&editor, fresh).table;
        let page = editor.page_layout(fresh, 0..1).unwrap();
        assert_eq!(page.total_pages, 1);
        assert_eq!(page.pages[0].table_cells.len(), 4);
        let snapshot = editor.encode_document(fresh, format).unwrap();
        assert!(editor.insert_simple_table_row(fresh, table, 2).is_err());
        assert_eq!(editor.page_layout(fresh, 0..1).unwrap(), page);
        assert_eq!(editor.encode_document(fresh, format).unwrap(), snapshot);
        assert_eq!(editor.undo(fresh), Err(DocumentError::HistoryUnavailable));
    }
}

#[test]
fn exact_hwpx_table_split_is_one_domain_history_entry() {
    let original = include_bytes!("fixtures/a048-exact-split.hwpx");
    let mut editor = open();
    let version = editor.open_document(original).unwrap();
    let front = first_cell(&editor, version).table;
    assert!(editor.split_table_at_row(version, front, 0).is_err());
    let (edited, rear) = editor.split_table_at_row(version, front, 1).unwrap();
    assert_eq!(edited.revision, version.revision + 1);
    assert!(matches!(rear.anchor.index - front.anchor.index, 1 | 2), "{rear:?}");
    assert_eq!(editor.split_table_at_row(version, front, 1), Err(DocumentError::StaleVersion));
    let bytes = editor.encode_document(edited, DocumentFormat::Hwpx).unwrap();
    let mut reader = open();
    let saved = reader.open_document(&bytes).unwrap();
    assert_eq!(reader.tables(saved, rear.anchor).unwrap(), vec![rear]);
    assert_eq!(reader.cell_paragraph(saved, CellParagraph {
        table: rear, row: 0, column: 0, paragraph: 0,
    }).unwrap(), "뒤🦀");
    let undone = editor.undo(edited).unwrap();
    let baseline = reader.open_document(original).unwrap();
    assert_eq!(editor.encode_document(undone, DocumentFormat::Hwpx).unwrap(),
               reader.encode_document(baseline, DocumentFormat::Hwpx).unwrap());
    let redone = editor.redo(undone).unwrap();
    assert_eq!(editor.encode_document(redone, DocumentFormat::Hwpx).unwrap(), bytes);
}

#[test]
fn compatible_hwpx_pair_joins_as_one_history_entry_and_reopens() {
    use jueony_editor_native::PageLength;

    let bytes = include_bytes!("fixtures/a048-exact-split.hwpx");
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("original.hwpx");
    let copy = scratch.path().join("joined.hwpx");
    std::fs::write(&source, bytes).unwrap();
    let mut editor = open();
    let original = editor.open_file(source.clone()).unwrap();
    let front = first_cell(&editor, original).table;
    let (split, rear) = editor.split_table_at_row(original, front, 1).unwrap();
    // Hangul 2024 puts the second table in the very next paragraph (12-17); a table that does not
    // split at a page edge may keep the empty paragraph before it (HWP).
    assert!(matches!(rear.anchor.index - front.anchor.index, 1 | 2), "{rear:?}");
    let adjacent = Paragraph { index: rear.anchor.index + 1, ..rear.anchor };
    assert_eq!(editor.paragraph(split, adjacent), Ok("인접 본문"));
    assert_eq!(editor.page_layout(split, 0..1).unwrap().pages[0].tables.len(), 2);
    let split_bytes = editor.encode_document(split, DocumentFormat::Hwpx).unwrap();
    assert_eq!(editor.join_table_with_next(original, front, rear), Err(DocumentError::StaleVersion));
    assert_eq!(editor.join_table_with_next(split, front, front), Err(DocumentError::InvalidRange));
    assert_eq!(editor.encode_document(split, DocumentFormat::Hwpx).unwrap(), split_bytes);

    let mut incompatible = open();
    let mismatch = incompatible.open_document(&split_bytes).unwrap();
    let cell = CellParagraph { table: rear, row: 0, column: 0, paragraph: 0 };
    let (width, height) = incompatible.table_cell_size(mismatch, cell).unwrap();
    let changed = incompatible.set_table_cell_size(mismatch, cell, (PageLength(width.0 - 500), height)).unwrap();
    let changed_bytes = incompatible.encode_document(changed, DocumentFormat::Hwpx).unwrap();
    assert_eq!(incompatible.join_table_with_next(changed, front, rear), Err(DocumentError::Unsupported));
    assert_eq!(incompatible.encode_document(changed, DocumentFormat::Hwpx).unwrap(), changed_bytes);

    let joined = editor.join_table_with_next(split, front, rear).unwrap();
    assert_eq!(joined.revision, split.revision + 1);
    editor.save_new_file(joined, copy.clone()).unwrap();
    assert_eq!(std::fs::read(source).unwrap(), bytes.as_slice());
    let mut reader = open();
    let saved = reader.open_file(copy).unwrap();
    let merged = first_cell(&reader, saved);
    assert_eq!(merged.table, front);
    assert_eq!(reader.cell_paragraph(saved, CellParagraph { row: 1, ..merged }), Ok("뒤🦀"));
    assert_eq!(reader.paragraph(saved, Paragraph { index: front.anchor.index + 1, ..front.anchor }), Ok("인접 본문"));
    assert_eq!(reader.page_layout(saved, 0..1).unwrap().pages[0].tables.len(), 1);
    let undone = editor.undo(joined).unwrap();
    assert_eq!(editor.encode_document(undone, DocumentFormat::Hwpx).unwrap(), split_bytes);
}
