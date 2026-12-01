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
    /// `last`: 지울 빈 구역이 문서의 마지막 구역이다(G064). 캐럿은 앞 구역 끝으로 간다.
    RemoveEmpty { source: jueony_editor_native::view_preferences::VerifiedViewSource, last: bool },
}

/// 캐럿 구역 뒤에 구역이 더 없는지. 없는 구역의 용지 조회만 `InvalidRange`가 되고,
/// 용지를 지원하지 않는 다음 구역은 다른 오류라 마지막으로 보지 않는다.
fn is_last_section(editor: &Jueony, version: DocumentVersion, section: usize) -> bool {
    matches!(editor.section_page_setup(version, section + 1), Err(jueony_editor_native::DocumentError::InvalidRange))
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
        let last = is_last_section(editor, context.version, context.caret.paragraph.section);
        let review = Self { context, action: SectionAction::RemoveEmpty { source, last }, source: None, workspace: None };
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
        matches!(self.action, SectionAction::RemoveEmpty { .. })
    }

    /// 지울 빈 구역이 마지막 구역인지(G064).
    pub(crate) fn removes_final_section(&self) -> bool {
        matches!(self.action, SectionAction::RemoveEmpty { last: true, .. })
    }

    pub(crate) fn bind_workspace(mut self, workspace: crate::window::window_agent_review::RepeatedRowWorkspace) -> Self {
        self.workspace = Some(workspace);
        self
    }

    pub(crate) fn workspace(&self) -> Option<&crate::window::window_agent_review::RepeatedRowWorkspace> {
        self.workspace.as_ref()
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let text = self.structured();
        AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// The removed empty section, or the section boundary removed by merging, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let right = self.context.caret.paragraph.section;
        let (removed, result) = if self.removes_final_section() {
            (format!("{}번째 빈 구역(마지막) · {}쪽", right + 1, self.context.page + 1),
                // 구조 목록의 값은 28자에서 잘리므로 캐럿 이동을 앞쪽에 쓴다.
                "빈 쪽을 지우고 캐럿을 앞 구역 끝으로 옮깁니다.".to_owned())
        } else if self.removes_empty_section() {
            (format!("{}번째 빈 구역 · {}쪽", right + 1, self.context.page + 1),
                "이 구역과 빈 쪽을 삭제하고 앞뒤 구역을 보존합니다.".to_owned())
        } else {
            (format!("{right}구역과 {}구역 사이 경계", right + 1),
                format!("{right}구역에 이어 붙이고 기존 쪽 나누기를 보존합니다."))
        };
        let mut text = ReviewTextBuilder::default();
        text.unit(StructureUnit::delete(StructureKind::Section, &removed, &result)).sides(&removed, &result);
        text.finish()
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
            SectionAction::RemoveEmpty { source, last } => {
                if editor.verified_view_source(live.version).map_err(|_| AgentEditError::SourceChanged)? != *source {
                    return Err(AgentEditError::SourceChanged);
                }
                let metadata = std::fs::metadata(&source.path).map_err(|_| AgentEditError::SourceUnavailable)?;
                // 중간 구역은 다음 구역의 용지를 읽을 수 있어야 하고, 마지막 구역은 확인 때와 같이 마지막이어야 한다.
                let neighbor_ok = if *last {
                    is_last_section(editor, live.version, live.caret.paragraph.section)
                } else {
                    editor.section_page_setup(live.version, live.caret.paragraph.section + 1).is_ok()
                };
                if metadata.permissions().readonly() || !editor.can_remove_empty_section(live.version, live.caret)
                    || !neighbor_ok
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
            SectionAction::RemoveEmpty { .. } => editor.remove_empty_section(live.version, live.caret),
        }.map_err(document_error)
    }
}
