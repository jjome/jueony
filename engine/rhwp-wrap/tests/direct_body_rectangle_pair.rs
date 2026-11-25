use rhwp_wrap::{DocumentFormat, LayoutDocumentError, PageRange, open_document};

#[test]
fn exact_pair_in_hwp_and_hwpx() {
    let source = open_document(include_bytes!("fixtures/direct-body-rectangle-pair.hwpx")).unwrap();
    let single = open_document(include_bytes!("../../../apps/editor-native/tests/fixtures/basic-rectangle.hwpx")).unwrap();
    let unsupported = open_document(include_bytes!("../../../apps/editor-native/tests/fixtures/basic-rectangle-overlap.hwpx")).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = source.encode(format).unwrap();
        let document = open_document(&bytes).unwrap();
        let before = document.encode(format).unwrap();
        let pdf = document.export_pdf(PageRange(0..1)).unwrap();
        let layout = document.layout(PageRange(0..1)).unwrap();
        let [first, second] = layout.pages[0].basic_rectangle_pair.expect("eligible pair");
        let address = |o: rhwp_wrap::BodyObjectAddress| (o.anchor.section, o.anchor.paragraph, o.control);
        assert!(address(first.owner) < address(second.owner));
        assert_ne!(first.bounds, second.bounds);
        assert!(layout.pages[0].basic_rectangle.is_none());
        let total = document.layout(PageRange(0..0)).unwrap().total_pages;
        for page in 1..total {
            assert_eq!(document.layout(PageRange(page..page + 1)).unwrap().pages[0].basic_rectangle_pair, None);
        }
        assert!(matches!(document.layout(PageRange(total..total + 1)), Err(LayoutDocumentError::InvalidPageRange)));
        assert_eq!(document.encode(format).unwrap(), before);
        assert!(pdf.starts_with(b"%PDF-"));
        assert!(document.export_pdf(PageRange(0..1)).unwrap() == pdf, "layout projection changed PDF output");
        assert!(document.preview_pdf_pages(&[0]).unwrap() == pdf, "print preview differs from PDF export");
        assert_eq!(document.layout(PageRange(0..1)).unwrap().pages[0].basic_rectangle_pair, Some([first, second]));
        for fixture in [&single, &unsupported] {
            let bytes = fixture.encode(format).unwrap();
            let document = open_document(&bytes).unwrap();
            assert!(document.layout(PageRange(0..1)).unwrap().pages[0].basic_rectangle_pair.is_none());
        }
        assert!(open_document(&single.encode(format).unwrap()).unwrap().layout(PageRange(0..1)).unwrap().pages[0].basic_rectangle.is_some());
        eprintln!("{format:?}: ordered owners {:?}, {:?}; original bytes preserved", first.owner, second.owner);
    }
}

#[test]
fn png_layout_keeps_native_print_input_in_both_formats() {
    use rhwp_wrap::{BodyParagraph, NewDocument, PageLength, TextPosition, new_document};
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, 1, 1);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[15, 95, 220]).unwrap();
    writer.finish().unwrap();
    let mut source = new_document(NewDocument::default()).unwrap();
    let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 };
    source.insert_inline_png(at, PageLength(1800), PageLength(1200), &png).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let document = open_document(&source.encode(format).unwrap()).unwrap();
        let before = document.export_pdf(PageRange(0..1)).unwrap();
        let page = document.layout(PageRange(0..1)).unwrap().pages.remove(0);
        assert!(!page.pictures.is_empty());
        assert!(page.basic_rectangle_pair.is_none());
        assert!(document.preview_pdf_pages(&[0]).unwrap() == before, "PNG preview changed the PDF print input");
    }
}
