use super::*;
use jueony_editor_native::reference_index::{ReferenceId, ReferenceIndex, ReferenceMatches};

#[path = "reference_native_worker.rs"]
pub(super) mod worker;

type Reader<'a> = dyn Fn(&WorkspaceStore, WorkspaceId, FolderId, &FolderRelativePath)
    -> Result<(Vec<u8>, LinkedFileIdentity), LinkedFolderError> + 'a;

pub(super) const MAX_NATIVE_SOURCES: usize = 64;

pub(super) struct NativeSources {
    index: ReferenceIndex,
    profile: PathBuf,
    workspace: WorkspaceId,
    revision: u64,
    folder: FolderId,
    slots: Vec<Source>,
    #[cfg(test)]
    decoded_count: usize,
}

struct Source {
    path: FolderRelativePath,
    digest: Option<[u8; 32]>,
    identity: Option<LinkedFileIdentity>,
    reference: Option<ReferenceId>,
}

impl NativeSources {
    pub(super) fn new(
        store: &WorkspaceStore, workspace: WorkspaceId, revision: u64, folder: FolderId, paths: Vec<FolderRelativePath>,
    ) -> Result<Self, ReferenceError> {
        // Keep the same attachment bound even if some selected files are unavailable.
        if paths.len() > MAX_NATIVE_SOURCES {
            return Err(ReferenceError::LimitReached);
        }
        let slots = paths.into_iter().map(|path| Source { path, digest: None, identity: None, reference: None }).collect();
        Ok(Self { index: ReferenceIndex::new(workspace)?, profile: store.directory().to_owned(), workspace, revision, folder, slots,
            #[cfg(test)]
            decoded_count: 0,
        })
    }

    #[cfg(test)]
    pub(super) fn decoded_count(&self) -> usize { self.decoded_count }

    pub(super) fn check_scope(&self, store: &mut WorkspaceStore) -> Result<(), String> {
        check_scope(&self.profile, self.workspace, self.revision, store)
    }

    pub(super) fn search(
        &mut self, store: &mut WorkspaceStore, reader: &Reader<'_>, query: &str, question: bool,
    ) -> Result<ReferenceMatches, String> {
        if query.trim().is_empty() || query.len() > MAX_QUERY_BYTES {
            return Err(ReferenceError::InvalidQuery.to_string());
        }
        for position in 0..self.slots.len() {
            self.check_scope(store)?;
            let snapshot = reader(store, self.workspace, self.folder, &self.slots[position].path).ok();
            self.check_scope(store)?;
            let source = &mut self.slots[position];
            let digest = snapshot.as_ref().map(|(bytes, _)| Sha256::digest(bytes).into());
            let identity = snapshot.as_ref().map(|(_, identity)| *identity);
            if digest == source.digest {
                if identity != source.identity {
                    if let Some(id) = source.reference {
                        // The fresh read verified the original bytes even though the file ID changed.
                        self.index.expire_citations(self.workspace, id).map_err(|error| error.to_string())?;
                    }
                    source.identity = identity;
                }
                continue;
            }

            source.digest = digest;
            source.identity = identity;
            // An unreadable or damaged source loses its old citation.
            let decoded = snapshot.as_ref().and_then(|(bytes, _)| {
                let expected = path_format(source.path.as_path())?;
                if bytes_format(bytes) != Some(expected) {
                    return None;
                }
                let mut editor = open();
                let document = editor.open_document(bytes).ok()?;
                #[cfg(test)]
                { self.decoded_count += 1; }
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
        self.find_indexed(query, question)
    }

    fn find_indexed(&self, query: &str, question: bool) -> Result<ReferenceMatches, String> {
        let selected: Vec<_> = self.slots.iter().filter_map(|source| source.reference).collect();
        if question { self.index.find_question(self.workspace, &selected, query) }
        else { self.index.find(self.workspace, &selected, query) }.map_err(|error| error.to_string())
    }

    fn withdraw(&mut self, position: usize) -> Result<(), String> {
        let source = &mut self.slots[position];
        if let Some(id) = source.reference {
            self.index.remove(self.workspace, id).map_err(|error| error.to_string())?;
        }
        source.reference = None;
        source.digest = None;
        source.identity = None;
        Ok(())
    }

    pub(super) fn unavailable_count(&self) -> usize {
        self.slots.iter().filter(|source| source.reference.is_none()).count()
    }

    pub(super) fn has_aliased_file(&self, opened: LinkedFileIdentity) -> bool {
        self.slots.iter().enumerate().any(|(position, source)| {
            source.identity.is_some_and(|identity| identity == opened
                || self.slots[..position].iter().any(|prior| prior.identity == Some(identity)))
        })
    }

    pub(super) fn selection_position(&self, citation: &Citation) -> Result<usize, String> {
        self.read(citation)?;
        self.slots.iter().position(|source| source.reference == Some(citation.reference()))
            .ok_or_else(|| ReferenceError::StaleCitation.to_string())
    }

    pub(super) fn sole_disk_reference(&self) -> Result<crate::reference_approval::OpenPairDisk, String> {
        let [source] = self.slots.as_slice() else { return Err(ReferenceError::StaleCitation.to_string()) };
        let stale = || ReferenceError::StaleCitation.to_string();
        if source.reference.is_none() { return Err(stale()); }
        Ok(crate::reference_approval::OpenPairDisk {
            profile: self.profile.clone(), workspace: self.workspace, revision: self.revision,
            folder: self.folder, path: source.path.clone(),
            identity: source.identity.ok_or_else(stale)?, digest: source.digest.ok_or_else(stale)?,
        })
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
        let (_, excerpt) = self.read(citation)?;
        let source = self.source(citation)?;
        let (bytes, identity) = reader(store, self.workspace, self.folder, &source.path).map_err(|error| error.to_string())?;
        self.check_scope(store)?;
        let digest: [u8; 32] = Sha256::digest(bytes).into();
        if (source.digest, source.identity) != (Some(digest), Some(identity)) {
            return Err(ReferenceError::StaleCitation.to_string());
        }
        Ok(excerpt.to_owned())
    }

    pub(super) fn bind_original(
        &self, store: &mut WorkspaceStore, citation: &Citation,
    ) -> Result<jueony_editor_native::workspaces::LinkedOriginal, String> {
        self.check_scope(store)?;
        self.read(citation)?;
        let source = self.source(citation)?;
        let digest = source.digest.ok_or_else(|| ReferenceError::StaleCitation.to_string())?;
        let identity = source.identity.ok_or_else(|| ReferenceError::StaleCitation.to_string())?;
        jueony_editor_native::workspaces::LinkedOriginal::bind_identified(
            store, self.workspace, self.revision, self.folder, source.path.clone(), digest, identity, citation.location(),
        ).map_err(|error| error.to_string())
    }

    pub(super) fn into_selection(self, citation: Citation) -> Result<SelectedWorkspaceCitation, String> {
        let source = self.source(&citation)?;
        let relative_path = source.path.clone();
        let source_sha256 = source.digest.ok_or_else(|| ReferenceError::StaleCitation.to_string())?;
        let source_identity = source.identity.ok_or_else(|| ReferenceError::StaleCitation.to_string())?;
        self.read(&citation)?;
        Ok(SelectedWorkspaceCitation {
            profile: self.profile, workspace: self.workspace, workspace_revision: self.revision,
            origin: crate::reference_approval::WorkspaceCitationOrigin::Folder(self.folder, relative_path),
            source_sha256, source_identity, index: self.index, citation,
        })
    }
}

pub(super) fn check_scope(profile: &Path, workspace: WorkspaceId, revision: u64, store: &mut WorkspaceStore) -> Result<(), String> {
    if store.directory() != profile {
        return Err("참고 자료를 선택한 프로필이 바뀌었습니다. 다시 선택하세요.".into());
    }
    store.refresh().map_err(|error| error.to_string())?;
    let state = store.state();
    if state.active_workspace() != Some(workspace) || state.revision() != revision {
        return Err("업무 또는 채팅이 바뀌었습니다. 참고 자료를 다시 선택하세요.".into());
    }
    Ok(())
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
    fn linked_search_limits_unicode_queries_and_reads_to_selected_sources() {
        let scratch = tempfile::tempdir().unwrap();
        let a = scratch.path().join("a");
        let b = scratch.path().join("b");
        std::fs::create_dir(&a).unwrap();
        std::fs::create_dir(&b).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(foreign) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 B" }).unwrap()
        else { panic!("workspace") };
        let foreign_folder = store.attach_folder(foreign, &b).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 A" }).unwrap()
        else { panic!("workspace") };
        let folder = store.attach_folder(workspace, &a).unwrap();
        for (directory, name) in [(&a, "chosen.hwpx"), (&a, "excluded.hwpx"), (&b, "chosen.hwpx")] {
            write(&directory.join(name), "냉각 장치 점검 기준 🧭");
        }
        let chosen = FolderRelativePath::parse(Path::new("chosen.hwpx")).unwrap();
        let missing = FolderRelativePath::parse(Path::new("missing.hwpx")).unwrap();
        let reads = RefCell::new(Vec::new());
        let reader = |store: &WorkspaceStore, owner, root, path: &FolderRelativePath| {
            assert!(path == &chosen || path == &missing);
            reads.borrow_mut().push((owner, root, path.clone()));
            store.read_linked_original_snapshot(owner, root, path)
        };
        let mut sources = NativeSources::new(
            &store, workspace, store.state().revision(), folder, vec![chosen.clone(), missing.clone()],
        ).unwrap();
        for query in ["　".to_owned(), "🧭".repeat(MAX_QUERY_BYTES / 4 + 1)] {
            for question in [false, true] {
                assert!(sources.search(&mut store, &reader, &query, question).is_err());
            }
        }
        assert!(reads.borrow().is_empty());
        let literal = sources.search(&mut store, &reader, "기준 🧭", false).unwrap().citations;
        assert_eq!(literal.len(), 1);
        assert_eq!(sources.read(&literal[0]).unwrap(), ("chosen.hwpx", "기준 🧭"));
        let first = sources.search(&mut store, &reader, "냉각 장치 점검 기준", true).unwrap().citations;
        assert_eq!(first.len(), 1);
        assert_eq!(sources.read(&first[0]).unwrap().0, "chosen.hwpx");
        let repeat = sources.search(&mut store, &reader, "냉각 장치 점검 기준", true).unwrap().citations;
        assert_eq!(first, repeat);
        assert_eq!(reads.borrow().len(), 6);
        for pair in reads.borrow().chunks_exact(2) {
            assert_eq!(pair, [(workspace, folder, chosen.clone()), (workspace, folder, missing.clone())]);
        }
        assert!(sources.search(&mut store, &reader, "없는 문자열", false).unwrap().citations.is_empty());
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: foreign }).unwrap();
        assert!(sources.search(&mut store, &reader, "기준 🧭", false).is_err());
        assert_eq!(reads.borrow().len(), 8);
        let mut other = NativeSources::new(
            &store, foreign, store.state().revision(), foreign_folder, vec![chosen.clone()],
        ).unwrap();
        let found = other.search(&mut store, &reader, "기준 🧭", false).unwrap().citations;
        assert_eq!(found.len(), 1);
        assert!(other.preview(&mut store, &reader, &literal[0]).is_err());
        assert_eq!(reads.borrow().last(), Some(&(foreign, foreign_folder, chosen)));
        assert_eq!(reads.borrow().len(), 9);
    }

    #[test]
    fn linked_numeric_citations_preview_the_exact_body_or_cell_in_both_formats() {
        use jueony_editor_native::{CellParagraph, CellTextRange, ReplaceCellText, TextPosition};

        let scratch = tempfile::tempdir().unwrap();
        let linked = scratch.path().join("linked");
        std::fs::create_dir(&linked).unwrap();
        let profile = scratch.path().join("profile");
        std::fs::create_dir(&profile).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 표 숫자" }).unwrap()
        else { panic!("workspace") };
        let folder = store.attach_folder(workspace, &linked).unwrap();

        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let body = Paragraph { section: 0, index: 0 };
        let body_text = "본문 😀 47,500";
        let mut version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: body_text,
        }).unwrap();
        version = editor.insert_table(version, TextPosition { paragraph: body, byte: body_text.len() }, 3, 3).unwrap();
        let anchor = Paragraph { section: 0, index: 1 };
        let table = editor.tables(version, anchor).unwrap()[0];
        let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
        let selected = cell(0, 1);
        let selected_text = "승인 😀 47,500원";
        let neighbor_text = "참고 47,500원";
        let next_row_text = "보류 47,500원";
        for (paragraph, replacement) in [
            (cell(0, 0), "검사용 자재"), (selected, selected_text),
            (cell(0, 2), neighbor_text), (cell(1, 1), next_row_text),
            (cell(1, 0), "다른 수량 147,500원"), (cell(1, 2), "다른 수량 47,500.50원"),
            (cell(2, 0), "-47,500원"), (cell(2, 1), "−47,500원"),
        ] {
            version = editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }

