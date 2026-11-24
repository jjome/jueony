#![cfg(windows)]

use jueony_editor_native::{CellParagraph, CellTextRange, DocumentError, DocumentFormat, Paragraph, ReplaceCellText, TextPosition, open};
use std::io::{Cursor, Read, Write};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };

fn fixture(height: u32, with_zone: bool) -> Vec<u8> {
    let mut editor = open();
    let version = editor.create_document().unwrap();
    let version = editor.insert_table(version, TextPosition { paragraph: BODY, byte: 0 }, 2, 2).unwrap();
    let table = editor.tables(version, BODY).unwrap()[0];
    let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    let version = editor.replace_cell_text(ReplaceCellText {
        version, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "한😀",
    }).unwrap().version;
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
                    "sz" if node.parent() == Some(table) => height * 2,
                    _ => return None,
                };
                let attribute = node.attributes().find(|attr| attr.name() == "height").unwrap();
                Some((attribute.range_value(), value.to_string()))
            }).collect::<Vec<_>>();
            assert_eq!(updates.len(), 5);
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

#[test]
fn cell_subdivision_same_format_reopen_and_single_undo() {
    let mut editor = open();
    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join("original.hwpx");
    let bytes = fixture(3500, false);
    std::fs::write(&input, &bytes).unwrap();
    for (rows, columns) in [(1, 2), (2, 1), (2, 2)] {
        let before = editor.open_file(input.clone()).unwrap();
        let table = editor.tables(before, BODY).unwrap()[0];
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let original = editor.page_layout(before, 0..1).unwrap();
        let original_run = original.pages[0].text.iter().find(|run| run.text.contains('한')).unwrap();
        assert_eq!(original_run.font_weight, jueony_editor_native::FontWeight::Bold);
        let wrong = CellParagraph { table: jueony_editor_native::TableAddress { control: table.control + 1, ..table }, ..cell };
        assert_eq!(editor.subdivide_body_cell(before, wrong, rows, columns), Err(DocumentError::InvalidRange));
        assert_eq!(editor.subdivide_body_cell(before, cell, 1, 1), Err(DocumentError::Unsupported));
        assert_eq!(editor.page_layout(before, 0..1).unwrap(), original);
        let changed = editor.subdivide_body_cell(before, cell, rows, columns).unwrap();
        assert_eq!(changed.revision, before.revision + 1);
        assert_eq!(editor.subdivide_body_cell(before, cell, rows, columns), Err(DocumentError::StaleVersion));
        let output = scratch.path().join(format!("split-{rows}-{columns}.hwpx"));
        editor.save_new_file(changed, output.clone()).unwrap();
        let mut reader = open();
        let saved = reader.open_file(output).unwrap();
        let layout = reader.page_layout(saved, 0..1).unwrap();
        assert_eq!(layout.pages[0].tables, original.pages[0].tables);
        assert_eq!(reader.cell_paragraph(saved, cell).unwrap(), "한😀");
        let saved_run = layout.pages[0].text.iter().find(|run| run.text.contains('한')).unwrap();
        assert_eq!((saved_run.font_weight, saved_run.font_size), (original_run.font_weight, original_run.font_size));
        let neighbor_before = original.pages[0].table_cells.iter()
            .find(|cell| (cell.row, cell.column) == (0, 1)).unwrap();
        let neighbor_after = layout.pages[0].table_cells.iter().chain(&layout.pages[0].merged_cells)
            .find(|cell| (cell.row, cell.column) == (0, columns)).unwrap();
        assert_eq!(neighbor_after.bounds, neighbor_before.bounds);
        assert_eq!(layout.pages[0].table_cells.len() + layout.pages[0].merged_cells.len(),
            usize::from(rows * columns) + 3);
        for row in 0..rows {
            for column in 0..columns {
                if (row, column) != (0, 0) {
                    assert_eq!(reader.cell_paragraph(saved, CellParagraph { row, column, ..cell }).unwrap(), "");
                }
            }
        }
        let undone = editor.undo(changed).unwrap();
        assert_eq!(editor.page_layout(undone, 0..1).unwrap(), original);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert!(std::fs::read(&input).unwrap() == bytes);
    }
    for source in [fixture(200, false), fixture(3500, true)] {
        let version = editor.open_document(&source).unwrap();
        let table = editor.tables(version, BODY).unwrap()[0];
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        assert_eq!(editor.subdivide_body_cell(version, cell, 2, 2), Err(DocumentError::Unsupported));
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
    }
}
