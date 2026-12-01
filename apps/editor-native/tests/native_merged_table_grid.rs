use jueony_editor_native::{
    open, CellParagraph, CellTextRange, DocumentError, DocumentFormat, DocumentPage, DocumentVersion, Jueony,
    MergedTableEdit, PageLength, Paragraph, ReplaceCellText, TableAddress, TableDimensions, TableSpanEdit,
    TextPosition,
};

const HOST: Paragraph = Paragraph { section: 0, index: 0 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn cell(table: TableAddress, row: u16, column: u16) -> CellParagraph {
    CellParagraph { table, row, column, paragraph: 0 }
}

#[path = "support/merged_grid_fixture.rs"]
mod merged_grid_fixture;

fn encodings(editor: &Jueony, version: DocumentVersion) -> [Vec<u8>; 2] {
    FORMATS.map(|format| editor.encode_document(version, format)
        .unwrap_or_else(|error| panic!("{format:?} save: {error:?}")))
}

/// A 3×3 table with one merged rectangle, saved in both formats.
fn fixture(editor: &mut Jueony, texts: &[(u16, u16, &str)], start: (u16, u16), end: (u16, u16)) -> [Vec<u8>; 2] {
    let blank = editor.create_document().expect("fixture: blank document");
    let created = editor.insert_table_with_width(
        blank, TextPosition { paragraph: HOST, byte: 0 }, 3, 3, PageLength(27_000),
    ).expect("fixture: 3x3 table");
    let table = created.table;
    let mut version = created.version;
    for &(row, column, replacement) in texts {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: cell(table, row, column), bytes: 0..0 }, replacement,
        }).expect("fixture: cell text").version;
    }
    let merged = editor.edit_table_span(version, table, TableSpanEdit::Merge { start, end }).expect("fixture: merge");
    // A created table keeps an extra display height above its rows, so its stored rows are not the
    // drawn rows. Store explicit row heights and their exact sum, as a Hangul file does.
    let package = editor.encode_document(merged, DocumentFormat::Hwpx).expect("fixture: HWPX save");
    let exact = editor.open_document(&merged_grid_fixture::exact_row_heights(&package, &[2400, 2600, 2800]))
        .expect("fixture: reopen with exact row heights");
    encodings(editor, exact)
}

/// Row 0 is one title cell across the three columns.
fn title_fixture(editor: &mut Jueony) -> [Vec<u8>; 2] {
    fixture(editor, &[
        (0, 0, "제목🙂"), (1, 0, "가"), (1, 1, "나"), (1, 2, "다"), (2, 0, "라"), (2, 1, "마"), (2, 2, "바"),
    ], (0, 0), (0, 2))
}

/// The middle column of rows 1–2 is one vertical merge.
fn vertical_fixture(editor: &mut Jueony) -> [Vec<u8>; 2] {
    fixture(editor, &[
        (0, 0, "머리1"), (0, 1, "머리2"), (0, 2, "머리3"), (1, 0, "가"), (1, 1, "구분🙂"), (1, 2, "나"),
        (2, 0, "다"), (2, 2, "라"),
    ], (1, 1), (2, 1))
}

struct Owner {
    row: u16,
    column: u16,
    bounds: jueony_editor_native::PageRect,
}

fn merged_owner(page: &DocumentPage, table: TableAddress) -> Owner {
    let mut owners = page.merged_cells.iter().filter(|region| region.table == table);
    let owner = owners.next().unwrap();
    assert!(owners.next().is_none());
    Owner { row: owner.row, column: owner.column, bounds: owner.bounds }
}

fn text_inside(page: &DocumentPage, bounds: jueony_editor_native::PageRect) -> String {
    page.text.iter().filter(|run| {
        let x = run.bounds.x + run.bounds.width / 2.0;
        let y = run.bounds.y + run.bounds.height / 2.0;
        x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
    }).map(|run| run.text.as_str()).collect()
}

fn assert_cells(editor: &Jueony, version: DocumentVersion, table: TableAddress, expected: &[(u16, u16, &str)]) {
    for &(row, column, text) in expected {
        assert_eq!(editor.cell_paragraph(version, cell(table, row, column)).unwrap(), text, "cell {row},{column}");
    }
}

