use super::*;
use jueony_editor_native::workspaces::{LinkedDocumentHold, LinkedFolderChangeHint, LinkedFolderObserver};
use std::{
    sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc::{self, Receiver, TryRecvError}},
    thread,
    time::Duration,
};

pub(in super::super) struct PendingWatch {
    receiver: Receiver<LinkedFolderChangeHint>,
    cancelled: Arc<AtomicBool>,
    scope_lost: Arc<AtomicBool>,
}

pub(in super::super) enum WatchUpdate {
    Idle,
    Hint(u64),
    Unavailable,
    ScopeLost,
}

impl PendingWatch {
    pub(in super::super) fn start(
        profile: PathBuf, workspace: WorkspaceId, revision: u64, folder: FolderId,
        selected: Vec<FolderRelativePath>, generation: u64,
    ) -> std::io::Result<Self> {
        let (send, receiver) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let scope_lost = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let revoked = scope_lost.clone();
        thread::Builder::new().name("linked-reference-watch".into()).spawn(move || {
            if stop.load(Ordering::Acquire) { return; }
            let Ok(mut store) = WorkspaceStore::open(&profile) else { return };
            if stop.load(Ordering::Acquire) { return; }
            let watch = LinkedFolderObserver::open(&mut store, workspace, revision, folder, &selected, generation);
            if let Ok(mut watch) = watch {
                while !stop.load(Ordering::Acquire) {
                    match watch.wait_hint(&mut store, generation, Duration::from_millis(100)) {
                        Ok(Some(hint)) if !stop.load(Ordering::Acquire) => {
                            if matches!(send.try_send(hint), Err(mpsc::TrySendError::Disconnected(_))) {
                                return;
                            }
                        }
                        Ok(_) => {}
                        Err(_) => break,
                    }
                }
            }
            if !stop.load(Ordering::Acquire) && store.refresh().is_ok() {
                let state = store.state();
                revoked.store(state.revision() != revision || state.active_workspace() != Some(workspace)
                    || state.linked_folder(workspace, folder).is_none(), Ordering::Release);
            }
        })?;
        Ok(Self { receiver, cancelled, scope_lost })
    }

    pub(in super::super) fn update(&self) -> WatchUpdate {
        if self.scope_lost.load(Ordering::Acquire) { return WatchUpdate::ScopeLost; }
        match self.receiver.try_recv() {
            Ok(hint) => WatchUpdate::Hint(hint.generation),
            Err(TryRecvError::Empty) => WatchUpdate::Idle,
            Err(TryRecvError::Disconnected) if self.scope_lost.load(Ordering::Acquire) =>
                WatchUpdate::ScopeLost,
            Err(TryRecvError::Disconnected) => WatchUpdate::Unavailable,
        }
    }
}

impl Drop for PendingWatch {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in super::super) struct FileStamp(LinkedFileIdentity, [u8; 32]);

impl FileStamp {
    fn from_bytes(bytes: &[u8], identity: LinkedFileIdentity) -> Self {
        Self(identity, Sha256::digest(bytes).into())
    }

    pub(in super::super) fn from_fingerprint((identity, digest): (LinkedFileIdentity, [u8; 32])) -> Self {
        Self(identity, digest)
    }
}

pub(in super::super) const MAX_AUTO_SOURCES: usize = 3;
const AUTO_READ_BYTES: u64 = 64 * 1024 * 1024;
pub(in super::super) type SelectionStamp = [Option<FileStamp>; MAX_AUTO_SOURCES];

fn automatic_budget(count: usize) -> Option<u64> {
    (count == MAX_AUTO_SOURCES).then_some(AUTO_READ_BYTES)
}

pub(in super::super) struct PendingProbe {
    receiver: Receiver<Result<SelectionStamp, String>>,
    cancelled: Arc<AtomicBool>,
}

impl PendingProbe {
    pub(in super::super) fn start(sources: &NativeSources) -> Result<(Self, SelectionStamp), String> {
        Self::start_with_workbook(sources, None)
    }

