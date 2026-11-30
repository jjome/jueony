//! N012: a named character style definition edit reaches its linked text
//! after reopen, keeps equal-looking direct formatting, and is one undo step.

use jueony_editor_native::{
    CharacterStyleSelection, DocumentError, DocumentFormat, Paragraph, ReplaceText, TextPosition, TextRange, open,
};
use jueony_editor_native::{CharacterStyleDefinitionChange, CharacterStyleOwnership, FontWeight};

const TEXT: &str = "가나다라마";

fn at(characters: usize) -> usize {
    TEXT.char_indices().nth(characters).map_or(TEXT.len(), |(byte, _)| byte)
}

#[test]
fn n012_definition_edit_follows_linked_ranges_with_one_undo_in_both_formats() {
    let paragraph = Paragraph { section: 0, index: 0 };
    let position = |characters| TextPosition { paragraph, byte: at(characters) };
    let bold = CharacterStyleDefinitionChange { weight: Some(FontWeight::Bold), ..Default::default() };
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let typed = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: TEXT,
        }).unwrap();
        let bytes = editor.encode_document(typed, format).unwrap();
        let version = editor.open_document(&bytes).unwrap();
        let (version, style) = editor.create_body_character_style(
            version, TextRange { paragraph, bytes: 0..at(1) }, "N012 업무 강조",
        ).unwrap();

        // The new style shares the plain shape with the paragraph styles.
        let shared = editor.character_style_link(version, style).unwrap();
        assert!(matches!(shared.ownership, CharacterStyleOwnership::SharedWithStyles(_)), "{format:?}");
        assert_eq!(
            editor.set_character_style_definition(version, style, shared.definition, bold),
            Err(DocumentError::Unsupported),
        );

        let (version, owned) = editor.dedicate_character_style_shape(version, style, shared.definition).unwrap();
        assert_ne!(owned, shared.shape);
        let version = editor.apply_character_style(version, CharacterStyleSelection::Body {
            anchor: position(3), caret: position(1),
        }, style).unwrap();
        let saved = editor.encode_document(version, format).unwrap();

        // The link survives the reopen. Only "나다" belongs to the style.
        let reopened = editor.open_document(&saved).unwrap();
        let link = editor.character_style_link(reopened, style).unwrap();
        assert_eq!(link.shape, owned);
        assert_eq!(link.ownership, CharacterStyleOwnership::Owned);
        assert_eq!(link.other_references, 0);
        assert_eq!(link.linked.len(), 1);
        assert_eq!(link.linked[0].bytes, at(1)..at(3));
        assert_eq!(link.linked[0].text, "나다");
        let before_edit = editor.encode_document(reopened, format).unwrap();

        let (edited, edit) = editor.set_character_style_definition(reopened, style, link.definition, bold).unwrap();
        assert!(edit.changed);
        assert_eq!(edit.ranges, 1);
        assert_eq!(edited.revision, reopened.revision + 1);
        assert_eq!(
            editor.set_character_style_definition(edited, style, link.definition, bold),
            Err(DocumentError::InvalidRange),
        );
        let after = editor.encode_document(edited, format).unwrap();
        let final_version = editor.open_document(&after).unwrap();
        let final_link = editor.character_style_link(final_version, style).unwrap();
        assert_eq!(final_link.shape, edit.shape);
        assert_eq!(final_link.linked, link.linked);
        assert_eq!(editor.paragraph(final_version, paragraph), Ok(TEXT));

        let undone = editor.undo(edited).unwrap();
        assert!(editor.encode_document(undone, format).unwrap() == before_edit);
        assert_eq!(editor.character_style_link(undone, style).unwrap().shape, owned);
        let redone = editor.redo(undone).unwrap();
        assert!(editor.encode_document(redone, format).unwrap() == after);
    }
}

#[test]
fn n012_owned_style_from_selection_is_linked_in_one_undo_step_in_both_formats() {
    let paragraph = Paragraph { section: 0, index: 0 };
    let bold = CharacterStyleDefinitionChange { weight: Some(FontWeight::Bold), ..Default::default() };
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let typed = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: TEXT,
        }).unwrap();
        let version = editor.open_document(&editor.encode_document(typed, format).unwrap()).unwrap();
        let before = editor.encode_document(version, format).unwrap();
        let catalog = editor.character_style_declarations(version).unwrap();

        let (created, style) = editor.create_owned_body_character_style(
            version, TextRange { paragraph, bytes: at(1)..at(3) }, "N012 소유 강조", true,
        ).unwrap();
        assert_eq!(created.revision, version.revision + 1);
        let link = editor.character_style_link(created, style).unwrap();
        assert_eq!(link.ownership, CharacterStyleOwnership::Owned, "{format:?}");
        assert_eq!(link.linked.len(), 1);
        assert_eq!(link.linked[0].text, "나다");

        // No separate dedication step is needed before the first definition edit.
        let (edited, edit) = editor.set_character_style_definition(created, style, link.definition, bold).unwrap();
        assert_eq!(edit.ranges, 1);
        let reopened = editor.open_document(&editor.encode_document(edited, format).unwrap()).unwrap();
        assert_eq!(editor.character_style_link(reopened, style).unwrap().linked, link.linked);

        let undone = editor.undo(edited).unwrap();
        let undone = editor.undo(undone).unwrap();
        assert!(editor.encode_document(undone, format).unwrap() == before);
        assert_eq!(editor.character_style_declarations(undone), Ok(catalog));
    }
}
