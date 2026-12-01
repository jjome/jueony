#![cfg(windows)]
//! N005 (임의 N×M 셀 분할 Agent) acceptance: cell addresses, merge structure, row heights,
//! page boundary and failure preservation, in HWP and HWPX.
//!
//! The manual dialog (`window_table_cell_size.rs` `parse_manual_subdivision`, then
//! `Preview::subdivide_selected_body_cell`) and the Agent approval (`agent_cell_subdivision.rs`
//! `SubdivisionTarget::check_supported`, then `Preview::apply_agent_subdivision`) both gate the shape with
//! `supports_body_cell_subdivision_dimensions` and end in `Jueony::subdivide_body_cell`. The window and
//! review types live in the binary crate, so these tests drive the shared library calls. `agent_preflight`
//! repeats the Agent's same-format copy check (`agent_review.rs` `preflight_document` with `verify_copy`)
//! over the same public calls.
use jueony_editor_native::{
    CellParagraph, CellTextRange, CellVerticalAlignment, DocumentError, DocumentFormat, DocumentPage, DocumentVersion,
    FontWeight, Jueony, PageLength, PageRect, Paragraph, ReplaceCellText, TableAddress, TableCellRegion, TableSpanEdit,
    TextPosition, open, supports_body_cell_subdivision_dimensions,
};

#[allow(dead_code)]
#[path = "support/cell_subdivision_fixture.rs"]
mod fixture;
use fixture::BODY;

const SINGLE_AXIS: [(u16, u16); 4] = [(1, 2), (1, 3), (2, 1), (3, 1)];
const TWO_AXIS: [(u16, u16); 4] = [(2, 2), (2, 3), (3, 2), (3, 3)];
const WIDE_GRIDS: [(u16, u16); 4] = [(4, 2), (2, 4), (4, 4), (5, 5)];

/// A cell address and its laid-out bounds.
type Region = ((u16, u16), PageRect);
/// Bounds rounded to HWPUNIT (1/75 DIP), as the engine's own subdivision proofs compare them.
type Frame = [i64; 4];

struct Source {
    format: DocumentFormat,
    bytes: Vec<u8>,
    table: TableAddress,
    /// The HWP sources keep a second plain table on the same page.
    other: Option<TableAddress>,
}

#[test]
fn n005_dimension_gate_shared_by_manual_and_agent_paths() {
    for rows in 0..=9u16 {
        for columns in 0..=9u16 {
            let expected = (1..=8).contains(&rows) && (1..=8).contains(&columns) && (rows, columns) != (1, 1);
            assert_eq!(supports_body_cell_subdivision_dimensions(rows, columns), expected, "{rows}x{columns}");
        }
    }
    assert!(!supports_body_cell_subdivision_dimensions(u16::MAX, 2));
    for (rows, columns) in SINGLE_AXIS.into_iter().chain(TWO_AXIS).chain(WIDE_GRIDS) {
        assert!(supports_body_cell_subdivision_dimensions(rows, columns), "{rows}x{columns}");
    }
}

#[test]
fn n005_hwpx_single_axis_splits_keep_grid_page_and_undo() {
    for (rows, columns) in SINGLE_AXIS {
        check_split(&hwpx_source(rows, columns), rows, columns);
    }
}

#[test]
fn n005_hwpx_two_axis_splits_keep_grid_page_and_undo() {
    for (rows, columns) in TWO_AXIS {
        check_split(&hwpx_source(rows, columns), rows, columns);
    }
}

#[test]
fn n005_hwpx_four_and_five_track_splits_keep_grid_page_and_undo() {
    for (rows, columns) in WIDE_GRIDS {
        check_split(&hwpx_source(rows, columns), rows, columns);
    }
}

#[test]
fn n005_hwp_single_axis_splits_keep_grid_page_and_undo() {
    for (rows, columns) in SINGLE_AXIS {
        check_split(&hwp_grid_source(rows, columns), rows, columns);
    }
}

#[test]
fn n005_hwp_two_axis_splits_keep_grid_page_and_undo() {
    for (rows, columns) in TWO_AXIS {
        check_split(&hwp_grid_source(rows, columns), rows, columns);
    }
}

#[test]
fn n005_hwp_four_and_five_track_splits_keep_grid_page_and_undo() {
    for (rows, columns) in WIDE_GRIDS {
        check_split(&hwp_grid_source(rows, columns), rows, columns);
    }
}

