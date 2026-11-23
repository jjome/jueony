use jueony_editor_native::{DocumentError, DocumentFormat, Paragraph, ReplaceText, TextPosition, TextRange, open};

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
