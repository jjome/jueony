//! 평행 다단 (HWPX `PARALLEL`) laid out and saved like Hangul 2024.
//!
//! Hangul 2024 (12-16, private COM instance): A4 documents of one-line 10 pt paragraphs `Line n`
//! in two (gap 0 or 2268) or three (gap 1000) parallel columns, with `BreakColumn` (Ctrl+Shift+Enter)
//! and `BreakPage`, saved as HWPX and HWP and drawn with `CreatePageImage` at 150 dpi. Text flows
//! down a column until a column break; the next column starts at the top of the same row (on the
//! page where the row started, even when the column before ran onto later pages). A column break in
//! the last column starts a new row 1134 HWPUNIT under the lowest line of the row (the line box
//! without its line spacing), on the row's last page. A column that runs past the page goes on in
//! the same column at the top of the next page, and so does a page break. Hangul stores the line
//! positions of each row from 0 and writes the kind as `type="PARALLEL"`.
use crate::{new_document, open_document, BodyParagraph, DocumentFormat, NewDocument, PageLength, TextPosition};

/// Per page, the body lines whose text starts with `Line n`: (n, x, y) of each line box at 96 dpi.
fn page_lines(document: &crate::Document) -> Vec<Vec<(u32, f64, f64)>> {
    use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
    fn text(node: &RenderNode, out: &mut String) {
        if let RenderNodeType::TextRun(run) = &node.node_type {
            out.push_str(run.display_or_text());
        }
        for child in &node.children {
            text(child, out);
        }
    }
    fn lines(node: &RenderNode, out: &mut Vec<(u32, f64, f64)>) {
        if let RenderNodeType::TextLine(_) = &node.node_type {
            let mut line = String::new();
            text(node, &mut line);
            let number = line.trim().strip_prefix("Line")
                .and_then(|rest| rest.split_whitespace().next())
                .and_then(|word| word.parse().ok());
            if let Some(number) = number {
                out.push((number, node.bbox.x, node.bbox.y));
            }
            return;
        }
        for child in &node.children {
            lines(child, out);
        }
    }
    (0..document.inner.core.page_count()).map(|page| {
        let tree = document.inner.core.build_page_render_tree(page).unwrap();
        let mut found = Vec::new();
        lines(&tree.root, &mut found);
        found.sort_by_key(|line| line.0);
        found
    }).collect()
}

/// One of Hangul's documents: its columns and gap, then the groups of lines (each closed by a
/// column break, or by a page break where `page_break_after` names the group).
struct Spec {
    columns: u8,
    gap: u32,
    groups: &'static [usize],
    page_break_after: Option<usize>,
    /// The group (from 0) that is one long paragraph of `words` words `wN` after `Line n`.
    long: Option<(usize, usize)>,
}

/// Where Hangul 2024 draws a line: (line, page, column, the top of its glyphs in Hangul's 150 dpi
/// page image; `Line 1` is at 209 on every page).
type Place = (u32, usize, u8, u32);

/// Checks the lines of `document` against Hangul's places: the page, the column's x (from the A4
/// body, 150 mm wide) and the line's distance below the first line within 1.5 px at 96 dpi.
fn assert_places(document: &crate::Document, spec: &Spec, places: &[Place], what: &str) {
    let pages = page_lines(document);
    let first = pages[0].iter().find(|line| line.0 == 1).copied().unwrap_or_else(|| panic!("{what}: no Line 1 in {pages:?}"));
    let width = (42520.0 - f64::from(spec.columns - 1) * f64::from(spec.gap)) / f64::from(spec.columns);
    for &(number, page, column, ink) in places {
        let found = pages.iter().position(|lines| lines.iter().any(|line| line.0 == number));
        assert_eq!(found, Some(page), "{what}: the page of Line {number}: {pages:?}");
        let (_, x, y) = pages[page].iter().find(|line| line.0 == number).copied().unwrap();
        let want_x = first.1 + f64::from(column) * (width + f64::from(spec.gap)) * 96.0 / 7200.0;
        let want_y = first.2 + (f64::from(ink) - 209.0) * 96.0 / 150.0;
        assert!((x - want_x).abs() < 1.5, "{what}: Line {number} at x {x:.2}, Hangul {want_x:.2} (column {column}): {pages:?}");
        assert!((y - want_y).abs() < 1.5, "{what}: Line {number} at y {y:.2}, Hangul {want_y:.2}: {pages:?}");
    }
}

