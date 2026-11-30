//! N012: separating a character style that shares its record with other
//! styles moves only the ranges the user picked, as one undo step, and the
//! separation survives a reopen in both formats.

use jueony_editor_native::{
    CharacterStyleOwnership, DocumentError, DocumentFormat, Paragraph, TextPosition, TextRange, open,
};

const FIRST_TEXT: &str = "가나🙂다라";
const SECOND_TEXT: &str = "마바사";

#[test]
fn n012_shared_separation_moves_picked_ranges_with_one_undo_in_both_formats() {
    let first = Paragraph { section: 0, index: 0 };
    let second = Paragraph { section: 0, index: 1 };
    let start = TextPosition { paragraph: first, byte: 0 };
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let typed = editor.paste_body(blank, start, start, &format!("{FIRST_TEXT}\n{SECOND_TEXT}")).unwrap().version;
        // Like the wrapper's style fixtures, the seed goes through HWPX first.
        let seed = editor.open_document(&editor.encode_document(typed, DocumentFormat::Hwpx).unwrap()).unwrap();
        let version = editor.open_document(&editor.encode_document(seed, format).unwrap()).unwrap();
        // A plain creation reuses the record the default paragraph style declares.
        let (version, style) = editor.create_body_character_style(
            version, TextRange { paragraph: first, bytes: 0.."가나".len() }, "N012 분리 고르기",
        ).unwrap();
        let link = editor.character_style_link(version, style).unwrap();
        assert!(matches!(link.ownership, CharacterStyleOwnership::SharedWithStyles(_)), "{format:?}");
        let picked = link.linked.iter().position(|range| range.anchor == first && range.text == FIRST_TEXT)
            .unwrap_or_else(|| panic!("{format:?}: {:?}", link.linked));
        let listed = link.linked.len();
        assert!(link.linked.iter().any(|range| range.anchor == second), "{format:?}: {:?}", link.linked);

        let before = editor.encode_document(version, format).unwrap();
        assert_eq!(
            editor.separate_character_style_ranges(version, style, link.definition, listed + 1, &[picked]),
            Err(DocumentError::InvalidRange), "{format:?}: a stale list",
        );
        assert_eq!(
            editor.separate_character_style_from_resources(version, style, link.definition),
            Err(DocumentError::Unsupported), "{format:?}: no numbering head or bullet shares the record",
        );
        let (separated, shape) = editor.separate_character_style_ranges(version, style, link.definition, listed, &[picked])
            .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
        assert_eq!(separated.revision, version.revision + 1);
        assert_ne!(shape, link.shape);
        assert_eq!(
            editor.separate_character_style_ranges(version, style, link.definition, listed, &[picked]),
            Err(DocumentError::StaleVersion),
        );
        let owned = editor.character_style_link(separated, style).unwrap();
        assert_eq!(owned.ownership, CharacterStyleOwnership::Owned, "{format:?}");
        assert_eq!(owned.shape, shape);
        assert_eq!(owned.linked, [link.linked[picked].clone()], "{format:?}");

        let saved = editor.encode_document(separated, format).unwrap();
        let reopened = editor.open_document(&saved).unwrap();
        let after = editor.character_style_link(reopened, style).unwrap();
        assert_eq!(after.linked, owned.linked, "{format:?}");
        assert_eq!(editor.paragraph(reopened, first), Ok(FIRST_TEXT));
        assert_eq!(editor.paragraph(reopened, second), Ok(SECOND_TEXT));

        let undone = editor.undo(separated).unwrap();
        assert!(editor.encode_document(undone, format).unwrap() == before, "{format:?}");
        assert!(matches!(
            editor.character_style_link(undone, style).unwrap().ownership, CharacterStyleOwnership::SharedWithStyles(_),
        ));
        let redone = editor.redo(undone).unwrap();
        assert!(editor.encode_document(redone, format).unwrap() == saved, "{format:?}");
    }
}
