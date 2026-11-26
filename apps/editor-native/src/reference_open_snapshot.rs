use std::{io, path::PathBuf, sync::Arc};

use crate::{
    DocumentVersion, Jueony,
    model_runtime::ModelSelection,
    reference_index::{Citation, ReferenceId, ReferenceIndex, ReferenceMatches},
    reference_transfer::{ApprovedReferenceTransfer, ReferenceTransferData, ReferenceTransferReview},
    view_preferences::DocumentContentFingerprint,
    workspaces::{FolderId, FolderRelativePath, LinkedDocumentHold, LinkedFileIdentity, WorkspaceId, WorkspaceStore},
};

pub struct OpenReferenceSnapshot {
    profile: PathBuf,
    workspace: WorkspaceId,
    revision: u64,
    folder: FolderId,
    relative: FolderRelativePath,
    canonical: PathBuf,
    identity: LinkedFileIdentity,
    fingerprint: DocumentContentFingerprint,
    editor: Arc<()>,
    tab: u64,
    version: DocumentVersion,
    index: ReferenceIndex,
    reference: ReferenceId,
}

/// One explicitly selected hit and the exact opened snapshot that produced it.
pub struct OpenReferenceSelection {
    snapshot: OpenReferenceSnapshot,
    citation: Citation,
}

impl OpenReferenceSnapshot {
    /// The caller must use the active tab and its workspace stamp. A different
    /// path is inapplicable. An invalid matching source must never fall back.
    pub fn capture(
        store: &mut WorkspaceStore, workspace: WorkspaceId, revision: u64, folder: FolderId,
        relative: &FolderRelativePath, tab: u64, editor: &Jueony, version: DocumentVersion,
        opened_path: &std::path::Path,
    ) -> io::Result<Option<Self>> {
        // A nonmatching name cannot be this tab. Skip disk and profile reads
        // when testing other members of the user's explicit selection.
        if opened_path.file_name().zip(relative.as_path().file_name())
            .is_none_or(|(opened, selected)| !opened.eq_ignore_ascii_case(selected))
        {
            return Ok(None);
        }
        let profile = store.directory().to_owned();
        check_scope(store, &profile, workspace, revision)?;
        let root = store.state().linked_folder(workspace, folder).ok_or_else(changed)?;
        let selected_path = root.directory().join(relative.as_path());
        let Some(ext) = relative.as_path().extension() else { return Ok(None) };
        if !ext.eq_ignore_ascii_case("hwp") && !ext.eq_ignore_ascii_case("hwpx") {
            return Ok(None);
        }
        let (bytes, identity, _hold) = store.read_linked_original_held(workspace, folder, relative)
            .map_err(io::Error::other)?;
        let canonical = selected_path.canonicalize()?;
        if opened_path.canonicalize()? != canonical {
            return Ok(None);
        }
        let fingerprint = DocumentContentFingerprint::of(&bytes);
        // view_source checks the file ID and digest recorded when this document
        // was opened, by reading the bound file while the linked handle is held.
        if editor.view_source(version).map_err(|_| changed())? != (canonical.clone(), fingerprint) {
            return Err(changed());
        }
        let label = relative.as_path().file_name().and_then(|name| name.to_str()).ok_or_else(changed)?;
        let mut index = ReferenceIndex::new(workspace).map_err(io::Error::other)?;
        let reference = index.attach(workspace, label.to_owned(), editor, version).map_err(io::Error::other)?;
        check_scope(store, &profile, workspace, revision)?;
        Ok(Some(Self {
            profile, workspace, revision, folder, relative: relative.clone(), canonical,
            identity, fingerprint, editor: editor.review_identity(), tab, version, index, reference,
        }))
    }

    pub fn find(&self, query: &str) -> io::Result<ReferenceMatches> {
        self.index.find(self.workspace, &[self.reference], query).map_err(io::Error::other)
    }

    pub fn original_identity(&self) -> LinkedFileIdentity {
        self.identity
    }

    pub fn relative_path(&self) -> &FolderRelativePath {
        &self.relative
    }

    pub fn preview(&self, citation: &Citation) -> io::Result<&str> {
        self.index.read(self.workspace, citation).map(|(_, excerpt)| excerpt).map_err(io::Error::other)
    }

    pub fn select(self, citation: Citation) -> io::Result<OpenReferenceSelection> {
        self.preview(&citation)?;
        Ok(OpenReferenceSelection { snapshot: self, citation })
    }

    pub fn verify(
        &self, store: &mut WorkspaceStore, tab: u64, editor: &Jueony, version: DocumentVersion,
    ) -> io::Result<LinkedDocumentHold> {
        if tab != self.tab || version != self.version || !Arc::ptr_eq(&self.editor, &editor.review_identity()) {
            return Err(changed());
        }
        check_scope(store, &self.profile, self.workspace, self.revision)?;
        let (bytes, identity, hold) = store.read_linked_original_held(self.workspace, self.folder, &self.relative)
            .map_err(io::Error::other)?;
        if identity != self.identity || DocumentContentFingerprint::of(&bytes) != self.fingerprint
            || editor.view_source(version).map_err(|_| changed())? != (self.canonical.clone(), self.fingerprint)
        {
            return Err(changed());
        }
        check_scope(store, &self.profile, self.workspace, self.revision)?;
        Ok(hold)
    }

}

impl OpenReferenceSelection {
    pub fn review(&self, model: &ModelSelection) -> io::Result<ReferenceTransferReview> {
        ReferenceTransferReview::capture(
            &self.snapshot.index, self.snapshot.workspace, model, std::slice::from_ref(&self.citation),
        ).map_err(io::Error::other)
    }

    pub fn consume_approval<'a>(
        &'a self, approval: ApprovedReferenceTransfer, store: &mut WorkspaceStore,
        tab: u64, editor: &Jueony, version: DocumentVersion, model: &'a ModelSelection,
    ) -> io::Result<ReferenceTransferData<'a>> {
        let _hold = self.snapshot.verify(store, tab, editor, version)?;
        let data = approval.into_data(&self.snapshot.index, Some(self.snapshot.workspace), model)
            .map_err(io::Error::other)?;
        let [approved] = data.entries() else { return Err(changed()) };
        if approved.location != self.citation.location() || approved.bytes != self.citation.bytes() {
            return Err(changed());
        }
        Ok(data)
    }
}

fn check_scope(store: &mut WorkspaceStore, profile: &std::path::Path, workspace: WorkspaceId, revision: u64) -> io::Result<()> {
    if store.directory() != profile {
        return Err(changed());
    }
    store.refresh().map_err(io::Error::other)?;
    if store.state().active_workspace() != Some(workspace) || store.state().revision() != revision {
        return Err(changed());
    }
    Ok(())
}

fn changed() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "선택한 참고 파일, 열린 탭 또는 업무가 바뀌었습니다.")
}
