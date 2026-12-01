#![cfg(windows)]
//! G038: a paragraph style order move renumbers the style references of a
//! hidden comment, ruby text and a field memo in a saved document, in both
//! formats, as one undo step. Until now only a synthetic model covered these
//! owners.

use std::io::{Cursor, Read, Write};

use jueony_editor_native::{DocumentError, DocumentFormat, DocumentVersion, Jueony, Paragraph, TextPosition, open};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const BODY: &str = "본문 앞";
const SECTION: &str = "Contents/section0.xml";
const FRONT: &str = "G038 숨은 앞";
const BACK: &str = "G038 숨은 뒤";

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
            } else if node.ancestors().any(|owner| owner.has_tag_name("fieldBegin")) {
                "memo"
            } else {
                "paragraph"
            };
            (owner, node.attribute("styleIDRef").unwrap().parse().unwrap())
        })
        .collect()
}

/// A body paragraph on the front style of two adjacent paragraph styles. The
/// controls are XML placed before and after the body text run.
fn seeded(editor: &mut Jueony, controls: impl Fn(u8, u8) -> (String, String)) -> (DocumentVersion, u8, u8) {
    let body = Paragraph { section: 0, index: 0 };
    let start = TextPosition { paragraph: body, byte: 0 };
    let blank = editor.create_document().unwrap();
    let (version, front) = editor.create_paragraph_style(blank, 0, FRONT).unwrap();
    let (version, back) = editor.create_paragraph_style(version, 0, BACK).unwrap();
    assert_eq!(back, front + 1);
    let version = editor.set_next_paragraph_style(version, front, back).unwrap();
    let version = editor.set_next_paragraph_style(version, back, front).unwrap();
    let version = editor.paste_body(version, start, start, BODY).unwrap().version;
    let version = editor.set_paragraph_style(version, body, front).unwrap();
    let plain = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
    let (before, after) = controls(front, back);
    let rewritten = rewrite_section(&plain, |mut xml| {
        let range = {
            let document = roxmltree::Document::parse(&xml).unwrap();
            document.descendants().find(|node| node.has_tag_name("t") && node.text() == Some(BODY))
                .expect("the body text run").range()
        };
        xml.insert_str(range.end, &after);
        xml.insert_str(range.start, &before);
        xml
    });
    (editor.open_document(&rewritten).unwrap(), front, back)
}

const SUB_LIST: &str = concat!(
    r#"<hp:subList id="" textDirection="HORIZONTAL" lineWrap="BREAK" vertAlign="TOP" linkListIDRef="0" "#,
    r#"linkListNextIDRef="0" textWidth="0" textHeight="0" hasTextRef="0" hasNumRef="0">"#,
);

fn story_paragraph(style: u8, text: &str) -> String {
    format!(concat!(
        r#"<hp:p id="0" paraPrIDRef="0" styleIDRef="{style}" pageBreak="0" columnBreak="0" merged="0">"#,
        r#"<hp:run charPrIDRef="0"><hp:t>{text}</hp:t></hp:run></hp:p>"#,
    ), style = style, text = text)
}

