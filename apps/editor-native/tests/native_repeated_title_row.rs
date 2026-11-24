use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentError, DocumentFormat, PageLength, Paragraph, ReplaceCellText,
    TablePageBreak, TablePagination, TextPosition, open,
};

#[test]
fn n007_first_title_deletion_preserves_the_remaining_heading_and_history() {
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let created = editor.insert_table_with_width(blank, at, 4, 2, PageLength(12000)).unwrap();
        let table = created.table;
        let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
        let mut version = created.version;
        let values = [["제목 1", "삭제됨"], ["제목 2", "유지🙂"], ["본문 1", "셀 A"], ["본문 2", "셀 B"]];
        for (row, texts) in values.iter().enumerate() {
            for (column, text) in texts.iter().enumerate() {
                version = editor.replace_cell_text(ReplaceCellText {
                    version, range: CellTextRange { paragraph: cell(row as u16, column as u16), bytes: 0..0 },
                    replacement: text,
                }).unwrap().version;
            }
        }
        let options = TablePagination { page_break: TablePageBreak::Row, header_rows: 2, repeat_header: true };
        let version = editor.set_table_pagination(version, table, options).unwrap();
        let input = editor.encode_document(version, format).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join(format!("input.{extension}"));
        std::fs::write(&source, &input).unwrap();
        let mut opened = open();
        let version = opened.open_file(source.clone()).unwrap();
        let original = opened.page_layout(version, 0..1).unwrap();
        assert_eq!(original.total_pages, 1);
        assert_eq!(original.pages[0].tables.len(), 1);
        assert_eq!(opened.delete_table_strip(version, cell(1, 0), true), Err(DocumentError::Unsupported));
        assert!(opened.undo(version).is_err());
        let (edited, dimensions) = opened.delete_table_strip(version, cell(0, 0), true).unwrap();
        assert_eq!((dimensions.rows, dimensions.columns), (3, 2));
        let surviving = TablePagination { header_rows: 1, ..options };
        assert_eq!(opened.table_pagination(edited, table).unwrap(), surviving);
        assert_eq!(opened.delete_table_strip(edited, cell(0, 0), true), Err(DocumentError::Unsupported));
        let updated = opened.page_layout(edited, 0..1).unwrap();
        assert_eq!(updated.total_pages, 1);
        assert_eq!(updated.pages[0].table_cells.len(), 6);
        assert!(updated.pages[0].merged_cells.is_empty());
        let undone = opened.undo(edited).unwrap();
        assert_eq!(opened.page_layout(undone, 0..1).unwrap(), original);
        assert_eq!(opened.table_pagination(undone, table).unwrap(), options);
        assert!(opened.undo(undone).is_err());
        let redone = opened.redo(undone).unwrap();
        assert_eq!(opened.page_layout(redone, 0..1).unwrap(), updated);
        assert!(opened.redo(redone).is_err());
        let output = scratch.path().join(format!("copy.{extension}"));
        opened.save_new_file(redone, output.clone()).unwrap();
        let mut reader = open();
        let reopened = reader.open_file(output).unwrap();
        assert_eq!(reader.table_pagination(reopened, table).unwrap(), surviving);
        assert_eq!(reader.page_layout(reopened, 0..1).unwrap(), updated);
        for (row, texts) in values[1..].iter().enumerate() {
            for (column, text) in texts.iter().enumerate() {
                assert_eq!(reader.cell_paragraph(reopened, cell(row as u16, column as u16)).unwrap(), *text);
            }
        }
        assert!(std::fs::read(source).unwrap() == input);
        println!("{format:?}: first-title deletion, exact history and same-format readback");
    }
}
