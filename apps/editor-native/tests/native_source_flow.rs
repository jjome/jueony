use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentError, DocumentFormat, DocumentSourceLocation,
    Paragraph, ReplaceCellText, ReplaceText, TextPosition, TextRange, open,
};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };

#[test]
fn reference_locations_require_a_current_version_and_keep_original_bytes() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let text = "본문 😀";
    let authored = editor.replace_text(ReplaceText {
        version: blank,
        range: TextRange { paragraph: BODY, bytes: 0..0 },
        replacement: text,
    }).unwrap();
    let table = editor.insert_table(
        authored, TextPosition { paragraph: BODY, byte: text.len() }, 1, 2,
    ).unwrap();
    let anchor = Paragraph { index: 1, ..BODY };
    let address = editor.tables(table, anchor).unwrap()[0];
    let cell = CellParagraph { table: address, row: 0, column: 0, paragraph: 0 };
    let current = editor.replace_cell_text(ReplaceCellText {
        version: table,
        range: CellTextRange { paragraph: cell, bytes: 0..0 },
        replacement: "근거 셀",
    }).unwrap().version;
    let body = DocumentSourceLocation::Body(BODY);
    let reference = DocumentSourceLocation::Cell(cell);
    assert!(matches!(editor.source_locations(authored), Err(DocumentError::StaleVersion)));
    assert_eq!(editor.source_text(table, reference), Err(DocumentError::StaleVersion));

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(current, format).unwrap();
        let opened = editor.open_document(&bytes).unwrap();
        let before_read = editor.encode_document(opened, format).unwrap();
        let addresses: Vec<_> = editor.source_locations(opened).unwrap().collect();
        assert_eq!(&addresses[..2], &[body, reference]);
        assert_eq!(editor.source_text(opened, body).unwrap(), text);
        assert_eq!(editor.source_text(opened, reference).unwrap(), "근거 셀");
        assert_eq!(editor.source_text(opened, DocumentSourceLocation::Body(anchor)), Err(DocumentError::Unsupported));
        assert_eq!(editor.encode_document(opened, format).unwrap(), before_read);
        assert_eq!(editor.undo(opened), Err(DocumentError::HistoryUnavailable));
    }
}
