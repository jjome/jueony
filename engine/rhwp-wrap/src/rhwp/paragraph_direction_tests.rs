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