#[test]
fn n007_title_merge_survives_row_insert_and_blank_row_delete_in_both_formats() {
    let mut editor = open();
    for (format, input) in FORMATS.into_iter().zip(title_fixture(&mut editor)) {
        let original = editor.open_document(&input).unwrap_or_else(|error| panic!("{format:?} open input: {error:?}"));
        let table = editor.tables(original, HOST).unwrap()[0];
        let before = encodings(&editor, original);
        let before_layout = editor.page_layout(original, 0..1).unwrap();
        assert_eq!((merged_owner(&before_layout.pages[0], table).row, merged_owner(&before_layout.pages[0], table).column), (0, 0));

        // The simple ports keep refusing merged tables.
        assert!(matches!(editor.insert_simple_table_row(original, table, 2), Err(DocumentError::Unsupported)));
        assert!(matches!(editor.delete_empty_table_row(original, table, 1), Err(DocumentError::Unsupported)));
        assert_eq!(encodings(&editor, original), before);

        let (inserted, size) = editor.edit_merged_table_grid(original, table, MergedTableEdit::InsertRow { index: 2 })
            .unwrap_or_else(|error| panic!("{format:?} insert row 2 under the title: {error:?}"));
        assert_eq!(size, TableDimensions { rows: 4, columns: 3 });
        assert_eq!(inserted.revision, original.revision + 1);
        assert_eq!(
            editor.edit_merged_table_grid(original, table, MergedTableEdit::InsertRow { index: 2 }),
            Err(DocumentError::StaleVersion),
        );
        let after_insert = [
            (1, 0, "가"), (1, 1, "나"), (1, 2, "다"), (2, 0, ""), (2, 1, ""), (2, 2, ""),
            (3, 0, "라"), (3, 1, "마"), (3, 2, "바"),
        ];
        assert_cells(&editor, inserted, table, &after_insert);
        let inserted_bytes = encodings(&editor, inserted);
        for bytes in &inserted_bytes {
            let reopened = editor.open_document(bytes).unwrap();
            let table = editor.tables(reopened, HOST).unwrap()[0];
            assert_cells(&editor, reopened, table, &after_insert);
            let layout = editor.page_layout(reopened, 0..1).unwrap();
            assert_eq!(layout.total_pages, 1);
            let title = merged_owner(&layout.pages[0], table);
            assert_eq!((title.row, title.column), (0, 0));
            assert_eq!(text_inside(&layout.pages[0], title.bounds), "제목🙂");
            assert_eq!(layout.pages[0].table_cells.iter().filter(|region| region.table == table).count(), 9);
        }

        let undone = editor.undo(inserted).unwrap();
        assert_eq!(encodings(&editor, undone), before);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(encodings(&editor, redone), inserted_bytes);

        // An occupied row and the bottom row are kept by the blank-row deletion.
        for row in [1, 3] {
            let refused = editor.edit_merged_table_grid(redone, table, MergedTableEdit::DeleteRow { row, empty_only: true });
            assert!(matches!(refused, Err(DocumentError::Unsupported | DocumentError::InvalidRange)), "row {row}");
        }
        assert_eq!(encodings(&editor, redone), inserted_bytes);
        let (deleted, size) = editor.edit_merged_table_grid(
            redone, table, MergedTableEdit::DeleteRow { row: 2, empty_only: true },
        ).unwrap_or_else(|error| panic!("{format:?} delete blank row 2: {error:?}"));
        assert_eq!(size, TableDimensions { rows: 3, columns: 3 });
        assert_eq!(editor.page_layout(deleted, 0..1).unwrap(), before_layout);
        let restored = editor.undo(deleted).unwrap();
        assert_eq!(encodings(&editor, restored), inserted_bytes);
    }
}

#[test]
fn n007_vertical_merge_grows_and_shrinks_with_a_crossing_row_in_both_formats() {
    let mut editor = open();
    for (format, input) in FORMATS.into_iter().zip(vertical_fixture(&mut editor)) {
        let original = editor.open_document(&input).unwrap_or_else(|error| panic!("{format:?} open input: {error:?}"));
        let table = editor.tables(original, HOST).unwrap()[0];
        let before = encodings(&editor, original);
        let before_layout = editor.page_layout(original, 0..1).unwrap();
        let old_owner = merged_owner(&before_layout.pages[0], table);
        assert_eq!((old_owner.row, old_owner.column), (1, 1));

        // Row 2 lies inside the merge, so the merge grows by the new row.
        let (inserted, size) = editor.edit_merged_table_grid(original, table, MergedTableEdit::InsertRow { index: 2 })
            .unwrap_or_else(|error| panic!("{format:?} insert row 2 inside the merge: {error:?}"));
        assert_eq!(size, TableDimensions { rows: 4, columns: 3 });
        let after_insert = [(1, 0, "가"), (1, 2, "나"), (2, 0, ""), (2, 2, ""), (3, 0, "다"), (3, 2, "라")];
        assert_cells(&editor, inserted, table, &after_insert);
        for bytes in encodings(&editor, inserted) {
            let reopened = editor.open_document(&bytes).unwrap();
            let table = editor.tables(reopened, HOST).unwrap()[0];
            assert_cells(&editor, reopened, table, &after_insert);
            let layout = editor.page_layout(reopened, 0..1).unwrap();
            let page = &layout.pages[0];
            let owner = merged_owner(page, table);
            assert_eq!((owner.row, owner.column), (1, 1));
            assert_eq!(text_inside(page, owner.bounds), "구분🙂");
            let added = page.table_cells.iter()
                .find(|region| (region.table, region.row, region.column) == (table, 2, 0)).unwrap();
            assert!((owner.bounds.height - old_owner.bounds.height - added.bounds.height).abs() < 0.02);
            assert!((owner.bounds.width - old_owner.bounds.width).abs() < 0.02);
        }

        // Deleting the row that anchors the merge keeps its text in the remaining row.
        let (deleted, size) = editor.edit_merged_table_grid(
            inserted, table, MergedTableEdit::DeleteRow { row: 2, empty_only: true },
        ).unwrap_or_else(|error| panic!("{format:?} delete blank row 2: {error:?}"));
        assert_eq!(size, TableDimensions { rows: 3, columns: 3 });
        assert_eq!(editor.page_layout(deleted, 0..1).unwrap(), before_layout);
        let (anchored, size) = editor.edit_merged_table_grid(
            deleted, table, MergedTableEdit::DeleteRow { row: 1, empty_only: false },
        ).unwrap_or_else(|error| panic!("{format:?} delete the merge anchor row 1: {error:?}"));
        assert_eq!(size, TableDimensions { rows: 2, columns: 3 });
        assert_cells(&editor, anchored, table, &[(1, 0, "다"), (1, 1, "구분🙂"), (1, 2, "라")]);
        let first = editor.undo(anchored).unwrap();
        let second = editor.undo(first).unwrap();
        let third = editor.undo(second).unwrap();
        assert_eq!(encodings(&editor, third), before);
    }
}

