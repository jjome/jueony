#![cfg(windows)]
//! NR-11 acceptance checks named after their IDs. Each one edits a document opened from HWP and
//! from HWPX, saves and reopens it, undoes the edit once, and refuses stale or invalid input
//! without changing the saved bytes. Comparing shortcuts and formatting with Hangul 2024 stays an
//! external check.

use jueony_editor_native::{
    BasicNumbering, BasicNumberingPattern, DocumentError, DocumentFormat, DocumentVersion, Jueony, Paragraph,
    ParagraphNumbering, ReplaceText, TextPosition, TextRange, open,
};

const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
const BODY: Paragraph = Paragraph { section: 0, index: 0 };

/// A new document whose first body paragraph holds `text`.
fn written(editor: &mut Jueony, text: &str) -> DocumentVersion {
    let blank = editor.create_document().unwrap();
    editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: text,
    }).unwrap()
}

/// Saves `version` in `format` and opens the saved bytes as another document.
fn reopen(editor: &mut Jueony, version: DocumentVersion, format: DocumentFormat) -> DocumentVersion {
    let bytes = editor.encode_document(version, format).unwrap();
    editor.open_document(&bytes).unwrap()
}

/// A008: a paragraph style's next style. Enter at the end of a paragraph continues with it, the
/// link and the references survive a save, and one Undo removes the link.
#[test]
fn a008_next_paragraph_style_continues_on_enter_after_reopen_and_undoes_once_in_both_formats() {
    let next = Paragraph { index: 1, ..BODY };
    let end = TextPosition { paragraph: BODY, byte: "다음🙂스타일".len() };
    let inside = TextPosition { paragraph: BODY, byte: "다음".len() };
    for format in FORMATS {
        let mut editor = open();
        let text = written(&mut editor, "다음🙂스타일");
        let (version, front) = editor.create_paragraph_style(text, 0, "A008 앞").unwrap();
        let (version, back) = editor.create_paragraph_style(version, 0, "A008 뒤").unwrap();
        let version = editor.set_paragraph_style(version, BODY, front).unwrap();
        let opened = reopen(&mut editor, version, format);
        assert_eq!(editor.next_paragraph_style(opened, front), Ok(Some(front)), "{format:?}: a new style continues with itself");
        let before = editor.encode_document(opened, format).unwrap();

        // Invalid links change nothing.
        assert_eq!(editor.set_next_paragraph_style(opened, front, u8::MAX), Err(DocumentError::InvalidRange), "{format:?}");
        assert_eq!(editor.set_next_paragraph_style(opened, u8::MAX, back), Err(DocumentError::InvalidRange), "{format:?}");
        assert_eq!(editor.set_next_paragraph_style(opened, 0, back), Err(DocumentError::Unsupported),
            "{format:?}: the base style keeps its link");
        assert_eq!(editor.encode_document(opened, format).unwrap(), before, "{format:?}");

        let linked = editor.set_next_paragraph_style(opened, front, back).unwrap();
        assert_ne!(linked, opened, "{format:?}");
        assert_eq!(editor.set_next_paragraph_style(opened, front, back), Err(DocumentError::StaleVersion), "{format:?}");
        assert_eq!(editor.set_next_paragraph_style(linked, front, back), Ok(linked), "{format:?}: the same link is not an edit");
        assert_eq!(editor.next_paragraph_style(linked, front), Ok(Some(back)), "{format:?}");
        assert_eq!(editor.next_paragraph_style(linked, back), Ok(Some(back)), "{format:?}: only the chosen style changes");
        let linked_bytes = editor.encode_document(linked, format).unwrap();

        let entered = editor.split_paragraph(linked, end).unwrap().version;
        assert_eq!(editor.paragraph_style(entered, BODY), Ok(front), "{format:?}");
        assert_eq!(editor.paragraph_style(entered, next), Ok(back), "{format:?}: Enter continues with the next style");

        let reopened = reopen(&mut editor, entered, format);
        let declarations = editor.paragraph_style_declarations(reopened).unwrap();
        assert!(declarations.contains(&(front, "A008 앞".into())) && declarations.contains(&(back, "A008 뒤".into())),
            "{format:?}: {declarations:?}");
        assert_eq!(editor.next_paragraph_style(reopened, front), Ok(Some(back)), "{format:?} reopened");
        assert_eq!(editor.paragraph(reopened, BODY), Ok("다음🙂스타일"), "{format:?} reopened");
        assert_eq!(editor.paragraph(reopened, next), Ok(""), "{format:?} reopened");
        assert_eq!(editor.paragraph_style(reopened, BODY), Ok(front), "{format:?} reopened");
        assert_eq!(editor.paragraph_style(reopened, next), Ok(back), "{format:?} reopened");
        let again = editor.split_paragraph(reopened, end).unwrap().version;
        assert_eq!(editor.paragraph_style(again, next), Ok(back), "{format:?}: Enter after reopening");
        let split = editor.split_paragraph(again, inside).unwrap().version;
        assert_eq!(editor.paragraph_style(split, next), Ok(front), "{format:?}: a split inside the text keeps the style");

        let unentered = editor.undo(entered).unwrap();
        assert_eq!(editor.encode_document(unentered, format).unwrap(), linked_bytes, "{format:?}: one Undo removes the paragraph");
        let unlinked = editor.undo(unentered).unwrap();
        assert_eq!(editor.next_paragraph_style(unlinked, front), Ok(Some(front)), "{format:?}");
        assert_eq!(editor.encode_document(unlinked, format).unwrap(), before, "{format:?}: one Undo removes the link");
        let relinked = editor.redo(unlinked).unwrap();
        assert_eq!(editor.next_paragraph_style(relinked, front), Ok(Some(back)), "{format:?} Redo");
    }
}

