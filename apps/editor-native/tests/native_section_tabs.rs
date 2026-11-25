use jueony_editor_native::{open, DocumentError, DocumentFormat, PageLength, Paragraph, ReplaceText, TextPosition, TextRange};
use sha2::{Digest, Sha256};
use std::{fs, io::{Cursor, Read}};

#[test]
fn section_tab_command_advances_history_once_and_preserves_the_neighbor_in_both_formats() {
    let mut editor = open();
    let fixture = editor.open_document(include_bytes!("fixtures/section-default-tabs.hwpx")).unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: "가\t".len() };
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let original_bytes = editor.encode_document(fixture, format).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        let source = scratch.path().join(format!("original.{extension}"));
        fs::write(&source, &original_bytes).unwrap();
        let base = editor.open_file(source.clone()).unwrap();
        let base_bytes = editor.encode_document(base, format).unwrap();
        let old_spacing = editor.section_default_tab_spacing(base, 0).unwrap();
        let next_spacing = editor.section_default_tab_spacing(base, 1).unwrap();
        let original_layout = editor.page_layout(base, 0..2).unwrap();
        let original_caret = editor.caret_rect(base, at).unwrap();
        let original_paint_x = tab_run_end_x(&original_layout);
        let spacing = PageLength(6500);
        assert_eq!(editor.set_section_default_tab_spacing(base, 0, old_spacing), Ok(base));
        assert_eq!(editor.set_section_default_tab_spacing(base, 2, spacing), Err(DocumentError::InvalidRange));
        assert_eq!(editor.set_section_default_tab_spacing(base, 0, PageLength(0)), Err(DocumentError::InvalidPageGeometry));
        assert_eq!(editor.set_section_default_tab_spacing(base, 0, PageLength(u32::MAX)), Err(DocumentError::InvalidPageGeometry));
        assert_eq!(editor.encode_document(base, format).unwrap(), base_bytes);
        assert_eq!(editor.undo(base), Err(DocumentError::HistoryUnavailable));

        let edited = editor.set_section_default_tab_spacing(base, 0, spacing).unwrap();
        assert_eq!(edited.revision, base.revision + 1);
        assert_eq!(editor.set_section_default_tab_spacing(base, 0, old_spacing), Err(DocumentError::StaleVersion));
        assert_eq!(editor.section_default_tab_spacing(base, 0), Err(DocumentError::StaleVersion));
        let edited_caret = editor.caret_rect(edited, at).unwrap();
        assert_eq!(edited_caret.page_index, original_caret.page_index);
        let edited_layout = editor.page_layout(edited, 0..2).unwrap();
        let edited_paint_x = tab_run_end_x(&edited_layout);
        let delta = f64::from(spacing.0 - old_spacing.0) * 96.0 / 7200.0;
        assert!((edited_paint_x - original_paint_x - delta).abs() < 0.2, "{format:?}: {original_paint_x} -> {edited_paint_x}, expected delta {delta}");
        assert!((edited_caret.x - original_caret.x - delta).abs() < 0.2, "{format:?}");
        assert_eq!(editor.page_layout(edited, 1..2).unwrap().pages[0], original_layout.pages[1]);
        let edited_bytes = editor.encode_document(edited, format).unwrap();

        let undone = editor.undo(edited).unwrap();
        assert_eq!(undone.revision, edited.revision + 1);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert_eq!(editor.encode_document(undone, format).unwrap(), base_bytes);
        assert_eq!(editor.page_layout(undone, 0..2).unwrap(), original_layout);
        assert_eq!(editor.set_section_default_tab_spacing(undone, 0, old_spacing), Ok(undone));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(redone.revision, undone.revision + 1);
        assert_eq!(editor.encode_document(redone, format).unwrap(), edited_bytes);

        let reopened = editor.open_document(&edited_bytes).unwrap();
        assert_eq!(editor.section_default_tab_spacing(reopened, 0), Ok(spacing));
        assert_eq!(editor.section_default_tab_spacing(reopened, 1), Ok(next_spacing));
        assert_eq!(editor.caret_rect(reopened, at).unwrap(), edited_caret);
        assert_eq!(editor.page_layout(reopened, 1..2).unwrap().pages[0], original_layout.pages[1]);
        let path = scratch.path().join(format!("tabs.{extension}"));
        editor.save_new_file(reopened, path.clone()).unwrap();
        let written = fs::read(&path).unwrap();
        if format == DocumentFormat::Hwpx {
            assert!(verify_hwpx_tabs(&written, &[6500, next_spacing.0 as u32]).0 > 0);
        }
        let disk = editor.open_file(path).unwrap();
        assert_eq!(editor.caret_rect(disk, at).unwrap(), edited_caret);
        assert_eq!(tab_run_end_x(&editor.page_layout(disk, 0..2).unwrap()), edited_paint_x);
        assert_eq!(fs::read(source).unwrap(), original_bytes);
        eprintln!("{format:?} unresolved tab fixture saved sha256 {:x}", Sha256::digest(written));
    }
}

