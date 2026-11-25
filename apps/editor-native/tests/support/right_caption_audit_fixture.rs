use std::io::{Cursor, Read, Write};

pub fn right_caption(gap: u32) -> Vec<u8> {
    caption_fixture(gap, false)
}

pub fn right_caption_with_page_cut() -> Vec<u8> {
    caption_fixture(3500, true)
}

fn caption_fixture(gap: u32, page_cut: bool) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(include_bytes!("../fixtures/object-stories.hwpx"))).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        output.start_file(entry.name(), zip::write::SimpleFileOptions::default()
            .compression_method(entry.compression())).unwrap();
        if entry.name() == "Contents/section0.xml" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let tree = roxmltree::Document::parse(&xml).unwrap();
            let caption = tree.descendants().find(|node| node.tag_name().name() == "caption").unwrap();
            let sublist = caption.first_element_child().unwrap();
            let first = sublist.first_element_child().unwrap();
            let paragraph = first.next_sibling_element().unwrap();
            let mut edits = vec![
                (caption.attribute_node("side").unwrap().range_value(), "RIGHT".to_owned()),
                (caption.attribute_node("gap").unwrap().range_value(), gap.to_string()),
                (first.range(), String::new()),
            ];
            let text = paragraph.descendants().find(|node| node.tag_name().name() == "t").unwrap();
            edits.push((text.range(), "<hp:t>Caption proof</hp:t>".to_owned()));
            let line = paragraph.descendants().find(|node| node.tag_name().name() == "lineseg").unwrap();
            edits.push((line.attribute_node("vertpos").unwrap().range_value(), "0".to_owned()));
            edits.push((line.attribute_node("horzsize").unwrap().range_value(), "8504".to_owned()));
            if page_cut {
                let table = caption.parent_element().unwrap();
                edits.push((table.attribute_node("pageBreak").unwrap().range_value(), "CELL".to_owned()));
                let height = table.children().find(|node| node.tag_name().name() == "sz").unwrap();
                edits.push((height.attribute_node("height").unwrap().range_value(), "100000".to_owned()));
                let cell_size = table.descendants().find(|node| node.tag_name().name() == "cellSz").unwrap();
                edits.push((cell_size.attribute_node("height").unwrap().range_value(), "100000".to_owned()));
            }
            edits.sort_by_key(|(range, _)| range.start);
            for (range, value) in edits.into_iter().rev() { xml.replace_range(range, &value); }
            output.write_all(xml.as_bytes()).unwrap();
        } else {
            std::io::copy(&mut entry, &mut output).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}
