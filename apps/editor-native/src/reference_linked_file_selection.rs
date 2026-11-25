use super::*;
use crate::reference_approval::WorkspaceCitationOrigin;
use jueony_editor_native::reference_index::{ReferenceIndex, ReferenceMatches};
use jueony_editor_native::workspaces::{LinkedDocumentHold, LinkedFileId};

struct Source {
    profile: PathBuf,
    workspace: WorkspaceId,
    revision: u64,
    id: LinkedFileId,
    name: String,
    format: DocumentFormat,
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{Paragraph, TextPosition, workspaces::{WorkspaceChange, WorkspaceCommand}};

    #[test]
    fn linked_file_search_rejects_old_hits_on_edit_replacement_switch_and_detach() {
        let scratch = tempfile::tempdir().unwrap();
        let profile = scratch.path().join("profile");
        let external = scratch.path().join("external");
        std::fs::create_dir(&profile).unwrap();
        std::fs::create_dir(&external).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(other) = store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap()
            else { panic!("workspace") };
        let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(WorkspaceCommand::CreateWorkspace { name: "현재 업무" }).unwrap()
            else { panic!("workspace") };
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let document = editor.paste_body(blank, at, at, "합성 근거 101").unwrap().version;
        let formats = [("single.hwp", DocumentFormat::Hwp), ("single.hwpx", DocumentFormat::Hwpx)];
        let originals = formats.map(|(_, format)| editor.encode_document(document, format).unwrap());
        let changed = editor.paste_body(document, at, at, "수정 ").unwrap().version;
        for ((name, format), bytes) in formats.into_iter().zip(originals) {
            let path = external.join(name);
            let changed_bytes = editor.encode_document(changed, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            let id = store.attach_reference_file(workspace, &path, "합성 원본").unwrap();
            let source = |store: &WorkspaceStore| Source { profile: store.directory().to_owned(), workspace,
                revision: store.state().revision(), id, name: "합성 원본".to_owned(), format };
            let initial = source(&store);
            let (index, hits) = initial.search(&mut store, "101", false).unwrap();
            let citation = &hits.citations[0];
            let (verified, _hold) = initial.verified(&mut store, &index, citation).unwrap();
            assert_eq!(original_text(&verified, citation.location()).unwrap(), "합성 근거 101");
            drop(_hold);
            std::fs::write(&path, &changed_bytes).unwrap();
            assert!(initial.verified(&mut store, &index, citation).is_err());
            let (updated, hits) = initial.search(&mut store, "101", false).unwrap();
            assert!(updated.index.read(workspace, citation).is_err());
            let current = &hits.citations[0];
            let parked = external.join("parked");
            std::fs::rename(&path, &parked).unwrap();
            std::fs::write(&path, &changed_bytes).unwrap();
            assert!(initial.search(&mut store, "101", false).is_err());
            assert!(initial.verified(&mut store, &updated, current).is_err());
            std::fs::remove_file(&path).unwrap();
            std::fs::rename(parked, &path).unwrap();
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
            assert!(initial.search(&mut store, "101", false).is_err());
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            assert!(initial.verified(&mut store, &updated, current).is_err());
            let fresh = source(&store);
            let (current_index, hits) = fresh.search(&mut store, "101", false).unwrap();
            let source = SelectedWorkspaceCitation {
                profile: fresh.profile.clone(), workspace, workspace_revision: fresh.revision,
                origin: WorkspaceCitationOrigin::File(id), source_sha256: current_index.stamp.0,
                source_identity: current_index.stamp.1, index: current_index.index, citation: hits.citations[0].clone(),
            };
            store.detach_reference_file(workspace, id).unwrap();
            assert!(fresh.search(&mut store, "101", false).is_err());
            let model = jueony_editor_native::model_runtime::ModelSelection::openai("synthetic-reference".into()).unwrap();
            assert!(crate::reference_approval::review_native::<std::io::Error>(&mut store, &source, &model,
                |_| panic!("detached citation opened approval")).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), changed_bytes);
        }
    }
}

struct Indexed {
    index: ReferenceIndex,
    stamp: ([u8; 32], LinkedFileIdentity),
}

impl Source {
    fn read(&self, store: &mut WorkspaceStore) -> Result<(Vec<u8>, LinkedFileIdentity, LinkedDocumentHold), String> {
        native::check_scope(&self.profile, self.workspace, self.revision, store)?;
        let source = store.read_reference_file_held(self.workspace, self.id).map_err(|error| error.to_string())?;
        native::check_scope(&self.profile, self.workspace, self.revision, store)?;
        Ok(source)
    }

