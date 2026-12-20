use jueony_editor_native::{DocumentError, DocumentFormat, Paragraph, ReplaceText, TextPosition, TextRange, open};

use jueony_editor_native::search::{SearchOptions, with_search_options};
use jueony_editor_native::note_editing::BodyNoteKind;

const FIRST: Paragraph = Paragraph { section: 0, index: 0 };

#[test]
fn literal_matches_keep_body_order_and_utf8_positions_after_reopening() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let source = "한😀한😀";
    let authored = editor.replace_text(ReplaceText {
        version: blank,
        range: TextRange { paragraph: FIRST, bytes: 0..0 },
        replacement: source,
    }).unwrap();
    let split = editor.split_paragraph(authored, TextPosition { paragraph: FIRST, byte: source.len() }).unwrap();
    let final_version = editor.replace_text(ReplaceText {
        version: split.version,
        range: TextRange { paragraph: split.caret.paragraph, bytes: 0..0 },
        replacement: "ABC abc 한😀",
    }).unwrap();
    assert_eq!(editor.find_body_text(authored, "한😀"), Err(DocumentError::StaleVersion));
    assert_eq!(editor.find_body_text(final_version, ""), Err(DocumentError::InvalidRange));
    assert_eq!(editor.find_body_text(final_version, "ABC").unwrap().ranges.len(), 1);

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(final_version, format).unwrap();
        let document = editor.open_document(&bytes).unwrap();
        let found = editor.find_body_text(document, "한😀").unwrap();
        assert_eq!(found.version, document);
        assert!(!found.has_more);
        assert_eq!(found.ranges, vec![
            TextRange { paragraph: FIRST, bytes: 0..7 },
            TextRange { paragraph: FIRST, bytes: 7..14 },
            TextRange { paragraph: split.caret.paragraph, bytes: 8..15 },
        ]);
        for range in found.ranges {
            assert_eq!(&editor.paragraph(document, range.paragraph).unwrap()[range.bytes], "한😀");
        }
    }
}

#[test]
fn replace_all_updates_two_paragraphs_as_one_reversible_change() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let body = editor.replace_text(ReplaceText {
        version: blank,
        range: TextRange { paragraph: FIRST, bytes: 0..0 },
        replacement: "한😀 한😀",
    }).unwrap();
    let split = editor.split_paragraph(body, TextPosition { paragraph: FIRST, byte: 8 }).unwrap();
    let source = split.version;
    let second = split.caret.paragraph;

    assert_eq!(editor.replace_all_body_text(body, "한😀", "글"), Err(DocumentError::StaleVersion));
    let no_change = editor.replace_all_body_text(source, "한😀", "한😀").unwrap();
    assert_eq!(no_change.version, source);
    assert_eq!(no_change.replaced, 0);
    let missing = editor.replace_all_body_text(source, "없음", "글").unwrap();
    assert_eq!(missing.version, source);
    assert_eq!(missing.replaced, 0);
    assert_eq!(editor.replace_all_body_text(source, "한😀", "줄\n바꿈"), Err(DocumentError::Unsupported));
    assert_eq!(editor.find_body_text(source, "한😀").unwrap().ranges.len(), 2);

    let replaced = editor.replace_all_body_text(source, "한😀", "글").unwrap();
    assert_eq!(replaced.replaced, 2);
    assert_eq!(replaced.version.revision, source.revision + 1);
    assert_eq!(editor.paragraph(replaced.version, FIRST).unwrap(), "글 ");
    assert_eq!(editor.paragraph(replaced.version, second).unwrap(), "글");
    let undone = editor.undo(replaced.version).unwrap();
    assert_eq!(editor.find_body_text(undone, "한😀").unwrap().ranges.len(), 2);
    let redone = editor.redo(undone).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(redone, format).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        assert_eq!(editor.find_body_text(reopened, "글").unwrap().ranges.len(), 2);
        assert!(editor.find_body_text(reopened, "한😀").unwrap().ranges.is_empty());
    }
}

/// A note in a paragraph does not hide its words from 찾기 or 모두 바꾸기; only a match the note
/// itself stands in keeps its text.
#[test]
fn words_beside_a_note_are_found_and_replaced() {
    for particles in [false, true] {
        let options = SearchOptions { correct_particles: particles, ..SearchOptions::EXACT };
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let body = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: FIRST, bytes: 0..0 }, replacement: "문단 문단 문단",
        }).unwrap();
        // In the second word and after the third.
        let noted = editor.add_body_note(body, TextPosition { paragraph: FIRST, byte: 10 }, BodyNoteKind::Footnote).unwrap().version;
        let source = editor.add_body_note(noted, TextPosition { paragraph: FIRST, byte: 20 }, BodyNoteKind::Footnote).unwrap().version;
        assert_eq!(editor.find_body_text(source, "문단").unwrap().ranges.len(), 3);
        let replaced = with_search_options(options, || editor.replace_all_body_text(source, "문단", "단락")).unwrap();
        assert_eq!(replaced.replaced, 2);
        assert_eq!(editor.paragraph(replaced.version, FIRST).unwrap(), "단락 문단 단락");
        assert_eq!(editor.body_notes(replaced.version, FIRST).unwrap().len(), 2);
        let undone = editor.undo(replaced.version).unwrap();
        assert_eq!(editor.paragraph(undone, FIRST).unwrap(), "문단 문단 문단");
    }
}
