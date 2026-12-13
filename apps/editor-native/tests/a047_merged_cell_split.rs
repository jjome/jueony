//! A047 acceptance: splitting one merged cell of a one-page flat table back into its grid.
//!
//! Each test runs the same seed encoded as HWP and as HWPX and reopened in that format.
//! - Cell addresses: every grid position is its own cell again, the first cell keeps every
//!   paragraph, and the new cell holds one empty paragraph that takes the caret.
//! - Merge structure: no merged region remains for the table, and the untouched cells stay put.
//! - Row heights and column widths: the restored sizes are the ones that unmerged single cells
//!   witness, both as declared sizes and as drawn cell bounds.
//! - Page boundary: the table and its document stay on one page; a table that may break
//!   across pages is refused.
//! - Failure preservation: refused splits leave both encodings, the layout and the history as
//!   they were, and Undo restores the merged bytes exactly.

use jueony_editor_native::{
    CellParagraph, CellTextPosition, DocumentError, DocumentFormat, DocumentPage, DocumentVersion, FontSlant,
    FontWeight, Jueony, PageCaretRect, PageLayout, PageRect, Paragraph, TableAddress, TableCellRegion,
    TableSpanEdit, open,
};

const FORMATS: [(DocumentFormat, &str); 2] = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];
/// 2x2 table with unequal columns (9000 and 12500) and a bold italic cell at (1, 1).
const NARROW: &[u8] = include_bytes!("fixtures/narrow-table.hwpx");
const NARROW_HOST: Paragraph = Paragraph { section: 0, index: 1 };
/// 2x2 table whose left column is one merged cell over unequal rows (2000 and 2800).
const VERTICAL: &[u8] = include_bytes!("fixtures/g098-vertical-row.hwpx");
const VERTICAL_HOST: Paragraph = Paragraph { section: 0, index: 0 };
const GRID: [(u16, u16); 4] = [(0, 0), (0, 1), (1, 0), (1, 1)];
const MERGE_LOWER_ROW: TableSpanEdit = TableSpanEdit::Merge { start: (1, 0), end: (1, 1) };
const MERGE_WHOLE: TableSpanEdit = TableSpanEdit::Merge { start: (0, 0), end: (1, 1) };
const SPLIT_LOWER_ROW: TableSpanEdit = TableSpanEdit::Split { cell: (1, 0) };
const SPLIT_FIRST: TableSpanEdit = TableSpanEdit::Split { cell: (0, 0) };
/// Paragraphs of each narrow-table cell, in grid order, after its lower row was merged and split.
const NARROW_SPLIT_TEXT: [&[&str]; 4] = [&["ㄱ🙂 왼쪽"], &["오른쪽"], &["둘째 왼쪽", "표😀서식"], &[""]];
/// First paragraph of each vertical-table cell, in grid order, after the split.
const VERTICAL_SPLIT_TEXT: [&str; 4] = ["병합🙂", "위🦀", "", "아래🗑"];
/// Drawn geometry of the merged and the split grid may differ only by float rounding.
const TOLERANCE: f64 = 0.1;

fn cell(table: TableAddress, row: u16, column: u16, paragraph: usize) -> CellParagraph {
    CellParagraph { table, row, column, paragraph }
}

fn encodings(editor: &Jueony, version: DocumentVersion) -> [Vec<u8>; 2] {
    FORMATS.map(|(format, _)| editor.encode_document(version, format).unwrap())
}

fn reopen(editor: &mut Jueony, version: DocumentVersion, format: DocumentFormat) -> DocumentVersion {
    let bytes = editor.encode_document(version, format).unwrap();
    editor.open_document(&bytes).unwrap()
}

/// Reopens the seed in `format`, merges once, and reopens the merged document in the same format.
fn merged_copy(
    editor: &mut Jueony, seed: DocumentVersion, format: DocumentFormat, host: Paragraph, merge: TableSpanEdit,
) -> (DocumentVersion, TableAddress) {
    let original = reopen(editor, seed, format);
    let table = editor.tables(original, host).unwrap()[0];
    let merged = editor.edit_table_span(original, table, merge).unwrap();
    let reopened = reopen(editor, merged, format);
    let table = editor.tables(reopened, host).unwrap()[0];
    (reopened, table)
}

