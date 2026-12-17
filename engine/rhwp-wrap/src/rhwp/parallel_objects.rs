//! Tables and footnotes in 평행 다단 laid out like Hangul 2024.
//!
//! Hangul 2024 (12-17, private COM instance): A4 sections of two parallel columns (gap 0) with
//! one-line 10 pt paragraphs `Line n`, 2-column tables of 4, 20, 50 or 80 rows (`TableCreate`,
//! cells `Cell n`), some 글자처럼 취급, some 나눔 없음, some with a caption under them
//! (`ShapeObjAttachCaption`), and footnotes of 1, 2 or 10 paragraphs (`InsertFootnote`), groups
//! closed by `BreakColumn`; saved as HWPX and drawn with `CreatePageImage` at 150 dpi.
//!
//! A table goes down its column like a line of text, and the row after it starts 1134 HWPUNIT
//! under the table's lower edge (with its outer margin), or under its caption. A table that does
//! not fit the rest of the column is split at a row and goes on at the top of the same column on
//! the next page (13 of 20 rows after 30 lines; with a caption 11 rows, and 9 more and the caption
//! on the next page); the next row starts under its last part. A 나눔 없음 table and a table
//! treated as a character move whole to the top of the same column on the next page; a table
//! treated as a character taller than the page is drawn past the page's lower edge and the next
//! row starts on the page after it. A row with a footnote ends its page: the next row starts at
//! the top of the next page, and a note split at the column end goes on under the same column of
//! the next page.
use crate::{
    new_document, open_document, BodyNoteKind, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, PageLength,
    TableAddress, TextPosition,
};
use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

/// What a page draws, at 96 dpi: `Line n` boxes (n, x, y), top-level tables (x, y, bottom),
/// caption lines (x, y) and footnote areas (x, y, note lines).
#[derive(Debug, Default)]
struct Drawn {
    lines: Vec<(u32, f64, f64)>,
    tables: Vec<(f64, f64, f64)>,
    captions: Vec<(f64, f64)>,
    notes: Vec<(f64, f64, usize)>,
}

fn text_of(node: &RenderNode, out: &mut String) {
    if let RenderNodeType::TextRun(run) = &node.node_type {
        out.push_str(run.display_or_text());
    }
    for child in &node.children {
        text_of(child, out);
    }
}

fn count_lines(node: &RenderNode) -> usize {
    if let RenderNodeType::TextLine(_) = &node.node_type {
        let mut text = String::new();
        text_of(node, &mut text);
        return usize::from(text.contains("Note"));
    }
    node.children.iter().map(count_lines).sum()
}

fn walk(node: &RenderNode, drawn: &mut Drawn) {
    match &node.node_type {
        RenderNodeType::Table(table) if table.cell_context.is_none() => {
            // The drawn rows: the cells' extent (a split part's node can be taller).
            let cells = node.children.iter().filter(|child| matches!(child.node_type, RenderNodeType::TableCell(_)));
            let top = cells.clone().map(|cell| cell.bbox.y).fold(f64::INFINITY, f64::min);
            let bottom = cells.map(|cell| cell.bbox.y + cell.bbox.height).fold(f64::NEG_INFINITY, f64::max);
            drawn.tables.push((node.bbox.x, top, bottom));
            // A caption is drawn inside the table's node.
            for child in &node.children {
                walk_captions(child, drawn);
            }
            return;
        }
        RenderNodeType::FootnoteArea => {
            drawn.notes.push((node.bbox.x, separator_y(node).unwrap_or(node.bbox.y), count_lines(node)));
            return;
        }
        RenderNodeType::TextLine(_) => {
            let mut text = String::new();
            text_of(node, &mut text);
            if text.contains("Caption") || text.trim_start().starts_with("표 ") {
                drawn.captions.push((node.bbox.x, node.bbox.y));
            } else if let Some(number) = text.trim().strip_prefix("Line").and_then(|rest| {
                rest.split(|ch: char| !ch.is_ascii_digit()).find(|word| !word.is_empty()).and_then(|word| word.parse().ok())
            }) {
                drawn.lines.push((number, node.bbox.x, node.bbox.y));
            }
            return;
        }
        _ => {}
    }
    for child in &node.children {
        walk(child, drawn);
    }
}

fn walk_captions(node: &RenderNode, drawn: &mut Drawn) {
    if matches!(node.node_type, RenderNodeType::TableCell(_)) {
        return;
    }
    if let RenderNodeType::TextLine(_) = &node.node_type {
        let mut text = String::new();
        text_of(node, &mut text);
        if text.contains("Caption") || text.trim_start().starts_with("표 ") {
            drawn.captions.push((node.bbox.x, node.bbox.y));
        }
        return;
    }
    for child in &node.children {
        walk_captions(child, drawn);
    }
}

fn pages(document: &crate::Document) -> Vec<Drawn> {
    (0..document.inner.core.page_count()).map(|page| {
        let tree = document.inner.core.build_page_render_tree(page).unwrap();
        let mut drawn = Drawn::default();
        walk(&tree.root, &mut drawn);
        drawn.lines.sort_by_key(|line| line.0);
        drawn
    }).collect()
}

/// Hangul's 150 dpi page image: `Line 1`'s glyphs start at 209, its line box at 206.67 (35 mm).
const LINE_INK: f64 = 209.0;
const LINE_TOP: f64 = 9921.0 * 150.0 / 7200.0;
/// The column width of the A4 body (150 mm) in two columns without a gap, at 96 dpi.
const COLUMN: f64 = 21260.0 * 96.0 / 7200.0;
const TOLERANCE: f64 = 1.5;

