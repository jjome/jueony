//! G047·G048·G049 HWPX table fixtures, shared by the Agent and Agent window tests. They follow
//! the product tests of the equal column and equal row commands.
#![allow(dead_code)]

use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentFormat, DocumentVersion, Jueony, PageLength, Paragraph, ReplaceCellText,
    TextPosition, open,
};

pub const BODY: Paragraph = Paragraph { section: 0, index: 0 };

pub const COLUMN_TEXT: [((u16, u16), &str); 3] = [((0, 0), "이웃"), ((0, 1), "첫째"), ((1, 3), "마지막")];
pub const ROW_TEXT: [((u16, u16), &str); 3] = [((0, 0), "이웃"), ((1, 0), "첫 행"), ((3, 1), "마지막")];
/// The common height the G049 table keeps above the sum of its rows.
pub const ROW_SLACK: u32 = 3000;
pub const ROW_HEIGHTS: [u32; 4] = [2900, 3200, 5000, 6802];

/// Sets the common height of the first HWPX table, as the product fixtures do.
pub fn set_table_height(bytes: &[u8], height: u32) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
    let mut source = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let name = entry.name().to_owned();
        output.start_file(&name, SimpleFileOptions::default().compression_method(entry.compression())).unwrap();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if name == "Contents/section0.xml" {
            let mut xml = String::from_utf8(data).unwrap();
            let table = xml.find("<hp:tbl ").unwrap();
            let size = table + xml[table..].find("<hp:sz ").unwrap();
            let start = size + xml[size..].find(" height=\"").unwrap() + " height=\"".len();
            let end = start + xml[start..].find('"').unwrap();
            xml.replace_range(start..end, &height.to_string());
            data = xml.into_bytes();
        }
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

/// The stored common height of the first HWPX table.
pub fn table_height(bytes: &[u8]) -> u32 {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let xml = std::io::read_to_string(archive.by_name("Contents/section0.xml").unwrap()).unwrap();
    let section = roxmltree::Document::parse(&xml).unwrap();
    let table = section.descendants().find(|node| node.has_tag_name("tbl")).unwrap();
    let size = table.children().find(|node| node.has_tag_name("sz")).unwrap();
    size.attribute("height").unwrap().parse().unwrap()
}

/// Writes `text` into the first paragraph of each listed cell of the table of `base`.
pub fn fill(editor: &mut Jueony, mut version: DocumentVersion, base: CellParagraph, text: &[((u16, u16), &str)]) -> DocumentVersion {
    for &((row, column), replacement) in text {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: CellParagraph { row, column, ..base }, bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    version
}

/// The G047 product fixture: a 2×4 table whose first column is 6000 wide (a new table has equal
/// columns, as in Hangul 2024) and whose columns 2–4 are 5000, 6200 and
/// 6802 wide, with a common height equal to its rows.
pub fn unequal_columns() -> Vec<u8> {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let created = editor.insert_table_with_width(blank, TextPosition { paragraph: BODY, byte: 0 }, 2, 4, PageLength(24002)).unwrap();
    let base = CellParagraph { table: created.table, row: 0, column: 0, paragraph: 0 };
    let mut seed = created.version;
    for (column, width) in [(1, 5000), (2, 6200), (3, 6802)] {
        let cell = CellParagraph { column, ..base };
        let (_, height) = editor.table_cell_size(seed, cell).unwrap();
        seed = editor.set_table_cell_size(seed, cell, (PageLength(width), height)).unwrap();
    }
    seed = fill(&mut editor, seed, base, &COLUMN_TEXT);
    let height = (0..2).map(|row| editor.table_cell_size(seed, CellParagraph { row, ..base }).unwrap().1.0).sum();
    set_table_height(&editor.encode_document(seed, DocumentFormat::Hwpx).unwrap(), height)
}

/// The G049 product fixture: a 4×2 table whose rows are 2900, 3200, 5000 and 6802 high, with a
/// common height 3000 above their sum.
pub fn unequal_rows() -> Vec<u8> {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let created = editor.insert_table_with_width(blank, TextPosition { paragraph: BODY, byte: 0 }, 4, 2, PageLength(24002)).unwrap();
    let base = CellParagraph { table: created.table, row: 0, column: 0, paragraph: 0 };
    let mut seed = created.version;
    for (row, height) in (0..4).zip(ROW_HEIGHTS) {
        let cell = CellParagraph { row, ..base };
        let (width, _) = editor.table_cell_size(seed, cell).unwrap();
        seed = editor.set_table_cell_size(seed, cell, (width, PageLength(height))).unwrap();
    }
    seed = fill(&mut editor, seed, base, &ROW_TEXT);
    set_table_height(&editor.encode_document(seed, DocumentFormat::Hwpx).unwrap(), ROW_HEIGHTS.iter().sum::<u32>() + ROW_SLACK)
}

/// Every cell size of the first table, by row and column.
pub fn table_sizes(editor: &Jueony, version: DocumentVersion, (rows, columns): (u16, u16)) -> Vec<Vec<(PageLength, PageLength)>> {
    let table = editor.tables(version, BODY).unwrap()[0];
    (0..rows).map(|row| (0..columns).map(|column| {
        editor.table_cell_size(version, CellParagraph { table, row, column, paragraph: 0 }).unwrap()
    }).collect()).collect()
}
