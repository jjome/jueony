#![cfg(windows)]
//! A011, A012, A014 and A015 on list paragraphs. A wrong numbering or bullet ID is an invalid
//! range on every paragraph, also one that already carries the other kind of list, so callers can
//! tell a bad ID from a wrong target; a valid ID of the other kind still names an unsupported
//! target. A list paragraph reads as having no outline level and keeps refusing one. Nothing is
//! recorded and the saved bytes do not change.

use jueony_editor_native::{
    BasicNumbering, BasicNumberingPattern, DocumentError, DocumentFormat, DocumentVersion, Jueony, Paragraph,
    ParagraphNumbering, TextPosition, open,
};

const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
const NUMBERED: Paragraph = Paragraph { section: 0, index: 0 };
const BULLETED: Paragraph = Paragraph { section: 0, index: 1 };
const NUMBERING: ParagraphNumbering = ParagraphNumbering { definition_id: 1, level: 0 };

/// A document reopened from `format` whose first paragraph is numbered and second bulleted,
/// with the bullet's ID.
fn listed(editor: &mut Jueony, format: DocumentFormat) -> (DocumentVersion, u16) {
    let at = TextPosition { paragraph: NUMBERED, byte: 0 };
    let blank = editor.create_document().unwrap();
    let text = editor.paste_body(blank, at, at, "번호 문단\n글머리 문단").unwrap().version;
    let numbered = editor.set_paragraph_numbering(text, NUMBERED, Some(NUMBERING)).unwrap();
    let character = editor.new_basic_bullet_characters(numbered, BULLETED).unwrap()[0];
    let (bulleted, bullet) = editor.create_basic_bullet(numbered, BULLETED, character).unwrap();
    let opened = editor.open_document(&editor.encode_document(bulleted, format).unwrap()).unwrap();
    assert_eq!(editor.paragraph_numbering(opened, NUMBERED), Ok(Some(NUMBERING)), "{format:?}");
    assert_eq!(editor.paragraph_bullet(opened, BULLETED), Ok(Some(bullet)), "{format:?}");
    (opened, bullet)
}

/// Runs `refusals` on a listed document and checks that nothing changed.
fn unchanged(editor: &mut Jueony, refusals: impl Fn(&mut Jueony, DocumentVersion, u16)) {
    for format in FORMATS {
        let (opened, bullet) = listed(editor, format);
        let before = editor.encode_document(opened, format).unwrap();
        refusals(editor, opened, bullet);
        assert!(editor.encode_document(opened, format).unwrap() == before, "{format:?}: saved bytes changed");
        assert_eq!(editor.undo(opened), Err(DocumentError::HistoryUnavailable), "{format:?}");
    }
}

#[test]
fn a012_wrong_numbering_on_a_bulleted_paragraph_is_an_invalid_range() {
    let mut editor = open();
    unchanged(&mut editor, |editor, opened, _| {
        let unknown = ParagraphNumbering { definition_id: u16::MAX, level: 0 };
        let too_deep = ParagraphNumbering { level: 10, ..NUMBERING };
        let unset = ParagraphNumbering { definition_id: 0, level: 0 };
        for wrong in [unknown, too_deep, unset] {
            assert_eq!(editor.set_paragraph_numbering(opened, BULLETED, Some(wrong)), Err(DocumentError::InvalidRange));
        }
        let plan = BasicNumbering { pattern: BasicNumberingPattern::Decimal, level: 0, start: 1 };
        assert_eq!(editor.create_basic_numbering(opened, BULLETED, BasicNumbering { start: 0, ..plan }),
            Err(DocumentError::InvalidRange));
        // Valid numbering on a bulleted paragraph names the wrong target.
        assert_eq!(editor.set_paragraph_numbering(opened, BULLETED, Some(NUMBERING)), Err(DocumentError::Unsupported));
        assert_eq!(editor.create_basic_numbering(opened, BULLETED, plan), Err(DocumentError::Unsupported));
    });
}

#[test]
fn a014_wrong_bullet_on_a_numbered_paragraph_is_an_invalid_range() {
    let mut editor = open();
    unchanged(&mut editor, |editor, opened, bullet| {
        for wrong in [0, u16::MAX] {
            assert_eq!(editor.set_paragraph_bullet(opened, NUMBERED, Some(wrong)), Err(DocumentError::InvalidRange));
        }
        // A valid bullet on a numbered paragraph names the wrong target.
        assert_eq!(editor.set_paragraph_bullet(opened, NUMBERED, Some(bullet)), Err(DocumentError::Unsupported));
    });
}

#[test]
fn a015_wrong_list_ids_are_invalid_ranges_before_the_paragraph_list_is_read() {
    let mut editor = open();
    unchanged(&mut editor, |editor, opened, bullet| {
        // Each paragraph receives a wrong ID of its own kind and of the other kind.
        let unknown = Some(ParagraphNumbering { definition_id: u16::MAX, level: 0 });
        for paragraph in [NUMBERED, BULLETED] {
            assert_eq!(editor.set_paragraph_numbering(opened, paragraph, unknown), Err(DocumentError::InvalidRange));
            assert_eq!(editor.set_paragraph_bullet(opened, paragraph, Some(u16::MAX)), Err(DocumentError::InvalidRange));
        }
        // The same list again is no change; the other kind is refused as the wrong target.
        assert_eq!(editor.set_paragraph_numbering(opened, NUMBERED, Some(NUMBERING)), Ok(opened));
        assert_eq!(editor.set_paragraph_bullet(opened, BULLETED, Some(bullet)), Ok(opened));
        assert_eq!(editor.set_paragraph_bullet(opened, NUMBERED, Some(bullet)), Err(DocumentError::Unsupported));
        assert_eq!(editor.set_paragraph_numbering(opened, BULLETED, Some(NUMBERING)), Err(DocumentError::Unsupported));
    });
}

#[test]
fn a011_list_paragraphs_read_as_having_no_outline_level_and_keep_refusing_one() {
    let mut editor = open();
    unchanged(&mut editor, |editor, opened, bullet| {
        // Both list paragraphs report the section outline with no level, so the state is readable.
        let numbered = editor.paragraph_outline(opened, NUMBERED).unwrap();
        let bulleted = editor.paragraph_outline(opened, BULLETED).unwrap();
        assert_eq!((numbered.level, bulleted.level), (None, None));
        assert_ne!(numbered.definition_id, 0);
        assert_eq!(bulleted.definition_id, numbered.definition_id);
        assert!(numbered.supports_level(1) && bulleted.supports_level(1));
        // Setting or clearing a level on them is still refused, and their lists stay.
        for paragraph in [NUMBERED, BULLETED] {
            for level in [Some(1), None] {
                assert_eq!(editor.set_paragraph_outline(opened, paragraph, level), Err(DocumentError::Unsupported));
            }
        }
        assert_eq!(editor.paragraph_numbering(opened, NUMBERED), Ok(Some(NUMBERING)));
        assert_eq!(editor.paragraph_bullet(opened, BULLETED), Ok(Some(bullet)));
    });
}
