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
        let [first, second] = document.direct_body_rectangle_pair(0).unwrap().expect("eligible pair");
        let address = |o: rhwp_wrap::BodyObjectAddress| (o.anchor.section, o.anchor.paragraph, o.control);
        assert!(address(first.owner) < address(second.owner));
        assert_ne!(first.bounds, second.bounds);
        assert!(document.layout(PageRange(0..1)).unwrap().pages[0].basic_rectangle.is_none());
        let total = document.layout(PageRange(0..0)).unwrap().total_pages;
        for page in 1..total {
            assert_eq!(document.direct_body_rectangle_pair(page), Ok(None));
        }
        assert_eq!(document.direct_body_rectangle_pair(total), Err(LayoutDocumentError::InvalidPageRange));
        assert_eq!(document.encode(format).unwrap(), before);
        assert_eq!(document.direct_body_rectangle_pair(0).unwrap(), Some([first, second]));
        for fixture in [&single, &unsupported] {
            let bytes = fixture.encode(format).unwrap();
            let document = open_document(&bytes).unwrap();
            assert!(document.direct_body_rectangle_pair(0).unwrap().is_none());
        }
        assert!(open_document(&single.encode(format).unwrap()).unwrap().layout(PageRange(0..1)).unwrap().pages[0].basic_rectangle.is_some());
        eprintln!("{format:?}: ordered owners {:?}, {:?}; original bytes preserved", first.owner, second.owner);
    }
}
