use rhwp_wrap::{
    new_document, open_document, BodyParagraph, CharacterFormat, DocumentEdit, DocumentFormat,
    FontSlant, FontWeight, NewDocument, PageLength, PageRange, PictureAddress, PictureError,
    TextPosition, TextRange,
};

const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn png(animated: bool) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
    encoder.set_color(png::ColorType::Rgb);
    if animated {
        encoder.set_animated(1, 0).unwrap();
    }
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[8, 64, 255, 7, 12, 184]).unwrap();
    writer.finish().unwrap();
    bytes
}

#[test]
fn inline_png_selection_and_resize_preserve_source_and_neighbor_text_styles() {
    let png = png(false);
    let mut original = new_document(NewDocument::default()).unwrap();
    original.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: FIRST, bytes: 0..0 },
        replacement: "앞🙂뒤",
    }).unwrap();
    original.set_body_character_format(TextRange { paragraph: FIRST, bytes: 0.."앞".len() }, CharacterFormat {
        weight: Some(FontWeight::Bold), slant: None,
    }).unwrap();
    original.set_body_character_format(TextRange { paragraph: FIRST, bytes: "앞🙂".len().."앞🙂뒤".len() }, CharacterFormat {
        weight: None, slant: Some(FontSlant::Italic),
    }).unwrap();

    for format in FORMATS {
        let mut document = open_document(&original.encode(format).unwrap()).unwrap();
        assert!(document.pictures_in_paragraph(FIRST).unwrap().is_empty());
        let at = TextPosition { paragraph: FIRST, byte: "앞🙂".len() };
        let address = document.insert_inline_png(at, PageLength(1_800), PageLength(1_200), &png).unwrap();
        assert_eq!(address.anchor, FIRST);
        assert_eq!(document.pictures_in_paragraph(FIRST).unwrap(), [address]);
        let picture = document.body_png_picture(address).unwrap();
        assert_eq!((picture.width, picture.height), (PageLength(1_800), PageLength(1_200)));
        assert_eq!((picture.natural_width_px, picture.natural_height_px), (2, 1));
        assert!(picture.inline);
        assert_eq!(picture.png, png);

        let mut document = open_document(&document.encode(format).unwrap()).unwrap();
        let address = document.pictures_in_paragraph(FIRST).unwrap()[0];
        assert_eq!(document.body_png_picture(address).unwrap(), picture);
        let layout = document.layout(PageRange(0..1)).unwrap();
        let page = &layout.pages[0];
        let bounds = page.pictures[0].bounds;
        assert_eq!(page.picture_at(bounds.x + 1.0, bounds.y + 1.0), Some(address));
        assert_eq!(page.picture_at(bounds.x + bounds.width, bounds.y), None);
        let before = document.encode(format).unwrap();
        assert_eq!(document.resize_inline_png(address, PageLength(0), picture.height), Err(PictureError::InvalidSize));
        assert_eq!(document.encode(format).unwrap(), before);
        let width = PageLength(2_250);
        let height = PageLength(1_500);
        document.resize_inline_png(address, width, height).unwrap();
        let picture = rhwp_wrap::BodyPngPicture { width, height, ..picture };

        let reopened = open_document(&document.encode(format).unwrap()).unwrap();
        let address = reopened.pictures_in_paragraph(FIRST).unwrap()[0];
        assert_eq!(reopened.body_png_picture(address).unwrap(), picture);
        assert_eq!(reopened.paragraph_text(FIRST).unwrap(), "앞🙂뒤");
        let layout = reopened.layout(PageRange(0..1)).unwrap();
        let bounds = layout.pages[0].pictures[0].bounds;
        assert!((bounds.width - 30.0).abs() < 0.02);
        assert!((bounds.height - 20.0).abs() < 0.02);
        let text = &layout.pages[0].text;
        assert!(text.iter().any(|run| run.text.contains('앞') && run.font_weight == FontWeight::Bold));
        assert!(text.iter().any(|run| run.text.contains('뒤') && run.font_slant == FontSlant::Italic));
    }
}

#[test]
fn malformed_animated_and_overlimit_pictures_leave_the_containers_unchanged() {
    let mut document = new_document(NewDocument::default()).unwrap();
    let at = TextPosition { paragraph: FIRST, byte: 0 };
    let before = FORMATS.map(|format| document.encode(format).unwrap());
    let valid = png(false);
    let mut corrupt = valid.clone();
    let idat = corrupt.windows(4).position(|bytes| bytes == b"IDAT").unwrap();
    corrupt[idat + 5] ^= 0xFF;
    let mut large = valid.clone();
    large[16..20].copy_from_slice(&4097u32.to_be_bytes());
    let mut trailing = valid.clone();
    trailing.push(0);
    for (bytes, expected) in [
        (corrupt, PictureError::InvalidPng),
        (trailing, PictureError::InvalidPng),
        (large, PictureError::ImageLimit),
        (png(true), PictureError::UnsupportedContent),
    ] {
        assert_eq!(document.insert_inline_png(at, PageLength(750), PageLength(750), &bytes), Err(expected));
    }
    assert_eq!(document.insert_inline_png(at, PageLength(0), PageLength(750), &valid), Err(PictureError::InvalidSize));
    let invalid = TextPosition { byte: 1, ..at };
    assert_eq!(document.insert_inline_png(invalid, PageLength(750), PageLength(750), &valid), Err(PictureError::InvalidPosition));
    assert_eq!(document.body_png_picture(PictureAddress { anchor: FIRST, control: usize::MAX }), Err(PictureError::PictureNotFound));
    assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);
}