/// One of Hangul's documents: groups as in the measuring script (`3#T4/5/2`: three lines, a new
/// paragraph, a 4-row table, a column break, five lines, a column break, two lines). `T` a table
/// treated as a character, `F` a table that is not, `K` an `F` table with a caption, `C` a `T`
/// table with a caption, `U`/`V` the `T`/`F` table with 나눔 없음, `N` a footnote of so many
/// paragraphs on the line before.
struct Case {
    file: &'static [u8],
    what: &'static str,
    spec: &'static str,
    /// (n, page, column, glyph top in Hangul's image).
    lines: Vec<(u32, usize, u8, f64)>,
    /// (page, column, top border, bottom border) of each drawn part of a table.
    tables: &'static [(usize, u8, f64, f64)],
    /// (page, column, glyph top) of a caption line.
    captions: &'static [(usize, u8, f64)],
    /// (page, column, separator line, note lines) of each footnote area.
    notes: &'static [(usize, u8, f64, usize)],
}

fn hangul_y(first: f64, image: f64) -> f64 {
    first + (image - LINE_INK) * 96.0 / 150.0
}

fn hangul_box_y(first: f64, image: f64) -> f64 {
    first + (image - LINE_TOP) * 96.0 / 150.0
}

/// Checks `document` against Hangul's places in `case`.
fn assert_case(document: &crate::Document, case: &Case, what: &str) {
    let drawn = pages(document);
    let (_, left, first) = drawn[0].lines.iter().find(|line| line.0 == 1).copied()
        .unwrap_or_else(|| panic!("{what}: no Line 1 in {drawn:?}"));
    let column_x = |column: u8| left + f64::from(column) * COLUMN;
    let column_of = |x: f64| u8::from(x >= left + COLUMN - 4.0);
    for &(number, page, column, ink) in &case.lines {
        let found = drawn.iter().position(|page| page.lines.iter().any(|line| line.0 == number));
        assert_eq!(found, Some(page), "{what}: the page of Line {number}: {drawn:?}");
        let (_, x, y) = drawn[page].lines.iter().find(|line| line.0 == number).copied().unwrap();
        let want = hangul_y(first, ink);
        assert!((x - column_x(column)).abs() < TOLERANCE, "{what}: Line {number} at x {x:.2}, column {column}: {drawn:?}");
        assert!((y - want).abs() < TOLERANCE, "{what}: Line {number} at y {y:.2}, Hangul {want:.2}: {drawn:?}");
    }
    let tables: Vec<(usize, u8, f64, f64)> = drawn.iter().enumerate()
        .flat_map(|(page, drawn)| drawn.tables.iter().map(move |&(x, top, bottom)| (page, x, top, bottom)))
        .map(|(page, x, top, bottom)| (page, column_of(x), top, bottom))
        .collect();
    assert_eq!(tables.len(), case.tables.len(), "{what}: table parts {tables:?}");
    for (&(page, column, top, bottom), &(hangul_page, hangul_column, hangul_top, hangul_bottom)) in tables.iter().zip(case.tables) {
        let (want_top, want_bottom) = (hangul_box_y(first, hangul_top), hangul_box_y(first, hangul_bottom));
        assert_eq!((page, column), (hangul_page, hangul_column), "{what}: table parts {tables:?}");
        assert!((top - want_top).abs() < TOLERANCE && (bottom - want_bottom).abs() < TOLERANCE,
            "{what}: table part on page {page} from {top:.2} to {bottom:.2}, Hangul {want_top:.2} to {want_bottom:.2}: {tables:?}");
    }
    let captions: Vec<(usize, u8, f64)> = drawn.iter().enumerate()
        .flat_map(|(page, drawn)| drawn.captions.iter().map(move |&(x, y)| (page, x, y)))
        .map(|(page, x, y)| (page, column_of(x), y))
        .collect();
    assert_eq!(captions.len(), case.captions.len(), "{what}: captions {captions:?}");
    for (&(page, column, y), &(hangul_page, hangul_column, ink)) in captions.iter().zip(case.captions) {
        let want = hangul_y(first, ink);
        assert_eq!((page, column), (hangul_page, hangul_column), "{what}: captions {captions:?}");
        assert!((y - want).abs() < TOLERANCE, "{what}: caption at {y:.2}, Hangul {want:.2}");
    }
    let notes: Vec<(usize, u8, f64, usize)> = drawn.iter().enumerate()
        .flat_map(|(page, drawn)| drawn.notes.iter().map(move |&(x, y, lines)| (page, x, y, lines)))
        .filter(|note| note.3 > 0)
        .map(|(page, x, y, lines)| (page, column_of(x), y, lines))
        .collect();
    assert_eq!(notes.len(), case.notes.len(), "{what}: notes {notes:?}");
    for (&(page, column, y, lines), &(hangul_page, hangul_column, separator, hangul_lines)) in notes.iter().zip(case.notes) {
        let want = hangul_box_y(first, separator);
        assert_eq!((page, column, lines), (hangul_page, hangul_column, hangul_lines), "{what}: notes {notes:?}");
        assert!((y - want).abs() < 2.0, "{what}: note area on page {page} at {y:.2}, Hangul's separator {want:.2}: {notes:?}");
    }
}

