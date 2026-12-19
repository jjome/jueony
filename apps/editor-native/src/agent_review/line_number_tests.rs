use super::*;
use jueony_editor_native::SectionLineNumbers;
use std::sync::Arc;

const RESPONSE: &str = r#"[{"name":"set_section_line_numbers","arguments":{"slot":0}}]"#;

fn accepts_line_number_slot(response: &str) -> bool {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Arguments { slot: u8 }

    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Call<'a> { name: &'a str, arguments: Arguments }

    matches!(serde_json::from_str::<[Call<'_>; 1]>(response),
        Ok([Call { name: "set_section_line_numbers", arguments: Arguments { slot: 0 } }]))
}

// Synthetic internal review. The caller supplies the current section at apply time.
struct PendingLineNumbers {
    editor: Arc<()>,
    version: DocumentVersion,
    section: usize,
    before: SectionLineNumbers,
    after: SectionLineNumbers,
}

struct ApprovedLineNumbers(PendingLineNumbers);

impl PendingLineNumbers {
    fn capture(editor: &Jueony, version: DocumentVersion, section: usize, after: SectionLineNumbers)
        -> Result<Self, AgentEditError>
    {
        Ok(Self {
            editor: editor.review_identity(), version, section, after,
            before: editor.section_line_numbers(version, section).map_err(document_error)?,
        })
    }

    fn review(&self, editor: &Jueony, current: DocumentVersion, section: usize, response: &str)
        -> Option<AgentReviewText>
    {
        if !accepts_line_number_slot(response) || current != self.version || section != self.section
            || !Arc::ptr_eq(&self.editor, &editor.review_identity())
            || editor.section_line_numbers(current, section).ok()? != self.before
        {
            return None;
        }
        Some(self.comparison())
    }

    fn comparison(&self) -> AgentReviewText {
        AgentReviewText {
            before: format!("{}구역 · {:?}", self.section + 1, self.before),
            after: format!("{}구역 · {:?}", self.section + 1, self.after),
            changed: 1,
        }
    }

    fn approve(self) -> ApprovedLineNumbers {
        ApprovedLineNumbers(self)
    }
}

