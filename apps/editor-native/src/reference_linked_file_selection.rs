use super::*;
use crate::reference_approval::WorkspaceCitationOrigin;
use jueony_editor_native::reference_index::{ReferenceId, ReferenceIndex, ReferenceMatches};
use jueony_editor_native::workspaces::{LinkedDocumentHold, LinkedFileId};

struct Source {
    profile: PathBuf,
    workspace: WorkspaceId,
    revision: u64,
    id: LinkedFileId,
    name: String,
    path_label: String,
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
                revision: store.state().revision(), id, name: "합성 원본".to_owned(), path_label: name.to_owned(), format };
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
            let (_, source_sha256, source_identity) = current_index.source_stamp(&hits.citations[0]).unwrap();
            let source = SelectedWorkspaceCitation {
                profile: fresh.profile.clone(), workspace, workspace_revision: fresh.revision,
                origin: WorkspaceCitationOrigin::File(id), source_sha256,
                source_identity, index: current_index.index, citation: hits.citations[0].clone(),
            };
            store.detach_reference_file(workspace, id).unwrap();
            assert!(fresh.search(&mut store, "101", false).is_err());
            let model = jueony_editor_native::model_runtime::ModelSelection::openai("synthetic-reference".into()).unwrap();
            assert!(crate::reference_approval::review_native::<std::io::Error>(&mut store, &source, &model,
                |_| panic!("detached citation opened approval")).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), changed_bytes);
        }
    }

    #[test]
    fn registered_reference_generation_requires_a_new_citation_and_approval() {
        use crate::reference_approval::review_native;
        use jueony_editor_native::{DocumentSourceLocation, model_runtime::ModelSelection};

        let scratch = tempfile::tempdir().unwrap();
        let profile = scratch.path().join("profile");
        std::fs::create_dir(&profile).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap()
        else { panic!("workspace") };
        let paragraph = Paragraph { section: 0, index: 0 };
        let at = TextPosition { paragraph, byte: 0 };
        let author = |text: &str, format| {
            let mut editor = open();
            let blank = editor.create_document().unwrap();
            let version = editor.paste_body(blank, at, at, text).unwrap().version;
            editor.encode_document(version, format).unwrap()
        };
        let model = ModelSelection::gemini("synthetic-reference".into()).unwrap();
        let old_excerpt = "근거 101 이전";
        let new_excerpt = "근거 101 최신";
        let prefix = "보충 ";
        for (name, format) in [("source.hwp", DocumentFormat::Hwp), ("source.hwpx", DocumentFormat::Hwpx)] {
            let path = scratch.path().join(name);
            let old_bytes = author(old_excerpt, format);
            let new_bytes = author(&format!("{prefix}{new_excerpt}"), format);
            std::fs::write(&path, &old_bytes).unwrap();
            let id = store.attach_reference_file(workspace, &path, "동일 표시명").unwrap();
            let original = Source {
                profile: store.directory().to_owned(), workspace, revision: store.state().revision(),
                id, name: "동일 표시명".into(), path_label: name.into(), format,
            };
            let select = |store: &mut WorkspaceStore, query: &str| {
                let (indexed, mut hits) = original.search(store, query, false).unwrap();
                assert_eq!(hits.citations.len(), 1);
                let citation = hits.citations.pop().unwrap();
                let (file, source_sha256, source_identity) = indexed.source_stamp(&citation).unwrap();
                assert_eq!(file, id);
                SelectedWorkspaceCitation {
                    profile: original.profile.clone(), workspace, workspace_revision: original.revision,
                    origin: WorkspaceCitationOrigin::File(file), source_sha256, source_identity,
                    index: indexed.index, citation,
                }
            };
            let old = select(&mut store, old_excerpt);
            let stale = review_native(&mut store, &old, &model, |review| {
                assert_eq!(review.entries().next().unwrap().excerpt, old_excerpt);
                // In-place update during approval: the linked file remains the same file.
                std::fs::write(&path, &new_bytes)?;
                Ok::<_, std::io::Error>(Some(review.approve()))
            });
            assert!(stale.is_err(), "{format:?}");
            assert!(review_native::<std::io::Error>(&mut store, &old, &model,
                |_| panic!("old citation reached approval")).is_err(), "{format:?}");
            assert_eq!(store.state().revision(), original.revision);
            let (_, old_hits) = original.search(&mut store, old_excerpt, false).unwrap();
            assert!(old_hits.citations.is_empty(), "{format:?}");

            let new = select(&mut store, new_excerpt);
            assert_eq!(new.origin, old.origin);
            assert_eq!(new.source_identity, old.source_identity);
            assert_ne!(new.source_sha256, old.source_sha256);
            assert!(new.index.read(workspace, &old.citation).is_err());
            let approved = review_native(&mut store, &new, &model, |review| {
                let entries: Vec<_> = review.entries().collect();
                let [entry] = entries.as_slice() else { panic!("expected one citation") };
                assert_eq!(entry.label, "동일 표시명");
                assert_eq!(entry.location, DocumentSourceLocation::Body(paragraph));
                assert_eq!(entry.bytes, prefix.len()..prefix.len() + new_excerpt.len());
                assert_eq!(entry.excerpt, new_excerpt);
                Ok::<_, std::io::Error>(Some(review.approve()))
            }).unwrap();
            assert!(approved.is_some(), "{format:?}");
            assert_eq!(std::fs::read(path).unwrap(), new_bytes);
        }
    }

    #[test]
    fn two_registered_sources_keep_duplicate_hits_bound_to_each_original() {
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
        let document = editor.paste_body(blank, at, at, "공통 근거 101").unwrap().version;
        let documents = [("a.hwp", DocumentFormat::Hwp), ("b.hwpx", DocumentFormat::Hwpx)];
        let ids = documents.map(|(name, format)| {
            let path = external.join(name);
            std::fs::write(&path, editor.encode_document(document, format).unwrap()).unwrap();
            store.attach_reference_file(workspace, &path, "동일 표시명").unwrap()
        });
        let sources = |store: &WorkspaceStore| documents.into_iter().zip(ids).map(|((name, format), id)| Source {
            profile: store.directory().to_owned(), workspace, revision: store.state().revision(), id,
            name: "동일 표시명".into(), path_label: name.into(), format,
        }).collect::<Vec<_>>();
        let selected = sources(&store);
        let original = documents.map(|(name, _)| std::fs::read(external.join(name)).unwrap());
        let (index, hits) = search_sources(&selected, &mut store, "101", false).unwrap();
        assert_eq!(hits.citations.len(), 2);
        assert!(search_sources(&selected, &mut store, "외부 화산 관측 계획", true).unwrap().1.citations.is_empty());
        for ((source, citation), bytes) in selected.iter().zip(&hits.citations).zip(&original) {
            assert_eq!(index.source_stamp(citation).unwrap().0, source.id);
            assert_eq!(source.verified(&mut store, &index, citation).unwrap().0, *bytes);
        }
        assert!(selected[0].verified(&mut store, &index, &hits.citations[1]).is_err());
        let (renewed, _) = search_sources(&selected, &mut store, "101", false).unwrap();
        assert!(renewed.index.read(workspace, &hits.citations[0]).is_err());
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
        assert!(search_sources(&selected, &mut store, "101", false).is_err());
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        let current = sources(&store);
        let (index, hits) = search_sources(&current, &mut store, "101", false).unwrap();
        store.detach_reference_file(workspace, ids[1]).unwrap();
        assert!(current[1].verified(&mut store, &index, &hits.citations[1]).is_err());
        assert!(search_sources(&current, &mut store, "101", false).is_err());
        assert_eq!(documents.map(|(name, _)| std::fs::read(external.join(name)).unwrap()), original);
    }
}

