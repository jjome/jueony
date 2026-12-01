//! N004: follow-up Agent cell edits in tables that already contain a merge.

use super::*;
use jueony_editor_native::{CellTextRange, DocumentError, PageLength, Paragraph, ReplaceCellText, TextPosition, open};

/// A 3×2 table whose first column merges the first two rows, reopened in `format`.
fn vertical_fixture(format: DocumentFormat) -> (Jueony, DocumentVersion, CellParagraph) {
    let mut author = open();
    let blank = author.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let created = author.insert_table_with_width(blank, at, 3, 2, PageLength(24000)).unwrap();
    let primary = CellParagraph { table: created.table, row: 0, column: 0, paragraph: 0 };
    let mut version = created.version;
    for (row, column, text) in [(0, 0, "앞 셀"), (0, 1, "이웃"), (1, 1, "둘째"), (2, 0, "아래")] {
        version = author.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: CellParagraph { row, column, ..primary }, bytes: 0..0 },
            replacement: text,
        }).unwrap().version;
    }
    let merged = author.edit_table_span(version, primary.table, TableSpanEdit::Merge { start: (0, 0), end: (1, 0) }).unwrap();
    let bytes = author.encode_document(merged, format).unwrap();
    let mut editor = open();
    let opened = editor.open_document(&bytes).unwrap();
    (editor, opened, primary)
}

#[test]
fn n004_agent_vertical_primary_refuses_row_growth_before_approval_in_both_formats() {
    for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
        let (mut editor, version, owner) = vertical_fixture(format);
        let before = editor.encode_document(version, format).unwrap();
        assert_eq!(editor.merged_primary_paragraph(version, owner), Ok("앞 셀"), "{format:?}");
        let covered = CellParagraph { row: 1, ..owner };
        assert!(ReplacePrimaryTarget::capture(&editor, version, 0, covered, format, 0, 0.."앞".len()).is_err());
        let capture = |editor: &Jueony| {
            ReplacePrimaryTarget::capture(editor, version, 0, owner, format, 0, 0.."앞 셀".len()).unwrap()
        };
        // A change that would grow the merged rows is refused when it is proposed,
        // before any review or history.
        let wrapping = "가나다라마바사아자차카타파하".repeat(8);
        let result = capture(&editor).propose(&editor, version, 0, Some(owner), format,
            &[ReplacePrimaryCall { slot: 0, replacement: wrapping }]);
        assert!(matches!(result, Err(AgentEditError::InvalidReplacement)), "{format:?}: wrapping text");
        assert_eq!(editor.encode_document(version, format).unwrap(), before);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

        let (review, words) = capture(&editor).propose(&editor, version, 0, Some(owner), format,
            &[ReplacePrimaryCall { slot: 0, replacement: "앞 칸".into() }]).unwrap();
        assert!(words.before.contains("1번째 문단") && words.after.ends_with("앞 칸"), "{format:?}");
        let edited = review.approve().apply(&mut editor, version, 0, owner, format)
            .unwrap_or_else(|error| panic!("{format:?} vertical primary approval: {error:?}"));
        let saved = editor.encode_document(edited, format).unwrap();
        let reopened = editor.open_document(&saved).unwrap();
        assert_eq!(editor.merged_primary_paragraph(reopened, owner), Ok("앞 칸"), "{format:?}");
        for (row, column, text) in [(0, 1, "이웃"), (1, 1, "둘째"), (2, 0, "아래")] {
            assert_eq!(editor.cell_paragraph(reopened, CellParagraph { row, column, ..owner }), Ok(text), "{format:?}");
        }
        let layout = editor.page_layout(reopened, 0..1).unwrap();
        assert_eq!(layout.total_pages, 1);
        let merges: Vec<_> = layout.pages[0].merged_cells.iter().filter(|cell| cell.table == owner.table)
            .map(|cell| (cell.row, cell.column)).collect();
        assert_eq!(merges, [(0, 0)], "{format:?}: merge structure");
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), before, "{format:?}: undo");
    }
}

