use rhwp_wrap::{
    new_document, open_document, BodyParagraph, CellParagraph, CellTextRange, Document,
    DocumentFormat, EditDocumentError, NewDocument, PageLength, PageRange, TableAddress,
    TablePageBreak, TablePagination, TableStructureError, TextPosition,
};

const ANCHOR: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };

fn cell(table: TableAddress, row: u16, col: u16) -> CellParagraph {
    CellParagraph { table, row, column: col, paragraph: 0 }
}

fn fixture(format: DocumentFormat, blank_title: u16) -> (Document, TableAddress) {
    let mut source = new_document(NewDocument::default()).unwrap();
    let table = source.insert_table_with_width(
        TextPosition { paragraph: ANCHOR, byte: 0 }, 4, 2, PageLength(24_000),
    ).unwrap().table;
    for (row, values) in [["제목🙂", "가"], ["둘째 제목", "나"], ["첫 본문", "다"], ["다음 본문", "라"]]
        .into_iter().enumerate()
    {
        if row as u16 == blank_title { continue; }
        for (col, value) in values.into_iter().enumerate() {
            source.replace_cell_text(
                CellTextRange { paragraph: cell(table, row as u16, col as u16), bytes: 0..0 }, value,
            ).unwrap();
        }
    }
    source.set_table_pagination(table, TablePagination {
        page_break: TablePageBreak::Row,
        header_rows: 2,
        repeat_header: true,
    }).unwrap();
    let opened = open_document(&source.encode(format).unwrap()).unwrap();
    let table = opened.tables_in_paragraph(ANCHOR).unwrap()[0];
    (opened, table)
}

#[test]
fn public_repeated_row_ports_reject_last_blank_title_atomically() {
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let (mut document, table) = fixture(format, 1);
        let before = document.encode(format).unwrap();
        let layout = document.layout(PageRange(0..1)).unwrap();
        let cells = document.project_table_cells(PageRange(0..1)).unwrap();
        assert_eq!(layout.total_pages, 1);
        assert_eq!(cells[0].cells.len(), 8);
        assert!(cells[0].cells.iter().all(|cell|
            cell.rows.len() == 1 && cell.columns.len() == 1 && cell.bounds.height > 0.0));
        assert_eq!(document.table_pagination(table).unwrap().header_rows, 2);
        for col in 0..2 {
            assert_eq!(document.cell_paragraph_text(cell(table, 1, col)), Ok(""));
        }

        assert!(!document.can_delete_table_strip(table, 1, true));
        assert_eq!(document.delete_table_strip(table, 1, true), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(document.delete_empty_table_row(table, 1), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(document.delete_empty_first_title_row(table, 1), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(document.delete_repeated_first_body_row(table, 1), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(document.insert_table_row(table, 1), Err(TableStructureError::UnsupportedContent));
        assert_eq!(document.encode(format).unwrap(), before);
        assert_eq!(document.layout(PageRange(0..1)).unwrap(), layout);

        let reopened = open_document(&before).unwrap();
        assert_eq!(reopened.project_table_cells(PageRange(0..1)).unwrap(), cells);
        assert_eq!(reopened.cell_paragraph_text(cell(table, 0, 0)), Ok("제목🙂"));
        assert_eq!(reopened.cell_paragraph_text(cell(table, 2, 0)), Ok("첫 본문"));
        println!("{format:?}: last heading remains blank, all eight cell bounds and original bytes preserved");
    }
}

#[test]
fn first_title_control_deletes_and_restores_in_the_same_formats() {
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let (mut document, table) = fixture(format, 0);
        let before = document.encode(format).unwrap();
        let original = document.checkpoint().unwrap();
        let cells_before = document.project_table_cells(PageRange(0..1)).unwrap();
        assert!(document.can_delete_table_strip(table, 0, true));
        assert_eq!(document.delete_empty_first_title_row(table, 0), Ok((3, 2)));
        let edited = document.encode(format).unwrap();
        let reopened = open_document(&edited).unwrap();
        let options = reopened.table_pagination(table).unwrap();
        assert!(options.repeat_header);
        assert_eq!(options.header_rows, 1);
        assert_eq!(options.page_break, TablePageBreak::Row);
        let cells_after = reopened.project_table_cells(PageRange(0..1)).unwrap();
        for after in &cells_after[0].cells {
            let before = cells_before[0].cells.iter().find(|cell|
                cell.rows.start == after.rows.start + 1 && cell.columns == after.columns).unwrap();
            assert!((before.bounds.height - after.bounds.height).abs() < 0.01);
            assert!((before.bounds.width - after.bounds.width).abs() < 0.01);
        }
        assert_eq!(reopened.cell_paragraph_text(cell(table, 0, 0)), Ok("둘째 제목"));
        assert_eq!(reopened.cell_paragraph_text(cell(table, 1, 0)), Ok("첫 본문"));
        document.restore_checkpoint(&original).unwrap();
        assert_eq!(document.encode(format).unwrap(), before);
        println!("{format:?}: first-title control dropped exactly one row and restored original bytes");
    }
}
