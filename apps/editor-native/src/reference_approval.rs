use std::error::Error;

use jueony_editor_native::{
    model_runtime::{ModelReferenceData, ModelSelection},
    reference_index::{Citation, ReferenceIndex},
    reference_transfer::{ApprovedReferenceTransfer, ReferenceTransferReview},
    temporary_references::{
        ApprovedTemporaryReferences, ExcelCitation, ExcelReference, MixedReferenceCitation,
        TemporaryReferenceReview, TemporaryReferences, WordCitation, WordReference,
    },
    workspaces::{FolderId, FolderRelativePath, LinkedDocumentHold, LinkedFileId, LinkedFileIdentity, WorkspaceId, WorkspaceStore},
};
use sha2::{Digest, Sha256};

pub(crate) struct SelectedWorkspaceCitation {
    pub(crate) profile: std::path::PathBuf,
    pub(crate) workspace: WorkspaceId,
    pub(crate) workspace_revision: u64,
    pub(crate) origin: WorkspaceCitationOrigin,
    pub(crate) source_sha256: [u8; 32],
    pub(crate) source_identity: LinkedFileIdentity,
    pub(crate) index: ReferenceIndex,
    pub(crate) citation: Citation,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum WorkspaceCitationOrigin {
    Folder(FolderId, FolderRelativePath),
    File(LinkedFileId),
}

pub(crate) enum SelectedReference {
    Native(SelectedWorkspaceCitation),
    OpenTab(jueony_editor_native::reference_open_snapshot::OpenReferenceSelection),
    OpenPair {
        pair: jueony_editor_native::reference_open_snapshot::OpenReferencePair,
        selection: OpenPairCitation,
        companion: Option<OpenPairDisk>,
    },
    ClosedWithOpenTab {
        source: SelectedWorkspaceCitation,
        opened: jueony_editor_native::reference_open_snapshot::OpenReferenceSnapshot,
    },
    Temporary { references: TemporaryReferences, citation: Citation, revision: u64 },
    Pdf { references: TemporaryReferences, citation: MixedReferenceCitation },
    Excel { reference: ExcelReference, citation: ExcelCitation },
    Word { reference: WordReference, citation: WordCitation },
}

pub(crate) enum OpenPairCitation {
    Live(Citation),
    Disk(SelectedWorkspaceCitation),
}

/// Lives only on the UI side of one approved request. Model text can never construct this binding.
pub(crate) struct ResponseSource {
    pub(crate) source: Box<SelectedReference>,
    pub(crate) labels: Vec<String>,
    pub(crate) profile: std::path::PathBuf,
    pub(crate) workspace: Option<WorkspaceId>,
    pub(crate) revision: u64,
}

impl ResponseSource {
    pub(crate) fn can_navigate(&self) -> bool {
        matches!(self.source.as_ref(), SelectedReference::Native(_) | SelectedReference::OpenTab(_)
            | SelectedReference::ClosedWithOpenTab { .. } | SelectedReference::OpenPair { .. })
    }

    pub(crate) fn new(store: &WorkspaceStore, source: SelectedReference, data: &ModelReferenceData) -> Self {
        Self { source: Box::new(source), labels: data.approved_locations(), profile: store.directory().to_owned(),
            workspace: store.state().active_workspace(), revision: store.state().revision() }
    }

