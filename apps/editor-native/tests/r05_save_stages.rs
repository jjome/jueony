//! R05 (NR-17): the save use case through the public editor, with workspace history as its
//! follow-up and a recovery draft beside it.
//!
//! Each refusal names its stage, and a refusal at the encode or disk stage leaves the current file,
//! its history and the draft as they were. Only a verified save reaches the history, with exactly
//! the published bytes. An unverified publication is the readback stage: the file may have
//! changed, nothing reaches the history, and the binding refuses a second write.
#![cfg(windows)]

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, DraftId, DraftRecovery, DraftSnapshot, FileError, Jueony,
    Paragraph, ReplaceText, SaveStage, TextRange, open,
    document_history::WorkspaceHistory,
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceId, WorkspaceStore},
};
use std::{fs, os::windows::fs::OpenOptionsExt, path::PathBuf};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const SAVED: &str = "저장한 본문";
const EDITED: &str = "저장하지 못한 본문";

/// A workspace whose work root holds one saved document, an edit of it and a draft of that edit.
struct Fixture {
    _scratch: tempfile::TempDir,
    _recovery_directory: tempfile::TempDir,
    store: WorkspaceStore,
    workspace: WorkspaceId,
    root: PathBuf,
    path: PathBuf,
    editor: Jueony,
    saved: DocumentVersion,
    edited: DocumentVersion,
    bytes: Vec<u8>,
    document: String,
    history: WorkspaceHistory,
    drafts: DraftRecovery,
    draft: DraftId,
}

fn fixture(extension: &str, format: DocumentFormat) -> Fixture {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().join("work");
    fs::create_dir_all(&root).unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "저장 단계" }).unwrap() else { panic!("workspace") };
    store.set_work_root(workspace, Some(&root)).unwrap();
    let path = root.join(format!("문서.{extension}"));
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let saved = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: SAVED,
    }).unwrap();
    let (receipt, event) = editor.save_document_with_automatic_history(saved, Some(path.clone()), &mut store, workspace).unwrap();
    assert_eq!((receipt.version, receipt.format), (saved, format));
    event.unwrap();
    let bytes = fs::read(&path).unwrap();
    let document = editor.workspace_history_document_id(saved, &mut store, workspace).unwrap().unwrap();
    let history = WorkspaceHistory::open_existing(&mut store, workspace).unwrap().unwrap();
    let edited = editor.replace_text(ReplaceText {
        version: saved, range: TextRange { paragraph: BODY, bytes: 0..SAVED.len() }, replacement: EDITED,
    }).unwrap();
    let recovery_directory = tempfile::tempdir().unwrap();
    let drafts = DraftRecovery::open(recovery_directory.path()).unwrap();
    let draft = drafts.publish(None, &DraftSnapshot::capture(&editor, edited, format).unwrap()).unwrap();
    Fixture {
        _scratch: scratch, _recovery_directory: recovery_directory, store, workspace, root, path, editor,
        saved, edited, bytes, document, history, drafts, draft,
    }
}

/// A new editor restores the draft with the unsaved edit, unbound.
fn assert_draft_kept(fixture: &Fixture) {
    let mut restarted = open();
    let restored = fixture.drafts.read(&fixture.draft).unwrap().unwrap().restore(&mut restarted).unwrap();
    assert_eq!(restarted.paragraph(restored, BODY), Ok(EDITED));
    assert_eq!(restarted.save_document(restored), Err(FileError::NoFileBinding));
}

