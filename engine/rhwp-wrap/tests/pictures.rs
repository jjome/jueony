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

#[test]
fn single_png_body_page_identifies_text_asset_anchor_and_rejects_other_owners() {
    let png = png(false);
    let mut input = new_document(NewDocument::default()).unwrap();
    input.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: FIRST, bytes: 0..0 }, replacement: "앞쪽그림본문뒤쪽",
    }).unwrap();
    for (paragraph, text) in ["앞쪽", "그림본문"].into_iter().enumerate() {
        input.insert_page_break(TextPosition {
            paragraph: BodyParagraph { paragraph, ..FIRST }, byte: text.len(),
        }).unwrap();
    }
    let anchor = TextPosition { paragraph: BodyParagraph { paragraph: 1, ..FIRST }, byte: "그림본문".len() };
    let owner = input.insert_inline_png(anchor, PageLength(1800), PageLength(1200), &png).unwrap();
    for format in FORMATS {
        let mut document = open_document(&input.encode(format).unwrap()).unwrap();
        let before = document.encode(format).unwrap();
        let source = document.inspect_single_png_body_page(1, owner).unwrap();
        assert_eq!((source.page, source.owner, source.anchor), (1, owner, anchor));
        assert_eq!(source.text, "그림본문");
        assert_eq!(source.embedded_resource_position, 1);
        assert_eq!(source.picture.png, png);
        assert_eq!((source.picture.width, source.picture.height), (PageLength(1800), PageLength(1200)));
        assert!(document.inspect_single_png_body_page(0, owner).is_err());
        assert!(document.inspect_single_png_body_page(1, PictureAddress { control: owner.control + 1, ..owner }).is_err());
        assert_eq!(document.encode(format).unwrap(), before);
        document.insert_inline_png(TextPosition { paragraph: FIRST, byte: 0 }, PageLength(1800), PageLength(1200), &png).unwrap();
        let complex = document.encode(format).unwrap();
        assert!(document.inspect_single_png_body_page(1, owner).is_err());
        assert_eq!(document.encode(format).unwrap(), complex);
    }
}