/// A011: a level of the section's stored outline applied to and cleared from a paragraph. The
/// paragraph keeps the section's definition after a reopen, a numbered neighbour is untouched, and
/// one Undo removes the level.
#[test]
fn a011_section_outline_level_applies_and_clears_after_reopen_and_undoes_once_in_both_formats() {
    let neighbor = Paragraph { index: 1, ..BODY };
    let missing = Paragraph { index: 9, ..BODY };
    let numbering = Some(ParagraphNumbering { definition_id: 1, level: 0 });
    for format in FORMATS {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: BODY, byte: 0 };
        let text = editor.paste_body(blank, at, at, "개요🙂수준\n번호 이웃").unwrap().version;
        let text = editor.set_paragraph_numbering(text, neighbor, numbering).unwrap();
        let opened = reopen(&mut editor, text, format);
        let original = editor.paragraph_outline(opened, BODY).unwrap();
        assert_eq!(original.level, None, "{format:?}");
        assert!(original.supports_level(1), "{format:?}: the section outline offers the second level");
        let style = editor.paragraph_style(opened, BODY).unwrap();
        let count = editor.paragraph_numbering_definition_count(opened).unwrap();
        let before = editor.encode_document(opened, format).unwrap();

        // A numbered paragraph reads as having no outline level. Setting one on it, a missing
        // paragraph and an undefined level are refused unchanged.
        let listed = editor.paragraph_outline(opened, neighbor).unwrap();
        assert_eq!((listed.level, listed.definition_id), (None, original.definition_id), "{format:?}");
        assert!(listed.supports_level(1), "{format:?}");
        assert_eq!(editor.set_paragraph_outline(opened, neighbor, Some(1)), Err(DocumentError::Unsupported), "{format:?}");
        assert_eq!(editor.set_paragraph_outline(opened, missing, Some(1)), Err(DocumentError::InvalidRange), "{format:?}");
        assert_eq!(editor.set_paragraph_outline(opened, BODY, Some(10)), Err(DocumentError::InvalidRange), "{format:?}");
        assert_eq!(editor.encode_document(opened, format).unwrap(), before, "{format:?}");

        let applied = editor.set_paragraph_outline(opened, BODY, Some(1)).unwrap();
        assert_ne!(applied, opened, "{format:?}");
        assert_eq!(editor.set_paragraph_outline(opened, BODY, None), Err(DocumentError::StaleVersion), "{format:?}");
        assert_eq!(editor.set_paragraph_outline(applied, BODY, Some(1)), Ok(applied), "{format:?}: the same level is not an edit");
        let outline = editor.paragraph_outline(applied, BODY).unwrap();
        assert_eq!((outline.definition_id, outline.level), (original.definition_id, Some(1)), "{format:?}");
        let applied_bytes = editor.encode_document(applied, format).unwrap();

        let reopened = reopen(&mut editor, applied, format);
        let saved = editor.paragraph_outline(reopened, BODY).unwrap();
        assert_eq!((saved.definition_id, saved.level), (original.definition_id, Some(1)), "{format:?} reopened");
        assert_eq!(editor.paragraph_style(reopened, BODY), Ok(style), "{format:?} reopened");
        assert_eq!(editor.paragraph(reopened, BODY), Ok("개요🙂수준"), "{format:?} reopened");
        assert_eq!(editor.paragraph(reopened, neighbor), Ok("번호 이웃"), "{format:?} reopened");
        assert_eq!(editor.paragraph_numbering(reopened, neighbor), Ok(numbering), "{format:?} reopened");
        assert_eq!(editor.paragraph_numbering_definition_count(reopened), Ok(count), "{format:?}: no definition is added");

        // Clearing the level in the saved copy leaves the numbered neighbour as it is.
        let cleared = editor.set_paragraph_outline(reopened, BODY, None).unwrap();
        assert_eq!(editor.paragraph_outline(cleared, BODY).map(|outline| outline.level), Ok(None), "{format:?}");
        let cleared = reopen(&mut editor, cleared, format);
        assert_eq!(editor.paragraph_outline(cleared, BODY).map(|outline| outline.level), Ok(None), "{format:?} cleared");
        assert_eq!(editor.paragraph_numbering(cleared, neighbor), Ok(numbering), "{format:?} cleared");

        let undone = editor.undo(applied).unwrap();
        assert_eq!(editor.paragraph_outline(undone, BODY).map(|outline| outline.level), Ok(None), "{format:?} Undo");
        assert_eq!(editor.encode_document(undone, format).unwrap(), before, "{format:?}: one Undo removes the level");
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), applied_bytes, "{format:?} Redo");
    }
}

