use super::*;
use jueony_editor_native::workspaces::LinkedDocumentHold;
use std::{
    sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc::{self, Receiver, TryRecvError}},
    thread,
};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in super::super) struct FileStamp(LinkedFileIdentity, [u8; 32]);

impl FileStamp {
    fn from_bytes(bytes: &[u8], identity: LinkedFileIdentity) -> Self {
        Self(identity, Sha256::digest(bytes).into())
    }
}

pub(in super::super) struct PendingProbe {
    receiver: Receiver<Result<Option<FileStamp>, String>>,
    cancelled: Arc<AtomicBool>,
}

impl PendingProbe {
    pub(in super::super) fn start(sources: &NativeSources) -> Result<(Self, Option<FileStamp>), String> {
        let [source] = sources.slots.as_slice() else { return Err(ReferenceError::UnknownReference.to_string()) };
        let profile = sources.profile.clone();
        let (workspace, revision, folder) = (sources.workspace, sources.revision, sources.folder);
        let path = source.path.clone();
        let indexed = source.identity.zip(source.digest).map(|(identity, digest)| FileStamp(identity, digest));
        let (sender, receiver) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&cancelled);
        thread::Builder::new().name("linked-reference-probe".into()).spawn(move || {
            let result = (|| {
                let mut store = WorkspaceStore::open(&profile).map_err(|error| error.to_string())?;
                super::check_scope(&profile, workspace, revision, &mut store)?;
                if stop.load(Ordering::Acquire) { return Ok(None); }
                let stamp = store.read_linked_original_snapshot(workspace, folder, &path).ok()
                    .map(|(bytes, identity)| FileStamp::from_bytes(&bytes, identity));
                super::check_scope(&profile, workspace, revision, &mut store)?;
                Ok(stamp)
            })();
            if !stop.load(Ordering::Acquire) { let _ = sender.send(result); }
        }).map_err(|error| error.to_string())?;
        Ok((Self { receiver, cancelled }, indexed))
    }

    pub(in super::super) fn try_finish(&self) -> Option<Result<Option<FileStamp>, String>> {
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
    hold: LinkedDocumentHold,
}

impl PendingSearch {
    pub(in super::super) fn start(
        mut sources: NativeSources, generation: u64, query: String, question: bool,
        stable: Option<FileStamp>,
        reader: impl Fn(&WorkspaceStore, WorkspaceId, FolderId, &FolderRelativePath)
            -> Result<(Vec<u8>, LinkedFileIdentity), LinkedFolderError> + Send + 'static,
    ) -> Result<Self, String> {
        if sources.slots.len() != 1 {
            return Err("작업 스레드 검색에는 연결된 참고 자료 한 개를 선택하세요.".into());
        }
        let (sender, receiver) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&cancelled);
        thread::Builder::new().name("linked-reference-search".into()).spawn(move || {
            let result = (|| {
                let mut store = WorkspaceStore::open(&sources.profile).map_err(|error| error.to_string())?;
                let matches = sources.search(&mut store, &|store, scope, folder, path| {
                    if stop.load(Ordering::Acquire) {
                        return Err(LinkedFolderError::Io(std::io::ErrorKind::Interrupted.into()));
                    }
                    let snapshot = reader(store, scope, folder, path);
                    if stop.load(Ordering::Acquire) {
                        return Err(LinkedFolderError::Io(std::io::ErrorKind::Interrupted.into()));
                    }
                    if let Some(expected) = stable
                        && snapshot.as_ref().ok().map(|(bytes, identity)| FileStamp::from_bytes(bytes, *identity)) != Some(expected)
                    {
                        return Err(LinkedFolderError::Io(std::io::ErrorKind::Interrupted.into()));
                    }
                    snapshot
                }, &query, question)?;
                if stop.load(Ordering::Acquire) {
                    return Err(ReferenceError::StaleCitation.to_string());
                }
                let source = &sources.slots[0];
                let (bytes, identity, hold) = store.read_linked_original_held(sources.workspace, sources.folder, &source.path)
                    .map_err(|error| error.to_string())?;
                let digest: [u8; 32] = Sha256::digest(bytes).into();
                if source.identity != Some(identity) || source.digest != Some(digest) {
                    return Err(ReferenceError::StaleCitation.to_string());
                }
                sources.check_scope(&mut store)?;
                Ok(PreparedSearch { generation, sources, matches, hold })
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
    use jueony_editor_native::{Paragraph, TextPosition, workspaces::{WorkspaceChange, WorkspaceCommand}};
    use windows::Win32::UI::WindowsAndMessaging::{MSG, PM_REMOVE, PeekMessageW, PostThreadMessageW, WM_APP};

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
        let finish = |pending: &PendingSearch| {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                if let Some(result) = pending.try_finish() { break result; }
                assert!(Instant::now() < deadline, "worker did not finish");
                thread::sleep(Duration::from_millis(1));
            }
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
    ) -> Result<(NativeSources, ReferenceMatches, LinkedDocumentHold), String> {
        if generation != self.generation {
            return Err(ReferenceError::StaleCitation.to_string());
        }
        self.sources.check_scope(store)?;
        Ok((self.sources, self.matches, self.hold))
    }
}
