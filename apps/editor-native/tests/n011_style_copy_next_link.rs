#![cfg(windows)]

use std::{fs, io::{Cursor, Read, Write}};
use jueony_editor_native::{
    DocumentError, DocumentFormat, FileError, Paragraph, ParagraphStyleBasics, ReplaceText,
    TextRange, open,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

// Keep the name and ID of B while making its stored paragraph shape different.
fn change_reference(bytes: &[u8], other: u8) -> Vec<u8> {
    let mut input = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut item = input.by_index(index).unwrap();
        output.start_file(item.name(), SimpleFileOptions::default().compression_method(item.compression())).unwrap();
        if item.name() == "Contents/header.xml" {
            let mut xml = String::new();
            item.read_to_string(&mut xml).unwrap();
            let doc = roxmltree::Document::parse(&xml).unwrap();
            let other = other.to_string();
            let reference = |id: &str| doc.descendants().find(|node|
                node.has_tag_name("style") && node.attribute("id") == Some(id))
                .unwrap().attribute_node("paraPrIDRef").unwrap();
            let original = reference("0");
            let replacement = reference(&other).value().to_owned();
            assert_ne!(original.value(), replacement);
            let range = original.range_value();
            xml.replace_range(range, &replacement);
            output.write_all(xml.as_bytes()).unwrap();
        } else {
            std::io::copy(&mut item, &mut output).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn n011_hwpx_style_copy_reimports_only_with_matching_next_definition() {
    let root = tempfile::tempdir().unwrap();
    let mut editor = open();
    let paragraph = Paragraph { section: 0, index: 0 };
    let blank = editor.create_document().unwrap();
    let blank_bytes = editor.encode_document(blank, DocumentFormat::Hwpx).unwrap();
    let baseline_catalog = editor.paragraph_style_declarations(blank).unwrap();
    let other = baseline_catalog.iter().find(|(_, name)| name == "본문").unwrap().0;
    let (source, a) = editor.create_paragraph_style(blank, 0, "합성 A").unwrap();
    let source = editor.set_next_paragraph_style(source, a, 0).unwrap();
    let (source, unrelated) = editor.create_paragraph_style(source, 0, "합성 별도 스타일").unwrap();
    let source_path = root.path().join("source.hwpx");
    let source_bytes = editor.encode_document(source, DocumentFormat::Hwpx).unwrap();
    fs::write(&source_path, &source_bytes).unwrap();
    let source = editor.open_file(source_path.clone()).unwrap();
    let source_catalog = editor.paragraph_style_declarations(source).unwrap();

    let copy_path = root.path().join("copy.hwpx");
    let (_, exported) = editor.export_paragraph_style_copy(source, a, "내보낸 A", copy_path.clone()).unwrap();
    let copy_bytes = fs::read(&copy_path).unwrap();
    let copy = editor.open_document(&copy_bytes).unwrap();
    assert_eq!(editor.next_paragraph_style(copy, exported), Ok(Some(0)));
    let mut expected = baseline_catalog.clone();
    expected.push((exported, "내보낸 A".into()));
    assert_eq!(editor.paragraph_style_declarations(copy).unwrap(), expected);
    assert_eq!(editor.paragraph_style_declarations(source).unwrap(), source_catalog);
    assert_eq!(editor.next_paragraph_style(source, unrelated), Ok(Some(unrelated)));
    assert_eq!(editor.next_paragraph_style(source, a), Ok(Some(0)));
    assert_eq!(fs::read(source_path).unwrap(), source_bytes);

    let matching = editor.open_document(&blank_bytes).unwrap();
    let (matching, imported) = editor.import_paragraph_style(matching, &copy_bytes, exported, "다시 가져온 A").unwrap();
    let output = root.path().join("reimported.hwpx");
    editor.save_new_file(matching, output.clone()).unwrap();
    let reopened = editor.open_file(output).unwrap();
    assert_eq!(editor.next_paragraph_style(reopened, imported), Ok(Some(0)));
    assert_eq!(editor.paragraph_style(reopened, paragraph), Ok(0));
    let basics: ParagraphStyleBasics = editor.stored_paragraph_style_basics(reopened, paragraph).unwrap();
    assert_eq!(basics.id, 0);
    assert_eq!(editor.stored_paragraph_style_basics(reopened, paragraph), Ok(basics.clone()));
    let conflicting = ParagraphStyleBasics { bold: !basics.bold, ..basics };
    let before_compare = editor.encode_document(reopened, DocumentFormat::Hwpx).unwrap();
    assert_eq!(editor.match_paragraph_style_basics(reopened, &conflicting, ["합성 불일치"; 7]),
        Err(DocumentError::Unsupported));
    assert_eq!(editor.encode_document(reopened, DocumentFormat::Hwpx).unwrap(), before_compare);
    assert_eq!(editor.next_paragraph_style(reopened, 0), Ok(Some(0)));
    let mut expected = baseline_catalog.clone();
    expected.push((imported, "다시 가져온 A".into()));
    assert_eq!(editor.paragraph_style_declarations(reopened).unwrap(), expected);

    let different = editor.open_document(&change_reference(&blank_bytes, other)).unwrap();
    let before = editor.encode_document(different, DocumentFormat::Hwpx).unwrap();
    assert_eq!(editor.import_paragraph_style(different, &copy_bytes, exported, "거절"),
        Err(DocumentError::Unsupported));
    assert_eq!(editor.encode_document(different, DocumentFormat::Hwpx).unwrap(), before);
    assert_eq!(fs::read(copy_path).unwrap(), copy_bytes);

    let scratch_source = editor.open_document(&source_bytes).unwrap();
    let linked_to_unavailable = editor.set_next_paragraph_style(scratch_source, a, unrelated).unwrap();
    let rejected = root.path().join("unavailable.hwpx");
    assert!(matches!(editor.export_paragraph_style_copy(linked_to_unavailable, a, "거절", rejected.clone()),
        Err(FileError::Document(DocumentError::Unsupported))));
    assert!(!rejected.exists());
}

#[test]
fn n011_two_portable_copies_preserve_shared_shapes_and_first_import() {
    let root = tempfile::tempdir().unwrap();
    let mut editor = open();
    let body = Paragraph { section: 0, index: 0 };
    let formats = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];
    for (source_format, source_ext) in formats {
        let directory = root.path().join(source_ext);
        fs::create_dir(&directory).unwrap();
        let blank = editor.create_document().unwrap();
        let (source, a) = editor.create_paragraph_style(blank, 0, "합성 A").unwrap();
        let (source, b) = editor.create_paragraph_style(source, 0, "합성 B").unwrap();
        let source = editor.set_next_paragraph_style(source, a, 0).unwrap();
        let source_path = directory.join(format!("source.{source_ext}"));
        editor.save_new_file(source, source_path.clone()).unwrap();
        let source_bytes = fs::read(&source_path).unwrap();
        let source = editor.open_file(source_path.clone()).unwrap();
        let source_shapes = editor.paragraph_style_shape_ids(source, 0).unwrap();
        assert_eq!(editor.paragraph_style_shape_ids(source, a), Ok(source_shapes));
        assert_eq!(editor.paragraph_style_shape_ids(source, b), Ok(source_shapes));
        assert_eq!(editor.next_paragraph_style(source, a), Ok(Some(0)));
        assert_eq!(editor.next_paragraph_style(source, b), Ok(Some(b)));

        let a_path = directory.join("first.hwpx");
        let b_path = directory.join("second.hwpx");
        let (_, a_copy) = editor.export_paragraph_style_copy(source, a, "첫 사본", a_path.clone()).unwrap();
        let (_, b_copy) = editor.export_paragraph_style_copy(source, b, "둘째 사본", b_path.clone()).unwrap();
        let a_bytes = fs::read(&a_path).unwrap();
        let b_bytes = fs::read(&b_path).unwrap();

        for (target_format, target_ext) in formats {
            let target = editor.create_document().unwrap();
            let target = editor.replace_text(ReplaceText {
                version: target,
                range: TextRange { paragraph: body, bytes: 0..0 },
                replacement: "대상 본문 📝",
            }).unwrap();
            let target_bytes = editor.encode_document(target, target_format).unwrap();
            let target = editor.open_document(&target_bytes).unwrap();
            let mut catalog = editor.paragraph_style_declarations(target).unwrap();
            let shapes = editor.paragraph_style_shape_ids(target, 0).unwrap();

            let (target, first) = editor.import_paragraph_style(target, &a_bytes, a_copy, "첫 이식").unwrap();
            let target = editor.set_paragraph_style(target, body, first).unwrap();
            catalog.push((first, "첫 이식".into()));
            let before_collision = editor.encode_document(target, target_format).unwrap();
            assert_eq!(
                editor.import_paragraph_style(target, &b_bytes, b_copy, "첫 이식"),
                Err(DocumentError::InvalidRange)
            );
            assert_eq!(editor.encode_document(target, target_format).unwrap(), before_collision);
            assert_eq!(editor.paragraph_style_declarations(target).unwrap(), catalog);
            assert_eq!(editor.paragraph_style(target, body), Ok(first));

            let (target, second) = editor.import_paragraph_style(target, &b_bytes, b_copy, "둘째 이식").unwrap();
            assert_ne!(first, second);
            catalog.push((second, "둘째 이식".into()));
            let output = directory.join(format!("output.{target_ext}"));
            editor.save_new_file(target, output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.paragraph_style_declarations(reopened).unwrap(), catalog);
            assert_eq!(editor.paragraph(reopened, body), Ok("대상 본문 📝"));
            assert_eq!(editor.paragraph_style(reopened, body), Ok(first));
            assert_eq!(editor.next_paragraph_style(reopened, first), Ok(Some(0)));
            assert_eq!(editor.next_paragraph_style(reopened, second), Ok(Some(second)));
            for id in [0, first, second] {
                assert_eq!(editor.paragraph_style_shape_ids(reopened, id), Ok(shapes));
            }
        }
        assert_eq!(fs::read(source_path).unwrap(), source_bytes);
        assert_eq!(fs::read(a_path).unwrap(), a_bytes);
        assert_eq!(fs::read(b_path).unwrap(), b_bytes);
    }
}
