use rhwp_wrap::{
    new_document, open_document, BodyCharacterFormat, BodyParagraph, BodyUnderline,
    CharacterFormat, CharacterFormatQueryError, Document, DocumentEdit, DocumentFormat,
    EditDocumentError, FontSlant, FontWeight, NewDocument, PageRange, TextPosition, TextRange,
};
use std::ops::Range;

const BODY: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const TEXT: &str = "가나🙂다";
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn range(bytes: Range<usize>) -> TextRange {
    TextRange { paragraph: BODY, bytes }
}

fn at(byte: usize) -> TextPosition {
    TextPosition { paragraph: BODY, byte }
}

fn sample() -> Document {
    let mut document = new_document(NewDocument::default()).unwrap();
    document.apply(DocumentEdit::ReplaceText {
        range: range(0..0),
        replacement: TEXT,
    }).unwrap();
    document
}

fn assert_underline(document: &Document, expected: [BodyUnderline; 4]) {
    assert_eq!(document.paragraph_text(BODY).unwrap(), TEXT);
    let layout = document.layout(PageRange(0..1)).unwrap();
    let rendered: Vec<_> = layout.pages[0].text.iter().flat_map(|run| {
        run.text.chars().map(|_| run.underline)
    }).collect();
    assert_eq!(rendered, expected);
    for ((byte, _), expected) in TEXT.char_indices().zip(expected) {
        assert_eq!(document.body_underline_at(at(byte)), Ok(expected));
    }
    assert_eq!(document.body_underline_at(at(TEXT.len())), Ok(expected[3]));
}

#[test]
fn underline_set_clear_round_trips_without_touching_other_formats() {
    use BodyUnderline::{Off, Single};

    let mut document = sample();
    let styled = range("가나".len()..TEXT.len());
    let format = CharacterFormat { weight: Some(FontWeight::Bold), slant: Some(FontSlant::Italic) };
    document.set_body_character_format(styled.clone(), format).unwrap();
    assert_underline(&document, [Off, Off, Off, Off]);

    let selected = range("가".len().."가나🙂".len());
    let applied = document.set_body_underline(selected.clone(), true).unwrap();
    assert!(applied.changed);
    assert_eq!(applied.affected_from, BODY);
    assert_eq!(applied.insertion_end, None);
    assert_underline(&document, [Off, Single, Single, Off]);
    let before = FORMATS.map(|format| document.encode(format).unwrap());
    assert!(!document.set_body_underline(selected, true).unwrap().changed);
    assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);

    let bold_italic = BodyCharacterFormat { weight: FontWeight::Bold, slant: FontSlant::Italic };
    for (format, bytes) in FORMATS.into_iter().zip(before) {
        let mut reopened = open_document(&bytes).unwrap();
        assert_underline(&reopened, [Off, Single, Single, Off]);
        assert_eq!(reopened.body_character_format_at(at("가나".len())), Ok(bold_italic));
        assert!(reopened.set_body_underline(styled.clone(), false).unwrap().changed);
        assert_underline(&reopened, [Off, Single, Off, Off]);
        let reopened = open_document(&reopened.encode(format).unwrap()).unwrap();
        assert_underline(&reopened, [Off, Single, Off, Off]);
        assert_eq!(reopened.body_character_format_at(at("가나".len())), Ok(bold_italic));
    }
}

#[test]
fn underline_rejects_invalid_ranges_and_preserves_empty_positions() {
    let mut blank = new_document(NewDocument::default()).unwrap();
    assert_eq!(blank.body_underline_at(at(0)), Ok(BodyUnderline::Off));
    assert!(!blank.set_body_underline(range(0..0), true).unwrap().changed);

    let mut document = sample();
    let invalid_byte = "가나".len() + 1;
    let before = FORMATS.map(|format| document.encode(format).unwrap());
    assert_eq!(document.body_underline_at(at(invalid_byte)), Err(CharacterFormatQueryError::InvalidPosition));
    assert_eq!(
        document.set_body_underline(range(invalid_byte..TEXT.len()), true),
        Err(EditDocumentError::InvalidRange)
    );
    assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);
}
