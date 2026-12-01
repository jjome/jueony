#![cfg(windows)]
//! G042: equal and directly set cell sizes of a plain one-page table, through the public editor API.
//!
//! Each case encodes one seed in HWP and in HWPX, reopens it, edits it, encodes the result in the
//! same format and reopens that. The checks cover the equalized or set tracks (model sizes and
//! drawn cell bounds), cell addresses and text, the absence of merges, the one-page boundary and
//! the table box, both orders of the two axes, and the unchanged source when a merged, protected,
//! locked, nested, overflowing or out-of-range request is refused.
//!
//! The seeds and expected values follow the Win32 G042 tests in `src/window_table_cell_size.rs`,
//! which drive the same calls through the menus. In HWP the product equalizes only 2×2 tables
//! (`equalizable_table` in the wrapper), so the partial bands of larger tables run in HWPX only.

use std::io::{Cursor, Read, Write};

use jueony_editor_native::{
    open, CellParagraph, CellTextRange, DocumentError, DocumentFormat, DocumentPage, DocumentVersion, Jueony,
    PageLength, PageRect, PageTextRun, Paragraph, ReplaceCellText, TableAddress, TableSpanEdit, TextPosition,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const AT: TextPosition = TextPosition { paragraph: BODY, byte: 0 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
const CELLS: [(u16, u16); 4] = [(0, 0), (0, 1), (1, 0), (1, 1)];
const KEPT: &str = "보존🙂";
/// Drawn bounds are DIPs at 96 per inch; one HWPUNIT is 1/7200 inch.
const DIP_PER_UNIT: f64 = 96.0 / 7200.0;
/// The tolerance of the product's G050 drawn-height check, under four HWPUNITs.
const DIP_TOLERANCE: f64 = 0.05;

fn cell(table: TableAddress, row: u16, column: u16) -> CellParagraph {
    CellParagraph { table, row, column, paragraph: 0 }
}

fn write_text(editor: &mut Jueony, version: DocumentVersion, target: CellParagraph, text: &str) -> DocumentVersion {
    editor.replace_cell_text(ReplaceCellText {
        version, range: CellTextRange { paragraph: target, bytes: 0..0 }, replacement: text,
    }).unwrap().version
}

/// A same-format save and reopen: encode `version` in `format` and open the bytes as a new document.
fn reopen(editor: &mut Jueony, version: DocumentVersion, format: DocumentFormat) -> DocumentVersion {
    let bytes = editor.encode_document(version, format).unwrap();
    editor.open_document(&bytes).unwrap()
}

/// The only page of a document whose table must stay on one page.
fn page(editor: &Jueony, version: DocumentVersion) -> DocumentPage {
    let layout = editor.page_layout(version, 0..1).unwrap();
    assert_eq!(layout.total_pages, 1, "the table and its document stay on one page");
    layout.pages.into_iter().next().unwrap()
}

/// Every cell of a plain `rows`×`columns` grid is drawn once at its own address, and nothing is merged.
fn assert_plain_grid(page: &DocumentPage, table: TableAddress, rows: u16, columns: u16, context: &str) {
    let mut drawn: Vec<(u16, u16)> = page.table_cells.iter().map(|region| {
        assert_eq!(region.table, table, "{context}: only the edited table is drawn");
        (region.row, region.column)
    }).collect();
    drawn.sort_unstable();
    let grid: Vec<(u16, u16)> = (0..rows).flat_map(|row| (0..columns).map(move |column| (row, column))).collect();
    assert_eq!(drawn, grid, "{context}: every cell keeps its address");
    assert!(page.merged_cells.is_empty(), "{context}: no merged cell appears");
    assert_eq!(page.tables.len(), 1, "{context}: one table on the page");
}

fn addresses(page: &DocumentPage) -> Vec<(u16, u16)> {
    page.table_cells.iter().map(|region| (region.row, region.column)).collect()
}

fn bounds(page: &DocumentPage, row: u16, column: u16) -> PageRect {
    page.table_cells.iter().find(|region| (region.row, region.column) == (row, column)).unwrap().bounds
}

fn row_tracks(page: &DocumentPage) -> Vec<(f64, f64)> {
    page.table_cells.iter().map(|region| (region.bounds.y, region.bounds.height)).collect()
}

fn run(page: &DocumentPage, text: &str) -> PageTextRun {
    page.text.iter().find(|run| run.text == text).cloned()
        .unwrap_or_else(|| panic!("no {text:?} run on page {}", page.index))
}

fn equalize(
    editor: &mut Jueony, version: DocumentVersion, table: TableAddress, by_rows: bool, across: u16, band: (u16, u16),
) -> Result<DocumentVersion, DocumentError> {
    if by_rows {
        editor.equalize_rows(version, table, across, band)
    } else {
        editor.equalize_columns(version, table, across, band)
    }
}

fn pending(
    editor: &Jueony, version: DocumentVersion, table: TableAddress, by_rows: bool, across: u16, band: (u16, u16),
) -> Result<bool, DocumentError> {
    if by_rows {
        editor.equal_rows_pending(version, table, across, band)
    } else {
        editor.equal_columns_pending(version, table, across, band)
    }
}

/// The product's split of a two-track band: the remainder unit goes to the first track.
fn equal_pair(total: u32) -> [u32; 2] {
    [total / 2 + total % 2, total / 2]
}

/// Rewrite `Contents/section0.xml` of an HWPX package and copy every other entry unchanged.
fn rewrite_section(bytes: &[u8], rewrite: impl Fn(String) -> String) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let options = SimpleFileOptions::default().compression_method(entry.compression());
        output.start_file(&name, options).unwrap();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if name == "Contents/section0.xml" {
            data = rewrite(String::from_utf8(data).unwrap()).into_bytes();
        }
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

/// Set one attribute of the first table's common size (`<hp:sz>`).
fn replace_table_dimension(bytes: &[u8], attribute: &str, length: u32) -> Vec<u8> {
    rewrite_section(bytes, |mut xml| {
        let table = xml.find("<hp:tbl ").unwrap();
        let size = table + xml[table..].find("<hp:sz ").unwrap();
        let key = format!(" {attribute}=\"");
        let start = size + xml[size..].find(&key).unwrap() + key.len();
        let end = start + xml[start..].find('"').unwrap();
        xml.replace_range(start..end, &length.to_string());
        xml
    })
}

/// Replace `old` with `new` in the start tag of the `index`th `tag` element.
fn set_flag(bytes: &[u8], tag: &str, index: usize, old: &str, new: &str) -> Vec<u8> {
    rewrite_section(bytes, |mut xml| {
        let start = xml.match_indices(tag).nth(index).unwrap().0;
        let end = start + xml[start..].find('>').unwrap();
        let attributes = xml[start..end].replace(old, new);
        assert_ne!(attributes, xml[start..end]);
        xml.replace_range(start..end, &attributes);
        xml
    })
}

fn hwpx_table_height(bytes: Vec<u8>) -> u32 {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let xml = std::io::read_to_string(archive.by_name("Contents/section0.xml").unwrap()).unwrap();
    let section = roxmltree::Document::parse(&xml).unwrap();
    let table = section.descendants().find(|node| node.has_tag_name("tbl")).unwrap();
    let size = table.children().find(|node| node.has_tag_name("sz")).unwrap();
    size.attribute("height").unwrap().parse().unwrap()
}

/// The Win32 G042 seed as HWPX: a one-page 2×2 table whose second column is 8000 HWPUNIT wide and
/// whose rows differ, with text in the lower right cell. The common height is reset to the sum of
/// the rows, as the Win32 test does, so that both formats accept the table.
fn equal_seed(editor: &mut Jueony, following: Option<&str>, width: u32) -> (Vec<u8>, TableAddress) {
    let mut version = editor.create_document().unwrap();
    if let Some(text) = following {
        version = editor.paste_body(version, AT, AT, &format!("\n{text}")).unwrap().version;
    }
    let created = editor.insert_table_with_width(version, AT, 2, 2, PageLength(width)).unwrap();
    let table = created.table;
    let seed = editor.set_table_cell_size(created.version, cell(table, 1, 1), (PageLength(8000), PageLength(6000))).unwrap();
    let seed = write_text(editor, seed, cell(table, 1, 1), KEPT);
    let height: u32 = [cell(table, 0, 0), cell(table, 1, 1)].iter()
        .map(|&target| editor.table_cell_size(seed, target).unwrap().1.0).sum();
    let hwpx = editor.encode_document(seed, DocumentFormat::Hwpx).unwrap();
    (replace_table_dimension(&hwpx, "height", height), table)
}

/// The Win32 HWPX row seed: a 4×2 table with rows of 2900, 3200, 5000 and 6802 HWPUNIT and a common
/// height 3000 HWPUNIT taller than its rows.
fn four_row_seed(editor: &mut Jueony) -> (Vec<u8>, TableAddress, u32) {
    let blank = editor.create_document().unwrap();
    let created = editor.insert_table_with_width(blank, AT, 4, 2, PageLength(24002)).unwrap();
    let table = created.table;
    let mut seed = created.version;
    let heights = [2900, 3200, 5000, 6802];
    for (row, height) in heights.into_iter().enumerate() {
        let target = cell(table, row as u16, 0);
        let (width, _) = editor.table_cell_size(seed, target).unwrap();
        seed = editor.set_table_cell_size(seed, target, (width, PageLength(height))).unwrap();
    }
    for (row, column, text) in FOUR_ROW_TEXTS {
        seed = write_text(editor, seed, cell(table, row, column), text);
    }
    let common_height = heights.iter().sum::<u32>() + 3000;
    let hwpx = editor.encode_document(seed, DocumentFormat::Hwpx).unwrap();
    (replace_table_dimension(&hwpx, "height", common_height), table, common_height)
}

const FOUR_ROW_TEXTS: [(u16, u16, &str); 3] = [(0, 0, "이웃"), (1, 0, "첫 행"), (3, 1, "마지막")];

/// The Win32 HWPX column seed: a 2×4 table whose columns 1 to 3 are 5000, 6200 and 6802 HWPUNIT wide.
fn four_column_seed(editor: &mut Jueony) -> (Vec<u8>, TableAddress) {
    let blank = editor.create_document().unwrap();
    let created = editor.insert_table_with_width(blank, AT, 2, 4, PageLength(24002)).unwrap();
    let table = created.table;
    let mut seed = created.version;
    for (column, width) in [(1, 5000), (2, 6200), (3, 6802)] {
        let target = cell(table, 0, column);
        let (_, height) = editor.table_cell_size(seed, target).unwrap();
        seed = editor.set_table_cell_size(seed, target, (PageLength(width), height)).unwrap();
    }
    for (row, column, text) in FOUR_COLUMN_TEXTS {
        seed = write_text(editor, seed, cell(table, row, column), text);
    }
    let height: u32 = (0..2).map(|row| editor.table_cell_size(seed, cell(table, row, 0)).unwrap().1.0).sum();
    let hwpx = editor.encode_document(seed, DocumentFormat::Hwpx).unwrap();
    (replace_table_dimension(&hwpx, "height", height), table)
}

const FOUR_COLUMN_TEXTS: [(u16, u16, &str); 3] = [(0, 0, "이웃"), (0, 1, "첫째"), (1, 3, "마지막")];

#[test]
fn g042_equalizes_rows_and_columns_in_both_orders_in_both_formats() {
    let mut editor = open();
    let (seed, table) = equal_seed(&mut editor, None, 12000);
    for format in FORMATS {
        for rows_first in [true, false] {
            let context = format!("{format:?}, rows first {rows_first}");
            let opened = editor.open_document(&seed).unwrap();
            let input = reopen(&mut editor, opened, format);
            assert_eq!(editor.tables(input, BODY), Ok(vec![table]), "{context}");
            let widths = [0, 1].map(|column| editor.table_cell_size(input, cell(table, 0, column)).unwrap().0.0);
            let heights = [0, 1].map(|row| editor.table_cell_size(input, cell(table, row, 0)).unwrap().1.0);
            assert_eq!(widths, [6000, 8000], "{context}");
            assert_ne!(heights[0], heights[1], "{context}");
            let equal_widths = equal_pair(widths.iter().sum());
            let equal_heights = equal_pair(heights.iter().sum());
            let texts = CELLS.map(|(row, column)| editor.cell_paragraph(input, cell(table, row, column)).map(str::to_owned));
            assert_eq!(texts[3], Ok(KEPT.to_owned()), "{context}");
            for by_rows in [true, false] {
                assert_eq!(pending(&editor, input, table, by_rows, 2, (0, 1)), Ok(true), "{context}");
            }

            let mut stages = vec![(input, page(&editor, input))];
            assert_plain_grid(&stages[0].1, table, 2, 2, &context);
            let (mut rows_done, mut columns_done) = (false, false);
            let axes = if rows_first { [true, false] } else { [false, true] };
            for by_rows in axes {
                let step = format!("{context}, {}", if by_rows { "rows" } else { "columns" });
                let (previous, before) = stages.last().unwrap().clone();
                let next = equalize(&mut editor, previous, table, by_rows, 2, (0, 1))
                    .unwrap_or_else(|error| panic!("{step}: {error:?}"));
                assert_eq!((next.document, next.revision), (previous.document, previous.revision + 1), "{step}");
                assert_eq!(equalize(&mut editor, previous, table, by_rows, 2, (0, 1)), Err(DocumentError::StaleVersion), "{step}");
                if by_rows { rows_done = true } else { columns_done = true }

                let after = page(&editor, next);
                assert_plain_grid(&after, table, 2, 2, &step);
                assert_eq!(addresses(&after), addresses(&before), "{step}: the same cells in the same order");
                assert_ne!(after.table_cells, before.table_cells, "{step}: the equalized tracks are drawn anew");
                let same = |a: f64, b: f64| (a - b).abs() <= 1e-9;
                for (old, new) in before.table_cells.iter().zip(&after.table_cells) {
                    let other_axis_kept = if by_rows {
                        same(old.bounds.x, new.bounds.x) && same(old.bounds.width, new.bounds.width)
                    } else {
                        same(old.bounds.y, new.bounds.y) && same(old.bounds.height, new.bounds.height)
                    };
                    assert!(other_axis_kept, "{step}: ({}, {}) {:?} -> {:?}", old.row, old.column, old.bounds, new.bounds);
                }
                let (old_box, new_box) = (before.tables[0], after.tables[0]);
                assert!(same(old_box.x, new_box.x) && same(old_box.y, new_box.y) && same(old_box.width, new_box.width),
                    "{step}: table box {old_box:?} -> {new_box:?}");
                for index in 0..2 {
                    let (first, second) = if by_rows {
                        (bounds(&after, 0, index).height, bounds(&after, 1, index).height)
                    } else {
                        (bounds(&after, index, 0).width, bounds(&after, index, 1).width)
                    };
                    assert!((first - second).abs() < DIP_TOLERANCE, "{step}: drawn tracks {first} and {second}");
                }
                for (index, (row, column)) in CELLS.into_iter().enumerate() {
                    let target = cell(table, row, column);
                    let (r, c) = (usize::from(row), usize::from(column));
                    let expected = (
                        PageLength(if columns_done { equal_widths[c] } else { widths[c] }),
                        PageLength(if rows_done { equal_heights[r] } else { heights[r] }),
                    );
                    assert_eq!(editor.table_cell_size(next, target), Ok(expected), "{step}: ({row}, {column})");
                    assert_eq!(editor.cell_paragraph(next, target).map(str::to_owned), texts[index], "{step}: ({row}, {column})");
                }
                if stages.len() == 1 {
                    assert_eq!(equalize(&mut editor, next, table, by_rows, 2, (0, 1)), Ok(next), "{step}: equal tracks add no edit");
                    let saved = reopen(&mut editor, next, format);
                    assert_eq!(page(&editor, saved), after, "{step}: same-format reopen");
                }
                stages.push((next, after));
            }

            let mut current = stages[2].0;
            for stage in [1, 0] {
                current = editor.undo(current).unwrap_or_else(|error| panic!("{context}: undo: {error:?}"));
                assert_eq!(page(&editor, current), stages[stage].1, "{context}: undo to stage {stage}");
            }
            assert_eq!(editor.undo(current), Err(DocumentError::HistoryUnavailable), "{context}");
            for stage in [1, 2] {
                current = editor.redo(current).unwrap_or_else(|error| panic!("{context}: redo: {error:?}"));
                assert_eq!(page(&editor, current), stages[stage].1, "{context}: redo to stage {stage}");
            }

            let saved = reopen(&mut editor, current, format);
            assert_eq!(editor.tables(saved, BODY), Ok(vec![table]), "{context}");
            assert_eq!(page(&editor, saved), stages[2].1, "{context}: same-format reopen");
            for (index, (row, column)) in CELLS.into_iter().enumerate() {
                let target = cell(table, row, column);
                let expected = (PageLength(equal_widths[usize::from(column)]), PageLength(equal_heights[usize::from(row)]));
                assert_eq!(editor.table_cell_size(saved, target), Ok(expected), "{context}: saved ({row}, {column})");
                assert_eq!(editor.cell_paragraph(saved, target).map(str::to_owned), texts[index], "{context}: saved ({row}, {column})");
            }
        }
    }
}

#[test]
fn g042_equal_columns_alone_keep_rows_table_box_and_following_text_in_both_formats() {
    let mut editor = open();
    let (seed, table) = equal_seed(&mut editor, Some("Following"), 12001);
    for format in FORMATS {
        let context = format!("{format:?}");
        let opened = editor.open_document(&seed).unwrap();
        let original = editor.encode_document(opened, format).unwrap();
        // `initial` is never edited; `input` receives the change.
        let initial = editor.open_document(&original).unwrap();
        let input = editor.open_document(&original).unwrap();
        let widths = [0, 1].map(|column| editor.table_cell_size(initial, cell(table, 0, column)).unwrap().0.0);
        let heights = [0, 1].map(|row| editor.table_cell_size(initial, cell(table, row, 0)).unwrap().1.0);
        let equal_widths = equal_pair(widths.iter().sum());
        assert_ne!(widths, equal_widths, "{context}");

        let before = page(&editor, input);
        assert_plain_grid(&before, table, 2, 2, &context);
        assert_eq!(editor.equal_columns_pending(input, table, 2, (0, 1)), Ok(true), "{context}");
        let changed = editor.equalize_columns(input, table, 2, (0, 1)).unwrap_or_else(|error| panic!("{context}: {error:?}"));
        assert_eq!(changed.revision, input.revision + 1, "{context}");
        let after = page(&editor, changed);
        assert_plain_grid(&after, table, 2, 2, &context);
        assert_eq!(addresses(&after), addresses(&before), "{context}");
        assert_ne!(after.table_cells, before.table_cells, "{context}: the columns are drawn anew");
        assert_eq!(after.tables, before.tables, "{context}: the table box stays in place");
        assert_eq!(row_tracks(&after), row_tracks(&before), "{context}: the row tracks stay in place");
        assert_eq!(run(&after, "Following"), run(&before, "Following"), "{context}: the next paragraph does not move");

        let undone = editor.undo(changed).unwrap();
        assert_eq!(page(&editor, undone), before, "{context}: undo");
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable), "{context}");
        let redone = editor.redo(undone).unwrap();
        assert_eq!(page(&editor, redone), after, "{context}: redo");

        let saved = reopen(&mut editor, redone, format);
        assert_eq!(page(&editor, saved), after, "{context}: same-format reopen");
        for (row, column) in CELLS {
            let target = cell(table, row, column);
            let expected = (PageLength(equal_widths[usize::from(column)]), PageLength(heights[usize::from(row)]));
            assert_eq!(editor.table_cell_size(saved, target), Ok(expected), "{context}: ({row}, {column})");
            assert_eq!(editor.cell_paragraph(saved, target), editor.cell_paragraph(initial, target), "{context}: ({row}, {column})");
        }
        assert_eq!(editor.cell_alignment(saved, cell(table, 1, 1)), editor.cell_alignment(initial, cell(table, 1, 1)), "{context}");
    }
}