/// Declared (width, height) of each grid cell in HWP units. Only a complete grid answers.
fn declared_sizes(editor: &Jueony, version: DocumentVersion, table: TableAddress) -> [(u32, u32); 4] {
    GRID.map(|(row, column)| {
        let (width, height) = editor.table_cell_size(version, cell(table, row, column, 0)).unwrap();
        (width.0, height.0)
    })
}

fn grid_coordinates(page: &DocumentPage, table: TableAddress) -> Vec<(u16, u16)> {
    let mut cells: Vec<_> = page.table_cells.iter().filter(|region| region.table == table)
        .map(|region| (region.row, region.column)).collect();
    cells.sort_unstable();
    cells
}

fn merged_regions(page: &DocumentPage, table: TableAddress) -> Vec<TableCellRegion> {
    page.merged_cells.iter().filter(|region| region.table == table).copied().collect()
}

fn only_merged_region(page: &DocumentPage, table: TableAddress) -> TableCellRegion {
    let regions = merged_regions(page, table);
    let [owner] = regions.as_slice() else { panic!("expected one merged cell, found {regions:?}") };
    *owner
}

fn region(page: &DocumentPage, table: TableAddress, row: u16, column: u16) -> PageRect {
    let mut drawn = page.table_cells.iter()
        .filter(|region| (region.table, region.row, region.column) == (table, row, column));
    let first = drawn.next().unwrap_or_else(|| panic!("cell ({row}, {column}) is not drawn"));
    assert!(drawn.next().is_none(), "cell ({row}, {column}) is drawn twice");
    first.bounds
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < TOLERANCE
}

fn same_rect(a: PageRect, b: PageRect) -> bool {
    near(a.x, b.x) && near(a.y, b.y) && near(a.width, b.width) && near(a.height, b.height)
}

fn same_caret(a: PageCaretRect, b: PageCaretRect) -> bool {
    a.page_index == b.page_index && near(a.x, b.x) && near(a.y, b.y) && near(a.height, b.height)
}

fn union(a: PageRect, b: PageRect) -> PageRect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    PageRect {
        x, y,
        width: (a.x + a.width).max(b.x + b.width) - x,
        height: (a.y + a.height).max(b.y + b.height) - y,
    }
}

fn holds(bounds: PageRect, x: f64, y: f64) -> bool {
    x >= bounds.x && x <= bounds.x + bounds.width && y >= bounds.y && y <= bounds.y + bounds.height
}

fn holds_center(bounds: PageRect, inner: PageRect) -> bool {
    holds(bounds, inner.x + inner.width / 2.0, inner.y + inner.height / 2.0)
}

/// Text runs drawn inside `bounds` in reading order, with the format they are drawn in.
fn runs_inside(page: &DocumentPage, bounds: PageRect) -> Vec<(String, FontWeight, FontSlant, f64)> {
    let mut runs: Vec<_> = page.text.iter().filter(|run| holds_center(bounds, run.bounds)).collect();
    runs.sort_by(|a, b| a.baseline_y.total_cmp(&b.baseline_y).then(a.bounds.x.total_cmp(&b.bounds.x)));
    runs.into_iter().map(|run| (run.text.clone(), run.font_weight, run.font_slant, run.font_size)).collect()
}

fn text_inside(page: &DocumentPage, bounds: PageRect) -> String {
    runs_inside(page, bounds).into_iter().map(|(text, ..)| text).collect()
}

fn bold_text(page: &DocumentPage) -> String {
    page.text.iter().filter(|run| run.font_weight == FontWeight::Bold).map(|run| run.text.as_str()).collect()
}

fn bold_runs(page: &DocumentPage) -> Vec<(String, FontSlant, f64)> {
    page.text.iter().filter(|run| run.font_weight == FontWeight::Bold)
        .map(|run| (run.text.clone(), run.font_slant, run.font_size)).collect()
}

fn bold_runs_within(page: &DocumentPage, bounds: PageRect) -> bool {
    page.text.iter().filter(|run| run.font_weight == FontWeight::Bold).all(|run| holds_center(bounds, run.bounds))
}