/// The tokens of a spec: (kind, count, separator).
fn tokens(spec: &str) -> Vec<(Option<char>, usize, Option<char>)> {
    let mut found = Vec::new();
    let mut chars = spec.chars().peekable();
    while chars.peek().is_some() {
        let kind = chars.next_if(|ch| ch.is_ascii_alphabetic());
        let mut count = 0;
        while let Some(digit) = chars.next_if(char::is_ascii_digit) {
            count = count * 10 + digit.to_digit(10).unwrap() as usize;
        }
        let separator = chars.next_if(|ch| matches!(ch, '/' | '#' | '!'));
        found.push((kind, count, separator));
    }
    found
}

/// The same document made in Jueony: 평행 단 of two columns, each line typed and closed with
/// Enter, 표 만들기 in an empty paragraph (then 글자처럼 취급, 나눔 없음 or 캡션 넣기 as Hangul's
/// table had), 각주 at the end of its line, and Ctrl+Shift+Enter after each group.
fn made(spec: &str) -> crate::Document {
    made_in(spec, 2, 0)
}

/// [`made`] in two columns of `kind` (0 신문, 2 평행) `gap` HWPUNIT apart.
fn made_in(spec: &str, kind: u8, gap: u32) -> crate::Document {
    let mut document = new_document(NewDocument::default()).unwrap();
    assert_eq!(document.set_section_columns(0, 2, PageLength(gap)), Ok(true));
    if kind != 0 {
        assert_eq!(document.set_section_column_kind(0, kind), Ok(true));
    }
    let mut paragraph = 0;
    let mut number = 0;
    let mut notes: Vec<(usize, usize, usize)> = Vec::new();
    let mut after_table = false;
    let paragraph_text = |document: &crate::Document, paragraph: usize| {
        document.inner.core.document().sections[0].paragraphs[paragraph].text.clone()
    };
    let list = tokens(spec);
    for &(kind, count, separator) in &list {
        match kind {
            None => {
                for line in 1..=count {
                    number += 1;
                    let text = format!("Line {number}");
                    document.inner.core.insert_text_native(0, paragraph, 0, &text).unwrap();
                    if line < count {
                        document.inner.core.split_paragraph_native(0, paragraph, text.chars().count(), None).unwrap();
                        paragraph += 1;
                    }
                }
            }
            Some('N') => {
                let text = paragraph_text(&document, paragraph);
                notes.push((paragraph, text.len(), count));
            }
            Some(table) => {
                let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph }, byte: 0 };
                document.apply(DocumentEdit::InsertTable { at, rows: u16::try_from(count).unwrap(), columns: 2 })
                    .unwrap_or_else(|error| panic!("{spec}: table: {error:?}"));
                let control = document.inner.core.document().sections[0].paragraphs[paragraph].controls.iter()
                    .position(|control| matches!(control, ::rhwp::model::control::Control::Table(_))).unwrap();
                let address = TableAddress { anchor: BodyParagraph { section: 0, paragraph }, control };
                // 표/셀 속성: 글자처럼 취급 and 쪽 경계에서 나눔 없음, as on Hangul's table.
                if matches!(table, 'T' | 'C' | 'U') {
                    let placement = crate::TablePlacementState { treat_as_char: true, wrap: 1 };
                    assert_eq!(document.set_table_placement(address, placement), Ok(true), "{spec}: 글자처럼 취급");
                }
                if matches!(table, 'U' | 'V') {
                    document.set_table_page_break(address, crate::TablePageBreak::None)
                        .unwrap_or_else(|error| panic!("{spec}: 나눔 없음: {error:?}"));
                }
                if matches!(table, 'C' | 'K') {
                    document.create_table_caption(address, "Caption").unwrap_or_else(|error| panic!("{spec}: caption: {error:?}"));
                }
                // 표 만들기 leaves an empty paragraph under the table, where typing goes on.
                paragraph += 1;
                after_table = true;
            }
        }
        let Some(separator) = separator else { continue };
        if std::mem::take(&mut after_table) && separator == '/' {
            // Ctrl+Shift+Enter at the start of that empty paragraph marks it, as in Hangul.
            let start = TextPosition { paragraph: BodyParagraph { section: 0, paragraph }, byte: 0 };
            document.insert_column_break(start).unwrap_or_else(|error| panic!("{spec}: column break after a table: {error:?}"));
            continue;
        }
        let text = paragraph_text(&document, paragraph);
        let end = TextPosition { paragraph: BodyParagraph { section: 0, paragraph }, byte: text.len() };
        match separator {
            '/' => {
                document.insert_column_break(end).unwrap_or_else(|error| panic!("{spec}: column break after paragraph {paragraph}: {error:?}"));
            }
            '!' => {
                document.insert_page_break(end).unwrap_or_else(|error| panic!("{spec}: page break: {error:?}"));
            }
            _ => {
                document.inner.core.split_paragraph_native(0, paragraph, text.chars().count(), None).unwrap();
            }
        }
        paragraph += 1;
    }
    for (paragraph, byte, lines) in notes {
        let address = document.add_body_note(TextPosition { paragraph: BodyParagraph { section: 0, paragraph }, byte }, BodyNoteKind::Footnote)
            .unwrap_or_else(|error| panic!("{spec}: footnote on paragraph {paragraph}: {error:?}"));
        let core = &mut document.inner.core;
        let control = address.control;
        let note_number = 1;
        let texts: Vec<String> = (1..=lines).map(|line| format!("Note {note_number}-{line}")).collect();
        for (index, text) in texts.iter().enumerate() {
            let start = if index == 0 { 2 } else { 0 };
            if index > 0 {
                let previous = texts[index - 1].chars().count() + if index == 1 { 2 } else { 0 };
                core.split_paragraph_in_footnote_native(0, paragraph, control, index - 1, previous, None).unwrap();
            }
            core.insert_text_in_footnote_native(0, paragraph, control, index, start, text).unwrap();
        }
    }
    document
}