/// A012: a new basic numbering definition created and applied in one edit. Invalid plans and a
/// numbered paragraph are refused unchanged, the definition and its start survive a reopen, and
/// one Undo removes both.
#[test]
fn a012_basic_numbering_creation_reopens_undoes_once_and_refuses_invalid_plans_in_both_formats() {
    let missing = Paragraph { index: 9, ..BODY };
    let plan = BasicNumbering { pattern: BasicNumberingPattern::Parenthesized, level: 0, start: 23 };
    for format in FORMATS {
        let mut editor = open();
        let text = written(&mut editor, "한🙂글");
        let opened = reopen(&mut editor, text, format);
        let count = editor.paragraph_numbering_definition_count(opened).unwrap();
        let style = editor.paragraph_style(opened, BODY).unwrap();
        let before = editor.encode_document(opened, format).unwrap();

        assert_eq!(editor.create_basic_numbering(opened, BODY, BasicNumbering { start: 0, ..plan }),
            Err(DocumentError::InvalidRange), "{format:?}: numbering starts at 1");
        assert_eq!(editor.create_basic_numbering(opened, BODY, BasicNumbering { level: 7, ..plan }),
            Err(DocumentError::InvalidRange), "{format:?}: seven levels");
        assert_eq!(editor.create_basic_numbering(opened, missing, plan), Err(DocumentError::InvalidRange), "{format:?}");
        assert_eq!(editor.encode_document(opened, format).unwrap(), before, "{format:?}");
        assert_eq!(editor.paragraph_numbering_definition_count(opened), Ok(count), "{format:?}");

        let (created, id) = editor.create_basic_numbering(opened, BODY, plan).unwrap();
        assert_eq!(id, count + 1, "{format:?}: the definition is appended");
        assert_eq!(editor.create_basic_numbering(opened, BODY, plan), Err(DocumentError::StaleVersion), "{format:?}");
        assert_eq!(editor.create_basic_numbering(created, BODY, plan), Err(DocumentError::Unsupported),
            "{format:?}: a numbered paragraph gets no second definition");
        let numbered = Some(ParagraphNumbering { definition_id: id, level: 0 });
        assert_eq!(editor.paragraph_numbering(created, BODY), Ok(numbered), "{format:?}");
        let created_bytes = editor.encode_document(created, format).unwrap();

        let reopened = reopen(&mut editor, created, format);
        assert_eq!(editor.paragraph_numbering(reopened, BODY), Ok(numbered), "{format:?} reopened");
        assert_eq!(editor.paragraph_numbering_definition_count(reopened), Ok(count + 1), "{format:?} reopened");
        assert_eq!(editor.paragraph_style(reopened, BODY), Ok(style), "{format:?} reopened");
        assert_eq!(editor.paragraph(reopened, BODY), Ok("한🙂글"), "{format:?} reopened");

        let undone = editor.undo(created).unwrap();
        assert_eq!(editor.paragraph_numbering(undone, BODY), Ok(None), "{format:?} Undo");
        assert_eq!(editor.paragraph_numbering_definition_count(undone), Ok(count), "{format:?}: Undo removes the definition");
        assert_eq!(editor.encode_document(undone, format).unwrap(), before, "{format:?}: one Undo");
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), created_bytes, "{format:?} Redo");

        // Another pattern at a deeper level takes the identifier the undone definition left.
        let undone = editor.undo(redone).unwrap();
        let deeper = BasicNumbering { pattern: BasicNumberingPattern::ClosingParenthesis, level: 2, start: 5 };
        let (nested, nested_id) = editor.create_basic_numbering(undone, BODY, deeper).unwrap();
        assert_eq!(nested_id, count + 1, "{format:?}");
        let reopened = reopen(&mut editor, nested, format);
        assert_eq!(editor.paragraph_numbering(reopened, BODY),
            Ok(Some(ParagraphNumbering { definition_id: nested_id, level: 2 })), "{format:?} deeper level reopened");
    }
}