fn assert_same_tables(page: &DocumentPage, old: &DocumentPage) {
    assert_eq!(page.tables.len(), old.tables.len());
    for (now, then) in page.tables.iter().zip(&old.tables) {
        assert!(same_rect(*now, *then), "table moved from {then:?} to {now:?}");
    }
}

/// A refused span edit reports `error` and keeps both encodings and the drawn page.
fn assert_refused(
    editor: &mut Jueony, version: DocumentVersion, table: TableAddress, edit: TableSpanEdit, error: DocumentError,
    case: &str,
) {
    let bytes = encodings(editor, version);
    let layout = editor.page_layout(version, 0..1).unwrap();
    assert!(!editor.can_edit_table_span(version, table, edit), "{case}: {edit:?}");
    assert_eq!(editor.edit_table_span(version, table, edit), Err(error), "{case}: {edit:?}");
    assert_eq!(encodings(editor, version), bytes, "{case}: {edit:?}");
    assert_eq!(editor.page_layout(version, 0..1).unwrap(), layout, "{case}: {edit:?}");
}

/// Checks the narrow table after its merged lower row was split back into the grid.
fn check_lower_row_split(
    editor: &Jueony, version: DocumentVersion, table: TableAddress, grid: [(u32, u32); 4],
    merged: &PageLayout, untouched_caret: PageCaretRect, source_bold: &[(String, FontSlant, f64)],
) {
    // Cell addresses: each grid position is one cell; both paragraphs stay in the first cell.
    for ((row, column), paragraphs) in GRID.into_iter().zip(NARROW_SPLIT_TEXT) {
        for (paragraph, text) in paragraphs.iter().enumerate() {
            assert_eq!(editor.cell_paragraph(version, cell(table, row, column, paragraph)), Ok(*text),
                "({row}, {column}) paragraph {paragraph}");
        }
        assert!(editor.cell_paragraph(version, cell(table, row, column, paragraphs.len())).is_err(),
            "({row}, {column}) has an extra paragraph");
    }
    assert_eq!(editor.paragraph(version, Paragraph { section: 0, index: 0 }), Ok("표 앞"));
    assert_eq!(editor.paragraph(version, Paragraph { section: 0, index: 2 }), Ok("표 뒤😀"));

    // Merge structure and page boundary.
    let layout = editor.page_layout(version, 0..1).unwrap();
    assert_eq!(layout.total_pages, 1);
    let (page, old) = (&layout.pages[0], &merged.pages[0]);
    assert_eq!(grid_coordinates(page, table), GRID);
    assert!(merged_regions(page, table).is_empty());
    assert!(!editor.can_edit_table_span(version, table, SPLIT_LOWER_ROW));

    // Widths and heights: the declared grid is the one the unmerged upper row witnessed before the merge.
    assert_eq!(declared_sizes(editor, version, table), grid);
    let owner = only_merged_region(old, table);
    let [upper_left, upper_right, first, added] = GRID.map(|(row, column)| region(page, table, row, column));
    assert!(same_rect(union(first, added), owner.bounds), "{first:?} + {added:?} != {:?}", owner.bounds);
    assert!(same_rect(upper_left, region(old, table, 0, 0)));
    assert!(same_rect(upper_right, region(old, table, 0, 1)));
    assert!(near(first.height, added.height));
    for (bounds, (width, _)) in [upper_left, upper_right, first, added].into_iter().zip(grid) {
        assert!(near(bounds.width, f64::from(width) / 75.0), "{bounds:?} is not {width} HWP units wide");
    }
    assert_same_tables(page, old);

    // Text and formatting stay in the first cell; the new cell is empty.
    assert_eq!(runs_inside(page, first), runs_inside(old, owner.bounds));
    assert!(text_inside(page, added).is_empty());
    assert_eq!(bold_text(page), "표😀서식");
    assert_eq!(bold_runs(page), source_bold);
    assert!(bold_runs_within(page, first));

    // Cursor: the new cell takes the caret and hit testing; the untouched cell keeps its caret.
    let added_at = CellTextPosition { paragraph: cell(table, 1, 1, 0), byte: 0 };
    let caret = editor.cell_caret_rect(version, added_at).unwrap();
    let middle = caret.y + caret.height / 2.0;
    assert_eq!(caret.page_index, 0);
    assert!(holds(added, caret.x, middle), "{caret:?} is outside {added:?}");
    assert_eq!(editor.hit_test_cell(version, 0, caret.x, middle), Ok(Some(added_at)));
    let untouched = CellTextPosition { paragraph: cell(table, 0, 1, 0), byte: 0 };
    let caret = editor.cell_caret_rect(version, untouched).unwrap();
    assert!(same_caret(caret, untouched_caret), "{caret:?} != {untouched_caret:?}");
}

