use std::{fs, io::{self, Error, ErrorKind, Read, Write}, os::windows::fs::{OpenOptionsExt}, path::{Path, PathBuf}};

use crate::{
    DocumentFormat, DocumentVersion, Jueony, SaveReceipt,
    document_history::{HistoryError, WorkspaceHistory, authorize_save_path},
    workspaces::{CheckedDirectory, ResolvedWorkspaceDirectory, WorkspaceId, WorkspaceMutations, WorkspaceStore, save_owner},
};
use sha2::{Digest, Sha256};

#[path = "automatic_history_pending.rs"]
mod pending;
use pending::{check_history_file, FILE_FLAG_OPEN_REPARSE_POINT};
use pending::read_pending_event;

pub(crate) fn authorize(
    store: &mut WorkspaceStore, workspace: WorkspaceId, path: &Path,
) -> io::Result<ResolvedWorkspaceDirectory> {
    authorize_save_path(store, workspace, path).map_err(|error| Error::other(format!("{error:?}")))
}

pub(crate) struct Registry {
    profile: CheckedDirectory,
    workspace: WorkspaceId,
}

impl Registry {
    pub(crate) fn open(store: &mut WorkspaceStore, workspace: WorkspaceId) -> io::Result<Self> {
        let (directory, _) = store.history_scope(workspace).map_err(Error::other)?
            .ok_or_else(|| Error::new(ErrorKind::NotFound, "missing history workspace"))?;
        let profile = CheckedDirectory::open_for_store(directory).map_err(Error::other)?;
        Ok(Self { profile, workspace })
    }

    fn binding_path(&self, stamp: [u8; 32]) -> io::Result<PathBuf> {
        let profile = self.profile.canonical_path().map_err(Error::other)?;
        Ok(profile.join(format!("history-binding-v1-{}-{}", self.workspace.get(), hex(&stamp))))
    }

    pub(crate) fn lookup(&self, stamp: [u8; 32]) -> io::Result<Option<String>> {
        let path = self.binding_path(stamp)?;
        let file = match fs::OpenOptions::new().read(true).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        check_history_file(&file)?;
        let mut document = String::new();
        file.take(37).read_to_string(&mut document)?;
        if document.len() != 36 || !document.strip_prefix("doc-").is_some_and(|id| {
            id.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        }) {
            return Err(Error::new(ErrorKind::InvalidData, "invalid history document ID"));
        }
        Ok(Some(document))
    }

    /// Bind the verified new disk identity before recording a Git version.
    /// A failed Git write must not change the document ID on the next save.
    pub(crate) fn advance(&self, before: Option<[u8; 32]>, after: [u8; 32]) -> io::Result<String> {
        let previous = match before {
            Some(stamp) => self.lookup(stamp)?,
            None => None,
        };
        self.register(after, previous)
    }

    fn register(&self, stamp: [u8; 32], previous: Option<String>) -> io::Result<String> {
        let document = match &previous {
            Some(document) => document.clone(),
            None => format!("doc-{}", unique_id()?),
        };
        self.publish_binding(stamp, &document, previous.as_deref())
    }

    pub(crate) fn bind(&self, stamp: [u8; 32], document: &str) -> io::Result<()> {
        self.publish_binding(stamp, document, Some(document)).map(|_| ())
    }

    fn publish_binding(&self, stamp: [u8; 32], document: &str, required: Option<&str>) -> io::Result<String> {
        let target = self.binding_path(stamp)?;
        let mut stage = tempfile::NamedTempFile::new_in(target.parent().expect("binding has a profile directory"))?;
        stage.write_all(document.as_bytes())?;
        stage.as_file().sync_all()?;
        match stage.persist_noclobber(target) {
            Ok(_) => Ok(document.to_owned()),
            Err(error) if error.error.kind() == ErrorKind::AlreadyExists => {
                self.lookup(stamp)?.filter(|existing| required.is_none_or(|id| id == existing))
                    .ok_or_else(|| Error::new(ErrorKind::AlreadyExists, "history binding conflict"))
            }
            Err(error) => Err(error.error),
        }
    }

    fn pending_path(&self, document: &str, format: DocumentFormat, bytes: &[u8]) -> io::Result<PathBuf> {
        self.pending_path_for_hash(document, format, Sha256::digest(bytes).into())
    }

