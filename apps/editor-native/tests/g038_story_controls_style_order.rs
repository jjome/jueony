#![cfg(windows)]
//! G038: a paragraph style order move renumbers the style references of a
//! hidden comment and of ruby text in a saved document, in both formats, as
//! one undo step. Until now only a synthetic model covered these owners.

use std::io::{Cursor, Read, Write};

use jueony_editor_native::{DocumentFormat, DocumentVersion, Jueony, Paragraph, TextPosition, open};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const BODY: &str = "본문 앞";
const SECTION: &str = "Contents/section0.xml";

fn rewrite_section(bytes: &[u8], rewrite: impl Fn(String) -> String) -> Vec<u8> {
    let mut input = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut item = input.by_index(index).unwrap();
        if item.name() != SECTION {
            output.raw_copy_file(item).unwrap();
            continue;
        }
        let mut xml = String::new();
        item.read_to_string(&mut xml).unwrap();
        output.start_file(SECTION, SimpleFileOptions::default()).unwrap();
        output.write_all(rewrite(xml).as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}

/// Every paragraph and ruby style reference of the document, in document
/// order, read from its HWPX projection: `(owner, styleIDRef)`.
fn references(editor: &Jueony, version: DocumentVersion) -> Vec<(&'static str, u8)> {
    let bytes = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
    let mut xml = String::new();
    ZipArchive::new(Cursor::new(bytes)).unwrap().by_name(SECTION).unwrap().read_to_string(&mut xml).unwrap();
    let document = roxmltree::Document::parse(&xml).unwrap();
    document.descendants()
        .filter(|node| node.has_tag_name("p") || node.has_tag_name("dutmal"))
        .map(|node| {
            let owner = if node.has_tag_name("dutmal") {
                "ruby"
            } else if node.ancestors().any(|owner| owner.has_tag_name("hiddenComment")) {
                "hidden comment"
            } else {
                "paragraph"
            };
            (owner, node.attribute("styleIDRef").unwrap().parse().unwrap())
        })
        .collect()
}

#[test]
fn g038_style_order_renumbers_hidden_comment_and_ruby_references_in_both_formats() {
    let mut editor = open();
    let body = Paragraph { section: 0, index: 0 };
    let start = TextPosition { paragraph: body, byte: 0 };
    let blank = editor.create_document().unwrap();
    let (version, front) = editor.create_paragraph_style(blank, 0, "G038 숨은 앞").unwrap();
    let (version, back) = editor.create_paragraph_style(version, 0, "G038 숨은 뒤").unwrap();
    assert_eq!(back, front + 1);
    let version = editor.set_next_paragraph_style(version, front, back).unwrap();
    let version = editor.set_next_paragraph_style(version, back, front).unwrap();
    let version = editor.paste_body(version, start, start, BODY).unwrap().version;
    let version = editor.set_paragraph_style(version, body, front).unwrap();
    let plain = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();

    // A hidden comment whose paragraph uses the back style, and ruby text
    // that names the front style, both in the body paragraph's text run.
    let rewritten = rewrite_section(&plain, |mut xml| {
        let at = {
            let document = roxmltree::Document::parse(&xml).unwrap();
            document.descendants().find(|node| node.has_tag_name("t") && node.text() == Some(BODY))
                .expect("the body text run").range().start
        };
        xml.insert_str(at, &format!(concat!(
            r#"<hp:ctrl><hp:hiddenComment><hp:subList id="" textDirection="HORIZONTAL" lineWrap="BREAK" "#,
            r#"vertAlign="TOP" linkListIDRef="0" linkListNextIDRef="0" textWidth="0" textHeight="0" "#,
            r#"hasTextRef="0" hasNumRef="0"><hp:p id="0" paraPrIDRef="0" styleIDRef="{back}" pageBreak="0" "#,
            r#"columnBreak="0" merged="0"><hp:run charPrIDRef="0"><hp:t>숨은 설명</hp:t></hp:run></hp:p>"#,
            r#"</hp:subList></hp:hiddenComment></hp:ctrl>"#,
            r#"<hp:dutmal posType="TOP" szRatio="0" option="0" styleIDRef="{front}" align="CENTER">"#,
            r#"<hp:mainText>본</hp:mainText><hp:subText>덧</hp:subText></hp:dutmal>"#,
        ), back = back, front = front));
        xml
    });
    let seed = editor.open_document(&rewritten).unwrap();
    let seeded = references(&editor, seed);
    assert!(seeded.contains(&("hidden comment", back)), "{seeded:?}");
    assert!(seeded.contains(&("ruby", front)), "{seeded:?}");
    assert!(seeded.contains(&("paragraph", front)), "{seeded:?}");

    let swap = |style: u8| if style == front { back } else if style == back { front } else { style };
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let version = editor.open_document(&editor.encode_document(seed, format).unwrap()).unwrap();
        let before = references(&editor, version);
        assert!(before.contains(&("hidden comment", back)), "{format:?}: {before:?}");
        if format == DocumentFormat::Hwpx {
            assert!(before.contains(&("ruby", front)), "{format:?}: {before:?}");
        } else if !before.iter().any(|(owner, _)| *owner == "ruby") {
            // The comparison below holds whatever the HWP writer keeps.
            println!("G038 HWP: the reopened document carries no ruby text");
        }
        let unchanged = editor.encode_document(version, format).unwrap();

        let moved = editor.move_paragraph_style(version, front, back)
            .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
        assert_eq!(moved.revision, version.revision + 1, "{format:?}");
        let expected: Vec<_> = before.iter().map(|(owner, style)| (*owner, swap(*style))).collect();
        assert_eq!(references(&editor, moved), expected, "{format:?}");
        let reopened = editor.open_document(&editor.encode_document(moved, format).unwrap()).unwrap();
        assert_eq!(references(&editor, reopened), expected, "{format:?} reopened");
        assert_eq!(editor.paragraph_style(reopened, body), Ok(back), "{format:?}");
        let names = editor.paragraph_style_declarations(reopened).unwrap();
        assert!(names.contains(&(back, "G038 숨은 앞".into())) && names.contains(&(front, "G038 숨은 뒤".into())),
            "{format:?}: {names:?}");

        let undone = editor.undo(moved).unwrap();
        assert!(editor.encode_document(undone, format).unwrap() == unchanged, "{format:?}: one undo step");
        println!("G038 {format:?}: {} references renumbered with one undo step", expected.len());
    }
}