struct Indexed {
    index: ReferenceIndex,
    stamps: Vec<(ReferenceId, LinkedFileId, [u8; 32], LinkedFileIdentity)>,
}

impl Indexed {
    fn source_stamp(&self, citation: &Citation) -> Result<(LinkedFileId, [u8; 32], LinkedFileIdentity), String> {
        self.stamps.iter().find(|entry| entry.0 == citation.reference())
            .map(|entry| (entry.1, entry.2, entry.3)).ok_or_else(|| ReferenceError::StaleCitation.to_string())
    }
}

fn search_sources(sources: &[Source], store: &mut WorkspaceStore, query: &str, question: bool)
    -> Result<(Indexed, ReferenceMatches), String> {
    let first = sources.first().ok_or_else(|| ReferenceError::UnknownReference.to_string())?;
    let mut index = ReferenceIndex::new(first.workspace).map_err(|error| error.to_string())?;
    let mut stamps = Vec::with_capacity(sources.len());
    let mut holds = Vec::with_capacity(sources.len());
    for source in sources {
        let (bytes, identity, hold) = source.read(store)?;
        if bytes_format(&bytes) != Some(source.format) {
            return Err(ReferenceSelectionDialogError::WrongFormat.to_string());
        }
        let mut editor = open();
        let document = editor.open_document(&bytes).map_err(|error| ReferenceError::Document(error).to_string())?;
        let id = index.attach(source.workspace, source.name.clone(), &editor, document).map_err(|error| error.to_string())?;
        stamps.push((id, source.id, Sha256::digest(bytes).into(), identity));
        holds.push(hold);
    }
    let ids: Vec<_> = stamps.iter().map(|entry| entry.0).collect();
    let hits = if question { index.find_question(first.workspace, &ids, query) }
        else { index.find(first.workspace, &ids, query) }.map_err(|error| error.to_string())?;
    native::check_scope(&first.profile, first.workspace, first.revision, store)?;
    Ok((Indexed { index, stamps }, hits))
}

