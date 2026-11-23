use super::*;

// Build a deterministic synthetic three-page PDF with a blank middle page.
pub(crate) fn document(first: &str, last: &str) -> Vec<u8> {
    let page = |contents| format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 500] /Resources << /Font << /F1 6 0 R >> >> /Contents {contents} 0 R >>"
    );
    let stream = |text: &str| {
        let body = format!("BT /F1 12 Tf 40 450 Td ({text}) Tj ET\n");
        format!("<< /Length {} >>\nstream\n{body}endstream", body.len())
    };
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Count 3 /Kids [3 0 R 4 0 R 5 0 R] >>".to_owned(),
        page(7), page(8), page(9),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        stream(first), "<< /Length 0 >>\nstream\nendstream".to_owned(), stream(last),
    ];
    let mut pdf = "%PDF-1.4\n".to_owned();
    let mut offsets = Vec::new();
    for (position, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.push_str(&format!("{} 0 obj\n{object}\nendobj\n", position + 1));
    }
    let xref = pdf.len();
    pdf.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1));
    for offset in offsets {
        pdf.push_str(&format!("{offset:010} 00000 n \n"));
    }
    pdf.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1,
    ));
    pdf.into_bytes()
}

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