/// A013: a stored basic numbering cloned into a separate definition and applied in one edit. The
/// source definition and its paragraph stay as they are, the copy survives a reopen on its own,
/// and one Undo removes it.
#[test]
fn a013_basic_numbering_clone_is_a_separate_definition_with_one_undo_in_both_formats() {
    let target = Paragraph { index: 1, ..BODY };
    let plan = BasicNumbering { pattern: BasicNumberingPattern::Parenthesized, level: 0, start: 23 };
    for format in FORMATS {
        let mut editor = open();
        let text = written(&mut editor, "원본대상");
        let split = editor.split_paragraph(text, TextPosition { paragraph: BODY, byte: "원본".len() }).unwrap().version;
        let (seeded, source) = editor.create_basic_numbering(split, BODY, plan).unwrap();
        let opened = reopen(&mut editor, seeded, format);
        let choices = editor.cloneable_basic_numberings(opened).unwrap();
        assert!(choices.contains(&source), "{format:?}: {choices:?}");
        let count = editor.paragraph_numbering_definition_count(opened).unwrap();
        let before = editor.encode_document(opened, format).unwrap();

        assert_eq!(editor.clone_basic_numbering(opened, target, 0, 0), Err(DocumentError::InvalidRange), "{format:?}");
        assert_eq!(editor.clone_basic_numbering(opened, target, count + 1, 0), Err(DocumentError::InvalidRange),
            "{format:?}: a definition that does not exist");
        assert_eq!(editor.clone_basic_numbering(opened, target, source, 7), Err(DocumentError::InvalidRange), "{format:?}");
        assert_eq!(editor.clone_basic_numbering(opened, BODY, source, 0), Err(DocumentError::Unsupported),
            "{format:?}: an already numbered paragraph");
        assert_eq!(editor.encode_document(opened, format).unwrap(), before, "{format:?}");

        let (cloned, id) = editor.clone_basic_numbering(opened, target, source, 0).unwrap();
        assert_eq!(id, count + 1, "{format:?}: the copy is appended");
        assert_eq!(editor.clone_basic_numbering(opened, target, source, 0), Err(DocumentError::StaleVersion), "{format:?}");
        let copy = Some(ParagraphNumbering { definition_id: id, level: 0 });
        let original = Some(ParagraphNumbering { definition_id: source, level: 0 });
        assert_eq!(editor.paragraph_numbering(cloned, target), Ok(copy), "{format:?}");
        assert_eq!(editor.paragraph_numbering(cloned, BODY), Ok(original), "{format:?}: the source paragraph keeps its definition");
        let cloned_bytes = editor.encode_document(cloned, format).unwrap();

        let reopened = reopen(&mut editor, cloned, format);
        assert_eq!(editor.paragraph_numbering_definition_count(reopened), Ok(count + 1), "{format:?} reopened");
        assert_eq!(editor.paragraph_numbering(reopened, target), Ok(copy), "{format:?} reopened");
        assert_eq!(editor.paragraph_numbering(reopened, BODY), Ok(original), "{format:?} reopened");
        assert_eq!(editor.paragraph(reopened, BODY), Ok("원본"), "{format:?} reopened");
        assert_eq!(editor.paragraph(reopened, target), Ok("대상"), "{format:?} reopened");
        // The copy is independent: clearing it leaves the source paragraph and both definitions.
        let cleared = editor.set_paragraph_numbering(reopened, target, None).unwrap();
        assert_eq!(editor.paragraph_numbering(cleared, BODY), Ok(original), "{format:?}");
        assert_eq!(editor.paragraph_numbering_definition_count(cleared), Ok(count + 1), "{format:?}");

        let undone = editor.undo(cloned).unwrap();
        assert_eq!(editor.paragraph_numbering(undone, target), Ok(None), "{format:?} Undo");
        assert_eq!(editor.paragraph_numbering_definition_count(undone), Ok(count), "{format:?} Undo");
        assert_eq!(editor.encode_document(undone, format).unwrap(), before, "{format:?}: one Undo removes the copy");
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), cloned_bytes, "{format:?} Redo");
    }
}

