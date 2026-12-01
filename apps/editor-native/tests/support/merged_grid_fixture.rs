use std::io::{Cursor, Read, Write};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

fn child<'a, 'input>(node: roxmltree::Node<'a, 'input>, name: &str) -> roxmltree::Node<'a, 'input> {
    node.children().find(|child| child.tag_name().name() == name)
        .unwrap_or_else(|| panic!("merged grid fixture: missing <{name}>"))
}

/// Stores `heights` as the row heights of the first table in an HWPX package and their sum as
/// the table height. A table created by the editor keeps an extra display height above its rows,
/// which the renderer gives to the last row. The merged-grid edits and fills refuse such a table
/// because its stored rows do not describe what is drawn. Rows taller than one text line keep
/// every stored track equal to the rendered one.
pub fn exact_row_heights(bytes: &[u8], heights: &[u32]) -> Vec<u8> {
    let mut input = ZipArchive::new(Cursor::new(bytes)).expect("merged grid fixture: HWPX package");
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    let mut rewritten = false;
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        output.start_file(entry.name(), SimpleFileOptions::default().compression_method(entry.compression())).unwrap();
        if entry.name() == "Contents/section0.xml" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let tree = roxmltree::Document::parse(&xml).unwrap();
            let table = tree.descendants().find(|node| node.tag_name().name() == "tbl")
                .expect("merged grid fixture: table");
            let total: u32 = heights.iter().sum();
            let mut updates = vec![(child(table, "sz").attribute_node("height").unwrap().range_value(), total.to_string())];
            for cell in table.descendants().filter(|node| node.tag_name().name() == "tc") {
                let row: usize = child(cell, "cellAddr").attribute("rowAddr").unwrap().parse().unwrap();
                let span: usize = child(cell, "cellSpan").attribute("rowSpan").unwrap().parse().unwrap();
                let height: u32 = heights[row..row + span].iter().sum();
                updates.push((child(cell, "cellSz").attribute_node("height").unwrap().range_value(), height.to_string()));
            }
            updates.sort_by_key(|(range, _)| range.start);
            for (range, value) in updates.into_iter().rev() {
                xml.replace_range(range, &value);
            }
            output.write_all(xml.as_bytes()).unwrap();
            rewritten = true;
        } else {
            std::io::copy(&mut entry, &mut output).unwrap();
        }
    }
    assert!(rewritten, "merged grid fixture: Contents/section0.xml");
    output.finish().unwrap().into_inner()
}
