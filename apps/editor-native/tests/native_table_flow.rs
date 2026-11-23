use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentError, DocumentFormat, DocumentVersion, Jueony, Paragraph,
    ReplaceCellText, TextPosition, open,
};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };

fn first_cell(editor: &Jueony, version: DocumentVersion) -> CellParagraph {
    let tables = editor.tables(version, BODY).unwrap();
    assert_eq!(tables.len(), 1);
    CellParagraph { table: tables[0], row: 0, column: 0, paragraph: 0 }
}

#[test]
fn table_commands_bind_the_cell_edit_to_a_version_and_round_trip_it() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let table = editor.insert_table(blank, TextPosition { paragraph: BODY, byte: 0 }, 2, 2).unwrap();
    let address = first_cell(&editor, table);
    let edited = editor.replace_cell_text(ReplaceCellText {
        version: table,
        range: CellTextRange { paragraph: address, bytes: 0..0 },
        replacement: "표 셀🙂",
    }).unwrap();

    assert_eq!(edited.caret.paragraph, address);
    assert_eq!(edited.caret.byte, "표 셀🙂".len());
    assert_eq!(editor.cell_paragraph(table, address), Err(DocumentError::StaleVersion));
    let matching = editor.replace_cell_text(ReplaceCellText {
        version: edited.version,
        range: CellTextRange { paragraph: address, bytes: 0..edited.caret.byte },
        replacement: "표 셀🙂",
    }).unwrap();
    assert_eq!(matching.version, edited.version);
    assert_eq!(editor.cell_paragraph(edited.version, CellParagraph { column: 1, ..address }).unwrap(), "");
    assert_eq!(editor.page_layout(edited.version, 0..1).unwrap().pages[0].tables.len(), 1);

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(edited.version, format).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        let reopened_cell = first_cell(&editor, reopened);
        assert_eq!(editor.cell_paragraph(reopened, reopened_cell).unwrap(), "표 셀🙂");
        let neighbor = CellParagraph { column: 1, ..reopened_cell };
        assert_eq!(editor.cell_paragraph(reopened, neighbor).unwrap(), "");
    }

    let undone = editor.undo(edited.version).unwrap();
    assert_eq!(editor.cell_paragraph(undone, address).unwrap(), "");
    let redone = editor.redo(undone).unwrap();
    assert_eq!(editor.cell_paragraph(redone, address).unwrap(), "표 셀🙂");
}