#[test]
fn g042_direct_size_changes_only_the_cell_column_or_row_in_both_formats() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let created = editor.insert_table_with_width(blank, AT, 2, 2, PageLength(24003)).unwrap();
    let table = created.table;
    let precise = (PageLength(11338), PageLength(2552));
    let mut source = editor.set_table_cell_size(created.version, cell(table, 0, 0), precise).unwrap();
    let entries = [(0, 0, "선택"), (1, 0, "같은 열"), (0, 1, "같은 행"), (1, 1, "이웃")];
    for (row, column, text) in entries {
        source = write_text(&mut editor, source, cell(table, row, column), text);
    }
    for format in FORMATS {
        let bytes = editor.encode_document(source, format).unwrap();
        let baseline = editor.open_document(&bytes).unwrap();
        assert_eq!(editor.tables(baseline, BODY), Ok(vec![table]), "{format:?}");
        let before = entries.map(|(row, column, _)| editor.table_cell_size(baseline, cell(table, row, column)).unwrap());
        assert_eq!(before[0], precise, "{format:?}: exact units survive the format");
        let before_page = page(&editor, baseline);
        assert_plain_grid(&before_page, table, 2, 2, &format!("{format:?}"));

        for (axis, size) in [("width", (PageLength(11339), precise.1)), ("height", (precise.0, PageLength(2551)))] {
            let context = format!("{format:?}, {axis}");
            let input = editor.open_document(&bytes).unwrap();
            assert_eq!(editor.set_table_cell_size(input, cell(table, 0, 0), precise), Ok(input), "{context}: the same size adds no edit");
            let changed = editor.set_table_cell_size(input, cell(table, 0, 0), size)
                .unwrap_or_else(|error| panic!("{context}: {error:?}"));
            assert_eq!(changed.revision, input.revision + 1, "{context}");
            assert_eq!(editor.set_table_cell_size(input, cell(table, 0, 0), size), Err(DocumentError::StaleVersion), "{context}");
            assert_eq!(editor.table_cell_size(changed, cell(table, 0, 0)), Ok(size), "{context}");
            let live = page(&editor, changed);
            assert_plain_grid(&live, table, 2, 2, &context);
            assert_eq!(addresses(&live), addresses(&before_page), "{context}");

            let undone = editor.undo(changed).unwrap();
            assert_eq!(editor.table_cell_size(undone, cell(table, 0, 0)), Ok(precise), "{context}: undo");
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable), "{context}");
            let redone = editor.redo(undone).unwrap();
            assert_eq!(editor.table_cell_size(redone, cell(table, 0, 0)), Ok(size), "{context}: redo");

            let saved = reopen(&mut editor, redone, format);
            assert_eq!(editor.tables(saved, BODY), Ok(vec![table]), "{context}");
            for ((row, column, text), (width, height)) in entries.into_iter().zip(before) {
                let target = cell(table, row, column);
                assert_eq!(editor.cell_paragraph(saved, target), Ok(text), "{context}: ({row}, {column})");
                let expected = (if column == 0 { size.0 } else { width }, if row == 0 { size.1 } else { height });
                assert_eq!(editor.table_cell_size(saved, target), Ok(expected), "{context}: ({row}, {column})");
            }
            let reopened = page(&editor, saved);
            assert_plain_grid(&reopened, table, 2, 2, &context);
            assert_eq!(addresses(&reopened), addresses(&before_page), "{context}");
        }

        // Out-of-range sizes are refused before any change.
        let input = editor.open_document(&bytes).unwrap();
        let unchanged = editor.encode_document(input, format).unwrap();
        for size in [
            (PageLength(199), precise.1), (precise.0, PageLength(199)),
            (PageLength(1_000_000), precise.1), (precise.0, PageLength(1_000_000)),
        ] {
            assert_eq!(editor.set_table_cell_size(input, cell(table, 0, 0), size), Err(DocumentError::InvalidRange), "{format:?} {size:?}");
        }
        assert_eq!(editor.encode_document(input, format).unwrap(), unchanged, "{format:?}");
        assert_eq!(editor.table_cell_size(input, cell(table, 0, 0)), Ok(precise), "{format:?}");
        assert_eq!(page(&editor, input), before_page, "{format:?}");
        assert_eq!(editor.undo(input), Err(DocumentError::HistoryUnavailable), "{format:?}");
    }
}

