use jueony_editor_native::{
    CellParagraph, CellTextPosition, CellTextRange, DocumentError, DocumentFormat, Paragraph,
    ReplaceCellText, TextPosition, open,
};

const ANCHOR: Paragraph = Paragraph { section: 0, index: 0 };

#[test]
fn resolves_cell_text_coordinates_at_the_requested_document_version() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let table = editor.insert_table(blank, TextPosition { paragraph: ANCHOR, byte: 0 }, 2, 2).unwrap();
    let address = editor.tables(table, ANCHOR).unwrap()[0];
    let paragraph = CellParagraph { table: address, row: 0, column: 0, paragraph: 0 };
    let written = editor.replace_cell_text(ReplaceCellText {
        version: table,
        range: CellTextRange { paragraph, bytes: 0..0 },
        replacement: "셀😀끝",
    }).unwrap().version;
    let position = CellTextPosition { paragraph, byte: "셀😀".len() };
    assert_eq!(editor.cell_caret_rect(table, position), Err(DocumentError::StaleVersion));
    assert_eq!(editor.hit_test_cell(table, 0, 0.0, 0.0), Err(DocumentError::StaleVersion));

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(written, format).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        let caret = editor.cell_caret_rect(reopened, position).unwrap();
        assert_eq!(caret.page_index, 0);
        assert!(caret.height > 0.0);
        assert_eq!(editor.hit_test_cell(reopened, 0, caret.x, caret.y + caret.height / 2.0).unwrap(), Some(position));
        assert_eq!(editor.hit_test_cell(reopened, 0, 0.0, 0.0).unwrap(), None);
        assert_eq!(editor.hit_test_cell(reopened, 1, caret.x, caret.y), Err(DocumentError::InvalidPageRange));
        assert_eq!(editor.cell_caret_rect(reopened, CellTextPosition { byte: 4, ..position }), Err(DocumentError::InvalidRange));
    }
}

#[cfg(windows)]
#[test]
fn cell_geometry_and_full_preview_agree_on_a_page_with_embedded_pngs() {
    use jueony_editor_native::PageLength;

    let mut editor = open();
    let version = editor.create_document().unwrap();
    let split = editor.split_paragraph(version, TextPosition { paragraph: ANCHOR, byte: 0 }).unwrap();
    let table = editor.insert_table(split.version, TextPosition { paragraph: ANCHOR, byte: 0 }, 2, 2).unwrap();
    let address = editor.tables(table, ANCHOR).unwrap()[0];
    let paragraph = CellParagraph { table: address, row: 0, column: 0, paragraph: 0 };
    let at = CellTextPosition { paragraph, byte: 0 };
    let original = editor.cell_caret_rect(table, at).unwrap();

    let mut png = Vec::new();
    let encoder = png::Encoder::new(&mut png, 2, 1);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[0, 128]).unwrap();
    writer.finish().unwrap();
    let version = editor.insert_inline_png(table, split.caret, PageLength(1800), PageLength(900), &png).unwrap();
    let layout = editor.page_layout(version, 0..1).unwrap();
    assert_eq!(layout.pages[0].pictures[0].png, png);
    assert_eq!(editor.cell_caret_rect(version, at).unwrap(), original);
    assert_eq!(editor.hit_test_cell(version, 0, original.x, original.y + original.height / 2.0).unwrap(), Some(at));
}