    fn pending_path_for_hash(&self, document: &str, format: DocumentFormat, hash: [u8; 32]) -> io::Result<PathBuf> {
        let extension = match format { DocumentFormat::Hwp => "hwp", DocumentFormat::Hwpx => "hwpx" };
        Ok(self.profile.canonical_path().map_err(Error::other)?.join(format!(
            "history-pending-v1-{}-{document}-{extension}-{}", self.workspace.get(), hex(&hash),
        )))
    }

    /// Publish the intent before Git so an identical verified retry can use the same event.
    pub(crate) fn record_save(
        &self, store: &mut WorkspaceStore, document: &str, receipt: &SaveReceipt, bytes: &[u8],
    ) -> io::Result<String> {
        let target = self.pending_path(document, receipt.format, bytes)?;
        pending::record(&target, &self.pending_lock(&target), Some(save_event), |event| {
            self.record_event(store, document, event, receipt, bytes)
        })?.ok_or_else(|| Error::other("missing automatic history event"))
    }

    pub(crate) fn recover_pending(
        &self, store: &mut WorkspaceStore, stamp: [u8; 32], format: DocumentFormat, hash: [u8; 32],
        read_source: impl FnOnce() -> io::Result<(SaveReceipt, Vec<u8>)>,
    ) -> io::Result<()> {
        let Some(document) = self.lookup(stamp)? else { return Ok(()) };
        let target = self.pending_path_for_hash(&document, format, hash)?;
        // Avoid opening the source or taking the write lock on ordinary saves.
        if read_pending_event(&target)?.is_none() {
            return Ok(());
        }
        pending::record(&target, &self.pending_lock(&target), None, |event| {
            let (receipt, bytes) = read_source()?;
            if receipt.format != format || <[u8; 32]>::from(Sha256::digest(&bytes)) != hash {
                return Err(Error::new(ErrorKind::InvalidData, "pending history source differs"));
            }
            self.record_event(store, &document, event, &receipt, &bytes)
        })?;
        Ok(())
    }

    fn pending_lock(&self, target: &Path) -> PathBuf {
        target.with_file_name(format!("history-pending-v1-{}.lock", self.workspace.get()))
    }

    fn record_event(
        &self, store: &mut WorkspaceStore, document: &str, event: &str, receipt: &SaveReceipt, bytes: &[u8],
    ) -> io::Result<()> {
        let history_error = |error: HistoryError| Error::other(format!("{error:?}"));
        let history = WorkspaceHistory::open(store, self.workspace).map_err(history_error)?;
        match history.record_verified(document, event, receipt, bytes) {
            Ok(()) => {}
            Err(HistoryError::Backend(jueony_document_history_gix::Error::VersionExists)) => {
                if history.read(document, receipt.format, event).map_err(history_error)?.as_deref() != Some(bytes) {
                    return Err(Error::new(ErrorKind::InvalidData, "pending history event bytes differ"));
                }
            }
            Err(error) => return Err(history_error(error)),
        }
        Ok(())
    }
}

fn unique_id() -> io::Result<String> {
    let guid = unsafe { windows::Win32::System::Com::CoCreateGuid() }.map_err(Error::other)?;
    Ok(format!("{:08x}{:04x}{:04x}{}", guid.data1, guid.data2, guid.data3, hex(&guid.data4)))
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(output, "{byte:02x}").expect("writing to a String");
    }
    output
}

pub(crate) fn save_event() -> io::Result<String> {
    history_event("auto")
}

pub(crate) fn before_restore_event() -> io::Result<String> {
    history_event("before-restore")
}

pub(crate) fn restore_event() -> io::Result<String> {
    history_event("restore")
}

fn history_event(kind: &str) -> io::Result<String> {
    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(Error::other)?;
    Ok(format!("{kind}-{:020}-{}", time.as_millis(), unique_id()?))
}

/// A pending history capture. It owns a read-only source handle until the
/// approved edit either commits in memory or is dropped.
pub struct ApprovedEditHistory {
    store: WorkspaceStore,
    workspace: WorkspaceId,
    source_path: PathBuf,
    _source: fs::File,
    _parent: ResolvedWorkspaceDirectory,
    stamp: [u8; 32],
    format: DocumentFormat,
    original: DocumentVersion,
    editor_identity: std::sync::Arc<()>,
    before: Result<Vec<u8>, crate::DocumentError>,
}

