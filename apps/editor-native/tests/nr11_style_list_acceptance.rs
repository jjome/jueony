#![cfg(windows)]
//! NR-11 acceptance checks named after their IDs. Each one edits a document opened from HWP and
//! from HWPX, saves and reopens it, undoes the edit once, and refuses stale or invalid input
//! without changing the saved bytes. Comparing shortcuts and formatting with Hangul 2024 stays an
//! external check.

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, Jueony, Paragraph, ParagraphNumbering, ReplaceText, TextPosition,
    TextRange, open,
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

        // A numbered paragraph, a missing paragraph and an undefined level are refused unchanged.
        assert_eq!(editor.paragraph_outline(opened, neighbor), Err(DocumentError::Unsupported), "{format:?}");
        assert_eq!(editor.set_paragraph_outline(opened, neighbor, Some(1)), Err(DocumentError::Unsupported), "{format:?}");
        assert_eq!(editor.set_paragraph_outline(opened, missing, Some(1)), Err(DocumentError::InvalidRange), "{format:?}");
        assert_eq!(editor.set_paragraph_outline(opened, BODY, Some(7)), Err(DocumentError::InvalidRange), "{format:?}");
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