/// Checks the vertical table after its merged left column was split back into the grid.
fn check_vertical_split(
    editor: &Jueony, version: DocumentVersion, table: TableAddress, format: DocumentFormat,
    merged: &PageLayout, untouched_caret: PageCaretRect,
) {
    // Cell addresses: each grid position is one cell with one paragraph.
    for ((row, column), text) in GRID.into_iter().zip(VERTICAL_SPLIT_TEXT) {
        assert_eq!(editor.cell_paragraph(version, cell(table, row, column, 0)), Ok(text), "({row}, {column})");
        assert!(editor.cell_paragraph(version, cell(table, row, column, 1)).is_err(), "({row}, {column})");
    }

    // Merge structure and page boundary.
    let layout = editor.page_layout(version, 0..1).unwrap();
    assert_eq!(layout.total_pages, 1);
    let (page, old) = (&layout.pages[0], &merged.pages[0]);
    assert_eq!(grid_coordinates(page, table), GRID);
    assert!(merged_regions(page, table).is_empty());
    assert!(!editor.can_edit_table_span(version, table, SPLIT_FIRST));

    // Row heights: each restored row takes the unequal height its unmerged right cell witnesses.
    let sizes = declared_sizes(editor, version, table);
    let [(first_width, first_height), (_, upper_height), (added_width, added_height), (_, lower_height)] = sizes;
    assert_eq!((first_height, added_height), (upper_height, lower_height));
    assert_ne!(first_height, added_height);
    assert_eq!(first_width, added_width);
    if format == DocumentFormat::Hwpx {
        assert_eq!(sizes, [(20977, 2000), (20977, 2000), (20977, 2800), (20977, 2800)]);
    }
    let owner = only_merged_region(old, table);
    let [first, upper, added, lower] = GRID.map(|(row, column)| region(page, table, row, column));
    assert!(same_rect(union(first, added), owner.bounds), "{first:?} + {added:?} != {:?}", owner.bounds);
    assert!(same_rect(upper, region(old, table, 0, 1)));
    assert!(same_rect(lower, region(old, table, 1, 1)));
    assert!(near(first.height, upper.height) && near(added.height, lower.height));
    assert!(!near(first.height, added.height));
    assert_same_tables(page, old);

    // Text and formatting stay in the first cell; the new cell is empty.
    let moved = runs_inside(page, first);
    assert!(!moved.is_empty());
    assert_eq!(moved, runs_inside(old, owner.bounds));
    assert!(text_inside(page, added).is_empty());

    // Cursor: both halves of the former merged cell take the caret.
    let added_at = CellTextPosition { paragraph: cell(table, 1, 0, 0), byte: 0 };
    let caret = editor.cell_caret_rect(version, added_at).unwrap();
    let middle = caret.y + caret.height / 2.0;
    assert_eq!(caret.page_index, 0);
    assert!(holds(added, caret.x, middle), "{caret:?} is outside {added:?}");
    assert_eq!(editor.hit_test_cell(version, 0, caret.x, middle), Ok(Some(added_at)));
    let first_at = CellTextPosition { paragraph: cell(table, 0, 0, 0), byte: 0 };
    let caret = editor.cell_caret_rect(version, first_at).unwrap();
    assert!(holds(first, caret.x, caret.y + caret.height / 2.0), "{caret:?} is outside {first:?}");
    let untouched = CellTextPosition { paragraph: cell(table, 0, 1, 0), byte: 0 };
    let caret = editor.cell_caret_rect(version, untouched).unwrap();
    assert!(same_caret(caret, untouched_caret), "{caret:?} != {untouched_caret:?}");
}

