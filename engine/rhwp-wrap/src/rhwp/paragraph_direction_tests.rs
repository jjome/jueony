use super::EngineDocument;
use crate::{DocumentFormat, EncodeDocumentError, NewDocument, PageRange};
use rhwp::model::style::{ParaShape, ParagraphTextDirection};

const BODY: &str = "Latin abc | \u{05e9}\u{05dc}\u{05d5}\u{05dd} | 123";
const DIRECTION_MASK: u32 = 0x0c;
// A separate paragraph attribute, automatic Latin character spacing.
const LATIN_AUTO_SPACING: u32 = 0x10;

fn body_shape(document: &EngineDocument) -> &ParaShape {
    let model = document.core.document();
    let paragraph = &model.sections[0].paragraphs[0];
    assert_eq!(paragraph.text, BODY);
    &model.doc_info.para_shapes[usize::from(paragraph.para_shape_id)]
}

fn hwpx_fixture(direction: Option<ParagraphTextDirection>) -> Vec<u8> {
    let mut document = EngineDocument::create(NewDocument::default()).unwrap();
    document.core.insert_text_native(0, 0, 0, BODY).unwrap();
    let mut model = document.core.document().clone();
    let paragraph = &model.sections[0].paragraphs[0];
    let shape = &mut model.doc_info.para_shapes[usize::from(paragraph.para_shape_id)];
    shape.hwpx_text_direction = direction;
    shape.attr2 = (shape.attr2 & !DIRECTION_MASK) | LATIN_AUTO_SPACING;
    shape.raw_data = None;
    model.doc_info.raw_stream_dirty = true;
    document.core.set_document(model);
    document.encode(DocumentFormat::Hwpx).unwrap()
}

fn assert_direction(document: &EngineDocument, direction: &Option<ParagraphTextDirection>, bits: u32) {
    let shape = body_shape(document);
    assert_eq!(&shape.hwpx_text_direction, direction);
    assert_eq!(shape.attr2 & DIRECTION_MASK, bits);
    assert_eq!(shape.attr2 & LATIN_AUTO_SPACING, LATIN_AUTO_SPACING);
}

#[test]
fn hwpx_paragraph_text_direction_round_trip_and_hwp_loss_boundary() {
    use ParagraphTextDirection::{Auto, Ltr, Rtl, Unknown};

    for (direction, bits, hwp_supported) in [
        (None, 0x00, true),
        (Some(Ltr), 0x08, true),
        (Some(Rtl), 0x04, true),
        (Some(Auto), 0x00, false),
        (Some(Unknown("FutureDirection".into())), 0x00, false),
    ] {
        let source = hwpx_fixture(direction.clone());
        let document = EngineDocument::open(&source).unwrap();
        assert_direction(&document, &direction, bits);
        let layout = document.layout(PageRange(0..1)).unwrap();
        assert_eq!(layout.total_pages, 1);
        assert_eq!(layout.pages.len(), 1);

        let hwp = document.encode(DocumentFormat::Hwp);
        if hwp_supported {
            let reopened = EngineDocument::open(&hwp.unwrap()).unwrap();
            assert_direction(&reopened, &direction, bits);
            assert_eq!(reopened.layout(PageRange(0..1)).unwrap(), layout, "{direction:?}");
            let returned = reopened.encode(DocumentFormat::Hwpx).unwrap();
            let returned = EngineDocument::open(&returned).unwrap();
            assert_direction(&returned, &direction, bits);
            assert_eq!(returned.layout(PageRange(0..1)).unwrap(), layout, "{direction:?}");
        } else {
            assert!(matches!(hwp, Err(EncodeDocumentError::ContentLoss)), "{direction:?}");
            assert_direction(&document, &direction, bits);
            assert_eq!(document.layout(PageRange(0..1)).unwrap(), layout, "{direction:?}");
        }

        let same = document.encode(DocumentFormat::Hwpx).unwrap();
        let reopened = EngineDocument::open(&same).unwrap();
        assert_direction(&reopened, &direction, bits);
        assert_eq!(reopened.layout(PageRange(0..1)).unwrap(), layout, "{direction:?}");
    }
}