fn dump(text: &mut String, name: &str, document: &crate::Document) {
    use std::fmt::Write as _;
    writeln!(text, "== {name}").unwrap();
    for (index, page) in pages(document).iter().enumerate() {
        let lines: Vec<String> = page.lines.iter().map(|(n, x, y)| format!("{n}@{x:.0},{y:.1}")).collect();
        writeln!(text, "  page {index}: {}", lines.join(" ")).unwrap();
        writeln!(text, "    tables {:?} captions {:?} notes {:?}", page.tables, page.captions, page.notes).unwrap();
    }
    let paragraphs: Vec<String> = document.inner.core.document().sections[0].paragraphs.iter()
        .map(|paragraph| format!("{:?}:{:?}:{}:{}", paragraph.column_type, paragraph.text, paragraph.controls.len(), paragraph.line_segs.iter().map(|seg| format!("{}/{}/{}", seg.vertical_pos, seg.line_height, seg.line_spacing)).collect::<Vec<_>>().join(";")))
        .collect();
    writeln!(text, "  paragraphs {}", paragraphs.join(" | ")).unwrap();
}

/// Writes the drawn places of Hangul's files and the Jueony-made documents to the file named by
/// `JUEONY_ZZL_PROBE_OUT`; does nothing without it.
#[test]
fn probe_parallel_objects() {
    let Ok(out) = std::env::var("JUEONY_ZZL_PROBE_OUT") else { return };
    let mut text = String::new();
    for case in cases() {
        dump(&mut text, &format!("Hangul's {}", case.what), &open_document(case.file).unwrap());
        let _ = std::fs::write(&out, &text);
        match std::panic::catch_unwind(|| made(case.spec)) {
            Ok(document) => dump(&mut text, &format!("made {}", case.what), &document),
            Err(_) => text.push_str(&format!("== made {}: failed\n", case.what)),
        }
        let _ = std::fs::write(&out, &text);
    }
    std::fs::write(out, text).unwrap();
}


/// The places of lines `first..=last` in one column, a line (1600 HWPUNIT) apart from `top`.
fn run(first: u32, last: u32, page: usize, column: u8, top: f64) -> Vec<(u32, usize, u8, f64)> {
    (first..=last).map(|number| (number, page, column, top + f64::from(number - first) * 1600.0 * 150.0 / 7200.0)).collect()
}