#[test]
fn a047_lower_row_split_restores_unequal_column_grid_and_keeps_text_and_format_in_first_cell() {
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let fixture = editor.open_document(NARROW).unwrap();
    for (format, extension) in FORMATS {
        let original = reopen(&mut editor, fixture, format);
        let table = editor.tables(original, NARROW_HOST).unwrap()[0];
        // Single-cell evidence: the upper row witnesses two unequal column widths.
        let grid = declared_sizes(&editor, original, table);
        assert_ne!(grid[0].0, grid[1].0);
        assert_eq!([grid[2].0, grid[3].0], [grid[0].0, grid[1].0]);
        if format == DocumentFormat::Hwpx {
            assert_eq!(grid, [(9000, 282), (12500, 282), (9000, 282), (12500, 282)]);
        }
        let source_page = editor.page_layout(original, 0..1).unwrap().pages.remove(0);
        assert_eq!(bold_text(&source_page), "표😀서식");
        assert!(bold_runs_within(&source_page, region(&source_page, table, 1, 1)));
        let source_bold = bold_runs(&source_page);
        assert!(!editor.can_edit_table_span(original, table, SPLIT_LOWER_ROW));

        let merged = editor.edit_table_span(original, table, MERGE_LOWER_ROW).unwrap();
        let merged = reopen(&mut editor, merged, format);
        assert_eq!(editor.tables(merged, NARROW_HOST).unwrap(), [table]);
        let before = editor.page_layout(merged, 0..1).unwrap();
        assert_eq!(before.total_pages, 1);
        let page = &before.pages[0];
        let owner = only_merged_region(page, table);
        assert_eq!((owner.row, owner.column), (1, 0));
        assert_eq!(grid_coordinates(page, table), [(0, 0), (0, 1)]);
        assert_eq!(editor.merged_primary_paragraph(merged, cell(table, 1, 0, 0)), Ok("둘째 왼쪽"));
        assert_eq!(editor.merged_primary_paragraph(merged, cell(table, 1, 0, 1)), Ok("표😀서식"));
        assert!(editor.cell_paragraph(merged, cell(table, 1, 1, 0)).is_err());
        assert_eq!(bold_runs(page), source_bold);
        assert!(bold_runs_within(page, owner.bounds));
        let added_at = CellTextPosition { paragraph: cell(table, 1, 1, 0), byte: 0 };
        assert!(editor.cell_caret_rect(merged, added_at).is_err());
        let untouched = CellTextPosition { paragraph: cell(table, 0, 1, 0), byte: 0 };
        let untouched_caret = editor.cell_caret_rect(merged, untouched).unwrap();
        let merged_bytes = encodings(&editor, merged);
        assert!(editor.can_edit_table_span(merged, table, SPLIT_LOWER_ROW));

        let split = editor.edit_table_span(merged, table, SPLIT_LOWER_ROW).unwrap();
        assert_eq!((split.document, split.revision), (merged.document, merged.revision + 1));
        assert_eq!(editor.edit_table_span(merged, table, SPLIT_LOWER_ROW), Err(DocumentError::StaleVersion));
        check_lower_row_split(&editor, split, table, grid, &before, untouched_caret, &source_bold);
        let split_bytes = encodings(&editor, split);
        let after = editor.page_layout(split, 0..1).unwrap();

        // Save and reopen in the same format.
        let path = scratch.path().join(format!("lower-row-split.{extension}"));
        assert_eq!(editor.save_new_file(split, path.clone()).unwrap().format, format);
        let mut reader = open();
        let saved = reader.open_file(path).unwrap();
        assert_eq!(reader.tables(saved, NARROW_HOST).unwrap(), [table]);
        check_lower_row_split(&reader, saved, table, grid, &before, untouched_caret, &source_bold);

        // One Undo restores the merged bytes and layout; Redo restores the split.
        let undone = editor.undo(split).unwrap();
        assert_eq!(encodings(&editor, undone), merged_bytes);
        assert_eq!(editor.page_layout(undone, 0..1).unwrap(), before);
        assert!(editor.cell_caret_rect(undone, added_at).is_err());
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(encodings(&editor, redone), split_bytes);
        assert_eq!(editor.page_layout(redone, 0..1).unwrap(), after);
        assert_eq!(editor.redo(redone), Err(DocumentError::HistoryUnavailable));
    }
}