#[test]
fn n004_agent_cell_beside_existing_merge_keeps_the_merge_in_both_formats() {
    let (mut author, merged, owner) = split_primary_fixture();
    let neighbor = CellParagraph { row: 1, column: 0, paragraph: 0, ..owner };
    let second = CellParagraph { paragraph: 1, ..owner };
    for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
        let input = author.encode_document(merged, format).unwrap();
        let version = author.open_document(&input).unwrap();
        let before = author.encode_document(version, format).unwrap();
        let range = CellTextRange { paragraph: neighbor, bytes: 0.."이웃".len() };
        // The merged primary cell itself is not a plain cell target.
        let primary_range = CellTextRange { paragraph: owner, bytes: 0.."주".len() };
        assert!(SimpleCellTextTarget::capture(&author, version, 0, 1, primary_range, format).is_err(), "{format:?}");

        let target = SimpleCellTextTarget::capture(&author, version, 0, 1, range.clone(), format).unwrap();
        let (review, words) = target.propose(&[ReplacePrimaryCall { slot: 0, replacement: "옆칸".into() }]).unwrap();
        assert!(words.after.ends_with("옆칸"), "{format:?}");
        let edited = review.apply_after_confirmation(true, &mut author, version, 0, 1, &range, format)
            .unwrap_or_else(|error| panic!("{format:?} cell beside merge: {error:?}"));
        assert_ne!(edited, version);
        let saved = author.encode_document(edited, format).unwrap();
        let reopened = author.open_document(&saved).unwrap();
        assert_eq!(author.cell_paragraph(reopened, neighbor), Ok("옆칸"), "{format:?}");
        assert_eq!(author.merged_primary_paragraph(reopened, owner), Ok("주 셀"), "{format:?}");
        assert_eq!(author.merged_primary_paragraph(reopened, second), Ok("둘째"), "{format:?}");
        let layout = author.page_layout(reopened, 0..1).unwrap();
        let merges: Vec<_> = layout.pages[0].merged_cells.iter().filter(|cell| cell.table == owner.table)
            .map(|cell| (cell.row, cell.column)).collect();
        assert_eq!(merges, [(0, 0)], "{format:?}: merge structure");

        // A follow-up Agent edit of the merged primary still binds to the new revision.
        let follow_up = ReplacePrimaryTarget::capture(&author, edited, 0, owner, format, 1, "둘".len().."둘째".len()).unwrap();
        let (review, _) = follow_up.propose(&author, edited, 0, Some(owner), format,
            &[ReplacePrimaryCall { slot: 0, replacement: "레".into() }]).unwrap();
        let stale = ReplacePrimaryTarget::capture(&author, version, 0, owner, format, 1, "둘".len().."둘째".len());
        assert!(stale.is_err() || stale.is_ok_and(|target| target.verify(&author, edited, 0, Some(owner), format).is_err()));
        let twice = review.approve().apply(&mut author, edited, 0, owner, format)
            .unwrap_or_else(|error| panic!("{format:?} follow-up primary edit: {error:?}"));
        assert_eq!(author.merged_primary_paragraph(twice, second), Ok("둘레"));
        assert_eq!(author.cell_paragraph(twice, neighbor), Ok("옆칸"));
        let first_undo = author.undo(twice).unwrap();
        assert_eq!(author.merged_primary_paragraph(first_undo, second), Ok("둘째"));
        assert_eq!(author.cell_paragraph(first_undo, neighbor), Ok("옆칸"));
        let undone = author.undo(first_undo).unwrap();
        assert_eq!(author.encode_document(undone, format).unwrap(), before, "{format:?}: undo");
    }
}

/// A `rows`×2 table at the top whose first column merges `merged_rows` rows, followed by `lines`
/// body paragraphs, reopened in `format`.
fn paged_fixture(
    format: DocumentFormat, rows: u16, merged_rows: u16, lines: usize,
    page_break: Option<jueony_editor_native::TablePageBreak>,
) -> (Jueony, DocumentVersion, CellParagraph) {
    let mut author = open();
    let mut version = author.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    if lines > 0 {
        version = author.paste_body(version, at, at, &"본문 줄\n".repeat(lines)).unwrap().version;
    }
    let created = author.insert_table_with_width(version, at, rows, 2, PageLength(24000)).unwrap();
    let primary = CellParagraph { table: created.table, row: 0, column: 0, paragraph: 0 };
    let mut version = created.version;
    for (row, column, text) in [(0, 0, "앞 셀"), (0, 1, "이웃"), (rows - 1, 1, "끝")] {
        version = author.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: CellParagraph { row, column, ..primary }, bytes: 0..0 },
            replacement: text,
        }).unwrap().version;
    }
    let mut version = author.edit_table_span(version, primary.table,
        TableSpanEdit::Merge { start: (0, 0), end: (merged_rows - 1, 0) }).unwrap();
    if let Some(page_break) = page_break {
        version = author.set_table_page_break(version, primary.table, page_break).unwrap();
    }
    let bytes = author.encode_document(version, format).unwrap();
    let mut editor = open();
    let opened = editor.open_document(&bytes).unwrap();
    (editor, opened, primary)
}

