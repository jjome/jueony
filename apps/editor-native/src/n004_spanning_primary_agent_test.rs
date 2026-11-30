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
fn n004_agent_vertical_primary_refuses_length_change_before_approval_in_both_formats() {
    for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
        let (mut editor, version, owner) = vertical_fixture(format);
        let before = editor.encode_document(version, format).unwrap();
        assert_eq!(editor.merged_primary_paragraph(version, owner), Ok("앞 셀"), "{format:?}");
        let covered = CellParagraph { row: 1, ..owner };
        assert!(ReplacePrimaryTarget::capture(&editor, version, 0, covered, format, 0, 0.."앞".len()).is_err());
        let capture = |editor: &Jueony| {
            ReplacePrimaryTarget::capture(editor, version, 0, owner, format, 0, 0.."앞 셀".len()).unwrap()
        };
        // A length change is refused when it is proposed, before any review or history.
        for replacement in ["앞쪽 셀", "앞"] {
            let result = capture(&editor).propose(&editor, version, 0, Some(owner), format,
                &[ReplacePrimaryCall { slot: 0, replacement: replacement.into() }]);
            assert!(matches!(result, Err(AgentEditError::InvalidReplacement)), "{format:?}: {replacement}");
        }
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
