use rhwp_wrap::{
    new_document, open_document, BodyCharacterFormat, BodyParagraph, CharacterFormat,
    CharacterFormatQueryError, Document, DocumentEdit, DocumentFormat, EditDocumentError,
    FontSlant, FontWeight, NewDocument, PageRange, TextPosition, TextRange,
};
use std::ops::Range;

const BODY: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const TEXT: &str = "가나🙂다라마";
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn sample() -> Document {
    let mut document = new_document(NewDocument::default()).unwrap();
    document.apply(DocumentEdit::ReplaceText {
        range: range(0..0),
        replacement: TEXT,
    }).unwrap();
    document
}

fn range(bytes: Range<usize>) -> TextRange {
    TextRange { paragraph: BODY, bytes }
}

fn rendered_styles(document: &Document) -> Vec<(char, FontWeight, FontSlant)> {
    let layout = document.layout(PageRange(0..1)).unwrap();
    layout.pages[0].text.iter().flat_map(|run| {
        run.text.chars().map(|ch| (ch, run.font_weight, run.font_slant))
    }).collect()
}

fn assert_character_queries(document: &Document, expected: &[(char, FontWeight, FontSlant)]) {
    let expected_formats = expected.iter().map(|&(_, weight, slant)| {
        BodyCharacterFormat { weight, slant }
    });
    let offsets = TEXT.char_indices().map(|(byte, _)| byte).chain([TEXT.len()]);
    let final_format = expected_formats.clone().last().unwrap();
    for (byte, expected) in offsets.zip(expected_formats.chain([final_format])) {
        let position = TextPosition { paragraph: BODY, byte };
        assert_eq!(document.body_character_format_at(position), Ok(expected));
    }
}

#[test]
fn overlapping_direct_styles_preserve_other_properties_and_round_trip() {
    use FontSlant::{Italic, Upright};
    use FontWeight::{Bold, Regular};

    let mut document = sample();
    let result = document.set_body_character_format(range("가나".len().."가나🙂다라".len()), CharacterFormat {
        weight: None,
        slant: Some(Italic),
    }).unwrap();
    assert!(result.changed);
    assert_eq!(result.affected_from, BODY);
    assert_eq!(result.insertion_end, None);
    assert!(document.set_body_character_format(range("가".len().."가나🙂다".len()), CharacterFormat {
        weight: Some(Bold),
        slant: None,
    }).unwrap().changed);
    assert!(document.set_body_character_format(range("가나🙂".len().."가나🙂다".len()), CharacterFormat {
        weight: Some(Regular),
        slant: Some(Upright),
    }).unwrap().changed);

    let expected = [
        ('가', Regular, Upright),
        ('나', Bold, Upright),
        ('🙂', Bold, Italic),
        ('다', Regular, Upright),
        ('라', Regular, Italic),
        ('마', Regular, Upright),
    ];
    assert_eq!(rendered_styles(&document), expected);
    assert_character_queries(&document, &expected);
    for format in FORMATS {
        let mut reopened = open_document(&document.encode(format).unwrap()).unwrap();
        assert_eq!(reopened.paragraph_text(BODY).unwrap(), TEXT);
        assert_eq!(rendered_styles(&reopened), expected);
        assert_character_queries(&reopened, &expected);
        assert!(reopened.set_body_character_format(range("가나🙂다라".len()..TEXT.len()), CharacterFormat {
            weight: Some(Bold),
            slant: None,
        }).unwrap().changed);
        let mut edited = expected;
        edited[5].1 = Bold;
        assert_eq!(rendered_styles(&reopened), edited);
        assert_character_queries(&reopened, &edited);
    }
}

#[test]
fn empty_repeated_and_invalid_ranges_preserve_both_file_encodings() {
    let mut document = sample();
    let bold = CharacterFormat { weight: Some(FontWeight::Bold), slant: None };
    let selected = range("가".len().."가나🙂".len());
    assert!(document.set_body_character_format(selected.clone(), bold).unwrap().changed);
    let before = FORMATS.map(|format| document.encode(format).unwrap());

    assert!(!document.set_body_character_format(selected, bold).unwrap().changed);
    assert!(!document.set_body_character_format(range("가나🙂".len().."가나🙂".len()), bold).unwrap().changed);
    assert!(!document.set_body_character_format(range(0..TEXT.len()), CharacterFormat::default()).unwrap().changed);
    assert_eq!(
        document.set_body_character_format(range("가나".len() + 1..TEXT.len()), bold),
        Err(EditDocumentError::InvalidRange)
    );
    assert_eq!(document.set_body_character_format(range(0..TEXT.len() + 1), bold), Err(EditDocumentError::InvalidRange));
    let missing = TextRange { paragraph: BodyParagraph { paragraph: 200, ..BODY }, bytes: 0..0 };
    assert_eq!(document.set_body_character_format(missing, bold), Err(EditDocumentError::ParagraphNotFound));
    assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);
}

#[test]
fn format_query_rejects_invalid_utf8_or_missing_body_positions() {
    let document = sample();
    let before = FORMATS.map(|format| document.encode(format).unwrap());
    for byte in [1, "가나".len() + 1, TEXT.len() + 1] {
        let position = TextPosition { paragraph: BODY, byte };
        assert_eq!(document.body_character_format_at(position), Err(CharacterFormatQueryError::InvalidPosition));
    }
    let missing = TextPosition { paragraph: BodyParagraph { paragraph: 200, ..BODY }, byte: 0 };
    assert_eq!(document.body_character_format_at(missing), Err(CharacterFormatQueryError::ParagraphNotFound));
    assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);
}

#[test]
fn a_paragraph_with_a_table_is_unchanged_after_formatting_rejection() {
    let mut document = sample();
    document.apply(DocumentEdit::InsertTable {
        at: TextPosition { paragraph: BODY, byte: TEXT.len() },
        rows: 2,
        columns: 2,
    }).unwrap();
    let layout = document.layout(PageRange(0..1)).unwrap();
    let anchor = layout.pages[0].table_cells[0].table.anchor;
    let before = FORMATS.map(|format| document.encode(format).unwrap());
    let position = TextPosition { paragraph: anchor, byte: 0 };
    assert_eq!(document.body_character_format_at(position), Err(CharacterFormatQueryError::UnsupportedContent));
    let format = CharacterFormat { weight: None, slant: Some(FontSlant::Italic) };
    let selected = TextRange { paragraph: anchor, bytes: 0..0 };
    assert_eq!(document.set_body_character_format(selected, format), Err(EditDocumentError::UnsupportedContent));
    assert_eq!(FORMATS.map(|kind| document.encode(kind).unwrap()), before);
}
