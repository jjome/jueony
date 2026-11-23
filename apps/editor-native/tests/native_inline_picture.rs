#![cfg(windows)]

use jueony_editor_native::{DocumentError, DocumentFormat, PageLength, Paragraph, TextPosition, open};

fn png_fixture() -> Vec<u8> {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, 2, 1);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[255, 10, 30, 128, 0, 80, 230, 255]).unwrap();
    writer.finish().unwrap();
    png
}

#[test]
fn picture_edit_and_history_preserve_visible_png_in_both_formats() {
    let png = png_fixture();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    assert_eq!(editor.insert_inline_png(blank, at, PageLength(2400), PageLength(1200), b"bad PNG"),
        Err(DocumentError::InvalidImage));
    let inserted = editor.insert_inline_png(blank, at, PageLength(2400), PageLength(1200), &png).unwrap();
    assert_eq!(inserted.revision, blank.revision + 1);
    assert_eq!(editor.insert_inline_png(blank, at, PageLength(2400), PageLength(1200), &png),
        Err(DocumentError::StaleVersion));

    let undone = editor.undo(inserted).unwrap();
    assert!(editor.page_layout(undone, 0..1).unwrap().pages[0].pictures.is_empty());
    let redone = editor.redo(undone).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(redone, format).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        let page = editor.page_layout(reopened, 0..1).unwrap().pages.pop().unwrap();
        assert_eq!(page.pictures.len(), 1, "{format:?}");
        let picture = &page.pictures[0];
        assert_eq!(picture.png, png);
        assert!((picture.bounds.width - 32.0).abs() < 0.02);
        assert!((picture.bounds.height - 16.0).abs() < 0.02);
        assert!(picture.bounds.x > 0.0 && picture.bounds.y > 0.0);
    }
}