/// Shapes outside 1..=8 per axis, and 1×1, are refused without a revision, history or byte change.
/// The refused version stays current and still accepts a supported shape.
#[test]
fn n005_unsupported_dimensions_leave_both_formats_unchanged() {
    for source in [hwpx_source(1, 3), hwp_source(17001, None, false, false)] {
        let format = source.format;
        let tag = format!("{format:?} dimensions");
        let mut editor = open();
        let version = editor.open_document(&source.bytes).unwrap();
        let cell = CellParagraph { table: source.table, row: 0, column: 0, paragraph: 0 };
        for (rows, columns) in [(1, 1), (0, 2), (2, 0), (9, 1), (1, 9), (9, 9), (u16::MAX, 2)] {
            assert!(!supports_body_cell_subdivision_dimensions(rows, columns), "{tag}: {rows}x{columns}");
            assert_refused(&tag, &mut editor, version, format, cell, rows, columns);
        }
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{tag}");
        let changed = editor.subdivide_body_cell(version, cell, 1, 3)
            .unwrap_or_else(|error| panic!("{tag}: supported 1x3 after refusals: {error:?}"));
        assert_eq!(changed.revision, version.revision + 1, "{tag}");
    }
}

/// A merged source cell, and any cell of a table that holds a merge, is refused in both formats.
#[test]
fn n005_merged_source_cells_are_refused_in_both_formats() {
    for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
        let tag = format!("{format:?} merged");
        let (bytes, primary) = merged_source(format);
        let mut editor = open();
        let version = editor.open_document(&bytes).unwrap();
        for cell in [primary, CellParagraph { row: 1, ..primary }] {
            for (rows, columns) in [(1, 2), (2, 1), (2, 2)] {
                assert_refused(&tag, &mut editor, version, format, cell, rows, columns);
            }
        }
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{tag}");
    }
}

/// The same table splits while its first cell is unprotected and is refused once the cell is protected.
#[test]
fn n005_protected_source_cell_is_refused_in_both_formats() {
    let plain_hwpx = fixture::fixture(3500, false);
    let protected_hwpx = fixture::protect_first_cell(&plain_hwpx);
    for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
        let tag = format!("{format:?} protected");
        let (plain, protected) = match format {
            DocumentFormat::Hwpx => (plain_hwpx.clone(), protected_hwpx.clone()),
            DocumentFormat::Hwp => (reencoded(&plain_hwpx, format), reencoded(&protected_hwpx, format)),
        };
        let mut editor = open();
        let (version, cell) = open_first_table(&mut editor, &plain);
        let changed = editor.subdivide_body_cell(version, cell, 1, 3)
            .unwrap_or_else(|error| panic!("{tag}: unprotected control: {error:?}"));
        editor.undo(changed).unwrap();
        let (version, cell) = open_first_table(&mut editor, &protected);
        for (rows, columns) in [(1, 2), (1, 3), (2, 2)] {
            assert_refused(&tag, &mut editor, version, format, cell, rows, columns);
        }
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{tag}");
    }
}

/// Subdivision is limited to one-page documents: a page break after the table makes the same
/// HWP source refuse, and a two-page HWPX keeps both pages and its bytes.
#[test]
fn n005_multi_page_documents_are_refused_in_both_formats() {
    let mut editor = open();
    let one_page = hwp_source(17001, None, false, false);
    let version = editor.open_document(&one_page.bytes).unwrap();
    assert_eq!(editor.page_layout(version, 0..1).unwrap().total_pages, 1);
    let cell = CellParagraph { table: one_page.table, row: 0, column: 0, paragraph: 0 };
    editor.subdivide_body_cell(version, cell, 1, 2).unwrap_or_else(|error| panic!("HWP one-page control: {error:?}"));

    let two_pages = hwp_source(17001, None, false, true);
    let version = editor.open_document(&two_pages.bytes).unwrap();
    assert_eq!(editor.page_layout(version, 0..1).unwrap().total_pages, 2);
    let cell = CellParagraph { table: two_pages.table, row: 0, column: 0, paragraph: 0 };
    for (rows, columns) in [(1, 2), (1, 3), (2, 1)] {
        assert_refused("Hwp two pages", &mut editor, version, DocumentFormat::Hwp, cell, rows, columns);
    }
    assert_eq!(editor.page_layout(version, 0..1).unwrap().total_pages, 2);

    let bytes = two_page_hwpx();
    let version = editor.open_document(&bytes).unwrap();
    assert_eq!(editor.page_layout(version, 0..1).unwrap().total_pages, 2);
    let cell = CellParagraph { table: first_table(&editor, version), row: 0, column: 0, paragraph: 0 };
    for (rows, columns) in [(1, 2), (1, 3), (2, 1)] {
        assert_refused("Hwpx two pages", &mut editor, version, DocumentFormat::Hwpx, cell, rows, columns);
    }
    assert_eq!(editor.page_layout(version, 0..1).unwrap().total_pages, 2);
    assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
}

