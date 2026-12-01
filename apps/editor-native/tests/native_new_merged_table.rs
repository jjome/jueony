//! The basic N007 and N010 flow in a new document: make a table, merge a title, then insert
//! and delete rows and columns or fill dates and integers, each as one undo step, before and
//! after saving. Nothing adjusts the new table's stored sizes.

use jueony_editor_native::{
    open, CellParagraph, CellTextRange, DocumentFormat, DocumentVersion, Jueony, MergedTableEdit, PageLength,
    Paragraph, ReplaceCellText, TableAddress, TableDateStep, TableDimensions, TableSpanEdit, TableValueEdit,
    TableValueOutcome, TextPosition,
};

const HOST: Paragraph = Paragraph { section: 0, index: 0 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn cell(table: TableAddress, row: u16, column: u16) -> CellParagraph {
    CellParagraph { table, row, column, paragraph: 0 }
}

fn encodings(editor: &Jueony, version: DocumentVersion) -> [Vec<u8>; 2] {
    FORMATS.map(|format| editor.encode_document(version, format)
        .unwrap_or_else(|error| panic!("{format:?} save: {error:?}")))
}

/// A new 3×3 table whose first row is merged into one title, in an unsaved document.
fn new_titled_table(editor: &mut Jueony, texts: &[(u16, u16, &str)]) -> (DocumentVersion, TableAddress) {
    let blank = editor.create_document().expect("new document");
    let created = editor.insert_table_with_width(
        blank, TextPosition { paragraph: HOST, byte: 0 }, 3, 3, PageLength(27_000),
    ).expect("new 3x3 table");
    let table = created.table;
    let mut version = created.version;
    for &(row, column, replacement) in [(0, 0, "일정표🙂")].iter().chain(texts) {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: cell(table, row, column), bytes: 0..0 }, replacement,
        }).expect("cell text").version;
    }
    let merged = editor.edit_table_span(version, table, TableSpanEdit::Merge { start: (0, 0), end: (0, 2) })
        .expect("title merge");
    (merged, table)
}

/// The merged title and the unmerged rectangle under it, as the page shows them.
fn shown_grid(editor: &Jueony, version: DocumentVersion, table: TableAddress) -> ((u16, u16), (u16, u16), (u16, u16)) {
    let layout = editor.page_layout(version, 0..1).expect("page layout");
    assert_eq!(layout.total_pages, 1);
    let page = &layout.pages[0];
    let titles: Vec<_> = page.merged_cells.iter().filter(|region| region.table == table)
        .map(|region| (region.row, region.column)).collect();
    let [title] = titles[..] else { panic!("one merged title: {titles:?}") };
    let cells: Vec<_> = page.table_cells.iter().filter(|region| region.table == table)
        .map(|region| (region.row, region.column)).collect();
    let top_left = cells.iter().copied().min().expect("unmerged cells");
    let bottom_right = (cells.iter().map(|at| at.0).max().unwrap(), cells.iter().map(|at| at.1).max().unwrap());
    (title, top_left, bottom_right)
}

fn assert_cells(editor: &Jueony, version: DocumentVersion, table: TableAddress, expected: &[(u16, u16, &str)], label: &str) {
    for &(row, column, text) in expected {
        assert_eq!(editor.cell_paragraph(version, cell(table, row, column)).unwrap(), text, "{label}: cell {row},{column}");
    }
}

