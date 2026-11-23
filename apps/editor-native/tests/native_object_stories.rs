use jueony_editor_native::{
    BodyObjectAddress, BodyObjectStory, DocumentError, DocumentFormat, Paragraph,
    ReplaceBodyObjectText, open,
};

#[test]
fn text_box_edit_is_versioned_and_has_one_history_entry() {
    exercise_story(BodyObjectStory::TextBox, 0);
}

#[test]
fn caption_edit_is_versioned_and_has_one_history_entry() {
    exercise_story(BodyObjectStory::Caption, 1);
}

fn exercise_story(story: BodyObjectStory, paragraph: usize) {
    for (format, fixture) in [
        (DocumentFormat::Hwp, include_bytes!("fixtures/object-stories.hwp").as_slice()),
        (DocumentFormat::Hwpx, include_bytes!("fixtures/object-stories.hwpx").as_slice()),
    ] {
        let mut editor = open();
        let original = editor.open_document(fixture).unwrap();
        let owners: Vec<_> = (0..8).map(|index| Paragraph { section: 0, index })
            .map_while(|anchor| editor.body_object_owners(original, anchor, story).ok())
            .flatten().collect();
        let [owner] = owners.as_slice() else { panic!("expected one owner for {story:?}") };
        let owner = *owner;
        let before = editor.encode_document(original, format).unwrap();
        let replace = |version, owner, bytes, replacement| ReplaceBodyObjectText {
            version, owner, story, paragraph, bytes, replacement,
        };
        assert_eq!(editor.body_object_text(original, owner, story, paragraph), Ok("가😀다"));
        let invalid_owner = BodyObjectAddress { control: usize::MAX, ..owner };
        assert_eq!(editor.replace_body_object_text(replace(original, invalid_owner, 0..0, "x")),
            Err(DocumentError::Unsupported));
        assert_eq!(editor.replace_body_object_text(replace(original, owner, 4..5, "x")),
            Err(DocumentError::InvalidRange));
        assert_eq!(editor.encode_document(original, format).unwrap(), before);
        assert_eq!(editor.undo(original), Err(DocumentError::HistoryUnavailable));
        let edited = editor.replace_body_object_text(replace(
            original, owner, "가".len().."가😀".len(), "한글𐐷",
        )).unwrap();
        assert_eq!(edited.revision, original.revision + 1);
        assert_eq!(editor.body_object_text(original, owner, story, paragraph), Err(DocumentError::StaleVersion));
        assert_eq!(editor.replace_body_object_text(replace(original, owner, 0..0, "x")),
            Err(DocumentError::StaleVersion));
        assert_eq!(editor.body_object_text(edited, owner, story, paragraph), Ok("가한글𐐷다"));
        assert_eq!(editor.replace_body_object_text(replace(edited, owner, 0..0, "")), Ok(edited));
        let after = editor.encode_document(edited, format).unwrap();
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), before);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), after);
        assert_eq!(editor.redo(redone), Err(DocumentError::HistoryUnavailable));
        let reopened = editor.open_document(&after).unwrap();
        assert_eq!(editor.body_object_owners(reopened, owner.anchor, story).unwrap(), [owner]);
        assert_eq!(editor.body_object_text(reopened, owner, story, paragraph), Ok("가한글𐐷다"));
    }
}