/// The places of a run of lines in one column, one line (1600 HWPUNIT) apart from `top`.
fn run(first: u32, last: u32, page: usize, column: u8, top: u32) -> Vec<Place> {
    (first..=last).map(|number| {
        let pitch = f64::from(number - first) * 1600.0 * 150.0 / 7200.0;
        (number, page, column, (f64::from(top) + pitch).round() as u32)
    }).collect()
}

/// The same document made in Jueony: the section's columns made 평행, each group's lines as
/// paragraphs, and Ctrl+Shift+Enter (단 나누기) or Ctrl+Enter (쪽 나누기) after each group.
fn made(spec: &Spec) -> crate::Document {
    let mut document = new_document(NewDocument::default()).unwrap();
    assert_eq!(document.set_section_columns(0, spec.columns, PageLength(spec.gap)), Ok(true));
    assert_eq!(document.set_section_column_kind(0, 2), Ok(true));
    let mut paragraph = 0;
    let mut number = 0;
    for (index, &lines) in spec.groups.iter().enumerate() {
        let long = spec.long.filter(|(group, _)| *group == index);
        let count = if long.is_some() { 1 } else { lines };
        for line in 1..=count {
            number += 1;
            let mut text = format!("Line {number}");
            if let Some((_, words)) = long {
                for word in 1..=words {
                    text.push_str(&format!(" w{word}"));
                }
            }
            document.inner.core.insert_text_native(0, paragraph, 0, &text).unwrap();
            let end = TextPosition { paragraph: BodyParagraph { section: 0, paragraph }, byte: text.len() };
            if line < count {
                document.inner.core.split_paragraph_native(0, paragraph, text.chars().count(), None).unwrap();
            } else if index + 1 == spec.groups.len() {
                break;
            } else if spec.page_break_after == Some(index) {
                document.insert_page_break(end).unwrap_or_else(|error| panic!("page break after {text}: {error:?}"));
            } else {
                document.insert_column_break(end).unwrap_or_else(|error| panic!("column break after {text}: {error:?}"));
            }
            paragraph += 1;
        }
    }
    document
}

const ROWS: Spec = Spec { columns: 2, gap: 0, groups: &[3, 5, 2, 4, 6], page_break_after: None, long: None };
const THREE: Spec = Spec { columns: 3, gap: 1000, groups: &[2, 4, 1, 3, 3, 3, 5], page_break_after: None, long: None };
const OVERFLOW_LEFT: Spec = Spec { columns: 2, gap: 2268, groups: &[50, 10, 4, 3], page_break_after: None, long: None };
const LONG: Spec = Spec { columns: 2, gap: 0, groups: &[3, 2, 1, 5, 2], page_break_after: None, long: Some((2, 40)) };
const LEFT_LONGER: Spec = Spec { columns: 2, gap: 0, groups: &[6, 2, 3, 7], page_break_after: None, long: None };
const PAGE_BREAK: Spec = Spec { columns: 2, gap: 0, groups: &[3, 4, 2, 3], page_break_after: Some(1), long: None };
const OVERFLOW_RIGHT: Spec = Spec { columns: 2, gap: 0, groups: &[5, 60, 3, 2], page_break_after: None, long: None };
const OVERFLOW_BOTH: Spec = Spec { columns: 2, gap: 0, groups: &[40, 45, 3, 3], page_break_after: None, long: None };

