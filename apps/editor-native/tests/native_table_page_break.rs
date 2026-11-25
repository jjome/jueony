use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentError, DocumentFormat, PageLength, Paragraph,
    ReplaceCellText, TablePageBreak, TablePagination, TextPosition, open,
};

#[test]
fn page_break_only_is_one_edit_and_reopens_with_the_original_headings() {
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let created = seed.insert_table_with_width(blank, at, 4, 2, PageLength(12000)).unwrap();
        let table = created.table;
        let cell = |row| CellParagraph { table, row, column: 0, paragraph: 0 };
        let mut version = created.version;
        let texts = ["첫 제목", "둘째 제목🙂", "본문", "마지막"];
        for (row, text) in texts.iter().enumerate() {
            version = seed.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph: cell(row as u16), bytes: 0..0 },
                replacement: text,
            }).unwrap().version;
        }
        let before = TablePagination { page_break: TablePageBreak::Cell, header_rows: 2, repeat_header: true };
        let version = seed.set_table_pagination(version, table, before).unwrap();
        let input = seed.encode_document(version, format).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join(format!("source.{extension}"));
        std::fs::write(&source, &input).unwrap();
        let mut editor = open();
        let version = editor.open_file(source.clone()).unwrap();
        let baseline = editor.encode_document(version, format).unwrap();
        assert_eq!(editor.set_table_page_break(version, table, before.page_break), Ok(version));
        assert_eq!(editor.encode_document(version, format).unwrap(), baseline);
        assert!(editor.undo(version).is_err());

        let after = TablePagination { page_break: TablePageBreak::Row, ..before };
        let changed = editor.set_table_page_break(version, table, after.page_break).unwrap();
        assert_eq!(changed.revision, version.revision + 1);
        assert_eq!(editor.set_table_page_break(version, table, TablePageBreak::None), Err(DocumentError::StaleVersion));
        assert_eq!(editor.table_pagination(changed, table).unwrap(), after);
        let undone = editor.undo(changed).unwrap();
        assert_eq!(editor.table_pagination(undone, table).unwrap(), before);
        assert!(editor.undo(undone).is_err());
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.table_pagination(redone, table).unwrap(), after);
        assert!(editor.redo(redone).is_err());

        let output = scratch.path().join(format!("copy.{extension}"));
        editor.save_new_file(redone, output.clone()).unwrap();
        let mut reader = open();
        let reopened = reader.open_file(output).unwrap();
        assert_eq!(reader.table_pagination(reopened, table).unwrap(), after);
        for (row, text) in texts.iter().enumerate() {
            assert_eq!(reader.cell_paragraph(reopened, cell(row as u16)).unwrap(), *text);
        }
        assert_eq!(std::fs::read(source).unwrap(), input);
        println!("{format:?}: page-break-only edit, single Undo/Redo and same-format readback");
    }
}
