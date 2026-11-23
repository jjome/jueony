#[cfg(feature = "workspace-reparse-tests")]
use std::os::windows::fs::symlink_dir;
#[cfg(feature = "workspace-reparse-tests")]
use std::process::Command;

use super::*;
use crate::workspaces::{
    WorkspaceChange, WorkspaceCommand, WorkspaceError, WorkspaceId, WorkspaceStore, WorkspaceStoreError,
};

fn workspace(store: &mut WorkspaceStore, name: &str) -> WorkspaceId {
    match store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() {
        WorkspaceChange::WorkspaceCreated(id) => id,
        change => panic!("workspace was not created: {change:?}"),
    }
}

fn relative(path: &str) -> FolderRelativePath {
    FolderRelativePath::parse(Path::new(path)).unwrap()
}

#[test]
fn roots_reopen_per_workspace_and_detaching_a_missing_root_leaves_files_intact() {
    let trial = tempfile::tempdir().unwrap();
    let session = trial.path().join("업무 상태");
    let alpha = trial.path().join("원본 A");
    let beta = trial.path().join("원본 B");
    let moved = trial.path().join("옮긴 원본");
    fs::create_dir(&session).unwrap();
    fs::create_dir_all(alpha.join("상위").join("하위")).unwrap();
    fs::write(alpha.join("첫 근거.txt"), b"first original").unwrap();
    fs::write(alpha.join("상위/하위/안쪽.txt"), b"nested original").unwrap();
    fs::create_dir(&beta).unwrap();
    fs::write(beta.join("별도.txt"), b"independent original").unwrap();
    let mut store = WorkspaceStore::open(&session).unwrap();
    let first = workspace(&mut store, "업무 A");
    let second = workspace(&mut store, "업무 B");
    let legacy = fs::read_to_string(session.join("workspaces.json")).unwrap();
    assert!(!legacy.contains("linked_folders"));
    store = WorkspaceStore::open(&session).unwrap();
    assert!(store.state().workspace(first).unwrap().linked_folders().is_empty());

    let root_a = store.attach_folder(first, &alpha).unwrap();
    let extra_root = store.attach_folder(first, &beta).unwrap();
    let root_b = store.attach_folder(second, &beta).unwrap();
    assert_ne!(extra_root, root_b);
    let saved = store.state().clone();
    assert!(matches!(store.attach_folder(first, &fs::canonicalize(&alpha).unwrap()),
        Err(WorkspaceStoreError::Command(WorkspaceError::DuplicateFolder))));
    assert!(matches!(store.detach_folder(second, root_a),
        Err(WorkspaceStoreError::Command(WorkspaceError::FolderNotInWorkspace))));
    assert_eq!(store.state(), &saved);
    drop(store);

    let mut reopened = WorkspaceStore::open(&session).unwrap();
    assert_eq!(reopened.state(), &saved);
    assert_eq!(reopened.state().workspace(first).unwrap().linked_folders().len(), 2);
    assert_eq!(reopened.state().workspace(second).unwrap().linked_folders().len(), 1);
    assert!(matches!(reopened.list_folder(second, root_a, &FolderRelativePath::root()),
        Err(LinkedFolderError::NotAttached)));
    assert_eq!(reopened.state().linked_folder(first, root_a).unwrap().directory(), fs::canonicalize(&alpha).unwrap());
    let listing = reopened.list_folder(first, root_a, &FolderRelativePath::root()).unwrap();
    assert_eq!(listing.skipped, 0);
    assert_eq!(listing.entries, vec![
        FolderEntry { kind: FolderEntryKind::Directory, path: relative("상위") },
        FolderEntry { kind: FolderEntryKind::File, path: relative("첫 근거.txt") },
    ]);
    let nested = reopened.list_folder(first, root_a, &relative("상위/하위")).unwrap();
    assert_eq!(nested.entries, vec![FolderEntry { kind: FolderEntryKind::File, path: relative("상위/하위/안쪽.txt") }]);
    assert_eq!(reopened.list_folder(second, root_b, &FolderRelativePath::root()).unwrap().entries,
        vec![FolderEntry { kind: FolderEntryKind::File, path: relative("별도.txt") }]);

    fs::rename(&alpha, &moved).unwrap();
    assert!(matches!(reopened.list_folder(first, root_a, &FolderRelativePath::root()),
        Err(LinkedFolderError::Io(error)) if error.kind() == io::ErrorKind::NotFound));
    reopened.detach_folder(first, root_a).unwrap();
    assert_eq!(fs::read(moved.join("첫 근거.txt")).unwrap(), b"first original");
    assert_eq!(fs::read(moved.join("상위/하위/안쪽.txt")).unwrap(), b"nested original");
    assert_eq!(fs::read(beta.join("별도.txt")).unwrap(), b"independent original");
    let final_state = WorkspaceStore::open(&session).unwrap();
    assert!(final_state.state().linked_folder(first, root_a).is_none());
    assert!(final_state.state().linked_folder(first, extra_root).is_some());
    assert!(final_state.state().linked_folder(second, root_b).is_some());
}

