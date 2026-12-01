use super::{AgentEditError, DocumentError, DocumentFormat, DocumentVersion, TextPosition, open};
use super::section_merge::{SectionMergeContext, SectionMergeReview};
use jueony_editor_native::{Paragraph, ReplaceText, TextRange};

#[test]
fn r04_empty_section_bound_strict_preflight_both_formats() {
    let mut editor = open();
    let first = Paragraph { section: 0, index: 0 };
    let middle = Paragraph { section: 1, index: 0 };
    let caret = TextPosition { paragraph: middle, byte: 0 };
    let blank = editor.create_document().unwrap();
    let seeded = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "앞임뒤",
    }).unwrap();
    let split = editor.insert_section_break(seeded, TextPosition { paragraph: first, byte: "앞".len() }).unwrap();
    let split = editor.insert_section_break(split.version, TextPosition { paragraph: middle, byte: "임".len() }).unwrap();
    let seeded = editor.replace_text(ReplaceText {
        version: split.version, range: TextRange { paragraph: middle, bytes: 0.."임".len() }, replacement: "",
    }).unwrap();
    let folder = tempfile::tempdir().unwrap();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let raw = editor.encode_document(seeded, format).unwrap();
        let path = folder.path().join(format!("source.{ext}"));
        std::fs::write(&path, &raw).unwrap();
        let version = editor.open_file(path.clone()).unwrap();
        let before = editor.page_layout(version, 0..3).unwrap();
        assert_eq!(before.total_pages, 3);
        let context = SectionMergeContext { tab: 7, version, caret, page: 1, format };
        let wrong = SectionMergeContext { caret: TextPosition { paragraph: first, byte: 0 }, page: 0, ..context };
        assert!(matches!(SectionMergeReview::prepare_empty_removal(&editor, wrong), Err(AgentEditError::ProtectedRange)));
        let denied = SectionMergeReview::prepare_empty_removal(&editor, context).unwrap();
        drop(denied);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        let substituted = folder.path().join(format!("substituted.{ext}"));
        std::fs::write(&substituted, &raw).unwrap();
        let substituted_version = editor.open_file(substituted.clone()).unwrap();
        let substituted_context = SectionMergeContext { version: substituted_version, ..context };
        let stale_file = SectionMergeReview::prepare_empty_removal(&editor, substituted_context).unwrap();
        let displaced = folder.path().join(format!("displaced.{ext}"));
        std::fs::rename(&substituted, &displaced).unwrap();
        std::fs::copy(&displaced, &substituted).unwrap();
        assert_eq!(stale_file.apply(&mut editor, substituted_context), Err(AgentEditError::SourceChanged));
        assert_eq!(editor.undo(substituted_version), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(&substituted).unwrap(), raw);

        let approval = SectionMergeReview::prepare_empty_removal(&editor, context).unwrap();
        for changed in [wrong, SectionMergeContext { tab: 8, ..context },
            SectionMergeContext { version: DocumentVersion { revision: version.revision + 1, ..version }, ..context }] {
            assert_eq!(approval.check(&editor, changed), Err(AgentEditError::ChangedContext));
        }
        let edited = approval.apply(&mut editor, context).unwrap();
        assert_eq!(edited.version.revision, version.revision + 1);
        let output = folder.path().join(format!("removed.{ext}"));
        editor.save_new_file(edited.version, output.clone()).unwrap();
        let mut reopened = open();
        let saved = reopened.open_file(output).unwrap();
        let after = reopened.page_layout(saved, 0..2).unwrap();
        assert_eq!(after.total_pages, 2);
        assert_eq!(after.pages[0], before.pages[0]);
        let mut last = before.pages[2].clone();
        last.index = 1;
        assert_eq!(after.pages[1], last);
        let restored = editor.undo(edited.version).unwrap();
        assert_eq!(editor.page_layout(restored, 0..3).unwrap(), before);
        assert_eq!(editor.undo(restored), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(path).unwrap(), raw);
    }
}

/// "앞" | 빈 구역 [| "뒤"]. `middle`이면 빈 구역 뒤에 구역이 하나 더 있다.
fn empty_section_seed(editor: &mut jueony_editor_native::Jueony, middle: bool) -> DocumentVersion {
    let first = Paragraph { section: 0, index: 0 };
    let empty = Paragraph { section: 1, index: 0 };
    let blank = editor.create_document().unwrap();
    let seeded = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: if middle { "앞임뒤" } else { "앞임" },
    }).unwrap();
    let mut split = editor.insert_section_break(seeded, TextPosition { paragraph: first, byte: "앞".len() }).unwrap().version;
    if middle {
        split = editor.insert_section_break(split, TextPosition { paragraph: empty, byte: "임".len() }).unwrap().version;
    }
    editor.replace_text(ReplaceText {
        version: split, range: TextRange { paragraph: empty, bytes: 0.."임".len() }, replacement: "",
    }).unwrap()
}

