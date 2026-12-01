use jueony_editor_native::{
    BodyUnderline, DocumentError, DocumentFormat, FileError, Paragraph, ParagraphAlignment, ReplaceText,
    TextPosition, TextRange, open,
};

#[test]
fn style_copy_uses_new_hwpx_file_and_roundtrips_without_source_content() {
    let scratch = tempfile::tempdir().unwrap();
    for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
        let mut editor = open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let blank = editor.create_document().unwrap();
        let private_text = "원본에만 있는 문장 📝";
        let source = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: private_text,
        }).unwrap();
        let catalog = editor.paragraph_style_declarations(source).unwrap();
        let style = catalog.iter().find(|(_, name)| name == "본문").unwrap().0;
        let outline = catalog.iter().find(|(_, name)| name == "개요 1").unwrap().0;
        let source = editor.set_paragraph_style(source, paragraph, style).unwrap();
        let shape = editor.paragraph_geometry(source, paragraph).unwrap();
        let source_path = scratch.path().join(format!("private.{extension}"));
        let source_bytes = editor.encode_document(source, format).unwrap();
        std::fs::write(&source_path, &source_bytes).unwrap();
        let source = editor.open_file(source_path.clone()).unwrap();
        let copy_path = scratch.path().join(format!("style-{extension}.hwpx"));
        let name = "공유 문단 📝";
        let refused = scratch.path().join(format!("refused-{extension}.hwpx"));
        assert_eq!(editor.export_paragraph_style_copy(source, outline, name, refused.clone()),
            Err(FileError::Document(DocumentError::Unsupported)));
        assert!(!refused.exists());
        assert_eq!(editor.export_paragraph_style_copy(source, style, "본문", refused.clone()),
            Err(FileError::Document(DocumentError::InvalidRange)));
        assert!(!refused.exists());
        assert_eq!(editor.export_paragraph_style_copy(source, style, name, source_path.clone()),
            Err(FileError::TargetExists));
        let wrong_format = scratch.path().join(format!("style-{extension}.hwp"));
        assert_eq!(editor.export_paragraph_style_copy(source, style, name, wrong_format.clone()),
            Err(FileError::FormatMismatch));
        assert!(!wrong_format.exists());

        let (receipt, copy_id) = editor.export_paragraph_style_copy(source, style, name, copy_path.clone()).unwrap();
        assert_eq!((receipt.version, receipt.format, &receipt.path), (source, DocumentFormat::Hwpx, &copy_path));
        let copy_bytes = std::fs::read(&copy_path).unwrap();
        assert_eq!(editor.export_paragraph_style_copy(source, style, name, copy_path),
            Err(FileError::TargetExists));
        let copy = editor.open_document(&copy_bytes).unwrap();
        assert_eq!(editor.paragraph(copy, paragraph), Ok(""));
        assert!(editor.paragraph_style_declarations(copy).unwrap().contains(&(copy_id, name.to_owned())));
        let copy_applied = editor.set_paragraph_style(copy, paragraph, copy_id).unwrap();
        assert_eq!(editor.paragraph_geometry(copy_applied, paragraph), Ok(shape));
        assert_eq!(editor.paragraph(source, paragraph), Ok(private_text));
        assert_eq!(editor.paragraph_style(source, paragraph), Ok(style));
        assert_eq!(editor.undo(source), Err(DocumentError::HistoryUnavailable));
        assert!(std::fs::read(source_path).unwrap() == source_bytes);

        let target = editor.create_document().unwrap();
        let (target, collision) = editor.create_paragraph_style(target, 0, "기존 정의").unwrap();
        assert_eq!(copy_id, collision);
        let target_bytes = editor.encode_document(target, format).unwrap();
        let target = editor.open_document(&target_bytes).unwrap();
        let target_catalog = editor.paragraph_style_declarations(target).unwrap();
        assert_eq!(editor.import_paragraph_style(target, &copy_bytes, copy_id, "기존 정의"), Err(DocumentError::InvalidRange));
        let (imported, id) = editor.import_paragraph_style(target, &copy_bytes, copy_id, name).unwrap();
        assert_ne!(id, collision);
        assert_eq!(imported.revision, target.revision + 1);
        let undone = editor.undo(imported).unwrap();
        assert_eq!(editor.paragraph_style_declarations(undone), Ok(target_catalog));
        let redone = editor.redo(undone).unwrap();
        let applied = editor.set_paragraph_style(redone, paragraph, id).unwrap();
        let reopened = editor.open_document(&editor.encode_document(applied, format).unwrap()).unwrap();
        assert_eq!(editor.paragraph_style(reopened, paragraph), Ok(id));
        assert_eq!(editor.paragraph_geometry(reopened, paragraph), Ok(shape));
        assert!(editor.paragraph_style_declarations(reopened).unwrap().contains(&(collision, "기존 정의".into())));
    }
}