#[test]
fn rejects_relative_escape_root_prefixes_streams_and_devices() {
    assert_eq!(relative("a/한글/file.txt"), relative(r"a\한글\file.txt"));
    for candidate in [
        "..", "../outside", "a\\..\\outside", "a/./b", "a//b", "a/", r"\absolute",
        r"C:\absolute", "C:relative", r"\\server\share", r"\\?\C:\absolute",
        "note.txt:other-stream", "file.", "name ", "NUL.txt", "COM¹.txt", "CONIN$",
    ] {
        assert!(matches!(FolderRelativePath::parse(Path::new(candidate)), Err(LinkedFolderError::InvalidRelativePath)),
            "accepted {candidate:?}");
    }
    let long = vec!["depth"; MAX_PATH_COMPONENTS + 1].join("/");
    assert!(matches!(FolderRelativePath::parse(Path::new(&long)), Err(LinkedFolderError::InvalidRelativePath)));
}

#[test]
fn reads_one_local_document_without_changing_sources_and_rejects_locked_or_oversized_files() {
    use crate::{DocumentFormat, open};

    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("profile");
    let root = scratch.path().join("linked");
    fs::create_dir(&profile).unwrap();
    fs::create_dir_all(root.join("하위")).unwrap();
    let mut store = WorkspaceStore::open(&profile).unwrap();
    let owner = workspace(&mut store, "담당 업무");
    let other = workspace(&mut store, "다른 업무");
    let folder = store.attach_folder(owner, &root).unwrap();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let formats = [("하위/공문 📝.HWP", DocumentFormat::Hwp), ("서식.Hwpx", DocumentFormat::Hwpx)];
    for (name, format) in formats {
        let path = root.join(name);
        let bytes = editor.encode_document(blank, format).unwrap();
        fs::write(&path, &bytes).unwrap();
        assert_eq!(store.read_linked_document(owner, folder, &relative(name)).unwrap(), bytes);
        assert!(matches!(store.read_linked_document(other, folder, &relative(name)), Err(LinkedFolderError::NotAttached)));
        let writer = OpenOptions::new().write(true).open(&path).unwrap();
        assert!(matches!(store.read_linked_document(owner, folder, &relative(name)), Err(LinkedFolderError::Io(_))));
        drop(writer);
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
    fs::write(root.join("empty.hwp"), []).unwrap();
    fs::write(root.join("other.txt"), b"untouched").unwrap();
    assert!(matches!(store.read_linked_document(owner, folder, &relative("other.txt")), Err(LinkedFolderError::UnsupportedDocument)));
    assert!(matches!(store.read_linked_document(owner, folder, &relative("empty.hwp")), Err(LinkedFolderError::UnsupportedDocument)));
    let large = File::create(root.join("large.HWPX")).unwrap();
    large.set_len(MAX_LINKED_DOCUMENT_BYTES + 1).unwrap();
    drop(large);
    assert!(matches!(store.read_linked_document(owner, folder, &relative("large.HWPX")), Err(LinkedFolderError::DocumentTooLarge)));
}

#[test]
#[cfg(feature = "workspace-reparse-tests")]
#[ignore = "requires Windows permission to create directory reparse points"]
fn junctions_and_symlinks_cannot_redirect_a_folder_listing() {
    let trial = tempfile::tempdir().unwrap();
    let session = trial.path().join("session");
    let root = trial.path().join("root");
    let outside = trial.path().join("outside");
    let moved = trial.path().join("moved");
    for folder in [&session, &root, &outside] {
        fs::create_dir(folder).unwrap();
    }
    fs::write(root.join("local.txt"), b"local").unwrap();
    fs::write(outside.join("outside.txt"), b"keep outside").unwrap();
    let mut store = WorkspaceStore::open(&session).unwrap();
    let owner = workspace(&mut store, "업무");
    let folder = store.attach_folder(owner, &root).unwrap();
    let junction = root.join("junction");
    junction_to(&junction, &outside);
    let symlink = root.join("symlink");
    let skipped = match symlink_dir(&outside, &symlink) {
        Ok(()) => {
            assert!(matches!(store.list_folder(owner, folder, &relative("symlink")), Err(LinkedFolderError::ReparsePoint)));
            2
        }
        Err(error) if error.raw_os_error() == Some(1314) => {
            eprintln!("Windows symlink privilege unavailable; actual junction still exercised");
            1
        }
        Err(error) => panic!("unexpected symbolic-link failure: {error}"),
    };
    let listing = store.list_folder(owner, folder, &FolderRelativePath::root()).unwrap();
    assert_eq!(listing.entries, vec![FolderEntry { kind: FolderEntryKind::File, path: relative("local.txt") }]);
    assert_eq!(listing.skipped, skipped);
    assert!(matches!(store.list_folder(owner, folder, &relative("junction")), Err(LinkedFolderError::ReparsePoint)));
    assert!(matches!(store.attach_folder(owner, &junction), Err(WorkspaceStoreError::Folder(LinkedFolderError::ReparsePoint))));
    assert!(matches!(store.attach_folder(owner, &root.join("local.txt")), Err(WorkspaceStoreError::Folder(LinkedFolderError::NotDirectory))));
    fs::remove_dir(&junction).unwrap();
    if skipped == 2 {
        fs::remove_dir(&symlink).unwrap();
    }

    fs::rename(&root, &moved).unwrap();
    junction_to(&root, &outside);
    assert!(matches!(store.list_folder(owner, folder, &FolderRelativePath::root()), Err(LinkedFolderError::ReparsePoint)));
    store.detach_folder(owner, folder).unwrap();
    assert_ne!(fs::symlink_metadata(&root).unwrap().file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT, 0);
    assert_eq!(fs::read(outside.join("outside.txt")).unwrap(), b"keep outside");
    assert_eq!(fs::read(moved.join("local.txt")).unwrap(), b"local");
    fs::remove_dir(&root).unwrap();
}

#[test]
fn checked_path_pins_ancestors_against_rename_during_listing() {
    let trial = tempfile::tempdir().unwrap();
    let parent = trial.path().join("parent");
    let nested = parent.join("nested");
    let renamed = trial.path().join("renamed");
    fs::create_dir_all(&nested).unwrap();
    let pin = CheckedDirectory::open(&nested).unwrap();
    assert!(fs::rename(&parent, &renamed).is_err());
    assert!(pin.path.is_dir());
    drop(pin);
    fs::rename(&parent, &renamed).unwrap();
    assert!(renamed.join("nested").is_dir());
}

#[cfg(feature = "workspace-reparse-tests")]
fn junction_to(junction: &Path, target: &Path) {
    // Junctions need no global symlink privilege. Both paths are inside the test fixture.
    let output = Command::new("cmd.exe").args(["/d", "/c", "mklink", "/j"])
        .arg(junction).arg(target).output().unwrap();
    assert!(output.status.success(), "{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
}