/// Proposes and approves one Agent replacement of the primary's first paragraph, then reopens it.
fn approve_and_reopen(editor: &mut Jueony, version: DocumentVersion, owner: CellParagraph, format: DocumentFormat,
    replacement: &str) -> (DocumentVersion, DocumentVersion)
{
    let target = ReplacePrimaryTarget::capture(editor, version, 0, owner, format, 0, 0.."앞 셀".len()).unwrap();
    let (review, _) = target.propose(editor, version, 0, Some(owner), format,
        &[ReplacePrimaryCall { slot: 0, replacement: replacement.into() }])
        .unwrap_or_else(|error| panic!("{format:?} proposal {replacement}: {error:?}"));
    let edited = review.approve().apply(editor, version, 0, owner, format)
        .unwrap_or_else(|error| panic!("{format:?} approval {replacement}: {error:?}"));
    let saved = editor.encode_document(edited, format).unwrap();
    let reopened = editor.open_document(&saved).unwrap();
    assert_eq!(editor.merged_primary_paragraph(reopened, owner), Ok(replacement), "{format:?}");
    let undone = editor.undo(edited).unwrap();
    assert_eq!(editor.merged_primary_paragraph(undone, owner), Ok("앞 셀"), "{format:?}: undo");
    (reopened, undone)
}

#[test]
fn n004_agent_vertical_primary_changes_length_within_its_rows_in_both_formats() {
    for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
        let (mut editor, mut version, owner) = vertical_fixture(format);
        let before = editor.page_layout(version, 0..1).unwrap();
        for replacement in ["앞쪽 병합 칸", "앞"] {
            let (reopened, current) = approve_and_reopen(&mut editor, version, owner, format, replacement);
            version = current;
            let after = editor.page_layout(reopened, 0..1).unwrap();
            assert_eq!(after.total_pages, before.total_pages, "{format:?}");
            let cells = |page: &jueony_editor_native::DocumentPage| page.table_cells.iter()
                .filter(|cell| cell.table == owner.table).map(|cell| (cell.row, cell.column, cell.bounds)).collect::<Vec<_>>();
            assert_eq!(cells(&after.pages[0]), cells(&before.pages[0]), "{format:?}: {replacement} kept every cell");
        }
    }
}

#[test]
fn n004_agent_vertical_primary_in_a_two_page_document_keeps_the_next_page_in_both_formats() {
    for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
        let (mut editor, version, owner) = paged_fixture(format, 3, 2, 70, None);
        let pages = editor.page_layout(version, 0..1).unwrap().total_pages;
        assert!(pages >= 2, "{format:?}: the fixture must reach a second page");
        let last = editor.page_layout(version, pages - 1..pages).unwrap();
        let words = |page: &jueony_editor_native::DocumentPage| page.text.iter().map(|run| (run.text.clone(), run.bounds)).collect::<Vec<_>>();
        let (reopened, _) = approve_and_reopen(&mut editor, version, owner, format, "앞쪽 칸");
        let after = editor.page_layout(reopened, pages - 1..pages).unwrap();
        assert_eq!(after.total_pages, pages, "{format:?}");
        assert_eq!(words(&after.pages[0]), words(&last.pages[0]), "{format:?}: the last page is unchanged");
    }
}

