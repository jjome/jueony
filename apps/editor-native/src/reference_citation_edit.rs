use std::error::Error;

use crate::reference_approval::{SelectedWorkspaceCitation, check_reference_source};
use jueony_editor_native::{
    temporary_references::{ExcelCitation, ExcelReference},
    workspaces::{LinkedDocumentHold, WorkspaceId, WorkspaceStore},
};

pub(crate) enum CitationEditSource {
    Native(SelectedWorkspaceCitation),
    Excel {
        reference: ExcelReference,
        citation: ExcelCitation,
        profile: std::path::PathBuf,
        workspace: WorkspaceId,
        revision: u64,
    },
}

pub(crate) struct CitationEditProof {
    source: CitationEditSource,
    tab: u64,
    generation: u64,
}

impl CitationEditProof {
    pub(crate) fn after_model_confirmation(
        mut source: CitationEditSource, tab: u64, before: u64, after: u64,
    ) -> Result<Self, Box<dyn Error>> {
        let selected_revision = match &source {
            CitationEditSource::Native(source) => source.workspace_revision,
            CitationEditSource::Excel { revision, .. } => *revision,
        };
        if selected_revision != before {
            return Err("인용 승인 중 업무 상태가 바뀌었습니다.".into());
        }
        if let CitationEditSource::Native(source) = &mut source {
            source.workspace_revision = after;
        }
        let proof = Self { source, tab, generation: after };
        drop(proof.hold()?);
        Ok(proof)
    }

    pub(crate) fn matches_tab(&self, tab: Option<u64>) -> bool { tab == Some(self.tab) }

    pub(crate) fn hold(&self) -> Result<(LinkedDocumentHold, std::fs::File), Box<dyn Error>> {
        let (profile, workspace) = match &self.source {
            CitationEditSource::Native(source) => (&source.profile, source.workspace),
            CitationEditSource::Excel { profile, workspace, .. } => (profile, *workspace),
        };
        let mut store = WorkspaceStore::open(profile)?;
        let original = match &self.source {
            CitationEditSource::Native(source) => check_reference_source(&mut store, source)?,
            CitationEditSource::Excel { reference, citation, revision, .. } =>
                reference.hold_for_approved_edit(&mut store, citation, *revision)?,
        };
        let workspace = store.guard_workspace_activation(workspace.get(), self.generation)?;
        Ok((original, workspace))
    }
}

pub(crate) fn valid_replacement(replacement: &str) -> bool {
    !replacement.trim().is_empty() && replacement.chars().count() <= 1024
        && !replacement.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}' | '\u{fffc}'))
}