#[test]
fn a047_vertical_split_restores_unequal_row_heights_witnessed_by_single_cells() {
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let fixture = editor.open_document(VERTICAL).unwrap();
    for (format, extension) in FORMATS {
        let merged = reopen(&mut editor, fixture, format);
        let table = editor.tables(merged, VERTICAL_HOST).unwrap()[0];
        let before = editor.page_layout(merged, 0..1).unwrap();
        assert_eq!(before.total_pages, 1);
        let page = &before.pages[0];
        let owner = only_merged_region(page, table);
        assert_eq!((owner.row, owner.column), (0, 0));
        assert_eq!(grid_coordinates(page, table), [(0, 1), (1, 1)]);
        assert!(!text_inside(page, owner.bounds).is_empty());
        let added_at = CellTextPosition { paragraph: cell(table, 1, 0, 0), byte: 0 };
        assert!(editor.cell_paragraph(merged, cell(table, 1, 0, 0)).is_err());
        assert!(editor.cell_caret_rect(merged, added_at).is_err());
        let untouched = CellTextPosition { paragraph: cell(table, 0, 1, 0), byte: 0 };
        let untouched_caret = editor.cell_caret_rect(merged, untouched).unwrap();
        let merged_bytes = encodings(&editor, merged);
        assert!(editor.can_edit_table_span(merged, table, SPLIT_FIRST));

        let split = editor.edit_table_span(merged, table, SPLIT_FIRST).unwrap();
        assert_eq!((split.document, split.revision), (merged.document, merged.revision + 1));
        assert_eq!(editor.edit_table_span(merged, table, SPLIT_FIRST), Err(DocumentError::StaleVersion));
        check_vertical_split(&editor, split, table, format, &before, untouched_caret);
        let split_bytes = encodings(&editor, split);
        let after = editor.page_layout(split, 0..1).unwrap();

        // Save and reopen in the same format.
        let path = scratch.path().join(format!("vertical-split.{extension}"));
        assert_eq!(editor.save_new_file(split, path.clone()).unwrap().format, format);
        let mut reader = open();
        let saved = reader.open_file(path).unwrap();
        assert_eq!(reader.tables(saved, VERTICAL_HOST).unwrap(), [table]);
        check_vertical_split(&reader, saved, table, format, &before, untouched_caret);

        // One Undo restores the merged bytes and layout; Redo restores the split.
        let undone = editor.undo(split).unwrap();
        assert_eq!(encodings(&editor, undone), merged_bytes);
        assert_eq!(editor.page_layout(undone, 0..1).unwrap(), before);
        assert!(editor.cell_caret_rect(undone, added_at).is_err());
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(encodings(&editor, redone), split_bytes);
        assert_eq!(editor.page_layout(redone, 0..1).unwrap(), after);
        assert_eq!(editor.redo(redone), Err(DocumentError::HistoryUnavailable));
    }
}