/// A cell whose stored size cannot be shared exactly by four tracks, or whose pieces would be
/// too small for the retained text, is refused without changing the document.
#[test]
fn n005_uneven_or_cramped_cells_are_refused_in_both_formats() {
    let cases: Vec<(&str, Source, (u16, u16))> = vec![
        ("Hwpx uneven width", hwpx_from(fixture::four_by_two_fixture(18002, 12000)), (4, 2)),
        ("Hwpx uneven height", hwpx_from(fixture::four_by_two_fixture(18000, 12001)), (4, 2)),
        ("Hwpx retained text too wide", hwpx_from(fixture::four_by_two_fixture(19200, 12000)), (2, 4)),
        ("Hwpx short cell", hwpx_from(fixture::fixture(1900, false)), (3, 1)),
        ("Hwp uneven width", hwp_source(18002, Some(12000), false, false), (4, 2)),
        ("Hwp uneven height", hwp_source(18000, Some(12001), false, false), (4, 2)),
        ("Hwp narrow", hwp_single_table(5001), (1, 3)),
        ("Hwp would clip", hwp_single_table(9001), (1, 3)),
    ];
    for (tag, source, (rows, columns)) in cases {
        let mut editor = open();
        let version = editor.open_document(&source.bytes).unwrap();
        let cell = CellParagraph { table: source.table, row: 0, column: 0, paragraph: 0 };
        assert_refused(tag, &mut editor, version, source.format, cell, rows, columns);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{tag}");
    }
}