#[test]
fn g042_hwpx_direct_size_draws_the_declared_width_and_height() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let created = editor.insert_table_with_width(blank, AT, 2, 2, PageLength(24003)).unwrap();
    let table = created.table;
    let entries = [(0, 0, "선택"), (0, 1, "오른쪽"), (1, 0, "아래"), (1, 1, "이웃")];
    let mut seed = created.version;
    for (row, column, text) in entries {
        seed = write_text(&mut editor, seed, cell(table, row, column), text);
    }
    let height: u32 = (0..2).map(|row| editor.table_cell_size(seed, cell(table, row, 0)).unwrap().1.0).sum();
    let bytes = replace_table_dimension(&editor.encode_document(seed, DocumentFormat::Hwpx).unwrap(), "height", height);
    let baseline = editor.open_document(&bytes).unwrap();
    let original = entries.map(|(row, column, _)| editor.table_cell_size(baseline, cell(table, row, column)).unwrap());
    let original_page = page(&editor, baseline);
    let (initial_width, initial_height) = original[0];

    for (name, width, height) in [
        ("width", PageLength(11374), initial_height),
        ("height", initial_width, PageLength(11339)),
        ("fractional height", initial_width, PageLength(8823)),
    ] {
        let input = editor.open_document(&bytes).unwrap();
        let changed = editor.set_table_cell_size(input, cell(table, 0, 0), (width, height))
            .unwrap_or_else(|error| panic!("{name}: {error:?}"));
        assert_eq!(changed.revision, input.revision + 1, "{name}");
        let applied = page(&editor, changed);
        assert_plain_grid(&applied, table, 2, 2, name);
        assert_ne!(applied.table_cells, original_page.table_cells, "{name}");
        let undone = editor.undo(changed).unwrap();
        assert_eq!(page(&editor, undone).table_cells, original_page.table_cells, "{name}: undo");
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable), "{name}");
        let redone = editor.redo(undone).unwrap();
        assert_eq!(page(&editor, redone).table_cells, applied.table_cells, "{name}: redo");

        let saved = reopen(&mut editor, redone, DocumentFormat::Hwpx);
        let reopened = page(&editor, saved);
        assert_eq!(reopened.table_cells, applied.table_cells, "{name}: same-format reopen");
        for (index, (row, column, text)) in entries.into_iter().enumerate() {
            let target = cell(table, row, column);
            let expected = (if column == 0 { width } else { original[index].0 }, if row == 0 { height } else { original[index].1 });
            assert_eq!(editor.table_cell_size(saved, target), Ok(expected), "{name}: ({row}, {column})");
            assert_eq!(editor.cell_paragraph(saved, target), Ok(text), "{name}: ({row}, {column})");
            let drawn = bounds(&reopened, row, column);
            let was = bounds(&original_page, row, column);
            let expected_width = if name == "width" && column == 0 { f64::from(width.0) * DIP_PER_UNIT } else { was.width };
            let expected_height = if name != "width" && row == 0 { f64::from(height.0) * DIP_PER_UNIT } else { was.height };
            assert!((drawn.width - expected_width).abs() < DIP_TOLERANCE, "{name} ({row}, {column}): width {} vs {expected_width}", drawn.width);
            assert!((drawn.height - expected_height).abs() < DIP_TOLERANCE, "{name} ({row}, {column}): height {} vs {expected_height}", drawn.height);
        }
    }
}

