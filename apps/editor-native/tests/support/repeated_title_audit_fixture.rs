use engine::{BodyParagraph, CellParagraph, CellTextRange, DocumentEdit, DocumentFormat, NewDocument,
    PageLength, TablePageBreak, TablePagination, TextPosition, TextRange, new_document};

pub fn repeated_title_seed(format: DocumentFormat, narrow: bool, repeat: bool) -> Vec<u8> {
    let first = BodyParagraph { section: 0, paragraph: 0 };
    let mut document = new_document(NewDocument::default()).unwrap();
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "본문",
    }).unwrap();
    let table = document.insert_table_with_width(
        TextPosition { paragraph: first, byte: "본문".len() }, 12, 1,
        PageLength(if narrow { 1200 } else { 16000 }),
    ).unwrap().table;
    let paragraph = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    document.replace_cell_text(CellTextRange { paragraph, bytes: 0..0 }, "한").unwrap();
    document.set_table_pagination(table, TablePagination {
        page_break: TablePageBreak::Row, header_rows: 1, repeat_header: repeat,
    }).unwrap();
    for _ in 0..35 {
        document.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph: first, byte: 0 } }).unwrap();
        document.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "본문",
        }).unwrap();
    }
    document.encode(format).unwrap()
}