fn rows_places() -> Vec<Place> {
    [run(1, 3, 0, 0, 209), run(4, 8, 0, 1, 209), run(9, 10, 0, 0, 387), run(11, 14, 0, 1, 387), run(15, 20, 0, 0, 532)].concat()
}
fn three_places() -> Vec<Place> {
    [run(1, 2, 0, 0, 209), run(3, 6, 0, 1, 209), run(7, 7, 0, 2, 209), run(8, 10, 0, 0, 354), run(11, 13, 0, 1, 354),
        run(14, 16, 0, 2, 354), run(17, 21, 0, 0, 465)].concat()
}
fn overflow_left_places() -> Vec<Place> {
    [run(1, 41, 0, 0, 209), run(42, 50, 1, 0, 209), run(51, 60, 0, 1, 209), run(61, 64, 1, 0, 521), run(65, 67, 1, 1, 521)].concat()
}
fn long_places() -> Vec<Place> {
    [run(1, 3, 0, 0, 209), run(4, 5, 0, 1, 209), run(6, 6, 0, 0, 321), run(7, 11, 0, 1, 321), run(12, 13, 0, 0, 498)].concat()
}
fn left_longer_places() -> Vec<Place> {
    [run(1, 6, 0, 0, 209), run(7, 8, 0, 1, 209), run(9, 11, 0, 0, 421), run(12, 18, 0, 1, 421)].concat()
}
fn page_break_places() -> Vec<Place> {
    [run(1, 3, 0, 0, 209), run(4, 7, 0, 1, 209), run(8, 9, 1, 1, 209), run(10, 12, 1, 0, 287)].concat()
}
fn overflow_right_places() -> Vec<Place> {
    [run(1, 5, 0, 0, 209), run(6, 46, 0, 1, 209), run(47, 65, 1, 1, 209), run(66, 68, 1, 0, 854), run(69, 70, 1, 1, 854)].concat()
}
fn overflow_both_places() -> Vec<Place> {
    [run(1, 40, 0, 0, 209), run(41, 81, 0, 1, 209), run(82, 85, 1, 1, 209), run(86, 88, 1, 0, 354), run(89, 91, 1, 1, 354)].concat()
}

fn cases() -> Vec<(&'static [u8], &'static str, Spec, Vec<Place>)> {
    vec![
        (include_bytes!("../../tests/fixtures/hangul-parallel-rows.hwpx"), "two columns in rows", ROWS, rows_places()),
        (include_bytes!("../../tests/fixtures/hangul-parallel-rows.hwp"), "two columns in rows (HWP)", ROWS, rows_places()),
        (include_bytes!("../../tests/fixtures/hangul-parallel-three.hwpx"), "three columns", THREE, three_places()),
        (include_bytes!("../../tests/fixtures/hangul-parallel-overflow-left.hwpx"), "a left column past the page", OVERFLOW_LEFT, overflow_left_places()),
        (include_bytes!("../../tests/fixtures/hangul-parallel-long-paragraph.hwpx"), "a long paragraph", LONG, long_places()),
        (include_bytes!("../../tests/fixtures/hangul-parallel-left-longer.hwpx"), "a longer left column", LEFT_LONGER, left_longer_places()),
        (include_bytes!("../../tests/fixtures/hangul-parallel-page-break.hwpx"), "a page break", PAGE_BREAK, page_break_places()),
        (include_bytes!("../../tests/fixtures/hangul-parallel-overflow-right.hwpx"), "a right column past the page", OVERFLOW_RIGHT, overflow_right_places()),
        (include_bytes!("../../tests/fixtures/hangul-parallel-overflow-both.hwpx"), "both columns past the page", OVERFLOW_BOTH, overflow_both_places()),
    ]
}

/// Hangul's own files are drawn where Hangul draws them, also after Jueony saves them again.
#[test]
fn hanguls_parallel_columns_lay_out_like_hangul() {
    for (bytes, what, spec, places) in cases() {
        let document = open_document(bytes).unwrap();
        assert_eq!(document.section_column_kind(0), Ok(2), "Hangul's {what}");
        assert_places(&document, &spec, &places, &format!("Hangul's {what}"));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_places(&reopened, &spec, &places, &format!("Hangul's {what} saved as {format:?}"));
        }
    }
}

/// The same documents made in Jueony (no stored line positions) lay out as in Hangul.
#[test]
fn parallel_columns_made_in_jueony_lay_out_like_hangul() {
    for (_, what, spec, places) in cases() {
        if what.ends_with("(HWP)") {
            continue;
        }
        let document = made(&spec);
        assert_places(&document, &spec, &places, &format!("Jueony's {what}"));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.section_column_kind(0), Ok(2), "Jueony's {what} saved as {format:?}");
            assert_places(&reopened, &spec, &places, &format!("Jueony's {what} saved as {format:?}"));
        }
    }
}