/// Splits cell (0, 0) of the source's 2×2 table and checks the new grid, the page, the
/// same-format save and reopen, the Agent copy check, and Undo/Redo.
fn check_split(source: &Source, rows: u16, columns: u16) {
    let format = source.format;
    let tag = format!("{format:?} {rows}x{columns}");
    assert!(supports_body_cell_subdivision_dimensions(rows, columns), "{tag}");
    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join(format!("source.{}", extension(format)));
    std::fs::write(&input, &source.bytes).unwrap();
    let mut editor = open();
    let before = editor.open_file(input.clone()).unwrap();
    let cell = CellParagraph { table: source.table, row: 0, column: 0, paragraph: 0 };
    let texts = [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(row, column)| {
        let text = editor.cell_paragraph(before, CellParagraph { row, column, ..cell }).unwrap().to_owned();
        ((row, column), text)
    });
    assert_eq!(texts[0].1, "한😀", "{tag}: source cell text");
    let original = editor.page_layout(before, 0..1).unwrap();
    assert_eq!(original.total_pages, 1, "{tag}");
    let (plain, merged) = regions(&original.pages[0], source.table);
    assert_eq!(addresses(&plain), vec![(0, 0), (0, 1), (1, 0), (1, 1)], "{tag}: source grid");
    assert!(merged.is_empty(), "{tag}: source grid has no merged cells");
    let before_bytes = editor.encode_document(before, format).unwrap();

    assert_eq!(editor.subdivide_body_cell(before, cell, 1, 1), Err(DocumentError::Unsupported), "{tag}");
    assert!(editor.encode_document(before, format).unwrap() == before_bytes, "{tag}: refused 1x1 changed bytes");
    assert_eq!(editor.undo(before), Err(DocumentError::HistoryUnavailable), "{tag}");

    // The Agent approval runs the same edit on a same-format copy before it may apply.
    agent_preflight(&editor, before, format, cell, rows, columns)
        .unwrap_or_else(|error| panic!("{tag}: Agent preflight: {error}"));
    assert!(editor.encode_document(before, format).unwrap() == before_bytes, "{tag}: preflight touched the live document");

    let changed = editor.subdivide_body_cell(before, cell, rows, columns)
        .unwrap_or_else(|error| panic!("{tag}: {error:?}"));
    assert_eq!((changed.document, changed.revision), (before.document, before.revision + 1), "{tag}: one edit");
    assert_eq!(editor.subdivide_body_cell(before, cell, rows, columns), Err(DocumentError::StaleVersion), "{tag}");
    let changed_bytes = editor.encode_document(changed, format).unwrap();
    let after = editor.page_layout(changed, 0..1).unwrap();
    assert_eq!(after.total_pages, 1, "{tag}: page count after the split");
    check_grid(&tag, source, &original.pages[0], &after.pages[0], rows, columns);
    check_cell_texts(&tag, &editor, changed, source, &texts, &after.pages[0], rows, columns);

    // The split table now holds merged neighbors, so no cell of it can be split again.
    let spanning = if rows > 1 { (0, columns) } else { (rows, 0) };
    let neighbor = CellParagraph { row: spanning.0, column: spanning.1, ..cell };
    assert_eq!(editor.subdivide_body_cell(changed, neighbor, 1, 2), Err(DocumentError::Unsupported), "{tag}: merged neighbor");
    assert_eq!(editor.subdivide_body_cell(changed, cell, 2, 1), Err(DocumentError::Unsupported), "{tag}: piece of a merged table");
    assert!(editor.encode_document(changed, format).unwrap() == changed_bytes, "{tag}: refused re-split changed bytes");

    let output = scratch.path().join(format!("split.{}", extension(format)));
    let receipt = editor.save_new_file(changed, output.clone()).unwrap();
    assert_eq!(receipt.format, format, "{tag}: same-format save");
    assert_saved_format(&std::fs::read(&output).unwrap(), format);
    let mut reader = open();
    let reopened = reader.open_file(output).unwrap();
    let reread = reader.page_layout(reopened, 0..1).unwrap();
    assert_eq!(reread.total_pages, 1, "{tag}: reopened page count");
    assert!(reread == after, "{tag}: the reopened file must lay out exactly like the live split");
    check_cell_texts(&tag, &reader, reopened, source, &texts, &reread.pages[0], rows, columns);

    let undone = editor.undo(changed).unwrap();
    assert!(editor.encode_document(undone, format).unwrap() == before_bytes, "{tag}: Undo must restore the original encoding");
    assert!(editor.page_layout(undone, 0..1).unwrap() == original, "{tag}: Undo layout");
    let redone = editor.redo(undone).unwrap();
    assert!(editor.encode_document(redone, format).unwrap() == changed_bytes, "{tag}: Redo encoding");
    assert!(editor.page_layout(redone, 0..1).unwrap() == after, "{tag}: Redo layout");
    let restored = editor.undo(redone).unwrap();
    assert!(editor.encode_document(restored, format).unwrap() == before_bytes, "{tag}: second Undo encoding");
    assert_eq!(editor.undo(restored), Err(DocumentError::HistoryUnavailable), "{tag}: one Undo entry");
    assert!(std::fs::read(&input).unwrap() == source.bytes, "{tag}: the source file is untouched");
}

/// Cell addresses, merge structure, row and column tracks, and unchanged neighbors.
fn check_grid(tag: &str, source: &Source, before: &DocumentPage, after: &DocumentPage, rows: u16, columns: u16) {
    assert_eq!(frames(&after.tables), frames(&before.tables), "{tag}: table frames");
    let (old_plain, _) = regions(before, source.table);
    let (plain, merged) = regions(after, source.table);

    // The pieces take (0..rows, 0..columns); the neighbors move past them. A neighbor sharing the
    // split row spans the new rows and one sharing the split column spans the new columns.
    let mut expected_plain: Vec<(u16, u16)> =
        (0..rows).flat_map(|row| (0..columns).map(move |column| (row, column))).collect();
    expected_plain.push((rows, columns));
    let mut expected_merged = Vec::new();
    if rows > 1 { expected_merged.push((0, columns)); } else { expected_plain.push((0, columns)); }
    if columns > 1 { expected_merged.push((rows, 0)); } else { expected_plain.push((rows, 0)); }
    expected_plain.sort_unstable();
    expected_merged.sort_unstable();
    assert_eq!(addresses(&plain), expected_plain, "{tag}: unmerged cell addresses");
    assert_eq!(addresses(&merged), expected_merged, "{tag}: merged neighbor addresses");

    for &(address, bounds) in &old_plain {
        if address == (0, 0) {
            continue;
        }
        let shifted = moved(address, rows, columns);
        let now = find(&plain, shifted).or_else(|| find(&merged, shifted))
            .unwrap_or_else(|| panic!("{tag}: neighbor {address:?} is missing at {shifted:?}"));
        assert_eq!(frame(now), frame(bounds), "{tag}: neighbor {address:?} -> {shifted:?} bounds");
    }

    let source_bounds = find(&old_plain, (0, 0)).unwrap();
    let piece = |row: u16, column: u16| {
        edges(find(&plain, (row, column)).unwrap_or_else(|| panic!("{tag}: piece ({row}, {column}) is missing")))
    };
    assert_tiles(tag, edges(source_bounds), piece, rows, columns);

    if let Some(other) = source.other {
        let project = |page: &DocumentPage| {
            let (plain, merged) = regions(page, other);
            (region_frames(&plain), region_frames(&merged))
        };
        assert_eq!(project(after), project(before), "{tag}: the other table");
    }

    let retained = |page: &DocumentPage| {
        let run = page.text.iter().find(|run| run.text.contains('한'))
            .unwrap_or_else(|| panic!("{tag}: retained text is not drawn"));
        (run.font_weight, run.font_size)
    };
    assert_eq!(retained(after), retained(before), "{tag}: retained text format");
    if source.format == DocumentFormat::Hwp {
        // HWP subdivision requires top-aligned rows, so no text on the page moves.
        for text in ["한😀", "옆", "아래", "이웃 표"] {
            assert_eq!(drawn(after, text), drawn(before, text), "{tag}: text {text}");
        }
    }
}

