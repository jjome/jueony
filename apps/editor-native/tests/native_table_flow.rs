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
    let layout = editor.page_layout(edited.version, 0..1).unwrap();
    let page = &layout.pages[0];
    assert_eq!(page.tables.len(), 1);
    assert_eq!(page.table_cells.len(), 4);
    let bounds = page.table_cells.iter()
        .find(|cell| cell.table == address.table && cell.row == 0 && cell.column == 0)
        .unwrap().bounds;
    let hit = page.table_cell_at(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).unwrap();
    assert_eq!((hit.table, hit.row, hit.column), (address.table, 0, 0));
    assert!(page.table_cell_at(f64::NAN, bounds.y).is_none());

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

#[test]
fn row_insertion_moves_the_existing_cell_and_restores_with_one_undo() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let version = editor.insert_table(blank, TextPosition { paragraph: BODY, byte: 0 }, 2, 2).unwrap();
    let first = first_cell(&editor, version);
    let original = CellParagraph { row: 1, column: 1, ..first };
    let filled = editor.replace_cell_text(ReplaceCellText {
        version,
        range: CellTextRange { paragraph: original, bytes: 0..0 },
        replacement: "기존 셀",
    }).unwrap().version;
    assert_eq!(editor.insert_table_row(version, first.table, 1), Err(DocumentError::StaleVersion));
    assert_eq!(editor.insert_table_row(filled, first.table, 3), Err(DocumentError::InvalidRange));
    let row = editor.insert_table_row(filled, first.table, 1).unwrap();
    assert_eq!(row.inserted_row, 1);
    assert_eq!((row.dimensions.rows, row.dimensions.columns), (3, 2));
    assert_eq!(row.table, first.table);
    assert_eq!(editor.cell_paragraph(row.version, original).unwrap(), "");
    let shifted = CellParagraph { row: 2, ..original };
    assert_eq!(editor.cell_paragraph(row.version, shifted).unwrap(), "기존 셀");

    let undone = editor.undo(row.version).unwrap();
    assert_eq!(editor.cell_paragraph(undone, original).unwrap(), "기존 셀");
    assert_eq!(editor.cell_paragraph(undone, shifted), Err(DocumentError::InvalidRange));
    let redone = editor.redo(undone).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(redone, format).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        assert_eq!(editor.cell_paragraph(reopened, shifted).unwrap(), "기존 셀");
        assert_eq!(editor.cell_paragraph(reopened, original).unwrap(), "");
    }
}

#[test]
fn exact_hwpx_table_split_is_one_domain_history_entry() {
    let original = include_bytes!("fixtures/a048-exact-split.hwpx");
    let mut editor = open();
    let version = editor.open_document(original).unwrap();
    let front = first_cell(&editor, version).table;
    assert!(editor.split_table_at_row(version, front, 0).is_err());
    let (edited, rear) = editor.split_table_at_row(version, front, 1).unwrap();
    assert_eq!(edited.revision, version.revision + 1);
    assert_eq!(rear.anchor.index, front.anchor.index + 2);
    assert_eq!(editor.split_table_at_row(version, front, 1), Err(DocumentError::StaleVersion));
    let bytes = editor.encode_document(edited, DocumentFormat::Hwpx).unwrap();
    let mut reader = open();
    let saved = reader.open_document(&bytes).unwrap();
    assert_eq!(reader.tables(saved, rear.anchor).unwrap(), vec![rear]);
    assert_eq!(reader.cell_paragraph(saved, CellParagraph {
        table: rear, row: 0, column: 0, paragraph: 0,
    }).unwrap(), "뒤🦀");
    let undone = editor.undo(edited).unwrap();
    let baseline = reader.open_document(original).unwrap();
    assert_eq!(editor.encode_document(undone, DocumentFormat::Hwpx).unwrap(),
               reader.encode_document(baseline, DocumentFormat::Hwpx).unwrap());
    let redone = editor.redo(undone).unwrap();
    assert_eq!(editor.encode_document(redone, DocumentFormat::Hwpx).unwrap(), bytes);
}
