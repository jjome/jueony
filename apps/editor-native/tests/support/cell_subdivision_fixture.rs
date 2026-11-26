use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, Paragraph, ReplaceCellText, TextPosition, open};
use std::io::{Cursor, Read, Write};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

pub const BODY: Paragraph = Paragraph { section: 0, index: 0 };

pub fn fixture(height: u32, with_zone: bool) -> Vec<u8> {
    fixture_with_common_height(height, height * 2, with_zone)
}

pub fn fixture_with_common_height(height: u32, common_height: u32, with_zone: bool) -> Vec<u8> {
    build_fixture(height, common_height, with_zone, None)
}

pub fn four_by_two_fixture(width: u32, height: u32) -> Vec<u8> {
    build_fixture(height, height * 2, false, Some(width))
}

fn build_fixture(height: u32, common_height: u32, with_zone: bool, width: Option<u32>) -> Vec<u8> {
    let mut editor = open();
    let version = editor.create_document().unwrap();
    let at = TextPosition { paragraph: BODY, byte: 0 };
    let version = if let Some(width) = width {
        editor.insert_table_with_width(version, at, 2, 2, jueony_editor_native::PageLength(width)).unwrap().version
    } else {
        editor.insert_table(version, at, 2, 2).unwrap()
    };
    let table = editor.tables(version, BODY).unwrap()[0];
    let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    let version = editor.replace_cell_text(ReplaceCellText {
        version, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "한😀",
    }).unwrap().version;
    let version = if width.is_some() {
        editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: CellParagraph { column: 1, ..cell }, bytes: 0..0 },
            replacement: "이웃",
        }).unwrap().version
    } else { version };
    let bytes = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
    let mut input = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        output.start_file(entry.name(), SimpleFileOptions::default().compression_method(entry.compression())).unwrap();
        if entry.name() == "Contents/section0.xml" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let tree = roxmltree::Document::parse(&xml).unwrap();
            let table = tree.descendants().find(|node| node.tag_name().name() == "tbl").unwrap();
            let mut updates = table.descendants().filter_map(|node| {
                let value = match node.tag_name().name() {
                    "cellSz" => height,
                    "sz" if node.parent() == Some(table) => common_height,
                    _ => return None,
                };
                let attribute = node.attributes().find(|attr| attr.name() == "height").unwrap();
                Some((attribute.range_value(), value.to_string()))
            }).collect::<Vec<_>>();
            assert_eq!(updates.len(), 5);
            if width.is_some() {
                // Only the first cell is divided. The 4x2 proof requires top alignment.
                let first_cell = table.descendants().find(|node| node.tag_name().name() == "tc").unwrap();
                let list = first_cell.children().find(|node| node.tag_name().name() == "subList").unwrap();
                let alignment = list.attributes().find(|attr| attr.name() == "vertAlign").unwrap();
                updates.push((alignment.range_value(), "TOP".into()));
            }
            if with_zone {
                let first_row = table.children().find(|node| node.tag_name().name() == "tr").unwrap().range().start;
                let border = table.attribute("borderFillIDRef").unwrap();
                updates.push((first_row..first_row, format!(
                    r#"<hp:cellzoneList><hp:cellzone startRowAddr="0" startColAddr="0" endRowAddr="0" endColAddr="0" borderFillIDRef="{border}"/></hp:cellzoneList>"#
                )));
            }
            updates.sort_by_key(|(range, _)| range.start);
            for (range, value) in updates.into_iter().rev() {
                xml.replace_range(range, &value);
            }
            output.write_all(xml.as_bytes()).unwrap();
        } else if entry.name() == "Contents/header.xml" && !with_zone {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let tree = roxmltree::Document::parse(&xml).unwrap();
            let style = tree.descendants().find(|node| node.tag_name().name() == "charPr" && node.attribute("id") == Some("0")).unwrap();
            let end = style.range().end;
            let tag = "</hh:charPr>";
            assert!(xml[..end].ends_with(tag));
            xml.insert_str(end - tag.len(), "<hh:bold/>");
            output.write_all(xml.as_bytes()).unwrap();
        } else {
            std::io::copy(&mut entry, &mut output).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

pub fn protect_first_cell(bytes: &[u8]) -> Vec<u8> {
    set_first_grid_flag(bytes, "tc", "protect")
}

pub fn set_first_grid_flag(bytes: &[u8], tag: &str, flag: &str) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
    let mut input = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        output.start_file(entry.name(), SimpleFileOptions::default().compression_method(entry.compression())).unwrap();
        if entry.name() == "Contents/section0.xml" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let tree = roxmltree::Document::parse(&xml).unwrap();
            let node = tree.descendants().find(|node| node.tag_name().name() == tag).unwrap();
            let protect = node.attribute_node(flag).unwrap().range_value();
            xml.replace_range(protect, "1");
            output.write_all(xml.as_bytes()).unwrap();
        } else {
            std::io::copy(&mut entry, &mut output).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}
