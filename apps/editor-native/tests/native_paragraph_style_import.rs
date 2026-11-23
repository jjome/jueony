use jueony_editor_native::{
    BodyUnderline, DocumentError, DocumentFormat, Paragraph, ParagraphAlignment, ReplaceText,
    TextPosition, TextRange, open,
};

#[test]
fn import_reuses_target_resources_and_records_one_edit_in_both_formats() {
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut editor = open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let blank = editor.create_document().unwrap();
        let source = editor.encode_document(blank, format).unwrap();
        let source_style = editor.paragraph_style(blank, paragraph).unwrap();
        let text = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞한📝끝",
        }).unwrap();
        let aligned = editor.set_paragraph_alignment(text, paragraph, ParagraphAlignment::Center).unwrap();
        let formatted = editor.set_body_underline(aligned, TextRange { paragraph, bytes: 6..10 }, true).unwrap();
        let original = editor.encode_document(formatted, format).unwrap();
        let target = editor.open_document(&original).unwrap();
        let target_before_import = editor.encode_document(target, format).unwrap();
        let catalog = editor.paragraph_style_declarations(target).unwrap();
        assert_eq!(editor.import_paragraph_style(target, &source, u8::MAX, "이식"), Err(DocumentError::InvalidRange));
        assert_eq!(editor.import_paragraph_style(target, &source, source_style, &catalog[0].1), Err(DocumentError::InvalidRange));
        let (imported, id) = editor.import_paragraph_style(target, &source, source_style, "이식").unwrap();
        assert_eq!(imported.revision, target.revision + 1);
        assert_eq!(editor.import_paragraph_style(target, &source, source_style, "오래된 버전"), Err(DocumentError::StaleVersion));
        let reopened = editor.open_document(&editor.encode_document(imported, format).unwrap()).unwrap();
        assert_eq!(editor.paragraph_style(reopened, paragraph), Ok(source_style));
        let applied = editor.set_paragraph_style(reopened, paragraph, id).unwrap();
        let reapplied = editor.open_document(&editor.encode_document(applied, format).unwrap()).unwrap();
        assert_eq!(editor.paragraph_style(reapplied, paragraph), Ok(id));
        assert_eq!(editor.paragraph(reapplied, paragraph), Ok("앞한📝끝"));
        assert_eq!(editor.paragraph_alignment(reapplied, paragraph), Ok(ParagraphAlignment::Center));
        for (byte, underline) in [(3, BodyUnderline::Off), (6, BodyUnderline::Single), (10, BodyUnderline::Off)] {
            assert_eq!(editor.body_underline_at(reapplied, TextPosition { paragraph, byte }), Ok(underline));
        }
        let undone = editor.undo(imported).unwrap();
        assert!(editor.encode_document(undone, format).unwrap() == target_before_import, "{format:?}");
        let redone = editor.redo(undone).unwrap();
        let mut expected = catalog;
        expected.push((id, "이식".into()));
        assert_eq!(editor.paragraph_style_declarations(redone), Ok(expected));
    }
}
