use std::{
    ffi::{OsStr, c_void},
    fs::{File, OpenOptions},
    io::{self, Error, ErrorKind},
    mem::offset_of,
    os::windows::{ffi::OsStrExt, fs::{MetadataExt, OpenOptionsExt}, io::AsRawHandle},
    path::{Path, PathBuf},
};

use super::{Binding, Endpoint, Operation, Prepared, WorkspaceMutations, denied, endpoint, endpoint_once};
use crate::workspaces::{FolderRelativePath, LinkedFileIdentity, WorkspaceId, WorkspaceStore};

pub struct PreparedDocumentRename {
    profile: PathBuf,
    workspace: WorkspaceId,
    revision: u64,
    source: FolderRelativePath,
    destination: FolderRelativePath,
    decision: Prepared<Side, Binding>,
}

pub struct PreparedDocumentMove(PreparedDocumentRename);

#[derive(Clone, Copy)]
enum Side { Source, Destination }

impl WorkspaceStore {
    /// Capture a same-directory rename while the document's owning workspace is active.
    pub fn prepare_document_rename(
        &mut self, workspace: WorkspaceId, source: FolderRelativePath, new_name: &str,
    ) -> io::Result<PreparedDocumentRename> {
        let destination = destination(&source, new_name)?;
        self.prepare_document_relocation(workspace, source, destination, false)
    }

    /// Capture movement between two existing non-root directories in the active work folder.
    pub fn prepare_document_move(
        &mut self, workspace: WorkspaceId, source: FolderRelativePath, target_parent: &FolderRelativePath,
    ) -> io::Result<PreparedDocumentMove> {
        let invalid = || Error::new(ErrorKind::InvalidInput, "이동하려면 서로 다른 작업 하위 폴더와 HWP/HWPX 문서가 필요합니다.");
        let path = source.as_path();
        let parent = path.parent().filter(|parent| !parent.as_os_str().is_empty()).ok_or_else(invalid)?;
        let name = path.file_name().ok_or_else(invalid)?;
        let target = target_parent.as_path();
        if target.as_os_str().is_empty()
            || same_windows_name(parent.as_os_str(), target.as_os_str())
            || crate::file_storage::path_format(path).is_none()
        {
            return Err(invalid());
        }
        let destination = FolderRelativePath::parse(&target.join(name)).map_err(Error::other)?;
        self.prepare_document_relocation(workspace, source, destination, true).map(PreparedDocumentMove)
    }

    /// Commit the checked move with the same atomic no-replace operation as a rename.
    pub fn commit_document_move(&mut self, prepared: PreparedDocumentMove) -> io::Result<()> {
        self.commit_document_rename_checked(prepared.0, |_, source, target| {
            require_same_file_name(source, target)
        }).map(|_| ())
    }

    fn prepare_document_relocation(
        &mut self, workspace: WorkspaceId, source: FolderRelativePath, destination: FolderRelativePath,
        require_distinct_directories: bool,
    ) -> io::Result<PreparedDocumentRename> {
        self.refresh().map_err(Error::other)?;
        let revision = self.state().revision();
        let _active = self.guard_workspace_activation(workspace.get(), revision).map_err(Error::other)?;
        let service = active_mutations(self, workspace)?;
        let decision = service.locks.with_policy(|locks| {
            let (file, from) = service.inspect_edit(&source, locks)?;
            let (directory, _, to) = service.inspect_copy(&destination, locks)?;
            if require_distinct_directories && file.directory().identity()? == directory.identity()? {
                return Err(Error::new(ErrorKind::InvalidInput, "현재 문서와 다른 작업 폴더를 선택하세요."));
            }
            if require_distinct_directories {
                require_same_file_name(file.path(), destination.as_path())?;
            }
            Prepared::prepare(Operation::Move { source: Side::Source, destination: Side::Destination },
                |side| resolve(*side, &from, &to)).map_err(denied)
        })?;
        Ok(PreparedDocumentRename {
            profile: self.directory().to_owned(), workspace, revision, source, destination, decision,
        })
    }

    /// Rename the checked file handle without replacing an existing destination.
    pub fn commit_document_rename(&mut self, prepared: PreparedDocumentRename) -> io::Result<()> {
        self.commit_document_rename_checked(prepared, |_, _, _| Ok(())).map(|_| ())
    }