#[test]
fn g069_same_format_disk_reopen_and_section_merge_keep_tab_units() {
    let fixture = include_bytes!("fixtures/section-default-tabs.hwpx");
    eprintln!("source sha256 {:x}", Sha256::digest(fixture));
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let first = Paragraph { section: 0, index: 0 };
        let blank = editor.create_document().unwrap();
        let authored = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "ABCDE",
        }).unwrap();
        let split = editor.insert_section_break(authored, TextPosition { paragraph: first, byte: 2 }).unwrap();
        let mut version = editor.insert_section_break(split.version, TextPosition {
            paragraph: Paragraph { section: 1, index: 0 }, byte: 1,
        }).unwrap().version;
        for (section, spacing) in [2000, 4000, 6000].into_iter().enumerate() {
            version = editor.set_section_default_tab_spacing(version, section, PageLength(spacing)).unwrap();
        }
        let path = scratch.path().join(format!("three.{extension}"));
        let layout = editor.page_layout(version, 0..3).unwrap();
        editor.save_new_file(version, path.clone()).unwrap();
        let first = fs::read(&path).unwrap();
        let first_xml = (format == DocumentFormat::Hwpx)
            .then(|| verify_hwpx_tabs(&first, &[2000, 4000, 6000]));
        let mut reopened = open();
        let saved = reopened.open_file(path.clone()).unwrap();
        assert_eq!(reopened.page_layout(saved, 0..3).unwrap(), layout);
        for (section, spacing) in [2000, 4000, 6000].into_iter().enumerate() {
            assert_eq!(reopened.section_default_tab_spacing(saved, section), Ok(PageLength(spacing)));
        }
        reopened.save_document(saved).unwrap();
        let twice = fs::read(&path).unwrap();
        if let Some(first_xml) = first_xml {
            assert_eq!(verify_hwpx_tabs(&twice, &[2000, 4000, 6000]), first_xml);
        }
        let saved = reopened.open_file(path.clone()).unwrap();
        assert_eq!(reopened.page_layout(saved, 0..3).unwrap(), layout);
        let merged = reopened.merge_section_boundary(saved, 1).unwrap().version;
        let merged_layout = reopened.page_layout(merged, 0..2).unwrap();
        let merged_path = scratch.path().join(format!("merged.{extension}"));
        reopened.save_new_file(merged, merged_path.clone()).unwrap();
        let merged_bytes = fs::read(&merged_path).unwrap();
        if format == DocumentFormat::Hwpx {
            verify_hwpx_tabs(&merged_bytes, &[2000, 6000]);
        }
        let mut verify = open();
        let merged = verify.open_file(merged_path).unwrap();
        assert_eq!(verify.section_default_tab_spacing(merged, 0), Ok(PageLength(2000)));
        assert_eq!(verify.section_default_tab_spacing(merged, 1), Ok(PageLength(6000)));
        assert_eq!(verify.section_default_tab_spacing(merged, 2), Err(DocumentError::InvalidRange));
        assert_eq!(verify.page_layout(merged, 0..2).unwrap(), merged_layout);
        assert_eq!(fs::read(path).unwrap(), twice);
        eprintln!("{format:?}: first {:x}, repeated {:x}, merged {:x}",
            Sha256::digest(first), Sha256::digest(twice), Sha256::digest(merged_bytes));
    }
}

fn tab_run_end_x(layout: &jueony_editor_native::PageLayout) -> f64 {
    let run = layout.pages[0].text.iter().find(|run| run.text.ends_with('탭')).unwrap();
    run.bounds.x + run.bounds.width
}

