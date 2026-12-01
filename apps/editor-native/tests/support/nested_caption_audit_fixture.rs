use std::io::{Cursor, Read, Write};

pub fn nested_right_caption(gap: u32, split: bool) -> Vec<u8> {
    nested_side_caption("RIGHT", gap, split)
}

pub fn nested_side_caption(side: &str, gap: u32, split: bool) -> Vec<u8> {
    nested_caption(side, gap, split, false, false, "Nested proof")
}

pub fn nested_centered_top_caption() -> Vec<u8> {
    nested_centered_vertical_caption("TOP")
}

pub fn nested_removable_top_caption() -> Vec<u8> {
    nested_caption("TOP", 283, false, true, false, "Nested proof")
}

pub fn isolated_removable_top_caption() -> Vec<u8> {
    nested_caption_fixture("TOP", 283, false, true, false, "Nested proof", true)
}

/// The isolated parent cell with a stored lower caption of the nested table's own width.
pub fn isolated_removable_bottom_caption() -> Vec<u8> {
    nested_caption_fixture("BOTTOM", 283, false, true, false, "Nested proof", true)
}

/// The isolated parent cell whose nested table has no caption yet.
pub fn isolated_captionless_nested_table() -> Vec<u8> {
    nested_caption_fixture("NONE", 283, false, true, false, "", true)
}

/// The isolated captionless nested table with a copy of itself, half as wide, in its "오른쪽" cell.
/// At half width the copy's "왼쪽" (about 27 DIP) still fits its cell (about 36 DIP inside the margins)
/// as one painted run, so a click on it selects the cell two tables deep.
/// The copy is two tables deep. Caption creation refuses any change to the owner table's cell boxes,
/// so the first nested table's top-aligned rows (6000 each) hold the copy (about 2850 with margins)
/// plus a caption line and gap (about 1900), and the outer row (16000) holds that table.
pub fn isolated_two_level_nested_table() -> Vec<u8> {
    two_level_fixture(None)
}

/// The two-level fixture whose copy, two tables deep, already stores one centered caption
/// of its own width on `side` ("TOP" or "BOTTOM"), spaced 283 from the table.
pub fn isolated_two_level_nested_caption(side: &str, text: &str) -> Vec<u8> {
    two_level_fixture(Some((side, text)))
}