        for name in ["numeric.hwp", "numeric.hwpx", "excluded.hwp"] {
            let path = linked.join(name);
            std::fs::write(&path, editor.encode_document(version, path_format(&path).unwrap()).unwrap()).unwrap();
        }

        for name in ["numeric.hwp", "numeric.hwpx"] {
            let path = FolderRelativePath::parse(Path::new(name)).unwrap();
            let original = std::fs::read(linked.join(name)).unwrap();
            let mut sources = NativeSources::new(
                &store, workspace, store.state().revision(), folder, vec![path.clone()],
            ).unwrap();
            let reader = |store: &WorkspaceStore, workspace, folder, requested: &FolderRelativePath| {
                assert_eq!(requested, &path);
                store.read_linked_original_snapshot(workspace, folder, requested)
            };

            let number = "47,500";
            let exact = sources.search(&mut store, &reader, number, false).unwrap().citations;
            let expected = [
                (DocumentSourceLocation::Body(body), body_text, "1구역 본문 1번째 문단"),
                (DocumentSourceLocation::Cell(selected), selected_text, "1구역 2번째 문단의 표 1 · 행 1 · 열 2 · 셀 문단 1"),
                (DocumentSourceLocation::Cell(cell(0, 2)), neighbor_text, "1구역 2번째 문단의 표 1 · 행 1 · 열 3 · 셀 문단 1"),
                (DocumentSourceLocation::Cell(cell(1, 1)), next_row_text, "1구역 2번째 문단의 표 1 · 행 2 · 열 2 · 셀 문단 1"),
            ];
            assert_eq!(exact.len(), expected.len(), "{name}");
            for (query, column) in [("-47,500", 0), ("−47,500", 1)] {
                let negative = sources.search(&mut store, &reader, query, false).unwrap().citations;
                assert_eq!(negative.len(), 1, "{name}");
                assert_eq!(negative[0].location(), DocumentSourceLocation::Cell(cell(2, column)));
                assert_eq!(sources.preview(&mut store, &reader, &negative[0]).unwrap(), query);
            }
            for (citation, (location, source, displayed)) in exact.iter().zip(expected) {
                let start = source.find(number).unwrap();
                let end = start + number.len();
                assert_eq!(citation.location(), location, "{name}");
                assert_eq!(citation.bytes(), start..end, "{name}");
                assert_eq!(citation_location(citation), format!("{displayed} · UTF-8 {start}..{end}"));
                assert_eq!(sources.preview(&mut store, &reader, citation).unwrap(), number);
            }

            let ranked = sources.search(&mut store, &reader, "검사용 자재 승인 47,500원", true).unwrap().citations;
            let target = ranked.first().expect("ranked evidence");
            assert_eq!(target.location(), DocumentSourceLocation::Cell(selected), "{name}");
            assert_eq!(target.bytes(), 0..selected_text.len(), "{name}");
            assert_eq!(sources.preview(&mut store, &reader, target).unwrap(), selected_text);
            let selection = sources.into_selection(target.clone()).unwrap();
            assert_eq!(selection.citation, *target);
            assert_eq!(selection.origin, crate::reference_approval::WorkspaceCitationOrigin::Folder(folder, path));
            assert_eq!(selection.workspace, workspace);
            assert_eq!(selection.source_sha256, <[u8; 32]>::from(Sha256::digest(&original)));
            assert_eq!(selection.index.read(workspace, &selection.citation).unwrap(), (name, selected_text));
            assert_eq!(std::fs::read(linked.join(name)).unwrap(), original);
        }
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
        let mut sources = NativeSources::new(&store, workspace, store.state().revision(), folder, paths.to_vec()).unwrap();
        let reads = Cell::new(0);
        let reader = |store: &WorkspaceStore, workspace, folder, path: &FolderRelativePath| {
            assert!(paths.contains(path));
            reads.set(reads.get() + 1);
            store.read_linked_original_snapshot(workspace, folder, path)
        };

