use rhwp_wrap::{
    new_document, BodyParagraph, Document, DocumentEdit, DocumentFormat, NewDocument, PageRange,
    PdfExportError, TextPosition, TextRange,
};

const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const FIRST_MARKER: &str = "첫째 쪽 확인";
const SECOND_MARKER: &str = "둘째 쪽 확인";

fn insert(document: &mut Document, at: TextPosition, text: &str) {
    document
        .apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: at.paragraph, bytes: at.byte..at.byte },
            replacement: text,
        })
        .unwrap();
}

fn two_pages() -> Document {
    let mut document = new_document(NewDocument::default()).unwrap();
    let mut at = TextPosition { paragraph: FIRST, byte: 0 };
    for index in 0..100 {
        let line = if index == 0 { FIRST_MARKER } else { "한글 본문" };
        insert(&mut document, at, line);
        at.byte += line.len();
        if document.layout(PageRange(0..0)).unwrap().total_pages == 2 {
            insert(&mut document, at, &format!(" {SECOND_MARKER}"));
            return document;
        }
        at = document
            .apply(DocumentEdit::SplitParagraph { at })
            .unwrap()
            .insertion_end
            .unwrap();
    }
    panic!("the default A4 template did not reach a second page");
}

fn media_boxes(bytes: &[u8]) -> Vec<[f64; 4]> {
    assert!(bytes.starts_with(b"%PDF-"));
    String::from_utf8_lossy(bytes)
        .lines()
        .filter_map(|line| line.trim().strip_prefix("/MediaBox ["))
        .map(|box_text| {
            let coordinates: Vec<f64> = box_text.strip_suffix(']').unwrap()
                .split_whitespace().map(|value| value.parse().unwrap()).collect();
            coordinates.try_into().unwrap()
        })
        .collect()
}

#[test]
fn exports_requested_pages_with_preview_dimensions_and_embedded_text() {
    let document = two_pages();
    let source = document.layout(PageRange(0..2)).unwrap();
    assert_eq!(source.total_pages, 2);

    let all = document.export_pdf(PageRange(0..2)).unwrap();
    let selected = document.export_pdf(PageRange(1..2)).unwrap();
    let all_boxes = media_boxes(&all);
    assert_eq!(all_boxes.len(), 2);
    assert_eq!(media_boxes(&selected), vec![all_boxes[1]]);
    for (bounds, page) in all_boxes.iter().zip(&source.pages) {
        assert_eq!(bounds[..2], [0.0, 0.0]);
        assert!((bounds[2] - page.size.width * 0.75).abs() < 0.02);
        assert!((bounds[3] - page.size.height * 0.75).abs() < 0.02);
    }
    assert!(selected.windows(10).any(|bytes| bytes == b"/ToUnicode"));

    if let Some(output_dir) = std::env::var_os("JUEONY_PDF_TEST_OUTPUT") {
        let output_dir = std::path::PathBuf::from(output_dir);
        std::fs::write(output_dir.join("all-pages.pdf"), all).unwrap();
        std::fs::write(output_dir.join("second-page.pdf"), selected).unwrap();
    }
}

#[test]
fn rejects_invalid_or_empty_page_ranges_without_changing_document_bytes() {
    let document = new_document(NewDocument::default()).unwrap();
    let original = document.encode(DocumentFormat::Hwp).unwrap();
    let reversed = std::ops::Range { start: 1, end: 0 };
    for range in [0..0, 1..1, 0..2, 1..2, reversed] {
        assert_eq!(document.export_pdf(PageRange(range)), Err(PdfExportError::InvalidPageRange));
    }
    assert_eq!(document.encode(DocumentFormat::Hwp).unwrap(), original);
}

#[test]
fn owned_color_print_preserves_noneligible_pdf_and_page_order() {
    let ordinary = new_document(NewDocument::default()).unwrap().encode(DocumentFormat::Hwpx).unwrap();
    let table = include_bytes!("../../../apps/editor-native/tests/fixtures/nr17-merged-numbering.hwpx");
    let multiple = two_pages().encode(DocumentFormat::Hwpx).unwrap();
    for (bytes, pages) in [(&ordinary[..], &[0][..]), (&table[..], &[0][..]), (&multiple[..], &[1, 0][..])] {
        let core = rhwp::DocumentCore::from_bytes(bytes).unwrap();
        let document = rhwp_wrap::open_document(bytes).unwrap();
        assert_eq!(document.preview_pdf_pages(pages).unwrap(), core.render_pages_pdf_native(pages).unwrap());
    }

    let mut linked = rhwp::DocumentCore::from_bytes(
        include_bytes!("../../../apps/editor-native/tests/fixtures/win32-input-field.hwpx"),
    ).unwrap();
    let anchor = rhwp::document_core::hyperlink::HyperlinkTarget::body(0, 0);
    linked.insert_hyperlink_native(&anchor, 0, 1, "https://example.invalid/n042").unwrap();
    assert_eq!(linked.render_pages_pdf_native_with_owned_color_slot(&[0]).unwrap(),
        linked.render_pages_pdf_native(&[0]).unwrap());
}