/// 빈 구역 삭제 검토가 구조 목록에 구역 삭제 한 단위만 올리는지 본다.
fn assert_one_section_unit(review: &SectionMergeReview, location: &str, result: &str) {
    use crate::review_structure::{StructureKind, StructureOperation};
    let units = review.structure_units();
    let [unit] = units.as_slice() else { panic!("expected one structure unit, got {}", units.len()) };
    assert!(matches!(unit.kind, StructureKind::Section) && matches!(unit.operation, StructureOperation::Delete));
    assert_eq!(unit.location, location);
    assert!(unit.before.contains(result), "{}", unit.before);
    let comparison = review.comparison();
    assert_eq!(comparison.changed, 1);
    assert_eq!(comparison.before, location);
}

#[test]
fn a027_agent_middle_empty_section_queues_one_unit_rechecks_and_applies_once_in_both_formats() {
    let mut editor = open();
    let seeded = empty_section_seed(&mut editor, true);
    let caret = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
    let folder = tempfile::tempdir().unwrap();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let raw = editor.encode_document(seeded, format).unwrap();
        let path = folder.path().join(format!("middle.{ext}"));
        std::fs::write(&path, &raw).unwrap();
        let version = editor.open_file(path.clone()).unwrap();
        let before = editor.page_layout(version, 0..3).unwrap();
        let context = SectionMergeContext { tab: 3, version, caret, page: 1, format };

        let review = SectionMergeReview::prepare_empty_removal(&editor, context).unwrap();
        assert!(review.removes_empty_section() && !review.removes_final_section());
        assert_one_section_unit(&review, "2번째 빈 구역 · 2쪽", "앞뒤 구역을 보존");
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{format:?}: the dry run edits a copy");
        assert_eq!(std::fs::read(&path).unwrap(), raw);
        assert_eq!(review.check(&editor, SectionMergeContext { page: 0, ..context }), Err(AgentEditError::ChangedContext));

        let edited = review.apply(&mut editor, context).unwrap();
        assert_eq!(edited.version.revision, version.revision + 1, "{format:?}: one undoable edit");
        assert_eq!(edited.caret, caret, "{format:?}: the caret starts the following section");
        assert!(SectionMergeReview::prepare_empty_removal(&editor, context).is_err(), "{format:?}: the old version is stale");
        assert_eq!(editor.page_layout(edited.version, 0..2).unwrap().total_pages, 2);
        let restored = editor.undo(edited.version).unwrap();
        assert_eq!(editor.page_layout(restored, 0..3).unwrap(), before);
        assert_eq!(editor.undo(restored), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(path).unwrap(), raw);
    }
}

#[test]
fn g064_agent_final_empty_section_queues_one_unit_rechecks_applies_once_and_undoes_in_both_formats() {
    let mut editor = open();
    let seeded = empty_section_seed(&mut editor, false);
    let first = Paragraph { section: 0, index: 0 };
    let caret = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
    let folder = tempfile::tempdir().unwrap();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let raw = editor.encode_document(seeded, format).unwrap();
        let path = folder.path().join(format!("final.{ext}"));
        std::fs::write(&path, &raw).unwrap();
        let version = editor.open_file(path.clone()).unwrap();
        let before = editor.page_layout(version, 0..2).unwrap();
        assert_eq!(before.total_pages, 2, "{format:?}");
        let context = SectionMergeContext { tab: 7, version, caret, page: 1, format };

        // 거절: 빈 구역이 아닌 첫 구역.
        let wrong = SectionMergeContext { caret: TextPosition { paragraph: first, byte: 0 }, page: 0, ..context };
        assert!(matches!(SectionMergeReview::prepare_empty_removal(&editor, wrong), Err(AgentEditError::ProtectedRange)));

        let review = SectionMergeReview::prepare_empty_removal(&editor, context).unwrap();
        assert!(review.removes_empty_section() && review.removes_final_section(), "{format:?}: the last section is accepted");
        assert_one_section_unit(&review, "2번째 빈 구역(마지막) · 2쪽", "앞 구역 끝");
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{format:?}: the dry run edits a copy");
        for changed in [wrong, SectionMergeContext { tab: 8, ..context },
            SectionMergeContext { version: DocumentVersion { revision: version.revision + 1, ..version }, ..context }] {
            assert_eq!(review.check(&editor, changed), Err(AgentEditError::ChangedContext));
        }

        let edited = review.apply(&mut editor, context).unwrap();
        assert_eq!(edited.version.revision, version.revision + 1, "{format:?}: one undoable edit");
        assert_eq!(edited.caret, TextPosition { paragraph: first, byte: "앞".len() }, "{format:?}: the caret ends the previous section");
        assert!(SectionMergeReview::prepare_empty_removal(&editor, context).is_err(), "{format:?}: the old version is stale");
        let output = folder.path().join(format!("final-removed.{ext}"));
        editor.save_new_file(edited.version, output.clone()).unwrap();
        let mut reopened = open();
        let saved = reopened.open_file(output).unwrap();
        let after = reopened.page_layout(saved, 0..1).unwrap();
        assert_eq!(after.total_pages, 1, "{format:?}");
        assert_eq!(after.pages[0], before.pages[0], "{format:?}: the previous section keeps its page");
        let restored = editor.undo(edited.version).unwrap();
        assert_eq!(editor.page_layout(restored, 0..2).unwrap(), before);
        assert_eq!(editor.undo(restored), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(path).unwrap(), raw);
    }
}