/// The original text stays in the first piece, the other pieces are empty and the neighbors keep theirs.
#[allow(clippy::too_many_arguments)]
fn check_cell_texts(
    tag: &str, editor: &Jueony, version: DocumentVersion, source: &Source, texts: &[((u16, u16), String)],
    page: &DocumentPage, rows: u16, columns: u16,
) {
    let cell = CellParagraph { table: source.table, row: 0, column: 0, paragraph: 0 };
    for row in 0..rows {
        for column in 0..columns {
            let expected = if (row, column) == (0, 0) { texts[0].1.as_str() } else { "" };
            assert_eq!(editor.cell_paragraph(version, CellParagraph { row, column, ..cell }), Ok(expected),
                "{tag}: piece ({row}, {column})");
        }
    }
    for ((row, column), text) in &texts[1..] {
        let shifted = moved((*row, *column), rows, columns);
        let spans = (*row == 0 && rows > 1) || (*column == 0 && columns > 1);
        if spans {
            // The plain-cell reader skips merged cells; their text must still be drawn.
            if !text.is_empty() {
                assert!(page.text.iter().any(|run| run.text == *text), "{tag}: merged neighbor {shifted:?} text {text}");
            }
        } else {
            assert_eq!(editor.cell_paragraph(version, CellParagraph { row: shifted.0, column: shifted.1, ..cell }),
                Ok(text.as_str()), "{tag}: neighbor ({row}, {column}) -> {shifted:?}");
        }
    }
    if let Some(other) = source.other {
        let first = CellParagraph { table: other, row: 0, column: 0, paragraph: 0 };
        assert_eq!(editor.cell_paragraph(version, first), Ok("이웃 표"), "{tag}: the other table");
    }
}

/// The pieces cover the source cell edge to edge on shared row and column tracks, each taking an
/// equal share (the remainder and layout rounding stay within one HWPUNIT per track).
fn assert_tiles(tag: &str, [left, top, right, bottom]: Frame, piece: impl Fn(u16, u16) -> Frame, rows: u16, columns: u16) {
    let near = |a: i64, b: i64| (a - b).abs() <= 1;
    let share = |size: i64, total: i64, parts: u16| {
        size > 0 && (size - total / i64::from(parts)).abs() <= i64::from(parts.max(2))
    };
    for row in 0..rows {
        for column in 0..columns {
            let [x0, y0, x1, y1] = piece(row, column);
            let left_edge = if column == 0 { left } else { piece(row, column - 1)[2] };
            let top_edge = if row == 0 { top } else { piece(row - 1, column)[3] };
            assert!(near(x0, left_edge) && near(y0, top_edge),
                "{tag}: piece ({row}, {column}) {:?} leaves a gap", [x0, y0, x1, y1]);
            let (column_track, row_track) = (piece(0, column), piece(row, 0));
            assert!(near(x0, column_track[0]) && near(x1, column_track[2]) && near(y0, row_track[1]) && near(y1, row_track[3]),
                "{tag}: piece ({row}, {column}) is off its row or column track");
            if column + 1 == columns {
                assert!(near(x1, right), "{tag}: row {row} ends at {x1}, not {right}");
            }
            if row + 1 == rows {
                assert!(near(y1, bottom), "{tag}: column {column} ends at {y1}, not {bottom}");
            }
            assert!(share(x1 - x0, right - left, columns) && share(y1 - y0, bottom - top, rows),
                "{tag}: piece ({row}, {column}) {:?} is not an equal share of {:?}", [x0, y0, x1, y1], [left, top, right, bottom]);
        }
    }
}

