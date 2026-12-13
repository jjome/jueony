//! 프레젠테이션 설정 through the preview: 문서 전체 and 현재 구역, a stale capture, one Undo step,
//! both saved formats, and the pages the show goes through.

use super::*;
use jueony_editor_native::{Presentation, PresentationAsset, PresentationColor, PresentationFill, PresentationGradation};

/// Two sections, the first with an unresolved tab.
const FIXTURE: &[u8] = include_bytes!("../../tests/fixtures/section-default-tabs.hwpx");

fn opened(format: DocumentFormat) -> (tempfile::TempDir, Preview) {
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join(match format { DocumentFormat::Hwp => "show.hwp", DocumentFormat::Hwpx => "show.hwpx" });
    let mut seed = jueony_editor_native::open();
    let fixture = seed.open_document(FIXTURE).unwrap();
    std::fs::write(&path, seed.encode_document(fixture, format).unwrap()).unwrap();
    let mut preview = Preview::new().unwrap();
    preview.open_file(path).unwrap();
    (scratch, preview)
}

/// What the dialog returns for 왼쪽 블라인드 over a red-to-blue 가로 gradation, 자동 시연 12 seconds.
fn chosen() -> Presentation {
    Presentation {
        effect: 7, invert_text: true, autoshow: true, show_time: 12,
        fill: PresentationFill {
            gradation: Some(PresentationGradation {
                kind: 1, angle: 90, center_x: 50, center_y: 50, step: 255, step_center: 50, colors: vec![[255, 0, 0], [0, 0, 255]], alpha: 0,
            }),
            ..PresentationFill::default()
        },
        ..Presentation::default()
    }
}

#[test]
fn presentation_settings_write_one_undo_step_and_survive_both_formats() {
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let (_scratch, mut preview) = opened(format);
        assert_eq!(preview.presentation_sections(), Ok(vec![None, None]), "{format:?}: no 프레젠테이션 구역 yet");
        let target = preview.presentation_target();
        let version = preview.version;
        let value = chosen();
        // 문서 전체 writes every section.
        assert_eq!(preview.apply_presentation(target, 0..2, false, Some(value.clone()), Vec::new()), Ok(true), "{format:?}");
        let after = preview.version;
        assert_eq!(after.revision, version.revision + 1, "{format:?}: one edit");
        assert_eq!(preview.presentation_sections(), Ok(vec![Some(value.clone()), Some(value.clone())]));
        // The capture is stale now.
        assert_eq!(preview.apply_presentation(target, 0..2, false, Some(value.clone()), Vec::new()), Err(DocumentError::StaleVersion));
        // Writing the same again changes nothing.
        let target = preview.presentation_target();
        assert_eq!(preview.apply_presentation(target, 0..2, false, Some(value.clone()), Vec::new()), Ok(false));
        // 현재 구역 changes only the caret's section.
        let blue = Presentation {
            effect: 19,
            fill: PresentationFill { color: Some(PresentationColor { face: [32, 64, 96], hatch: [0, 0, 0], hatch_style: -1, alpha: 0 }), ..PresentationFill::default() },
            ..Presentation::default()
        };
        assert_eq!(preview.apply_presentation(target, 0..1, false, Some(blue.clone()), Vec::new()), Ok(true));
        let edited = preview.version;
        let bytes = preview.editor.encode_document(edited, format).unwrap();
        let mut reader = jueony_editor_native::open();
        let saved = reader.open_document(&bytes).unwrap();
        assert_eq!(reader.presentation_sections(saved), Ok(vec![Some(blue), Some(value.clone())]), "{format:?}");
        // One Undo step brings the 문서 전체 values back.
        let undone = preview.editor.undo(edited).unwrap();
        assert_eq!(preview.editor.presentation_sections(undone), Ok(vec![Some(value.clone()), Some(value)]), "{format:?}");
    }
}

#[test]
fn a_new_sound_is_kept_in_the_document_with_the_settings() {
    let mut wav = b"RIFF\x28\x00\x00\x00WAVEfmt \x10\x00\x00\x00\x01\x00\x01\x00\x40\x1f\x00\x00\x40\x1f\x00\x00\x01\x00\x08\x00data\x04\x00\x00\x00".to_vec();
    wav.extend_from_slice(&[128, 160, 128, 96]);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let (_scratch, mut preview) = opened(format);
        let target = preview.presentation_target();
        let assets = vec![PresentationAsset::Sound(wav.clone())];
        assert_eq!(preview.apply_presentation(target, 0..2, false, Some(Presentation::default()), assets), Ok(true), "{format:?}");
        let stored = preview.presentation_sections().unwrap()[0].clone().unwrap();
        assert_ne!(stored.sound, 0, "{format:?}");
        assert_eq!(preview.presentation_asset(stored.sound), Some(wav.clone()), "{format:?}");
    }
}

#[test]
fn presentation_range_adds_and_removes_sections_in_one_undo_step() {
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let (_scratch, mut preview) = opened(format);
        let target = preview.presentation_target();
        preview.apply_presentation(target, 0..1, false, Some(chosen()), Vec::new()).unwrap();
        // 12-13 Hangul: 일부분 with only the second section keeps nothing of the first and gives the
        // second Hangul's first settings.
        let version = preview.version;
        assert_eq!(preview.apply_presentation_range(version, vec![false, true]), Ok(true), "{format:?}");
        let added = super::presentation_settings::range_added();
        assert_eq!(preview.presentation_sections(), Ok(vec![None, Some(added.clone())]), "{format:?}");
        assert_eq!(added.show_time, 0);
        assert_eq!(preview.version.revision, version.revision + 1, "{format:?}: one edit");
        // 문서 전체 leaves the second section's settings as they are and adds the first.
        let version = preview.version;
        assert_eq!(preview.apply_presentation_range(version, vec![true, true]), Ok(true));
        assert_eq!(preview.presentation_sections(), Ok(vec![Some(added.clone()), Some(added.clone())]));
        assert_eq!(preview.apply_presentation_range(preview.version, vec![true, true]), Ok(false), "nothing to change");
        assert_eq!(preview.apply_presentation_range(version, vec![true, false]), Err(DocumentError::StaleVersion));
        // The saved file keeps the range.
        let bytes = preview.editor.encode_document(preview.version, format).unwrap();
        let mut reader = jueony_editor_native::open();
        let saved = reader.open_document(&bytes).unwrap();
        assert_eq!(reader.presentation_sections(saved), Ok(vec![Some(added.clone()), Some(added)]), "{format:?}");
        // One Undo step brings back the 일부분 range.
        let undone = preview.editor.undo(preview.version).unwrap();
        assert_eq!(preview.editor.presentation_sections(undone).unwrap()[0], None, "{format:?}");
    }
}

#[test]
fn the_show_goes_through_the_pages_of_presentation_sections() {
    let (_scratch, mut preview) = opened(DocumentFormat::Hwpx);
    let count = preview.page_count().unwrap();
    let sections = preview.page_sections(count);
    assert_eq!(sections.first(), Some(&0));
    assert_eq!(sections.last(), Some(&1), "the last page is in the second section");
    let target = preview.presentation_target();
    preview.apply_presentation(target, 1..2, false, Some(chosen()), Vec::new()).unwrap();
    let stored = preview.presentation_sections().unwrap();
    let (pages, start) = crate::presentation::plan(&sections, |section| stored.get(section).is_some_and(Option::is_some), 0).unwrap();
    assert!(pages.iter().all(|page| page.section == 1), "only the 프레젠테이션 구역 is shown");
    assert_eq!(start, 0, "from section 0 the show starts at the next 프레젠테이션 구역");
}
