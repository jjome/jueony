#![cfg(windows)]
//! G038: a master page read from an HWP file is stored as a raw record list. A
//! paragraph style move now renumbers its reference in the saved HWP file (engine
//! patch `g038-hwp-master`), as one undo step, through the public editor API.

use std::io::{Cursor, Read, Write};

use jueony_editor_native::{DocumentFormat, DocumentVersion, Jueony, Paragraph, TextPosition, open};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const FRONT: &str = "G038 바탕쪽 앞";
const BACK: &str = "G038 바탕쪽 뒤";
const MASTER: &str = "바탕쪽 글";

fn is_master_page(name: &str) -> bool {
    name.starts_with("Contents/masterpage") && name.ends_with(".xml")
}

/// Every master page paragraph as (style, text), read from the document's HWPX projection.
fn master_paragraphs(editor: &Jueony, version: DocumentVersion) -> Vec<(u8, String)> {
    let bytes = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let names: Vec<String> = archive.file_names().filter(|name| is_master_page(name)).map(str::to_owned).collect();
    let mut paragraphs = Vec::new();
    for name in names {
        let mut xml = String::new();
        archive.by_name(&name).unwrap().read_to_string(&mut xml).unwrap();
        let document = roxmltree::Document::parse(&xml).unwrap();
        paragraphs.extend(document.descendants().filter(|node| node.has_tag_name("p")).map(|node| {
            let text: String = node.descendants().filter(|child| child.has_tag_name("t"))
                .filter_map(|child| child.text()).collect();
            (node.attribute("styleIDRef").unwrap().parse::<u8>().unwrap(), text)
        }));
    }
    paragraphs
}

fn master_styles(editor: &Jueony, version: DocumentVersion) -> Vec<u8> {
    master_paragraphs(editor, version).into_iter().map(|(style, _)| style).collect()
}

/// Points every master page paragraph of an HWPX package at `style`.
fn restyle_master_pages(bytes: &[u8], style: u8) -> Vec<u8> {
    let mut input = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    let mut rewritten = 0;
    for index in 0..input.len() {
        let mut item = input.by_index(index).unwrap();
        if !is_master_page(item.name()) {
            output.raw_copy_file(item).unwrap();
            continue;
        }
        let name = item.name().to_owned();
        let mut xml = String::new();
        item.read_to_string(&mut xml).unwrap();
        let ranges: Vec<_> = {
            let document = roxmltree::Document::parse(&xml).unwrap();
            document.descendants().filter(|node| node.has_tag_name("p"))
                .map(|node| node.attribute_node("styleIDRef").unwrap().range_value()).collect()
        };
        for range in ranges.into_iter().rev() {
            xml.replace_range(range, &style.to_string());
            rewritten += 1;
        }
        output.start_file(name, SimpleFileOptions::default()).unwrap();
        output.write_all(xml.as_bytes()).unwrap();
    }
    assert!(rewritten > 0, "the package has a master page paragraph");
    output.finish().unwrap().into_inner()
}

#[test]
fn g038_hwp_master_page_reference_moves_into_the_saved_file() {
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let body = Paragraph { section: 0, index: 0 };
    let start = TextPosition { paragraph: body, byte: 0 };
    let blank = editor.create_document().unwrap();
    let (version, front) = editor.create_paragraph_style(blank, 0, FRONT).unwrap();
    let (version, back) = editor.create_paragraph_style(version, 0, BACK).unwrap();
    assert_eq!(back, front + 1);
    let version = editor.paste_body(version, start, start, "본문").unwrap().version;
    let version = editor.set_section_master_line(version, 0, Some(MASTER)).unwrap();
    let package = restyle_master_pages(&editor.encode_document(version, DocumentFormat::Hwpx).unwrap(), back);
    let seed = editor.open_document(&package).unwrap();
    assert_eq!(master_styles(&editor, seed), vec![back]);

    // Saved as HWP and reopened, the master page is a raw list in its section definition.
    let input = scratch.path().join("master.hwp");
    let original = editor.encode_document(seed, DocumentFormat::Hwp).unwrap();
    std::fs::write(&input, &original).unwrap();
    let opened = editor.open_file(input.clone()).unwrap();
    assert_eq!(master_styles(&editor, opened), vec![back]);
    let unchanged = editor.encode_document(opened, DocumentFormat::Hwp).unwrap();

    let moved = editor.move_paragraph_style(opened, back, front).unwrap();
    assert_eq!(moved.revision, opened.revision + 1);
    let saved = scratch.path().join("moved.hwp");
    std::fs::write(&saved, editor.encode_document(moved, DocumentFormat::Hwp).unwrap()).unwrap();
    let mut reader = open();
    let reopened = reader.open_file(saved).unwrap();
    assert_eq!(master_styles(&reader, reopened), vec![front], "the renumbered reference reaches the HWP file");
    // `section_master_line` reads only plain master pages, whose paragraphs keep
    // style 0, so the text is read from the projection with its style.
    assert_eq!(master_paragraphs(&reader, reopened), vec![(front, MASTER.to_owned())]);
    let names = reader.paragraph_style_declarations(reopened).unwrap();
    assert!(names.contains(&(front, BACK.into())) && names.contains(&(back, FRONT.into())), "{names:?}");

    // A second move works on the rewritten list, and each move is one undo step.
    let back_again = editor.move_paragraph_style(moved, front, back).unwrap();
    assert_eq!(master_styles(&editor, back_again), vec![back]);
    let undone = editor.undo(back_again).unwrap();
    assert_eq!(master_styles(&editor, undone), vec![front]);
    let undone = editor.undo(undone).unwrap();
    assert!(editor.encode_document(undone, DocumentFormat::Hwp).unwrap() == unchanged, "two undo steps");
    assert!(std::fs::read(&input).unwrap() == original, "the opened file is not rewritten");
}