/// A refused edit returns `Unsupported`, the Agent copy check refuses too, and the live document
/// keeps its encoding and layout.
fn assert_refused(
    tag: &str, editor: &mut Jueony, version: DocumentVersion, format: DocumentFormat, cell: CellParagraph,
    rows: u16, columns: u16,
) {
    let bytes = editor.encode_document(version, format).unwrap();
    let layout = editor.page_layout(version, 0..1).unwrap();
    assert_eq!(editor.subdivide_body_cell(version, cell, rows, columns), Err(DocumentError::Unsupported),
        "{tag}: {rows}x{columns} at ({}, {})", cell.row, cell.column);
    assert!(agent_preflight(editor, version, format, cell, rows, columns).is_err(),
        "{tag}: the Agent copy check must refuse {rows}x{columns}");
    assert!(editor.encode_document(version, format).unwrap() == bytes, "{tag}: refused {rows}x{columns} changed the encoding");
    assert!(editor.page_layout(version, 0..1).unwrap() == layout, "{tag}: refused {rows}x{columns} changed the layout");
}

/// The Agent review's check before approval: encode the live document in its own format, open the
/// copy, split it, save and reopen it in that format, and require identical pages and cell text.
fn agent_preflight(
    editor: &Jueony, version: DocumentVersion, format: DocumentFormat, cell: CellParagraph, rows: u16, columns: u16,
) -> Result<(), String> {
    let shadow = editor.encode_document(version, format).map_err(|error| format!("shadow encode: {error:?}"))?;
    let mut copy = open();
    let copied = copy.open_document(&shadow).map_err(|error| format!("shadow open: {error:?}"))?;
    same_pages(editor, version, &copy, copied).map_err(|error| format!("shadow: {error}"))?;
    let edited = copy.subdivide_body_cell(copied, cell, rows, columns).map_err(|error| format!("edit: {error:?}"))?;
    let scratch = tempfile::tempdir().map_err(|error| error.to_string())?;
    let target = scratch.path().join(format!("review.{}", extension(format)));
    copy.save_new_file(edited, target.clone()).map_err(|error| format!("save: {error:?}"))?;
    let mut reopened = open();
    let reread = reopened.open_file(target).map_err(|error| format!("reopen: {error:?}"))?;
    same_pages(&copy, edited, &reopened, reread).map_err(|error| format!("saved copy: {error}"))?;
    let written = copy.cell_paragraph(edited, cell).map_err(|error| format!("read: {error:?}"))?;
    let read_back = reopened.cell_paragraph(reread, cell).map_err(|error| format!("read back: {error:?}"))?;
    if written != read_back {
        return Err(format!("cell text {written:?} reopened as {read_back:?}"));
    }
    Ok(())
}

fn same_pages(left: &Jueony, left_version: DocumentVersion, right: &Jueony, right_version: DocumentVersion) -> Result<(), String> {
    let count = left.page_layout(left_version, 0..0).map_err(|error| format!("{error:?}"))?.total_pages;
    let other = right.page_layout(right_version, 0..0).map_err(|error| format!("{error:?}"))?.total_pages;
    if other != count {
        return Err(format!("{count} pages became {other}"));
    }
    for page in 0..count {
        let a = left.page_layout(left_version, page..page + 1).map_err(|error| format!("{error:?}"))?;
        let b = right.page_layout(right_version, page..page + 1).map_err(|error| format!("{error:?}"))?;
        if a != b {
            return Err(format!("page {page} differs"));
        }
    }
    Ok(())
}

/// HWPX sources used by the product's Win32 and domain tests for each shape.
fn hwpx_source(rows: u16, columns: u16) -> Source {
    hwpx_from(match (rows, columns) {
        (4, 2) => fixture::four_by_two_fixture(18000, 12000),
        (5, 5) => fixture::four_by_two_fixture(30000, 15000),
        (2 | 4, 4) => fixture::four_by_two_fixture(24000, 12000),
        (3, 1) | (2, 3) | (3, 2 | 3) => fixture::fixture(9001, false),
        _ => fixture::fixture(3500, false),
    })
}

fn hwpx_from(bytes: Vec<u8>) -> Source {
    let mut reader = open();
    let version = reader.open_document(&bytes).unwrap();
    let table = reader.tables(version, BODY).unwrap()[0];
    Source { format: DocumentFormat::Hwpx, bytes, table, other: None }
}

