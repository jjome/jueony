#![cfg(windows)]

use jueony_editor_native::{
    DocumentFormat, FileError, Paragraph, ReplaceText, TextRange, open,
    document_history::WorkspaceHistory,
    workspace_history_restore::RestoreError,
    workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore},
};
use std::{fs, path::Path};

#[test]
fn workspace_history_restores_exact_bytes_after_explicit_approval() {
    for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().join("work");
        fs::create_dir_all(root.join("nested")).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "복원" }).unwrap() else { panic!() };
        store.set_work_root(workspace, Some(&root)).unwrap();
        let path = root.join("nested").join(format!("source.{extension}"));
        let paragraph = Paragraph { section: 0, index: 0 };
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let old = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "과거🙂",
        }).unwrap();
        let (_, event) = editor.save_document_with_automatic_history(old, Some(path.clone()), &mut store, workspace).unwrap();
        let event = event.unwrap();
        let old_bytes = fs::read(&path).unwrap();
        let current = editor.replace_text(ReplaceText {
            version: old, range: TextRange { paragraph, bytes: 0.."과거🙂".len() }, replacement: "현재",
        }).unwrap();
        editor.save_document_with_automatic_history(current, None, &mut store, workspace).unwrap().1.unwrap();
        let current_bytes = fs::read(&path).unwrap();
        let document = editor.workspace_history_document_id(current, &mut store, workspace).unwrap().unwrap();
        let history = WorkspaceHistory::open_existing(&mut store, workspace).unwrap().unwrap();
        let repository = jueony_document_history_gix::WorkspaceHistory::open((
            store.directory(), std::num::NonZeroU64::new(workspace.get()).unwrap(),
        )).unwrap();
        let (stored_format, other_format) = match format {
            DocumentFormat::Hwp => (jueony_document_history_gix::Format::Hwp, DocumentFormat::Hwpx),
            DocumentFormat::Hwpx => (jueony_document_history_gix::Format::Hwpx, DocumentFormat::Hwp),
        };
        let wrong = editor.encode_document(current, other_format).unwrap();
        // Version times have millisecond resolution. The injected version is strictly the newest, so
        // the current file is not the latest version and a restore must first keep it as a checkpoint.
        std::thread::sleep(std::time::Duration::from_millis(2));
        repository.record(&document, stored_format, "wrong-format", &wrong).unwrap();
        repository.record("another-document", stored_format, "other", &old_bytes).unwrap();
        let foreign = repository.versions("another-document", stored_format).unwrap().remove(0);
        assert!(matches!(editor.review_workspace_restore(current, &mut store, workspace, &foreign.id),
            Err(RestoreError::StaleSelection)));
        let versions = history.versions(&document, format).unwrap();
        let selected = &versions.iter().find(|version| version.name == event).unwrap().id;
        let wrong = &versions.iter().find(|version| version.name == "wrong-format").unwrap().id;
        let approved = editor.review_workspace_restore(current, &mut store, workspace, wrong).unwrap().respond(true).unwrap();
        assert!(matches!(editor.apply_workspace_restore(&mut store, approved), Err(RestoreError::File(FileError::FormatMismatch))));
        assert_eq!(fs::read(&path).unwrap(), current_bytes);
        // A restore refused before the file is written records no before-restore checkpoint.
        assert_eq!(history.versions(&document, format).unwrap(), versions);
        assert!(editor.review_workspace_restore(current, &mut store, workspace, selected).unwrap().respond(false).is_none());

        let file = FolderRelativePath::parse(Path::new("nested").join(format!("source.{extension}")).as_path()).unwrap();
        let folder = FolderRelativePath::parse(Path::new("nested")).unwrap();
        for by_folder in [false, true] {
            let approved = editor.review_workspace_restore(current, &mut store, workspace, selected).unwrap().respond(true).unwrap();
            protect(&store, workspace, &file, &folder, by_folder, true);
            assert!(matches!(editor.apply_workspace_restore(&mut store, approved), Err(RestoreError::Policy(_))));
            assert_eq!(fs::read(&path).unwrap(), current_bytes);
            assert_eq!(history.versions(&document, format).unwrap(), versions);
            protect(&store, workspace, &file, &folder, by_folder, false);
        }
        let stale_workspace = editor.review_workspace_restore(current, &mut store, workspace, selected)
            .unwrap().respond(true).unwrap();
        store.apply(WorkspaceCommand::RenameWorkspace { workspace, name: "재검토".into() }).unwrap();
        assert!(matches!(editor.apply_workspace_restore(&mut store, stale_workspace), Err(RestoreError::StaleSelection)));
        assert_eq!(fs::read(&path).unwrap(), current_bytes);

        let approved = editor.review_workspace_restore(current, &mut store, workspace, selected).unwrap().respond(true).unwrap();
        let stale = editor.review_workspace_restore(current, &mut store, workspace, selected).unwrap().respond(true).unwrap();
        let outcome = editor.apply_workspace_restore(&mut store, approved).unwrap();
        assert_eq!(outcome.receipt.format, format);
        assert_eq!(outcome.receipt.path, path);
        assert_eq!(fs::read(&path).unwrap(), old_bytes);
        assert_eq!(editor.paragraph(outcome.receipt.version, paragraph).unwrap(), "과거🙂");
        assert!(editor.paragraph(current, paragraph).is_err());
        let new_event = outcome.history.unwrap();
        assert!(new_event.starts_with("restore-"));
        assert_eq!(history.read(&document, format, &new_event).unwrap().unwrap(), old_bytes);
        // The current file was kept exactly once, as a before-restore checkpoint, before it was replaced.
        let restored_versions = history.versions(&document, format).unwrap();
        assert_eq!(restored_versions.len(), versions.len() + 2);
        let checkpoints: Vec<_> = restored_versions.iter()
            .filter(|version| version.name.starts_with("before-restore-")).collect();
        assert_eq!(checkpoints.len(), 1);
        assert_eq!(history.read(&document, format, &checkpoints[0].name).unwrap().unwrap(), current_bytes);
        assert!(editor.apply_workspace_restore(&mut store, stale).is_err());

        let reopened = editor.open_file(path.clone()).unwrap();
        assert_eq!(editor.workspace_history_document_id(reopened, &mut store, workspace).unwrap().as_deref(), Some(document.as_str()));
        let approved = editor.review_workspace_restore(reopened, &mut store, workspace, selected).unwrap().respond(true).unwrap();
        fs::write(&path, &current_bytes).unwrap();
        assert!(matches!(editor.apply_workspace_restore(&mut store, approved), Err(RestoreError::File(FileError::ExternalChange))));
        assert_eq!(fs::read(&path).unwrap(), current_bytes);
        println!("{format:?}: exact bytes and history, cancellation, late file/folder protection, stale selection and external edit");
    }
}

fn protect(
    store: &WorkspaceStore, workspace: jueony_editor_native::workspaces::WorkspaceId,
    file: &FolderRelativePath, folder: &FolderRelativePath, by_folder: bool, enabled: bool,
) {
    let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
    let policy = WorkspaceMutations::for_workspace(root, store.directory(), workspace).unwrap();
    if by_folder {
        policy.protect_directory(folder, enabled).unwrap();
    } else {
        policy.protect_file(file, enabled).unwrap();
    }
}