    pub(crate) fn commit_document_rename_checked(
        &mut self, prepared: PreparedDocumentRename,
        verify: impl FnOnce(&File, &Path, &Path) -> io::Result<()>,
    ) -> io::Result<PathBuf> {
        if self.directory() != prepared.profile {
            return Err(Error::new(ErrorKind::PermissionDenied, "workspace profile changed"));
        }
        let _active = self.guard_workspace_activation(prepared.workspace.get(), prepared.revision).map_err(Error::other)?;
        let service = active_mutations(self, prepared.workspace)?;
        service.locks.with_policy(|locks| {
            let (_target_directory, target, to) = service.inspect_copy(&prepared.destination, locks)?;
            let relative = prepared.source.as_path();
            let parent = FolderRelativePath::parse(relative.parent().expect("validated source parent")).map_err(Error::other)?;
            let source_directory = service.root.resolve(&parent).map_err(Error::other)?;
            let name = relative.file_name().expect("validated source name");
            let source = source_directory.path().join(name);
            let file = open_rename_source(&source)?;
            let mut scopes = source_directory.mutation_scopes().map_err(Error::other)?;
            scopes.insert(0, LinkedFileIdentity::read(&file)?);
            let from = endpoint(&source, true, scopes, locks);
            prepared.decision.recheck(|side| resolve(*side, &from, &to)).map_err(denied)?;
            verify(&file, &source, &target)?;
            rename_handle(&file, &target)?;
            Ok(target)
        })
    }
}

fn require_same_file_name(source: &Path, destination: &Path) -> io::Result<()> {
    // A case-insensitive alias must not turn a move into an implicit rename.
    if source.canonicalize()?.file_name() != destination.file_name() {
        return Err(Error::new(ErrorKind::InvalidInput, "현재 원본의 정확한 파일 이름이 필요합니다."));
    }
    Ok(())
}

fn active_mutations(store: &WorkspaceStore, workspace: WorkspaceId) -> io::Result<WorkspaceMutations<'_>> {
    let root = store.state().workspace(workspace).and_then(|entry| entry.work_root())
        .ok_or_else(|| Error::new(ErrorKind::NotFound, "workspace has no work folder"))?;
    WorkspaceMutations::for_workspace(root, store.directory(), workspace)
}

fn resolve(side: Side, source: &Endpoint<Binding>, destination: &Endpoint<Binding>) -> io::Result<Endpoint<Binding>> {
    Ok(endpoint_once(match side {
        Side::Source => source,
        Side::Destination => destination,
    }))
}

fn destination(source: &FolderRelativePath, new_name: &str) -> io::Result<FolderRelativePath> {
    let invalid = || Error::new(ErrorKind::InvalidInput, "rename requires a different HWP/HWPX name in the same folder");
    let source = source.as_path();
    let prior_name = source.file_name().ok_or_else(invalid)?;
    let leaf = FolderRelativePath::parse(Path::new(new_name)).map_err(Error::other)?;
    let next = leaf.as_path();
    let extension = source.extension().and_then(OsStr::to_str).ok_or_else(invalid)?;
    if next.file_name() != Some(next.as_os_str())
        || !(extension.eq_ignore_ascii_case("hwp") || extension.eq_ignore_ascii_case("hwpx"))
        || !next.extension().and_then(OsStr::to_str).is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
        || same_windows_name(prior_name, next.as_os_str())
    {
        return Err(invalid());
    }
    FolderRelativePath::parse(&source.parent().ok_or_else(invalid)?.join(next)).map_err(Error::other)
}

fn same_windows_name(left: &OsStr, right: &OsStr) -> bool {
    windows::core::link!("kernel32.dll" "system" fn CompareStringOrdinal(
        left: *const u16, left_len: i32, right: *const u16, right_len: i32, ignore_case: i32,
    ) -> i32);
    let left: Vec<_> = left.encode_wide().collect();
    let right: Vec<_> = right.encode_wide().collect();
    unsafe { CompareStringOrdinal(left.as_ptr(), left.len() as i32, right.as_ptr(), right.len() as i32, 1) == 2 }
}

fn open_rename_source(path: &Path) -> io::Result<File> {
    const DELETE_AND_READ: u32 = 0x10000 | 0x8000_0000;
    const SHARE_READ: u32 = 1;
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const REPARSE_POINT: u32 = 0x400;
    let file = OpenOptions::new().access_mode(DELETE_AND_READ).share_mode(SHARE_READ)
        .custom_flags(OPEN_REPARSE_POINT).open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.file_attributes() & REPARSE_POINT != 0 || metadata.permissions().readonly() {
        return Err(Error::new(ErrorKind::PermissionDenied, "source is not a writable regular document"));
    }
    Ok(file)
}

