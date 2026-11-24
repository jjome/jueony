
#[cfg(test)]
#[test]
fn audit_g088_edit_callback_after_unicode_paste() {
    let editing = Editing::new(crate::adapters::RhwpWrap);
    let mut editor = crate::open();
    let blank = editor.create_document().unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let start = TextPosition { paragraph, byte: 0 };
    let seeded = editor.paste_body(blank, start, start, "기존🙂").unwrap().version;
    let end = TextPosition { paragraph, byte: "기존🙂".len() };
    let next = Paragraph { index: 1, ..paragraph };

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(seeded, format).unwrap();
        let mut doc = editing.open(DocumentId(42), &bytes).unwrap();
        let base = doc.version();
        let edited = editing.paste_body(&mut doc, base, end, end, "R").unwrap().version;
        let current = editing.restore(&mut doc, edited, Direction::Undo).unwrap();
        let publish_called = std::cell::Cell::new(false);
        let result = editing.publish_recorded_edit(&mut doc, current, |engine, document| {
            engine.paste_body(document, end, end, &["첫🚀", "둘째"])?;
            Err(DocumentError::InvalidRange)
        }, || {
            publish_called.set(true);
            Ok::<(), ()>(())
        });
        assert_eq!(result, Err(DocumentError::InvalidRange));
        assert!(!publish_called.get());
        assert_eq!(doc.version(), current);
        assert_eq!(editing.paragraph(&doc, paragraph), Ok("기존🙂첫🚀"));
        assert_eq!(editing.paragraph(&doc, next), Ok("둘째"));
        assert!(editing.encode(&doc, format).unwrap() != bytes);
        editing.restore(&mut doc, current, Direction::Redo).unwrap();
        assert_eq!(editing.paragraph(&doc, paragraph), Ok("기존🙂R"));
        println!("{format:?}: post-edit error left both paragraphs changed without a new revision; publisher was not called");
    }
}