impl ApprovedEditHistory {
    pub(crate) fn capture(
        editor: &Jueony, profile: &Path, path: &Path, version: DocumentVersion, format: DocumentFormat,
        verify: impl FnOnce() -> io::Result<[u8; 32]>,
    ) -> io::Result<Option<Self>> {
        let mut store = WorkspaceStore::open(profile).map_err(Error::other)?;
        let roots = store.state().workspaces().iter().filter_map(|item| Some((item.id(), item.work_root()?)));
        if roots.clone().next().is_none() { return Ok(None); }
        let parent = path.parent().ok_or_else(|| Error::new(ErrorKind::InvalidInput, "missing source directory"))?;
        let filename = path.file_name().ok_or_else(|| Error::new(ErrorKind::InvalidInput, "missing source filename"))?;
        let path = parent.canonicalize()?.join(filename);
        let Some((workspace, root, relative)) = save_owner(&path, roots)? else { return Ok(None); };
        let policy = WorkspaceMutations::for_workspace(root, profile, workspace)?;
        // The edit transaction rechecks this policy under its own writer guard.
        policy.prepare_edit(relative)?;
        let parent = authorize(&mut store, workspace, &path)?;
        const FILE_SHARE_READ: u32 = 1;
        let source = fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&path)?;
        let stamp = verify()?;
        let before = editor.encode_document(version, format);
        Ok(Some(Self {
            store, workspace, source_path: path, _source: source, _parent: parent, stamp, format, original: version,
            editor_identity: editor.review_identity(), before,
        }))
    }

    /// Call after the existing approved edit transaction has published its new revision.
    pub fn record(mut self, editor: &Jueony, applied: DocumentVersion) -> io::Result<()> {
        if !std::sync::Arc::ptr_eq(&self.editor_identity, &editor.review_identity())
            || self.original.next() != Some(applied)
        {
            return Err(Error::new(ErrorKind::InvalidInput, "not an applied edit revision"));
        }
        let before = self.before.map_err(|error| Error::other(format!("{error:?}")))?;
        let after = editor.encode_document(applied, self.format).map_err(|error| Error::other(format!("{error:?}")))?;
        let _current_parent = authorize(&mut self.store, self.workspace, &self.source_path)?;
        let registry = Registry::open(&mut self.store, self.workspace)?;
        let document = match registry.lookup(self.stamp)? {
            Some(document) => document,
            None => registry.register(self.stamp, None)?,
        };
        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(Error::other)?;
        let name = format!("ai-{:020}-{}", time.as_millis(), unique_id()?);
        WorkspaceHistory::open(&mut self.store, self.workspace)
            .and_then(|history| history.record_edit(&document, self.format, &name, &before, &after))
            .map_err(Error::other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DocumentFormat, FileError, Paragraph, ReplaceText, TextRange, open,
        document_history::WorkspaceHistory, workspaces::{WorkspaceChange, WorkspaceCommand}};

    #[test]
    fn first_registration_accepts_the_published_id_but_restore_requires_its_own() {
        let scratch = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "A" }).unwrap() else { panic!() };
        let registry = Registry::open(&mut store, workspace).unwrap();
        let stamp = [1; 32];
        let winner = registry.register(stamp, None).unwrap();
        assert_eq!(registry.register(stamp, None).unwrap(), winner);
        registry.bind(stamp, &winner).unwrap();

        let other = registry.register([2; 32], None).unwrap();
        assert_eq!(registry.bind(stamp, &other).unwrap_err().kind(), ErrorKind::AlreadyExists);
        assert_eq!(registry.register(stamp, Some(other)).unwrap_err().kind(), ErrorKind::AlreadyExists);
        assert_eq!(registry.lookup(stamp).unwrap().as_deref(), Some(winner.as_str()));
    }

    #[test]
    fn approved_workspace_body_edit_records_a_pair_without_saving() {
        use crate::{DocumentError, TextPosition, workspaces::FolderRelativePath};
        for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let scratch = tempfile::tempdir().unwrap();
            let root = scratch.path().join("work");
            fs::create_dir(&root).unwrap();
            let mut store = WorkspaceStore::open(scratch.path()).unwrap();
            let WorkspaceChange::WorkspaceCreated(workspace) =
                store.apply(WorkspaceCommand::CreateWorkspace { name: "A" }).unwrap() else { panic!() };
            store.set_work_root(workspace, Some(&root)).unwrap();
            let filename = format!("source.{extension}");
            let path = root.join(&filename);
            let relative = FolderRelativePath::parse(Path::new(&filename)).unwrap();
            let mut editor = open();
            let paragraph = Paragraph { section: 0, index: 0 };
            let original = editor.create_document().unwrap();
            let original = editor.replace_text(ReplaceText {
                version: original, range: TextRange { paragraph, bytes: 0..0 }, replacement: "원본",
            }).unwrap();
            editor.save_document_with_automatic_history(original, Some(path.clone()), &mut store, workspace).unwrap().1.unwrap();
            editor.bind_workspace_edit_policy(original, Some(scratch.path().to_owned()), path.clone());
            let permanent = editor.workspace_history_document_id(original, &mut store, workspace).unwrap().unwrap();
            let disk = fs::read(&path).unwrap();
            let history = WorkspaceHistory::open(&mut store, workspace).unwrap();
            let capture = |editor: &Jueony, version| {
                editor.capture_approved_edit_history(version, scratch.path(), format).unwrap().unwrap()
            };
            let apply = |editor: &mut Jueony, version, fail| editor.replace_text_batch_for_preview(
                version, vec![ReplaceText {
                    version, range: TextRange { paragraph, bytes: 0..0 }, replacement: "승인 ",
                }], TextPosition { paragraph, byte: 0 }, 0, |layout, _| {
                    if fail { return Err(DocumentError::EngineFailure); }
                    layout.pages.into_iter().next().ok_or(DocumentError::InvalidPageRange)
                },
            );
            // Dropping a prepared snapshot cannot publish a ref or edit the document.
            drop(capture(&editor, original));
            assert_eq!(history.versions(&permanent, format).unwrap().len(), 1);
            let pending = capture(&editor, original);
            assert!(matches!(apply(&mut editor, original, true), Err(DocumentError::EngineFailure)));
            drop(pending);
            assert_eq!(editor.paragraph(original, paragraph).unwrap(), "원본");

            // Protect after the snapshot was captured. The edit transaction must refuse it.
            let pending = capture(&editor, original);
            let policy = WorkspaceMutations::for_workspace(
                store.state().workspace(workspace).unwrap().work_root().unwrap(), scratch.path(), workspace,
            ).unwrap();
            policy.protect_file(&relative, true).unwrap();
            assert!(matches!(apply(&mut editor, original, false), Err(DocumentError::ProtectedDocument)));
            assert!(editor.capture_approved_edit_history(original, scratch.path(), format).is_err());
            policy.protect_file(&relative, false).unwrap();
            drop(pending);
            assert_eq!(history.versions(&permanent, format).unwrap().len(), 1);

            let before = editor.encode_document(original, format).unwrap();
            let pending = capture(&editor, original);
            let (applied, page) = apply(&mut editor, original, false).unwrap();
            assert!(page.is_some());
            let after = editor.encode_document(applied, format).unwrap();
            pending.record(&editor, applied).unwrap();
            let versions = history.versions(&permanent, format).unwrap();
            assert_eq!(versions.len(), 2);
            let event = versions.iter().find(|event| event.name.starts_with("ai-")).unwrap();
            assert_eq!(history.read_before_version(&permanent, format, &event.id).unwrap(), Some(before));
            assert_eq!(history.read_version(&permanent, format, &event.id).unwrap(), Some(after));
            let save = versions.iter().find(|event| event.name.starts_with("auto-")).unwrap();
            assert_eq!(history.read_before_version(&permanent, format, &save.id).unwrap(), None);
            assert!(editor.capture_approved_edit_history(original, scratch.path(), format).is_err());
            assert_eq!(fs::read(&path).unwrap(), disk);
            let undone = editor.undo(applied).unwrap();
            assert_eq!(editor.paragraph(undone, paragraph).unwrap(), "원본");

            // The Git writer can fail independently of the pack worker and approved edit.
            let writer_lock = scratch.path().join(format!("DocumentHistory/workspace-{}.git/jueony-history.lock", workspace.get()));
            let blocked_writer = fs::OpenOptions::new().read(true).share_mode(0).open(writer_lock).unwrap();
            let pending = capture(&editor, undone);
            let (applied, _) = apply(&mut editor, undone, false).unwrap();
            assert!(pending.record(&editor, applied).is_err());
            assert_eq!(editor.paragraph(applied, paragraph).unwrap(), "승인 원본");
            assert_eq!(fs::read(&path).unwrap(), disk);
            drop(blocked_writer);
            assert_eq!(history.versions(&permanent, format).unwrap().len(), 2);
            let blank = editor.create_document().unwrap();
            assert!(editor.capture_approved_edit_history(blank, scratch.path(), format).unwrap().is_none());
        }
    }

    #[test]
    fn native_workspace_automatic_history() {
        for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let scratch = tempfile::tempdir().unwrap();
            let root = scratch.path().join("work");
            fs::create_dir(&root).unwrap();
            let mut store = WorkspaceStore::open(scratch.path()).unwrap();
            let WorkspaceChange::WorkspaceCreated(workspace) =
                store.apply(WorkspaceCommand::CreateWorkspace { name: "A" }).unwrap() else { panic!() };
            store.set_work_root(workspace, Some(&root)).unwrap();
            let path = root.join(format!("source.{extension}"));
            drop(WorkspaceHistory::open(&mut store, workspace).unwrap());
            let backend = scratch.path().join(format!("DocumentHistory/workspace-{}.git/jueony-history.lock", workspace.get()));
            fs::create_dir(&backend).unwrap();
            let mut editor = open();
            let blank = editor.create_document().unwrap();
            let version = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
                replacement: "원본",
            }).unwrap();
            let (receipt, failed) = editor.save_document_with_automatic_history(
                version, Some(path.clone()), &mut store, workspace,
            ).unwrap();
            assert_eq!(receipt.version, version);
            assert_eq!(receipt.format, format);
            assert!(failed.is_err());
            assert!(backend.is_dir());
            let permanent = editor.workspace_history_document_id(version, &mut store, workspace).unwrap().unwrap();
            let failed_bytes = fs::read(&path).unwrap();
            let pending = Registry::open(&mut store, workspace).unwrap()
                .pending_path(&permanent, format, &failed_bytes).unwrap();
            let pending_event = read_pending_event(&pending).unwrap().unwrap();
            fs::remove_dir(backend).unwrap();
            drop(editor);
            drop(store);

            let mut store = WorkspaceStore::open(scratch.path()).unwrap();
            let mut editor = open();
            let version = editor.open_file(path.clone()).unwrap();
            assert_eq!(editor.workspace_history_document_id(version, &mut store, workspace).unwrap().as_deref(), Some(permanent.as_str()));
            let paragraph = Paragraph { section: 0, index: 0 };
            let version = editor.replace_text(ReplaceText {
                version, range: TextRange { paragraph, bytes: 0.."원본".len() }, replacement: "미저장 편집",
            }).unwrap();
            let policy_store = WorkspaceStore::open(scratch.path()).unwrap();
            let work_root = policy_store.state().workspace(workspace).unwrap().work_root().unwrap();
            let policy = WorkspaceMutations::for_workspace(work_root, scratch.path(), workspace).unwrap();
            let relative = crate::workspaces::FolderRelativePath::parse(Path::new(path.file_name().unwrap())).unwrap();
            for protect_parent in [false, true] {
                let ticket = policy.prepare_edit(relative.clone()).unwrap();
                let protect = |enabled| {
                    if protect_parent {
                        policy.protect_directory(&crate::workspaces::FolderRelativePath::root(), enabled)
                    } else {
                        policy.protect_file(&relative, enabled)
                    }
                };
                protect(true).unwrap();
                let result: io::Result<()> = policy.commit_existing(ticket, || {
                    panic!("protected save must not reach history recovery")
                });
                assert!(result.is_err());
                assert_eq!(fs::read(&path).unwrap(), failed_bytes);
                assert_eq!(read_pending_event(&pending).unwrap().as_deref(), Some(pending_event.as_str()));
                protect(false).unwrap();
            }
            let mut prior_event = None;
            for _ in 0..2 {
                let (receipt, event) = editor.save_document_with_automatic_history(version, None, &mut store, workspace).unwrap();
                assert_eq!(receipt.version, version);
                let event = event.unwrap();
                assert!(event.starts_with("auto-"));
                assert_ne!(prior_event.as_ref(), Some(&event));
                let history = WorkspaceHistory::open(&mut store, workspace).unwrap();
                let saved = fs::read(&path).unwrap();
                assert_eq!(history.read(&permanent, format, &event).unwrap().unwrap(), saved);
                assert_ne!(saved, failed_bytes);
                assert_ne!(event, pending_event);
                assert_eq!(history.read(&permanent, format, &pending_event).unwrap().unwrap(), failed_bytes);
                assert!(!pending.exists());
                let mut reopened = open();
                let reopened_version = reopened.open_file(path.clone()).unwrap();
                assert_eq!(reopened.source_text(reopened_version, crate::DocumentSourceLocation::Body(paragraph)).unwrap(), "미저장 편집");
                prior_event = Some(event);
            }

            let backend = scratch.path().join(format!("DocumentHistory/workspace-{}.git/jueony-history.lock", workspace.get()));
            let writer_unavailable = fs::OpenOptions::new().read(true).write(true).share_mode(0).open(&backend).unwrap();
            let version = editor.replace_text(ReplaceText {
                version, range: TextRange { paragraph, bytes: 0..0 }, replacement: "다시 ",
            }).unwrap();
            let (_, failed) = editor.save_document_with_automatic_history(version, None, &mut store, workspace).unwrap();
            assert!(failed.is_err());
            let blocked_bytes = fs::read(&path).unwrap();
            let blocked = Registry::open(&mut store, workspace).unwrap()
                .pending_path(&permanent, format, &blocked_bytes).unwrap();
            let blocked_event = read_pending_event(&blocked).unwrap().unwrap();
            let (receipt, failed) = editor.save_document_with_automatic_history(version, None, &mut store, workspace).unwrap();
            assert_eq!(receipt.version, version);
            assert!(failed.is_err());
            assert_eq!(read_pending_event(&blocked).unwrap().as_deref(), Some(blocked_event.as_str()));
            drop(writer_unavailable);

            let saved = fs::read(&path).unwrap();
            let replacement = root.join("replacement");
            let mut externally_modified = open();
            let different = externally_modified.create_document().unwrap();
            let different = externally_modified.replace_text(ReplaceText {
                version: different, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
                replacement: "외부 수정",
            }).unwrap();
            let external_path = replacement.with_extension(extension);
            externally_modified.save_new_file(different, external_path.clone()).unwrap();
            let external_bytes = fs::read(&external_path).unwrap();
            assert_ne!(external_bytes, saved);
            fs::rename(external_path, &replacement).unwrap();
            fs::remove_file(&path).unwrap();
            fs::rename(replacement, &path).unwrap();
            assert!(matches!(editor.save_document_with_automatic_history(version, None, &mut store, workspace),
                Err(FileError::ExternalChange)));
            assert_eq!(fs::read(&path).unwrap(), external_bytes);
            let version = editor.open_file(path.clone()).unwrap();
            assert_eq!(editor.workspace_history_document_id(version, &mut store, workspace).unwrap(), None);
            let (_, event) = editor.save_document_with_automatic_history(version, None, &mut store, workspace).unwrap();
            let event = event.unwrap();
            let rebound = editor.workspace_history_document_id(version, &mut store, workspace).unwrap().unwrap();
            assert_ne!(permanent, rebound);
            let history = WorkspaceHistory::open(&mut store, workspace).unwrap();
            assert_eq!(history.read(&permanent, format, &event).unwrap(), None);
            assert_eq!(history.read(&permanent, format, &blocked_event).unwrap(), None);
            assert_eq!(read_pending_event(&blocked).unwrap().as_deref(), Some(blocked_event.as_str()));
            assert_eq!(history.read(&rebound, format, &event).unwrap().unwrap(), fs::read(&path).unwrap());

            let outside = scratch.path().join(format!("outside.{extension}"));
            editor.save_new_file(version, outside.clone()).unwrap();
            assert!(editor.workspace_history_document_id(version, &mut store, workspace).is_err());
            assert_eq!(editor.save_document(version).unwrap().path, outside);
        }
    }
}
