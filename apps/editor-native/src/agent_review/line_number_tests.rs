use super::*;
use jueony_editor_native::SectionLineNumbers;
use std::sync::Arc;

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
    use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextPosition, TextRange};
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫째둘째",
    }).unwrap();
    fixture.insert_section_break(TextPosition { paragraph, byte: "첫째".len() }).unwrap();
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
    let comparison = pending.comparison();
    assert_eq!(comparison.before, format!("1구역 · {before:?}"));
    assert_eq!(comparison.after, format!("1구역 · {settings:?}"));
    assert_eq!(comparison.changed, 1);
    drop(pending);
    let baseline = editor.encode_document(base, DocumentFormat::Hwpx).unwrap();
    assert!(matches!(capture(&editor).approve().apply(&mut editor, base, 1), Err(AgentEditError::ChangedContext)));
    let mut other = open();
    let other_version = other.open_document(&original).unwrap();
    assert!(matches!(capture(&editor).approve().apply(&mut other, other_version, 0), Err(AgentEditError::ChangedContext)));
    let stale = capture(&editor).approve();
    let changed = editor.set_section_line_numbers(base, 1, settings).unwrap();
    assert!(matches!(stale.apply(&mut editor, changed, 0), Err(AgentEditError::ChangedContext)));
    let restored = editor.undo(changed).unwrap();
    assert_eq!(editor.encode_document(restored, DocumentFormat::Hwpx).unwrap(), baseline);
    let edited = PendingLineNumbers::capture(&editor, restored, 0, settings).unwrap()
        .approve().apply(&mut editor, restored, 0).unwrap();
    assert_eq!(edited.revision, restored.revision + 1);
    let output = scratch.path().join("reviewed.hwpx");
    editor.save_new_file(edited, output.clone()).unwrap();
    let reopened = other.open_file(output).unwrap();
    assert_eq!(other.section_line_numbers(reopened, 0), Ok(settings));
    assert_eq!(other.section_line_numbers(reopened, 1), Ok(neighbor));
    let undone = editor.undo(edited).unwrap();
    assert_eq!(editor.encode_document(undone, DocumentFormat::Hwpx).unwrap(), baseline);
    assert_eq!(std::fs::read(source).unwrap(), original);
}