#[test]
fn a047_refused_splits_keep_bytes_layout_merge_structure_and_history() {
    let mut editor = open();
    let fixture = editor.open_document(NARROW).unwrap();
    for (format, _) in FORMATS {
        // A merged cell with no unmerged cell in each restored column or row has no size evidence:
        // splitting it could only guess the original unequal widths.
        let (whole, table) = merged_copy(&mut editor, fixture, format, NARROW_HOST, MERGE_WHOLE);
        let page = editor.page_layout(whole, 0..1).unwrap().pages.remove(0);
        let owner = only_merged_region(&page, table);
        assert_eq!((owner.row, owner.column), (0, 0));
        assert!(grid_coordinates(&page, table).is_empty());
        assert_refused(&mut editor, whole, table, SPLIT_FIRST, DocumentError::Unsupported, "no single-cell evidence");
        assert_eq!(editor.undo(whole), Err(DocumentError::HistoryUnavailable));

        let (merged, table) = merged_copy(&mut editor, fixture, format, NARROW_HOST, MERGE_LOWER_ROW);
        let missing_table = TableAddress { control: table.control + 1, ..table };
        for (target, edit, error, case) in [
            (table, TableSpanEdit::Split { cell: (1, 1) }, DocumentError::Unsupported, "covered position"),
            (table, TableSpanEdit::Split { cell: (0, 0) }, DocumentError::Unsupported, "unmerged cell"),
            (table, TableSpanEdit::Split { cell: (0, 1) }, DocumentError::Unsupported, "unmerged cell"),
            (missing_table, SPLIT_LOWER_ROW, DocumentError::InvalidRange, "missing table"),
        ] {
            assert_refused(&mut editor, merged, target, edit, error, case);
        }
        assert_eq!(editor.undo(merged), Err(DocumentError::HistoryUnavailable));
        let merged_bytes = encodings(&editor, merged);

        // The refusals advanced nothing: the valid split is the next revision.
        let split = editor.edit_table_span(merged, table, SPLIT_LOWER_ROW).unwrap();
        assert_eq!(split.revision, merged.revision + 1);
        let split_bytes = encodings(&editor, split);
        assert!(!editor.can_edit_table_span(merged, table, SPLIT_LOWER_ROW));
        assert_eq!(editor.edit_table_span(merged, table, SPLIT_LOWER_ROW), Err(DocumentError::StaleVersion));
        assert_eq!(encodings(&editor, split), split_bytes);
        assert_refused(&mut editor, split, table, SPLIT_LOWER_ROW, DocumentError::Unsupported, "already split");

        // A refusal after Undo keeps the merged bytes and the Redo entry.
        let undone = editor.undo(split).unwrap();
        assert_eq!(encodings(&editor, undone), merged_bytes);
        assert_refused(&mut editor, undone, table, TableSpanEdit::Split { cell: (1, 1) },
            DocumentError::Unsupported, "covered position after undo");
        let redone = editor.redo(undone).unwrap();
        assert_eq!(encodings(&editor, redone), split_bytes);
    }
}

/// Rewrites one attribute of the first `tag` in the section XML of an HWPX package.
#[cfg(windows)]
fn patch_first_tag(hwpx: &[u8], tag: &str, old: &str, new: &str) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};

    let mut source = zip::ZipArchive::new(Cursor::new(hwpx)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        output.start_file(entry.name(), zip::write::SimpleFileOptions::default()
            .compression_method(entry.compression())).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Contents/section0.xml" {
            let mut xml = String::from_utf8(bytes).unwrap();
            let start = xml.find(tag).unwrap();
            let end = start + xml[start..].find('>').unwrap();
            let patched = xml[start..end].replacen(old, new, 1);
            assert_ne!(patched, xml[start..end]);
            xml.replace_range(start..end, &patched);
            bytes = xml.into_bytes();
        }
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[cfg(windows)]
#[test]
fn a047_protected_locked_or_page_breaking_tables_refuse_split_in_both_formats() {
    let mut editor = open();
    let plain = editor.open_document(VERTICAL).unwrap();
    for (format, _) in FORMATS {
        let version = reopen(&mut editor, plain, format);
        let table = editor.tables(version, VERTICAL_HOST).unwrap()[0];
        assert!(editor.can_edit_table_span(version, table, SPLIT_FIRST), "unpatched {format:?}");
    }
    for (case, tag, old, new) in [
        ("protected merged cell", "<hp:tc ", " protect=\"0\"", " protect=\"1\""),
        ("locked table", "<hp:tbl ", " lock=\"0\"", " lock=\"1\""),
        ("table allowed to break inside rows across pages", "<hp:tbl ", " pageBreak=\"NONE\"", " pageBreak=\"TABLE\""),
    ] {
        let seed = editor.open_document(&patch_first_tag(VERTICAL, tag, old, new)).unwrap();
        for (format, _) in FORMATS {
            let version = reopen(&mut editor, seed, format);
            let table = editor.tables(version, VERTICAL_HOST).unwrap()[0];
            assert_refused(&mut editor, version, table, SPLIT_FIRST, DocumentError::Unsupported, case);
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{case}");
        }
    }
}