/// 평행 단 chosen in Jueony is saved as Hangul saves it: HWPX `type="PARALLEL"` and the same
/// HWP column definition bits as Hangul's file.
#[test]
fn parallel_columns_save_like_hangul() {
    let document = made(&ROWS);
    let hwpx = document.encode(DocumentFormat::Hwpx).unwrap();
    let section = section_xml(&hwpx);
    assert!(section.contains(r#"<hp:colPr id="" type="PARALLEL" layout="LEFT" colCount="2" sameSz="1" sameGap="0""#), "{section}");
    let hangul = open_document(include_bytes!("../../tests/fixtures/hangul-parallel-rows.hwp")).unwrap();
    let reopened = open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
    let attr = |document: &crate::Document| {
        let definition = super::columns::column_owner(&document.inner.core.document().sections[0]).unwrap().1.clone();
        (definition.column_type, definition.column_count, definition.raw_attr & 0x0003)
    };
    assert_eq!(attr(&reopened), attr(&hangul));
    // 배분 단 too.
    let mut distributed = made(&ROWS);
    assert_eq!(distributed.set_section_column_kind(0, 1), Ok(true));
    let section = section_xml(&distributed.encode(DocumentFormat::Hwpx).unwrap());
    assert!(section.contains(r#"type="BALANCED_NEWSPAPER""#), "{section}");
}

/// The text of `Contents/section0.xml` in an HWPX package.
fn section_xml(hwpx: &[u8]) -> String {
    ::rhwp::parser::hwpx::reader::HwpxReader::open(hwpx).unwrap().read_file("Contents/section0.xml").unwrap()
}


/// Appends the engine's line boxes of `document` (and with `JUEONY_ZQ_ITEMS` its page items).
fn dump_lines(text: &mut String, name: &str, document: &crate::Document) {
    use std::fmt::Write as _;
    writeln!(text, "== {name}").unwrap();
    for (index, page) in page_lines(document).iter().enumerate() {
        let rows: Vec<String> = page.iter().map(|(n, x, y)| format!("{n}@{x:.0},{y:.1}")).collect();
        writeln!(text, "  page {index}: {}", rows.join(" ")).unwrap();
    }
    if std::env::var("JUEONY_ZQ_ITEMS").is_ok() {
        writeln!(text, "{}", document.inner.core.dump_page_items(None)).unwrap();
    }
}

/// Writes the engine's line boxes of Hangul's files and of the Jueony-made cases to the file
/// named by `JUEONY_ZQ_PROBE_OUT`; does nothing without it.
#[test]
fn probe_parallel_lines() {
    use std::fmt::Write as _;
    let Ok(out) = std::env::var("JUEONY_ZQ_PROBE_OUT") else { return };
    let mut text = String::new();
    for (bytes, what, _, _) in cases() {
        dump_lines(&mut text, what, &open_document(bytes).unwrap());
        let _ = std::fs::write(&out, &text);
    }
    let rows = made(&ROWS);
    let reopened = open_document(&rows.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
    dump_lines(&mut text, "made rows as HWPX", &reopened);
    for document in [&rows, &reopened] {
        let segs: Vec<String> = document.inner.core.document().sections[0].paragraphs.iter()
            .map(|paragraph| format!("{:?}:{}", paragraph.column_type, paragraph.line_segs.iter().map(|seg| seg.vertical_pos.to_string()).collect::<Vec<_>>().join("/")))
            .collect();
        writeln!(text, "segs {}", segs.join(" ")).unwrap();
    }
    for (_, what, spec, _) in cases() {
        if !what.ends_with("(HWP)") {
            match std::panic::catch_unwind(|| made(&spec)) {
                Ok(document) => dump_lines(&mut text, &format!("made {what}"), &document),
                Err(_) => writeln!(text, "== made {what}: failed").unwrap(),
            }
            let _ = std::fs::write(&out, &text);
        }
    }
    let hangul = open_document(include_bytes!("../../tests/fixtures/hangul-parallel-rows.hwp")).unwrap();
    let definition = super::columns::column_owner(&hangul.inner.core.document().sections[0]).unwrap().1.clone();
    writeln!(text, "hangul hwp column def {definition:?}").unwrap();
    let reopened = open_document(&made(&ROWS).encode(DocumentFormat::Hwp).unwrap()).unwrap();
    let definition = super::columns::column_owner(&reopened.inner.core.document().sections[0]).unwrap().1.clone();
    writeln!(text, "jueony hwp column def {definition:?}").unwrap();
    std::fs::write(out, text).unwrap();
}