#[test]
fn g042_hwpx_equalizes_partial_row_and_column_bands_with_remainder() {
    let mut editor = open();

    // Rows 1 to 3 across both columns of a 4×2 table; row 0 and the common height slack stay.
    let (bytes, table, common_height) = four_row_seed(&mut editor);
    let input = editor.open_document(&bytes).unwrap();
    let widths = [0, 1].map(|column| editor.table_cell_size(input, cell(table, 0, column)).unwrap().0);
    let before = page(&editor, input);
    assert_plain_grid(&before, table, 4, 2, "rows");
    assert_eq!(editor.equal_rows_pending(input, table, 2, (1, 3)), Ok(true));
    let changed = editor.equalize_rows(input, table, 2, (1, 3)).unwrap_or_else(|error| panic!("rows: {error:?}"));
    assert_eq!(changed.revision, input.revision + 1);
    assert_eq!(editor.equalize_rows(changed, table, 2, (1, 3)), Ok(changed), "equal rows add no edit");
    let after = page(&editor, changed);
    assert_plain_grid(&after, table, 4, 2, "rows");
    assert_eq!(addresses(&after), addresses(&before));
    assert_ne!(after.table_cells, before.table_cells);
    for (new, old) in after.table_cells.iter().zip(&before.table_cells) {
        assert_eq!((new.bounds.x, new.bounds.width), (old.bounds.x, old.bounds.width), "rows ({}, {})", new.row, new.column);
        if new.row == 0 {
            assert_eq!(new.bounds, old.bounds, "row 0 stays");
        }
    }
    assert_eq!(hwpx_table_height(editor.encode_document(changed, DocumentFormat::Hwpx).unwrap()), common_height);
    let saved = reopen(&mut editor, changed, DocumentFormat::Hwpx);
    assert_eq!(page(&editor, saved).table_cells, after.table_cells, "rows: same-format reopen");
    for column in 0..2 {
        let heights = [0, 1, 2, 3].map(|row| editor.table_cell_size(saved, cell(table, row, column)).unwrap().1.0);
        assert_eq!(heights, [2900, 5001, 5001, 5000], "rows: column {column}");
        assert_eq!(heights[1..].iter().sum::<u32>(), 15002, "rows: column {column} band sum");
        for row in 0..4 {
            assert_eq!(editor.table_cell_size(saved, cell(table, row, column)).unwrap().0,
                widths[usize::from(column)], "rows: ({row}, {column}) width kept");
        }
    }
    for (row, column, text) in FOUR_ROW_TEXTS {
        assert_eq!(editor.cell_paragraph(saved, cell(table, row, column)), Ok(text), "rows: ({row}, {column})");
    }

    // Columns 1 to 3 across both rows of a 2×4 table; column 0 stays.
    let (bytes, table) = four_column_seed(&mut editor);
    let input = editor.open_document(&bytes).unwrap();
    let before = page(&editor, input);
    assert_plain_grid(&before, table, 2, 4, "columns");
    assert_eq!(editor.equal_columns_pending(input, table, 2, (1, 3)), Ok(true));
    let changed = editor.equalize_columns(input, table, 2, (1, 3)).unwrap_or_else(|error| panic!("columns: {error:?}"));
    assert_eq!(changed.revision, input.revision + 1);
    assert_eq!(editor.equalize_columns(changed, table, 2, (1, 3)), Ok(changed), "equal columns add no edit");
    let after = page(&editor, changed);
    assert_plain_grid(&after, table, 2, 4, "columns");
    assert_eq!(addresses(&after), addresses(&before));
    assert_ne!(after.table_cells, before.table_cells);
    for (new, old) in after.table_cells.iter().zip(&before.table_cells) {
        assert_eq!((new.bounds.y, new.bounds.height), (old.bounds.y, old.bounds.height), "columns ({}, {})", new.row, new.column);
        if new.column == 0 {
            assert_eq!(new.bounds, old.bounds, "column 0 stays");
        }
    }
    let saved = reopen(&mut editor, changed, DocumentFormat::Hwpx);
    assert_eq!(page(&editor, saved).table_cells, after.table_cells, "columns: same-format reopen");
    for row in 0..2 {
        let widths = [0, 1, 2, 3].map(|column| editor.table_cell_size(saved, cell(table, row, column)).unwrap().0.0);
        assert_eq!(widths, [6001, 6001, 6001, 6000], "columns: row {row}");
        assert_eq!(widths[1..].iter().sum::<u32>(), 18002, "columns: row {row} band sum");
    }
    for (row, column, text) in FOUR_COLUMN_TEXTS {
        assert_eq!(editor.cell_paragraph(saved, cell(table, row, column)), Ok(text), "columns: ({row}, {column})");
    }
}

