use rhwp_wrap::{
    new_document, open_document, BodyParagraph, Document, DocumentEdit, DocumentFormat,
    EditDocumentError, NewDocument, TextPosition, TextRange,
};
use std::ops::Range;

const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const SECOND: BodyParagraph = BodyParagraph { section: 0, paragraph: 1 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn range(paragraph: BodyParagraph, bytes: Range<usize>) -> TextRange {
    TextRange { paragraph, bytes }
}

fn document_with_two_paragraphs(first: &str, second: &str) -> Document {
    let mut document = new_document(NewDocument::default()).unwrap();
    document.apply(DocumentEdit::ReplaceText { range: range(FIRST, 0..0), replacement: first }).unwrap();
    document.apply(DocumentEdit::SplitParagraph {
        at: TextPosition { paragraph: FIRST, byte: first.len() },
    }).unwrap();
    document.apply(DocumentEdit::ReplaceText { range: range(SECOND, 0..0), replacement: second }).unwrap();
    document
}

#[test]
fn original_utf8_ranges_work_across_paragraphs_in_any_order() {
    let mut document = document_with_two_paragraphs("앞🙂🙂뒤", "🙂나🙂한글");
    let replacements = [
        range(SECOND, 0.."🙂".len()),
        range(FIRST, "앞".len().."앞🙂".len()),
        range(SECOND, "🙂나🙂".len().."🙂나🙂한글".len()),
        range(SECOND, "🙂나".len().."🙂나🙂".len()),
        range(FIRST, "앞🙂".len().."앞🙂🙂".len()),
    ];
    assert_eq!(document.replace_body_text_ranges(&replacements, "한글"), Ok(4));
    assert_eq!(document.paragraph_text(FIRST).unwrap(), "앞한글한글뒤");
    assert_eq!(document.paragraph_text(SECOND).unwrap(), "한글나한글한글");

    for format in FORMATS {
        let mut reopened = open_document(&document.encode(format).unwrap()).unwrap();
        assert_eq!(reopened.paragraph_text(FIRST).unwrap(), "앞한글한글뒤");
        assert_eq!(reopened.paragraph_text(SECOND).unwrap(), "한글나한글한글");
        let deletions = [range(SECOND, 0.."한글".len()), range(FIRST, 0.."앞".len())];
        assert_eq!(reopened.replace_body_text_ranges(&deletions, ""), Ok(2));
        assert_eq!(reopened.paragraph_text(FIRST).unwrap(), "한글한글뒤");
        assert_eq!(reopened.paragraph_text(SECOND).unwrap(), "나한글한글");
    }
}

#[test]
fn noops_and_rejected_batches_preserve_both_encodings() {
    let mut document = document_with_two_paragraphs("가🙂나", "가🙂다");
    let valid = range(FIRST, 0.."가".len());
    let other = range(SECOND, 0.."가".len());
    let original = FORMATS.map(|format| document.encode(format).unwrap());
    assert_eq!(document.replace_body_text_ranges(&[], ""), Ok(0));
    assert_eq!(document.replace_body_text_ranges(&[valid.clone(), other.clone()], "가"), Ok(0));

    for invalid in [
        range(SECOND, "가".len() + 1.."가🙂".len()),
        range(SECOND, "가".len().."가".len()),
        range(SECOND, 0..usize::MAX),
        range(FIRST, 0.."가🙂".len()),
        valid.clone(),
    ] {
        assert_eq!(
            document.replace_body_text_ranges(&[valid.clone(), invalid], "바꿈"),
            Err(EditDocumentError::InvalidRange)
        );
    }
    let missing = range(BodyParagraph { paragraph: 100, ..FIRST }, 0..1);
    assert_eq!(
        document.replace_body_text_ranges(&[valid.clone(), missing], "바꿈"),
        Err(EditDocumentError::ParagraphNotFound)
    );
    assert_eq!(
        document.replace_body_text_ranges(&[valid.clone(), other], "\n"),
        Err(EditDocumentError::UnsupportedContent)
    );
    assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), original);

    document.apply(DocumentEdit::InsertTable {
        at: TextPosition { paragraph: SECOND, byte: "가🙂다".len() },
        rows: 1,
        columns: 1,
    }).unwrap();
    let anchor = BodyParagraph { paragraph: 2, ..FIRST };
    assert_eq!(document.tables_in_paragraph(anchor).unwrap().len(), 1);
    let original_with_table = FORMATS.map(|format| document.encode(format).unwrap());
    assert_eq!(
        document.replace_body_text_ranges(&[valid, range(anchor, 0..1)], "바꿈"),
        Err(EditDocumentError::UnsupportedContent)
    );
    assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), original_with_table);
}