#[test]
fn n007_new_document_merged_table_inserts_and_deletes_rows_and_columns_as_single_edits() {
    let mut editor = open();
    let (original, table) = new_titled_table(&mut editor, &[(1, 0, "가"), (1, 1, "나"), (2, 2, "다")]);
    let before = encodings(&editor, original);
    let before_layout = editor.page_layout(original, 0..1).unwrap();
    let (title, top_left, _) = shown_grid(&editor, original, table);
    assert_eq!((title, top_left), ((0, 0), (1, 0)));

    // Under the title, before the first body row.
    let (inserted, size) = editor.edit_merged_table_grid(original, table, MergedTableEdit::InsertRow { index: top_left.0 })
        .unwrap_or_else(|error| panic!("new document: insert row under the title: {error:?}"));
    assert_eq!(size, TableDimensions { rows: 4, columns: 3 });
    assert_eq!(inserted.revision, original.revision + 1);
    assert_cells(&editor, inserted, table, &[(0, 0, "일정표🙂"), (1, 0, ""), (2, 0, "가"), (2, 1, "나"), (3, 2, "다")], "row");
    // Storing the drawn rows belongs to the same edit, so one undo restores the new table.
    let undone = editor.undo(inserted).unwrap();
    assert_eq!(encodings(&editor, undone), before);
    assert_eq!(editor.page_layout(undone, 0..1).unwrap(), before_layout);
    let redone = editor.redo(undone).unwrap();

    let (widened, size) = editor.edit_merged_table_grid(redone, table, MergedTableEdit::InsertColumn { index: top_left.1 + 1 })
        .unwrap_or_else(|error| panic!("new document: insert column under the title: {error:?}"));
    assert_eq!(size, TableDimensions { rows: 4, columns: 4 });
    let edited = [(0, 0, "일정표🙂"), (2, 0, "가"), (2, 1, ""), (2, 2, "나"), (3, 3, "다")];
    assert_cells(&editor, widened, table, &edited, "column");
    assert_eq!(shown_grid(&editor, widened, table).0, (0, 0));
    for (format, bytes) in FORMATS.into_iter().zip(encodings(&editor, widened)) {
        let reopened = editor.open_document(&bytes).unwrap_or_else(|error| panic!("{format:?} reopen: {error:?}"));
        let table = editor.tables(reopened, HOST).unwrap()[0];
        assert_cells(&editor, reopened, table, &edited, &format!("{format:?} reopened"));
        assert_eq!(shown_grid(&editor, reopened, table).0, (0, 0), "{format:?}");
    }

    let (narrowed, _) = editor.edit_merged_table_grid(widened, table, MergedTableEdit::DeleteColumn { column: top_left.1 + 1, empty_only: true })
        .unwrap_or_else(|error| panic!("new document: delete the blank column: {error:?}"));
    let (restored, size) = editor.edit_merged_table_grid(narrowed, table, MergedTableEdit::DeleteRow { row: top_left.0, empty_only: true })
        .unwrap_or_else(|error| panic!("new document: delete the blank row: {error:?}"));
    assert_eq!(size, TableDimensions { rows: 3, columns: 3 });
    assert_eq!(editor.page_layout(restored, 0..1).unwrap(), before_layout);
}

#[test]
fn n010_new_document_merged_table_fills_dates_and_integers_as_single_edits() {
    let mut editor = open();
    let step = TableDateStep::Months(1);
    let (original, table) = new_titled_table(&mut editor, &[(1, 0, "2024.01.31"), (2, 0, "2024.02.29")]);
    let before = encodings(&editor, original);
    let before_layout = editor.page_layout(original, 0..1).unwrap();
    let (_, top_left, bottom_right) = shown_grid(&editor, original, table);
    assert_eq!(editor.preview_table_date_grid(original, cell(table, top_left.0, top_left.1), bottom_right, step)
        .unwrap_or_else(|error| panic!("new document: date grid preview: {error:?}")),
        ["2024.02.29", "2024.03.31", "2024.03.29", "2024.04.29"]);
    let receipt = editor.edit_table_values(original, TableValueEdit::FillDateGrid {
        top_left: cell(table, top_left.0, top_left.1), bottom_right, step,
    }).unwrap_or_else(|error| panic!("new document: date grid fill: {error:?}"));
    assert_eq!(receipt.outcome, TableValueOutcome::DatesFilled(4));
    assert_eq!(receipt.version.revision, original.revision + 1);
    let filled = [(1, 1, "2024.02.29"), (1, 2, "2024.03.31"), (2, 1, "2024.03.29"), (2, 2, "2024.04.29")];
    assert_cells(&editor, receipt.version, table, &filled, "dates");
    let after = editor.page_layout(receipt.version, 0..1).unwrap();
    assert_eq!(after.pages[0].table_cells, before_layout.pages[0].table_cells, "a fill keeps every cell in place");
    for (format, bytes) in FORMATS.into_iter().zip(encodings(&editor, receipt.version)) {
        let reopened = editor.open_document(&bytes).unwrap_or_else(|error| panic!("{format:?} reopen: {error:?}"));
        let table = editor.tables(reopened, HOST).unwrap()[0];
        assert_cells(&editor, reopened, table, &filled, &format!("{format:?} dates"));
    }
    let undone = editor.undo(receipt.version).unwrap();
    assert_eq!(encodings(&editor, undone), before);

    let (original, table) = new_titled_table(&mut editor, &[(1, 0, "1"), (1, 1, "3"), (2, 0, "10"), (2, 1, "20")]);
    let before = encodings(&editor, original);
    let (_, top_left, bottom_right) = shown_grid(&editor, original, table);
    let first = cell(table, top_left.0, top_left.1);
    assert_eq!(editor.preview_table_integers(original, first, bottom_right)
        .unwrap_or_else(|error| panic!("new document: integer grid preview: {error:?}")), ["5", "30"]);
    let integers = editor.fill_table_integers(original, first, bottom_right)
        .unwrap_or_else(|error| panic!("new document: integer grid fill: {error:?}"));
    assert_eq!(integers.version.revision, original.revision + 1);
    assert_cells(&editor, integers.version, table, &[(1, 2, "5"), (2, 2, "30")], "integers");
    for (format, bytes) in FORMATS.into_iter().zip(encodings(&editor, integers.version)) {
        let reopened = editor.open_document(&bytes).unwrap_or_else(|error| panic!("{format:?} reopen: {error:?}"));
        let table = editor.tables(reopened, HOST).unwrap()[0];
        assert_cells(&editor, reopened, table, &[(1, 2, "5"), (2, 2, "30")], &format!("{format:?} integers"));
    }
    let undone = editor.undo(integers.version).unwrap();
    assert_eq!(encodings(&editor, undone), before);
}

