use rhwp_wrap::{
    new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, EditDocumentError,
    NewDocument, PageLength, TextPosition, TextRange,
};

fn at(section: usize, paragraph: usize, byte: usize) -> TextPosition {
    TextPosition { paragraph: BodyParagraph { section, paragraph }, byte }
}

#[test]
fn read_body_section_span_preserves_text_and_owns_only_matching_body_runs() {
    let mut document = new_document(NewDocument::default()).unwrap();
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: at(0, 0, 0).paragraph, bytes: 0..0 },
        replacement: "앞한A🙂중간끝뒤",
    }).unwrap();
    document.insert_section_break(at(0, 0, "앞한A🙂".len())).unwrap();
    document.insert_section_break(at(1, 0, "중간".len())).unwrap();
    document.apply(DocumentEdit::SplitParagraph { at: at(1, 0, "중간".len()) }).unwrap();
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: at(1, 0, 0).paragraph, bytes: 0.."중간".len() },
        replacement: "",
    }).unwrap();

    let start = at(0, 0, "앞".len());
    let end = at(2, 0, "끝".len());
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut reopened = open_document(&document.encode(format).unwrap()).unwrap();
        {
            let selection = reopened.read_body_section_span(start, end).unwrap();
            assert_eq!(selection.plain_text(), "한A🙂\r\n\r\n\r\n끝", "{format:?}");
            let utf16 = |page| selection.fragments(page).unwrap().iter()
                .map(|part| part.utf16.end - part.utf16.start).sum::<u32>();
            assert_eq!([utf16(0), utf16(1), utf16(2)], [4, 0, 1], "{format:?}");
        }
        for (from, to) in [(end, start), (at(0, 0, "앞한A".len() + 1), end), (start, at(2, 1, 0))] {
            assert!(matches!(reopened.read_body_section_span(from, to), Err(EditDocumentError::InvalidRange)));
        }
        assert!(matches!(reopened.body_span_plain_text(start, end), Err(EditDocumentError::InvalidRange)));
        assert!(matches!(reopened.body_span_fragments(0, start, end), Err(EditDocumentError::InvalidRange)));
        assert!(matches!(reopened.paste_body(start, end, &["변경"]), Err(EditDocumentError::InvalidRange)));
        reopened.insert_table_with_width(at(1, 1, 0), 2, 2, PageLength(18_000)).unwrap();
        // A table on the way is crossed; the text around it stays in order.
        let crossing = reopened.read_body_section_span(start, end).unwrap();
        let text = crossing.plain_text();
        assert!(text.starts_with("한A🙂\r\n") && text.ends_with("\r\n끝"), "{format:?}: {text:?}");
    }
}