#[test]
fn section_tab_spacing_preserves_user_stops_in_both_formats() {
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    let bytes = include_bytes!("fixtures/section-default-tabs.hwpx");
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        output.start_file(entry.name(), SimpleFileOptions::default().compression_method(entry.compression())).unwrap();
        if entry.name() == "Contents/header.xml" {
            let mut header = String::new();
            entry.read_to_string(&mut header).unwrap();
            let empty = r#"<hh:tabPr id="0" autoTabLeft="0" autoTabRight="0"/>"#;
            let explicit = r#"<hh:tabPr id="0" autoTabLeft="0" autoTabRight="0"><hh:tabItem pos="20000" type="LEFT" leader="NONE"/></hh:tabPr>"#;
            assert_eq!(header.matches(empty).count(), 1);
            output.write_all(header.replace(empty, explicit).as_bytes()).unwrap();
        } else {
            std::io::copy(&mut entry, &mut output).unwrap();
        }
    }
    let mut editor = open();
    let custom = editor.open_document(&output.finish().unwrap().into_inner()).unwrap();
    let source = editor.open_document(bytes).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let plain = editor.open_document(&editor.encode_document(source, format).unwrap()).unwrap();
        let plain_x = tab_run_end_x(&editor.page_layout(plain, 0..2).unwrap());
        let base = editor.open_document(&editor.encode_document(custom, format).unwrap()).unwrap();
        let layout = editor.page_layout(base, 0..2).unwrap();
        assert!(tab_run_end_x(&layout) > plain_x + 20.0, "{format:?}: the fixture must use its custom stop");
        let next = editor.set_section_default_tab_spacing(base, 0, PageLength(6500)).unwrap();
        assert_eq!(editor.page_layout(next, 0..2).unwrap(), layout);
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join(if format == DocumentFormat::Hwp { "user.hwp" } else { "user.hwpx" });
        editor.save_new_file(next, path.clone()).unwrap();
        let reopened = editor.open_file(path).unwrap();
        assert_eq!(editor.section_default_tab_spacing(reopened, 0), Ok(PageLength(6500)));
        assert_eq!(editor.page_layout(reopened, 0..2).unwrap(), layout);
    }
}

#[test]
fn section_tab_spacing_rejects_bookmark_content_without_history_or_byte_changes() {
    let mut editor = open();
    let paragraph = Paragraph { section: 0, index: 0 };
    let blank = editor.create_document().unwrap();
    let body = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "보호된 문단",
    }).unwrap();
    let at = TextPosition { paragraph, byte: "보호".len() };
    let protected = editor.add_body_bookmark(body, at, "보존할 책갈피").unwrap().version;
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let base = editor.open_document(&editor.encode_document(protected, format).unwrap()).unwrap();
        let bytes = editor.encode_document(base, format).unwrap();
        let original = editor.body_bookmarks(base).unwrap();
        assert_eq!(original.len(), 1);
        assert_eq!(editor.set_section_default_tab_spacing(base, 0, PageLength(6500)), Err(DocumentError::Unsupported));
        assert_eq!(editor.body_bookmarks(base).unwrap(), original);
        assert_eq!(editor.encode_document(base, format).unwrap(), bytes);
        assert_eq!(editor.undo(base), Err(DocumentError::HistoryUnavailable));
    }
}

fn verify_hwpx_tabs(bytes: &[u8], expected: &[u32]) -> (usize, Vec<[u8; 32]>) {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut unresolved_count = 0;
    let mut sections = Vec::with_capacity(expected.len());
    for (index, spacing) in expected.iter().enumerate() {
        let mut xml = String::new();
        archive.by_name(&format!("Contents/section{index}.xml")).unwrap().read_to_string(&mut xml).unwrap();
        let section = roxmltree::Document::parse(&xml).unwrap();
        let definition = section.descendants().find(|node| node.has_tag_name("secPr")).unwrap();
        assert_eq!(definition.attribute("tabStopVal").unwrap().parse::<u32>().unwrap(), *spacing);
        assert_eq!(definition.attribute("tabStop").unwrap().parse::<u32>().unwrap(), 2 * spacing);
        assert_eq!(definition.attribute("tabStopUnit"), Some("HWPUNIT"));
        for tab in section.descendants().filter(|node| node.has_tag_name("tab")
            && node.attribute("width") == Some("0") && node.attribute("leader") == Some("0")
            && node.attribute("type") == Some("1"))
        {
            let paragraph = tab.ancestors().find(|node| node.has_tag_name("p")).unwrap();
            assert!(!paragraph.descendants().any(|node| node.has_tag_name("linesegarray")));
            unresolved_count += 1;
        }
        let digest = Sha256::digest(xml.as_bytes());
        eprintln!("HWPX section {index} cache XML sha256 {digest:x}");
        sections.push(digest.into());
    }
    (unresolved_count, sections)
}
