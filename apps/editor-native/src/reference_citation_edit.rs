use std::error::Error;

use crate::agent_review::{AgentReviewText, AgentToolCall, REPLACE_BODY_TOOL, WindowAgentReview};
use crate::document_tabs::DocumentTabId;
use crate::reference_approval::{SelectedWorkspaceCitation, check_reference_source, review_native};
use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentPage, DocumentVersion, EditReceipt, Jueony, PageLayout, TextRange,
    model_runtime::{ModelReferenceData, ModelSelection},
    reference_transfer::{ApprovedReferenceTransfer, ReferenceTransferReview},
    workspaces::{LinkedDocumentHold, WorkspaceStore},
};

pub(crate) struct NativeCitationProof {
    source: SelectedWorkspaceCitation,
    tab: u64,
}

impl NativeCitationProof {
    pub(crate) fn after_model_confirmation(
        mut source: SelectedWorkspaceCitation, tab: u64, before: u64, after: u64,
    ) -> Result<Self, Box<dyn Error>> {
        if source.workspace_revision != before {
            return Err("인용 승인 중 업무 상태가 바뀌었습니다.".into());
        }
        source.workspace_revision = after;
        let proof = Self { source, tab };
        drop(proof.hold()?);
        Ok(proof)
    }

    pub(crate) fn matches_tab(&self, tab: Option<u64>) -> bool { tab == Some(self.tab) }

    pub(crate) fn hold(&self) -> Result<(LinkedDocumentHold, std::fs::File), Box<dyn Error>> {
        let mut store = WorkspaceStore::open(&self.source.profile)?;
        let original = check_reference_source(&mut store, &self.source)?;
        let workspace = store.guard_workspace_activation(self.source.workspace.get(), self.source.workspace_revision)?;
        Ok((original, workspace))
    }
}

pub(crate) fn valid_replacement(replacement: &str) -> bool {
    !replacement.trim().is_empty() && replacement.chars().count() <= 1024
        && !replacement.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}' | '\u{fffc}'))
}

/// Selected-body replacement requested explicitly by the user. The reference
/// data sent to the model is separate from this local, one-use edit state.
pub(crate) struct CitationBodyEdit {
    source: SelectedWorkspaceCitation,
    tab: DocumentTabId,
    review: WindowAgentReview,
}

pub(crate) struct ProposedCitationBodyEdit(CitationBodyEdit);
pub(crate) struct ApprovedCitationBodyEdit(CitationBodyEdit);

impl CitationBodyEdit {
    pub(crate) fn approve_transfer<E: Error + 'static>(
        store: &mut WorkspaceStore, source: SelectedWorkspaceCitation, model: &ModelSelection,
        editor: &Jueony, tab: DocumentTabId, version: DocumentVersion, range: TextRange,
        confirm: impl FnOnce(ReferenceTransferReview) -> Result<Option<ApprovedReferenceTransfer>, E>,
    ) -> Result<Option<(Self, ModelReferenceData)>, Box<dyn Error>> {
        let review = WindowAgentReview::capture(editor, version, range, None).map_err(|error| error.to_string())?;
        let Some(data) = review_native(store, &source, model, confirm)? else { return Ok(None) };
        Ok(Some((Self { source, tab, review }, data)))
    }

    /// Interpret the answer as replacement text for the local slot only.
    pub(crate) fn receive(
        mut self, store: &mut WorkspaceStore, replacement: String,
    ) -> Result<(ProposedCitationBodyEdit, AgentReviewText), Box<dyn Error>> {
        let _held = check_reference_source(store, &self.source)?;
        if !valid_replacement(&replacement) {
            return Err("한 문단의 일반 본문만 바꿀 수 있습니다.".into());
        }
        let comparison = self.review.receive(vec![AgentToolCall {
            id: "citation-body".into(), name: REPLACE_BODY_TOOL.into(), slot: 0, replacement,
        }]).map_err(|error| error.to_string())?;
        if comparison.changed == 0 { return Err("변경 전과 변경 후가 같습니다.".into()); }
        Ok((ProposedCitationBodyEdit(self), comparison))
    }
}

impl ProposedCitationBodyEdit {
    pub(crate) fn respond(mut self, accepted: bool) -> Result<Option<ApprovedCitationBodyEdit>, Box<dyn Error>> {
        if !accepted { return Ok(None); }
        self.0.review.confirm().map_err(|error| error.to_string())?;
        Ok(Some(ApprovedCitationBodyEdit(self.0)))
    }
}

impl ApprovedCitationBodyEdit {
    pub(crate) fn apply(
        self, store: &mut WorkspaceStore, editor: &mut Jueony, tab: DocumentTabId,
        version: DocumentVersion, range: Option<TextRange>, format: DocumentFormat, page: u32,
        validate: impl Fn(PageLayout, u32) -> Result<DocumentPage, DocumentError>,
    ) -> Result<(EditReceipt, Option<DocumentPage>), Box<dyn Error>> {
        let CitationBodyEdit { source, tab: captured, review } = self.0;
        if tab != captured || version != review.version() || !review.matches_selection(editor, range.as_ref()) {
            return Err("검토한 문서 탭, 버전 또는 선택이 변경되었습니다.".into());
        }
        let _original = check_reference_source(store, &source)?;
        let _workspace = store.guard_workspace_activation(source.workspace.get(), source.workspace_revision)?;
        Ok(review.apply(editor, version, range, format, page, validate).map_err(|error| error.to_string())?)
    }
}