/// A014: a new basic character bullet declared and applied in one edit. Characters outside the
/// basic set or already declared are refused unchanged, the bullet survives a reopen and stays
/// declared after it is cleared, and one Undo removes it.
#[test]
fn a014_basic_bullet_creation_reopens_undoes_once_and_refuses_invalid_characters_in_both_formats() {
    let missing = Paragraph { index: 9, ..BODY };
    for format in FORMATS {
        let mut editor = open();
        let text = written(&mut editor, "글머리🙂표");
        let opened = reopen(&mut editor, text, format);
        let offered = editor.new_basic_bullet_characters(opened, BODY).unwrap();
        let character = *offered.first().expect("a basic bullet the document does not declare yet");
        let declared = editor.paragraph_bullet_declarations(opened).unwrap();
        let style = editor.paragraph_style(opened, BODY).unwrap();
        let before = editor.encode_document(opened, format).unwrap();

        assert_eq!(editor.create_basic_bullet(opened, BODY, '가'), Err(DocumentError::InvalidRange),
            "{format:?}: not a basic bullet character");
        assert_eq!(editor.create_basic_bullet(opened, missing, character), Err(DocumentError::InvalidRange), "{format:?}");
        for &(_, existing) in &declared {
            assert_eq!(editor.create_basic_bullet(opened, BODY, existing), Err(DocumentError::InvalidRange),
                "{format:?}: {existing} is already declared");
        }
        assert_eq!(editor.encode_document(opened, format).unwrap(), before, "{format:?}");

        let (created, id) = editor.create_basic_bullet(opened, BODY, character).unwrap();
        assert_eq!(editor.create_basic_bullet(opened, BODY, character), Err(DocumentError::StaleVersion), "{format:?}");
        assert_eq!(editor.paragraph_bullet(created, BODY), Ok(Some(id)), "{format:?}");
        assert!(editor.paragraph_bullet_declarations(created).unwrap().contains(&(id, character)), "{format:?}");
        if let Some(&other) = offered.get(1) {
            assert_eq!(editor.create_basic_bullet(created, BODY, other), Err(DocumentError::Unsupported),
                "{format:?}: a bulleted paragraph gets no second bullet");
        }
        let created_bytes = editor.encode_document(created, format).unwrap();

        let reopened = reopen(&mut editor, created, format);
        assert_eq!(editor.paragraph_bullet(reopened, BODY), Ok(Some(id)), "{format:?} reopened");
        assert!(editor.paragraph_bullet_declarations(reopened).unwrap().contains(&(id, character)), "{format:?} reopened");
        assert_eq!(editor.paragraph_style(reopened, BODY), Ok(style), "{format:?} reopened");
        assert_eq!(editor.paragraph(reopened, BODY), Ok("글머리🙂표"), "{format:?} reopened");
        // Clearing the bullet keeps its definition, so the character is not offered again.
        let cleared = editor.set_paragraph_bullet(reopened, BODY, None).unwrap();
        assert_eq!(editor.paragraph_bullet(cleared, BODY), Ok(None), "{format:?}");
        assert!(editor.paragraph_bullet_declarations(cleared).unwrap().contains(&(id, character)), "{format:?}");
        assert!(!editor.new_basic_bullet_characters(cleared, BODY).unwrap().contains(&character), "{format:?}");

        let undone = editor.undo(created).unwrap();
        assert_eq!(editor.paragraph_bullet(undone, BODY), Ok(None), "{format:?} Undo");
        assert_eq!(editor.paragraph_bullet_declarations(undone), Ok(declared), "{format:?}: Undo removes the definition");
        assert_eq!(editor.encode_document(undone, format).unwrap(), before, "{format:?}: one Undo");
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), created_bytes, "{format:?} Redo");
    }
}

