use api::{CellParagraph, CellTextRange, DocumentFormat, Paragraph, ReplaceCellText, TableSpanEdit, TextPosition};
use std::io::{Cursor, Read, Write};

pub fn narrow_one_table(bytes: &[u8], ordinal: usize) -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut target = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut part = source.by_index(index).unwrap();
        let mut content = Vec::new();
        part.read_to_end(&mut content).unwrap();
        if part.name() == "Contents/section0.xml" {
            let mut xml = String::from_utf8(content).unwrap();
            assert_eq!(xml.matches("<hp:tbl ").count(), 2);
            let start = xml.match_indices("<hp:tbl ").nth(ordinal).unwrap().0;
            let end = start + xml[start..].find("</hp:tbl>").unwrap();
            let mut table = xml[start..end].to_owned();
            for tag in ["<hp:sz width=\"", "<hp:cellSz width=\""] {
                let width = table.find(tag).unwrap() + tag.len();
                let end = width + table[width..].find('"').unwrap();
                table.replace_range(width..end, "1200");
            }
            xml.replace_range(start..end, &table);
            content = xml.into_bytes();
        }
        target.start_file(part.name(), zip::write::SimpleFileOptions::default()
            .compression_method(part.compression())).unwrap();
        target.write_all(&content).unwrap();
    }
    target.finish().unwrap().into_inner()
}

pub fn two_page_seed() -> (Vec<u8>, Vec<api::TableAddress>) {
    let mut editor = api::open();
    let blank = editor.create_document().unwrap();
    let at = |index| TextPosition { paragraph: Paragraph { section: 0, index }, byte: 0 };
    let first = editor.insert_table(blank, at(0), 1, 2).unwrap();
    let after = editor.insert_page_break(first, at(1)).unwrap();
    let mut version = editor.insert_table(after.version, after.caret, 1, 2).unwrap();
    let tables: Vec<_> = (0..6).filter_map(|index| {
        editor.tables(version, at(index).paragraph).ok()?.first().copied()
    }).collect();
    assert_eq!(tables.len(), 2);
    for &table in &tables {
        let paragraph = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement: "한",
        }).unwrap().version;
        version = editor.edit_table_span(version, table,
            TableSpanEdit::Merge { start: (0, 0), end: (0, 1) }).unwrap();
    }
    let seed = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
    (seed, tables)
}

pub fn ordinary_two_page_seed(narrow: usize, format: DocumentFormat) -> (Vec<u8>, [api::TableAddress; 2]) {
    let mut editor = api::open();
    let blank = editor.create_document().unwrap();
    let at = |index| TextPosition { paragraph: Paragraph { section: 0, index }, byte: 0 };
    let width = |ordinal| api::PageLength(if ordinal == narrow { 1200 } else { 16000 });
    let first = editor.insert_table_with_width(blank, at(0), 1, 1, width(0)).unwrap();
    let after = editor.insert_page_break(first.version, at(1)).unwrap();
    let second = editor.insert_table_with_width(after.version, after.caret, 1, 1, width(1)).unwrap();
    let tables = [first.table, second.table];
    let mut version = second.version;
    for table in tables {
        let paragraph = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement: "한",
        }).unwrap().version;
    }
    (editor.encode_document(version, format).unwrap(), tables)
}