    pub(in super::super) fn start_with_workbook(
        sources: &NativeSources, workbook: Option<(&FolderRelativePath, FileStamp)>,
    ) -> Result<(Self, SelectionStamp), String> {
        let count = sources.slots.len() + usize::from(workbook.is_some());
        if !(1..=MAX_AUTO_SOURCES).contains(&count) {
            return Err(ReferenceError::UnknownReference.to_string());
        }
        let profile = sources.profile.clone();
        let (workspace, revision, folder) = (sources.workspace, sources.revision, sources.folder);
        let mut paths: Vec<_> = sources.slots.iter().map(|source| source.path.clone()).collect();
        let mut indexed = [None; MAX_AUTO_SOURCES];
        for (stamp, source) in indexed.iter_mut().zip(&sources.slots) {
            *stamp = source.identity.zip(source.digest).map(|(identity, digest)| FileStamp(identity, digest));
        }
        if let Some((path, stamp)) = workbook {
            indexed[paths.len()] = Some(stamp);
            paths.push(path.clone());
        }
        let (sender, receiver) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&cancelled);
        thread::Builder::new().name("linked-reference-probe".into()).spawn(move || {
            let result = (|| {
                let mut store = WorkspaceStore::open(&profile).map_err(|error| error.to_string())?;
                let mut stamps = [None; MAX_AUTO_SOURCES];
                let mut budget = automatic_budget(paths.len());
                for (stamp, path) in stamps.iter_mut().zip(&paths) {
                    super::check_scope(&profile, workspace, revision, &mut store)?;
                    if stop.load(Ordering::Acquire) { return Ok(stamps); }
                    *stamp = match store.read_linked_original_held_with_budget(workspace, folder, path, budget.as_mut()) {
                        Ok((bytes, identity, _)) => Some(FileStamp::from_bytes(&bytes, identity)),
                        Err(error @ LinkedFolderError::AutomaticReadBudgetExceeded) => return Err(error.to_string()),
                        Err(_) => None,
                    };
                }
                super::check_scope(&profile, workspace, revision, &mut store)?;
                Ok(stamps)
            })();
            if !stop.load(Ordering::Acquire) { let _ = sender.send(result); }
        }).map_err(|error| error.to_string())?;
        Ok((Self { receiver, cancelled }, indexed))
    }

    pub(in super::super) fn try_finish(&self) -> Option<Result<SelectionStamp, String>> {
        match self.receiver.try_recv() {
            Ok(completion) => Some(completion),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("참고 자료 상태 확인이 종료됐습니다.".into())),
        }
    }

    pub(in super::super) fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

impl Drop for PendingProbe {
    fn drop(&mut self) {
        self.cancel();
    }
}

pub(in super::super) struct PendingSearch {
    receiver: Receiver<Result<PreparedSearch, String>>,
    cancelled: Arc<AtomicBool>,
}

pub(in super::super) struct PreparedSearch {
    generation: u64,
    sources: NativeSources,
    matches: ReferenceMatches,
    holds: Vec<LinkedDocumentHold>,
    pub(in super::super) mixed: Option<MixedResults>,
}

pub(in super::super) struct MixedSearch {
    pub(in super::super) paths: Vec<FolderRelativePath>,
    pub(in super::super) cached: Option<office::Sources>,
}

pub(in super::super) struct MixedResults {
    pub(in super::super) sources: office::Sources,
    pub(in super::super) rows: Vec<(String, SearchCitation)>,
    pub(in super::super) more: bool,
}

impl PendingSearch {
    pub(in super::super) fn start(
        sources: NativeSources, generation: u64, query: String, question: bool,
        stable: Option<SelectionStamp>,
        reader: impl Fn(&WorkspaceStore, WorkspaceId, FolderId, &FolderRelativePath)
            -> Result<(Vec<u8>, LinkedFileIdentity), LinkedFolderError> + Send + 'static,
    ) -> Result<Self, String> {
        Self::start_with_excel(sources, generation, query, question, stable, reader, None)
    }