/// The HWP source sizes of `window_agent_subdivision_wire_test.rs` `run_hwp_subdivision`.
fn hwp_grid_source(rows: u16, columns: u16) -> Source {
    let rectangle = rows > 1 && columns > 1;
    let width = if columns >= 4 { 6000 * u32::from(columns) } else if rectangle { 18000 } else { 17001 };
    let height = (rows > 1).then(|| if rows >= 4 { 3000 * u32::from(rows) } else { 9000 });
    hwp_source(width, height, columns >= 4, false)
}

/// A one-page HWP body with a 2×2 table ("한😀", "옆", "아래", "") and a second 1×2 table ("이웃 표").
/// With `height`, the first row gets that height and the source cell is top-aligned.
fn hwp_source(width: u32, height: Option<u32>, bold: bool, page_break: bool) -> Source {
    let mut editor = open();
    let at = TextPosition { paragraph: BODY, byte: 0 };
    let blank = editor.create_document().unwrap();
    let body = editor.paste_body(blank, at, at, "\n이웃 닻\n본문 증거").unwrap().version;
    let first = editor.insert_table_with_width(body, at, 2, 2, PageLength(width)).unwrap();
    let anchor = (1..=8).map(|index| Paragraph { section: 0, index })
        .find(|&p| editor.paragraph(first.version, p) == Ok("이웃 닻")).unwrap();
    let second = editor.insert_table_with_width(first.version, TextPosition { paragraph: anchor, byte: 0 }, 1, 2, PageLength(14000)).unwrap();
    let mut version = second.version;
    for (table, row, column, value) in [(first.table, 0, 0, "한😀"), (first.table, 0, 1, "옆"),
        (first.table, 1, 0, "아래"), (second.table, 0, 0, "이웃 표")]
    {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: CellParagraph { table, row, column, paragraph: 0 }, bytes: 0..0 },
            replacement: value,
        }).unwrap().version;
    }
    let target = CellParagraph { table: first.table, row: 0, column: 0, paragraph: 0 };
    if let Some(height) = height {
        let (width, _) = editor.table_cell_size(version, target).unwrap();
        version = editor.set_table_cell_size(version, target, (width, PageLength(height))).unwrap();
        let centered = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
        let tall = editor.open_document(&centered).unwrap();
        version = editor.set_cell_vertical_alignment(tall, target, CellVerticalAlignment::Top).unwrap();
    }
    if bold {
        version = editor.set_cell_bold(version, target, true).unwrap();
    }
    if page_break {
        let body_end = (1..=10).map(|index| Paragraph { section: 0, index })
            .find(|&p| editor.paragraph(version, p) == Ok("본문 증거")).unwrap();
        version = editor.insert_page_break(version, TextPosition { paragraph: body_end, byte: 0 }).unwrap().version;
    }
    let bytes = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
    Source { format: DocumentFormat::Hwp, bytes, table: first.table, other: Some(second.table) }
}

/// One HWP 2×2 table of `width` with "한😀" in its first cell.
fn hwp_single_table(width: u32) -> Source {
    let mut editor = open();
    let at = TextPosition { paragraph: BODY, byte: 0 };
    let seed = editor.create_document().unwrap();
    let table = editor.insert_table_with_width(seed, at, 2, 2, PageLength(width)).unwrap();
    let cell = CellParagraph { table: table.table, row: 0, column: 0, paragraph: 0 };
    let version = editor.replace_cell_text(ReplaceCellText {
        version: table.version, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "한😀",
    }).unwrap().version;
    let bytes = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
    Source { format: DocumentFormat::Hwp, bytes, table: table.table, other: None }
}

/// The merged-cell source of the split-primary Agent tests: (0, 0)–(0, 1) merged over "주 셀".
fn merged_source(format: DocumentFormat) -> (Vec<u8>, CellParagraph) {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: BODY, byte: 0 };
    let created = editor.insert_table_with_width(blank, at, 2, 2, PageLength(24000)).unwrap();
    let primary = CellParagraph { table: created.table, row: 0, column: 0, paragraph: 0 };
    let mut version = created.version;
    for (paragraph, replacement) in [
        (primary, "주 셀"), (CellParagraph { column: 1, ..primary }, "둘째"), (CellParagraph { row: 1, ..primary }, "이웃"),
    ] {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    let merged = editor.edit_table_span(version, primary.table, TableSpanEdit::Merge { start: (0, 0), end: (0, 1) }).unwrap();
    (editor.encode_document(merged, format).unwrap(), primary)
}