        let initial = sources.search(&mut store, &reader, "냉각 장치", false).unwrap().citations;
        assert_eq!(initial.len(), 2);
        let ranked = sources.search(&mut store, &reader, "냉각 장치 기준", true).unwrap().citations;
        let labels: Vec<_> = ranked.iter().map(|citation| sources.read(citation).unwrap().0).collect();
        assert_eq!(labels, ["first.hwp", "second.hwpx"]);
        let unchanged = initial[1].clone();
        let id = initial[0].reference();

        let same_bytes = std::fs::read(&first).unwrap();
        write(&first, "다른 합성 내용");
        std::fs::write(&first, &same_bytes).unwrap();
        assert_eq!(sources.search(&mut store, &reader, "냉각 장치", false).unwrap().citations, initial);

        let indexed_text = sources.read(&initial[0]).unwrap().1.as_ptr();
        let previous_identity = sources.slots[0].identity;
        let previous_digest = sources.slots[0].digest;
        let parked = first.with_extension("parked");
        std::fs::rename(&first, &parked).unwrap();
        std::fs::write(&first, &same_bytes).unwrap();
        assert!(sources.preview(&mut store, &reader, &initial[0]).is_err());
        let reads_before = reads.get();
        let replaced = sources.search(&mut store, &reader, "냉각 장치", false).unwrap().citations;
        assert_eq!(reads.get() - reads_before, 2);
        assert_eq!(sources.slots[0].digest, previous_digest);
        assert_ne!(sources.slots[0].identity, previous_identity);
        assert_eq!(replaced[0].reference(), id);
        assert_ne!(replaced[0], initial[0]);
        assert_eq!(sources.read(&replaced[0]).unwrap().1.as_ptr(), indexed_text);
        assert_eq!(replaced[1], unchanged);
        assert!(sources.read(&initial[0]).is_err());
        assert!(sources.bind_original(&mut store, &initial[0]).is_err());
        assert_eq!(sources.preview(&mut store, &reader, &replaced[0]).unwrap(), "냉각 장치");
        let initial = replaced;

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


#[test]
    fn linked_manual_refresh_withdraws_locked_sources_and_cancels_approval_on_workspace_switch() {
        use std::{io, os::windows::fs::OpenOptionsExt};
        use jueony_editor_native::model_runtime::ModelSelection;

        let scratch = tempfile::tempdir().unwrap();
        let linked = scratch.path().join("linked");
        std::fs::create_dir(&linked).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let mut create = |name| match store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() {
            WorkspaceChange::WorkspaceCreated(id) => id,
            _ => panic!("workspace"),
        };
        let other = create("합성 업무 B");
        let workspace = create("합성 업무 A");
        let folder = store.attach_folder(workspace, &linked).unwrap();
        let first = linked.join("first.hwp");
        let second = linked.join("second.hwpx");
        write(&first, "합성 근거 이전 10");
        write(&second, "합성 근거 정상 20");
        let selected = ["first.hwp", "second.hwpx"].map(|name| FolderRelativePath::parse(Path::new(name)).unwrap());
        let reads = Cell::new(0);
        let reader = |store: &WorkspaceStore, owner, root, path: &FolderRelativePath| {
            assert_eq!((owner, root), (workspace, folder));
            assert!(selected.contains(path));
            reads.set(reads.get() + 1);
            store.read_linked_original_snapshot(owner, root, path)
        };
        let mut sources = NativeSources::new(&store, workspace, store.state().revision(), folder, selected.to_vec()).unwrap();
        let original = sources.search(&mut store, &reader, "합성 근거", false).unwrap().citations;
        assert_eq!(original.len(), 2);

        write(&first, "합성 근거 수정 30");
        let updated = sources.search(&mut store, &reader, "합성 근거", false).unwrap().citations;
        assert_ne!(updated[0], original[0]);
        assert_eq!(updated[1], original[1]);
        assert!(sources.preview(&mut store, &reader, &original[0]).is_err());
        assert!(sources.search(&mut store, &reader, "이전", false).unwrap().citations.is_empty());

        let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(&first).unwrap();
        assert!(matches!(store.read_linked_original_snapshot(workspace, folder, &selected[0]),
            Err(LinkedFolderError::Io(error)) if error.raw_os_error() == Some(32)));
        assert!(sources.preview(&mut store, &reader, &updated[0]).is_err());
        let locked = sources.search(&mut store, &reader, "합성 근거", false).unwrap().citations;
        assert_eq!(locked, [original[1].clone()]);
        assert_eq!(sources.unavailable_count(), 1);
        assert!(sources.read(&updated[0]).is_err());
        drop(lock);

        let unlocked = sources.search(&mut store, &reader, "합성 근거", false).unwrap().citations;
        assert_eq!(unlocked.len(), 2);
        assert_ne!(unlocked[0], updated[0]);
        assert_eq!(unlocked[1], original[1]);
        assert_eq!(sources.preview(&mut store, &reader, &unlocked[0]).unwrap(), "합성 근거");
        std::fs::remove_file(&first).unwrap();
        assert!(sources.preview(&mut store, &reader, &unlocked[0]).is_err());
        assert_eq!(sources.search(&mut store, &reader, "합성 근거", false).unwrap().citations, locked);
        assert!(sources.into_selection(unlocked[0].clone()).is_err());

        let mut approval_sources =
            NativeSources::new(&store, workspace, store.state().revision(), folder, vec![selected[1].clone()]).unwrap();
        let hit = approval_sources.search(&mut store, &reader, "정상 20", false).unwrap().citations.remove(0);
        let mut competing = WorkspaceStore::open(scratch.path()).unwrap();
        let model = ModelSelection::openai("synthetic-refresh".into()).unwrap();
        let approved_source = approval_sources.into_selection(hit).unwrap();
        let switched = Cell::new(false);
        let returned = crate::reference_approval::review_native::<io::Error>(&mut store, &approved_source, &model, |review| {
            competing.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
            switched.set(true);
            Ok(Some(review.approve()))
        });
        assert!(switched.get());
        assert!(returned.is_err());
        assert_eq!(store.state().active_workspace(), Some(other));
        assert!(crate::reference_approval::review_native::<io::Error>(
            &mut store, &approved_source, &model, |_| panic!("obsolete workspace reached confirmation")).is_err());
        let before = reads.get();
        let mut obsolete = NativeSources::new(
            &store, workspace, approved_source.workspace_revision, folder, selected.to_vec(),
        ).unwrap();
        assert!(obsolete.search(&mut store, &reader, "합성 근거", false).is_err());
        assert_eq!(reads.get(), before);
    }