#[test]
fn n007_column_insert_extends_title_merge_and_reverses_hwp_and_refuses_converted_hwpx() {
    let mut editor = open();
    let [hwp, hwpx] = title_fixture(&mut editor);
    // A document made from the blank template and saved as HWPX carries the HWP5 origin marker.
    // The ID-preserving HWPX writer covers pure XML packages only, so this one is refused unchanged.
    // The wrapper test `n007_span_grid_hwpx_column_keeps_surviving_paragraph_ids_and_reverses`
    // covers a pure XML package.
    let converted = editor.open_document(&hwpx).expect("open converted HWPX input");
    let converted_table = editor.tables(converted, HOST).unwrap()[0];
    let unchanged = encodings(&editor, converted);
    assert!(matches!(
        editor.edit_merged_table_grid(converted, converted_table, MergedTableEdit::InsertColumn { index: 1 }),
        Err(DocumentError::Unsupported),
    ));
    assert_eq!(encodings(&editor, converted), unchanged);

    for (format, input) in [(DocumentFormat::Hwp, hwp)] {
        let original = editor.open_document(&input).unwrap_or_else(|error| panic!("{format:?} open input: {error:?}"));
        let table = editor.tables(original, HOST).unwrap()[0];
        let before = encodings(&editor, original);
        let before_layout = editor.page_layout(original, 0..1).unwrap();
        let old_title = merged_owner(&before_layout.pages[0], table);
        let (inserted, size) = editor.edit_merged_table_grid(original, table, MergedTableEdit::InsertColumn { index: 1 })
            .unwrap_or_else(|error| panic!("{format:?} insert column 1 under the title: {error:?}"));
        assert_eq!(size, TableDimensions { rows: 3, columns: 4 });
        let after_insert = [
            (1, 0, "가"), (1, 1, ""), (1, 2, "나"), (1, 3, "다"), (2, 0, "라"), (2, 1, ""), (2, 2, "마"), (2, 3, "바"),
        ];
        assert_cells(&editor, inserted, table, &after_insert);
        // HWPX saves the surviving paragraph IDs, so a second save is byte-identical.
        let saved = editor.encode_document(inserted, format).unwrap();
        assert_eq!(editor.encode_document(inserted, format).unwrap(), saved, "{format:?}");
        let reopened = editor.open_document(&saved).unwrap();
        let reopened_table = editor.tables(reopened, HOST).unwrap()[0];
        assert_cells(&editor, reopened, reopened_table, &after_insert);
        let layout = editor.page_layout(reopened, 0..1).unwrap();
        let title = merged_owner(&layout.pages[0], reopened_table);
        assert_eq!(text_inside(&layout.pages[0], title.bounds), "제목🙂");
        let added = layout.pages[0].table_cells.iter()
            .find(|region| (region.table, region.row, region.column) == (reopened_table, 1, 1)).unwrap();
        assert!((title.bounds.width - old_title.bounds.width - added.bounds.width).abs() < 0.02);

        assert!(matches!(
            editor.edit_merged_table_grid(inserted, table, MergedTableEdit::DeleteColumn { column: 2, empty_only: true }),
            Err(DocumentError::Unsupported),
        ), "{format:?}: an occupied column stays");
        let (deleted, size) = editor.edit_merged_table_grid(
            inserted, table, MergedTableEdit::DeleteColumn { column: 1, empty_only: true },
        ).unwrap_or_else(|error| panic!("{format:?} delete blank column 1: {error:?}"));
        assert_eq!(size, TableDimensions { rows: 3, columns: 3 });
        assert_eq!(editor.page_layout(deleted, 0..1).unwrap(), before_layout);
        let widened = editor.undo(deleted).unwrap();
        let undone = editor.undo(widened).unwrap();
        assert_eq!(encodings(&editor, undone), before);
    }
}
