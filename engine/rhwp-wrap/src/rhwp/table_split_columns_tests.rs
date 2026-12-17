//! Big tables in two- and three-column sections against Hangul 2024 (12-17, private COM
//! instances, `GetPageText` and `CreatePageImage` at 96 DPI): split tables (셀 단위로 나눔 /
//! 나눔) going on in the next column, header rows repeated there, and the unsplit cases left
//! from 12-17 (two big tables, anchor text of a flow-off table).

use super::*;

/// One table row, 1282 HWPUNITs, in page pixels.
const ROW: f64 = 1282.0 / 75.0;
/// The top of a table after five lines of 1600 below the body top (35 mm) and its 283 top
/// outer margin.
const AFTER_FIVE: f64 = 132.27 + 8000.0 / 75.0 + 283.0 / 75.0;
/// The top of a table piece at the top of a column.
const COLUMN_TOP: f64 = 132.27 + 283.0 / 75.0;

/// A table piece in a column: its first and last row (1-based, a repeated header row is row 1)
/// and its top and bottom in page pixels.
type Piece = (u16, u16, f64, f64);
/// One text column of a page: the table piece standing in it and its first and last body line.
type SplitColumn = (Option<Piece>, Option<(&'static str, &'static str)>);

/// A piece of `rows` one-line rows from `first` to `last` starting at `top`.
fn piece(first: u16, last: u16, top: f64, rows: u16) -> Option<Piece> {
    Some((first, last, top, top + rows as f64 * ROW))
}

/// Checks a split table in `count` equal columns (gap 2268, A4) against Hangul 2024: each
/// column of each page holds the table piece and the body lines Hangul shows there, every
/// piece within 2 px of Hangul's top and bottom and inside the body, and the first line below
/// a piece starts below its 283 bottom outer margin.
fn assert_hangul_split_columns(document: &Document, label: &str, count: usize, pages: &[Vec<SplitColumn>]) {
    let section = &document.inner.core.document().sections[0];
    let body = ::rhwp::model::page::PageAreas::from_page_def(&section.section_def.page_def).body_area;
    let (left, width) = (f64::from(body.left) / 75.0, f64::from(body.right - body.left) / 75.0);
    let (_, body_bottom) = body_edges(document);
    let pitch = (width + 2268.0 / 75.0) / count as f64;
    let column_of = |x: f64| ((((x + 1.0) - left) / pitch).floor().max(0.0) as usize).min(count - 1);
    let layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
    let summary = column_summary(document);
    assert_eq!(layout.pages.len(), pages.len(), "{label}: {summary:#?}");
    for (index, (page, expected)) in layout.pages.iter().zip(pages).enumerate() {
        assert_eq!(expected.len(), count, "{label}");
        let words = words(page);
        for (column, (piece, span)) in expected.iter().enumerate() {
            let lines: Vec<&(String, f64, f64)> = words.iter().filter(|word| column_of(word.1) == column)
                .filter(|word| ["before", "lead", "trail", "end", "after"].iter().any(|text| word.0.starts_with(text))).collect();
            assert_eq!((lines.first().map(|word| word.0.as_str()), lines.last().map(|word| word.0.as_str())),
                span.map_or((None, None), |(first, last)| (Some(first), Some(last))),
                "{label} page {index} column {column}: {summary:#?}");
            for word in &lines {
                assert!(word.2 + 1000.0 / 75.0 <= body_bottom + 0.5, "{label} page {index} column {column}: {word:?}");
            }
            let tables: Vec<&crate::Rect> = page.tables.iter().filter(|table| column_of(table.x) == column).collect();
            let Some((first, last, top, bottom)) = *piece else {
                assert!(tables.is_empty(), "{label} page {index} column {column}: {summary:#?}");
                continue;
            };
            let [table] = tables.as_slice() else { panic!("{label} page {index} column {column}: {summary:#?}") };
            // The row labels painted in the piece ("r1" of a repeated header row too; the rest of a
            // row split by lines shows its later lines only).
            let rows: Vec<u16> = page.text.iter().filter(|run| {
                run.bounds.x >= table.x - 1.0 && run.bounds.x <= table.x + table.width
                    && run.bounds.y >= table.y - 1.0 && run.bounds.y <= table.y + table.height
            }).filter_map(|run| run.text.trim().strip_prefix('r').and_then(|row| row.parse().ok())).collect();
            assert_eq!((rows.iter().min().copied(), rows.iter().max().copied()), (Some(first), Some(last)),
                "{label} page {index} column {column}: {summary:#?}");
            assert!((table.y - top).abs() <= 2.0, "{label} page {index} column {column}: {table:?} top {top}");
            assert!((table.y + table.height - bottom).abs() <= 2.0, "{label} page {index} column {column}: {table:?} bottom {bottom}");
            assert!(table.y + table.height <= body_bottom + 0.5, "{label} page {index} column {column}: {table:?}");
            if let Some(after) = lines.iter().find(|word| word.2 > table.y) {
                assert!((after.2 - (table.y + table.height + 283.0 / 75.0)).abs() <= 2.0,
                    "{label} page {index} column {column}: {after:?} {table:?}");
            }
        }
    }
}