impl Source {
    fn read(&self, store: &mut WorkspaceStore) -> Result<(Vec<u8>, LinkedFileIdentity, LinkedDocumentHold), String> {
        native::check_scope(&self.profile, self.workspace, self.revision, store)?;
        let source = store.read_reference_file_held(self.workspace, self.id).map_err(|error| error.to_string())?;
        native::check_scope(&self.profile, self.workspace, self.revision, store)?;
        Ok(source)
    }

    #[cfg(test)]
    fn search(&self, store: &mut WorkspaceStore, query: &str, question: bool)
        -> Result<(Indexed, ReferenceMatches), String> {
        search_sources(std::slice::from_ref(self), store, query, question)
    }

    fn verified(&self, store: &mut WorkspaceStore, indexed: &Indexed, citation: &Citation)
        -> Result<(Vec<u8>, LinkedDocumentHold), String> {
        indexed.index.read(self.workspace, citation).map_err(|error| error.to_string())?;
        let (id, digest, expected_identity) = indexed.source_stamp(citation)?;
        if id != self.id { return Err(ReferenceError::StaleCitation.to_string()); }
        let (bytes, identity, hold) = self.read(store)?;
        if (<[u8; 32]>::from(Sha256::digest(&bytes)), identity) != (digest, expected_identity) {
            return Err(ReferenceError::StaleCitation.to_string());
        }
        Ok((bytes, hold))
    }
}

pub(super) fn select(
    owner: HWND, store: &mut WorkspaceStore, workspace: WorkspaceId, revision: u64, ids: &[LinkedFileId],
) -> Result<Option<SelectedReference>, ReferenceSelectionDialogError> {
    use ReferenceSelectionDialogError::{Windows, WrongFormat};
    if !matches!(ids, [_] | [_, _]) || (ids.len() == 2 && ids[0] == ids[1]) { return Err(WrongFormat); }
    let profile = store.directory().to_owned();
    let files = store.state().workspace(workspace).ok_or(WrongFormat)?.linked_reference_files();
    let sources = ids.iter().map(|&id| {
        let file = files.iter().find(|file| file.id() == id).ok_or(WrongFormat)?;
        Ok(Source { profile: profile.clone(), workspace, revision, id,
            name: file.display_name().to_owned(), path_label: display_path(file.path()),
            format: path_format(file.path()).ok_or(WrongFormat)? })
    }).collect::<Result<Vec<_>, ReferenceSelectionDialogError>>()?;
    let locate = |indexed: &Indexed, citation: &Citation| {
        let id = indexed.source_stamp(citation)?.0;
        sources.iter().find(|source| source.id == id).ok_or_else(|| ReferenceError::StaleCitation.to_string())
    };
    let store = RefCell::new(store);
    let index = RefCell::new(None::<Indexed>);
    let find = |query: &str, question| {
        index.replace(None);
        let (indexed, hits) = search_sources(&sources, &mut store.borrow_mut(), query, question)?;
        let rows = hits.citations.into_iter().map(|citation| {
            let source = locate(&indexed, &citation)?;
            let label = if sources.len() == 1 { visible_text(&source.name) }
                else { format!("{} ({})", visible_text(&source.name), source.path_label) };
            let row = format!("{label} · {}", citation_location(&citation));
            Ok((row, SearchCitation::Native(citation)))
        }).collect::<Result<Vec<_>, String>>()?;
        index.replace(Some(indexed));
        Ok((rows, hits.has_more, 0))
    };
    let preview = |hit: &SearchCitation| {
        let SearchCitation::Native(citation) = hit else { return Err(WrongFormat.to_string()) };
        let result = (|| {
            let held = index.borrow();
            let indexed = held.as_ref().ok_or_else(|| ReferenceError::StaleCitation.to_string())?;
            let _verified = locate(indexed, citation)?.verified(&mut store.borrow_mut(), indexed, citation)?;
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
            let (bytes, _hold) = locate(indexed, citation)?.verified(&mut store.borrow_mut(), indexed, citation)?;
            original_text(&bytes, citation.location())
        })();
        if result.is_err() { index.replace(None); }
        result
    };
    let original = OriginalActions { bind: &bind, open: &reopen, pending_tab: None };
    let Some(SearchCitation::Native(citation)) = search_citation(owner, ids.len(), true, true, Some(&find), &preview, Some(original), None)?
        else { return Ok(None) };
    let indexed = index.into_inner().ok_or_else(|| Windows(display_error()))?;
    let (id, source_sha256, source_identity) = indexed.source_stamp(&citation).map_err(|error| Windows(Error::new(E_FAIL, error)))?;
    Ok(Some(SelectedReference::Native(SelectedWorkspaceCitation {
        profile, workspace, workspace_revision: revision, origin: WorkspaceCitationOrigin::File(id),
        source_sha256, source_identity, index: indexed.index, citation,
    })))
}