fn rename_handle(file: &File, destination: &Path) -> io::Result<()> {
    // FileRenameInfo uses an aligned header followed by a variable UTF-16 file name.
    #[repr(C)]
    struct RenameInfo {
        flags: u32,
        root: *mut c_void,
        name_bytes: u32,
        name: [u16; 1],
    }
    windows::core::link!("kernel32.dll" "system" fn SetFileInformationByHandle(
        file: *mut c_void, class: i32, buffer: *const c_void, length: u32,
    ) -> windows::core::BOOL);
    let name: Vec<_> = destination.as_os_str().encode_wide().collect();
    let name_bytes = u32::try_from(name.len() * 2).map_err(Error::other)?;
    let length = (offset_of!(RenameInfo, name) + name_bytes as usize + size_of::<u16>()).max(size_of::<RenameInfo>());
    let mut buffer = vec![0usize; length.div_ceil(size_of::<usize>())];
    let info = buffer.as_mut_ptr().cast::<RenameInfo>();
    // A zero ReplaceIfExists field is the atomic no-clobber request.
    unsafe {
        std::ptr::addr_of_mut!((*info).name_bytes).write(name_bytes);
        std::ptr::copy_nonoverlapping(name.as_ptr(), std::ptr::addr_of_mut!((*info).name).cast(), name.len());
        if !SetFileInformationByHandle(file.as_raw_handle(), 3, info.cast(), length as u32).as_bool() {
            return Err(Error::last_os_error());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use crate::{DocumentFormat, Paragraph, ReplaceText, TextRange, document_history::WorkspaceHistory, open};
    use crate::workspaces::{WorkspaceChange, WorkspaceCommand};

    fn relative(path: &str) -> FolderRelativePath {
        FolderRelativePath::parse(Path::new(path)).unwrap()
    }

    #[test]
    fn nr24_document_move_checks_both_folders_and_preserves_history() -> io::Result<()> {
        let scratch = tempfile::tempdir()?;
        let profile = scratch.path().join("profile");
        let root = scratch.path().join("work");
        fs::create_dir(&profile)?;
        fs::create_dir_all(root.join("출발/문서"))?;
        fs::create_dir_all(root.join("도착/문서"))?;
        let mut store = WorkspaceStore::open(&profile).map_err(Error::other)?;
        store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
        let other = store.state().active_workspace().unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
        let workspace = store.state().active_workspace().unwrap();
        store.set_work_root(workspace, Some(&root)).map_err(Error::other)?;
        for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let name = format!("원본.{ext}");
            let source = relative(&format!("출발/문서/{name}"));
            let from = root.join(source.as_path());
            let target_parent = relative("도착/문서");
            let to = root.join(target_parent.as_path()).join(&name);
            let mut editor = open();
            let version = editor.create_document().unwrap();
            let (_, event) = editor.save_document_with_automatic_history(version, Some(from.clone()), &mut store, workspace)
                .map_err(|error| Error::other(format!("{error:?}")))?;
            let event = event.map_err(|error| Error::other(format!("{error:?}")))?;
            let id = editor.workspace_history_document_id(version, &mut store, workspace)?.unwrap();
            let bytes = fs::read(&from)?;
            let identity = LinkedFileIdentity::read(&File::open(&from)?)?;
            let prepare = |store: &mut WorkspaceStore| store.prepare_document_move(workspace, source.clone(), &target_parent);
            assert!(store.prepare_document_move(workspace, source.clone(), &relative("출발/문서")).is_err());
            assert!(store.prepare_document_move(workspace, source.clone(), &FolderRelativePath::root()).is_err());
            assert!(store.prepare_document_move(workspace, relative(&format!("출발/문서/원본.{}", ext.to_uppercase())), &target_parent).is_err());
            let lock_file = |store: &WorkspaceStore, flag| active_mutations(store, workspace)?.protect_file(&source, flag);
            let lock_directory = |store: &WorkspaceStore, path, flag| {
                active_mutations(store, workspace)?.protect_directory(&relative(path), flag)
            };
            let pending = prepare(&mut store)?;
            lock_file(&store, true)?;
            assert!(store.commit_document_move(pending).is_err());
            lock_file(&store, false)?;
            for ancestor in ["출발", "도착"] {
                let pending = prepare(&mut store)?;
                lock_directory(&store, ancestor, true)?;
                assert!(store.commit_document_move(pending).is_err());
                lock_directory(&store, ancestor, false)?;
            }
            let pending = prepare(&mut store)?;
            fs::write(&to, b"occupied")?;
            assert!(store.commit_document_move(pending).is_err());
            assert_eq!(fs::read(&to)?, b"occupied");
            fs::remove_file(&to)?;
            let pending = prepare(&mut store)?;
            fs::rename(root.join("도착/문서"), root.join("도착/임시"))?;
            fs::create_dir(root.join("도착/문서"))?;
            assert!(store.commit_document_move(pending).is_err());
            fs::remove_dir(root.join("도착/문서"))?;
            fs::rename(root.join("도착/임시"), root.join("도착/문서"))?;
            let pending = prepare(&mut store)?;
            let spare = from.with_extension("held");
            fs::rename(&from, &spare)?;
            fs::write(&from, &bytes)?;
            assert!(store.commit_document_move(pending).is_err());
            fs::remove_file(&from)?;
            fs::rename(spare, &from)?;
            let pending = prepare(&mut store)?;
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
            assert!(store.commit_document_move(pending).is_err());
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            assert_eq!(fs::read(&from)?, bytes);
            assert!(!to.exists());
            let pending = prepare(&mut store)?;
            store.commit_document_move(pending)?;
            assert!(!from.exists());
            assert_eq!(fs::read(&to)?, bytes);
            assert_eq!(LinkedFileIdentity::read(&File::open(&to)?)?, identity);
            let reopened = editor.open_file(to).map_err(|error| Error::other(format!("{error:?}")))?;
            assert_eq!(editor.workspace_history_document_id(reopened, &mut store, workspace)?, Some(id.clone()));
            let history = WorkspaceHistory::open(&mut store, workspace).map_err(|error| Error::other(format!("{error:?}")))?;
            assert_eq!(history.read(&id, format, &event).unwrap(), Some(bytes));
        }
        Ok(())
    }

    #[test]
    fn nr24_document_rename_preserves_file_and_git_history() -> io::Result<()> {
        let scratch = tempfile::tempdir()?;
        let profile = scratch.path().join("profile");
        let root = scratch.path().join("work");
        fs::create_dir(&profile)?;
        fs::create_dir(&root)?;
        let mut store = WorkspaceStore::open(&profile).map_err(Error::other)?;
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "업무" }).map_err(Error::other)?
        else { panic!("expected workspace") };
        store.set_work_root(workspace, Some(&root)).map_err(Error::other)?;

        for (suffix, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let source = format!("원본.{suffix}");
            let target = format!("변경.{suffix}");
            let from = root.join(&source);
            let to = root.join(&target);
            let mut editor = open();
            let version = editor.create_document().map_err(|error| Error::other(format!("{error:?}")))?;
            let (_, history) = editor.save_document_with_automatic_history(version, Some(from.clone()), &mut store, workspace)
                .map_err(|error| Error::other(format!("{error:?}")))?;
            let event = history.map_err(|error| Error::other(format!("{error:?}")))?;
            let id = editor.workspace_history_document_id(version, &mut store, workspace)?.unwrap();
            let bytes = fs::read(&from)?;
            let identity = LinkedFileIdentity::read(&File::open(&from)?)?;
            let prepared = store.prepare_document_rename(workspace, relative(&source), &target)?;
            let paragraph = Paragraph { section: 0, index: 0 };
            let edited = editor.replace_text(ReplaceText {
                version, range: TextRange { paragraph, bytes: 0..0 }, replacement: "미저장",
            }).unwrap();
            // Same path and identity with changed bytes must fail against the saved baseline.
            fs::write(&from, b"external edit")?;
            assert!(editor.rename_workspace_binding(edited, &mut store, prepared).is_err());
            assert_eq!(fs::read(&from)?, b"external edit");
            assert!(!to.exists());
            fs::write(&from, &bytes)?;
            let prepared = store.prepare_document_rename(workspace, relative(&source), &target)?;
            assert!(editor.rename_workspace_binding(version, &mut store, prepared).is_err());
            let prepared = store.prepare_document_rename(workspace, relative(&source), &target)?;
            let renamed = editor.rename_workspace_binding(edited, &mut store, prepared)?;
            assert_eq!(renamed, to.canonicalize()?);
            assert_eq!(editor.paragraph(edited, paragraph).unwrap(), "미저장");
            assert_eq!(editor.workspace_history_document_id(edited, &mut store, workspace)?, Some(id.clone()));
            assert!(!from.exists());
            assert_eq!(fs::read(&to)?, bytes);
            assert_eq!(LinkedFileIdentity::read(&File::open(&to)?)?, identity);
            let reopened = editor.open_file(to).map_err(|error| Error::other(format!("{error:?}")))?;
            assert_eq!(editor.workspace_history_document_id(reopened, &mut store, workspace)?, Some(id.clone()));
            let history = WorkspaceHistory::open(&mut store, workspace).map_err(|error| Error::other(format!("{error:?}")))?;
            assert_eq!(history.read(&id, format, &event).unwrap(), Some(bytes));
        }
        Ok(())
    }

    #[test]
    fn nr24_document_rename_rechecks_owner_protection_and_destination() -> io::Result<()> {
        let scratch = tempfile::tempdir()?;
        let profile = scratch.path().join("profile");
        let root = scratch.path().join("work");
        fs::create_dir(&profile)?;
        fs::create_dir_all(root.join("nested"))?;
        let mut store = WorkspaceStore::open(&profile).map_err(Error::other)?;
        let WorkspaceChange::WorkspaceCreated(other) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).map_err(Error::other)?
        else { panic!("expected workspace") };
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "업무" }).map_err(Error::other)?
        else { panic!("expected workspace") };
        store.set_work_root(workspace, Some(&root)).map_err(Error::other)?;
        let source = relative("nested/source.hwp");
        let from = root.join(source.as_path());
        let to = root.join("nested/new.hwp");
        fs::write(&from, b"original")?;
        let prepare = |store: &mut WorkspaceStore| store.prepare_document_rename(workspace, source.clone(), "new.hwp");
        for invalid in ["SOURCE.HWP", "source.hwp", "elsewhere/new.hwp", "../new.hwp", "new.hwpx", "CON.hwp"] {
            assert!(store.prepare_document_rename(workspace, source.clone(), invalid).is_err());
        }
        let ticket = prepare(&mut store)?;
        fs::write(&to, b"occupied")?;
        assert!(prepare(&mut store).is_err());
        assert!(store.commit_document_rename(ticket).is_err());
        assert_eq!(fs::read(&to)?, b"occupied");
        fs::remove_file(&to)?;

        for file in [true, false] {
            let ticket = prepare(&mut store)?;
            let protection = active_mutations(&store, workspace)?;
            let protect = |lock| if file { protection.protect_file(&source, lock) }
                else { protection.protect_directory(&relative("nested"), lock) };
            protect(true)?;
            drop(protection);
            assert!(store.commit_document_rename(ticket).is_err());
            let protection = active_mutations(&store, workspace)?;
            if file { protection.protect_file(&source, false)?; }
            else { protection.protect_directory(&relative("nested"), false)?; }
        }

        let ticket = prepare(&mut store)?;
        let reader = OpenOptions::new().read(true).share_mode(1).open(&from)?;
        assert!(store.commit_document_rename(ticket).is_err());
        drop(reader);

        let ticket = prepare(&mut store)?;
        let outside = scratch.path().join("outside");
        fs::create_dir(&outside)?;
        fs::write(outside.join("source.hwp"), b"outside")?;
        fs::rename(root.join("nested"), root.join("held"))?;
        let junction = root.join("nested");
        let created = std::process::Command::new("cmd.exe").args(["/d", "/c", "mklink", "/j"])
            .arg(&junction).arg(&outside).output()?;
        assert!(created.status.success(), "{}", String::from_utf8_lossy(&created.stderr));
        assert!(store.commit_document_rename(ticket).is_err());
        assert!(prepare(&mut store).is_err());
        assert_eq!(fs::read(outside.join("source.hwp"))?, b"outside");
        assert!(!outside.join("new.hwp").exists());
        fs::remove_dir(junction)?;
        fs::rename(root.join("held"), root.join("nested"))?;

        let ticket = prepare(&mut store)?;
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).map_err(Error::other)?;
        assert!(store.commit_document_rename(ticket).is_err());
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).map_err(Error::other)?;
        let ticket = prepare(&mut store)?;
        fs::rename(&from, from.with_extension("old"))?;
        fs::write(&from, b"original")?;
        assert!(store.commit_document_rename(ticket).is_err());
        assert_eq!(fs::read(&from)?, b"original");
        assert!(!to.exists());
        Ok(())
    }
}
