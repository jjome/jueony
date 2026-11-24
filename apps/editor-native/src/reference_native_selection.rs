use super::*;
use jueony_editor_native::reference_index::{ReferenceId, ReferenceIndex, ReferenceMatches};

type Reader<'a> = dyn Fn(&WorkspaceStore, WorkspaceId, FolderId, &FolderRelativePath)
    -> Result<Vec<u8>, LinkedFolderError> + 'a;

pub(super) struct NativeSources {
    index: ReferenceIndex,
    workspace: WorkspaceId,
    revision: u64,
    folder: FolderId,
    slots: Vec<Source>,
}

struct Source {
    path: FolderRelativePath,
    digest: Option<[u8; 32]>,
    reference: Option<ReferenceId>,
}

impl NativeSources {
    pub(super) fn new(
        workspace: WorkspaceId, revision: u64, folder: FolderId, paths: Vec<FolderRelativePath>,
    ) -> Result<Self, ReferenceError> {
        // Keep the same attachment bound even if some selected files are unavailable.
        if paths.len() > 64 {
            return Err(ReferenceError::LimitReached);
        }
        let slots = paths.into_iter().map(|path| Source { path, digest: None, reference: None }).collect();
        Ok(Self { index: ReferenceIndex::new(workspace)?, workspace, revision, folder, slots })
    }

    fn check_scope(&self, store: &mut WorkspaceStore) -> Result<(), String> {
        store.refresh().map_err(|error| error.to_string())?;
        let state = store.state();
        if state.active_workspace() != Some(self.workspace) || state.revision() != self.revision {
            return Err("업무 또는 채팅이 바뀌었습니다. 참고 자료를 다시 선택하세요.".into());
        }
        Ok(())
    }

    pub(super) fn search(
        &mut self, store: &mut WorkspaceStore, reader: &Reader<'_>, query: &str, question: bool,
    ) -> Result<ReferenceMatches, String> {
        self.check_scope(store)?;
        for source in &mut self.slots {
            let bytes = reader(store, self.workspace, self.folder, &source.path).ok();
            let digest = bytes.as_ref().map(|bytes| Sha256::digest(bytes).into());
            if digest == source.digest {
                continue;
            }

            source.digest = digest;
            // Decode only a newly observed SHA. An unreadable or damaged source loses its old citation.
            let decoded = bytes.as_deref().and_then(|bytes| {
                let expected = path_format(source.path.as_path())?;
                if bytes_format(bytes) != Some(expected) {
                    return None;
                }
                let mut editor = open();
                let document = editor.open_document(bytes).ok()?;
                Some((editor, document))
            });
            if let Some((editor, document)) = decoded {
                let updated = if let Some(id) = source.reference {
                    self.index.refresh(self.workspace, id, &editor, document).map(|()| id)
                } else {
                    let label = source.path.as_path().file_name().and_then(|name| name.to_str())
                        .ok_or_else(|| ReferenceError::InvalidLabel.to_string())?;
                    self.index.attach(self.workspace, label.to_owned(), &editor, document)
                };
                if let Ok(id) = updated {
                    source.reference = Some(id);
                    continue;
                }

            }
            if let Some(id) = source.reference.take() {
                self.index.remove(self.workspace, id).map_err(|error| error.to_string())?;
            }
        }
        self.check_scope(store)?;
        let selected: Vec<_> = self.slots.iter().filter_map(|source| source.reference).collect();
        if question { self.index.find_question(self.workspace, &selected, query) }
        else { self.index.find(self.workspace, &selected, query) }.map_err(|error| error.to_string())
    }

    pub(super) fn read(&self, citation: &Citation) -> Result<(&str, &str), String> {
        self.index.read(self.workspace, citation).map_err(|error| error.to_string())
    }

    fn source(&self, citation: &Citation) -> Result<&Source, String> {
        self.slots.iter().find(|source| source.reference == Some(citation.reference()))
            .ok_or_else(|| ReferenceError::StaleCitation.to_string())
    }

    pub(super) fn preview(
        &self, store: &mut WorkspaceStore, reader: &Reader<'_>, citation: &Citation,
    ) -> Result<String, String> {
        self.check_scope(store)?;
        let source = self.source(citation)?;
        let bytes = reader(store, self.workspace, self.folder, &source.path).map_err(|error| error.to_string())?;
        let digest: [u8; 32] = Sha256::digest(bytes).into();
        if source.digest != Some(digest) {
            return Err(ReferenceError::StaleCitation.to_string());
        }
        self.read(citation).map(|(_, excerpt)| excerpt.to_owned())
    }

