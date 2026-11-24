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
        let base = editor.open_document(&original_bytes).unwrap();
        let base_bytes = editor.encode_document(base, format).unwrap();
        let old_spacing = editor.section_default_tab_spacing(base, 0).unwrap();
        let next_spacing = editor.section_default_tab_spacing(base, 1).unwrap();
        let original_layout = editor.page_layout(base, 0..2).unwrap();
        let original_caret = editor.caret_rect(base, at).unwrap();
        let spacing = PageLength(6500);
        assert_eq!(editor.set_section_default_tab_spacing(base, 0, old_spacing), Ok(base));
        assert_eq!(editor.set_section_default_tab_spacing(base, 2, spacing), Err(DocumentError::InvalidRange));
        assert_eq!(editor.set_section_default_tab_spacing(base, 0, PageLength(0)), Err(DocumentError::InvalidPageGeometry));
        assert_eq!(editor.encode_document(base, format).unwrap(), base_bytes);
        assert_eq!(editor.undo(base), Err(DocumentError::HistoryUnavailable));

        let edited = editor.set_section_default_tab_spacing(base, 0, spacing).unwrap();
        assert_eq!(edited.revision, base.revision + 1);
        assert_eq!(editor.set_section_default_tab_spacing(base, 0, old_spacing), Err(DocumentError::StaleVersion));
        assert_eq!(editor.section_default_tab_spacing(base, 0), Err(DocumentError::StaleVersion));
        let edited_caret = editor.caret_rect(edited, at).unwrap();
        assert_eq!(edited_caret.page_index, original_caret.page_index);
        assert!(edited_caret.x > original_caret.x + 20.0, "{format:?}");
        assert_eq!(editor.page_layout(edited, 1..2).unwrap().pages[0], original_layout.pages[1]);
        let edited_bytes = editor.encode_document(edited, format).unwrap();

        let undone = editor.undo(edited).unwrap();
        assert_eq!(undone.revision, edited.revision + 1);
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
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join(if format == DocumentFormat::Hwp { "tabs.hwp" } else { "tabs.hwpx" });
        editor.save_new_file(reopened, path.clone()).unwrap();
        let written = fs::read(&path).unwrap();
        if format == DocumentFormat::Hwpx {
            assert!(verify_hwpx_tabs(&written, &[6500, next_spacing.0 as u32]).0 > 0);
        }
        let disk = editor.open_file(path).unwrap();
        assert_eq!(editor.caret_rect(disk, at).unwrap(), edited_caret);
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