fn two_level_fixture(caption: Option<(&str, &str)>) -> Vec<u8> {
    let seed = isolated_captionless_nested_table();
    let mut input = zip::ZipArchive::new(Cursor::new(seed.as_slice())).unwrap();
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
        let mut tables = tree.descendants().filter(|node| node.has_tag_name(("http://www.hancom.co.kr/hwpml/2011/paragraph", "tbl")));
        let outer = tables.next().unwrap();
        let nested = tables.next().unwrap();
        let host = nested.ancestors().find(|node| node.tag_name().name() == "p").unwrap();
        fn child<'a, 'input>(node: roxmltree::Node<'a, 'input>, name: &str) -> roxmltree::Node<'a, 'input> {
            node.children().find(|child| child.tag_name().name() == name).unwrap()
        }
        let cells: Vec<_> = nested.children().filter(|node| node.tag_name().name() == "tr")
            .flat_map(|row| row.children().filter(|node| node.tag_name().name() == "tc")).collect();
        let right = cells.iter().copied().find(|cell| cell.descendants().any(|node| node.text() == Some("오른쪽"))).unwrap();
        let right_paragraph = child(child(right, "subList"), "p").range();
        // The copy of the host paragraph holds the same table, half as wide, with a new id.
        let base = host.range().start;
        let mut copy = xml[host.range()].to_owned();
        let mut copy_edits: Vec<(std::ops::Range<usize>, String)> = nested.descendants()
            .filter(|node| matches!(node.tag_name().name(), "sz" | "cellSz"))
            .filter_map(|node| node.attribute_node("width"))
            .map(|width| {
                let range = width.range_value();
                (range.start - base..range.end - base, (width.value().parse::<u32>().unwrap() / 2).to_string())
            })
            .collect();
        let id = nested.attribute_node("id").unwrap().range_value();
        copy_edits.push((id.start - base..id.end - base, "2001".into()));
        if let Some((side, text)) = caption {
            // The caption is the table's first child, as in the depth-one fixtures.
            let width = (child(nested, "sz").attribute("width").unwrap().parse::<u32>().unwrap() / 2).to_string();
            let at = nested.first_element_child().unwrap().range().start - base;
            copy_edits.push((at..at, caption_xml(side, &width, 283, &width, text)));
        }
        copy_edits.sort_by_key(|(range, _)| range.start);
        for (range, value) in copy_edits.into_iter().rev() { copy.replace_range(range, &value); }
        // The first nested table keeps fixed, top-aligned rows with room for the copy and a caption,
        // and the outer row keeps room for that table.
        let mut edits = vec![(right_paragraph, copy)];
        edits.push((child(nested, "sz").attribute_node("height").unwrap().range_value(), "12000".into()));
        for cell in &cells {
            edits.push((child(*cell, "cellSz").attribute_node("height").unwrap().range_value(), "6000".into()));
            edits.push((child(*cell, "subList").attribute_node("vertAlign").unwrap().range_value(), "TOP".into()));
        }
        edits.push((child(outer, "sz").attribute_node("height").unwrap().range_value(), "16000".into()));
        for cell in outer.children().filter(|node| node.tag_name().name() == "tr")
            .flat_map(|row| row.children().filter(|node| node.tag_name().name() == "tc"))
        {
            edits.push((child(cell, "cellSz").attribute_node("height").unwrap().range_value(), "16000".into()));
        }
        edits.sort_by_key(|(range, _)| range.start);
        for (range, value) in edits.into_iter().rev() { xml.replace_range(range, &value); }
        output.write_all(xml.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}

/// The isolated captionless nested table followed by `paragraphs` plain body paragraphs that
/// start on the next page, so that the document continues on later pages.
///
/// The first of them breaks the page. In HWP, body text right after this outer table moves when
/// any edit lays the table's host row out again (its stored row is shorter than the table and the
/// text has no stored rows, the G132 shape), and caption creation correctly refuses a moved run.
/// Starting the text on the next page keeps this fixture about the later pages.
pub fn isolated_captionless_nested_table_with_following_body(paragraphs: usize) -> Vec<u8> {
    let seed = isolated_captionless_nested_table();
    let mut input = zip::ZipArchive::new(Cursor::new(seed.as_slice())).unwrap();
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
        // After the isolation edits the last table end closes the outer table.
        let table_end = xml.rfind("</hp:tbl>").unwrap();
        let host_end = table_end + xml[table_end..].find("</hp:p>").unwrap() + "</hp:p>".len();
        let filler = |page_break: u8| format!(r#"<hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="{page_break}" columnBreak="0" merged="0"><hp:run charPrIDRef="0"><hp:t>채움 본문</hp:t></hp:run></hp:p>"#);
        let body: String = (0..paragraphs).map(|index| filler(u8::from(index == 0))).collect();
        xml.insert_str(host_end, &body);
        output.write_all(xml.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}

/// The isolated captionless nested table starting on the third page. The section's first
/// paragraph keeps the section and column definitions with one line of text, the second
/// paragraph starts page two, and the table's host paragraph starts page three.
pub fn isolated_captionless_nested_table_after_two_pages() -> Vec<u8> {
    let seed = isolated_captionless_nested_table();
    let mut input = zip::ZipArchive::new(Cursor::new(seed.as_slice())).unwrap();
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
        let host = tree.root_element().children().find(|node| node.tag_name().name() == "p").unwrap();
        let definitions = host.children().find(|node| node.tag_name().name() == "run").unwrap();
        assert!(definitions.descendants().any(|node| node.tag_name().name() == "secPr"));
        let host_range = host.range();
        let base = host_range.start;
        let run = definitions.range();
        let page_break = host.attribute_node("pageBreak").unwrap().range_value();
        let mut moved = xml[host_range.clone()].to_owned();
        // The later offset first: the definitions run, then the start tag's page break.
        moved.replace_range(run.start - base..run.end - base, "");
        moved.replace_range(page_break.start - base..page_break.end - base, "1");
        let first = format!(r#"<hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0">{}<hp:run charPrIDRef="0"><hp:t>첫 쪽 본문</hp:t></hp:run></hp:p>"#, &xml[run.clone()]);
        let second = r#"<hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="1" columnBreak="0" merged="0"><hp:run charPrIDRef="0"><hp:t>둘째 쪽 본문</hp:t></hp:run></hp:p>"#;
        xml.replace_range(host_range, &format!("{first}{second}{moved}"));
        output.write_all(xml.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}

pub fn nested_centered_vertical_caption(side: &str) -> Vec<u8> {
    nested_caption(side, 0, false, true, false, "Nested proof")
}

pub fn nested_spaced_bottom_caption() -> Vec<u8> {
    nested_caption("BOTTOM", 180, false, true, false, "Nested proof")
}

pub fn nested_caption_twins(side: &str) -> Vec<u8> {
    nested_caption(side, 0, false, matches!(side, "TOP" | "BOTTOM"), true, "Nested proof")
}

pub fn nested_top_emoji_caption() -> Vec<u8> {
    nested_caption("TOP", 0, false, true, false, "Nested 🍎proof")
}

pub fn nested_top_hangul_caption() -> Vec<u8> {
    nested_caption("TOP", 0, false, true, false, "과일 표 🍎 설명서")
}

pub fn nested_top_plain_hangul_caption() -> Vec<u8> {
    nested_caption("TOP", 0, false, true, false, "과일 표 설명서")
}

fn nested_caption(side: &str, gap: u32, split: bool, centered: bool, twins: bool, text: &str) -> Vec<u8> {
    nested_caption_fixture(side, gap, split, centered, twins, text, false)
}

fn nested_caption_fixture(side: &str, gap: u32, split: bool, centered: bool, twins: bool, text: &str, isolated: bool) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(include_bytes!("../fixtures/g132-nested-span.hwpx"))).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        output.start_file(entry.name(), zip::write::SimpleFileOptions::default()
            .compression_method(entry.compression())).unwrap();
        if centered && entry.name() == "Contents/header.xml" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let tree = roxmltree::Document::parse(&xml).unwrap();
            let shape = tree.descendants().find(|node| node.tag_name().name() == "paraPr"
                && node.attribute("id") == Some("0")).unwrap();
            let align = shape.children().find(|node| node.tag_name().name() == "align").unwrap();
            let horizontal = align.attribute_node("horizontal").unwrap().range_value();
            xml.replace_range(horizontal, "CENTER");
            output.write_all(xml.as_bytes()).unwrap();
            continue;
        }
        if entry.name() != "Contents/section0.xml" {
            std::io::copy(&mut entry, &mut output).unwrap();
            continue;
        }
        let mut xml = String::new();
        entry.read_to_string(&mut xml).unwrap();
        let tree = roxmltree::Document::parse(&xml).unwrap();
        let mut tables = tree.descendants().filter(|node| node.has_tag_name(("http://www.hancom.co.kr/hwpml/2011/paragraph", "tbl")));
        let outer = tables.next().unwrap();
        let nested = tables.next().unwrap();
        let before = nested.first_element_child().unwrap().range().start;
        let (width, last_width) = if matches!(side, "TOP" | "BOTTOM") && gap == 283 {
            let width = nested.children().find(|node| node.tag_name().name() == "sz")
                .and_then(|node| node.attribute("width")).unwrap();
            (width, width)
        } else {
            ("8504", "18000")
        };
        let caption = caption_xml(side, width, gap, last_width, text);
        let mut edits = Vec::new();
        if isolated {
            // Keep the parent row's declared height above both content extents.
            // Top alignment prevents any remaining slack from moving the nested table.
            let outer_size = outer.children().find(|node| node.tag_name().name() == "sz").unwrap();
            edits.push((outer_size.attribute_node("height").unwrap().range_value(), "8000".into()));
            let row = outer.children().find(|node| node.tag_name().name() == "tr").unwrap();
            for cell in row.children().filter(|node| node.tag_name().name() == "tc") {
                let cell_size = cell.children().find(|node| node.tag_name().name() == "cellSz").unwrap();
                let content = cell.children().find(|node| node.tag_name().name() == "subList").unwrap();
                edits.push((cell_size.attribute_node("height").unwrap().range_value(), "8000".into()));
                edits.push((content.attribute_node("vertAlign").unwrap().range_value(), "TOP".into()));
            }
            let host = outer.ancestors().find(|node| node.tag_name().name() == "p").unwrap();
            let following = host.next_siblings().skip(1).filter(|node| node.is_element()).collect::<Vec<_>>();
            let [body, other_table] = following.as_slice() else { panic!("expected two following body paragraphs") };
            assert!(body.descendants().any(|node| node.text() == Some("다음본문")));
            assert!(other_table.descendants().any(|node| node.text() == Some("별도이웃표")));
            edits.extend([(body.range(), String::new()), (other_table.range(), String::new())]);
        }
        if twins {
            let row = outer.children().find(|node| node.tag_name().name() == "tr").unwrap();
            let mut cells = row.children().filter(|node| node.tag_name().name() == "tc");
            let paragraph = |cell: roxmltree::Node<'_, '_>| {
                cell.children().find(|node| node.tag_name().name() == "subList").unwrap()
                    .children().find(|node| node.tag_name().name() == "p").unwrap().range()
            };
            let owner = cells.next().unwrap();
            assert!(nested.ancestors().any(|node| node == owner));
            let source = nested.ancestors().find(|node| node.tag_name().name() == "p").unwrap().range();
            let target = paragraph(cells.next().unwrap());
            let mut sibling = xml[source.clone()].to_owned();
            sibling.insert_str(before - source.start, &caption);
            edits.push((target, sibling));
        }
        if side != "NONE" {
            edits.push((before..before, caption));
        }
        if split {
            edits.push((outer.attribute_node("pageBreak").unwrap().range_value(), "CELL".into()));
            for size in outer.children().filter(|node| node.tag_name().name() == "sz")
                .chain(outer.children().filter(|node| node.tag_name().name() == "tr")
                    .flat_map(|row| row.children().filter(|node| node.tag_name().name() == "tc"))
                    .flat_map(|cell| cell.children().filter(|node| node.tag_name().name() == "cellSz")))
            {
                edits.push((size.attribute_node("height").unwrap().range_value(), "100000".into()));
            }
        }
        edits.sort_by_key(|(range, _)| range.start);
        for (range, value) in edits.into_iter().rev() { xml.replace_range(range, &value); }
        output.write_all(xml.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}

/// One single-line caption as the fixtures store it: paragraph shape 0, character shape 0.
fn caption_xml(side: &str, width: &str, gap: u32, last_width: &str, text: &str) -> String {
    format!(r#"<hp:caption side="{side}" fullSz="0" width="{width}" gap="{gap}" lastWidth="{last_width}"><hp:subList id="" textDirection="HORIZONTAL" lineWrap="BREAK" vertAlign="TOP" linkListIDRef="0" linkListNextIDRef="0" textWidth="0" textHeight="0" hasTextRef="0" hasNumRef="0"><hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0"><hp:run charPrIDRef="0"><hp:t>{text}</hp:t></hp:run><hp:linesegarray><hp:lineseg textpos="0" vertpos="0" vertsize="1000" textheight="1000" baseline="850" spacing="600" horzpos="0" horzsize="{width}" flags="393216"/></hp:linesegarray></hp:p></hp:subList></hp:caption>"#)
}