    pub(super) fn into_selection(self, citation: Citation) -> Result<SelectedWorkspaceCitation, String> {
        let source = self.source(&citation)?;
        let relative_path = source.path.clone();
        let source_sha256 = source.digest.ok_or_else(|| ReferenceError::StaleCitation.to_string())?;
        self.read(&citation)?;
        Ok(SelectedWorkspaceCitation {
            workspace: self.workspace, workspace_revision: self.revision, folder: self.folder,
            relative_path, source_sha256, index: self.index, citation,
        })
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{Paragraph, ReplaceText, TextRange, workspaces::{WorkspaceChange, WorkspaceCommand}};

    fn write(path: &Path, text: &str) {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: text,
        }).unwrap();
        let bytes = editor.encode_document(version, path_format(path).unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn linked_native_refresh_withdraws_and_restores_in_selection_order() {
        let scratch = tempfile::tempdir().unwrap();
        let folder_path = scratch.path().join("linked");
        let profile = scratch.path().join("profile");
        std::fs::create_dir(&folder_path).unwrap();
        std::fs::create_dir(&profile).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 증분 추출" }).unwrap()
        else { panic!("workspace") };
        let folder = store.attach_folder(workspace, &folder_path).unwrap();
        let first = folder_path.join("first.hwp");
        let second = folder_path.join("second.hwpx");
        write(&first, "냉각 장치 기준 10");
        write(&second, "냉각 장치 기준 20");
        write(&folder_path.join("excluded.hwp"), "냉각 장치 기준 99");

        let paths = ["first.hwp", "second.hwpx"].map(|name| FolderRelativePath::parse(Path::new(name)).unwrap());
        let mut sources = NativeSources::new(workspace, store.state().revision(), folder, paths.to_vec()).unwrap();
        let reads = Cell::new(0);
        let reader = |store: &WorkspaceStore, workspace, folder, path: &FolderRelativePath| {
            assert!(paths.contains(path));
            reads.set(reads.get() + 1);
            store.read_linked_document(workspace, folder, path)
        };

        let initial = sources.search(&mut store, &reader, "냉각 장치", false).unwrap().citations;
        assert_eq!(initial.len(), 2);
        let ranked = sources.search(&mut store, &reader, "냉각 장치 기준", true).unwrap().citations;
        let labels: Vec<_> = ranked.iter().map(|citation| sources.read(citation).unwrap().0).collect();
        assert_eq!(labels, ["first.hwp", "second.hwpx"]);
        let unchanged = initial[1].clone();
        let id = initial[0].reference();

        write(&first, "냉각 장치 기준 30");
        assert!(sources.preview(&mut store, &reader, &initial[0]).is_err());
        let refreshed = sources.search(&mut store, &reader, "냉각 장치", false).unwrap().citations;
        assert_eq!(refreshed[0].reference(), id);
        assert_ne!(refreshed[0], initial[0]);
        assert_eq!(refreshed[1], unchanged);
        assert!(sources.read(&initial[0]).is_err());
        assert_eq!(sources.search(&mut store, &reader, "30", false).unwrap().citations.len(), 1);

        std::fs::remove_file(&first).unwrap();
        assert_eq!(sources.search(&mut store, &reader, "냉각 장치", false).unwrap().citations, [unchanged.clone()]);
        assert!(sources.read(&refreshed[0]).is_err());
        std::fs::write(&first, b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1").unwrap();
        assert_eq!(sources.search(&mut store, &reader, "냉각 장치", false).unwrap().citations, [unchanged.clone()]);
        let rejected = sources.slots[0].digest;
        assert!(rejected.is_some() && sources.slots[0].reference.is_none());
        assert_eq!(sources.search(&mut store, &reader, "냉각 장치", false).unwrap().citations, [unchanged.clone()]);
        assert_eq!(sources.slots[0].digest, rejected);

        write(&first, "냉각 장치 기준 40");
        let restored = sources.search(&mut store, &reader, "냉각 장치", false).unwrap().citations;
        assert_eq!(sources.read(&restored[0]).unwrap().0, "first.hwp");
        assert_eq!(restored[1], unchanged);
        let reranked = sources.search(&mut store, &reader, "냉각 장치 기준", true).unwrap().citations;
        assert_eq!(sources.read(&reranked[0]).unwrap(), ("first.hwp", "냉각 장치 기준 40"));
        assert_eq!(reranked[1], ranked[1]);
        assert!(sources.read(&refreshed[0]).is_err());

        let before_switch = reads.get();
        store.apply(WorkspaceCommand::CreateThread { workspace, title: "다른 채팅" }).unwrap();
        assert!(sources.search(&mut store, &reader, "냉각 장치", false).is_err());
        assert!(sources.preview(&mut store, &reader, &unchanged).is_err());
        assert_eq!(reads.get(), before_switch);
        println!("selected HWP/HWPX only; SHA update, deletion, damage, recovery, cutoff at scope change");
    }
}