/// A015: stored numbering and bullet definitions applied to and cleared from paragraphs. A shared
/// definition stays with the neighbour when one paragraph is cleared, a paragraph takes one list
/// kind at a time, the result survives a reopen, and every step undoes once.
#[test]
fn a015_stored_numbering_and_bullet_apply_and_clear_keep_shared_definitions_in_both_formats() {
    let second = Paragraph { index: 1, ..BODY };
    let numbering = Some(ParagraphNumbering { definition_id: 1, level: 0 });
    let plain: Result<Option<ParagraphNumbering>, DocumentError> = Ok(None);
    let numbered: Result<Option<ParagraphNumbering>, DocumentError> = Ok(numbering);
    for format in FORMATS {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: BODY, byte: 0 };
        let text = editor.paste_body(blank, at, at, "첫 목록🙂\n이웃 목록").unwrap().version;
        // A stored bullet: declared on the first paragraph, cleared, and saved.
        let opened = reopen(&mut editor, text, format);
        let character = editor.new_basic_bullet_characters(opened, BODY).unwrap()[0];
        let (bulleted, bullet) = editor.create_basic_bullet(opened, BODY, character).unwrap();
        let cleared = editor.set_paragraph_bullet(bulleted, BODY, None).unwrap();
        let stored = reopen(&mut editor, cleared, format);
        let declarations = editor.paragraph_bullet_declarations(stored).unwrap();
        assert!(declarations.contains(&(bullet, character)), "{format:?}: {declarations:?}");
        let count = editor.paragraph_numbering_definition_count(stored).unwrap();
        let before = editor.encode_document(stored, format).unwrap();

        // Unknown definitions and levels are refused unchanged.
        let unknown = Some(ParagraphNumbering { definition_id: u16::MAX, level: 0 });
        assert_eq!(editor.set_paragraph_numbering(stored, BODY, unknown), Err(DocumentError::InvalidRange), "{format:?}");
        let too_deep = Some(ParagraphNumbering { definition_id: 1, level: 10 });
        assert_eq!(editor.set_paragraph_numbering(stored, BODY, too_deep), Err(DocumentError::InvalidRange), "{format:?}");
        assert_eq!(editor.set_paragraph_bullet(stored, BODY, Some(u16::MAX)), Err(DocumentError::InvalidRange), "{format:?}");
        assert_eq!(editor.encode_document(stored, format).unwrap(), before, "{format:?}");

        // Both paragraphs share the stored numbering; applying it again is not an edit.
        let first = editor.set_paragraph_numbering(stored, BODY, numbering).unwrap();
        assert_eq!(editor.set_paragraph_numbering(stored, second, numbering), Err(DocumentError::StaleVersion), "{format:?}");
        assert_eq!(editor.set_paragraph_numbering(first, BODY, numbering), Ok(first), "{format:?}: the same numbering");
        let shared = editor.set_paragraph_numbering(first, second, numbering).unwrap();
        assert_eq!(editor.set_paragraph_bullet(shared, BODY, Some(bullet)), Err(DocumentError::Unsupported),
            "{format:?}: a numbered paragraph takes no bullet until its numbering is cleared");
        // Clearing one paragraph keeps the shared definition and the neighbour's numbering.
        let unnumbered = editor.set_paragraph_numbering(shared, BODY, None).unwrap();
        assert_eq!(editor.paragraph_numbering(unnumbered, BODY), plain, "{format:?}");
        assert_eq!(editor.paragraph_numbering(unnumbered, second), numbered, "{format:?}: the neighbour keeps its numbering");
        assert_eq!(editor.paragraph_numbering_definition_count(unnumbered), Ok(count), "{format:?}: the definition stays");
        // The stored bullet applies to the cleared paragraph.
        let rebulleted = editor.set_paragraph_bullet(unnumbered, BODY, Some(bullet)).unwrap();
        assert_eq!(editor.set_paragraph_bullet(rebulleted, BODY, Some(bullet)), Ok(rebulleted), "{format:?}: the same bullet");
        assert_eq!(editor.set_paragraph_numbering(rebulleted, BODY, numbering), Err(DocumentError::Unsupported),
            "{format:?}: a bulleted paragraph takes no numbering until its bullet is cleared");

        let reopened = reopen(&mut editor, rebulleted, format);
        assert_eq!(editor.paragraph_bullet(reopened, BODY), Ok(Some(bullet)), "{format:?} reopened");
        assert_eq!(editor.paragraph_numbering(reopened, second), numbered, "{format:?} reopened");
        assert_eq!(editor.paragraph(reopened, BODY), Ok("첫 목록🙂"), "{format:?} reopened");
        assert_eq!(editor.paragraph(reopened, second), Ok("이웃 목록"), "{format:?} reopened");
        assert_eq!(editor.paragraph_numbering_definition_count(reopened), Ok(count), "{format:?} reopened");
        assert_eq!(editor.paragraph_bullet_declarations(reopened).as_ref(), Ok(&declarations), "{format:?} reopened");
        // Clearing the bullet in the saved copy keeps its definition and the neighbour.
        let unbulleted = editor.set_paragraph_bullet(reopened, BODY, None).unwrap();
        assert_eq!(editor.paragraph_bullet(unbulleted, BODY), Ok(None), "{format:?}");
        assert_eq!(editor.paragraph_bullet_declarations(unbulleted).as_ref(), Ok(&declarations), "{format:?}");
        assert_eq!(editor.paragraph_numbering(unbulleted, second), numbered, "{format:?}");

        // Each step undoes once: the bullet, the clearing, the neighbour, then the first paragraph.
        let mut version = rebulleted;
        for (step, expected) in [
            ("bullet", (plain, numbered)), ("clear", (numbered, numbered)),
            ("neighbour", (numbered, plain)), ("first", (plain, plain)),
        ] {
            version = editor.undo(version).unwrap();
            let actual = (editor.paragraph_numbering(version, BODY), editor.paragraph_numbering(version, second));
            assert_eq!(actual, expected, "{format:?}: Undo {step}");
        }
        assert_eq!(editor.encode_document(version, format).unwrap(), before, "{format:?}: back to the stored input");
        let redone = editor.redo(version).unwrap();
        assert_eq!(editor.paragraph_numbering(redone, BODY), numbered, "{format:?} Redo");
    }
}