#[test]
fn r05_only_a_verified_save_reaches_history_and_every_refusal_keeps_file_history_and_draft() {
    for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
        let mut f = fixture(extension, format);
        let versions = f.history.versions(&f.document, format).unwrap();
        assert!(!versions.is_empty());
        let unchanged = |f: &Fixture| {
            assert_eq!(fs::read(&f.path).unwrap(), f.bytes);
            assert_eq!(f.history.versions(&f.document, format).unwrap(), versions);
            assert_draft_kept(f);
        };

        // Encode stage: a revision that is no longer current is refused before any file work.
        let stale = f.editor.save_document_with_automatic_history(f.saved, None, &mut f.store, f.workspace)
            .map(drop).unwrap_err();
        assert_eq!(stale, FileError::Document(DocumentError::StaleVersion));
        assert_eq!(stale.save_stage(), SaveStage::Encode);
        unchanged(&f);

        // Disk stage: a reader that denies deletion blocks the atomic replacement.
        let lock = fs::OpenOptions::new().read(true).share_mode(3).open(&f.path).unwrap();
        let locked = f.editor.save_document_with_automatic_history(f.edited, None, &mut f.store, f.workspace)
            .map(drop).unwrap_err();
        drop(lock);
        assert!(matches!(locked, FileError::PermissionDenied | FileError::WriteFailed), "{locked:?}");
        assert_eq!(locked.save_stage(), SaveStage::Disk);
        assert!(locked.save_stage().current_file_unchanged());
        unchanged(&f);

        // Disk stage: a save as onto an existing file is refused before encoding.
        let existing = f.root.join(format!("기존.{extension}"));
        fs::write(&existing, b"existing").unwrap();
        let taken = f.editor.save_document_with_automatic_history(f.edited, Some(existing.clone()), &mut f.store, f.workspace)
            .map(drop).unwrap_err();
        assert_eq!(taken, FileError::TargetExists);
        assert_eq!(fs::read(&existing).unwrap(), b"existing");
        unchanged(&f);

        // A verified save records exactly the published bytes once, and the draft is still there.
        let (receipt, event) = f.editor.save_document_with_automatic_history(f.edited, None, &mut f.store, f.workspace)
            .unwrap();
        assert_eq!((receipt.version, receipt.path.clone()), (f.edited, f.path.clone()));
        let name = event.unwrap();
        let published = fs::read(&f.path).unwrap();
        assert_eq!(published, f.editor.encode_document(f.edited, format).unwrap());
        let after = f.history.versions(&f.document, format).unwrap();
        assert_eq!(after.len(), versions.len() + 1, "{extension}");
        let recorded = after.iter().find(|version| version.name == name).expect("the verified save's version");
        assert_eq!(f.history.read_version(&f.document, format, &recorded.id).unwrap(), Some(published));
        assert_draft_kept(&f);
        assert!(f.drafts.discard(&f.draft).unwrap());
        println!("{extension}: encode and disk refusals kept the file, history and draft; one verified version");
    }
}

/// The published original is held open for writing while it is read back, as the Win32 tests do.
#[cfg(feature = "native-isolated-desktop-tests")]
#[test]
fn r05_an_unverified_save_is_the_readback_stage_records_no_history_and_refuses_a_second_write() {
    use std::{cell::RefCell, rc::Rc};
    for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
        let mut f = fixture(extension, format);
        let versions = f.history.versions(&f.document, format).unwrap();
        let held = Rc::new(RefCell::new(None));
        let retained = Rc::clone(&held);
        let expected = f.path.clone();
        jueony_editor_native::observe_next_save_readback(move |path| {
            assert_eq!(path.canonicalize().unwrap(), expected.canonicalize().unwrap());
            *retained.borrow_mut() = Some(fs::OpenOptions::new().write(true).share_mode(7).open(path).unwrap());
        });
        let unknown = f.editor.save_document_with_automatic_history(f.edited, None, &mut f.store, f.workspace)
            .map(drop).unwrap_err();
        assert!(held.borrow_mut().take().is_some(), "the readback was never contested");
        assert_eq!(unknown, FileError::OutcomeUnknown);
        assert_eq!(unknown.save_stage(), SaveStage::Readback);
        assert!(!unknown.save_stage().current_file_unchanged());

        // The bytes were published, but nothing reached the history and the draft stays.
        let published = fs::read(&f.path).unwrap();
        assert_ne!(published, f.bytes);
        assert_eq!(published, f.editor.encode_document(f.edited, format).unwrap());
        assert_eq!(f.history.versions(&f.document, format).unwrap(), versions);
        assert_draft_kept(&f);

        // The same binding refuses a second write without publishing again.
        let again = f.editor.save_document(f.edited).unwrap_err();
        assert_eq!(again, FileError::OutcomeUnknown);
        assert_eq!(fs::read(&f.path).unwrap(), published);

        // A new file and an explicit reopen both work.
        let copy = f.root.join(format!("사본.{extension}"));
        f.editor.save_new_file(f.edited, copy.clone()).unwrap();
        assert_eq!(fs::read(&copy).unwrap(), published);
        let mut reopened = open();
        let version = reopened.open_file(f.path.clone()).unwrap();
        assert_eq!(reopened.paragraph(version, BODY), Ok(EDITED));
        assert_eq!(f.history.versions(&f.document, format).unwrap(), versions);
        println!("{extension}: unverified publication refused a second write and recorded no history");
    }
}