    pub(crate) fn after_model_confirmation(&mut self, before: u64, after: u64) -> Result<(), Box<dyn Error>> {
        if self.revision != before { return Err("참고 자료를 승인한 뒤 업무 상태가 바뀌었습니다.".into()); }
        if before == after { return Ok(()); }
        let rebind = |revision: &mut u64| -> Result<(), Box<dyn Error>> {
            if *revision != before { return Err("참고 자료의 승인 시점이 다릅니다.".into()); }
            *revision = after;
            Ok(())
        };
        match self.source.as_mut() {
            SelectedReference::Native(source) => rebind(&mut source.workspace_revision)?,
            SelectedReference::OpenTab(tab) => tab.after_model_confirmation(before, after)?,
            SelectedReference::ClosedWithOpenTab { source, opened } => {
                rebind(&mut source.workspace_revision)?;
                opened.after_model_confirmation(before, after)?;
            }
            SelectedReference::OpenPair { pair, selection, companion } => {
                pair.after_model_confirmation(before, after)?;
                if let OpenPairCitation::Disk(source) = selection { rebind(&mut source.workspace_revision)?; }
                if let Some(disk) = companion { rebind(&mut disk.revision)?; }
            }
            SelectedReference::Temporary { revision, .. } => rebind(revision)?,
            SelectedReference::Word { .. } | SelectedReference::Excel { .. } | SelectedReference::Pdf { .. } => {}
        }
        self.revision = after;
        Ok(())
    }
}

pub(crate) struct OpenPairDisk {
    pub(crate) profile: std::path::PathBuf,
    pub(crate) workspace: WorkspaceId,
    pub(crate) revision: u64,
    pub(crate) folder: FolderId,
    pub(crate) path: FolderRelativePath,
    pub(crate) identity: LinkedFileIdentity,
    pub(crate) digest: [u8; 32],
}

impl OpenPairDisk {
    pub(crate) fn verify(&self, store: &mut WorkspaceStore) -> std::io::Result<LinkedDocumentHold> {
        let check_scope = |store: &mut WorkspaceStore| {
            store.refresh().map_err(std::io::Error::other)?;
            if store.directory() != self.profile.as_path() || store.state().active_workspace() != Some(self.workspace)
                || store.state().revision() != self.revision
            {
                return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "참고 자료를 선택한 업무가 바뀌었습니다."));
            }
            Ok(())
        };
        check_scope(store)?;
        let (bytes, identity, hold) = store.read_linked_original_held(self.workspace, self.folder, &self.path)
            .map_err(std::io::Error::other)?;
        check_scope(store)?;
        if identity != self.identity || <[u8; 32]>::from(Sha256::digest(bytes)) != self.digest {
            return Err(std::io::Error::other("저장 참고 문서가 바뀌었습니다. 다시 검색하세요."));
        }
        Ok(hold)
    }
}

pub(crate) fn review_native<E: Error + 'static>(
    store: &mut WorkspaceStore, source: &SelectedWorkspaceCitation, model: &ModelSelection,
    confirm: impl FnOnce(ReferenceTransferReview) -> Result<Option<ApprovedReferenceTransfer>, E>,
) -> Result<Option<ModelReferenceData>, Box<dyn Error>> {
    drop(check_reference_source(store, source)?);
    let review = ReferenceTransferReview::capture(
        &source.index, source.workspace, model, std::slice::from_ref(&source.citation),
    )?;
    let Some(approved) = confirm(review)? else { return Ok(None) };
    let _verified_original = check_reference_source(store, source)?;
    let data = approved.into_data(&source.index, store.state().active_workspace(), model)?;
    Ok(Some(ModelReferenceData::from_approved(data)))
}

pub(crate) fn review_temporary<E: Error + 'static>(
    store: &mut WorkspaceStore, model: &ModelSelection, references: &TemporaryReferences,
    citation: &Citation, revision: u64,
    confirm: impl FnOnce(TemporaryReferenceReview) -> Result<Option<ApprovedTemporaryReferences>, E>,
) -> Result<Option<ModelReferenceData>, Box<dyn Error>> {
    store.refresh()?;
    if store.state().revision() != revision {
        return Err("참고 파일을 선택한 뒤 업무 상태가 바뀌었습니다. 다시 선택하세요.".into());
    }
    let review = references.capture_review(store, model, std::slice::from_ref(citation))?;
    let Some(approved) = confirm(review)? else { return Ok(None) };
    store.refresh()?;
    if store.state().revision() != revision {
        return Err("검토하는 동안 업무 상태가 바뀌었습니다. 다시 선택하세요.".into());
    }
    let data = references.consume_approval(store, model, approved)?;
    Ok(Some(ModelReferenceData::from_approved(data)))
}