    pub(in super::super) fn start_with_excel(
        mut sources: NativeSources, generation: u64, query: String, question: bool,
        stable: Option<SelectionStamp>,
        reader: impl Fn(&WorkspaceStore, WorkspaceId, FolderId, &FolderRelativePath)
            -> Result<(Vec<u8>, LinkedFileIdentity), LinkedFolderError> + Send + 'static,
        mixed: Option<MixedSearch>,
    ) -> Result<Self, String> {
        let count = sources.slots.len();
        let total = count + mixed.as_ref().map_or(0, |job| job.paths.len());
        if count == 0 || (stable.is_some() && (total > MAX_AUTO_SOURCES
            || mixed.as_ref().is_some_and(|job| job.paths.len() != 1 || job.cached.is_none())))
        {
            return Err(ReferenceError::UnknownReference.to_string());
        }
        let (sender, receiver) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&cancelled);
        thread::Builder::new().name("linked-reference-search".into()).spawn(move || {
            let result = (|| {
                let mut store = WorkspaceStore::open(&sources.profile).map_err(|error| error.to_string())?;
                let position = Cell::new(0);
                let unstable = Cell::new(false);
                let exhausted = Cell::new(false);
                let budget = RefCell::new(stable.and_then(|_| automatic_budget(total)));
                let result = sources.search(&mut store, &|store, scope, folder, path| {
                    if stop.load(Ordering::Acquire) || exhausted.get() {
                        return Err(LinkedFolderError::Io(std::io::ErrorKind::Interrupted.into()));
                    }
                    let snapshot = if let Some(remaining) = budget.borrow_mut().as_mut() {
                        store.read_linked_original_held_with_budget(scope, folder, path, Some(remaining))
                            .map(|(bytes, identity, _)| (bytes, identity))
                    } else {
                        reader(store, scope, folder, path)
                    };
                    if matches!(snapshot, Err(LinkedFolderError::AutomaticReadBudgetExceeded)) {
                        exhausted.set(true);
                        return snapshot;
                    }
                    if stop.load(Ordering::Acquire) {
                        return Err(LinkedFolderError::Io(std::io::ErrorKind::Interrupted.into()));
                    }
                    let index = position.get();
                    position.set(index + 1);
                    if let Some(expected) = stable
                        && snapshot.as_ref().ok().map(|(bytes, identity)| FileStamp::from_bytes(bytes, *identity)) != expected[index]
                    {
                        unstable.set(true);
                        return Err(LinkedFolderError::Io(std::io::ErrorKind::Interrupted.into()));
                    }
                    snapshot
                }, &query, question);
                if exhausted.get() { return Err(LinkedFolderError::AutomaticReadBudgetExceeded.to_string()); }
                let mut matches = result?;
                if unstable.get() { return Err(ReferenceError::StaleCitation.to_string()); }
                let check_excel = || {
                    if stop.load(Ordering::Acquire) { Err(TemporaryReferenceError::WrongChat) } else { Ok(()) }
                };
                let (manual, automatic) = if stable.is_some() { (None, mixed) } else { (mixed, None) };
                let mut mixed = manual.map(|job| {
                    let mut office = match job.cached {
                        Some(office) => office,
                        None => office::Sources::attach_checked(&mut store, sources.folder, job.paths,
                            None, sources.revision, &check_excel)?,
                    };
                    let (rows, more) = office.search_checked(&mut store, &query, sources.folder,
                        None, sources.revision, &check_excel)?;
                    Ok::<_, TemporaryReferenceError>(MixedResults { sources: office, rows, more })
                }).transpose().map_err(|error| error.to_string())?;
                let mut budget = stable.and_then(|_| automatic_budget(total));
                let mut holds = Vec::with_capacity(count);
                let mut withdrawn = false;
                for position in 0..count {
                    if stop.load(Ordering::Acquire) {
                        return Err(ReferenceError::StaleCitation.to_string());
                    }
                    sources.check_scope(&mut store)?;
                    let source = &sources.slots[position];
                    if count > 1 && source.reference.is_none() {
                        continue;
                    }
                    let verified = store.read_linked_original_held_with_budget(sources.workspace, sources.folder,
                        &source.path, budget.as_mut())
                        .map_err(|error| error.to_string()).and_then(|(bytes, identity, hold)| {
                            let digest = Sha256::digest(bytes).into();
                            if source.identity != Some(identity) || source.digest != Some(digest) {
                                return Err(ReferenceError::StaleCitation.to_string());
                            }
                            Ok(hold)
                        });
                    match verified {
                        Ok(hold) => holds.push(hold),
                        Err(error) if count == 1 || stable.is_some() => return Err(error),
                        Err(_) => {
                            sources.withdraw(position)?;
                            withdrawn = true;
                        }
                    }
                }
                if withdrawn { matches = sources.find_indexed(&query, question)?; }
                if let Some(mixed) = &mixed {
                    mixed.sources.hold_workbooks(&mut store, &check_excel, &mut holds)
                        .map_err(|error| error.to_string())?;
                }
                if let Some(job) = automatic {
                    check_excel().map_err(|error| error.to_string())?;
                    sources.check_scope(&mut store)?;
                    let FileStamp(identity, digest) = stable.and_then(|stamp| stamp[count])
                        .ok_or_else(|| ReferenceError::StaleCitation.to_string())?;
                    let mut office = job.cached.ok_or_else(|| ReferenceError::StaleCitation.to_string())?;
                    let ((rows, more, _), hold) = office.search_stable_workbook(&mut store, &query, &job.paths[0],
                        (identity, digest), budget.as_mut()).map_err(|error| error.to_string())?;
                    holds.push(hold);
                    mixed = Some(MixedResults { sources: office, rows, more });
                }
                sources.check_scope(&mut store)?;
                Ok(PreparedSearch { generation, sources, matches, holds, mixed })
            })();
            if !stop.load(Ordering::Acquire) {
                let _ = sender.send(result);
            }
        }).map_err(|error| error.to_string())?;
        Ok(Self { receiver, cancelled })
    }

    pub(in super::super) fn try_finish(&self) -> Option<Result<PreparedSearch, String>> {
        match self.receiver.try_recv() {
            Ok(completion) => Some(completion),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("참고 자료 검색 작업이 종료됐습니다.".into())),
        }
    }

    pub(in super::super) fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
    use std::os::windows::fs::OpenOptionsExt;
    use jueony_editor_native::{Paragraph, TextPosition, workspaces::{WorkspaceChange, WorkspaceCommand}};
    use windows::Win32::UI::WindowsAndMessaging::{MSG, PM_REMOVE, PeekMessageW, PostThreadMessageW, WM_APP};

    fn finish(pending: &PendingSearch) -> Result<PreparedSearch, String> {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(result) = pending.try_finish() { return result; }
            assert!(Instant::now() < deadline, "worker did not finish");
            thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn linked_worker_preserves_two_file_order_and_withdraws_only_unverified_source() {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().join("linked");
        std::fs::create_dir(&root).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 두 자료" }).unwrap()
        else { panic!("workspace") };
        let folder = store.attach_folder(workspace, &root).unwrap();
        let paths = ["second.hwpx", "first.hwp"].map(|name| FolderRelativePath::parse(Path::new(name)).unwrap());
        let second = root.join("second.hwpx");
        let first = root.join("first.hwp");
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let document = editor.paste_body(blank, at, at, "합성 근거 47000").unwrap().version;
        let hwpx = editor.encode_document(document, DocumentFormat::Hwpx).unwrap();
        let hwp = editor.encode_document(document, DocumentFormat::Hwp).unwrap();
        std::fs::write(&second, &hwpx).unwrap();
        std::fs::write(&first, &hwp).unwrap();
        let sources = NativeSources::new(&store, workspace, store.state().revision(), folder, paths.to_vec()).unwrap();
        let start = |sources, generation| PendingSearch::start(sources, generation, "47000".into(), false, None,
            WorkspaceStore::read_linked_original_snapshot).unwrap();
        let (sources, initial, holds) = finish(&start(sources, 1)).unwrap().confirm(&mut store, 1).unwrap();
        let labels: Vec<_> = initial.citations.iter().map(|citation| sources.read(citation).unwrap().0).collect();
        assert_eq!(labels, ["second.hwpx", "first.hwp"]);
        assert_eq!(holds.len(), 2);
        assert!(std::fs::write(&second, &hwpx).is_err());
        assert!(std::fs::rename(&first, root.join("held.hwp")).is_err());
        drop(holds);

        std::fs::rename(&second, root.join("old.hwpx")).unwrap();
        std::fs::write(&second, &hwpx).unwrap();
        let (sources, updated, holds) = finish(&start(sources, 2)).unwrap().confirm(&mut store, 2).unwrap();
        assert_eq!(updated.citations[0].reference(), initial.citations[0].reference());
        assert!(sources.read(&initial.citations[0]).is_err());
        assert_eq!(updated.citations[1], initial.citations[1]);
        drop(holds);

        let locked = std::fs::OpenOptions::new().read(true).share_mode(0).open(&first).unwrap();
        let (sources, surviving, holds) = finish(&start(sources, 3)).unwrap().confirm(&mut store, 3).unwrap();
        assert_eq!(surviving.citations, [updated.citations[0].clone()]);
        assert_eq!(sources.unavailable_count(), 1);
        drop((holds, locked));
        std::fs::remove_file(&second).unwrap();
        let (sources, surviving, holds) = finish(&start(sources, 4)).unwrap().confirm(&mut store, 4).unwrap();
        assert_eq!(sources.read(&surviving.citations[0]).unwrap().0, "first.hwp");
        assert_eq!(sources.unavailable_count(), 1);
        drop(holds);

        std::fs::write(&second, &hwpx).unwrap();
        let changed = second.clone();
        let order = paths.clone();
        let pending = PendingSearch::start(sources, 5, "47000".into(), false, None, move |store, owner, folder, path| {
            let snapshot = store.read_linked_original_snapshot(owner, folder, path);
            if path == &order[0] {
                std::fs::rename(&changed, changed.with_extension("parked")).unwrap();
                std::fs::write(&changed, &hwpx).unwrap();
            }
            snapshot
        }).unwrap();
        let (sources, surviving, holds) = finish(&pending).unwrap().confirm(&mut store, 5).unwrap();
        assert_eq!(surviving.citations.len(), 1);
        assert_eq!(sources.read(&surviving.citations[0]).unwrap().0, "first.hwp");
        assert_eq!(holds.len(), 1);
        drop(holds);

        let pending = start(sources, 6);
        assert!(finish(&pending).unwrap().confirm(&mut store, 7).is_err());
        std::fs::write(&first, &hwp).unwrap();

        let third = root.join("third.hwpx");
        std::fs::write(&third, std::fs::read(&second).unwrap()).unwrap();
        let mut paths = paths.to_vec();
        paths.push(FolderRelativePath::parse(Path::new("third.hwpx")).unwrap());
        let sources = NativeSources::new(&store, workspace, store.state().revision(), folder, paths).unwrap();
        let probe = |sources: &NativeSources| {
            let (pending, _) = PendingProbe::start(sources).unwrap();
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                if let Some(result) = pending.try_finish() { break result; }
                assert!(Instant::now() < deadline);
                thread::sleep(Duration::from_millis(1));
            }
        };
        let observed = probe(&sources).unwrap();
        assert!(observed.iter().all(Option::is_some));
        assert!(probe(&sources).is_ok_and(|second| second == observed));
        let autosearch = PendingSearch::start(sources, 8, "47000".into(), false, Some(observed),
            |_, _, _, _| panic!("three-source automatic search must use the bounded reader")).unwrap();
        let (sources, matches, holds) = finish(&autosearch).unwrap().confirm(&mut store, 8).unwrap();
        assert_eq!(matches.citations.len(), 3);
        drop(holds);
        std::fs::rename(&third, root.join("original-third.hwpx")).unwrap();
        std::fs::copy(&second, &third).unwrap();
        let replaced = probe(&sources).unwrap();
        assert!(replaced[..2] == observed[..2] && replaced[2] != observed[2]);
        for path in [&second, &first, &third] {
            std::fs::OpenOptions::new().write(true).open(path).unwrap()
                .set_len(22 * 1024 * 1024).unwrap();
        }
        assert_eq!(probe(&sources).unwrap_err(), LinkedFolderError::AutomaticReadBudgetExceeded.to_string());
        store.apply(WorkspaceCommand::CreateWorkspace { name: "별도 합성 업무" }).unwrap();
        assert!(probe(&sources).unwrap_err().contains("업무"));
    }

    #[test]
    fn linked_worker_keeps_message_queue_live_and_rejects_stale_completion() {
        windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
        let scratch = tempfile::tempdir().unwrap();
        let linked = scratch.path().join("linked");
        std::fs::create_dir(&linked).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 자료 검색" }).unwrap()
        else { panic!("workspace") };
        let folder = store.attach_folder(workspace, &linked).unwrap();
        let relative = FolderRelativePath::parse(Path::new("selected.hwpx")).unwrap();
        let file = linked.join(relative.as_path());
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let document = editor.paste_body(blank, at, at, "합성 근거 47000").unwrap().version;
        let bytes = editor.encode_document(document, DocumentFormat::Hwpx).unwrap();
        std::fs::write(&file, &bytes).unwrap();
        let read = WorkspaceStore::read_linked_original_snapshot;
        let launch = |store: &WorkspaceStore, generation| {
            let sources = NativeSources::new(store, workspace, store.state().revision(), folder, vec![relative.clone()]).unwrap();
            let (entered, reading) = mpsc::sync_channel(0);
            let (release, stalled) = mpsc::sync_channel(0);
            let (exited, done) = mpsc::channel();
            let expected = relative.clone();
            let pending = PendingSearch::start(sources, generation, "47000".into(), false, None, move |store, owner, root, path| {
                assert_eq!((owner, root, path), (workspace, folder, &expected));
                let snapshot = read(store, owner, root, path);
                entered.send(()).unwrap();
                stalled.recv_timeout(Duration::from_secs(5)).unwrap();
                let _ = exited.send(());
                snapshot
            }).unwrap();
            reading.recv_timeout(Duration::from_secs(5)).unwrap();
            (pending, release, done)
        };
        let (pending, release, _) = launch(&store, 1);
        assert!(pending.try_finish().is_none());
        let mut message = MSG::default();
        for (index, command) in [(WM_APP + 10, 1), (WM_APP + 11, 2)] {
            unsafe {
                PeekMessageW(&mut message, None, index, index, PM_REMOVE);
                PostThreadMessageW(GetCurrentThreadId(), index, WPARAM(command), LPARAM(0)).unwrap();
                assert!(PeekMessageW(&mut message, None, index, index, PM_REMOVE).as_bool());
            }
            assert_eq!(message.wParam.0, command);
            assert!(pending.try_finish().is_none());
        }
        release.send(()).unwrap();
        let prepared = finish(&pending).unwrap();
        let (_, hits, hold) = prepared.confirm(&mut store, 1).unwrap();
        assert_eq!(hits.citations.len(), 1);
        let parked = linked.join("parked.hwpx");
        assert!(std::fs::rename(&file, &parked).is_err());
        assert!(std::fs::write(&file, &bytes).is_err());
        drop(hold);

        let (pending, release, _) = launch(&store, 2);
        release.send(()).unwrap();
        assert!(finish(&pending).unwrap().confirm(&mut store, 3).is_err());

        let (pending, release, _) = launch(&store, 4);
        std::fs::rename(&file, &parked).unwrap();
        std::fs::write(&file, &bytes).unwrap();
        release.send(()).unwrap();
        assert!(finish(&pending).is_err());

        let (pending, release, done) = launch(&store, 5);
        let cancelled = Arc::clone(&pending.cancelled);
        drop(pending);
        assert!(cancelled.load(Ordering::Acquire));
        release.send(()).unwrap();
        done.recv_timeout(Duration::from_secs(5)).unwrap();

        let (pending, release, _) = launch(&store, 6);
        store.detach_folder(workspace, folder).unwrap();
        release.send(()).unwrap();
        assert!(finish(&pending).is_err());
    }
}

impl Drop for PendingSearch {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl PreparedSearch {
    pub(in super::super) fn confirm(
        self, store: &mut WorkspaceStore, generation: u64,
    ) -> Result<(NativeSources, ReferenceMatches, Vec<LinkedDocumentHold>), String> {
        if generation != self.generation {
            return Err(ReferenceError::StaleCitation.to_string());
        }
        self.sources.check_scope(store)?;
        Ok((self.sources, self.matches, self.holds))
    }
}
