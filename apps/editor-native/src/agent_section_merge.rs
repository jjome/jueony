use std::path::PathBuf;

use jueony_editor_native::{
    DocumentFormat, DocumentVersion, EditReceipt, Jueony, SectionMergePreview, TextPosition,
    view_preferences::DocumentContentFingerprint,
};

use super::{AgentEditError, AgentReviewText, agent_split_primary::bound_source, document_error, preflight_document, verify_copy};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct SectionMergeContext {
    pub(crate) tab: u64,
    pub(crate) version: DocumentVersion,
    pub(crate) caret: TextPosition,
    pub(crate) page: u32,
    pub(crate) format: DocumentFormat,
}

pub(crate) struct SectionMergeReview {
    context: SectionMergeContext,
    boundary: SectionMergePreview,
    source: Option<(PathBuf, DocumentContentFingerprint)>,
}

impl SectionMergeReview {
    pub(crate) fn prepare(editor: &Jueony, context: SectionMergeContext) -> Result<Self, AgentEditError> {
        let right = context.caret.paragraph.section;
        let boundary = editor.preview_section_merge(context.version, right).map_err(document_error)?;
        let source = bound_source(editor, context.version)?;
        preflight_document(editor, context.version, context.format,
            |copy, version| copy.merge_section_boundary(version, right).map(|receipt| receipt.version).map_err(document_error),
            |copy, version, path| copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            verify_copy,
        )?;
        Ok(Self { context, boundary, source })
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let right = self.context.caret.paragraph.section;
        AgentReviewText {
            before: format!("{right}구역과 {}구역 사이 경계", right + 1),
            after: format!("{right}구역에 이어 붙이고 기존 쪽 나누기를 보존합니다."),
            changed: 1,
        }
    }

    pub(crate) fn check(&self, editor: &Jueony, live: SectionMergeContext) -> Result<(), AgentEditError> {
        if self.context != live {
            return Err(AgentEditError::ChangedContext);
        }
        if self.source != bound_source(editor, live.version)? {
            return Err(AgentEditError::SourceChanged);
        }
        editor.check_section_merge(&self.boundary, live.version, live.caret.paragraph.section).map_err(document_error)
    }

    pub(crate) fn apply(self, editor: &mut Jueony, live: SectionMergeContext) -> Result<EditReceipt, AgentEditError> {
        self.check(editor, live)?;
        editor.apply_section_merge(self.boundary, live.version, live.caret.paragraph.section).map_err(document_error)
    }
}
