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

#[test]
fn g126_pdf_text_is_cited_by_page_and_refused_after_the_file_changes() {
    let source = document("Budget 48,000,000", "Completion 2026-12-18");
    // The page texts the extractor returns for this file, with its empty middle page.
    let pages = vec!["Budget 48,000,000".to_owned(), String::new(), "Completion 2026-12-18".to_owned()];
    let index = PdfReferenceIndex { fingerprint: pdf_fingerprint(&source).unwrap(), pages };
    assert_eq!(index.page_count(), 3);
    let found = index.find("2026-12-18").unwrap();
    let [citation] = found.citations.as_slice() else { panic!("{} citations", found.citations.len()) };
    assert_eq!((citation.page(), citation.bytes()), (3, 11..21));
    assert_eq!(index.read(&source, citation).unwrap(), "2026-12-18");
    // No answer is an empty result; a blank query is refused.
    assert!(index.find("2026-12-19").unwrap().citations.is_empty());
    assert!(matches!(index.find("  "), Err(PdfReferenceError::InvalidQuery)));

    let changed = document("Budget 48,000,000", "Completion 2026-12-19");
    assert!(matches!(index.read(&changed, citation), Err(PdfReferenceError::StaleCitation)));
    assert!(matches!(index.read(b"replaced", citation), Err(PdfReferenceError::StaleCitation)));
    let reread = PdfReferenceIndex {
        fingerprint: pdf_fingerprint(&changed).unwrap(),
        pages: vec!["Budget 48,000,000".to_owned(), String::new(), "Completion 2026-12-19".to_owned()],
    };
    assert!(matches!(reread.read(&changed, citation), Err(PdfReferenceError::StaleCitation)), "an old citation is not carried over");
    assert!(matches!(pdf_fingerprint(b"PK\x03\x04"), Err(PdfReferenceError::InvalidPdf)));
}

#[test]
fn g126_reviewed_ocr_text_is_searched_only_on_its_own_page() {
    let source = document("scan", "scan");
    let index = PdfReferenceIndex::from_ocr_page(&source, 2, "스캔 예산 48,000,000원".to_owned()).unwrap();
    assert_eq!(index.page_count(), 2);
    let found = index.find("48,000,000").unwrap();
    let [citation] = found.citations.as_slice() else { panic!("{} citations", found.citations.len()) };
    assert_eq!((citation.page(), citation.bytes()), (2, "스캔 예산 ".len().."스캔 예산 48,000,000".len()));
    assert_eq!(index.read(&source, citation).unwrap(), "48,000,000");
    assert!(index.find("scan").unwrap().citations.is_empty(), "pages without reviewed text are not searched");
    assert!(matches!(PdfReferenceIndex::from_ocr_page(b"not a pdf", 1, "x".to_owned()), Err(PdfReferenceError::InvalidPdf)));
    assert!(matches!(PdfReferenceIndex::from_ocr_page(&source, 0, "x".to_owned()), Err(PdfReferenceError::LimitReached)));
}

#[test]
#[ignore = "requires a trusted local pdftotext path in JUEONY_PDFTOTEXT"]
fn g126_poppler_extracts_every_page_of_a_pdf_for_search() {
    let executable = std::env::var_os("JUEONY_PDFTOTEXT").expect("set JUEONY_PDFTOTEXT");
    let tool = PopplerPdfExtractor::new(Path::new(&executable)).unwrap();
    let source = document("Budget 48000", "Completion 2026-12-18");
    let index = tool.extract(&source).unwrap();
    assert_eq!(index.page_count(), 3);
    let found = index.find("Budget 48000").unwrap();
    let [citation] = found.citations.as_slice() else { panic!("{} citations", found.citations.len()) };
    assert_eq!((citation.page(), index.read(&source, citation).unwrap()), (1, "Budget 48000"));
    assert!(index.find("Budget 51000").unwrap().citations.is_empty());
}