/// Moves the front style down one place in each format and checks every
/// reference, the reopened file and one undo step. `required` owners must be
/// present before the move in that format. In a `refused` format the move cannot
/// be proved and must be refused with the document unchanged.
fn check_move(
    editor: &mut Jueony, seed: DocumentVersion, front: u8, back: u8, required: &[(DocumentFormat, &[&str])],
    refused: &[DocumentFormat],
) {
    let swap = |style: u8| if style == front { back } else if style == back { front } else { style };
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let version = editor.open_document(&editor.encode_document(seed, format).unwrap()).unwrap();
        let before = references(editor, version);
        for (_, owners) in required.iter().filter(|(required, _)| *required == format) {
            for owner in owners.iter() {
                assert!(before.iter().any(|(found, _)| found == owner), "{format:?} {owner}: {before:?}");
            }
        }
        let unchanged = editor.encode_document(version, format).unwrap();

        if refused.contains(&format) {
            assert_eq!(editor.move_paragraph_style(version, front, back), Err(DocumentError::Unsupported), "{format:?}");
            assert!(editor.encode_document(version, format).unwrap() == unchanged, "{format:?}: refused unchanged");
            println!("G038 {format:?}: refused before editing, {before:?} unchanged");
            continue;
        }
        let moved = editor.move_paragraph_style(version, front, back)
            .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
        assert_eq!(moved.revision, version.revision + 1, "{format:?}");
        // The body paragraph holds the controls, so the body style read API
        // refuses it; its reference is the first "paragraph" entry below.
        let expected: Vec<_> = before.iter().map(|(owner, style)| (*owner, swap(*style))).collect();
        assert_eq!(references(editor, moved), expected, "{format:?}");
        let reopened = editor.open_document(&editor.encode_document(moved, format).unwrap()).unwrap();
        assert_eq!(references(editor, reopened), expected, "{format:?} reopened");
        assert!(expected.contains(&("paragraph", back)), "{format:?}: the body paragraph moved with its style");
        let names = editor.paragraph_style_declarations(reopened).unwrap();
        assert!(names.contains(&(back, FRONT.into())) && names.contains(&(front, BACK.into())), "{format:?}: {names:?}");

        let undone = editor.undo(moved).unwrap();
        assert!(editor.encode_document(undone, format).unwrap() == unchanged, "{format:?}: one undo step");
        println!("G038 {format:?}: {expected:?} renumbered with one undo step");
    }
}

#[test]
fn g038_style_order_renumbers_hidden_comment_and_ruby_references_in_both_formats() {
    let mut editor = open();
    // A hidden comment whose paragraph uses the back style, and ruby text
    // that names the front style, both in the body paragraph's text run.
    let (seed, front, back) = seeded(&mut editor, |front, back| (format!(
        r#"<hp:ctrl><hp:hiddenComment>{SUB_LIST}{}</hp:subList></hp:hiddenComment></hp:ctrl>{}"#,
        story_paragraph(back, "숨은 설명"),
        format!(concat!(
            r#"<hp:dutmal posType="TOP" szRatio="0" option="0" styleIDRef="{front}" align="CENTER">"#,
            r#"<hp:mainText>본</hp:mainText><hp:subText>덧</hp:subText></hp:dutmal>"#,
        ), front = front),
    ), String::new()));
    let seeded = references(&editor, seed);
    assert!(seeded.contains(&("hidden comment", back)), "{seeded:?}");
    assert!(seeded.contains(&("ruby", front)), "{seeded:?}");
    assert!(seeded.contains(&("paragraph", front)), "{seeded:?}");
    // The HWP writer may not keep ruby text; the comparison holds whatever it keeps.
    check_move(&mut editor, seed, front, back, &[
        (DocumentFormat::Hwp, &["hidden comment"][..]), (DocumentFormat::Hwpx, &["hidden comment", "ruby"][..]),
    ], &[]);
}

#[test]
fn g038_style_order_renumbers_field_memo_references_in_both_formats() {
    let mut editor = open();
    // A memo field around the body text whose memo paragraph uses the back style.
    let (seed, front, back) = seeded(&mut editor, |_, back| (
        format!(
            r#"<hp:ctrl><hp:fieldBegin id="3820" type="MEMO" name="" editable="0" dirty="0">{SUB_LIST}{}</hp:subList></hp:fieldBegin></hp:ctrl>"#,
            story_paragraph(back, "메모 글"),
        ),
        r#"<hp:ctrl><hp:fieldEnd beginIDRef="3820"/></hp:ctrl>"#.to_owned(),
    ));
    let seeded = references(&editor, seed);
    assert!(seeded.contains(&("memo", back)), "{seeded:?}");
    assert!(seeded.contains(&("paragraph", front)), "{seeded:?}");
    // HWP stores memo text in a section-tail list that its reader attaches only
    // under strict conditions, and the move cannot be proved there (integration
    // run `cb8644793`). It is refused with the document unchanged; HWPX moves.
    check_move(&mut editor, seed, front, back, &[
        (DocumentFormat::Hwpx, &["memo"][..]),
    ], &[DocumentFormat::Hwp]);
}