fn cases() -> Vec<Case> {
    let fixture = |name: &str| -> &'static [u8] {
        match name {
            "table" => include_bytes!("../../tests/fixtures/hangul-parallel-table.hwpx"),
            "table-right" => include_bytes!("../../tests/fixtures/hangul-parallel-table-right.hwpx"),
            "table-split" => include_bytes!("../../tests/fixtures/hangul-parallel-table-split.hwpx"),
            "table-split-right" => include_bytes!("../../tests/fixtures/hangul-parallel-table-split-right.hwpx"),
            "table-over-page" => include_bytes!("../../tests/fixtures/hangul-parallel-table-over-page.hwpx"),
            "table-unsplit" => include_bytes!("../../tests/fixtures/hangul-parallel-table-unsplit.hwpx"),
            "table-caption" => include_bytes!("../../tests/fixtures/hangul-parallel-table-caption.hwpx"),
            "table-caption-split" => include_bytes!("../../tests/fixtures/hangul-parallel-table-caption-split.hwpx"),
            "table-caption-split-25" => include_bytes!("../../tests/fixtures/hangul-parallel-table-caption-split-25.hwpx"),
            "table-caption-split-34" => include_bytes!("../../tests/fixtures/hangul-parallel-table-caption-split-34.hwpx"),
            "table-char" => include_bytes!("../../tests/fixtures/hangul-parallel-table-char.hwpx"),
            "table-char-moved" => include_bytes!("../../tests/fixtures/hangul-parallel-table-char-moved.hwpx"),
            "table-char-long" => include_bytes!("../../tests/fixtures/hangul-parallel-table-char-long.hwpx"),
            "table-char-tall" => include_bytes!("../../tests/fixtures/hangul-parallel-table-char-tall.hwpx"),
            "table-char-caption" => include_bytes!("../../tests/fixtures/hangul-parallel-table-char-caption.hwpx"),
            "table-char-caption-moved" => include_bytes!("../../tests/fixtures/hangul-parallel-table-char-caption-moved.hwpx"),
            "note" => include_bytes!("../../tests/fixtures/hangul-parallel-note.hwpx"),
            "note-each" => include_bytes!("../../tests/fixtures/hangul-parallel-note-each.hwpx"),
            "note-split" => include_bytes!("../../tests/fixtures/hangul-parallel-note-split.hwpx"),
            "note-split-right" => include_bytes!("../../tests/fixtures/hangul-parallel-note-split-right.hwpx"),
            "note-table" => include_bytes!("../../tests/fixtures/hangul-parallel-note-table.hwpx"),
            _ => unreachable!(),
        }
    };
    let rows = |last_left: u32, right: (u32, u32), next: (u32, usize, f64)| {
        [run(1, last_left, 0, 0, 209.0), run(right.0, right.1, 0, 1, 209.0), run(next.0, next.0 + 1, next.1, 0, next.2)].concat()
    };
    vec![
        Case { file: fixture("table"), what: "a table", spec: "3#F4/5/2", lines: rows(3, (4, 8), (9, 0, 452.0)),
            tables: &[(0, 0, 313.0, 419.0)], captions: &[], notes: &[] },
        Case { file: fixture("table-right"), what: "a table in the right column", spec: "3/2#F4/2",
            lines: [run(1, 3, 0, 0, 209.0), run(4, 5, 0, 1, 209.0), run(6, 7, 0, 0, 418.0)].concat(),
            tables: &[(0, 1, 279.0, 386.0)], captions: &[], notes: &[] },
        Case { file: fixture("table-split"), what: "a table split over pages", spec: "30#F20/5/2", lines: rows(30, (31, 35), (36, 1, 432.0)),
            tables: &[(0, 0, 1213.0, 1560.0), (1, 0, 213.0, 400.0)], captions: &[], notes: &[] },
        Case { file: fixture("table-split-right"), what: "a table split over pages in the right column", spec: "3/30#F20/2",
            lines: [run(1, 3, 0, 0, 209.0), run(4, 33, 0, 1, 209.0), run(34, 35, 1, 0, 432.0)].concat(),
            tables: &[(0, 1, 1213.0, 1560.0), (1, 1, 213.0, 400.0)], captions: &[], notes: &[] },
        Case { file: fixture("table-over-page"), what: "a table longer than the rest of the page", spec: "3#F80/5/2", lines: rows(3, (4, 8), (9, 1, 1126.0)),
            tables: &[(0, 0, 313.0, 1568.0), (1, 0, 213.0, 1094.0)], captions: &[], notes: &[] },
        Case { file: fixture("table-unsplit"), what: "a table that does not split", spec: "30#V20/5/2", lines: rows(30, (31, 35), (36, 1, 779.0)),
            tables: &[(1, 0, 213.0, 747.0)], captions: &[], notes: &[] },
        Case { file: fixture("table-caption"), what: "a table with a caption", spec: "3#K4/5/2", lines: rows(3, (4, 8), (9, 0, 490.0)),
            tables: &[(0, 0, 313.0, 419.0)], captions: &[(0, 0, 440.0)], notes: &[] },
        Case { file: fixture("table-caption-split"), what: "a split table with a caption", spec: "30#K20/5/2", lines: rows(30, (31, 35), (36, 1, 524.0)),
            tables: &[(0, 0, 1213.0, 1506.0), (1, 0, 213.0, 453.0)], captions: &[(1, 0, 473.0)], notes: &[] },
        // 12-17 (batch 21): the caption's room stays free under the first part wherever the
        // table starts (25 lines: 18 rows and 2, without a caption 19 and 1; 34 lines: 6 and 14).
        Case { file: fixture("table-caption-split-25"), what: "a split table with a caption after 25 lines", spec: "25#K20/5/2",
            lines: rows(25, (26, 30), (31, 1, 337.0)),
            tables: &[(0, 0, 1046.0, 1527.0), (1, 0, 213.0, 266.0)], captions: &[(1, 0, 286.0)], notes: &[] },
        Case { file: fixture("table-caption-split-34"), what: "a split table with a caption after 34 lines", spec: "34#K20/5/2",
            lines: rows(34, (35, 39), (40, 1, 657.0)),
            tables: &[(0, 0, 1346.0, 1506.0), (1, 0, 213.0, 586.0)], captions: &[(1, 0, 607.0)], notes: &[] },
        Case { file: fixture("table-char"), what: "a table as a character", spec: "3#T4/5/2", lines: rows(3, (4, 8), (9, 0, 452.0)),
            tables: &[(0, 0, 313.0, 419.0)], captions: &[], notes: &[] },
        Case { file: fixture("table-char-moved"), what: "a table as a character past the page", spec: "30#T20/5/2", lines: rows(30, (31, 35), (36, 1, 779.0)),
            tables: &[(1, 0, 213.0, 747.0)], captions: &[], notes: &[] },
        Case { file: fixture("table-char-long"), what: "a long table as a character", spec: "3#T50/5/2", lines: rows(3, (4, 8), (9, 2, 209.0)),
            tables: &[(1, 0, 213.0, 1548.0)], captions: &[], notes: &[] },
        Case { file: fixture("table-char-tall"), what: "a table as a character taller than a page", spec: "3#T80/5/2", lines: rows(3, (4, 8), (9, 2, 209.0)),
            tables: &[(1, 0, 213.0, 2349.0)], captions: &[], notes: &[] },
        Case { file: fixture("table-char-caption"), what: "a table as a character with a caption", spec: "3#C4/5/2", lines: rows(3, (4, 8), (9, 0, 490.0)),
            tables: &[(0, 0, 313.0, 419.0)], captions: &[(0, 0, 440.0)], notes: &[] },
        Case { file: fixture("table-char-caption-moved"), what: "a table as a character with a caption past the page", spec: "30#C20/5/2",
            lines: rows(30, (31, 35), (36, 1, 818.0)), tables: &[(1, 0, 213.0, 747.0)], captions: &[(1, 0, 767.0)], notes: &[] },
        Case { file: fixture("note"), what: "a two-line footnote", spec: "3N2#2/5/2", lines: rows(5, (6, 10), (11, 1, 209.0)),
            tables: &[], captions: &[], notes: &[(0, 0, 1522.0, 2)] },
        Case { file: fixture("note-each"), what: "a footnote in each column", spec: "3N1/5N1/2N1", lines: rows(3, (4, 8), (9, 1, 209.0)),
            tables: &[], captions: &[], notes: &[(0, 0, 1546.0, 1), (0, 1, 1546.0, 1), (1, 0, 1546.0, 1)] },
        Case { file: fixture("note-split"), what: "a footnote split at the column end", spec: "38N10/5/2",
            lines: [run(1, 38, 0, 0, 209.0), run(39, 43, 0, 1, 209.0), run(44, 45, 2, 0, 209.0)].concat(),
            tables: &[], captions: &[], notes: &[(0, 0, 1497.0, 3), (1, 0, 1400.0, 7)] },
        Case { file: fixture("note-split-right"), what: "a footnote split at the right column's end", spec: "3/38N10/2",
            lines: [run(1, 3, 0, 0, 209.0), run(4, 41, 0, 1, 209.0), run(42, 43, 2, 0, 209.0)].concat(),
            tables: &[], captions: &[], notes: &[(0, 1, 1497.0, 3), (1, 1, 1400.0, 7)] },
        Case { file: fixture("note-table"), what: "a footnote and a table", spec: "3N1#F4/5/2", lines: rows(3, (4, 8), (9, 1, 209.0)),
            tables: &[(0, 0, 313.0, 419.0)], captions: &[], notes: &[(0, 0, 1546.0, 1)] },
    ]
}