fn hangul(bytes: &[u8]) -> Document {
    open_document(bytes).unwrap()
}

/// A 90-row table split at cells (셀 단위로 나눔) or at rows (나눔) after five lines in two or
/// three columns (Hangul 2024, 12-17): the first piece stands below "before 5" and its top
/// outer margin and holds rows 1-44 (the bottom outer margin stays in the body), the table goes
/// on at the top of the next column below its top outer margin with rows 45-90, and "end"
/// follows below it. From the last column it goes on in the first column of the next page.
/// A 1행 제목 줄 is repeated at the top of the next column.
#[test]
fn split_table_taller_than_a_column_goes_on_in_the_next_column_like_hangul() {
    let two: Vec<Vec<SplitColumn>> = vec![
        vec![(piece(1, 44, AFTER_FIVE, 44), Some(("before 1", "before 5"))), (piece(45, 90, COLUMN_TOP, 46), Some(("end", "after 3")))],
        vec![(None, Some(("after 4", "after 44"))), (None, Some(("after 45", "after 60")))],
    ];
    let header: Vec<Vec<SplitColumn>> = vec![
        vec![(piece(1, 44, AFTER_FIVE, 44), Some(("before 1", "before 5"))), (piece(1, 90, COLUMN_TOP, 47), Some(("end", "after 2")))],
        vec![(None, Some(("after 3", "after 43"))), (None, Some(("after 44", "after 60")))],
    ];
    let cases: Vec<(&str, Document, usize, Vec<Vec<SplitColumn>>)> = vec![
        ("2 columns", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-2col.hwpx")), 2, two.clone()),
        ("2 columns hwp", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-2col.hwp")), 2, two.clone()),
        ("2 columns at rows", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-table-2col.hwpx")), 2, two.clone()),
        ("2 columns header", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-header-2col.hwpx")), 2, header.clone()),
        ("3 columns", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-3col.hwpx")), 3,
            vec![vec![(piece(1, 44, AFTER_FIVE, 44), Some(("before 1", "before 5"))), (piece(45, 90, COLUMN_TOP, 46), Some(("end", "after 3"))),
                (None, Some(("after 4", "after 44")))],
              vec![(None, Some(("after 45", "after 60"))), (None, None), (None, None)]]),
        ("3 columns header", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-header-3col.hwpx")), 3,
            vec![vec![(piece(1, 44, AFTER_FIVE, 44), Some(("before 1", "before 5"))), (piece(1, 90, COLUMN_TOP, 47), Some(("end", "after 2"))),
                (None, Some(("after 3", "after 43")))],
              vec![(None, Some(("after 44", "after 60"))), (None, None), (None, None)]]),
        ("2 columns last", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-2col-last.hwpx")), 2,
            vec![vec![(None, Some(("before 1", "before 41"))), (piece(1, 44, AFTER_FIVE, 44), Some(("before 42", "before 46")))],
              vec![(piece(45, 90, COLUMN_TOP, 46), Some(("end", "after 3"))), (None, Some(("after 4", "after 44")))],
              vec![(None, Some(("after 45", "after 60"))), (None, None)]]),
        ("150 rows header", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-header-150rows-2col.hwpx")), 2,
            vec![vec![(piece(1, 44, AFTER_FIVE, 44), Some(("before 1", "before 5"))), (piece(1, 93, COLUMN_TOP, 50), None)],
              vec![(piece(1, 142, COLUMN_TOP, 50), None), (piece(1, 150, COLUMN_TOP, 9), Some(("end", "after 32")))],
              vec![(None, Some(("after 33", "after 60"))), (None, None)]]),
    ];
    for (name, document, count, pages) in cases {
        for (label, document) in with_reopened(document, name) {
            assert_hangul_split_columns(&document, &label, count, &pages);
        }
    }
}

/// The same 90-row split tables with 쪽 영역 안으로 제한 off (Hangul 2024, 12-17, the files
/// above with the limit turned off in 표 속성 and saved again): the first piece stands at the
/// anchor as before and "end" opens the next column, but the rest of the table goes on at the
/// top of the LAST column of the next page, one piece per page (a 150-row table takes the last
/// column of three pages), whichever column the text ends in. Text reaching that column goes
/// on below the piece. In one column the limit changes nothing.
#[test]
fn flow_off_split_table_goes_on_in_the_last_column_of_the_next_page_like_hangul() {
    let two: Vec<Vec<SplitColumn>> = vec![
        vec![(piece(1, 44, AFTER_FIVE, 44), Some(("before 1", "before 5"))), (None, Some(("end", "after 40")))],
        vec![(None, Some(("after 41", "after 60"))), (piece(45, 90, COLUMN_TOP, 46), None)],
    ];
    let cases: Vec<(&str, Document, usize, Vec<Vec<SplitColumn>>)> = vec![
        ("2 columns", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-flow0-2col.hwpx")), 2, two.clone()),
        ("2 columns hwp", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-flow0-2col.hwp")), 2, two.clone()),
        ("2 columns at rows", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-flow0-table-2col.hwpx")), 2, two.clone()),
        ("2 columns header", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-flow0-header-2col.hwpx")), 2,
            vec![vec![(piece(1, 44, AFTER_FIVE, 44), Some(("before 1", "before 5"))), (None, Some(("end", "after 40")))],
              vec![(None, Some(("after 41", "after 60"))), (piece(1, 90, COLUMN_TOP, 47), None)]]),
        ("3 columns", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-flow0-3col.hwpx")), 3,
            vec![vec![(piece(1, 44, AFTER_FIVE, 44), Some(("before 1", "before 5"))), (None, Some(("end", "after 40"))),
                (None, Some(("after 41", "after 60")))],
              vec![(None, None), (None, None), (piece(45, 90, COLUMN_TOP, 46), None)]]),
        ("3 columns short", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-flow0-3col-short.hwpx")), 3,
            vec![vec![(piece(1, 44, AFTER_FIVE, 44), Some(("before 1", "before 5"))), (None, Some(("end", "after 20"))), (None, None)],
              vec![(None, None), (None, None), (piece(45, 90, COLUMN_TOP, 46), None)]]),
        ("2 columns last", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-flow0-2col-last.hwpx")), 2,
            vec![vec![(None, Some(("before 1", "before 41"))), (piece(1, 44, AFTER_FIVE, 44), Some(("before 42", "before 46")))],
              vec![(None, Some(("end", "after 40"))), (piece(45, 90, COLUMN_TOP, 46), Some(("after 41", "after 44")))],
              vec![(None, Some(("after 45", "after 60"))), (None, None)]]),
        ("150 rows header", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-flow0-header-150rows-2col.hwpx")), 2,
            vec![vec![(piece(1, 44, AFTER_FIVE, 44), Some(("before 1", "before 5"))), (None, Some(("end", "after 40")))],
              vec![(None, Some(("after 41", "after 60"))), (piece(1, 93, COLUMN_TOP, 50), None)],
              vec![(None, None), (piece(1, 142, COLUMN_TOP, 50), None)],
              vec![(None, None), (piece(1, 150, COLUMN_TOP, 9), None)]]),
        ("rows one column", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-flow0-table.hwpx")), 1,
            vec![vec![(piece(1, 44, AFTER_FIVE, 44), Some(("before 1", "before 5")))],
              vec![(piece(45, 90, COLUMN_TOP, 46), Some(("end", "after 3")))],
              vec![(None, Some(("after 4", "after 44")))],
              vec![(None, Some(("after 45", "after 60")))]]),
    ];
    for (name, document, count, pages) in cases {
        for (label, document) in with_reopened(document, name) {
            assert_hangul_split_columns(&document, &label, count, &pages);
        }
    }
}

/// The same flow-off split tables with text ("lead") typed into the anchor paragraph (Hangul
/// 2024, 12-17, the files above opened in a private Hangul with "lead" typed into the anchor and
/// saved): the pieces stand as without text, and the anchor's text line opens the next column
/// above "end" (so that column ends one line earlier, at "after 39"). With the anchor in the last
/// column the text line opens the first column of the next page, and the second piece stands in
/// that page's last column with "after 40".."after 43" below it.
#[test]
fn flow_off_split_table_with_anchor_text_lays_out_like_hangul() {
    let two: Vec<Vec<SplitColumn>> = vec![
        vec![(piece(1, 44, AFTER_FIVE, 44), Some(("before 1", "before 5"))), (None, Some(("lead", "after 39")))],
        vec![(None, Some(("after 40", "after 60"))), (piece(45, 90, COLUMN_TOP, 46), None)],
    ];
    let cases: Vec<(&str, Document, usize, Vec<Vec<SplitColumn>>)> = vec![
        ("2 columns lead", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-flow0-lead-2col.hwpx")), 2, two.clone()),
        ("2 columns lead hwp", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-flow0-lead-2col.hwp")), 2, two.clone()),
        ("3 columns lead", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-flow0-lead-3col.hwpx")), 3,
            vec![vec![(piece(1, 44, AFTER_FIVE, 44), Some(("before 1", "before 5"))), (None, Some(("lead", "after 39"))),
                (None, Some(("after 40", "after 60")))],
              vec![(None, None), (None, None), (piece(45, 90, COLUMN_TOP, 46), None)]]),
    ];
    for (name, document, count, pages) in cases {
        for (label, document) in with_reopened(document, name) {
            assert_hangul_split_columns(&document, &label, count, &pages);
            // "lead" opens its column at the body top, "end" one line below it.
            let layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
            let page = layout.pages.iter().find(|page| words(page).iter().any(|word| word.0 == "lead")).unwrap();
            let (body_top, _) = body_edges(&document);
            let found = words(page);
            let lead = found.iter().find(|word| word.0 == "lead").unwrap();
            let end = found.iter().find(|word| word.0 == "end").unwrap();
            assert!((lead.2 - body_top).abs() <= 2.0, "{label}: {lead:?}");
            assert!((end.2 - lead.2 - 1600.0 / 75.0).abs() <= 1.0 && (end.1 - lead.1).abs() < 1.0, "{label}: {lead:?} {end:?}");
        }
    }
    // Anchor in the last column: the first piece stays at the anchor on page 1, "lead" opens the
    // first column of page 2 down to "after 39", and the second piece stands at the top of that
    // page's last column. Hangul's stale line positions keep one line more ("after 44") below the
    // piece in the engine (left in the comparison doc), so the later lines are not checked.
    let last = hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-flow0-lead-2col-last.hwpx"));
    for (label, document) in with_reopened(last, "2 columns last lead") {
        let layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
        let summary = column_summary(&document);
        let (body_top, _) = body_edges(&document);
        assert_eq!(layout.pages[0].tables.len(), 1, "{label}: {summary:#?}");
        let page = &layout.pages[1];
        let found = words(page);
        let lead = found.iter().find(|word| word.0 == "lead").unwrap_or_else(|| panic!("{label}: {summary:#?}"));
        let last_line = found.iter().find(|word| word.0 == "after 39").unwrap_or_else(|| panic!("{label}: {summary:#?}"));
        assert!((lead.2 - body_top).abs() <= 2.0 && (last_line.1 - lead.1).abs() < 1.0, "{label}: {summary:#?}");
        let [table] = page.tables.as_slice() else { panic!("{label}: {summary:#?}") };
        assert!(table.x > lead.1 + 100.0 && (table.y - COLUMN_TOP).abs() <= 2.0, "{label}: {summary:#?}");
    }
}

/// A ten-line row at the end of a column (Hangul 2024, 12-17, row 40 of the 90-row table in two
/// columns): split at cells (셀 단위로 나눔) its first four lines stay in the first column and
/// the other six open the next column; split at rows (나눔) the row moves whole to the next
/// column, which ends at row 78. The pieces at the top of a column start below the top outer
/// margin, also in one column (60 rows with row 38 of ten lines, and 90 one-line rows).
#[test]
fn split_table_rows_at_a_column_end_go_like_hangul() {
    let tall = 15682.0 / 75.0;
    let cases: Vec<(&str, Document, usize, Vec<Vec<SplitColumn>>)> = vec![
        ("cells", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-tall-2col.hwpx")), 2,
            vec![vec![(Some((1, 40, AFTER_FIVE, AFTER_FIVE + 39.0 * ROW + 6082.0 / 75.0)), Some(("before 1", "before 5"))),
                (Some((41, 83, COLUMN_TOP, COLUMN_TOP + 9282.0 / 75.0 + 43.0 * ROW)), None)],
              vec![(piece(84, 90, COLUMN_TOP, 7), Some(("end", "after 34"))), (None, Some(("after 35", "after 60")))]]),
        ("rows", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-table-tall-2col.hwpx")), 2,
            vec![vec![(piece(1, 39, AFTER_FIVE, 39), Some(("before 1", "before 5"))),
                (Some((40, 78, COLUMN_TOP, COLUMN_TOP + tall + 38.0 * ROW)), None)],
              vec![(piece(79, 90, COLUMN_TOP, 12), Some(("end", "after 30"))), (None, Some(("after 31", "after 60")))]]),
        ("rows one column", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-table.hwpx")), 1,
            vec![vec![(piece(1, 44, AFTER_FIVE, 44), Some(("before 1", "before 5")))],
              vec![(piece(45, 90, COLUMN_TOP, 46), Some(("end", "after 3")))],
              vec![(None, Some(("after 4", "after 44")))],
              vec![(None, Some(("after 45", "after 60")))]]),
        ("rows one column tall", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-table-tall.hwpx")), 1,
            vec![vec![(piece(1, 37, AFTER_FIVE, 37), Some(("before 1", "before 5")))],
              vec![(Some((38, 60, COLUMN_TOP, COLUMN_TOP + tall + 22.0 * ROW)), Some(("end", "after 12")))],
              vec![(None, Some(("after 13", "after 53")))],
              vec![(None, Some(("after 54", "after 60")))]]),
    ];
    for (name, document, count, pages) in cases {
        for (label, document) in with_reopened(document, name) {
            assert_hangul_split_columns(&document, &label, count, &pages);
        }
    }
}

/// The unsplit cases left from 12-17 in two columns (Hangul 2024): two 90-row tables with
/// 쪽 영역 안으로 제한 on take the second column and the first column of the next page while
/// the two empty anchor lines and the text after them fill the first column to "after 33";
/// "after 34" goes on in the second column of the next page. With the limit off, anchor text
/// ("lead") of a 90-row table goes to the top of the second column and that column ends at
/// "after 39".
#[test]
fn unsplit_tables_left_from_12_17_lay_out_in_columns_like_hangul() {
    let row = 1282.0 / 75.0;
    let cases: Vec<(&str, Document, &[&[ColumnFrame]])> = vec![
        ("twin", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-twin-2col.hwpx")),
            &[&[(Some(("before 1", "after 33")), false), (None, true)],
              &[(None, true), (Some(("after 34", "after 60")), false)]]),
        ("lead", hangul(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-lead-2col.hwpx")),
            &[&[(Some(("before 1", "before 5")), true), (Some(("lead", "after 39")), false)],
              &[(Some(("after 40", "after 60")), false), (None, false)]]),
    ];
    for (name, document, pages) in cases {
        for (label, document) in with_reopened(document, name) {
            assert_hangul_multicolumn_unsplit(&document, &label, 2, 90, row, pages);
        }
    }
}

/// Prints each page's table pieces (rows and rectangles) and each column's first and last body
/// line for the files in `JUEONY_ZS_PROBE` (separated by `;`), and with `JUEONY_ZS_REOPEN` their
/// HWP and HWPX copies.
#[test]
#[ignore]
fn probe_tables_in_columns() {
    let Ok(files) = std::env::var("JUEONY_ZS_PROBE") else { return };
    for file in files.split(';').filter(|file| !file.is_empty()) {
        let document = open_document(&std::fs::read(file).unwrap()).unwrap();
        let mut all = vec![("opened".to_owned(), document)];
        if std::env::var("JUEONY_ZS_REOPEN").is_ok() {
            let copies = reopened(&all[0].1);
            all.extend(copies.into_iter().map(|(format, copy)| (format!("{format:?}"), copy)));
        }
        for (label, document) in &all {
            println!("== {file} {label}");
            for line in column_summary(document) {
                println!("{line}");
            }
        }
    }
}

/// Prints the stored line rows of the body paragraphs 3..10 and 40..48 and the page summary of the files in
/// `JUEONY_ZZN_SEGS`, of their HWP and HWPX copies, and after typing "x" into paragraph 7.
#[test]
#[ignore]
fn probe_stored_rows_after_tables() {
    let Ok(files) = std::env::var("JUEONY_ZZN_SEGS") else { return };
    let rows = |document: &Document| {
        let section = &document.inner.core.document().sections[0];
        for (index, paragraph) in section.paragraphs.iter().enumerate().filter(|(index, _)| (3..10).contains(index) || (40..48).contains(index)) {
            let segs: Vec<String> = paragraph.line_segs.iter()
                .map(|seg| format!("v{} h{} s{} t{:x}", seg.vertical_pos, seg.line_height, seg.line_spacing, seg.tag)).collect();
            println!("  para {index} {:?}: {segs:?}", paragraph.text);
        }
    };
    for file in files.split(';').filter(|file| !file.is_empty()) {
        let document = open_document(&std::fs::read(file).unwrap()).unwrap();
        let mut all = vec![("opened".to_owned(), document)];
        let copies = reopened(&all[0].1);
        all.extend(copies.into_iter().map(|(format, copy)| (format!("{format:?}"), copy)));
        let mut edited = open_document(&std::fs::read(file).unwrap()).unwrap();
        edited.apply(crate::DocumentEdit::ReplaceText {
            range: crate::TextRange { paragraph: crate::BodyParagraph { section: 0, paragraph: 7 }, bytes: 0..0 },
            replacement: "x",
        }).unwrap();
        all.push(("edited".to_owned(), edited));
        for (label, document) in &all {
            println!("== {file} {label}");
            rows(document);
            for line in column_summary(document) {
                println!("{line}");
            }
        }
    }
}

/// One line per page: each table piece as `x,y wxh rows first..last (count)` and each column's
/// first and last body line with its left and top.
fn column_summary(document: &Document) -> Vec<String> {
    let layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
    layout.pages.iter().map(|page| {
        let pieces: Vec<String> = page.tables.iter().map(|table| {
            let rows: Vec<u16> = page.table_cells.iter().filter(|cell| {
                cell.column == 0 && cell.bounds.x >= table.x - 1.0 && cell.bounds.x <= table.x + table.width
                    && cell.bounds.y >= table.y - 1.0 && cell.bounds.y <= table.y + table.height
            }).map(|cell| cell.row + 1).collect();
            format!("[{:.1},{:.1} {:.1}x{:.1} rows {:?}..{:?} ({})]", table.x, table.y, table.width, table.height,
                rows.iter().min(), rows.iter().max(), rows.len())
        }).collect();
        let lines: Vec<(String, f64, f64)> = words(page).into_iter()
            .filter(|word| ["before", "lead", "trail", "end", "after"].iter().any(|text| word.0.starts_with(text))).collect();
        let mut columns: Vec<Vec<&(String, f64, f64)>> = Vec::new();
        for line in &lines {
            match columns.iter_mut().find(|column| (column[0].1 - line.1).abs() < 50.0) {
                Some(column) => column.push(line),
                None => columns.push(vec![line]),
            }
        }
        let spans: Vec<String> = columns.iter().map(|column| {
            let (first, last) = (column[0], column[column.len() - 1]);
            format!("{}@{:.0},{:.1} .. {}@{:.1} ({})", first.0, first.1, first.2, last.0, last.2, column.len())
        }).collect();
        format!("page {}: tables {} | lines {}", page.index, pieces.join(" "), spans.join(" | "))
    }).collect()
}