pub(crate) fn check_reference_source(
    store: &mut WorkspaceStore, source: &SelectedWorkspaceCitation,
) -> Result<LinkedDocumentHold, Box<dyn Error>> {
    read_reference_source(store, source).map(|(_, hold)| hold)
}

pub(crate) fn read_reference_source(
    store: &mut WorkspaceStore, source: &SelectedWorkspaceCitation,
) -> Result<(Vec<u8>, LinkedDocumentHold), Box<dyn Error>> {
    check_reference_scope(store, source)?;
    let (bytes, identity, hold) = match &source.origin {
        WorkspaceCitationOrigin::Folder(folder, path) => store.read_linked_original_held(source.workspace, *folder, path)?,
        WorkspaceCitationOrigin::File(id) => store.read_reference_file_held(source.workspace, *id)?,
    };
    check_reference_scope(store, source)?;
    let digest: [u8; 32] = Sha256::digest(&bytes).into();
    if digest != source.source_sha256 || identity != source.source_identity {
        return Err("검토하는 동안 참고 문서가 바뀌었습니다. 인용문을 다시 선택하세요.".into());
    }
    Ok((bytes, hold))
}

fn check_reference_scope(store: &mut WorkspaceStore, source: &SelectedWorkspaceCitation) -> Result<(), Box<dyn Error>> {
    if store.directory() != source.profile {
        return Err("참고 자료를 선택한 프로필이 바뀌었습니다. 다시 선택하세요.".into());
    }
    store.refresh()?;
    let state = store.state();
    if state.active_workspace() != Some(source.workspace) || state.revision() != source.workspace_revision {
        return Err("참고 자료를 선택한 뒤 업무 상태가 바뀌었습니다. 다시 선택하세요.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dirty_pair_disk_companion_rejects_replacement_and_changed_workspace() {
        use jueony_editor_native::workspaces::{WorkspaceChange, WorkspaceCommand};

        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().join("linked");
        std::fs::create_dir(&root).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap()
        else { panic!("expected a workspace") };
        let WorkspaceChange::WorkspaceCreated(other) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap()
        else { panic!("expected another workspace") };
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        let folder = store.attach_folder(workspace, &root).unwrap();
        let path = FolderRelativePath::parse(std::path::Path::new("saved.hwpx")).unwrap();
        let file = root.join(path.as_path());
        let bytes = b"synthetic linked file bytes";
        std::fs::write(&file, bytes).unwrap();
        let (_, identity) = store.read_linked_original_snapshot(workspace, folder, &path).unwrap();
        let proof = OpenPairDisk {
            profile: store.directory().to_owned(), workspace, revision: store.state().revision(),
            folder, path, identity, digest: Sha256::digest(bytes).into(),
        };
        drop(proof.verify(&mut store).unwrap());
        let parked = root.join("original.hwpx");
        std::fs::rename(&file, &parked).unwrap();
        std::fs::write(&file, bytes).unwrap();
        assert!(proof.verify(&mut store).is_err());
        std::fs::remove_file(&file).unwrap();
        std::fs::rename(parked, &file).unwrap();
        let mut competing = WorkspaceStore::open(scratch.path()).unwrap();
        competing.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
        assert!(matches!(proof.verify(&mut store), Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied));
        assert_eq!(std::fs::read(file).unwrap(), bytes);
    }

    #[test]
    fn approved_workspace_source_is_rechecked_for_external_changes() {
        use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange, open};
        use jueony_editor_native::reference_index::ReferenceIndex;
        use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand};

        let scratch = tempfile::tempdir().unwrap();
        let profile = scratch.path().join("profile");
        let root = scratch.path().join("linked");
        std::fs::create_dir(&profile).unwrap();
        std::fs::create_dir(&root).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(WorkspaceCommand::CreateWorkspace { name: "품질 검증" }).unwrap() else {
            panic!("create workspace");
        };
        let folder = store.attach_folder(workspace, &root).unwrap();
        let name = "공식 자료 📝.HWPX";
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version: blank,
            range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: "확인할 근거 일부만",
        }).unwrap();
        let bytes = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
        std::fs::write(root.join(name), &bytes).unwrap();
        let mut index = ReferenceIndex::new(workspace).unwrap();
        let document = index.attach(workspace, name.into(), &editor, version).unwrap();
        let citation = index.find(workspace, &[document], "근거").unwrap().citations.pop().unwrap();
        let relative_path = FolderRelativePath::parse(std::path::Path::new(name)).unwrap();
        let (_, source_identity) = store.read_linked_original_snapshot(workspace, folder, &relative_path).unwrap();
        let source = SelectedWorkspaceCitation {
            profile: store.directory().to_owned(), workspace, workspace_revision: store.state().revision(),
            origin: WorkspaceCitationOrigin::Folder(folder, relative_path),
            source_sha256: Sha256::digest(&bytes).into(), source_identity, index, citation,
        };
        let model = ModelSelection::openai("synthetic-reference".into()).unwrap();
        let cancelled = review_native::<std::io::Error>(&mut store, &source, &model, |_| Ok(None)).unwrap();
        assert!(cancelled.is_none());
        let accepted = review_native::<std::io::Error>(&mut store, &source, &model, |review| {
            Ok(Some(review.approve()))
        }).unwrap();
        assert!(accepted.is_some());
        let error = review_native(&mut store, &source, &model, |review| {
            std::fs::write(root.join(name), b"another process replaced the file")?;
            Ok::<_, std::io::Error>(Some(review.approve()))
        }).err().expect("changed reference must be rejected");
        assert!(error.to_string().contains("참고 문서"));
        std::fs::write(root.join(name), &bytes).unwrap();

        let parked = root.join("parked.hwp");
        let error = review_native(&mut store, &source, &model, |review| {
            std::fs::rename(root.join(name), &parked)?;
            std::fs::write(root.join(name), &bytes)?;
            Ok::<_, std::io::Error>(Some(review.approve()))
        }).err().expect("same-byte replacement must be rejected");
        assert!(error.to_string().contains("참고 문서"));
        std::fs::remove_file(root.join(name)).unwrap();
        std::fs::rename(&parked, root.join(name)).unwrap();

        let hold = check_reference_source(&mut store, &source).unwrap();
        assert!(std::fs::rename(root.join(name), &parked).is_err());
        drop(hold);
        std::fs::rename(root.join(name), &parked).unwrap();
        assert!(check_reference_source(&mut store, &source).is_err());
        std::fs::rename(&parked, root.join(name)).unwrap();

        let mut another_process_state = WorkspaceStore::open(&profile).unwrap();
        let error = review_native(&mut store, &source, &model, |review| {
            another_process_state.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
            Ok::<_, std::io::Error>(Some(review.approve()))
        }).err().expect("changed workspace must be rejected");
        assert!(error.to_string().contains("업무 상태"));
        assert!(review_native::<std::io::Error>(&mut store, &source, &model,
            |_| panic!("other workspace must not open approval")).is_err());

        store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        let source = SelectedWorkspaceCitation { workspace_revision: store.state().revision(), ..source };
        let mut another_process_state = WorkspaceStore::open(&profile).unwrap();
        assert!(review_native(&mut store, &source, &model, |review| {
            another_process_state.detach_folder(workspace, folder)?;
            Ok::<_, jueony_editor_native::workspaces::WorkspaceStoreError>(Some(review.approve()))
        }).is_err());
        assert!(review_native::<std::io::Error>(&mut store, &source, &model,
            |_| panic!("detached citation must not open approval")).is_err());
        assert_eq!(std::fs::read(root.join(name)).unwrap(), bytes);
    }
}