    fn search(&self, store: &mut WorkspaceStore, query: &str, question: bool)
        -> Result<(Indexed, ReferenceMatches), String> {
        let (bytes, identity, _hold) = self.read(store)?;
        if bytes_format(&bytes) != Some(self.format) {
            return Err(ReferenceSelectionDialogError::WrongFormat.to_string());
        }
        let mut editor = open();
        let document = editor.open_document(&bytes).map_err(|error| ReferenceError::Document(error).to_string())?;
        let mut index = ReferenceIndex::new(self.workspace).map_err(|error| error.to_string())?;
        let id = index.attach(self.workspace, self.name.clone(), &editor, document).map_err(|error| error.to_string())?;
        let hits = if question { index.find_question(self.workspace, &[id], query) }
            else { index.find(self.workspace, &[id], query) }.map_err(|error| error.to_string())?;
        native::check_scope(&self.profile, self.workspace, self.revision, store)?;
        Ok((Indexed { index, stamp: (Sha256::digest(bytes).into(), identity) }, hits))
    }

    fn verified(&self, store: &mut WorkspaceStore, indexed: &Indexed, citation: &Citation)
        -> Result<(Vec<u8>, LinkedDocumentHold), String> {
        indexed.index.read(self.workspace, citation).map_err(|error| error.to_string())?;
        let (bytes, identity, hold) = self.read(store)?;
        if (<[u8; 32]>::from(Sha256::digest(&bytes)), identity) != indexed.stamp {
            return Err(ReferenceError::StaleCitation.to_string());
        }
        Ok((bytes, hold))
    }
}

pub(super) fn select(
    owner: HWND, store: &mut WorkspaceStore, workspace: WorkspaceId, revision: u64, id: LinkedFileId,
) -> Result<Option<SelectedReference>, ReferenceSelectionDialogError> {
    use ReferenceSelectionDialogError::{Windows, WrongFormat};
    let file = store.state().workspace(workspace).and_then(|workspace|
        workspace.linked_reference_files().iter().find(|file| file.id() == id)).ok_or(WrongFormat)?;
    let source = Source { profile: store.directory().to_owned(), workspace, revision, id,
        name: file.display_name().to_owned(), format: path_format(file.path()).ok_or(WrongFormat)? };
    let store = RefCell::new(store);
    let index = RefCell::new(None::<Indexed>);
    let find = |query: &str, question| {
        index.replace(None);
        let (indexed, hits) = source.search(&mut store.borrow_mut(), query, question)?;
        let rows = hits.citations.into_iter().map(|citation| {
            let row = format!("{} · {}", visible_text(&source.name), citation_location(&citation));
            (row, SearchCitation::Native(citation))
        }).collect();
        index.replace(Some(indexed));
        Ok((rows, hits.has_more, 0))
    };
    let preview = |hit: &SearchCitation| {
        let SearchCitation::Native(citation) = hit else { return Err(WrongFormat.to_string()) };
        let result = (|| {
            let held = index.borrow();
            let indexed = held.as_ref().ok_or_else(|| ReferenceError::StaleCitation.to_string())?;
            let _verified = source.verified(&mut store.borrow_mut(), indexed, citation)?;
            indexed.index.read(workspace, citation).map(|(_, excerpt)| excerpt.to_owned()).map_err(|error| error.to_string())
        })();
        if result.is_err() { index.replace(None); }
        result
    };
    let bind = |hit: &SearchCitation| match hit {
        SearchCitation::Native(citation) => Ok(OriginalBinding::LinkedFile(citation.clone())),
        _ => Err(WrongFormat.to_string()),
    };
    let reopen = |binding: &OriginalBinding| {
        let OriginalBinding::LinkedFile(citation) = binding else { return Err(WrongFormat.to_string()) };
        let result = (|| {
            let held = index.borrow();
            let indexed = held.as_ref().ok_or_else(|| ReferenceError::StaleCitation.to_string())?;
            let (bytes, _hold) = source.verified(&mut store.borrow_mut(), indexed, citation)?;
            original_text(&bytes, citation.location())
        })();
        if result.is_err() { index.replace(None); }
        result
    };
    let original = OriginalActions { bind: &bind, open: &reopen };
    let Some(SearchCitation::Native(citation)) = search_citation(owner, 1, true, true, Some(&find), &preview, Some(original), None)?
        else { return Ok(None) };
    let indexed = index.into_inner().ok_or_else(|| Windows(display_error()))?;
    Ok(Some(SelectedReference::Native(SelectedWorkspaceCitation {
        profile: source.profile, workspace, workspace_revision: revision, origin: WorkspaceCitationOrigin::File(id),
        source_sha256: indexed.stamp.0, source_identity: indexed.stamp.1, index: indexed.index, citation,
    })))
}