/// A table on the first page and a page break before the trailing body paragraph.
fn two_page_hwpx() -> Vec<u8> {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: BODY, byte: 0 };
    let body = editor.paste_body(blank, at, at, "\n다음 쪽").unwrap().version;
    let table = editor.insert_table(body, at, 2, 2).unwrap();
    let second = (1..=4).map(|index| Paragraph { index, ..BODY })
        .find(|&position| editor.paragraph(table, position) == Ok("다음 쪽")).unwrap();
    let multi = editor.insert_page_break(table, TextPosition { paragraph: second, byte: 0 }).unwrap().version;
    assert_eq!(editor.page_layout(multi, 0..1).unwrap().total_pages, 2);
    editor.encode_document(multi, DocumentFormat::Hwpx).unwrap()
}

fn reencoded(bytes: &[u8], format: DocumentFormat) -> Vec<u8> {
    let mut editor = open();
    let version = editor.open_document(bytes).unwrap();
    editor.encode_document(version, format).unwrap()
}

fn open_first_table(editor: &mut Jueony, bytes: &[u8]) -> (DocumentVersion, CellParagraph) {
    let version = editor.open_document(bytes).unwrap();
    let table = editor.tables(version, BODY).unwrap()[0];
    (version, CellParagraph { table, row: 0, column: 0, paragraph: 0 })
}

fn first_table(editor: &Jueony, version: DocumentVersion) -> TableAddress {
    (0..=4).find_map(|index| {
        editor.tables(version, Paragraph { section: 0, index }).ok().and_then(|tables| tables.first().copied())
    }).expect("a body table")
}

fn extension(format: DocumentFormat) -> &'static str {
    match format {
        DocumentFormat::Hwp => "hwp",
        DocumentFormat::Hwpx => "hwpx",
    }
}

fn assert_saved_format(bytes: &[u8], format: DocumentFormat) {
    match format {
        DocumentFormat::Hwp => assert_eq!(&bytes[..8], &[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]),
        DocumentFormat::Hwpx => assert_eq!(&bytes[..4], b"PK\x03\x04"),
    }
}

/// Where an original (row, column) of the 2×2 table lands after (0, 0) splits into rows × columns.
fn moved((row, column): (u16, u16), rows: u16, columns: u16) -> (u16, u16) {
    (if row > 0 { row + rows - 1 } else { row }, if column > 0 { column + columns - 1 } else { column })
}

fn regions(page: &DocumentPage, table: TableAddress) -> (Vec<Region>, Vec<Region>) {
    fn pick(list: &[TableCellRegion], table: TableAddress) -> Vec<Region> {
        let mut found: Vec<Region> = list.iter().filter(|region| region.table == table)
            .map(|region| ((region.row, region.column), region.bounds)).collect();
        found.sort_by_key(|(address, _)| *address);
        found
    }
    (pick(&page.table_cells, table), pick(&page.merged_cells, table))
}

fn addresses(list: &[Region]) -> Vec<(u16, u16)> {
    list.iter().map(|(address, _)| *address).collect()
}

fn find(list: &[Region], address: (u16, u16)) -> Option<PageRect> {
    list.iter().find(|(at, _)| *at == address).map(|(_, bounds)| *bounds)
}

fn region_frames(list: &[Region]) -> Vec<((u16, u16), Frame)> {
    list.iter().map(|(address, bounds)| (*address, frame(*bounds))).collect()
}

fn frames(list: &[PageRect]) -> Vec<Frame> {
    list.iter().map(|bounds| frame(*bounds)).collect()
}

fn units(value: f64) -> i64 {
    (value * 75.0).round() as i64
}

/// x, y, width and height in HWPUNIT.
fn frame(bounds: PageRect) -> Frame {
    [units(bounds.x), units(bounds.y), units(bounds.width), units(bounds.height)]
}

/// Left, top, right and bottom edges in HWPUNIT.
fn edges(bounds: PageRect) -> Frame {
    [units(bounds.x), units(bounds.y), units(bounds.x + bounds.width), units(bounds.y + bounds.height)]
}

/// Rounded bounds and format of the first run drawing exactly `text`.
fn drawn(page: &DocumentPage, text: &str) -> (Frame, FontWeight, f64) {
    let run = page.text.iter().find(|run| run.text == text).unwrap_or_else(|| panic!("{text} is not drawn"));
    (frame(run.bounds), run.font_weight, run.font_size)
}