/// The 3×2 merged table of `paged_fixture`, breaking by cell, with the primary's text at the top.
/// The two merged rows are 40000 HWPUNIT each, so together (80000) they cross the page body;
/// the last row is 2000, so it fits on the second page even when a whole row moves there.
/// A new table must fit in one page body, and the page-break setter changes only flat tables,
/// so the rows and the cell page break of this merged table are set in the saved HWPX.
fn page_crossing_fixture(format: DocumentFormat) -> (Jueony, DocumentVersion, CellParagraph) {
    use std::io::{Cursor, Read, Write};
    const ROWS: [u32; 3] = [40000, 40000, 2000];
    fn child<'a, 'input>(node: roxmltree::Node<'a, 'input>, name: &str) -> roxmltree::Node<'a, 'input> {
        node.children().find(|child| child.tag_name().name() == name).unwrap()
    }
    let (source, version, primary) = paged_fixture(DocumentFormat::Hwpx, 3, 2, 0, None);
    let seed = source.encode_document(version, DocumentFormat::Hwpx).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(seed.as_slice())).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        output.start_file(entry.name(), zip::write::SimpleFileOptions::default()
            .compression_method(entry.compression())).unwrap();
        if entry.name() != "Contents/section0.xml" {
            std::io::copy(&mut entry, &mut output).unwrap();
            continue;
        }
        let mut xml = String::new();
        entry.read_to_string(&mut xml).unwrap();
        let tree = roxmltree::Document::parse(&xml).unwrap();
        let table = tree.descendants().find(|node| node.tag_name().name() == "tbl").unwrap();
        let mut edits = vec![
            (child(table, "sz").attribute_node("height").unwrap().range_value(), ROWS.iter().sum::<u32>().to_string()),
            (table.attribute_node("pageBreak").unwrap().range_value(), "CELL".into()),
        ];
        for cell in table.children().filter(|node| node.tag_name().name() == "tr")
            .flat_map(|row| row.children().filter(|node| node.tag_name().name() == "tc"))
        {
            let address = child(cell, "cellAddr");
            let first: usize = address.attribute("rowAddr").unwrap().parse().unwrap();
            let span: usize = child(cell, "cellSpan").attribute("rowSpan").unwrap().parse().unwrap();
            let height: u32 = ROWS[first..first + span].iter().sum();
            edits.push((child(cell, "cellSz").attribute_node("height").unwrap().range_value(), height.to_string()));
            let align = child(cell, "subList").attribute_node("vertAlign");
            if let (Some("0"), Some("0"), Some(align)) = (address.attribute("rowAddr"), address.attribute("colAddr"), align) {
                edits.push((align.range_value(), "TOP".into()));
            }
        }
        edits.sort_by_key(|(range, _)| range.start);
        for (range, value) in edits.into_iter().rev() {
            xml.replace_range(range, &value);
        }
        output.write_all(xml.as_bytes()).unwrap();
    }
    let tall = output.finish().unwrap().into_inner();
    let mut editor = open();
    let mut version = editor.open_document(&tall).unwrap();
    if format == DocumentFormat::Hwp {
        let bytes = editor.encode_document(version, format).unwrap();
        version = editor.open_document(&bytes).unwrap();
    }
    (editor, version, primary)
}

#[test]
fn n004_agent_vertical_primary_across_a_page_break_in_both_formats() {
    for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
        let (mut editor, version, owner) = page_crossing_fixture(format);
        let layout = editor.page_layout(version, 0..2).unwrap();
        assert!(layout.total_pages >= 2, "{format:?}: the table must break across pages");
        // A merged cell is listed only where it is not a continuation fragment, so once. The two
        // merged rows are taller than a page body, so the primary crosses the break, and the last
        // row continues on the second page.
        let listed = layout.pages.iter().filter(|page| page.merged_cells.iter()
            .any(|cell| cell.table == owner.table && (cell.row, cell.column) == (0, 0))).count();
        assert_eq!(listed, 1, "{format:?}: the merged primary is listed on one page");
        assert!(layout.pages[1].table_cells.iter().any(|cell| cell.table == owner.table && cell.row == 2),
            "{format:?}: the last row continues on the second page");
        let (reopened, _) = approve_and_reopen(&mut editor, version, owner, format, "앞 칸");
        assert_eq!(editor.page_layout(reopened, 0..1).unwrap().total_pages, layout.total_pages, "{format:?}");
        assert_eq!(editor.cell_paragraph(reopened, CellParagraph { row: 2, column: 1, ..owner }), Ok("끝"), "{format:?}");
    }
}

