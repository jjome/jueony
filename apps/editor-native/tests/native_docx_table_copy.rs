#![cfg(windows)]

use std::{fs, io::Write};

use jueony_editor_native::{CellParagraph, FileError, Paragraph, docx_copy, open};

const CELL_VALUES: [&str; 4] = ["가😀", "", "third", "fourth"];

enum Fixture {
    Plain,
    Merged,
    Surrounded,
    TextOnly,
    Leading(&'static str),
    Trailing,
}

fn fixture(path: &std::path::Path, kind: Fixture) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("[Content_Types].xml", options).unwrap();
    zip.write_all(br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#).unwrap();
    zip.start_file("word/document.xml", options).unwrap();
    write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>"#).unwrap();
    let surrounding = matches!(kind, Fixture::Surrounded | Fixture::TextOnly);
    if surrounding { write!(zip, "<w:p><w:r><w:t>앞🙂</w:t></w:r></w:p>").unwrap(); }
    if let Fixture::Leading(text) = kind {
        write!(zip, "<w:p><w:r><w:t>{text}</w:t></w:r></w:p>").unwrap();
    }
    if !matches!(kind, Fixture::TextOnly) {
        write!(zip, "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol/><w:gridCol/></w:tblGrid>").unwrap();
        for (row, cells) in CELL_VALUES.chunks_exact(2).enumerate() {
            write!(zip, "<w:tr>").unwrap();
            for (column, text) in cells.iter().enumerate() {
                if matches!(kind, Fixture::Merged) && row == 0 && column == 0 {
                    write!(zip, r#"<w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:tc>"#).unwrap();
                    break;
                }
                write!(zip, "<w:tc><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:tc>").unwrap();
            }
            write!(zip, "</w:tr>").unwrap();
        }
        write!(zip, "</w:tbl>").unwrap();
    }
    if surrounding || matches!(kind, Fixture::Trailing) {
        write!(zip, "<w:p><w:r><w:t>뒤😀</w:t></w:r></w:p>").unwrap();
    }
    write!(zip, "<w:sectPr/></w:body></w:document>").unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    fs::write(path, &bytes).unwrap();
    bytes
}

#[test]
fn simple_table_copy_reopens_with_cells_and_keeps_both_files_on_rejected_saves() {
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("source.docx");
    let target = scratch.path().join("copy.hwpx");
    let original = fixture(&source, Fixture::Plain);
    let reviewed = docx_copy::Reviewed::load(&source).unwrap();
    assert!(reviewed.losses().iter().any(|loss| loss.contains("keeps its rows")));

    let changed = fixture(&source, Fixture::Merged);
    assert_eq!(docx_copy::save(&source, &target, reviewed.source_hash()), Err(docx_copy::DocxCopyError::SourceChanged));
    assert!(!target.exists());
    assert_eq!(fs::read(&source).unwrap(), changed);
    fs::write(&source, &original).unwrap();

    docx_copy::save(&source, &target, reviewed.source_hash()).unwrap();
    let copy = fs::read(&target).unwrap();
    assert_eq!(docx_copy::save(&source, &target, reviewed.source_hash()), Err(docx_copy::DocxCopyError::SaveCopy(FileError::TargetExists)));
    assert_eq!(fs::read(&target).unwrap(), copy);
    assert_eq!(fs::read(&source).unwrap(), original);

    let mut editor = open();
    let version = editor.open_file(target).unwrap();
    let layout = editor.page_layout(version, 0..1).unwrap();
    let page = &layout.pages[0];
    assert_eq!(page.tables.len(), 1);
    assert_eq!(page.table_cells.len(), 4);
    for (index, text) in CELL_VALUES.iter().enumerate() {
        let row = (index / 2) as u16;
        let column = (index % 2) as u16;
        let cell = page.table_cells.iter().find(|cell| cell.row == row && cell.column == column).unwrap();
        assert_eq!(editor.cell_paragraph(version, CellParagraph { table: cell.table, row, column, paragraph: 0 }).unwrap(), *text);
    }
}

#[test]
fn merged_table_retains_flattening_notice_and_body_text() {
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("merged.docx");
    let target = scratch.path().join("copy.hwpx");
    let original = fixture(&source, Fixture::Merged);
    let reviewed = docx_copy::Reviewed::load(&source).unwrap();
    assert!(reviewed.losses().iter().any(|loss| loss.contains("flattened")));
    docx_copy::save(&source, &target, reviewed.source_hash()).unwrap();
    let mut editor = open();
    let version = editor.open_file(target).unwrap();
    let page = &editor.page_layout(version, 0..1).unwrap().pages[0];
    assert!(page.tables.is_empty());
    for (index, text) in ["가😀", "third", "fourth"].into_iter().enumerate() {
        assert_eq!(editor.paragraph(version, Paragraph { section: 0, index }).unwrap(), text);
    }
    assert_eq!(fs::read(source).unwrap(), original);
}

#[test]
fn body_paragraphs_stay_on_either_side_of_the_reopened_table() {
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("surrounding.docx");
    let target = scratch.path().join("copy.hwpx");
    let original = fixture(&source, Fixture::Surrounded);
    let reviewed = docx_copy::Reviewed::load(&source).unwrap();
    assert_eq!(reviewed.paragraph_count(), 6);
    assert!(reviewed.losses().iter().any(|loss| loss.contains("keeps its rows")));
    docx_copy::save(&source, &target, reviewed.source_hash()).unwrap();

    let mut editor = open();
    let version = editor.open_file(target).unwrap();
    let body = |index| Paragraph { section: 0, index };
    assert_eq!(editor.paragraph(version, body(0)).unwrap(), "앞🙂");
    let [table] = editor.tables(version, body(1)).unwrap()[..] else { panic!("one table at paragraph 1"); };
    assert_eq!(editor.paragraph(version, body(2)).unwrap(), "뒤😀");
    let page = &editor.page_layout(version, 0..1).unwrap().pages[0];
    assert_eq!(page.tables.len(), 1);
    assert_eq!(page.table_cells.len(), CELL_VALUES.len());
    for (index, text) in CELL_VALUES.iter().enumerate() {
        let cell = CellParagraph { table, row: (index / 2) as u16, column: (index % 2) as u16, paragraph: 0 };
        assert_eq!(editor.cell_paragraph(version, cell).unwrap(), *text);
    }
    assert_eq!(fs::read(source).unwrap(), original);
}

#[test]
fn text_only_docx_still_reopens_as_body_paragraphs() {
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("text.docx");
    let target = scratch.path().join("copy.hwpx");
    let original = fixture(&source, Fixture::TextOnly);
    let reviewed = docx_copy::Reviewed::load(&source).unwrap();
    assert_eq!(reviewed.paragraph_count(), 2);
    assert!(reviewed.losses().iter().any(|loss| loss.starts_with("Text only")));
    docx_copy::save(&source, &target, reviewed.source_hash()).unwrap();

    let mut editor = open();
    let version = editor.open_file(target).unwrap();
    assert!(editor.page_layout(version, 0..1).unwrap().pages[0].tables.is_empty());
    assert_eq!(editor.paragraph(version, Paragraph { section: 0, index: 0 }).unwrap(), "앞🙂");
    assert_eq!(editor.paragraph(version, Paragraph { section: 0, index: 1 }).unwrap(), "뒤😀");
    assert_eq!(fs::read(source).unwrap(), original);
}

#[test]
fn leading_paragraph_is_preserved_even_when_empty_and_keeps_save_protection() {
    for leading in ["앞🙂", ""] {
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join("leading.docx");
        let target = scratch.path().join("copy.hwpx");
        let original = fixture(&source, Fixture::Leading(leading));
        let reviewed = docx_copy::Reviewed::load(&source).unwrap();
        assert_eq!(reviewed.paragraph_count(), 5);
        assert!(reviewed.losses().iter().any(|loss| loss.contains("keeps its rows")));

        let changed = fixture(&source, Fixture::Plain);
        assert_eq!(docx_copy::save(&source, &target, reviewed.source_hash()), Err(docx_copy::DocxCopyError::SourceChanged));
        assert!(!target.exists());
        assert_eq!(fs::read(&source).unwrap(), changed);
        fs::write(&source, &original).unwrap();
        docx_copy::save(&source, &target, reviewed.source_hash()).unwrap();
        let copy = fs::read(&target).unwrap();
        assert_eq!(docx_copy::save(&source, &target, reviewed.source_hash()), Err(docx_copy::DocxCopyError::SaveCopy(FileError::TargetExists)));
        assert_eq!(fs::read(&target).unwrap(), copy);

        let mut editor = open();
        let version = editor.open_file(target).unwrap();
        let body = |index| Paragraph { section: 0, index };
        assert_eq!(editor.paragraph(version, body(0)).unwrap(), leading);
        assert!(editor.tables(version, body(0)).unwrap().is_empty());
        let [table] = editor.tables(version, body(1)).unwrap()[..] else { panic!("expected one table after the leading paragraph"); };
        assert_eq!(editor.paragraph(version, body(2)).unwrap(), "");
        for (index, text) in CELL_VALUES.iter().enumerate() {
            let cell = CellParagraph { table, row: (index / 2) as u16, column: (index % 2) as u16, paragraph: 0 };
            assert_eq!(editor.cell_paragraph(version, cell).unwrap(), *text);
        }
        assert_eq!(fs::read(source).unwrap(), original);
    }
}

#[test]
fn trailing_only_paragraph_reopens_immediately_after_the_table() {
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("trailing.docx");
    let target = scratch.path().join("copy.hwpx");
    let original = fixture(&source, Fixture::Trailing);
    let reviewed = docx_copy::Reviewed::load(&source).unwrap();
    assert_eq!(reviewed.paragraph_count(), 5);
    assert!(reviewed.losses().iter().any(|loss| loss.contains("keeps its rows")));
    docx_copy::save(&source, &target, reviewed.source_hash()).unwrap();
    let mut editor = open();
    let version = editor.open_file(target).unwrap();
    let [table] = editor.tables(version, Paragraph { section: 0, index: 0 }).unwrap()[..]
    else { panic!("expected one table at the first paragraph"); };
    assert_eq!(editor.paragraph(version, Paragraph { section: 0, index: 1 }).unwrap(), "뒤😀");
    let page = &editor.page_layout(version, 0..1).unwrap().pages[0];
    assert_eq!(page.tables.len(), 1);
    assert_eq!(page.table_cells.len(), CELL_VALUES.len());
    for (index, text) in CELL_VALUES.iter().enumerate() {
        let cell = CellParagraph { table, row: (index / 2) as u16, column: (index % 2) as u16, paragraph: 0 };
        assert_eq!(editor.cell_paragraph(version, cell).unwrap(), *text);
    }
    assert_eq!(fs::read(source).unwrap(), original);
}

#[test]
fn explicit_decimal_labels_reopen_with_proven_start_override() {
    let scratch = tempfile::tempdir().unwrap();
    const OVERRIDE: &str = r#"<w:lvlOverride w:ilvl="0"><w:startOverride w:val="9"/></w:lvlOverride>"#;
    for (name, second, level_override, expected_label, expected_text) in [
        ("plain", None, "", Some(7), &["7. Item Alpha"][..]),
        ("override", None, OVERRIDE, Some(9), &["9. Item Alpha"][..]),
        ("pair", Some((4, 0)), "", Some(7), &["7. Item Alpha", "8. Item Beta"][..]),
        ("pair-override", Some((4, 0)), OVERRIDE, Some(9), &["9. Item Alpha", "10. Item Beta"][..]),
        ("triple", Some((4, 0)), "", Some(7), &["7. Item Alpha", "8. Item Beta", "9. Item Gamma"][..]),
        ("triple-override", Some((4, 0)), OVERRIDE, Some(9), &["9. Item Alpha", "10. Item Beta", "11. Item Gamma"][..]),
        ("plain-tail", Some((4, 0)), "", None, &["Item Alpha", "Item Beta", "Item Gamma"][..]),
        ("triple-limit", Some((4, 0)), r#"<w:lvlOverride w:ilvl="0"><w:startOverride w:val="2147483645"/></w:lvlOverride>"#, Some(2147483645), &["2147483645. Item Alpha", "2147483646. Item Beta", "2147483647. Item Gamma"][..]),
        ("triple-overflow", Some((4, 0)), r#"<w:lvlOverride w:ilvl="0"><w:startOverride w:val="2147483646"/></w:lvlOverride>"#, None, &["Item Alpha", "Item Beta", "Item Gamma"][..]),
        ("higher-override", Some((4, 0)), r#"<w:lvlOverride w:ilvl="1"><w:startOverride w:val="9"/></w:lvlOverride>"#, None, &["Item Alpha", "Item Beta"][..]),
        ("level-replacement", Some((4, 0)), r#"<w:lvlOverride w:ilvl="0"><w:startOverride w:val="9"/><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="•"/></w:lvl></w:lvlOverride>"#, None, &["Item Alpha", "Item Beta"][..]),
        ("duplicate-override", Some((4, 0)), concat!(r#"<w:lvlOverride w:ilvl="0"><w:startOverride w:val="9"/></w:lvlOverride>"#, r#"<w:lvlOverride w:ilvl="0"><w:startOverride w:val="10"/></w:lvlOverride>"#), None, &["Item Alpha", "Item Beta"][..]),
        ("number-overflow", Some((4, 0)), r#"<w:lvlOverride w:ilvl="0"><w:startOverride w:val="2147483647"/></w:lvlOverride>"#, None, &["Item Alpha", "Item Beta"][..]),
        ("different-id", Some((5, 0)), "", None, &["Item Alpha", "Item Beta"][..]),
        ("mixed-depth", Some((4, 1)), "", None, &["Item Alpha", "Item Beta"][..]),
        ("defined-nested-level", Some((4, 1)), "", None, &["7. Item Alpha", "7.1. Item Beta"][..]),
        ("nested-reset", Some((4, 1)), "", None, &["7. Item Alpha", "7.1. Item Beta", "7.2. Item Gamma", "8. Item Delta", "8.1. Item Epsilon"][..]),
        ("nested-no-reset", Some((4, 1)), "", None, &["Item Alpha", "Item Beta", "Item Gamma", "Item Delta", "Item Epsilon"][..]),
        ("nested-override", Some((4, 1)), OVERRIDE, None, &["Item Alpha", "Item Beta"][..]),
        ("nested-other-id", Some((5, 1)), "", None, &["Item Alpha", "Item Beta"][..]),
        ("nested-orphan", Some((4, 1)), "", None, &["Item Alpha", "Item Beta"][..]),
        ("nested-bullet", Some((4, 1)), "", None, &["Item Alpha", "Item Beta"][..]),
        ("nested-table", Some((4, 1)), "", None, &["Item Alpha", "Item Beta", "Cell", "Item Gamma"][..]),
    ] {
        let source = scratch.path().join(format!("{name}.docx"));
        let target = scratch.path().join(format!("{name}.hwpx"));
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        let paragraph = |id, level, text| format!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="{id}"/></w:numPr></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#,
        );
        let first = paragraph(4, u16::from(name == "nested-orphan"), "Item Alpha");
        let second = second.map(|(id, level)| paragraph(id, level, "Item Beta")).unwrap_or_default();
        let third = match name {
            "plain-tail" => "<w:p><w:r><w:t>Item Gamma</w:t></w:r></w:p>".to_owned(),
            _ if expected_text.len() == 3 => paragraph(4, 0, "Item Gamma"),
            _ => String::new(),
        };
        let separate_instance = if matches!(name, "different-id" | "nested-other-id") {
            r#"<w:num w:numId="5"><w:abstractNumId w:val="2"/></w:num>"#
        } else { "" };
        let nested = name.starts_with("nested-") || name == "defined-nested-level";
        let (level_type, nested_level) = if nested {
            let restart = if name == "nested-no-reset" { r#"<w:lvlRestart w:val="0"/>"# } else { "" };
            let (format, pattern) = if name == "nested-bullet" { ("bullet", "•") } else { ("decimal", "%1.%2.") };
            ("multilevel", format!(r#"<w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="{format}"/>{restart}<w:suff w:val="space"/><w:lvlText w:val="{pattern}"/></w:lvl>"#))
        } else {
            ("singleLevel", String::new())
        };
        let tail = match name {
            "nested-reset" | "nested-no-reset" => [
                paragraph(4, 1, "Item Gamma"), paragraph(4, 0, "Item Delta"), paragraph(4, 1, "Item Epsilon"),
            ].concat(),
            "nested-table" => format!(
                "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol/></w:tblGrid><w:tr><w:tc><w:p><w:r><w:t>Cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl>{}",
                paragraph(4, 1, "Item Gamma"),
            ),
            _ => String::new(),
        };
        for (part, xml) in [
            ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/></Types>"#.to_owned()),
            ("_rels/.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_owned()),
            ("word/_rels/document.xml.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering" Target="numbering.xml"/></Relationships>"#.to_owned()),
            ("word/document.xml", format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{first}{second}{third}{tail}<w:sectPr/></w:body></w:document>"#)),
            ("word/numbering.xml", format!(r#"<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:abstractNum w:abstractNumId="2"><w:multiLevelType w:val="{level_type}"/><w:lvl w:ilvl="0"><w:start w:val="7"/><w:numFmt w:val="decimal"/><w:suff w:val="space"/><w:lvlText w:val="%1."/></w:lvl>{nested_level}</w:abstractNum><w:num w:numId="4"><w:abstractNumId w:val="2"/>{level_override}</w:num>{separate_instance}</w:numbering>"#)),
        ] {
            zip.start_file(part, options).unwrap();
            zip.write_all(xml.as_bytes()).unwrap();
        }
        let bytes = zip.finish().unwrap().into_inner();
        fs::write(&source, &bytes).unwrap();
        let review = docx_copy::Reviewed::load(&source).unwrap();
        assert_eq!(review.report()["preserved_decimal_prefix"].as_u64(), expected_label);
        let losses = review.detailed_losses();
        assert_eq!(review.paragraph_count(), expected_text.len());
        let notice = match (expected_label, expected_text.len()) {
            (Some(first), 1) => format!("{first}. is retained as plain text"),
            (Some(first), 2) => format!("{first}. and {}. are retained as plain text", first + 1),
            (Some(first), count) => format!("from {first}. through {}. are retained as plain text", first + count as u64 - 1),
            (None, _) if matches!(name, "nested-reset" | "defined-nested-level") => "Two-level list labels are retained as plain text".to_owned(),
            (None, _) if name == "nested-table" => "on 3 top-level body paragraph(s) will be omitted".to_owned(),
            (None, 3) if name == "plain-tail" => "on 2 top-level body paragraph(s) will be omitted".to_owned(),
            _ => format!("on {} top-level body paragraph(s) will be omitted", expected_text.len()),
        };
        assert!(losses.iter().any(|loss| loss.contains(&notice)));
        assert_eq!(docx_copy::save(&source, &target, &"0".repeat(64)), Err(docx_copy::DocxCopyError::SourceChanged));
        assert!(!target.exists());
        assert_eq!(fs::read(&source).unwrap(), bytes);
        docx_copy::save(&source, &target, review.source_hash()).unwrap();
        let mut editor = open();
        let version = editor.open_file(target.clone()).unwrap();
        for (index, text) in expected_text.iter().enumerate() {
            assert_eq!(editor.paragraph(version, Paragraph { section: 0, index }).unwrap(), *text);
        }
        if nested {
            let hwp = editor.encode_document(version, jueony_editor_native::DocumentFormat::Hwp).unwrap();
            let reopened = editor.open_document(&hwp).unwrap();
            for (index, text) in expected_text.iter().enumerate() {
                assert_eq!(editor.paragraph(reopened, Paragraph { section: 0, index }).unwrap(), *text);
            }
        }
        let written = fs::read(&target).unwrap();
        assert_eq!(docx_copy::save(&source, &target, review.source_hash()), Err(docx_copy::DocxCopyError::SaveCopy(FileError::TargetExists)));
        assert_eq!(fs::read(&target).unwrap(), written);
        assert_eq!(fs::read(source).unwrap(), bytes);
    }
}

#[test]
fn direct_bold_italic_and_single_underline_runs_reopen_without_changing_text_or_approval() {
    use jueony_editor_native::{BodyUnderline, FontSlant, FontWeight, ReplaceText, TextPosition, TextRange};
    use sha2::{Digest, Sha256};

    const UNDERLINE_NOTICE: &str = "Explicit single underline on supported body runs is retained.";
    const COLOR_NOTICE: &str = "Explicit RGB text color on supported body runs is retained.";
    const FIRST_COLOR: [u8; 4] = [0xef, 0x71, 0x09, 0];
    const SECOND_COLOR: [u8; 4] = [0x12, 0xab, 0xcd, 0];

    let default_color = {
        let mut editor = open();
        let version = editor.create_document().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let version = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph, bytes: 0..0 }, replacement: "가",
        }).unwrap();
        editor.body_text_color_at(version, TextPosition { paragraph, byte: 0 }).unwrap()
    };
    let scratch = tempfile::tempdir().unwrap();
    use FontWeight::{Bold, Regular};
    let run = |properties: &str, text: &str| format!("<w:r>{properties}<w:t>{text}</w:t></w:r>");
    for (name, runs, text, expected) in [
        ("bold", run("<w:rPr><w:b/></w:rPr>", "가😀나"), "가😀나", &[Bold, Bold, Bold][..]),
        ("disabled", run(r#"<w:rPr><w:b w:val="0"/></w:rPr>"#, "가😀나"), "가😀나", &[Regular, Regular, Regular][..]),
        ("combined", run("<w:rPr><w:b/><w:i/></w:rPr>", "가😀나"), "가😀나", &[Bold, Bold, Bold][..]),
        ("italic-range", [run("", "가"), run(r#"<w:rPr><w:i w:val="true"/></w:rPr>"#, "😀나"), run("", "다")].concat(),
            "가😀나다", &[Regular, Regular, Regular, Regular][..]),
        ("underline-range", [
            run("<w:rPr><w:b/></w:rPr>", "가"),
            run(r#"<w:rPr><w:u w:val="single"/></w:rPr>"#, "😀나"),
            run("<w:rPr><w:i/></w:rPr>", "다"),
        ].concat(), "가😀나다", &[Bold, Regular, Regular, Regular][..]),
        ("duplicate-italic", run("<w:rPr><w:i/><w:i/></w:rPr>", "가😀나"), "가😀나", &[Regular, Regular, Regular][..]),
        ("complex-italic", run("<w:rPr><w:iCs/></w:rPr>", "가😀나"), "가😀나", &[Regular, Regular, Regular][..]),
        ("alternating", [run("", "가"), run("<w:rPr><w:b/></w:rPr>", "😀나"), run("", "다"), run(r#"<w:rPr><w:b w:val="true"/></w:rPr>"#, "라")].concat(),
            "가😀나다라", &[Regular, Bold, Bold, Regular, Bold][..]),
        ("unsupported-after-bold", [run("<w:rPr><w:b/></w:rPr>", "😀"), run(r#"<w:rPr><w:i/><w:u w:val="double"/></w:rPr>"#, "나")].concat(),
            "😀나", &[Regular, Regular][..]),
        ("two-paragraphs", [
            run("", "다"),
            run(r#"<w:rPr><w:b/><w:i/><w:u w:val="single"/><w:color w:val="12aBcD"/></w:rPr>"#, "😀라"),
            run("", "마"),
        ].concat(), "다😀라마", &[Regular, Bold, Bold, Regular][..]),
        ("unsupported-second-paragraph", run(r#"<w:rPr><w:u w:val="single" w:color="FF0000"/></w:rPr>"#, "다😀라"),
            "다😀라", &[Regular, Regular, Regular][..]),
        ("complex-underline", run(r#"<w:rPr><w:u w:val="wave"/></w:rPr>"#, "다😀라"),
            "다😀라", &[Regular, Regular, Regular][..]),
        ("duplicate-underline", run(r#"<w:rPr><w:u w:val="single"/><w:u w:val="single"/></w:rPr>"#, "다😀라"),
            "다😀라", &[Regular, Regular, Regular][..]),
        ("color-range", [
            run("", "가"),
            run(r#"<w:rPr><w:color w:val="12ABCD"/></w:rPr>"#, "😀나"),
            run("", "다"),
        ].concat(), "가😀나다", &[Regular, Regular, Regular, Regular][..]),
        ("color-theme", [
            run(r#"<w:rPr><w:b/><w:color w:val="ef7109"/></w:rPr>"#, "가"),
            run(r#"<w:rPr><w:color w:val="12ABCD" w:themeColor="accent1"/></w:rPr>"#, "😀나"),
        ].concat(), "가😀나", &[Regular, Regular, Regular][..]),
        ("color-theme-tint", run(r#"<w:rPr><w:color w:val="12ABCD" w:themeTint="80"/></w:rPr>"#, "가😀나"),
            "가😀나", &[Regular, Regular, Regular][..]),
        ("color-auto", run(r#"<w:rPr><w:b/><w:color w:val="auto"/></w:rPr>"#, "가😀나"),
            "가😀나", &[Regular, Regular, Regular][..]),
        ("color-sign", run(r#"<w:rPr><w:color w:val="+12345"/></w:rPr>"#, "가😀나"),
            "가😀나", &[Regular, Regular, Regular][..]),
        ("color-duplicate", run(r#"<w:rPr><w:color w:val="12ABCD"/><w:color w:val="EF7109"/></w:rPr>"#, "가😀나"),
            "가😀나", &[Regular, Regular, Regular][..]),
        ("color-short", run(r#"<w:rPr><w:color w:val="12345"/></w:rPr>"#, "가😀나"),
            "가😀나", &[Regular, Regular, Regular][..]),
        ("color-not-hex", run(r#"<w:rPr><w:color w:val="12GBCD"/></w:rPr>"#, "가😀나"),
            "가😀나", &[Regular, Regular, Regular][..]),
    ] {
        let two_paragraphs = matches!(name, "two-paragraphs" | "unsupported-second-paragraph");
        let leading = if two_paragraphs {
            let properties = if name == "unsupported-second-paragraph" {
                r#"<w:rPr><w:b/><w:u w:val="single"/><w:color w:val="EF7109"/></w:rPr>"#
            } else {
                r#"<w:rPr><w:b/><w:color w:val="ef7109"/></w:rPr>"#
            };
            format!("<w:p>{}{}</w:p>", run("", "가😀"), run(properties, "나"))
        } else {
            String::new()
        };
        let source = scratch.path().join(format!("{name}.docx"));
        let target = scratch.path().join(format!("{name}.hwpx"));
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("[Content_Types].xml", options).unwrap();
        zip.write_all(br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#).unwrap();
        zip.start_file("_rels/.rels", options).unwrap();
        zip.write_all(br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#).unwrap();
        zip.start_file("word/document.xml", options).unwrap();
        write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{leading}<w:p>{runs}</w:p><w:sectPr/></w:body></w:document>"#).unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        fs::write(&source, &bytes).unwrap();
        let review = docx_copy::Reviewed::load(&source).unwrap();
        let underline = matches!(name, "underline-range" | "two-paragraphs");
        let color = matches!(name, "color-range" | "two-paragraphs");
        let italic = matches!(name, "combined" | "italic-range" | "underline-range" | "two-paragraphs");
        let bold = expected.contains(&Bold) || name == "two-paragraphs";
        let source_hash = format!("{:x}", Sha256::digest(&bytes));
        assert_eq!(review.source_hash(), source_hash.as_str());
        assert_eq!(review.paragraph_count(), if two_paragraphs { 2 } else { 1 });
        let report = review.report();
        assert_eq!(report["source_sha256"].as_str(), Some(source_hash.as_str()));
        assert_eq!(report["preserved_direct_underline"], underline, "{name}");
        assert_eq!(review.detailed_losses().iter().any(|loss| loss == UNDERLINE_NOTICE), underline, "{name}");
        assert_eq!(report["preserved_direct_text_color"], color, "{name}");
        assert_eq!(review.detailed_losses().iter().any(|loss| loss == COLOR_NOTICE), color, "{name}");
        assert_eq!(review.detailed_losses().iter().any(|loss| loss.starts_with("Text only:")), !(bold || italic || underline || color), "{name}");
        assert_eq!(report["preserved_direct_italic"], italic);
        assert_eq!(review.detailed_losses().iter().any(|loss| loss.contains("Explicit italic")), italic);
        assert_eq!(report["preserved_direct_bold"], bold);
        assert_eq!(review.detailed_losses().iter().any(|loss| loss.contains("Explicit bold")), bold);
        assert_eq!(docx_copy::save(&source, &target, &"0".repeat(64)), Err(docx_copy::DocxCopyError::SourceChanged));
        assert!(!target.exists());
        assert_eq!(fs::read(&source).unwrap(), bytes);
        assert_eq!(docx_copy::save(&source, &target, review.source_hash()).unwrap(), report);
        let mut editor = open();
        let version = editor.open_file(target.clone()).unwrap();
        if two_paragraphs {
            let paragraph = Paragraph { section: 0, index: 0 };
            assert_eq!(editor.paragraph(version, paragraph).unwrap(), "가😀나");
            for (byte, character) in "가😀나".char_indices() {
                let format = editor.body_character_format_at(version, TextPosition { paragraph, byte }).unwrap();
                assert_eq!(format.weight, if bold && character == '나' { Bold } else { Regular });
                assert_eq!(format.slant, FontSlant::Upright);
                assert_eq!(editor.body_underline_at(version, TextPosition { paragraph, byte }).unwrap(), BodyUnderline::Off);
                assert_eq!(editor.body_text_color_at(version, TextPosition { paragraph, byte }).unwrap(),
                    if color && character == '나' { FIRST_COLOR } else { default_color }, "{name} at byte {byte}");
            }
        }
        let paragraph = Paragraph { section: 0, index: usize::from(two_paragraphs) };
        assert_eq!(editor.paragraph(version, paragraph).unwrap(), text);
        assert_eq!(text.chars().count(), expected.len());
        for (index, ((byte, _), &weight)) in text.char_indices().zip(expected).enumerate() {
            let format = editor.body_character_format_at(version, TextPosition { paragraph, byte }).unwrap();
            assert_eq!(format.weight, weight);
            let slant = if name == "combined"
                || (matches!(name, "italic-range" | "two-paragraphs") && (1..=2).contains(&index))
                || (name == "underline-range" && index == 3)
            {
                FontSlant::Italic
            } else {
                FontSlant::Upright
            };
            assert_eq!(format.slant, slant);
            let expected_underline = if underline && (1..=2).contains(&index) {
                BodyUnderline::Single
            } else {
                BodyUnderline::Off
            };
            assert_eq!(editor.body_underline_at(version, TextPosition { paragraph, byte }).unwrap(),
                expected_underline, "{name} at byte {byte}");
            assert_eq!(editor.body_text_color_at(version, TextPosition { paragraph, byte }).unwrap(),
                if color && (1..=2).contains(&index) { SECOND_COLOR } else { default_color }, "{name} at byte {byte}");
        }
        let before = fs::read(&target).unwrap();
        assert_eq!(docx_copy::save(&source, &target, review.source_hash()), Err(docx_copy::DocxCopyError::SaveCopy(FileError::TargetExists)));
        assert_eq!(fs::read(&target).unwrap(), before);
        assert_eq!(fs::read(&source).unwrap(), bytes);
    }
}