/// Hangul's files drawn otherwise than Hangul (the comparison doc's 남은 차이): none since engine
/// patch `-zzzf` (12-17), which keeps a bottom caption's room under a split table's first part
/// and the lower outer margin of a 나눔 없음 table moved to the next page.
const HANGUL_FILES_DIFFER: [&str; 0] = [];
/// Still otherwise in the same documents made in Jueony: none since engine patch `-zzzr` (12-17),
/// which stands the caption of a table treated as a character on its line, as Hangul does (the
/// 4-row table's line 5694, with a caption 7544).
const MADE_DIFFER: [&str; 0] = [];

/// Hangul's own files are drawn where Hangul draws them, also after Jueony saves them again.
#[test]
fn hanguls_parallel_tables_and_notes_lay_out_like_hangul() {
    let mut failures = Vec::new();
    for case in cases().into_iter().filter(|case| !HANGUL_FILES_DIFFER.contains(&case.what)) {
        let document = open_document(case.file).unwrap();
        assert_eq!(document.section_column_kind(0), Ok(2), "Hangul's {}", case.what);
        let mut check = |document: &crate::Document, what: String| {
            if let Err(error) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| assert_case(document, &case, &what))) {
                failures.push(error.downcast_ref::<String>().cloned().unwrap_or(what));
            }
        };
        check(&document, format!("Hangul's {}", case.what));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            check(&reopened, format!("Hangul's {} saved as {format:?}", case.what));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The same documents made in Jueony (no stored line positions) lay out as in Hangul, also
/// after saving and reopening.
#[test]
fn parallel_tables_and_notes_made_in_jueony_lay_out_like_hangul() {
    let mut failures = Vec::new();
    let differ = |what: &str| HANGUL_FILES_DIFFER.contains(&what) || MADE_DIFFER.contains(&what);
    for case in cases().into_iter().filter(|case| !differ(case.what)) {
        let document = made(case.spec);
        let mut check = |document: &crate::Document, what: String| {
            if let Err(error) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| assert_case(document, &case, &what))) {
                failures.push(error.downcast_ref::<String>().cloned().unwrap_or(what));
            }
        };
        check(&document, format!("Jueony's {}", case.what));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            check(&reopened, format!("Jueony's {} saved as {format:?}", case.what));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The note separator's y in a footnote area.
fn separator_y(node: &RenderNode) -> Option<f64> {
    if let RenderNodeType::Line(_) = &node.node_type {
        return Some(node.bbox.y);
    }
    node.children.iter().find_map(separator_y)
}

/// Hangul counts line positions from 0 again in each parallel column (12-17: the right column's
/// first line is stored at 0). A document made in Jueony stores them so too, so a table at the
/// right column's end splits there as in Hangul (13 rows, then 7 at the top of the same column on
/// the next page) instead of moving whole. Since engine patch `-zzzr` the row
/// after it starts from 0 too, as in Hangul's files (the new row's first line is stored at 0).
#[test]
fn jueony_restarts_line_positions_in_each_parallel_column_like_hangul() {
    let document = made("3/30#F20/2");
    let first_vpos = |document: &crate::Document, text: &str| {
        document.inner.core.document().sections[0].paragraphs.iter()
            .find(|paragraph| paragraph.text == text).and_then(|paragraph| paragraph.line_segs.first())
            .map(|seg| seg.vertical_pos)
    };
    let hwp = open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
    let hwpx = open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
    for (label, document) in [("made", &document), ("hwp", &hwp)] {
        assert_eq!(first_vpos(document, "Line 3"), Some(3200), "{label}");
        assert_eq!(first_vpos(document, "Line 4"), Some(0), "{label}: the right column");
        assert_eq!(first_vpos(document, "Line 5"), Some(1600), "{label}");
        assert_eq!(first_vpos(document, "Line 34"), Some(0), "{label}: the new row");
        assert_eq!(first_vpos(document, "Line 35"), Some(1600), "{label}");
    }
    // Hangul's own file stores the new row so too.
    let hangul = open_document(include_bytes!("../../tests/fixtures/hangul-parallel-table-split-right.hwpx")).unwrap();
    assert_eq!(first_vpos(&hangul, "Line 34"), Some(0), "Hangul's new row");
    // Rows after rows: each starts from 0, and they lay out as before.
    let rows = made("2/2/3/1/2/2");
    for text in ["Line 3", "Line 5", "Line 8", "Line 9", "Line 11"] {
        assert_eq!(first_vpos(&rows, text), Some(0), "{text}");
    }
    let drawn = pages(&rows);
    let y = |number: u32| drawn[0].lines.iter().find(|line| line.0 == number).map(|line| line.2).unwrap();
    // Each row starts 1134 under the lowest line of the row before it (two rows of 3 and 2 lines).
    let line = 1600.0 * 96.0 / 7200.0;
    let gap = 1134.0 * 96.0 / 7200.0;
    let box_height = 1000.0 * 96.0 / 7200.0;
    assert!((y(5) - (y(1) + line + box_height + gap)).abs() < TOLERANCE, "{drawn:?}");
    assert!((y(9) - (y(5) + 2.0 * line + box_height + gap)).abs() < TOLERANCE, "{drawn:?}");
    for (label, document) in [("made", &document), ("hwp", &hwp), ("hwpx", &hwpx)] {
        let parts: Vec<usize> = pages(document).iter().map(|page| page.tables.len()).collect();
        assert_eq!(parts[..2], [1, 1], "{label}: the table splits over two pages");
    }
}