    #[test]
    fn linked_restart_rechecks_selected_local_copies_and_profile_before_approval() {
        use std::time::Instant;
        use jueony_editor_native::model_runtime::ModelSelection;

        let scratch = tempfile::tempdir().unwrap();
        let linked = scratch.path().join("linked-local-copies");
        std::fs::create_dir(&linked).unwrap();
        let make_profile = |name| {
            let profile = scratch.path().join(name);
            std::fs::create_dir(&profile).unwrap();
            let mut store = WorkspaceStore::open(&profile).unwrap();
            let WorkspaceChange::WorkspaceCreated(workspace) =
                store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap()
            else { panic!("workspace") };
            let folder = store.attach_folder(workspace, &linked).unwrap();
            (profile, store, workspace, folder)
        };
        let (profile, mut store, workspace, folder) = make_profile("profile");
        let (_, mut foreign, foreign_workspace, foreign_folder) = make_profile("foreign");
        assert_eq!((workspace, folder), (foreign_workspace, foreign_folder));
        assert_eq!(store.state().revision(), foreign.state().revision());

        let first = linked.join("first.hwp");
        let second = linked.join("second.hwpx");
        write(&first, "합성 근거 이전 10");
        write(&second, "합성 근거 이전 20");
        let fixture_bytes = std::fs::metadata(&first).unwrap().len() + std::fs::metadata(&second).unwrap().len();
        write(&linked.join("excluded.hwp"), "합성 근거 읽으면 실패");
        let selected = ["first.hwp", "second.hwpx"].map(|name| FolderRelativePath::parse(Path::new(name)).unwrap());
        let reads = Cell::new(0);
        let reader = |store: &WorkspaceStore, workspace, folder, path: &FolderRelativePath| {
            assert!(selected.contains(path));
            reads.set(reads.get() + 1);
            store.read_linked_original_snapshot(workspace, folder, path)
        };
        let mut session = NativeSources::new(&store, workspace, store.state().revision(), folder, selected.to_vec()).unwrap();
        assert!(session.search(&mut foreign, &reader, "합성 근거", false).is_err());
        assert_eq!(reads.get(), 0);
        let start = Instant::now();
        let old = session.search(&mut store, &reader, "합성 근거", false).unwrap().citations;
        let cold_us = start.elapsed().as_micros();
        assert_eq!(old.len(), 2);
        let start = Instant::now();
        let unchanged = session.search(&mut store, &reader, "합성 근거", false).unwrap().citations;
        let warm_us = start.elapsed().as_micros();
        assert_eq!(old, unchanged);
        assert_eq!(reads.get(), 4);

        // Only a diagnostic SHA receipt survives the reopened session, never text or citation IDs.
        let receipt = scratch.path().join("explicit-refresh-digests.json");
        let previous: Vec<_> = session.slots.iter().map(|slot| slot.digest).collect();
        std::fs::write(&receipt, serde_json::to_vec(&previous).unwrap()).unwrap();
        let approved_source = session.into_selection(old[0].clone()).unwrap();
        let model = ModelSelection::openai("synthetic-recheck".into()).unwrap();
        assert!(crate::reference_approval::review_native::<std::io::Error>(
            &mut foreign, &approved_source, &model, |_| panic!("wrong profile reached approval")).is_err());
        drop(store);

        write(&first, "합성 근거 현재 30");
        std::fs::remove_file(&second).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let previous: Vec<Option<[u8; 32]>> = serde_json::from_slice(&std::fs::read(receipt).unwrap()).unwrap();
        let mut reopened = NativeSources::new(&store, workspace, store.state().revision(), folder, selected.to_vec()).unwrap();
        assert!(reopened.read(&old[0]).is_err());
        let start = Instant::now();
        let current = reopened.search(&mut store, &reader, "합성 근거", false).unwrap().citations;
        let reopened_us = start.elapsed().as_micros();
        assert_eq!(reads.get(), 6);
        assert_eq!(current.len(), 1);
        assert_eq!(reopened.slots.iter().zip(previous).filter(|(now, before)| now.digest != *before).count(), 2);
        assert_eq!(reopened.slots.iter().filter(|slot| slot.digest.is_none()).count(), 1);
        assert!(reopened.read(&old[0]).is_err());
        assert!(reopened.search(&mut store, &reader, "이전", false).unwrap().citations.is_empty());
        assert!(crate::reference_approval::review_native::<std::io::Error>(
            &mut store, &approved_source, &model, |_| panic!("changed original reached approval")).is_err());

        write(&second, "합성 근거 복구 40");
        let current = reopened.search(&mut store, &reader, "합성 근거", false).unwrap().citations;
        assert_eq!(current.len(), 2);
        assert_eq!(reopened.read(&current[0]).unwrap().0, "first.hwp");
        assert_eq!(reopened.read(&current[1]).unwrap().0, "second.hwpx");
        assert!(reopened.read(&old[1]).is_err());
        let current_source = reopened.into_selection(current[1].clone()).unwrap();
        assert!(crate::reference_approval::review_native::<std::io::Error>(
            &mut store, &current_source, &model, |review| Ok(Some(review.approve()))).unwrap().is_some());
        println!("selected=2 fixture_bytes={fixture_bytes} changed=1 deleted=1 restored=1 cross_profile_reads=0 cold_reads=2 warm_reads=2 reopened_reads=2 cold_us={cold_us} warm_us={warm_us} reopened_us={reopened_us}");
    }

    #[test]
    fn linked_cancelled_search_reopens_with_only_current_sources() {
        let scratch = tempfile::tempdir().unwrap();
        let linked = scratch.path().join("linked");
        std::fs::create_dir(&linked).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 검색 취소" }).unwrap()
        else { panic!("workspace") };
        let folder = store.attach_folder(workspace, &linked).unwrap();
        let revision = store.state().revision();
        let stable = linked.join("stable.hwp");
        let changed = linked.join("changed.hwpx");
        write(&stable, "합성 근거 유지 10");
        write(&changed, "합성 근거 이전 20");
        let stable_bytes = std::fs::read(&stable).unwrap();
        let paths = ["stable.hwp", "changed.hwpx"].map(|name| FolderRelativePath::parse(Path::new(name)).unwrap());
        let reader = |store: &WorkspaceStore, owner, root, path: &FolderRelativePath| {
            assert_eq!((owner, root), (workspace, folder));
            assert!(paths.contains(path));
            store.read_linked_original_snapshot(owner, root, path)
        };

        let old = {
            let mut session = NativeSources::new(&store, workspace, revision, folder, paths.to_vec()).unwrap();
            let hits = session.search(&mut store, &reader, "합성 근거", false).unwrap().citations;
            assert_eq!(hits.len(), 2);
            std::fs::remove_file(&changed).unwrap();
            assert_eq!(session.search(&mut store, &reader, "합성 근거", false).unwrap().citations, [hits[0].clone()]);
            assert!(session.preview(&mut store, &reader, &hits[1]).is_err());
            // Cancel discards the local search session without returning a selection.
            hits
        };
        assert_eq!(store.state().revision(), revision);

        let mut reopened = NativeSources::new(&store, workspace, revision, folder, paths.to_vec()).unwrap();
        let hits = reopened.search(&mut store, &reader, "합성 근거", false).unwrap().citations;
        assert_eq!(hits.len(), 1);
        assert_eq!(reopened.read(&hits[0]).unwrap().0, "stable.hwp");
        write(&changed, "합성 근거 재추가 30");
        let hits = reopened.search(&mut store, &reader, "합성 근거", false).unwrap().citations;
        assert_eq!(hits.len(), 2);
        assert_eq!(reopened.read(&hits[0]).unwrap().0, "stable.hwp");
        assert_eq!(reopened.read(&hits[1]).unwrap().0, "changed.hwpx");
        for citation in old {
            assert!(reopened.preview(&mut store, &reader, &citation).is_err());
        }
        assert!(reopened.search(&mut store, &reader, "이전 20", false).unwrap().citations.is_empty());
        let current = reopened.search(&mut store, &reader, "재추가 30", false).unwrap().citations;
        assert_eq!(current.len(), 1);
        assert_eq!(reopened.preview(&mut store, &reader, &current[0]).unwrap(), "재추가 30");
        assert_eq!(store.state().revision(), revision);
        assert_eq!(std::fs::read(stable).unwrap(), stable_bytes);
    }

