use std::{fmt, io, path::PathBuf, sync::Arc};

use super::Jueony;
use crate::{
    DocumentFormat, DocumentVersion, FileError, SaveReceipt,
    automatic_history::{Registry, restore_event},
    document_history::{HistoryError, VersionId, WorkspaceHistory, authorize_save_path},
    workspaces::{WorkspaceId, WorkspaceMutations, WorkspaceStore, save_owner},
};

#[derive(Debug)]
pub enum RestoreError {
    StaleSelection,
    File(FileError),
    History(HistoryError),
    Policy(io::Error),
    Checkpoint,
}

impl fmt::Display for RestoreError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StaleSelection => output.write_str("문서 또는 선택한 버전이 변경됐습니다. 이력을 다시 열어 주세요."),
            Self::File(FileError::ExternalChange) => output.write_str("원본 파일이 외부에서 변경되어 복원할 수 없습니다."),
            Self::File(FileError::FormatMismatch) => output.write_str("원본과 선택한 버전의 파일 형식이 다릅니다."),
            Self::File(FileError::OutcomeUnknown) => output.write_str("복원 파일을 다시 확인하지 못했습니다. 원본을 다시 열어 확인해 주세요."),
            Self::File(_) => output.write_str("원본 파일을 복원할 수 없습니다."),
            Self::History(error) => fmt::Display::fmt(error, output),
            Self::Policy(_) => output.write_str("업무의 파일 수정 권한을 확인할 수 없습니다."),
            Self::Checkpoint => output.write_str("복원 전 현재 파일의 이력을 기록하지 못했습니다. 복원을 중단했습니다."),
        }
    }
}

pub struct WorkspaceRestoreReview {
    editor: Arc<()>,
    version: DocumentVersion,
    workspace: WorkspaceId,
    workspace_revision: u64,
    profile: PathBuf,
    path: PathBuf,
    stamp: [u8; 32],
    document: String,
    format: DocumentFormat,
    selected: VersionId,
}

pub struct ApprovedWorkspaceRestore(WorkspaceRestoreReview);

pub struct WorkspaceRestoreOutcome {
    /// The receipt identifies the freshly loaded document. The previous handle is retired.
    pub receipt: SaveReceipt,
    /// Name of the new history event, or a failure after the disk write succeeded.
    pub history: io::Result<String>,
}

impl WorkspaceRestoreReview {
    pub fn respond(self, accepted: bool) -> Option<ApprovedWorkspaceRestore> {
        accepted.then_some(ApprovedWorkspaceRestore(self))
    }
}

impl Jueony {
    /// Bind an exact Git version selection to the current editor and verified file.
    pub fn review_workspace_restore(
        &self, version: DocumentVersion, store: &mut WorkspaceStore,
        workspace: WorkspaceId, selected: &VersionId,
    ) -> Result<WorkspaceRestoreReview, RestoreError> {
        let path = self.host.bound_save_path(version).map_err(RestoreError::File)?.to_owned();
        let _parent = authorize_save_path(store, workspace, &path).map_err(RestoreError::History)?;
        if store.state().active_workspace() != Some(workspace) {
            return Err(RestoreError::StaleSelection);
        }
        let stamp = self.host.bound_history_stamp(version).map_err(RestoreError::File)?
            .ok_or(RestoreError::StaleSelection)?;
        let format = self.host.bound_file_format(version).map_err(RestoreError::File)?;
        let document = Registry::open(store, workspace).and_then(|registry| registry.lookup(stamp))
            .map_err(RestoreError::Policy)?.ok_or(RestoreError::StaleSelection)?;
        read_selection(store, workspace, &document, format, selected)?;
        Ok(WorkspaceRestoreReview {
            editor: self.review_identity(), version, workspace, workspace_revision: store.state().revision(),
            profile: store.directory().to_owned(), path, stamp, document, format, selected: selected.clone(),
        })
    }

    /// Replace the bound file with the approved version's original bytes and start a fresh editing session.
    pub fn apply_workspace_restore(
        &mut self, store: &mut WorkspaceStore, approved: ApprovedWorkspaceRestore,
    ) -> Result<WorkspaceRestoreOutcome, RestoreError> {
        self.apply_workspace_restore_with(store, approved, |store, workspace, document, receipt, bytes| {
            let event = restore_event()?;
            WorkspaceHistory::open_existing(store, workspace)
                .and_then(|history| history.ok_or(HistoryError::MissingWorkspace))
                .and_then(|history| history.record_verified(document, &event, receipt, bytes))
                .map_err(|error| io::Error::other(format!("{error:?}")))?;
            Ok(event)
        })
    }