/// The stored height of the first top-level table of section 0.
fn stored_table_height(document: &crate::Document) -> u32 {
    document.inner.core.document().sections[0].paragraphs.iter().flat_map(|paragraph| &paragraph.controls)
        .find_map(|control| match control {
            ::rhwp::model::control::Control::Table(table) => Some(table.common.height),
            _ => None,
        })
        .expect("a table")
}

/// 표 만들기 in columns stores the height of the table's first part, as Hangul 2024 does
/// (12-17, private COM instance: a 20-row `TableCreate` after 30 lines in two 신문 columns 2268
/// apart or two 평행 columns stores 16666, the 13 rows in the first column; before, Jueony stored
/// all 20 rows). The made documents lay out as Hangul's, also after saving.
#[test]
fn table_creation_in_columns_stores_the_first_part_like_hangul() {
    let hanguls = [
        (0u8, 2268u32, "30#F20#2", &include_bytes!("../../tests/fixtures/hangul-newspaper-table-split.hwpx")[..]),
        (2, 0, "30#F20/5/2", &include_bytes!("../../tests/fixtures/hangul-parallel-table-split.hwpx")[..]),
        (2, 0, "3/30#F20/2", &include_bytes!("../../tests/fixtures/hangul-parallel-table-split-right.hwpx")[..]),
    ];
    for (kind, gap, spec, file) in hanguls {
        let hangul = open_document(file).unwrap();
        assert_eq!(stored_table_height(&hangul), 16_666, "Hangul's {spec}");
        let made = made_in(spec, kind, gap);
        let parts = |document: &crate::Document| -> Vec<(usize, f64, f64, f64)> {
            pages(document).iter().enumerate()
                .flat_map(|(page, drawn)| drawn.tables.iter().map(move |&(x, top, bottom)| (page, x, top, bottom)))
                .collect()
        };
        let want = parts(&hangul);
        assert_eq!(want.len(), 2, "Hangul's {spec}: {want:?}");
        let hwp = open_document(&made.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        let hwpx = open_document(&made.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        for (label, document) in [("made", &made), ("hwp", &hwp), ("hwpx", &hwpx)] {
            assert_eq!(stored_table_height(document), 16_666, "{spec} {label}");
            let got = parts(document);
            assert_eq!(got.len(), want.len(), "{spec} {label}: {got:?} vs {want:?}");
            for (got, want) in got.iter().zip(&want) {
                assert_eq!(got.0, want.0, "{spec} {label}: {got:?} vs {want:?}");
                assert!((got.1 - want.1).abs() < TOLERANCE && (got.2 - want.2).abs() < TOLERANCE && (got.3 - want.3).abs() < TOLERANCE,
                    "{spec} {label}: {got:?} vs {want:?}");
            }
        }
    }
}

/// 표 만들기 with chosen row heights over columns stores the first part's height, as Hangul 2024
/// does (12-18, private COM instance: `TableCreate` with `RowHeight` items of 2000, cells 2282
/// tall; 20 rows after 30 lines in two 신문 columns 2268 apart or two 평행 columns → 15974, the 7
/// rows in the first column; 30 rows after 5 lines in 신문 columns → 57050, 25 rows). Before,
/// Jueony stored all the rows (45640, 68460).
#[test]
fn table_creation_with_row_heights_in_columns_stores_the_first_part_like_hangul() {
    for (kind, gap, lines, rows, stored) in [(0u8, 2268u32, 30usize, 20u16, 15_974u32), (2, 0, 30, 20, 15_974), (0, 2268, 5, 30, 57_050)] {
        let mut document = made_in(&format!("{lines}#"), kind, gap);
        let anchor = BodyParagraph { section: 0, paragraph: lines };
        let width = PageLength(document.table_column_width_at(anchor).unwrap().0 - 566);
        let layout = crate::TableCreationLayout { height: Some(PageLength(u32::from(rows) * 2282)), ..crate::TableCreationLayout::default() };
        let made = document.insert_table_with_layout(TextPosition { paragraph: anchor, byte: 0 }, rows, 2, width, layout)
            .unwrap_or_else(|error| panic!("kind {kind}: {error:?}"));
        let label = format!("kind {kind}, {rows} rows after {lines} lines");
        let check = |document: &crate::Document, label: &str| {
            assert_eq!(stored_table_height(document), stored, "{label}");
            let table = super::body_table(&document.inner.core, made.table).unwrap();
            assert!(table.cells.iter().all(|cell| cell.height == 2282), "{label}");
            let parts: usize = pages(document).iter().map(|page| page.tables.len()).sum();
            assert_eq!(parts, 2, "{label}: the table goes on in a second part");
        };
        check(&document, &label);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            check(&open_document(&document.encode(format).unwrap()).unwrap(), &format!("{label} {format:?}"));
        }
    }
}

/// The stored position of the first line of the paragraph with `text` in section 0.
fn first_line_vpos(document: &crate::Document, text: &str) -> Option<i32> {
    document.inner.core.document().sections[0].paragraphs.iter()
        .find(|paragraph| paragraph.text == text).and_then(|paragraph| paragraph.line_segs.first())
        .map(|seg| seg.vertical_pos)
}

/// Lines typed in one column and two columns set afterwards (Hangul 2024, 12-18, private COM
/// instance: 30 lines and an empty paragraph, then `MultiColumn` 신문 2 단 2268 apart or 평행 2 단,
/// then a 20-row `TableCreate`): Hangul stores the lines 1600 apart as when the columns come
/// first, splits the table 13 + 7 and stores 16666. Before, setting the columns laid every paragraph out again at line position 0
/// and the 신문 table went whole to the right column (25640).
#[test]
fn lines_typed_before_the_columns_split_a_table_like_hangul() {
    for (kind, gap) in [(0u8, 2268u32), (2, 0)] {
        let mut document = new_document(NewDocument::default()).unwrap();
        for number in 1..=30 {
            let line = format!("Line {number}");
            document.inner.core.insert_text_native(0, number - 1, 0, &line).unwrap();
            document.inner.core.split_paragraph_native(0, number - 1, line.chars().count(), None).unwrap();
        }
        assert_eq!(document.set_section_columns(0, 2, PageLength(gap)), Ok(true));
        if kind != 0 {
            assert_eq!(document.set_section_column_kind(0, kind), Ok(true));
        }
        for number in [2u32, 16, 30] {
            assert_eq!(first_line_vpos(&document, &format!("Line {number}")), Some(1600 * (i32::try_from(number).unwrap() - 1)), "kind {kind}");
        }
        let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 30 }, byte: 0 };
        document.apply(DocumentEdit::InsertTable { at, rows: 20, columns: 2 }).unwrap();
        let hwp = open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        let hwpx = open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        for (label, document) in [("made", &document), ("hwp", &hwp), ("hwpx", &hwpx)] {
            assert_eq!(stored_table_height(document), 16_666, "kind {kind} {label}");
            let parts: Vec<usize> = pages(document).iter().map(|page| page.tables.len()).collect();
            let want: &[usize] = if kind == 0 { &[2] } else { &[1, 1] };
            assert_eq!(&parts[..want.len()], want, "kind {kind} {label}: the table splits 13 + 7");
        }
        // Drawn where Hangul draws its file made with the columns first (the same document).
        let hangul = open_document(if kind == 0 {
            &include_bytes!("../../tests/fixtures/hangul-newspaper-table-split.hwpx")[..]
        } else {
            &include_bytes!("../../tests/fixtures/hangul-parallel-table-split.hwpx")[..]
        }).unwrap();
        let parts = |document: &crate::Document| -> Vec<(usize, f64, f64, f64)> {
            pages(document).iter().enumerate()
                .flat_map(|(page, drawn)| drawn.tables.iter().map(move |&(x, top, bottom)| (page, x, top, bottom)))
                .collect()
        };
        let (got, want) = (parts(&document), parts(&hangul));
        assert_eq!(got.len(), want.len(), "kind {kind}: {got:?} vs {want:?}");
        for (got, want) in got.iter().zip(&want) {
            assert!(got.0 == want.0 && (got.1 - want.1).abs() < TOLERANCE && (got.2 - want.2).abs() < TOLERANCE
                && (got.3 - want.3).abs() < TOLERANCE, "kind {kind}: {got:?} vs {want:?}");
        }
    }
}

/// A parallel column after one whose lines run past the body (a table treated as a character
/// taller than the page, or 60 lines) starts from line position 0, as in Hangul 2024's files
/// (12-17 `3#T80/5/2`: the right column's `Line 4` and the new row's `Line 9` at 0; 12-18 `60/5/2`
/// and `3/60/2`: `Line 61`/`Line 66` and `Line 64` at 0). Before, Jueony went on counting.
#[test]
fn parallel_columns_after_a_column_past_the_body_restart_like_hangul() {
    let tall = open_document(include_bytes!("../../tests/fixtures/hangul-parallel-table-char-tall.hwpx")).unwrap();
    for text in ["Line 4", "Line 9"] {
        assert_eq!(first_line_vpos(&tall, text), Some(0), "Hangul's {text}");
    }
    for (spec, starts) in [("3#T80/5/2", &["Line 4", "Line 9"][..]), ("60/5/2", &["Line 61", "Line 66"]), ("3/60/2", &["Line 4", "Line 64"])] {
        let document = made(spec);
        let hwp = open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        for (label, document) in [("made", &document), ("hwp", &hwp)] {
            for text in starts {
                assert_eq!(first_line_vpos(document, text), Some(0), "{spec} {label}: {text}");
            }
        }
    }
}
