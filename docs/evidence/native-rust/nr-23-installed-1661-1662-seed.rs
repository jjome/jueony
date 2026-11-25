use std::{fs, path::PathBuf};
use jueony_editor_native::{
    BasicNumbering, BasicNumberingPattern, DocumentFormat, Paragraph, TablePageBreak,
    TablePagination, TextPosition, open,
};
use rhwp_wrap as wrap;

fn main() {
    let out = PathBuf::from(std::env::args_os().nth(1).expect("absolute output directory"));
    assert!(out.is_absolute());
    fs::create_dir(&out).unwrap();

    let mut table = wrap::new_document(wrap::NewDocument::default()).unwrap();
    let first = wrap::BodyParagraph { section: 0, paragraph: 0 };
    let start = wrap::TextPosition { paragraph: first, byte: 0 };
    for _ in 0..35 {
        table.apply(wrap::DocumentEdit::SplitParagraph { at: start }).unwrap();
        table.apply(wrap::DocumentEdit::ReplaceText {
            range: wrap::TextRange { paragraph: first, bytes: 0..0 }, replacement: "본문",
        }).unwrap();
    }
    let bottom = wrap::BodyParagraph { section: 0, paragraph: 35 };
    table.apply(wrap::DocumentEdit::ReplaceText {
        range: wrap::TextRange { paragraph: bottom, bytes: 0..0 }, replacement: "본문",
    }).unwrap();
    table.apply(wrap::DocumentEdit::InsertTable {
        at: wrap::TextPosition { paragraph: bottom, byte: "본문".len() }, rows: 12, columns: 2,
    }).unwrap();
    let address = wrap::BodyParagraph { section: 0, paragraph: 36 };
    let owner = table.tables_in_paragraph(address).unwrap()[0];
    for (row, word) in [(0, "첫제목"), (1, "둘째제목"), (11, "마지막자료")] {
        table.replace_cell_text(wrap::CellTextRange {
            paragraph: wrap::CellParagraph { table: owner, row, column: 0, paragraph: 0 }, bytes: 0..0,
        }, word).unwrap();
    }

    let mut editor = open();
    let table = editor.open_document(&table.encode(wrap::DocumentFormat::Hwpx).unwrap()).unwrap();
    let blank = editor.create_document().unwrap();
    let first = Paragraph { section: 0, index: 0 };
    let caret = TextPosition { paragraph: first, byte: 0 };
    let paragraphs = editor.paste_body(blank, caret, caret, "로컬 원문🙂\n로컬 원본 번호").unwrap().version;
    let (paragraphs, style) = editor.create_paragraph_style(paragraphs, 0, "로컬 문단 스타일").unwrap();
    let paragraphs = editor.set_paragraph_style(paragraphs, first, style).unwrap();
    let (numbering, definition) = editor.create_basic_numbering(
        paragraphs, Paragraph { index: 1, ..first },
        BasicNumbering { pattern: BasicNumberingPattern::Parenthesized, level: 0, start: 23 },
    ).unwrap();

    for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
        let table_bytes = editor.encode_document(table, format).unwrap();
        let table = editor.open_document(&table_bytes).unwrap();
        let target = editor.tables(table, Paragraph { section: 0, index: 36 }).unwrap()[0];
        let table = editor.set_table_pagination(table, target, TablePagination {
            page_break: TablePageBreak::Row, header_rows: 1, repeat_header: false,
        }).unwrap();
        let layout = editor.page_layout(table, 0..1).unwrap();
        let bounds = layout.pages[0].table_cells.iter()
            .find(|cell| cell.table == target && cell.row == 0 && cell.column == 0).unwrap().bounds;
        fs::write(out.join(format!("1661-{extension}-point.txt")),
            format!("{},{}", bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0)).unwrap();
        fs::write(out.join(format!("1661.{extension}")), editor.encode_document(table, format).unwrap()).unwrap();
        fs::write(out.join(format!("1662.{extension}")), editor.encode_document(numbering, format).unwrap()).unwrap();
    }
    fs::write(out.join("1662-input.txt"), format!("{definition}:1\n")).unwrap();
}