    fn apply_workspace_restore_with(
        &mut self, store: &mut WorkspaceStore, approved: ApprovedWorkspaceRestore,
        record: impl FnOnce(&mut WorkspaceStore, WorkspaceId, &str, &SaveReceipt, &[u8]) -> io::Result<String>,
    ) -> Result<WorkspaceRestoreOutcome, RestoreError> {
        let target = approved.0;
        if !Arc::ptr_eq(&target.editor, &self.review_identity()) || target.profile.as_path() != store.directory() {
            return Err(RestoreError::StaleSelection);
        }
        let path = self.host.bound_save_path(target.version).map_err(RestoreError::File)?;
        if path != target.path.as_path() || self.host.bound_file_format(target.version).map_err(RestoreError::File)? != target.format {
            return Err(RestoreError::StaleSelection);
        }
        let _parent = authorize_save_path(store, target.workspace, path).map_err(RestoreError::History)?;
        if store.state().active_workspace() != Some(target.workspace)
            || store.state().revision() != target.workspace_revision
            || self.host.bound_history_stamp(target.version).map_err(RestoreError::File)? != Some(target.stamp)
        {
            return Err(RestoreError::StaleSelection);
        }
        let registry = Registry::open(store, target.workspace).map_err(RestoreError::Policy)?;
        if registry.lookup(target.stamp).map_err(RestoreError::Policy)?.as_deref() != Some(target.document.as_str()) {
            return Err(RestoreError::StaleSelection);
        }
        let bytes = read_selection(store, target.workspace, &target.document, target.format, &target.selected)?;
        let activation = store.guard_workspace_activation(target.workspace.get(), target.workspace_revision)
            .map_err(|error| match error {
                crate::workspaces::WorkspaceStoreError::StaleState => RestoreError::StaleSelection,
                error => RestoreError::History(HistoryError::Workspace(error)),
            })?;
        let history = WorkspaceHistory::open_existing(store, target.workspace).map_err(RestoreError::History)?
            .ok_or(RestoreError::StaleSelection)?;
        let canonical = target.path.canonicalize().map_err(RestoreError::Policy)?;
        let roots = store.state().workspaces().iter().filter_map(|item| Some((item.id(), item.work_root()?)));
        let (owner, root, relative) = save_owner(&canonical, roots).map_err(RestoreError::Policy)?
            .filter(|(owner, _, _)| *owner == target.workspace).ok_or(RestoreError::StaleSelection)?;
        let policy = WorkspaceMutations::for_workspace(root, store.directory(), owner).map_err(RestoreError::Policy)?;
        let prepared = policy.prepare_edit(relative).map_err(RestoreError::Policy)?;
        let (receipt, stamp) = policy.commit_existing(prepared, || {
            let mut restore = || -> Result<_, RestoreError> {
                let (original_receipt, original) = self.host.verified_bound_history_bytes(target.version)
                    .map_err(RestoreError::File)?;
                // The target and the selected bytes are checked before the checkpoint, so a restore
                // refused before the file is written leaves the history as it was.
                let checked = self.host.prepare_bound_history_restore(target.version, store.directory(), &bytes)
                    .map_err(RestoreError::File)?;
                if original != bytes {
                    let latest = history.versions(&target.document, target.format).map_err(RestoreError::History)?
                        .into_iter().next();
                    let backed_up = if let Some(latest) = latest {
                        history.read_version(&target.document, target.format, &latest.id).map_err(RestoreError::History)?
                            .is_some_and(|saved| saved == original)
                    } else {
                        false
                    };
                    if !backed_up {
                        let event = crate::automatic_history::before_restore_event().map_err(|_| RestoreError::Checkpoint)?;
                        history.record_verified(&target.document, &event, &original_receipt, &original)
                            .map_err(|_| RestoreError::Checkpoint)?;
                    }
                }
                self.host.commit_bound_history_restore(checked).map_err(RestoreError::File)
            };
            Ok(restore())
        }).map_err(RestoreError::Policy)??;
        drop(activation);
        let history = stamp.ok_or_else(|| io::Error::other("missing verified restored file stamp"))
            .and_then(|stamp| registry.bind(stamp, &target.document))
            .and_then(|()| record(store, target.workspace, &target.document, &receipt, &bytes));
        Ok(WorkspaceRestoreOutcome { receipt, history })
    }
}

fn read_selection(
    store: &mut WorkspaceStore, workspace: WorkspaceId, document: &str,
    format: DocumentFormat, selected: &VersionId,
) -> Result<Vec<u8>, RestoreError> {
    let history = WorkspaceHistory::open_existing(store, workspace).map_err(RestoreError::History)?
        .ok_or(RestoreError::StaleSelection)?;
    history.read_version(document, format, selected).map_err(RestoreError::History)?
        .ok_or(RestoreError::StaleSelection)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Paragraph, ReplaceText, TextRange, open, workspaces::{WorkspaceChange, WorkspaceCommand}};

    #[test]
    fn history_failure_after_disk_commit_returns_the_restored_session() {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().join("work");
        std::fs::create_dir(&root).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "복원" }).unwrap() else { panic!() };
        store.set_work_root(workspace, Some(&root)).unwrap();
        let path = root.join("source.hwpx");
        let mut editor = open();
        let old = editor.create_document().unwrap();
        editor.save_document_with_automatic_history(old, Some(path.clone()), &mut store, workspace).unwrap().1.unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let document = editor.workspace_history_document_id(old, &mut store, workspace).unwrap().unwrap();
        let history = WorkspaceHistory::open_existing(&mut store, workspace).unwrap().unwrap();
        let selected = history.versions(&document, DocumentFormat::Hwpx).unwrap().remove(0);
        let paragraph = Paragraph { section: 0, index: 0 };
        let new = editor.replace_text(ReplaceText {
            version: old, range: TextRange { paragraph, bytes: 0..0 }, replacement: "현재",
        }).unwrap();
        editor.save_document_with_automatic_history(new, None, &mut store, workspace).unwrap().1.unwrap();
        let approved = editor.review_workspace_restore(new, &mut store, workspace, &selected.id)
            .unwrap().respond(true).unwrap();

        let outcome = editor.apply_workspace_restore_with(&mut store, approved, |_, _, _, receipt, payload| {
            assert_eq!(std::fs::read(&receipt.path).unwrap(), bytes);
            assert_eq!(payload, bytes);
            Err(io::Error::other("injected history failure"))
        }).unwrap();
        assert_eq!(outcome.history.unwrap_err().to_string(), "injected history failure");
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        assert_eq!(editor.paragraph(outcome.receipt.version, paragraph), Ok(""));
        assert_eq!(editor.workspace_history_document_id(outcome.receipt.version, &mut store, workspace).unwrap(), Some(document));
    }
}
