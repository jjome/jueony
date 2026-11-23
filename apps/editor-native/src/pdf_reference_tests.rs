use super::*;

#[path = "../tests/support/pdf_fixture.rs"]
mod fixture;
pub(crate) use fixture::document;

#[test]
fn literal_search_preserves_utf8_page_offsets_and_caps_results() {
    let source = b"%PDF-test";
    let fingerprint = pdf_fingerprint(source).unwrap();
    let pages = vec!["앞 예산 3원".to_owned(), "예산 ".repeat(MAX_MATCHES)];
    let index = PdfReferenceIndex { fingerprint, pages };
    let matches = index.find("예산").unwrap();
    assert!(matches.has_more);
    assert_eq!(matches.citations.len(), MAX_MATCHES);
    let citation = &matches.citations[0];
    assert_eq!(citation.page(), 1);
    assert_eq!(citation.bytes(), 4..10);
    assert_eq!(index.read(source, citation).unwrap(), "예산");
    assert!(index.find("없는 문구").unwrap().citations.is_empty());
    assert!(matches!(index.find(" "), Err(PdfReferenceError::InvalidQuery)));
}

#[test]
#[ignore = "requires a trusted local pdftotext path in JUEONY_PDFTOTEXT"]
fn poppler_extracts_pages_and_reuses_only_an_unchanged_pdf() {
    let executable = std::env::var_os("JUEONY_PDFTOTEXT").expect("set JUEONY_PDFTOTEXT");
    let tool = PopplerPdfExtractor::new(Path::new(&executable)).unwrap();
    let source = document("Budget 48000", "Completion 2026-12-18");
    let mut index = tool.extract(&source).unwrap();
    assert_eq!(index.page_count(), 3);
    let matches = index.find("2026-12-18").unwrap();
    let citation = &matches.citations[0];
    assert_eq!(citation.page(), 3);
    assert_eq!(citation.bytes(), 11..21);
    assert_eq!(index.read(&source, citation).unwrap(), "2026-12-18");
    assert!(index.find("unknown answer").unwrap().citations.is_empty());

    let missing_tool = PopplerPdfExtractor::new(&Path::new(&executable).with_extension("missing")).unwrap();
    assert!(!index.refresh(&source, &missing_tool).unwrap());
    let next = document("Budget 51000", "Completion 2026-12-19");
    assert!(matches!(index.read(&next, citation), Err(PdfReferenceError::StaleCitation)));
    assert!(matches!(index.read(b"replaced", citation), Err(PdfReferenceError::StaleCitation)));
    assert!(matches!(index.refresh(&next, &missing_tool), Err(PdfReferenceError::Io(_))));
    assert_eq!(index.read(&source, citation).unwrap(), "2026-12-18");
    assert!(index.refresh(&next, &tool).unwrap());
    assert!(matches!(index.read(&source, citation), Err(PdfReferenceError::StaleCitation)));
    assert!(index.find("2026-12-18").unwrap().citations.is_empty());
    assert!(matches!(tool.extract(b"%PDF-invalid"), Err(PdfReferenceError::ExtractionFailed(_))));
    assert!(matches!(tool.extract(b"not a PDF"), Err(PdfReferenceError::InvalidPdf)));
}