/// The field fixture with its first row merged vertically instead of horizontally:
/// (0,0) spans two rows and keeps its field paragraph and "상단", (0,1) is "뒤🦀", (1,1) is "하단".
fn vertical_field_fixture() -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    let seed = include_bytes!("../tests/fixtures/n004-merged-sibling-field.hwpx");
    let mut archive = zip::ZipArchive::new(Cursor::new(seed.as_slice())).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        output.start_file(entry.name(), zip::write::SimpleFileOptions::default()
            .compression_method(entry.compression())).unwrap();
        if entry.name() != "Contents/section0.xml" {
            std::io::copy(&mut entry, &mut output).unwrap();
            continue;
        }
        let mut xml = String::new();
        entry.read_to_string(&mut xml).unwrap();
        for (from, to) in [
            (r#"<hp:cellSpan colSpan="2" rowSpan="1"/>"#, r#"<hp:cellSpan colSpan="1" rowSpan="2"/>"#),
            (r#"<hp:cellSz width="41954" height="282"/>"#, r#"<hp:cellSz width="20977" height="564"/>"#),
            (r#"<hp:cellAddr colAddr="0" rowAddr="1"/>"#, r#"<hp:cellAddr colAddr="1" rowAddr="0"/>"#),
        ] {
            assert_eq!(xml.matches(from).count(), 1, "{from}");
            xml = xml.replacen(from, to, 1);
        }
        // Move the row boundary from before the "뒤🦀" cell to before the "하단" cell.
        let first_end = xml.find("</hp:tr>").unwrap();
        let next_start = first_end + xml[first_end..].find("<hp:tr>").unwrap() + "<hp:tr>".len();
        xml.replace_range(first_end..next_start, "");
        let lower = xml.find("<hp:t>하단</hp:t>").unwrap();
        let cell = xml[..lower].rfind("<hp:tc").unwrap();
        xml.insert_str(cell, "</hp:tr><hp:tr>");
        output.write_all(xml.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn n004_agent_field_tail_in_a_vertical_primary_keeps_the_field_in_both_formats() {
    let mut author = open();
    let seed = author.open_document(&vertical_field_fixture()).unwrap();
    let address = author.page_layout(seed, 0..1).unwrap().pages[0].merged_cells[0].table;
    let owner = CellParagraph { table: address, row: 0, column: 0, paragraph: 0 };
    for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
        let input = author.encode_document(seed, format).unwrap();
        let mut editor = open();
        let version = editor.open_document(&input).unwrap();
        let before = editor.encode_document(version, format).unwrap();
        // In "가😀기존나다" the field value and the character right after it ("나") are protected,
        // as in the horizontal field fixture. Only "다" is an editable tail, at the same length.
        for refused in ["기존", "나다"] {
            assert!(ReplacePrimaryTarget::capture_field_tail(&editor, version, 0, owner, format, 0, refused).is_err(),
                "{format:?}: {refused}");
        }
        let capture = |editor: &Jueony| {
            ReplacePrimaryTarget::capture_field_tail(editor, version, 0, owner, format, 0, "다")
                .unwrap_or_else(|error| panic!("{format:?} vertical field tail: {error:?}"))
        };
        let longer = capture(&editor).propose(&editor, version, 0, Some(owner), format,
            &[ReplacePrimaryCall { slot: 0, replacement: "다라".into() }]);
        assert!(matches!(longer, Err(AgentEditError::InvalidReplacement)), "{format:?}");
        let (review, _) = capture(&editor).propose(&editor, version, 0, Some(owner), format,
            &[ReplacePrimaryCall { slot: 0, replacement: "마".into() }]).unwrap();
        let edited = review.approve().apply(&mut editor, version, 0, owner, format)
            .unwrap_or_else(|error| panic!("{format:?} vertical field tail approval: {error:?}"));
        let saved = editor.encode_document(edited, format).unwrap();
        let reopened = editor.open_document(&saved).unwrap();
        assert_eq!(editor.find_merged_primary_field_tail(reopened, owner, "마"),
            Ok("가😀기존나".len().."가😀기존나마".len()), "{format:?}: the field keeps its place");
        assert_eq!(editor.merged_primary_paragraph(reopened, CellParagraph { paragraph: 1, ..owner }), Ok("상단"), "{format:?}");
        assert_eq!(editor.cell_paragraph(reopened, CellParagraph { row: 0, column: 1, ..owner }), Ok("뒤🦀"), "{format:?}");
        assert_eq!(editor.cell_paragraph(reopened, CellParagraph { row: 1, column: 1, ..owner }), Ok("하단"), "{format:?}");
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), before, "{format:?}: undo");
    }
}
