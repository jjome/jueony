use std::fs;

use crate::{
    DocumentFormat, FileError, Paragraph, ReplaceText, TextRange, open,
    document_history::{HistoryError, WorkspaceHistory},
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceRootError, WorkspaceStore},
};

#[test]
fn native_workspace_history() {
    let temp = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(temp.path()).unwrap();
    let mut create_workspace = |name| match store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() {
        WorkspaceChange::WorkspaceCreated(workspace) => workspace,
        other => panic!("unexpected workspace change: {other:?}"),
    };
    let a = create_workspace("A");
    let b = create_workspace("B");
    let root_a = temp.path().join("work-a");
    let root_b = temp.path().join("work-b");
    fs::create_dir(&root_a).unwrap();
    fs::create_dir(&root_b).unwrap();
    store.set_work_root(a, Some(&root_a)).unwrap();
    store.set_work_root(b, Some(&root_b)).unwrap();
    assert!(WorkspaceHistory::open_existing(&mut store, a).unwrap().is_none());
    assert!(!temp.path().join("DocumentHistory").exists());

    let mut editor = open();
    let body = Paragraph { section: 0, index: 0 };
    for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
        let path = root_a.join(format!("source.{extension}"));
        let blank = editor.create_document().unwrap();
        let opened = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: "원본",
        }).unwrap();
        editor.save_new_file(opened, path.clone()).unwrap();
        assert_eq!(editor.save_document(opened).unwrap().path, path);
        if format == DocumentFormat::Hwp {
            assert!(!temp.path().join("DocumentHistory").exists());
        }
        let version = editor.replace_text(ReplaceText {
            version: opened, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: "기록 ",
        }).unwrap();
        let saved = editor.save_workspace_document(version, &mut store, a, "문서", "v1").unwrap();
        assert_eq!(saved.receipt.version, version);
        saved.history.unwrap();
        let first = fs::read(&path).unwrap();
        let history_a = WorkspaceHistory::open_existing(&mut store, a).unwrap().unwrap();
        assert_eq!(history_a.read("문서", format, "v1").unwrap().as_deref(), Some(first.as_slice()));
        let versions = history_a.versions("문서", format).unwrap();
        let [version_row] = versions.as_slice() else { panic!("expected one saved version") };
        assert_eq!(version_row.name, "v1");
        history_a.label_version("문서", format, &version_row.id, "결재 제출본").unwrap();
        let labeled = history_a.version_by_label("문서", format, "결재 제출본").unwrap().unwrap();
        assert_eq!(labeled.id, version_row.id);
        assert_eq!(labeled.name, version_row.name);
        assert_eq!(history_a.labeled_versions("문서", format).unwrap()[0].label, "결재 제출본");
        assert!(version_row.saved_at_ms.is_some());
        assert_eq!(history_a.read_version("문서", format, &version_row.id).unwrap(), Some(first.clone()));
        let other_format = match format {
            DocumentFormat::Hwp => DocumentFormat::Hwpx,
            DocumentFormat::Hwpx => DocumentFormat::Hwp,
        };
        assert_eq!(history_a.read_version("문서", other_format, &version_row.id).unwrap(), None);
        assert_eq!(history_a.read_version("다른 문서", format, &version_row.id).unwrap(), None);
        let history_b = WorkspaceHistory::open(&mut store, b).unwrap();
        assert_eq!(history_b.read("문서", format, "v1").unwrap(), None);
        assert_eq!(history_b.read_version("문서", format, &version_row.id).unwrap(), None);
        assert!(matches!(history_b.label_version("문서", format, &version_row.id, "결재 제출본"),
            Err(HistoryError::Backend(jueony_document_history_gix::Error::InvalidVersion))));
        assert!(history_b.version_by_label("문서", format, "결재 제출본").unwrap().is_none());

        let next = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: "다음 ",
        }).unwrap();
        let duplicate = editor.save_workspace_document(next, &mut store, a, "문서", "v1").unwrap();
        assert_eq!(duplicate.receipt.version, next);
        assert!(matches!(duplicate.history, Err(HistoryError::Backend(_))));
        let second = fs::read(&path).unwrap();
        assert_ne!(first, second);
        assert_eq!(history_a.read("문서", format, "v1").unwrap().as_deref(), Some(first.as_slice()));
        let cross = editor.save_workspace_document(next, &mut store, b, "문서", "v1").unwrap();
        assert_eq!(cross.receipt.path, path);
        assert!(matches!(cross.history, Err(HistoryError::WorkRoot(WorkspaceRootError::OutsideRoot))));
        assert_eq!(history_b.read("문서", format, "v1").unwrap(), None);

        let other_path = root_b.join(format!("source.{extension}"));
        editor.save_new_file(next, other_path.clone()).unwrap();
        editor.save_workspace_document(next, &mut store, b, "문서", "v1").unwrap().history.unwrap();
        assert_eq!(history_b.read("문서", format, "v1").unwrap().as_deref(), Some(fs::read(other_path).unwrap().as_slice()));

        let outside = temp.path().join(format!("outside.{extension}"));
        editor.save_new_file(next, outside.clone()).unwrap();
        let rejected = editor.save_workspace_document(next, &mut store, a, "문서", "outside").unwrap();
        assert_eq!(rejected.receipt.path, outside);
        assert!(matches!(rejected.history, Err(HistoryError::WorkRoot(WorkspaceRootError::OutsideRoot))));
        assert_eq!(history_a.read("문서", format, "outside").unwrap(), None);

        let rebound = editor.open_file(path.clone()).unwrap();
        fs::write(&path, &first).unwrap();
        assert!(matches!(
            editor.save_workspace_document(rebound, &mut store, a, "문서", "external"),
            Err(FileError::ExternalChange)
        ));
        assert_eq!(history_a.read("문서", format, "external").unwrap(), None);
        assert_eq!(fs::read(path).unwrap(), first);
    }
}