#[test]
fn g042_hwpx_refuses_overflowing_rows_and_an_inconsistent_width_without_change() {
    let mut editor = open();

    // Tall margins in one cell of row 3 leave no room for its text at the equal height.
    let (bytes, table, _) = four_row_seed(&mut editor);
    let reopened = editor.open_document(&bytes).unwrap();
    let padding = editor.table_cell_padding(reopened, cell(table, 3, 1)).unwrap().table_default;
    let tall = editor.set_table_cell_padding(reopened, cell(table, 3, 1), Some([padding[0], padding[1], 2300, 2300])).unwrap();
    let overflow_bytes = editor.encode_document(tall, DocumentFormat::Hwpx).unwrap();
    let overflow = editor.open_document(&overflow_bytes).unwrap();
    let unchanged = editor.encode_document(overflow, DocumentFormat::Hwpx).unwrap();
    let drawn = page(&editor, overflow).table_cells;
    assert_eq!(editor.equal_rows_pending(overflow, table, 2, (1, 3)), Ok(true));
    assert_eq!(editor.equalize_rows(overflow, table, 2, (1, 3)), Err(DocumentError::InvalidRange));
    assert_eq!(editor.encode_document(overflow, DocumentFormat::Hwpx).unwrap(), unchanged, "overflow: source bytes kept");
    assert_eq!(page(&editor, overflow).table_cells, drawn, "overflow: drawn cells kept");
    assert_eq!(editor.undo(overflow), Err(DocumentError::HistoryUnavailable), "overflow: no history");

    // A declared table width that disagrees with its columns is not a plain grid.
    let (bytes, table) = four_column_seed(&mut editor);
    let inconsistent = editor.open_document(&replace_table_dimension(&bytes, "width", 24004)).unwrap();
    let unchanged = editor.encode_document(inconsistent, DocumentFormat::Hwpx).unwrap();
    assert_eq!(editor.equal_columns_pending(inconsistent, table, 2, (1, 3)), Err(DocumentError::Unsupported));
    assert_eq!(editor.equalize_columns(inconsistent, table, 2, (1, 3)), Err(DocumentError::Unsupported));
    assert_eq!(editor.equalize_rows(inconsistent, table, 4, (0, 1)), Err(DocumentError::Unsupported));
    assert_eq!(editor.encode_document(inconsistent, DocumentFormat::Hwpx).unwrap(), unchanged, "inconsistent: source bytes kept");
    assert_eq!(editor.undo(inconsistent), Err(DocumentError::HistoryUnavailable), "inconsistent: no history");
}

