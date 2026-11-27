use super::{
    AgentEditError, DocumentError, DocumentFormat, DocumentVersion, EditReceipt, Jueony, TextPosition,
    document_error, open, preflight_document, verify_copy,
};
use super::section_merge::SectionMergeContext;
use jueony_editor_native::{Paragraph, ReplaceText, TextRange, view_preferences::VerifiedViewSource};

struct EmptySectionTrial {
    context: SectionMergeContext,
    source: VerifiedViewSource,
}

impl EmptySectionTrial {
    fn prepare(editor: &Jueony, context: SectionMergeContext) -> Result<Self, AgentEditError> {
        let source = editor.verified_view_source(context.version).map_err(|_| AgentEditError::SourceChanged)?;
        let prepared = Self { context, source };
        prepared.check(editor, context)?;
        preflight_document(editor, context.version, context.format,
            |copy, version| copy.remove_empty_section(version, context.caret).map(|receipt| receipt.version).map_err(document_error),
            |copy, version, path| copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            verify_copy,
        )?;
        prepared.check(editor, context)?;
        Ok(prepared)
    }

    fn check(&self, editor: &Jueony, live: SectionMergeContext) -> Result<(), AgentEditError> {
        if live != self.context {
            return Err(AgentEditError::ChangedContext);
        }
        if editor.verified_view_source(live.version).map_err(|_| AgentEditError::SourceChanged)? != self.source {
            return Err(AgentEditError::SourceChanged);
        }
        if !editor.can_remove_empty_section(live.version, live.caret)
            || editor.caret_rect(live.version, live.caret).map_err(document_error)?.page_index != live.page
        {
            return Err(AgentEditError::ProtectedRange);
        }
        Ok(())
    }

    fn apply(self, editor: &mut Jueony, live: SectionMergeContext) -> Result<EditReceipt, AgentEditError> {
        self.check(editor, live)?;
        editor.remove_empty_section(live.version, live.caret).map_err(document_error)
    }
}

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
        assert!(matches!(EmptySectionTrial::prepare(&editor, wrong), Err(AgentEditError::ProtectedRange)));
        let denied = EmptySectionTrial::prepare(&editor, context).unwrap();
        drop(denied);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        let substituted = folder.path().join(format!("substituted.{ext}"));
        std::fs::write(&substituted, &raw).unwrap();
        let substituted_version = editor.open_file(substituted.clone()).unwrap();
        let substituted_context = SectionMergeContext { version: substituted_version, ..context };
        let stale_file = EmptySectionTrial::prepare(&editor, substituted_context).unwrap();
        let displaced = folder.path().join(format!("displaced.{ext}"));
        std::fs::rename(&substituted, &displaced).unwrap();
        std::fs::copy(&displaced, &substituted).unwrap();
        assert_eq!(stale_file.apply(&mut editor, substituted_context), Err(AgentEditError::SourceChanged));
        assert_eq!(editor.undo(substituted_version), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(&substituted).unwrap(), raw);

        let approval = EmptySectionTrial::prepare(&editor, context).unwrap();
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
