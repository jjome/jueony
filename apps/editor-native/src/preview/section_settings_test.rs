//! 구역 설정 (Ctrl+N,G) through the preview: the caret's section, 문서 전체, a stale capture, one
//! Undo step and both saved formats.

use super::*;
use jueony_editor_native::{SectionPageStart, SectionSettings};

/// Two sections, the first with an unresolved tab.
const FIXTURE: &[u8] = include_bytes!("../../tests/fixtures/section-default-tabs.hwpx");

fn opened(format: DocumentFormat) -> (tempfile::TempDir, Preview) {
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join(match format { DocumentFormat::Hwp => "sections.hwp", DocumentFormat::Hwpx => "sections.hwpx" });
    let mut seed = jueony_editor_native::open();
    let fixture = seed.open_document(FIXTURE).unwrap();
    std::fs::write(&path, seed.encode_document(fixture, format).unwrap()).unwrap();
    let mut preview = Preview::new().unwrap();
    preview.open_file(path).unwrap();
    (scratch, preview)
}

fn edited(base: SectionSettings) -> SectionSettings {
    SectionSettings {
        page_start: SectionPageStart::Number(3),
        picture_start: 2,
        hide_first_header: true,
        hide_empty_lines: true,
        column_spacing: PageLength(1134),
        ..base
    }
}

#[test]
fn section_settings_write_the_caret_section_once_and_survive_both_formats() {
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let (_scratch, mut preview) = opened(format);
        let (version, section, base, tabs) = preview.current_section_settings().unwrap();
        assert_eq!(section, 0);
        assert!(tabs.is_some(), "{format:?}: the fixture's tab spacing is readable");
        let neighbor = preview.editor.section_settings(version, 1).unwrap();
        // Nothing changed: no new version.
        assert_eq!(preview.apply_section_settings((version, section), base, tabs, false), Ok(false));
        assert_eq!(preview.version, version);
        let settings = edited(base);
        assert_eq!(preview.apply_section_settings((version, section), settings, tabs, false), Ok(true), "{format:?}");
        let after = preview.version;
        assert_eq!(after.revision, version.revision + 1, "{format:?}: one edit");
        assert_eq!(preview.editor.section_settings(after, 1), Ok(neighbor), "{format:?}: the other section is untouched");
        // The capture is stale now.
        assert_eq!(preview.apply_section_settings((version, section), base, tabs, false), Err(DocumentError::StaleVersion));
        let bytes = preview.editor.encode_document(after, format).unwrap();
        let mut reader = jueony_editor_native::open();
        let saved = reader.open_document(&bytes).unwrap();
        assert_eq!(reader.section_settings(saved, 0), Ok(settings), "{format:?}");
        assert_eq!(reader.section_settings(saved, 1), Ok(neighbor), "{format:?}");
        // One Undo step brings the old values back.
        let undone = preview.editor.undo(after).unwrap();
        assert_eq!(preview.editor.section_settings(undone, 0), Ok(base), "{format:?}");
    }
}

#[test]
fn section_settings_for_the_whole_document_reach_every_section() {
    let (_scratch, mut preview) = opened(DocumentFormat::Hwpx);
    let (version, section, base, _) = preview.current_section_settings().unwrap();
    let settings = SectionSettings { hide_first_footer: true, table_start: 4, ..base };
    assert_eq!(preview.apply_section_settings((version, section), settings, None, true), Ok(true));
    for index in 0..2 {
        assert_eq!(preview.editor.section_settings(preview.version, index), Ok(settings), "section {index}");
    }
}