#[test]
fn g042_refuses_merged_protected_locked_and_nested_sources_in_both_formats() {
    let mut editor = open();
    let (plain, table) = equal_seed(&mut editor, None, 12000);
    let merged = {
        let opened = editor.open_document(&plain).unwrap();
        let merged = editor.edit_table_span(opened, table, TableSpanEdit::Merge { start: (0, 0), end: (0, 1) }).unwrap();
        editor.encode_document(merged, DocumentFormat::Hwpx).unwrap()
    };
    let sources = [
        ("merged", merged),
        ("protected cell", set_flag(&plain, "<hp:tc ", 2, " protect=\"0\"", " protect=\"1\"")),
        ("locked table", set_flag(&plain, "<hp:tbl ", 0, " lock=\"0\"", " lock=\"1\"")),
        ("nested", include_bytes!("fixtures/g132-nested-span.hwpx").to_vec()),
    ];
    for format in FORMATS {
        // The plain seed is accepted in this format, so each refusal below comes from its source.
        let opened = editor.open_document(&plain).unwrap();
        let accepted = reopen(&mut editor, opened, format);
        for by_rows in [true, false] {
            assert_eq!(pending(&editor, accepted, table, by_rows, 2, (0, 1)), Ok(true), "{format:?}, plain");
        }

        for (case, hwpx) in &sources {
            let context = format!("{format:?}, {case}");
            let bytes = if format == DocumentFormat::Hwpx {
                hwpx.clone()
            } else {
                let opened = editor.open_document(hwpx).unwrap();
                editor.encode_document(opened, format).unwrap()
            };
            let input = editor.open_document(&bytes).unwrap();
            let layout = editor.page_layout(input, 0..1).unwrap();
            let first = &layout.pages[0];
            let refused = first.table_cells.first().or(first.merged_cells.first()).unwrap().table;
            if *case == "merged" {
                assert!(!first.merged_cells.is_empty(), "{context}: the source is merged");
            }
            if *case != "nested" {
                assert_eq!(refused, table, "{context}");
            }
            let unchanged = editor.encode_document(input, format).unwrap();
            for by_rows in [true, false] {
                assert_eq!(pending(&editor, input, refused, by_rows, 2, (0, 1)), Err(DocumentError::Unsupported), "{context}, rows {by_rows}");
                assert_eq!(equalize(&mut editor, input, refused, by_rows, 2, (0, 1)), Err(DocumentError::Unsupported), "{context}, rows {by_rows}");
            }
            assert_eq!(
                editor.set_table_cell_size(input, cell(refused, 1, 0), (PageLength(7000), PageLength(3000))),
                Err(DocumentError::Unsupported), "{context}: direct size",
            );
            assert_eq!(editor.encode_document(input, format).unwrap(), unchanged, "{context}: source bytes kept");
            assert_eq!(editor.page_layout(input, 0..1).unwrap(), layout, "{context}: layout and merge structure kept");
            assert_eq!(editor.undo(input), Err(DocumentError::HistoryUnavailable), "{context}: no history");
        }
    }
}