impl ApprovedLineNumbers {
    fn apply(self, editor: &mut Jueony, current: DocumentVersion, section: usize)
        -> Result<DocumentVersion, AgentEditError>
    {
        let Self(target) = self;
        if target.version != current || target.section != section
            || !Arc::ptr_eq(&target.editor, &editor.review_identity())
            || editor.section_line_numbers(current, section).map_err(document_error)? != target.before
        {
            return Err(AgentEditError::ChangedContext);
        }
        preflight_document(editor, current, DocumentFormat::Hwpx,
            |copy, version| copy.set_section_line_numbers(version, section, target.after).map_err(document_error),
            |copy, version, path| copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            |before, version, after, reopened| {
                verify_copy(before, version, after, reopened)?;
                if before.section_line_numbers(version, section) != after.section_line_numbers(reopened, section) {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(())
            },
        )?;
        editor.set_section_line_numbers(current, section, target.after).map_err(document_error)
    }
}

#[test]
fn a043_synthetic_line_number_review_checks_context_and_reopens_copy() {
    exercise_line_number_wire(|_, confirmed| confirmed);
}

pub(super) fn exercise_line_number_wire(confirm: impl Fn(&AgentReviewText, bool) -> bool) {
    exercise_line_number_wire_with(|| {}, confirm);
}

pub(crate) fn exercise_line_number_wire_with(authorize: impl Fn(), confirm: impl Fn(&AgentReviewText, bool) -> bool) {
    use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextPosition, TextRange};
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫째둘째",
    }).unwrap();
    fixture.insert_section_break(TextPosition { paragraph, byte: "첫째".len() }).unwrap();
    let mut legacy = open();
    let hwp = fixture.encode(rhwp_wrap::DocumentFormat::Hwp).unwrap();
    let legacy_version = legacy.open_document(&hwp).unwrap();
    let legacy_bytes = legacy.encode_document(legacy_version, DocumentFormat::Hwp).unwrap();
    // HWP holds line numbers too (12-20); a capture alone changes nothing.
    assert!(PendingLineNumbers::capture(&legacy, legacy_version, 0, SectionLineNumbers::default()).is_ok());
    assert_eq!(legacy.encode_document(legacy_version, DocumentFormat::Hwp).unwrap(), legacy_bytes);
    let original = fixture.encode(rhwp_wrap::DocumentFormat::Hwpx).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("source.hwpx");
    std::fs::write(&source, &original).unwrap();
    let mut editor = open();
    let base = editor.open_file(source.clone()).unwrap();
    let before = editor.section_line_numbers(base, 0).unwrap();
    let neighbor = editor.section_line_numbers(base, 1).unwrap();
    let settings = SectionLineNumbers { enabled: true, start: 7, distance: 450, ..before };
    let capture = |editor: &Jueony| PendingLineNumbers::capture(editor, base, 0, settings).unwrap();
    let pending = capture(&editor);
    for invalid in [
        r#"[]"#,
        r#"[{"name":"set_section_line_numbers","arguments":{"slot":1}}]"#,
        r#"[{"name":"set_section_line_numbers","arguments":{"slot":"0"}}]"#,
        r#"[{"name":"set_section_line_numbers","arguments":{"slot":0,"slot":0}}]"#,
        r#"[{"name":"set_section_line_numbers","arguments":{"slot":0,"section":1,"row":2}}]"#,
        r#"[{"name":"set_section_line_numbers","arguments":{"slot":0,"start":99}}]"#,
        r#"[{"name":"set_section_line_numbers","arguments":{"slot":0},"document":"other.hwpx"}]"#,
        r#"[{"name":"set_section_line_numbers","arguments":{"slot":0}},{"name":"set_section_line_numbers","arguments":{"slot":0}}]"#,
        r#"[{"name":"set_page_hide","arguments":{"slot":0}}]"#,
    ] {
        assert!(pending.review(&editor, base, 0, invalid).is_none(), "{invalid}");
    }
    let comparison = pending.review(&editor, base, 0, RESPONSE).unwrap();
    assert_eq!(comparison.before, format!("1구역 · {before:?}"));
    assert_eq!(comparison.after, format!("1구역 · {settings:?}"));
    assert_eq!(comparison.changed, 1);
    authorize();
    assert!(!confirm(&comparison, false));
    drop(pending);
    let baseline = editor.encode_document(base, DocumentFormat::Hwpx).unwrap();
    assert!(matches!(capture(&editor).approve().apply(&mut editor, base, 1), Err(AgentEditError::ChangedContext)));
    let mut other = open();
    let other_version = other.open_document(&original).unwrap();
    assert!(matches!(capture(&editor).approve().apply(&mut other, other_version, 0), Err(AgentEditError::ChangedContext)));
    let delayed = capture(&editor);
    let stale = capture(&editor).approve();
    let changed = editor.set_section_line_numbers(base, 1, settings).unwrap();
    assert!(delayed.review(&editor, changed, 0, RESPONSE).is_none());
    assert!(matches!(stale.apply(&mut editor, changed, 0), Err(AgentEditError::ChangedContext)));
    let restored = editor.undo(changed).unwrap();
    assert_eq!(editor.encode_document(restored, DocumentFormat::Hwpx).unwrap(), baseline);
    let pending = PendingLineNumbers::capture(&editor, restored, 0, settings).unwrap();
    let comparison = pending.review(&editor, restored, 0, RESPONSE).unwrap();
    authorize();
    assert!(confirm(&comparison, true));
    let edited = pending.approve().apply(&mut editor, restored, 0).unwrap();
    assert_eq!(edited.revision, restored.revision + 1);
    let output = scratch.path().join("reviewed.hwpx");
    editor.save_new_file(edited, output.clone()).unwrap();
    let reopened = other.open_file(output).unwrap();
    assert_eq!(other.section_line_numbers(reopened, 0), Ok(settings));
    assert_eq!(other.section_line_numbers(reopened, 1), Ok(neighbor));
    let hwp = other.encode_document(reopened, DocumentFormat::Hwp).unwrap();
    let hwp = other.open_document(&hwp).unwrap();
    assert_eq!(other.section_line_numbers(hwp, 0), Ok(settings));
    let undone = editor.undo(edited).unwrap();
    assert_eq!(editor.encode_document(undone, DocumentFormat::Hwpx).unwrap(), baseline);
    assert_eq!(std::fs::read(source).unwrap(), original);
}