#[test]
fn style_copy_declares_a_different_font_with_the_same_id_under_a_new_id() {
    use std::io::{Cursor, Read, Write};
    use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

    const PRIVATE: &str = "Private Font Definition";
    fn header(bytes: Vec<u8>) -> String {
        let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut header = String::new();
        archive.by_name("Contents/header.xml").unwrap().read_to_string(&mut header).unwrap();
        header
    }
    /// The start tags of one element, without the closing `>`.
    fn tags<'a>(xml: &'a str, element: &str) -> Vec<&'a str> {
        let opening = format!("<{element} ");
        xml.match_indices(&opening).map(|(at, _)| &xml[at..at + xml[at..].find('>').unwrap()]).collect()
    }
    fn attribute<'a>(tag: &'a str, name: &str) -> &'a str {
        let key = format!(" {name}=\"");
        let start = tag.find(&key).unwrap_or_else(|| panic!("{name} in {tag}")) + key.len();
        tag[start..].split('"').next().unwrap()
    }
    /// (ID, face) of every declared font in every language slot.
    fn faces(header: &str) -> Vec<(&str, &str)> {
        tags(header, "hh:font").into_iter().map(|tag| (attribute(tag, "id"), attribute(tag, "face"))).collect()
    }

    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let bytes = editor.encode_document(blank, DocumentFormat::Hwpx).unwrap();
    let blank_header = header(bytes.clone());
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut altered = ZipWriter::new(Cursor::new(Vec::new()));
    let mut replaced = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        altered.start_file(entry.name(), SimpleFileOptions::default().compression_method(entry.compression())).unwrap();
        if entry.name() == "Contents/header.xml" {
            let mut header = String::new();
            entry.read_to_string(&mut header).unwrap();
            let new_header = header.replace("face=\"함초롬바탕\"", &format!("face=\"{PRIVATE}\""));
            replaced = new_header != header;
            altered.write_all(new_header.as_bytes()).unwrap();
        } else {
            std::io::copy(&mut entry, &mut altered).unwrap();
        }
    }
    assert!(replaced);
    let source = editor.open_document(&altered.finish().unwrap().into_inner()).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("private-font.hwpx");
    let style = editor.paragraph_style(source, Paragraph { section: 0, index: 0 }).unwrap();
    let name = "다른 글꼴";

    // N011 contract: a face the new document lacks is declared, never matched
    // by ID. The source face sits at the ID the new document gives 함초롬바탕.
    let (receipt, id) = editor.export_paragraph_style_copy(source, style, name, path.clone()).unwrap();
    assert_eq!((receipt.format, &receipt.path), (DocumentFormat::Hwpx, &path));
    let copy = header(std::fs::read(&path).unwrap());
    let original = faces(&blank_header);
    let declared = faces(&copy);
    let same_id: Vec<_> = original.iter().filter(|(_, face)| *face == "함초롬바탕").map(|(id, _)| *id).collect();
    assert_eq!(same_id, vec!["1"; 7]);
    // Every face of the new document keeps its ID. Each language slot holds
    // IDs 0 and 1, so the source face is added once per slot as ID 2.
    assert!(original.iter().all(|font| declared.contains(font)));
    let added: Vec<(&str, &str)> = declared.iter().copied().filter(|font| !original.contains(font)).collect();
    assert_eq!(added, vec![("2", PRIVATE); 7]);

    // The copied style's character shape refers to the added face in every slot.
    let declaration = tags(&copy, "hh:style").into_iter().find(|tag| attribute(tag, "name") == name).unwrap();
    assert_eq!(attribute(declaration, "id"), id.to_string());
    let shape = attribute(declaration, "charPrIDRef");
    let opening = tags(&copy, "hh:charPr").into_iter().find(|tag| attribute(tag, "id") == shape).unwrap();
    let at = copy.find(opening).unwrap();
    let body = &copy[at..at + copy[at..].find("</hh:charPr>").unwrap()];
    let fonts = tags(body, "hh:fontRef")[0];
    for language in ["hangul", "latin", "hanja", "japanese", "other", "symbol", "user"] {
        assert_eq!(attribute(fonts, language), "2", "{language}");
    }
    assert_eq!(editor.undo(source), Err(DocumentError::HistoryUnavailable));
}