#[test]
fn n007_saved_new_document_merged_table_takes_column_edits_after_reopening_in_both_formats() {
    let mut editor = open();
    let (made, _) = new_titled_table(&mut editor, &[(1, 0, "가"), (2, 1, "나")]);
    // The HWPX save of a new document is a converted package with the HWP5 origin marker.
    for (format, bytes) in FORMATS.into_iter().zip(encodings(&editor, made)) {
        let original = editor.open_document(&bytes).unwrap_or_else(|error| panic!("{format:?} reopen: {error:?}"));
        let table = editor.tables(original, HOST).unwrap()[0];
        let before = encodings(&editor, original);
        let before_layout = editor.page_layout(original, 0..1).unwrap();
        let (_, top_left, _) = shown_grid(&editor, original, table);
        let index = top_left.1 + 1;

        let (widened, size) = editor.edit_merged_table_grid(original, table, MergedTableEdit::InsertColumn { index })
            .unwrap_or_else(|error| panic!("{format:?} saved new document: insert column under the title: {error:?}"));
        assert_eq!(size, TableDimensions { rows: 3, columns: 4 });
        assert_eq!(widened.revision, original.revision + 1);
        let edited = [(0, 0, "일정표🙂"), (1, 0, "가"), (1, 1, ""), (2, 1, ""), (2, 2, "나")];
        assert_cells(&editor, widened, table, &edited, &format!("{format:?} widened"));
        assert_eq!(shown_grid(&editor, widened, table).0, (0, 0));
        // The same-format save reopens with the widened title and every cell.
        let saved = editor.encode_document(widened, format).unwrap();
        let reopened = editor.open_document(&saved).unwrap_or_else(|error| panic!("{format:?} reopen widened: {error:?}"));
        let reopened_table = editor.tables(reopened, HOST).unwrap()[0];
        assert_cells(&editor, reopened, reopened_table, &edited, &format!("{format:?} widened and reopened"));
        assert_eq!(shown_grid(&editor, reopened, reopened_table).0, (0, 0), "{format:?}");
        // One undo restores the reopened file.
        let undone = editor.undo(widened).unwrap();
        assert_eq!(encodings(&editor, undone), before, "{format:?}");
        let redone = editor.redo(undone).unwrap();

        // An occupied column stays. The blank one comes out and the table is drawn as it was.
        let occupied = editor.edit_merged_table_grid(redone, table, MergedTableEdit::DeleteColumn { column: index + 1, empty_only: true });
        assert!(occupied.is_err(), "{format:?}: {occupied:?}");
        let (narrowed, size) = editor.edit_merged_table_grid(redone, table, MergedTableEdit::DeleteColumn { column: index, empty_only: true })
            .unwrap_or_else(|error| panic!("{format:?} saved new document: delete the blank column: {error:?}"));
        assert_eq!(size, TableDimensions { rows: 3, columns: 3 });
        assert_eq!(editor.page_layout(narrowed, 0..1).unwrap(), before_layout, "{format:?}");
    }
}