#[test]
fn g042_rejects_partial_bands_single_tracks_and_missing_cells_without_change_in_both_formats() {
    let mut editor = open();
    let (seed, table) = equal_seed(&mut editor, None, 12000);
    let missing = TableAddress { control: usize::MAX, ..table };
    for format in FORMATS {
        let opened = editor.open_document(&seed).unwrap();
        let input = reopen(&mut editor, opened, format);
        let unchanged = editor.encode_document(input, format).unwrap();
        let layout = editor.page_layout(input, 0..1).unwrap();
        for by_rows in [true, false] {
            // A band must cross the whole table and hold two or more tracks inside it.
            for (across, band) in [(1, (0, 1)), (3, (0, 1)), (2, (0, 0)), (2, (1, 0)), (2, (0, 2))] {
                let context = format!("{format:?}, rows {by_rows}, across {across}, band {band:?}");
                assert_eq!(pending(&editor, input, table, by_rows, across, band), Err(DocumentError::InvalidRange), "{context}");
                assert_eq!(equalize(&mut editor, input, table, by_rows, across, band), Err(DocumentError::InvalidRange), "{context}");
            }
            assert_eq!(equalize(&mut editor, input, missing, by_rows, 2, (0, 1)), Err(DocumentError::InvalidRange), "{format:?}: no table");
        }
        let size = (PageLength(7000), PageLength(3000));
        assert_eq!(editor.set_table_cell_size(input, cell(missing, 0, 0), size), Err(DocumentError::InvalidRange), "{format:?}: no table");
        assert_eq!(editor.set_table_cell_size(input, cell(table, 2, 0), size), Err(DocumentError::InvalidRange), "{format:?}: no row 2");
        assert_eq!(editor.encode_document(input, format).unwrap(), unchanged, "{format:?}: source bytes kept");
        assert_eq!(editor.page_layout(input, 0..1).unwrap(), layout, "{format:?}: layout kept");
        assert_eq!(editor.undo(input), Err(DocumentError::HistoryUnavailable), "{format:?}: no history");
    }
}
