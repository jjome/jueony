//! G070 (NR-17): an approved agent edit of the body before a long table keeps the hidden empty
//! paragraph that ends the section on its own page after the whole table. The proposal goes
//! through the body replacement contract over an injected wire, the local review, the approval
//! with its rechecks and one undoable apply; the result is looked up page by page after the
//! apply, Undo, Redo, a recovery draft and a save, and the edit meets the same protected
//! workspace source and recovery restore as a manual edit.

use std::{cell::RefCell, fs, path::Path};

use super::agent_port_harness_test::{TAB, approve_staged, stage_body_replacement};
use super::*;
use crate::agent_edit_controller::{ReviewApplication, ReviewDecision};
use crate::model_session::ModelSession;
use jueony_editor_native::{
    DraftRecovery,
    workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore},
};

const OWNED: &[u8] = include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/g070-equal-long-owned.hwpx");
const LATER: &[u8] = include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/g070-equal-long-later-section.hwpx");
const BEFORE: &str = "표 앞 본문 😀";
const AFTER: &str = "표 앞 결과 😀";

/// Page index, table frames in sixteenths of a DIP and text of every page.
type Structure = Vec<(u32, Vec<[i64; 4]>, String)>;

fn structure(editor: &Jueony, version: DocumentVersion) -> Structure {
    let total = editor.page_layout(version, 0..1).unwrap().total_pages;
    editor.page_layout(version, 0..total).unwrap().pages.into_iter().map(|page| (
        page.index,
        page.tables.iter().map(|table| [table.x, table.y, table.width, table.height]
            .map(|dip| (dip * 16.0).round() as i64)).collect(),
        page.text.iter().map(|run| run.text.as_str()).collect(),
    )).collect()
}

/// The long 나누지 않음 table, taller than the body with 쪽 영역 안으로 제한 off, stands whole on the
/// page before the last at its anchor, as Hangul 2024 keeps it (12-14); the last page holds only
/// the hidden empty paragraph after it.
fn assert_owner(structure: &Structure, pages: usize) {
    assert_eq!(structure.len(), pages);
    assert_eq!(structure[pages - 2].1.len(), 1, "the page before the last holds the whole long table");
    assert!(structure.last().unwrap().1.is_empty(), "the last page holds only the hidden end paragraph");
}

