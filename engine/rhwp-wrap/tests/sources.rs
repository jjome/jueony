use rhwp_wrap::{
    new_document, open_document, BodyParagraph, CellParagraph, CellTextRange, Document,
    DocumentEdit, DocumentFormat, DocumentSourceLocation, NewDocument, SourceReadError,
    TextPosition, TextRange,
};

fn body(paragraph: usize) -> BodyParagraph {
    BodyParagraph { section: 0, paragraph }
}

fn insert(document: &mut Document, target: BodyParagraph, replacement: &str) {
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: target, bytes: 0..0 }, replacement,
    }).unwrap();
}

fn check(document: &Document) {
    let table = document.tables_in_paragraph(body(1)).unwrap()[0];
    let entries = [
        (DocumentSourceLocation::Body(body(0)), "본문🙂"),
        (DocumentSourceLocation::Cell(CellParagraph { table, row: 0, column: 0, paragraph: 0 }), "첫 셀"),
        (DocumentSourceLocation::Cell(CellParagraph { table, row: 0, column: 1, paragraph: 0 }), ""),
        (DocumentSourceLocation::Cell(CellParagraph { table, row: 1, column: 0, paragraph: 0 }), "둘째 행"),
        (DocumentSourceLocation::Cell(CellParagraph { table, row: 1, column: 1, paragraph: 0 }), "끝셀😀"),
        (DocumentSourceLocation::Body(body(2)), "표 뒤"),
        (DocumentSourceLocation::Body(body(3)), ""),
    ];
    let actual: Vec<_> = document.source_locations().collect();
    assert_eq!(actual, entries.map(|(location, _)| location));
    for (location, expected) in entries {
        assert_eq!(document.source_text(location), Ok(expected));
    }
    let invalid = DocumentSourceLocation::Cell(CellParagraph { table, row: 0, column: 2, paragraph: 0 });
    assert_eq!(document.source_text(invalid), Err(SourceReadError::NotFound));
    assert_eq!(document.source_text(DocumentSourceLocation::Body(body(1))), Err(SourceReadError::UnsupportedContent));
}

#[test]
fn explicit_sources_keep_original_position_and_order_through_both_file_formats() {
    let mut document = new_document(NewDocument::default()).unwrap();
    insert(&mut document, body(0), "본문🙂");
    document.apply(DocumentEdit::InsertTable {
        at: TextPosition { paragraph: body(0), byte: "본문🙂".len() }, rows: 2, columns: 2,
    }).unwrap();
    insert(&mut document, body(2), "표 뒤");
    let table = document.tables_in_paragraph(body(1)).unwrap()[0];
    for (row, column, text) in [(0, 0, "첫 셀"), (1, 0, "둘째 행"), (1, 1, "끝셀😀")] {
        document.replace_cell_text(CellTextRange {
            paragraph: CellParagraph { table, row, column, paragraph: 0 }, bytes: 0..0,
        }, text).unwrap();
    }

    check(&document);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let existing = document.encode(format).unwrap();
        let source = open_document(&existing).unwrap();
        let before_read = source.encode(format).unwrap();
        check(&source);
        assert!(source.encode(format).unwrap() == before_read, "{format:?} changed after reading");
    }
}
