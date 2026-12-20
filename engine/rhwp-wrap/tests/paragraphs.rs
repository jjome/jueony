use rhwp_wrap::{
    new_document, open_document, BodyParagraph, Document, DocumentEdit, DocumentFormat,
    EditDocumentError, NewDocument, ReadDocumentError, TextPosition, TextRange,
};

const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const SECOND: BodyParagraph = BodyParagraph { section: 0, paragraph: 1 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn first_position(byte: usize) -> TextPosition {
    TextPosition { paragraph: FIRST, byte }
}

fn insert_first(document: &mut Document, text: &str) {
    document
        .apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: FIRST, bytes: 0..0 },
            replacement: text,
        })
        .unwrap();
}

fn encode_both(document: &Document) -> [Vec<u8>; 2] {
    FORMATS.map(|format| document.encode(format).unwrap())
}

#[test]
fn korean_and_emoji_paragraphs_round_trip_separated_and_joined() {
    let mut document = new_document(NewDocument::default()).unwrap();
    let text = "앞🙂뒤 한글";
    let boundary = "앞🙂".len();
    insert_first(&mut document, text);
    let split = document
        .apply(DocumentEdit::SplitParagraph { at: first_position(boundary) })
        .unwrap();
    assert!(split.changed);
    assert_eq!(split.affected_from, FIRST);
    assert_eq!(split.insertion_end, Some(TextPosition { paragraph: SECOND, byte: 0 }));

    for format in FORMATS {
        let mut reopened = open_document(&document.encode(format).unwrap()).unwrap();
        assert_eq!(reopened.paragraph_text(FIRST).unwrap(), "앞🙂");
        assert_eq!(reopened.paragraph_text(SECOND).unwrap(), "뒤 한글");
        let joined = reopened.apply(DocumentEdit::JoinParagraphs { first: FIRST }).unwrap();
        assert!(joined.changed);
        assert_eq!(joined.affected_from, FIRST);
        assert_eq!(joined.insertion_end, Some(first_position(boundary)));

        let reopened = open_document(&reopened.encode(format).unwrap()).unwrap();
        assert_eq!(reopened.paragraph_text(FIRST).unwrap(), text);
        assert_eq!(reopened.paragraph_text(SECOND), Err(ReadDocumentError::ParagraphNotFound));
    }
}

#[test]
fn splits_at_empty_start_and_end_boundaries_keep_the_expected_caret() {
    let mut document = new_document(NewDocument::default()).unwrap();
    document.apply(DocumentEdit::SplitParagraph { at: first_position(0) }).unwrap();
    assert_eq!(document.paragraph_text(FIRST).unwrap(), "");
    assert_eq!(document.paragraph_text(SECOND).unwrap(), "");
    document.apply(DocumentEdit::JoinParagraphs { first: FIRST }).unwrap();
    assert_eq!(document.paragraph_text(SECOND), Err(ReadDocumentError::ParagraphNotFound));

    let text = "한🙂";
    insert_first(&mut document, text);
    document.apply(DocumentEdit::SplitParagraph { at: first_position(0) }).unwrap();
    assert_eq!(document.paragraph_text(FIRST).unwrap(), "");
    assert_eq!(document.paragraph_text(SECOND).unwrap(), text);
    let joined = document.apply(DocumentEdit::JoinParagraphs { first: FIRST }).unwrap();
    assert_eq!(joined.insertion_end, Some(first_position(0)));

    document.apply(DocumentEdit::SplitParagraph { at: first_position(text.len()) }).unwrap();
    assert_eq!(document.paragraph_text(FIRST).unwrap(), text);
    assert_eq!(document.paragraph_text(SECOND).unwrap(), "");
    let joined = document.apply(DocumentEdit::JoinParagraphs { first: FIRST }).unwrap();
    assert_eq!(joined.insertion_end, Some(first_position(text.len())));
}

#[test]
fn invalid_ranges_and_table_boundaries_preserve_both_encoded_formats() {
    let mut document = new_document(NewDocument::default()).unwrap();
    insert_first(&mut document, "한🙂");
    let original = encode_both(&document);
    assert_eq!(
        document.apply(DocumentEdit::SplitParagraph { at: first_position("한".len() + 1) }),
        Err(EditDocumentError::InvalidRange)
    );
    assert_eq!(
        document.apply(DocumentEdit::SplitParagraph { at: first_position("한🙂".len() + 1) }),
        Err(EditDocumentError::InvalidRange)
    );
    assert_eq!(
        document.apply(DocumentEdit::JoinParagraphs { first: FIRST }),
        Err(EditDocumentError::ParagraphNotFound)
    );
    assert_eq!(encode_both(&document), original);

    document.apply(DocumentEdit::InsertTable { at: first_position("한🙂".len()), rows: 2, columns: 2 }).unwrap();
    let with_table = encode_both(&document);
    // Joining takes the table into the paragraph before it, and Enter takes it out again.
    document.apply(DocumentEdit::JoinParagraphs { first: FIRST }).unwrap();
    assert_eq!(document.tables_in_paragraph(FIRST).unwrap().len(), 1);
    assert_eq!(document.paragraph_text(FIRST).unwrap(), "한🙂");
    let mut document = open_document(&with_table[0]).unwrap();
    // The caret of a paragraph that a table opens stands after the table, so Enter there leaves
    // the table where it is and opens a paragraph below it.
    let split = document.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph: SECOND, byte: 0 } }).unwrap();
    let third = BodyParagraph { section: 0, paragraph: 2 };
    assert_eq!(split.insertion_end, Some(TextPosition { paragraph: third, byte: 0 }));
    assert_eq!(document.paragraph_text(FIRST).unwrap(), "한🙂");
    assert_eq!(document.tables_in_paragraph(SECOND).unwrap().len(), 1);
    assert!(document.tables_in_paragraph(third).unwrap().is_empty());
}
