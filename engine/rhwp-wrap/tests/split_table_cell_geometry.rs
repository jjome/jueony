use rhwp_wrap::{
    BodyParagraph, CellParagraph, CellTextRange, DocumentEdit, DocumentFormat, NewDocument,
    PageRange, TablePageBreak, TablePagination, TextPosition, new_document, open_document,
};

#[test]
fn cut_rows_are_displayed_without_claiming_an_editable_cell_in_both_formats() {
    let mut document = new_document(NewDocument::default()).unwrap();
    let anchor = BodyParagraph { section: 0, paragraph: 0 };
    document.apply(DocumentEdit::InsertTable {
        at: TextPosition { paragraph: anchor, byte: 0 }, rows: 2, columns: 2,
    }).unwrap();
    let table = document.tables_in_paragraph(anchor).unwrap()[0];
    document.set_table_pagination(table, TablePagination {
        page_break: TablePageBreak::Cell, header_rows: 0, repeat_header: false,
    }).unwrap();
    let paragraph = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    let long = "가나다라 ".repeat(400);
    document.replace_cell_text(CellTextRange { paragraph, bytes: 0..0 }, &long).unwrap();

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = document.encode(format).unwrap();
        let reopened = open_document(&bytes).unwrap();
        let total = reopened.layout(PageRange(0..0)).unwrap().total_pages;
        assert!(total > 1);
        let pages = reopened.project_table_cells(PageRange(0..total)).unwrap();
        let mut found = 0;
        for page in pages {
            for cell in page.cells.iter().filter(|cell| cell.page_fragment && cell.columns.start == 0) {
                found += 1;
                let bounds = cell.bounds;
                let (x, y) = (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
                assert_eq!(reopened.hit_test_cell(page.index, x, y), Ok(None));
                assert_eq!(reopened.hit_test_body(page.index, x, y), Ok(None));
            }
        }
        assert!(found >= 2, "fixture did not produce cut row fragments");
        assert_eq!(reopened.encode(format).unwrap(), open_document(&bytes).unwrap().encode(format).unwrap());
    }
}
