use rhwp_wrap::{
    new_document, open_document, BodyCharacterFormat, BodyParagraph, CharacterFormat, Document,
    DocumentEdit, DocumentFormat, EditDocumentError, FontSlant, FontWeight, NewDocument,
    ParagraphAlignment, TextPosition, TextRange,
};

const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const SECOND: BodyParagraph = BodyParagraph { section: 0, paragraph: 1 };
const FIRST_TEXT: &str = "정렬 한글🧭";
const SECOND_TEXT: &str = "그대로 둘 문단";
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn sample() -> Document {
    let mut document = new_document(NewDocument::default()).unwrap();
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: FIRST, bytes: 0..0 }, replacement: FIRST_TEXT,
    }).unwrap();
    document.apply(DocumentEdit::SplitParagraph {
        at: TextPosition { paragraph: FIRST, byte: FIRST_TEXT.len() },
    }).unwrap();
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: SECOND, bytes: 0..0 }, replacement: SECOND_TEXT,
    }).unwrap();
    document.set_body_character_format(
        TextRange { paragraph: FIRST, bytes: 0.."정렬".len() },
        CharacterFormat { weight: Some(FontWeight::Bold), slant: Some(FontSlant::Italic) },
    ).unwrap();
    document
}

#[test]
fn native_six_alignments_survive_hwp_and_hwpx_and_keep_other_text_and_styles() {
    use ParagraphAlignment::{Center, Distribute, Justify, Left, Right, Split};

    let original = sample();
    let target = TextPosition { paragraph: FIRST, byte: 0 };
    let neighbor = TextPosition { paragraph: SECOND, byte: 0 };
    let rich_text = BodyCharacterFormat { weight: FontWeight::Bold, slant: FontSlant::Italic };
    for format in FORMATS {
        let mut document = open_document(&original.encode(format).unwrap()).unwrap();
        let baseline = document.body_paragraph_alignment(SECOND).unwrap();
        let neighbor_caret = document.caret_rect(neighbor).unwrap();
        let mut caret_by_alignment = Vec::new();
        for alignment in [Left, Center, Right, Justify, Distribute, Split] {
            let result = document.set_body_paragraph_alignment(FIRST, alignment).unwrap();
            assert!(result.changed, "{format:?} {alignment:?}");
            assert_eq!(result.affected_from, FIRST);
            assert_eq!(result.insertion_end, None);
            assert_eq!(document.body_paragraph_alignment(FIRST), Ok(alignment));
            assert_eq!(document.body_paragraph_alignment(SECOND), Ok(baseline));
            assert_eq!(document.paragraph_text(FIRST), Ok(FIRST_TEXT));
            assert_eq!(document.paragraph_text(SECOND), Ok(SECOND_TEXT));
            assert_eq!(document.body_character_format_at(target), Ok(rich_text));
            assert_eq!(document.caret_rect(neighbor).unwrap(), neighbor_caret);
            caret_by_alignment.push(document.caret_rect(target).unwrap().x);

            let encoded = document.encode(format).unwrap();
            let mut reopened = open_document(&encoded).unwrap();
            assert_eq!(reopened.body_paragraph_alignment(FIRST), Ok(alignment));
            assert_eq!(reopened.body_paragraph_alignment(SECOND), Ok(baseline));
            assert_eq!(reopened.paragraph_text(FIRST), Ok(FIRST_TEXT));
            assert_eq!(reopened.paragraph_text(SECOND), Ok(SECOND_TEXT));
            assert_eq!(reopened.body_character_format_at(target), Ok(rich_text));
            assert!(!reopened.set_body_paragraph_alignment(FIRST, alignment).unwrap().changed);
            assert_eq!(reopened.encode(format).unwrap(), encoded);
        }
        assert!(caret_by_alignment[0] < caret_by_alignment[1] && caret_by_alignment[1] < caret_by_alignment[2]);
    }
}

#[test]
fn repeat_missing_and_table_anchors_are_non_destructive() {
    let mut original = sample();
    original.apply(DocumentEdit::InsertTable {
        at: TextPosition { paragraph: SECOND, byte: SECOND_TEXT.len() }, rows: 1, columns: 1,
    }).unwrap();
    let layout = original.layout(rhwp_wrap::PageRange(0..1)).unwrap();
    let anchor = layout.pages[0].table_cells[0].table.anchor;
    let missing = BodyParagraph { section: 0, paragraph: 100 };
    for format in FORMATS {
        let encoded = original.encode(format).unwrap();
        let mut document = open_document(&encoded).unwrap();
        let before = document.encode(format).unwrap();
        let same = document.body_paragraph_alignment(FIRST).unwrap();
        assert!(!document.set_body_paragraph_alignment(FIRST, same).unwrap().changed);
        assert_eq!(document.body_paragraph_alignment(anchor), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(document.set_body_paragraph_alignment(anchor, ParagraphAlignment::Center), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(document.body_paragraph_alignment(missing), Err(EditDocumentError::ParagraphNotFound));
        assert_eq!(document.set_body_paragraph_alignment(missing, ParagraphAlignment::Center), Err(EditDocumentError::ParagraphNotFound));
        assert!(document.encode(format).unwrap() == before, "{format:?} encoding changed after a rejected edit");
    }
}
