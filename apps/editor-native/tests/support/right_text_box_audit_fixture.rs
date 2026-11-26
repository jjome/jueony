use std::io::{Cursor, Read, Write};

pub fn right_text_box(offset: u32) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(include_bytes!("../fixtures/object-stories.hwpx"))).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        output.start_file(entry.name(), zip::write::SimpleFileOptions::default()
            .compression_method(entry.compression())).unwrap();
        if entry.name() != "Contents/section0.xml" {
            std::io::copy(&mut entry, &mut output).unwrap();
            continue;
        }
        let mut xml = String::new();
        entry.read_to_string(&mut xml).unwrap();
        let tree = roxmltree::Document::parse(&xml).unwrap();
        let shape = tree.descendants().find(|node| node.tag_name().name() == "rect").unwrap();
        let pos = shape.children().find(|node| node.tag_name().name() == "pos").unwrap();
        let text = shape.descendants().find(|node| node.tag_name().name() == "t").unwrap();
        let mut edits = [
            (pos.attribute_node("treatAsChar").unwrap().range_value(), "0".to_owned()),
            (pos.attribute_node("allowOverlap").unwrap().range_value(), "1".to_owned()),
            (pos.attribute_node("horzRelTo").unwrap().range_value(), "PAPER".to_owned()),
            (pos.attribute_node("horzOffset").unwrap().range_value(), offset.to_string()),
            (text.range(), "<hp:t>Box proof</hp:t>".to_owned()),
        ];
        edits.sort_by_key(|(range, _)| range.start);
        for (range, value) in edits.into_iter().rev() { xml.replace_range(range, &value); }
        let last_paragraph = xml.rfind("</hs:sec>").unwrap();
        xml.insert_str(last_paragraph, r#"<hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="1" columnBreak="0" merged="0"><hp:run charPrIDRef="0"><hp:t>Second page</hp:t></hp:run></hp:p>"#);
        output.write_all(xml.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}
