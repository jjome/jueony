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
    action: SectionAction,
    source: Option<(PathBuf, DocumentContentFingerprint)>,
    workspace: Option<crate::window::window_agent_review::RepeatedRowWorkspace>,
}

enum SectionAction {
    Merge(SectionMergePreview),
    RemoveEmpty(jueony_editor_native::view_preferences::VerifiedViewSource),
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
        Ok(Self { context, action: SectionAction::Merge(boundary), source, workspace: None })
    }

    pub(crate) fn prepare_empty_removal(editor: &Jueony, context: SectionMergeContext) -> Result<Self, AgentEditError> {
        let source = editor.verified_view_source(context.version).map_err(|_| AgentEditError::SourceChanged)?;
        let review = Self { context, action: SectionAction::RemoveEmpty(source), source: None, workspace: None };
        review.check(editor, context)?;
        preflight_document(editor, context.version, context.format,
            |copy, version| copy.remove_empty_section(version, context.caret).map(|receipt| receipt.version).map_err(document_error),
            |copy, version, path| copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            verify_copy,
        )?;
        review.check(editor, context)?;
        Ok(review)
    }

    pub(crate) fn removes_empty_section(&self) -> bool {
        matches!(self.action, SectionAction::RemoveEmpty(_))
    }

    pub(crate) fn bind_workspace(mut self, workspace: crate::window::window_agent_review::RepeatedRowWorkspace) -> Self {
        self.workspace = Some(workspace);
        self
    }

    pub(crate) fn workspace(&self) -> Option<&crate::window::window_agent_review::RepeatedRowWorkspace> {
        self.workspace.as_ref()
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let right = self.context.caret.paragraph.section;
        if self.removes_empty_section() {
            return AgentReviewText {
                before: format!("{}번째 빈 구역 · {}쪽", right + 1, self.context.page + 1),
                after: "이 구역과 빈 쪽을 삭제하고 앞뒤 구역을 보존합니다.".into(),
                changed: 1,
            };
        }
        AgentReviewText {
            before: format!("{right}구역과 {}구역 사이 경계", right + 1),
            after: format!("{right}구역에 이어 붙이고 기존 쪽 나누기를 보존합니다."),
            changed: 1,
        }
    }

    /// The removed empty section, or the section boundary removed by merging, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        use crate::review_structure::{StructureKind, StructureUnit};
        let right = self.context.caret.paragraph.section;
        vec![if self.removes_empty_section() {
            StructureUnit::delete(StructureKind::Section,
                &format!("{}번째 빈 구역 · {}쪽", right + 1, self.context.page + 1), "빈 구역과 빈 쪽")
        } else {
            StructureUnit::delete(StructureKind::Section,
                &format!("{right}구역과 {}구역 사이 경계", right + 1), "구역 경계 · 쪽 나누기 보존")
        }]
    }

    pub(crate) fn check(&self, editor: &Jueony, live: SectionMergeContext) -> Result<(), AgentEditError> {
        if self.context != live {
            return Err(AgentEditError::ChangedContext);
        }
        match &self.action {
            SectionAction::Merge(boundary) => {
                if self.source != bound_source(editor, live.version)? {
                    return Err(AgentEditError::SourceChanged);
                }
                editor.check_section_merge(boundary, live.version, live.caret.paragraph.section).map_err(document_error)
            }
            SectionAction::RemoveEmpty(source) => {
                if editor.verified_view_source(live.version).map_err(|_| AgentEditError::SourceChanged)? != *source {
                    return Err(AgentEditError::SourceChanged);
                }
                let metadata = std::fs::metadata(&source.path).map_err(|_| AgentEditError::SourceUnavailable)?;
                if metadata.permissions().readonly() || !editor.can_remove_empty_section(live.version, live.caret)
                    || editor.section_page_setup(live.version, live.caret.paragraph.section + 1).is_err()
                    || editor.caret_rect(live.version, live.caret).map_err(document_error)?.page_index != live.page
                {
                    return Err(AgentEditError::ProtectedRange);
                }
                Ok(())
            }
        }
    }

    pub(crate) fn apply(self, editor: &mut Jueony, live: SectionMergeContext) -> Result<EditReceipt, AgentEditError> {
        self.check(editor, live)?;
        match self.action {
            SectionAction::Merge(boundary) => editor.apply_section_merge(boundary, live.version, live.caret.paragraph.section),
            SectionAction::RemoveEmpty(_) => editor.remove_empty_section(live.version, live.caret),
        }.map_err(document_error)
    }
}