#[test]
fn g058_agent_line_number_target_queues_changed_fields_and_preflights_both_formats() {
    use crate::review_structure::{StructureKind, StructureOperation};
    use jueony_editor_native::{DocumentError, LineNumberRestart, PageLength};
    use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextPosition, TextRange};
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫째둘째",
    }).unwrap();
    fixture.insert_section_break(TextPosition { paragraph, byte: "첫째".len() }).unwrap();

    // HWP도 줄 번호를 담는다(12-20).
    let mut editor = open();
    let hwp = editor.open_document(&fixture.encode(rhwp_wrap::DocumentFormat::Hwp).unwrap()).unwrap();
    assert_eq!(editor.section_line_numbers(hwp, 0), Ok(SectionLineNumbers::default()));

    let original = fixture.encode(rhwp_wrap::DocumentFormat::Hwpx).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("g058.hwpx");
    std::fs::write(&source, &original).unwrap();
    let base = editor.open_file(source.clone()).unwrap();
    let baseline = editor.encode_document(base, DocumentFormat::Hwpx).unwrap();
    // 다단 구역도 된다(12-20).
    let columns = editor.open_document(&original).unwrap();
    let columns = editor.set_section_columns(columns, 0, 2, PageLength(1200)).unwrap();
    assert!(editor.section_line_numbers(columns, 0).is_ok());

    let before = editor.section_line_numbers(base, 0).unwrap();
    let neighbor = editor.section_line_numbers(base, 1).unwrap();
    for restart in [LineNumberRestart::Page, LineNumberRestart::Section] {
        let settings = SectionLineNumbers { enabled: true, restart, start: 5, interval: 5, distance: 600 };
        let target = LineNumberTarget { owner: Arc::new(()), tab: Some(1), current: (base, 0, before), settings };
        // 구조 목록에는 바뀐 설정 칸마다 구역 단위 하나가 올라간다.
        let units = target.structure_units();
        assert!(!units.is_empty(), "{restart:?}");
        for unit in &units {
            assert!(matches!(unit.kind, StructureKind::Section) && matches!(unit.operation, StructureOperation::Replace));
            assert_eq!(unit.location, "1구역 · 줄 번호");
        }
        assert_eq!(units.iter().any(|unit| unit.after.ends_with("마다 재시작")), restart != before.restart, "{restart:?}");
        assert_eq!(target.comparison().changed, 1);
        // 사본에서만 적용·저장·재열기를 확인한다.
        target.preflight(&editor).unwrap_or_else(|error| panic!("{restart:?}: {error}"));
        assert_eq!(editor.undo(base), Err(DocumentError::HistoryUnavailable), "{restart:?}: the dry run edits a copy");
        assert_eq!(editor.encode_document(base, DocumentFormat::Hwpx).unwrap(), baseline);
    }

    // 승인한 설정은 한 번에 적용되고, 오래된 버전으로는 다시 적용되지 않는다.
    let settings = SectionLineNumbers { enabled: true, restart: LineNumberRestart::Page, start: 5, interval: 5, distance: 600 };
    let edited = editor.set_section_line_numbers(base, 0, settings).unwrap();
    assert_eq!(edited.revision, base.revision + 1);
    assert_eq!(editor.set_section_line_numbers(base, 0, settings), Err(DocumentError::StaleVersion));
    let output = scratch.path().join("g058-saved.hwpx");
    editor.save_new_file(edited, output.clone()).unwrap();
    let mut other = open();
    let reopened = other.open_file(output).unwrap();
    assert_eq!(other.section_line_numbers(reopened, 0), Ok(settings), "page restart reopens");
    assert_eq!(other.section_line_numbers(reopened, 1), Ok(neighbor), "the other section is unchanged");
    let hwp = other.encode_document(reopened, DocumentFormat::Hwp).unwrap();
    let hwp = other.open_document(&hwp).unwrap();
    assert_eq!(other.section_line_numbers(hwp, 0), Ok(settings), "HWP holds them too");
    assert_eq!(other.section_line_numbers(hwp, 1), Ok(neighbor));
    let undone = editor.undo(edited).unwrap();
    assert_eq!(editor.encode_document(undone, DocumentFormat::Hwpx).unwrap(), baseline);
    assert_eq!(std::fs::read(source).unwrap(), original);
}