#[test]
fn final_two_line_paste_preserves_direction_style_and_existing_characters() {
    use crate::{BodyParagraph, CharacterFormat, FontSlant, FontWeight, TextPosition, TextRange};
    use ParagraphTextDirection::{Ltr, Rtl};

    for direction in [Ltr, Rtl] {
        let mut fixture = EngineDocument::open(&hwpx_fixture(Some(direction.clone()))).unwrap();
        let mut model = fixture.core.document().clone();
        let paragraph = &mut model.sections[0].paragraphs[0];
        let style_id = u8::try_from(model.doc_info.styles.len()).unwrap();
        let mut style = model.doc_info.styles[0].clone();
        style.raw_data = None;
        style.local_name = "N039 검토".into();
        style.english_name = "N039 review".into();
        style.para_shape_id = paragraph.para_shape_id;
        style.next_style_id = style_id;
        model.doc_info.styles.push(style);
        paragraph.style_id = style_id;
        model.doc_info.raw_stream_dirty = true;
        fixture.core.set_document(model);

        let target = BodyParagraph { section: 0, paragraph: 0 };
        fixture.set_body_character_format(
            TextRange { paragraph: target, bytes: 0..5 },
            CharacterFormat { weight: Some(FontWeight::Bold), slant: Some(FontSlant::Italic) },
        ).unwrap();

        fixture.set_body_character_format(
            TextRange { paragraph: target, bytes: BODY.len() - 1..BODY.len() },
            CharacterFormat { weight: None, slant: Some(FontSlant::Italic) },
        ).unwrap();

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let source = fixture.encode(format).unwrap();
            let mut document = EngineDocument::open(&source).unwrap();
            let source_paragraph = &document.core.document().sections[0].paragraphs[0];
            let source_shape = source_paragraph.para_shape_id;
            let source_runs = super::preservation::character_shapes(source_paragraph).unwrap();
            assert_ne!(source_runs[0], source_runs[5]);
            let insertion_shape = *source_runs.last().unwrap();
            assert_ne!(insertion_shape, source_runs[0]);
            assert_ne!(insertion_shape, source_runs[5]);
            let caret = TextPosition { paragraph: target, byte: BODY.len() };
            let review = document.review_final_two_line_paste(caret, ["첫🚀", "둘째"]).unwrap();
            let mut renumbered = EngineDocument::open(&source).unwrap();
            let mut model = renumbered.core.document().clone();
            let paragraph = &mut model.sections[0].paragraphs[0];
            let new_para_id = u16::try_from(model.doc_info.para_shapes.len()).unwrap();
            model.doc_info.para_shapes.push(model.doc_info.para_shapes[usize::from(paragraph.para_shape_id)].clone());
            paragraph.para_shape_id = new_para_id;
            for run in &mut paragraph.char_shapes {
                let new_id = u32::try_from(model.doc_info.char_shapes.len()).unwrap();
                model.doc_info.char_shapes.push(model.doc_info.char_shapes[run.char_shape_id as usize].clone());
                run.char_shape_id = new_id;
            }
            renumbered.core.set_document(model);
            let renumbered_review = renumbered.review_final_two_line_paste(caret, ["첫🚀", "둘째"]).unwrap();
            assert_ne!(review, renumbered_review);
            assert_eq!(review.resolved_format(), renumbered_review.resolved_format());
            document.paste_body(caret, caret, &["첫🚀", "둘째"]).unwrap();

            let output = document.encode(format).unwrap();
            let reopened = EngineDocument::open(&output).unwrap();
            for result in [&document, &reopened] {
                result.verify_final_two_line_paste(&review).unwrap();
                let model = result.core.document();
                let paragraphs = &model.sections[0].paragraphs;
                assert_eq!(paragraphs.len(), 2);
                assert_eq!(paragraphs[0].text, format!("{BODY}첫🚀"));
                assert_eq!(paragraphs[1].text, "둘째");
                for paragraph in paragraphs {
                    assert_eq!(paragraph.style_id, style_id);
                    assert_eq!(model.doc_info.styles[usize::from(style_id)].english_name, "N039 review");
                    assert_eq!(paragraph.para_shape_id, source_shape);
                    let shape = &model.doc_info.para_shapes[usize::from(source_shape)];
                    assert_eq!(shape.hwpx_text_direction.as_ref(), Some(&direction));
                }
                let runs = super::preservation::character_shapes(&paragraphs[0]).unwrap();
                assert_eq!(&runs[..source_runs.len()], source_runs.as_slice());
                let second_runs = super::preservation::character_shapes(&paragraphs[1]).unwrap();
                assert_eq!(&runs[source_runs.len()..], &[insertion_shape; 2], "{format:?} {direction:?}");
                assert_eq!(second_runs, [insertion_shape; 2], "{format:?} {direction:?}");
                let formatted = &model.doc_info.char_shapes[source_runs[0] as usize];
                assert!(formatted.bold && formatted.italic);
            }
        }
    }
}