    #[test]
    fn linked_refresh_stops_after_a_read_switches_the_active_workspace() {
        let scratch = tempfile::tempdir().unwrap();
        let linked = scratch.path().join("linked");
        std::fs::create_dir(&linked).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(other) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap()
        else { panic!("workspace") };
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "선택 업무" }).unwrap()
        else { panic!("workspace") };
        let folder = store.attach_folder(workspace, &linked).unwrap();
        for name in ["first.hwp", "second.hwpx", "excluded.hwp"] {
            write(&linked.join(name), "합성 근거 이전 값");
        }
        let paths = ["first.hwp", "second.hwpx"].map(|name| FolderRelativePath::parse(Path::new(name)).unwrap());
        let mut sources = NativeSources::new(&store, workspace, store.state().revision(), folder, paths.to_vec()).unwrap();
        let opened = |store: &WorkspaceStore, owner, root, path: &FolderRelativePath| {
            assert!(paths.contains(path));
            store.read_linked_original_snapshot(owner, root, path)
        };
        let original = sources.search(&mut store, &opened, "합성 근거", false).unwrap().citations;
        assert_eq!(original.len(), 2);
        write(&linked.join("first.hwp"), "합성 근거 새 값");
        let reads = Cell::new(0);
        let competing = RefCell::new(WorkspaceStore::open(scratch.path()).unwrap());
        let interrupted = |store: &WorkspaceStore, owner, root, path: &FolderRelativePath| {
            reads.set(reads.get() + 1);
            let result = opened(store, owner, root, path);
            if reads.get() == 1 {
                competing.borrow_mut().apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
            }
            result
        };
        assert!(sources.search(&mut store, &interrupted, "합성 근거", false).is_err());
        assert_eq!(reads.get(), 1);
        assert_eq!(store.state().active_workspace(), Some(other));
        assert!(sources.preview(&mut store, &interrupted, &original[0]).is_err());
        assert_eq!(reads.get(), 1);
        assert_eq!(sources.read(&original[0]).unwrap().0, "first.hwp");
        assert_eq!(sources.read(&original[1]).unwrap().0, "second.hwpx");
    }

    #[test]
    fn linked_read_only_profile_revalidates_after_repeated_searches_and_process_restart() {
        use std::{fs, os::windows::fs::OpenOptionsExt, process::Command};

        const PROFILE: &str = "JUEONY_N035_SYNTHETIC_READ_ONLY_RESTART";
        let paths = ["changed.hwp", "neighbor.hwpx"]
            .map(|name| FolderRelativePath::parse(Path::new(name)).unwrap());
        let reader = |store: &WorkspaceStore, workspace, folder, path: &FolderRelativePath| {
            assert!(paths.contains(path), "read outside the selection");
            store.read_linked_original_snapshot(workspace, folder, path)
        };
        if let Some(profile) = std::env::var_os(PROFILE) {
            let mut store = WorkspaceStore::open(Path::new(&profile)).unwrap();
            let state = store.state();
            let workspace = state.active_workspace().unwrap();
            let scope = state.workspace(workspace).unwrap();
            assert_eq!(scope.name(), "합성 업무 태그");
            let [folder] = scope.linked_folders() else { panic!("one folder") };
            let mut sources = NativeSources::new(&store, workspace, state.revision(), folder.id(), paths.to_vec()).unwrap();
            let current = sources.search(&mut store, &reader, "재시작 이후", false).unwrap().citations;
            assert_eq!(current.len(), 1);
            assert_eq!(sources.read(&current[0]).unwrap().0, "changed.hwp");
            assert!(sources.search(&mut store, &reader, "처음 원문", false).unwrap().citations.is_empty());
            assert!(sources.search(&mut store, &reader, "이웃 표식", false).unwrap().citations.is_empty());
            println!("restarted profile: only current source visible");
            return;
        }

        let scratch = tempfile::tempdir().unwrap();
        let profile = scratch.path().join("profile");
        let linked = scratch.path().join("linked");
        fs::create_dir(&profile).unwrap();
        fs::create_dir(&linked).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무 태그" }).unwrap()
        else { panic!("workspace") };
        let folder = store.attach_folder(workspace, &linked).unwrap();
        let revision = store.state().revision();
        let changed = linked.join("changed.hwp");
        let neighbor = linked.join("neighbor.hwpx");
        write(&changed, "공통 처음 원문");
        write(&neighbor, "공통 이웃 표식");
        let snapshot_path = profile.join("workspaces.json");
        let before = fs::read(&snapshot_path).unwrap();
        let snapshot_guard = fs::OpenOptions::new().read(true).share_mode(1).open(&snapshot_path).unwrap();
        let _write_lock_guard = fs::OpenOptions::new().read(true).share_mode(1).open(profile.join("workspaces.lock")).unwrap();
        assert!(fs::OpenOptions::new().write(true).open(&snapshot_path).is_err());
        assert!(store.apply(WorkspaceCommand::RenameWorkspace { workspace, name: "쓰면 안 됨" }).is_err());

        let mut sources = NativeSources::new(&store, workspace, revision, folder, paths.to_vec()).unwrap();
        let initial = sources.search(&mut store, &reader, "공통", false).unwrap().citations;
        assert_eq!(initial.len(), 2);
        for _ in 0..32 {
            assert_eq!(sources.search(&mut store, &reader, "공통", false).unwrap().citations, initial);
        }
        write(&changed, "공통 바뀐 원문");
        let modified = sources.search(&mut store, &reader, "공통", false).unwrap().citations;
        assert_ne!(modified[0], initial[0]);
        assert_eq!(modified[1], initial[1]);
        assert!(sources.read(&initial[0]).is_err());
        let parked = changed.with_extension("parked");
        fs::rename(&changed, &parked).unwrap();
        fs::copy(&parked, &changed).unwrap();
        let replaced = sources.search(&mut store, &reader, "공통", false).unwrap().citations;
        assert_ne!(replaced[0], modified[0]);
        assert_eq!(replaced[1], initial[1]);
        assert!(sources.read(&modified[0]).is_err());
        assert_eq!(sources.read(&replaced[1]).unwrap().0, "neighbor.hwpx");
        assert_eq!(store.state().revision(), revision);

        drop(sources);
        drop(store);
        write(&changed, "공통 재시작 이후");
        fs::remove_file(&neighbor).unwrap();
        let output = Command::new(std::env::current_exe().unwrap())
            .arg("linked_read_only_profile_revalidates_after_repeated_searches_and_process_restart")
            .args(["--nocapture", "--test-threads=1"]).env(PROFILE, &profile).output().unwrap();
        assert!(output.status.success(), "{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        assert!(String::from_utf8_lossy(&output.stdout).contains("restarted profile: only current source visible"));
        assert_eq!(fs::read(&snapshot_path).unwrap(), before);
        drop(snapshot_guard);
        println!("32 repeated searches; profile writes blocked; child process revalidated modified and deleted sources");
    }

    #[test]
    fn linked_single_source_reopen_rechecks_metadata_without_overwriting_newer_settings() {
        use std::fs;
        use jueony_editor_native::workspaces::WorkspaceStoreError;

        let scratch = tempfile::tempdir().unwrap();
        let profile = scratch.path().join("profile");
        let linked = scratch.path().join("linked");
        fs::create_dir(&profile).unwrap();
        fs::create_dir(&linked).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap()
        else { panic!("workspace") };
        let folder = store.attach_folder(workspace, &linked).unwrap();
        let revision = store.state().revision();
        let source = linked.join("selected.hwpx");
        write(&source, "검증 원문 전");
        write(&linked.join("excluded.hwp"), "검증 미선택 원문");
        let path = FolderRelativePath::parse(Path::new("selected.hwpx")).unwrap();
        let reads = Cell::new(0);
        let reader = |store: &WorkspaceStore, owner, root, selected: &FolderRelativePath| {
            assert_eq!((owner, root, selected), (workspace, folder, &path));
            reads.set(reads.get() + 1);
            store.read_linked_original_snapshot(owner, root, selected)
        };
        let (identity, digest, old) = {
            let mut session = NativeSources::new(&store, workspace, revision, folder, vec![path.clone()]).unwrap();
            let hits = session.search(&mut store, &reader, "검증", false).unwrap().citations;
            assert_eq!(hits.len(), 1);
            (session.slots[0].identity, session.slots[0].digest, hits[0].clone())
        };
        assert_eq!(reads.get(), 1);
        drop(store);

        let parked = source.with_extension("parked");
        fs::rename(&source, &parked).unwrap();
        fs::copy(&parked, &source).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let mut competing = WorkspaceStore::open(&profile).unwrap();
        let mut stale_session = NativeSources::new(&store, workspace, revision, folder, vec![path.clone()]).unwrap();
        assert!(stale_session.read(&old).is_err());
        assert!(stale_session.slots[0].identity.is_none());
        assert!(stale_session.slots[0].digest.is_none());
        competing.apply(WorkspaceCommand::RenameWorkspace { workspace, name: "경쟁 저장 결과" }).unwrap();
        assert!(matches!(store.apply(WorkspaceCommand::RenameWorkspace { workspace, name: "오래된 저장" }),
            Err(WorkspaceStoreError::StaleState)));
        let saved = fs::read(profile.join("workspaces.json")).unwrap();
        assert!(stale_session.search(&mut store, &reader, "검증", false).is_err());
        assert_eq!(reads.get(), 1);

        let mut new_session = NativeSources::new(&store, workspace, store.state().revision(), folder, vec![path.clone()]).unwrap();
        let hits = new_session.search(&mut store, &reader, "검증", false).unwrap().citations;
        assert_eq!(hits.len(), 1);
        assert_eq!(new_session.slots[0].digest, digest);
        assert_ne!(new_session.slots[0].identity, identity);
        assert!(new_session.read(&old).is_err());
        assert_eq!(new_session.read(&hits[0]).unwrap().0, "selected.hwpx");
        fs::remove_file(&source).unwrap();
        assert!(new_session.search(&mut store, &reader, "검증", false).unwrap().citations.is_empty());
        assert!(new_session.read(&hits[0]).is_err());
        assert_eq!(reads.get(), 3);
        assert_eq!(store.state().workspace(workspace).unwrap().name(), "경쟁 저장 결과");
        assert_eq!(fs::read(profile.join("workspaces.json")).unwrap(), saved);
        println!("one selected read per valid search; stale save and stale index rejected");
    }

    #[test]
    fn linked_question_ranks_explicit_editions_and_expires_superseded_generations() {
        let scratch = tempfile::tempdir().unwrap();
        let linked = scratch.path().join("linked");
        std::fs::create_dir(&linked).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(other) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "타 합성 업무" }).unwrap()
        else { panic!("workspace") };
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 판본 업무" }).unwrap()
        else { panic!("workspace") };
        let folder = store.attach_folder(workspace, &linked).unwrap();
        let files = [
            ("archive.hwpx", "발행일: 2026-10-01 | 버전: 3", "전시관 환기 공사 완료 예정일은 2026-10-24이다."),
            ("latest.hwp", "발행일: 2026-10-01 | 버전: 2 | 상태: superseded", "전시관 환기 공사 완료 예정일은 2026-10-17이다."),
            ("draft.hwpx", "발행일: 2026-10-01", "전시관 환기 공사 완료 예정일은 추후 공지한다."),
        ];
        let save = |name: &str, metadata: &str, body: &str| {
            use jueony_editor_native::TextPosition;
            let path = linked.join(name);
            let mut editor = open();
            let blank = editor.create_document().unwrap();
            let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
            let version = editor.paste_body(blank, at, at, &format!("{metadata}\n{body}")).unwrap().version;
            std::fs::write(&path, editor.encode_document(version, path_format(&path).unwrap()).unwrap()).unwrap();
        };
        for (name, metadata, body) in files { save(name, metadata, body); }
        let paths = files.map(|(name, _, _)| FolderRelativePath::parse(Path::new(name)).unwrap());
        let reads = Cell::new(0);
        let reader = |store: &WorkspaceStore, owner, root, path: &FolderRelativePath| {
            assert_eq!((owner, root), (workspace, folder));
            assert!(paths.contains(path));
            reads.set(reads.get() + 1);
            store.read_linked_original_snapshot(owner, root, path)
        };
        let revision = store.state().revision();
        let mut all = NativeSources::new(&store, workspace, revision, folder, paths.to_vec()).unwrap();
        let latest = "전시관 환기 공사 최신 완료 예정일";
        let current = all.search(&mut store, &reader, latest, true).unwrap().citations.remove(0);
        assert_eq!(all.read(&current).unwrap(), (files[0].0, files[0].2));
        let unqualified = all.search(&mut store, &reader, "전시관 환기 공사 완료 예정일", true).unwrap();
        assert_eq!(all.read(&unqualified.citations[0]).unwrap(), (files[0].0, files[0].2));
        assert!(unqualified.citations.iter().all(|hit| all.read(hit).unwrap().0 != files[1].0));
        let old = all.search(&mut store, &reader, "전시관 환기 공사 이전 완료 예정일", true).unwrap().citations.remove(0);
        assert_eq!(all.read(&old).unwrap(), (files[1].0, files[1].2));
        assert!(all.search(&mut store, &reader, "수장고 소방 공사 최신 완료 예정일", true)
            .unwrap().citations.is_empty());
        let mut draft = NativeSources::new(&store, workspace, revision, folder, vec![paths[2].clone()]).unwrap();
        assert!(draft.search(&mut store, &reader, latest, true).unwrap().citations.is_empty());
        assert_eq!(draft.search(&mut store, &reader, "완료 예정일", false).unwrap().citations.len(), 1);

        let changed = "전시관 환기 공사 완료 예정일은 2026-10-28이다.";
        save(files[0].0, files[0].1, changed);
        let refreshed = all.search(&mut store, &reader, latest, true).unwrap().citations.remove(0);
        assert_eq!(refreshed.reference(), current.reference());
        assert_ne!(refreshed, current);
        assert!(all.read(&current).is_err());
        assert_eq!(all.read(&old).unwrap(), (files[1].0, files[1].2));
        assert_eq!(all.preview(&mut store, &reader, &refreshed).unwrap(), changed);

        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
        let before = reads.get();
        assert!(all.search(&mut store, &reader, latest, true).is_err());
        assert!(all.preview(&mut store, &reader, &refreshed).is_err());
        assert_eq!(reads.get(), before);
    }

    /// A profile with one workspace and its linked folder, for the G084 and R07 checks.
    fn linked_workspace(root: &Path) -> (WorkspaceStore, WorkspaceId, FolderId, PathBuf) {
        let linked = root.join("linked");
        let profile = root.join("profile");
        std::fs::create_dir(&linked).unwrap();
        std::fs::create_dir(&profile).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 선택 검색" }).unwrap()
        else { panic!("workspace") };
        let folder = store.attach_folder(workspace, &linked).unwrap();
        (store, workspace, folder, linked)
    }

    #[test]
    fn g084_selected_search_cites_only_the_chosen_source_and_reports_no_answer() {
        let scratch = tempfile::tempdir().unwrap();
        let (mut store, workspace, folder, linked) = linked_workspace(scratch.path());
        let text = "보일러 교체 예산 3,200만 원 🧾";
        write(&linked.join("chosen.hwpx"), text);
        // The same text in a file that was not selected is never read or cited.
        write(&linked.join("unselected.hwp"), text);
        let selected = ["chosen.hwpx", "missing.hwp"].map(|name| FolderRelativePath::parse(Path::new(name)).unwrap());
        let reads = RefCell::new(Vec::new());
        let reader = |store: &WorkspaceStore, owner, root, path: &FolderRelativePath| {
            assert!(selected.contains(path), "{path:?} was not selected");
            reads.borrow_mut().push(path.clone());
            store.read_linked_original_snapshot(owner, root, path)
        };
        let mut sources = NativeSources::new(&store, workspace, store.state().revision(), folder, selected.to_vec()).unwrap();

        let query = "교체 예산";
        let found = sources.search(&mut store, &reader, query, false).unwrap().citations;
        let [citation] = found.as_slice() else { panic!("{} citations", found.len()) };
        let start = text.find(query).unwrap();
        assert_eq!(sources.read(citation).unwrap(), ("chosen.hwpx", query));
        assert_eq!(citation.location(), DocumentSourceLocation::Body(Paragraph { section: 0, index: 0 }));
        assert_eq!(citation_location(citation), format!("1구역 본문 1번째 문단 · UTF-8 {start}..{}", start + query.len()));
        assert_eq!(sources.preview(&mut store, &reader, citation).unwrap(), query);
        assert_eq!(sources.unavailable_count(), 1, "the missing selected file is reported, not replaced");

        // No answer: an absent string or an unrelated question gives no citation, not an error.
        assert!(sources.search(&mut store, &reader, "냉방 예산", false).unwrap().citations.is_empty());
        assert!(sources.search(&mut store, &reader, "수장고 소방 점검 일정", true).unwrap().citations.is_empty());
        assert!(!reads.borrow().is_empty() && reads.borrow().iter().all(|path| selected.contains(path)));
    }

    #[test]
    fn g084_selected_search_refuses_an_old_citation_after_the_source_changes() {
        let scratch = tempfile::tempdir().unwrap();
        let (mut store, workspace, folder, linked) = linked_workspace(scratch.path());
        let file = linked.join("rules.hwp");
        write(&file, "승강기 점검 주기 6개월");
        let path = FolderRelativePath::parse(Path::new("rules.hwp")).unwrap();
        let reader = |store: &WorkspaceStore, owner, root, requested: &FolderRelativePath| {
            assert_eq!(requested, &path);
            store.read_linked_original_snapshot(owner, root, requested)
        };
        let mut sources = NativeSources::new(&store, workspace, store.state().revision(), folder, vec![path.clone()]).unwrap();
        let old = sources.search(&mut store, &reader, "점검 주기 6개월", false).unwrap().citations.remove(0);
        assert_eq!(sources.preview(&mut store, &reader, &old).unwrap(), "점검 주기 6개월");

        write(&file, "승강기 점검 주기 3개월");
        let stale = Err(ReferenceError::StaleCitation.to_string());
        // The changed original is caught before the old excerpt is shown or bound.
        assert_eq!(sources.preview(&mut store, &reader, &old), stale);
        assert!(sources.bind_original(&mut store, &old).is_err());

        assert!(sources.search(&mut store, &reader, "6개월", false).unwrap().citations.is_empty());
        let fresh = sources.search(&mut store, &reader, "점검 주기 3개월", false).unwrap().citations;
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].reference(), old.reference(), "the same selected source is refreshed");
        assert_ne!(fresh[0], old);
        assert_eq!(sources.read(&old).map(|(label, _)| label.to_owned()), stale);
        assert_eq!(sources.preview(&mut store, &reader, &fresh[0]).unwrap(), "점검 주기 3개월");
        assert_eq!(sources.into_selection(old).err(), stale.err());
    }

    #[test]
    fn g084_selected_search_cites_the_table_cell_of_a_whole_number_in_both_formats() {
        use jueony_editor_native::{CellParagraph, CellTextRange, ReplaceCellText, TextPosition};

        let scratch = tempfile::tempdir().unwrap();
        let (mut store, workspace, folder, linked) = linked_workspace(scratch.path());
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let body = Paragraph { section: 0, index: 0 };
        let body_text = "설비 단가 요약";
        let mut version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: body_text,
        }).unwrap();
        version = editor.insert_table(version, TextPosition { paragraph: body, byte: body_text.len() }, 2, 2).unwrap();
        let table = editor.tables(version, Paragraph { section: 0, index: 1 }).unwrap()[0];
        let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
        let total = "합계 12,480원";
        // A longer number and a decimal that only contain the queried digits are not the value.
        for (paragraph, replacement) in [
            (cell(0, 0), "품목"), (cell(0, 1), "단가 112,480원"), (cell(1, 0), "예비 12,480.5원"), (cell(1, 1), total),
        ] {
            version = editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        let number = "12,480";
        let start = total.find(number).unwrap();
        for name in ["table.hwp", "table.hwpx"] {
            let file = linked.join(name);
            std::fs::write(&file, editor.encode_document(version, path_format(&file).unwrap()).unwrap()).unwrap();
            let path = FolderRelativePath::parse(Path::new(name)).unwrap();
            let reader = |store: &WorkspaceStore, owner, root, requested: &FolderRelativePath| {
                assert_eq!(requested, &path);
                store.read_linked_original_snapshot(owner, root, requested)
            };
            let mut sources = NativeSources::new(&store, workspace, store.state().revision(), folder, vec![path.clone()]).unwrap();
            let found = sources.search(&mut store, &reader, number, false).unwrap().citations;
            let [citation] = found.as_slice() else { panic!("{name}: {} citations", found.len()) };
            assert_eq!(citation.location(), DocumentSourceLocation::Cell(cell(1, 1)), "{name}");
            assert_eq!(citation.bytes(), start..start + number.len(), "{name}");
            assert_eq!(citation_location(citation),
                format!("1구역 2번째 문단의 표 1 · 행 2 · 열 2 · 셀 문단 1 · UTF-8 {start}..{}", start + number.len()));
            assert_eq!(sources.preview(&mut store, &reader, citation).unwrap(), number);
            assert!(sources.search(&mut store, &reader, "12,481", false).unwrap().citations.is_empty(), "{name}");
        }
    }

    #[test]
    fn g084_selected_question_leaves_out_a_superseded_edition_unless_the_old_one_is_asked() {
        use jueony_editor_native::TextPosition;

        let scratch = tempfile::tempdir().unwrap();
        let (mut store, workspace, folder, linked) = linked_workspace(scratch.path());
        let files = [
            ("current.hwpx", "발행일: 2026-11-01 | 버전: 2", "본관 승강기 교체 공사 완료 예정일은 2026-12-08이다."),
            ("old.hwp", "발행일: 2026-11-01 | 버전: 1 | 상태: 구본", "본관 승강기 교체 공사 완료 예정일은 2026-12-01이다."),
        ];
        for (name, metadata, body) in files {
            let path = linked.join(name);
            let mut editor = open();
            let blank = editor.create_document().unwrap();
            let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
            let version = editor.paste_body(blank, at, at, &format!("{metadata}\n{body}")).unwrap().version;
            std::fs::write(&path, editor.encode_document(version, path_format(&path).unwrap()).unwrap()).unwrap();
        }
        let paths = files.map(|(name, _, _)| FolderRelativePath::parse(Path::new(name)).unwrap());
        let reader = |store: &WorkspaceStore, owner, root, path: &FolderRelativePath| {
            assert!(paths.contains(path));
            store.read_linked_original_snapshot(owner, root, path)
        };
        let mut sources = NativeSources::new(&store, workspace, store.state().revision(), folder, paths.to_vec()).unwrap();

        let current = sources.search(&mut store, &reader, "본관 승강기 교체 공사 완료 예정일", true).unwrap().citations;
        assert!(!current.is_empty());
        assert_eq!(sources.read(&current[0]).unwrap(), (files[0].0, files[0].2));
        assert!(current.iter().all(|hit| sources.read(hit).unwrap().0 != files[1].0), "the old edition is not cited");
        let old = sources.search(&mut store, &reader, "본관 승강기 교체 공사 이전 완료 예정일", true).unwrap().citations;
        assert_eq!(sources.read(&old[0]).unwrap(), (files[1].0, files[1].2));
        assert!(sources.search(&mut store, &reader, "수장고 소방 공사 최신 완료 예정일", true).unwrap().citations.is_empty());
    }

    #[test]
    fn r07_linked_search_reads_only_the_active_workspace_folder() {
        let scratch = tempfile::tempdir().unwrap();
        let (mut store, owner, folder, linked) = linked_workspace(scratch.path());
        let foreign_linked = scratch.path().join("foreign");
        std::fs::create_dir(&foreign_linked).unwrap();
        let WorkspaceChange::WorkspaceCreated(foreign) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 타 업무" }).unwrap()
        else { panic!("workspace") };
        let foreign_folder = store.attach_folder(foreign, &foreign_linked).unwrap();
        write(&linked.join("기준.hwpx"), "업무 기준 12,000");
        write(&foreign_linked.join("기준.hwpx"), "업무 기준 34,000");
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: owner }).unwrap();
        let path = FolderRelativePath::parse(Path::new("기준.hwpx")).unwrap();
        // A folder of another workspace cannot be read through this workspace.
        assert!(store.read_linked_original_snapshot(owner, foreign_folder, &path).is_err());

        let reads = RefCell::new(Vec::new());
        let reader = |store: &WorkspaceStore, workspace, root, requested: &FolderRelativePath| {
            reads.borrow_mut().push((workspace, root));
            store.read_linked_original_snapshot(workspace, root, requested)
        };
        let mut sources = NativeSources::new(&store, owner, store.state().revision(), folder, vec![path.clone()]).unwrap();
        let found = sources.search(&mut store, &reader, "업무 기준", false).unwrap().citations;
        assert_eq!(found.len(), 1);
        assert_eq!(sources.preview(&mut store, &reader, &found[0]).unwrap(), "업무 기준");
        assert!(sources.search(&mut store, &reader, "34,000", false).unwrap().citations.is_empty(),
            "the same file name in another workspace is out of scope");
        assert!(sources.search(&mut store, &reader, "냉방 예산", true).unwrap().citations.is_empty());
        assert!(reads.borrow().iter().all(|&read| read == (owner, folder)));

        // After a switch the earlier selection stops before reading anything.
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: foreign }).unwrap();
        let before = reads.borrow().len();
        assert!(sources.search(&mut store, &reader, "업무 기준", false).is_err());
        assert!(sources.preview(&mut store, &reader, &found[0]).is_err());
        assert_eq!(reads.borrow().len(), before);
        let mut other = NativeSources::new(&store, foreign, store.state().revision(), foreign_folder, vec![path]).unwrap();
        assert_eq!(other.search(&mut store, &reader, "34,000", false).unwrap().citations.len(), 1);
        assert!(other.read(&found[0]).is_err(), "a citation from another workspace is refused");
    }

    #[test]
    fn r07_an_open_unsaved_tab_is_searched_instead_of_its_saved_file() {
        use jueony_editor_native::reference_open_snapshot::OpenReferenceSnapshot;

        let scratch = tempfile::tempdir().unwrap();
        let (mut store, workspace, folder, linked) = linked_workspace(scratch.path());
        let file = linked.join("열림.hwpx");
        write(&file, "SAVED 12,000");
        let path = FolderRelativePath::parse(Path::new("열림.hwpx")).unwrap();
        let mut editor = open();
        let opened = editor.open_file(file.clone()).unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let live = editor.replace_text(ReplaceText {
            version: opened, range: TextRange { paragraph, bytes: 0.."SAVED 12,000".len() }, replacement: "LIVE 34,000",
        }).unwrap();
        let revision = store.state().revision();
        let snapshot = OpenReferenceSnapshot::capture(&mut store, workspace, revision, folder, &path, 1, &editor, live, &file)
            .unwrap().expect("the open tab is the selected file");
        assert_eq!(snapshot.find("LIVE 34,000").unwrap().citations.len(), 1);
        assert!(snapshot.find("SAVED 12,000").unwrap().citations.is_empty());

        // A search that does not use the open tab reads the saved file.
        let reader = |store: &WorkspaceStore, owner, root, requested: &FolderRelativePath| {
            store.read_linked_original_snapshot(owner, root, requested)
        };
        let mut disk = NativeSources::new(&store, workspace, revision, folder, vec![path.clone()]).unwrap();
        assert_eq!(disk.search(&mut store, &reader, "SAVED 12,000", false).unwrap().citations.len(), 1);
        assert!(disk.search(&mut store, &reader, "LIVE 34,000", false).unwrap().citations.is_empty());

        // Another selected name is not this tab, and the snapshot stays bound to its tab and version.
        let other = FolderRelativePath::parse(Path::new("다른.hwpx")).unwrap();
        assert!(OpenReferenceSnapshot::capture(&mut store, workspace, revision, folder, &other, 1, &editor, live, &file)
            .unwrap().is_none());
        assert!(snapshot.verify(&mut store, 1, &editor, live).is_ok());
        assert!(snapshot.verify(&mut store, 2, &editor, live).is_err());
        assert!(snapshot.verify(&mut store, 1, &editor, opened).is_err());
        // A replaced original refuses the open-tab source as well.
        let bytes = std::fs::read(&file).unwrap();
        std::fs::rename(&file, file.with_extension("parked")).unwrap();
        std::fs::write(&file, &bytes).unwrap();
        assert!(snapshot.verify(&mut store, 1, &editor, live).is_err());
        assert_eq!(editor.paragraph(live, paragraph).unwrap(), "LIVE 34,000");
    }

    #[test]
    fn r07_an_approved_table_cell_citation_is_rechecked_against_its_original_before_it_leaves() {
        use jueony_editor_native::{CellParagraph, CellTextRange, ReplaceCellText, TextPosition};
        use crate::reference_approval::check_reference_source;

        let scratch = tempfile::tempdir().unwrap();
        let (mut store, workspace, folder, linked) = linked_workspace(scratch.path());
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let body = Paragraph { section: 0, index: 0 };
        let mut version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: "검사 결과",
        }).unwrap();
        version = editor.insert_table(version, TextPosition { paragraph: body, byte: "검사 결과".len() }, 1, 2).unwrap();
        let table = editor.tables(version, Paragraph { section: 0, index: 1 }).unwrap()[0];
        let cell = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "합격 34,000",
        }).unwrap().version;
        let file = linked.join("결과.hwpx");
        let original = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
        std::fs::write(&file, &original).unwrap();

        let path = FolderRelativePath::parse(Path::new("결과.hwpx")).unwrap();
        let reader = |store: &WorkspaceStore, owner, root, requested: &FolderRelativePath| {
            store.read_linked_original_snapshot(owner, root, requested)
        };
        let mut sources = NativeSources::new(&store, workspace, store.state().revision(), folder, vec![path]).unwrap();
        let citation = sources.search(&mut store, &reader, "34,000", false).unwrap().citations.remove(0);
        assert_eq!(citation.location(), DocumentSourceLocation::Cell(cell));
        assert_eq!(citation_location(&citation),
            format!("1구역 2번째 문단의 표 1 · 행 1 · 열 2 · 셀 문단 1 · UTF-8 {}..{}", "합격 ".len(), "합격 34,000".len()));
        let selection = sources.into_selection(citation).unwrap();
        assert_eq!(selection.citation.location(), DocumentSourceLocation::Cell(cell));
        assert!(check_reference_source(&mut store, &selection).is_ok());

        // Changed text on disk refuses the approved citation; the same bytes written back pass again.
        write(&file, "다른 결과");
        assert!(check_reference_source(&mut store, &selection).is_err());
        std::fs::write(&file, &original).unwrap();
        assert!(check_reference_source(&mut store, &selection).is_ok());
        // A later workspace state refuses it even with unchanged bytes.
        store.apply(WorkspaceCommand::CreateThread { workspace, title: "다른 채팅" }).unwrap();
        assert!(check_reference_source(&mut store, &selection).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), original);
    }
}
