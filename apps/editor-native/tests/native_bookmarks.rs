use jueony_editor_native::{open, DocumentError, DocumentFormat, Paragraph, ReplaceText, TextPosition, TextRange};

#[test]
fn point_bookmark_commands_record_one_revision_each_and_reopen() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let anchor = Paragraph { section: 0, index: 0 };
    let position = TextPosition { paragraph: anchor, byte: "가😀".len() };
    let body = editor.replace_text(ReplaceText {
        version: blank,
        range: TextRange { paragraph: anchor, bytes: 0..0 },
        replacement: "가😀나다",
    }).unwrap();
    for storage in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let original = editor.open_document(&editor.encode_document(body, storage).unwrap()).unwrap();
        let added = editor.add_body_bookmark(original, position, "처음").unwrap();
        assert_eq!(added.version.revision, original.revision + 1);
        assert_eq!(editor.body_bookmarks(added.version).unwrap()[0].position, position);
        assert!(editor.caret_rect(added.version, position).is_ok());
        let undo = editor.undo(added.version).unwrap();
        assert!(editor.body_bookmarks(undo).unwrap().is_empty());
        assert_eq!(editor.undo(undo), Err(DocumentError::HistoryUnavailable));
        let redo = editor.redo(undo).unwrap();
        assert_eq!(editor.rename_body_bookmark(added.version, added.address, "바뀜"), Err(DocumentError::StaleVersion));
        assert_eq!(editor.rename_body_bookmark(redo, added.address, "처음"), Ok(redo));
        let renamed = editor.rename_body_bookmark(redo, added.address, "바뀜😀").unwrap();
        assert_eq!(renamed.revision, redo.revision + 1);
        let undo = editor.undo(renamed).unwrap();
        assert_eq!(editor.body_bookmarks(undo).unwrap()[0].name, "처음");
        let redo = editor.redo(undo).unwrap();
        let reopened = editor.open_document(&editor.encode_document(redo, storage).unwrap()).unwrap();
        let bookmark = editor.body_bookmarks(reopened).unwrap().pop().unwrap();
        assert_eq!(bookmark.position, position);
        assert_eq!(bookmark.name, "바뀜😀");
        let deleted = editor.delete_body_bookmark(reopened, bookmark.address).unwrap();
        assert_eq!(deleted.revision, reopened.revision + 1);
        assert!(editor.body_bookmarks(deleted).unwrap().is_empty());
        let undo = editor.undo(deleted).unwrap();
        assert_eq!(editor.body_bookmarks(undo).unwrap(), vec![bookmark]);
        let redo = editor.redo(undo).unwrap();
        let reopened = editor.open_document(&editor.encode_document(redo, storage).unwrap()).unwrap();
        assert!(editor.body_bookmarks(reopened).unwrap().is_empty());
        assert_eq!(editor.paragraph(reopened, anchor).unwrap(), "가😀나다");
    }
}