#[test]
fn g070_agent_body_edit_keeps_the_hidden_end_paragraph_on_the_table_page_in_both_formats() {
    for (fixture, section, pages) in [(OWNED, 0, 2), (LATER, 1, 3)] {
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let scratch = tempfile::tempdir().unwrap();
            let root = scratch.path().join("work");
            fs::create_dir(&root).unwrap();
            let mut store = WorkspaceStore::open(scratch.path()).unwrap();
            let WorkspaceChange::WorkspaceCreated(workspace) =
                store.apply(WorkspaceCommand::CreateWorkspace { name: "표" }).unwrap() else { panic!("workspace") };
            store.set_work_root(workspace, Some(&root)).unwrap();
            let path = root.join(format!("long.{extension}"));
            let input = {
                let mut seed = jueony_editor_native::open();
                let opened = seed.open_document(fixture).unwrap();
                seed.encode_document(opened, format).unwrap()
            };
            fs::write(&path, &input).unwrap();
            let relative = FolderRelativePath::parse(Path::new(path.file_name().unwrap())).unwrap();
            let protect = |store: &WorkspaceStore, protected: bool| {
                let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
                WorkspaceMutations::for_workspace(root, scratch.path(), workspace).unwrap()
                    .protect_file(&relative, protected).unwrap();
            };
            let prefix = Paragraph { section, index: 0 };
            let tail = Paragraph { section, index: 2 };

            let mut preview = Preview::new().unwrap();
            preview.open_file(path.clone()).unwrap();
            let opened = preview.version;
            preview.editor.bind_workspace_edit_policy(opened, Some(scratch.path().to_owned()), path.clone());
            assert_eq!(preview.editor.paragraph(opened, prefix), Ok(BEFORE));
            assert_eq!(preview.editor.paragraph(opened, tail), Ok(""));
            let original = structure(&preview.editor, opened);
            assert_owner(&original, pages);
            let preview = RefCell::new(preview);
            let session = ModelSession::default();

            // A protected source refuses the approved edit exactly as it refuses a manual one.
            protect(&store, true);
            assert_eq!(preview.borrow_mut().editor.replace_text(ReplaceText {
                version: opened, range: TextRange { paragraph: prefix, bytes: 0..0 }, replacement: "수동 ",
            }), Err(DocumentError::ProtectedDocument));
            let id = stage_body_replacement(&session, &preview, "본문", "결과").unwrap();
            assert!(matches!(approve_staged(&session, &preview, id), ReviewApplication::Notice(_)));
            assert_eq!(preview.borrow().version, opened);
            assert_eq!(structure(&preview.borrow().editor, opened), original);
            assert_eq!(fs::read(&path).unwrap(), input);
            protect(&store, false);

            // The approved edit is applied once and the result is looked up page by page.
            let id = stage_body_replacement(&session, &preview, "본문", "결과").unwrap();
            assert!(matches!(approve_staged(&session, &preview, id), ReviewApplication::Changed));
            let mut preview = preview.into_inner();
            let applied = preview.version;
            assert_eq!(applied.revision, opened.revision + 1);
            assert_eq!(preview.editor.paragraph(applied, prefix), Ok(AFTER));
            assert_eq!(preview.editor.paragraph(applied, tail), Ok(""));
            let edited = structure(&preview.editor, applied);
            assert_owner(&edited, pages);
            assert_ne!(edited, original);
            assert_eq!(edited.last(), original.last(), "the table page and its hidden end paragraph did not move");
            for (after, before) in edited.iter().zip(&original) {
                assert_eq!(after.1, before.1, "table frames stay where they were");
            }
            let shown = preview.page().unwrap().index;
            assert_eq!(preview.editor.caret_rect(applied, preview.caret).unwrap().page_index, shown);
            assert_eq!(preview.editor.history_availability(applied), (true, false));

            // Undo and Redo move between the two whole layouts.
            preview.restore_history(false);
            assert_eq!(structure(&preview.editor, preview.version), original);
            assert_eq!(preview.editor.paragraph(preview.version, prefix), Ok(BEFORE));
            preview.restore_history(true);
            let redone = preview.version;
            assert_eq!(structure(&preview.editor, redone), edited);

            // A recovery draft and a saved copy both reopen with the table page owning the end.
            let mut restored = Preview::new().unwrap();
            restored.restore_untitled(&preview.recovery_snapshot(redone).unwrap()).unwrap();
            assert_eq!(structure(&restored.editor, restored.version), edited);
            assert_eq!(restored.editor.paragraph(restored.version, tail), Ok(""));
            let copy = root.join(format!("copy.{extension}"));
            preview.save_new_file(copy.clone()).unwrap();
            let mut reopened = jueony_editor_native::open();
            let version = reopened.open_file(copy).unwrap();
            assert_eq!(structure(&reopened, version), edited);
            assert_eq!(reopened.paragraph(version, tail), Ok(""));
            assert_eq!(fs::read(&path).unwrap(), input);
            println!("{format:?} section {section}: {pages} pages, the agent edit kept the end paragraph on page {pages}");
        }
    }
}

#[test]
fn g070_agent_approval_does_not_survive_a_recovery_restore_of_the_long_table_document() {
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join(format!("long.{extension}"));
        let recovery = scratch.path().join("drafts");
        fs::create_dir(&recovery).unwrap();
        let input = {
            let mut seed = jueony_editor_native::open();
            let opened = seed.open_document(OWNED).unwrap();
            seed.encode_document(opened, format).unwrap()
        };
        fs::write(&path, &input).unwrap();
        let mut preview = Preview::new().unwrap();
        preview.open_file(path.clone()).unwrap();
        let store = DraftRecovery::open(&recovery).unwrap();
        let id = store.publish(None, &preview.recovery_snapshot(preview.version).unwrap()).unwrap();
        let original = structure(&preview.editor, preview.version);
        let preview = RefCell::new(preview);
        let session = ModelSession::default();

        // The user approves, then restores the draft before the edit is applied.
        let staged = stage_body_replacement(&session, &preview, "본문", "결과").unwrap();
        assert!(matches!(session.resolve_document_review(staged, Ok(true)), ReviewDecision::Queue));
        preview.borrow_mut().restore_untitled(&DraftRecovery::open(&recovery).unwrap().read(&id).unwrap().unwrap()).unwrap();
        let restored = preview.borrow().version;
        let page = preview.borrow().page().unwrap().clone();
        assert!(matches!(session.apply_document_review(
            staged, &preview, TAB, || false, || Err("no rewrite scope".to_owned()), || Ok(None),
        ), ReviewApplication::Notice(_)));
        let preview = preview.into_inner();
        assert_eq!(preview.page_with_version(), Some((restored, &page)));
        assert_eq!(preview.editor.paragraph(restored, Paragraph { section: 0, index: 0 }), Ok(BEFORE));
        assert_eq!(structure(&preview.editor, restored), original);
        assert_eq!(preview.editor.history_availability(restored), (false, false));
        assert_eq!(fs::read(&path).unwrap(), input);
    }
}