#[test]
fn import_reuses_target_resources_and_records_one_edit_in_both_formats() {
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut editor = open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let blank = editor.create_document().unwrap();
        let source = editor.encode_document(blank, format).unwrap();
        let source_style = editor.paragraph_style(blank, paragraph).unwrap();
        let text = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞한📝끝",
        }).unwrap();
        let aligned = editor.set_paragraph_alignment(text, paragraph, ParagraphAlignment::Center).unwrap();
        let formatted = editor.set_body_underline(aligned, TextRange { paragraph, bytes: 6..10 }, true).unwrap();
        let original = editor.encode_document(formatted, format).unwrap();
        let target = editor.open_document(&original).unwrap();
        let target_before_import = editor.encode_document(target, format).unwrap();
        let catalog = editor.paragraph_style_declarations(target).unwrap();
        assert_eq!(editor.import_paragraph_style(target, &source, u8::MAX, "이식"), Err(DocumentError::InvalidRange));
        assert_eq!(editor.import_paragraph_style(target, &source, source_style, &catalog[0].1), Err(DocumentError::InvalidRange));
        let (imported, id) = editor.import_paragraph_style(target, &source, source_style, "이식").unwrap();
        assert_eq!(imported.revision, target.revision + 1);
        assert_eq!(editor.import_paragraph_style(target, &source, source_style, "오래된 버전"), Err(DocumentError::StaleVersion));
        let reopened = editor.open_document(&editor.encode_document(imported, format).unwrap()).unwrap();
        assert_eq!(editor.paragraph_style(reopened, paragraph), Ok(source_style));
        let applied = editor.set_paragraph_style(reopened, paragraph, id).unwrap();
        let reapplied = editor.open_document(&editor.encode_document(applied, format).unwrap()).unwrap();
        assert_eq!(editor.paragraph_style(reapplied, paragraph), Ok(id));
        assert_eq!(editor.paragraph(reapplied, paragraph), Ok("앞한📝끝"));
        assert_eq!(editor.paragraph_alignment(reapplied, paragraph), Ok(ParagraphAlignment::Center));
        for (byte, underline) in [(3, BodyUnderline::Off), (6, BodyUnderline::Single), (10, BodyUnderline::Off)] {
            assert_eq!(editor.body_underline_at(reapplied, TextPosition { paragraph, byte }), Ok(underline));
        }
        let undone = editor.undo(imported).unwrap();
        assert!(editor.encode_document(undone, format).unwrap() == target_before_import, "{format:?}");
        let redone = editor.redo(undone).unwrap();
        let mut expected = catalog;
        expected.push((id, "이식".into()));
        assert_eq!(editor.paragraph_style_declarations(redone), Ok(expected));
    }
}
