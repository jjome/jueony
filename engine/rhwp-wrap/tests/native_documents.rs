use rhwp_wrap::{
    new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, EditDocumentError,
    LayoutDocumentError, NewDocument, OpenDocumentError, PageRange, ReadDocumentError,
    TextPosition, TextRange,
};

const FIRST_PARAGRAPH: BodyParagraph = BodyParagraph {
    section: 0,
    paragraph: 0,
};

fn first_range(bytes: std::ops::Range<usize>) -> TextRange {
    TextRange {
        paragraph: FIRST_PARAGRAPH,
        bytes,
    }
}

#[test]
fn blank_a4_edits_and_reopens_both_formats() {
    let mut document = new_document(NewDocument::A4Portrait).unwrap();
    let initial = document.layout(PageRange(0..1)).unwrap();
    assert_eq!(initial.total_pages, 1);
    let size = initial.pages[0].size;
    assert!((size.width * 25.4 / 96.0 - 210.0).abs() < 0.1);
    assert!((size.height * 25.4 / 96.0 - 297.0).abs() < 0.1);
    assert_eq!(document.paragraph_text(FIRST_PARAGRAPH).unwrap(), "");

    let inserted = document
        .apply(DocumentEdit::ReplaceText {
            range: first_range(0..0),
            replacement: "한글😀 A4",
        })
        .unwrap();
    assert!(inserted.changed);
    assert_eq!(inserted.insertion_end.unwrap().byte, "한글😀 A4".len());
    assert_eq!(
        document.read_text(first_range(0.."한글😀".len())).unwrap(),
        "한글😀"
    );
    let updated = document
        .apply(DocumentEdit::ReplaceText {
            range: first_range("한".len().."한글😀".len()),
            replacement: "국🙂",
        })
        .unwrap();
    assert_eq!(updated.insertion_end.unwrap().byte, "한국🙂".len());
    assert_eq!(document.paragraph_text(FIRST_PARAGRAPH).unwrap(), "한국🙂 A4");

    let unchanged = document
        .apply(DocumentEdit::ReplaceText {
            range: first_range(0.."한".len()),
            replacement: "한",
        })
        .unwrap();
    assert!(!unchanged.changed);
    let rendered = document.layout(PageRange(0..1)).unwrap();
    let text = rendered.pages[0]
        .text
        .iter()
        .map(|run| run.text.as_str())
        .collect::<String>();
    assert!(text.contains("한국"));
    assert_eq!(initial.pages[0].text.len(), 0);

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = document.encode(format).unwrap();
        let expected_signature: &[u8] = match format {
            DocumentFormat::Hwp => &[0xD0, 0xCF, 0x11, 0xE0],
            DocumentFormat::Hwpx => b"PK\x03\x04",
        };
        assert!(bytes.starts_with(expected_signature));
        let reopened = open_document(&bytes).unwrap();
        assert_eq!(reopened.paragraph_text(FIRST_PARAGRAPH).unwrap(), "한국🙂 A4");
        assert_eq!(reopened.layout(PageRange(0..1)).unwrap().total_pages, 1);
    }
}

#[test]
fn invalid_ranges_and_unsupported_edits_leave_text_unchanged() {
    let mut document = new_document(NewDocument::default()).unwrap();
    document
        .apply(DocumentEdit::ReplaceText {
            range: first_range(0..0),
            replacement: "한글",
        })
        .unwrap();
    let original = document.encode(DocumentFormat::Hwp).unwrap();

    assert_eq!(
        document.read_text(first_range(1..3)),
        Err(ReadDocumentError::InvalidRange)
    );
    assert_eq!(
        document.apply(DocumentEdit::ReplaceText {
            range: first_range(1..3),
            replacement: "X",
        }),
        Err(EditDocumentError::InvalidRange)
    );
    assert_eq!(
        document.apply(DocumentEdit::ReplaceText {
            range: first_range(0..3),
            // A line break is body text now (Shift+Enter); other control characters stay refused.
            replacement: "두\r줄",
        }),
        Err(EditDocumentError::UnsupportedContent)
    );
    assert_eq!(
        document.layout(PageRange(0..2)),
        Err(LayoutDocumentError::InvalidPageRange)
    );
    assert_eq!(document.paragraph_text(FIRST_PARAGRAPH).unwrap(), "한글");
    assert_eq!(document.encode(DocumentFormat::Hwp).unwrap(), original);
}

#[test]
fn default_table_is_visible_after_both_format_round_trips() {
    let mut document = new_document(NewDocument::default()).unwrap();
    let at = TextPosition {
        paragraph: FIRST_PARAGRAPH,
        byte: 0,
    };
    assert_eq!(
        document.apply(DocumentEdit::InsertTable { at, rows: 0, columns: 2 }),
        Err(EditDocumentError::InvalidTableSize)
    );
    let edit = document
        .apply(DocumentEdit::InsertTable { at, rows: 2, columns: 2 })
        .unwrap();
    assert!(edit.changed);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = document.encode(format).unwrap();
        let reopened = open_document(&bytes).unwrap();
        let layout = reopened.layout(PageRange(0..1)).unwrap();
        assert_eq!(layout.pages[0].tables.len(), 1);
        assert!(layout.pages[0].tables[0].width > 0.0);
    }
}

#[test]
fn opening_classifies_empty_unknown_corrupt_and_protected_bytes() {
    assert!(matches!(open_document(&[]), Err(OpenDocumentError::InvalidDocument)));
    assert!(matches!(
        open_document(b"unknown"),
        Err(OpenDocumentError::UnsupportedFormat)
    ));
    assert!(matches!(
        open_document(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]),
        Err(OpenDocumentError::InvalidDocument)
    ));
    assert!(matches!(
        open_document(b"SCDSA004"),
        Err(OpenDocumentError::ProtectedDocument)
    ));
}
