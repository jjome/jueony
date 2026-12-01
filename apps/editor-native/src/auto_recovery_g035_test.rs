//! G035 through the editor's own recovery writer: an unsaved merged table is published into the
//! recovery store of the workspace the window was pinned to, with its dirty state and without its
//! history. A restart while another workspace is active does not offer it; a restart in the owner
//! workspace restores the merged grid as an unbound document.

use super::{AutoRecovery, QUIET_PERIOD, RecoveryUpdate};
use crate::profile_directory::{ProfileArea, ProfileDirectory};
use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, DraftId, DraftRecovery, DraftRecoveryMetadata, DraftSnapshot,
    FileError, Jueony, TableSpanEdit, open,
};
use std::thread;
use std::time::{Duration, Instant};

fn finish(job: &mut AutoRecovery, now: Instant) -> RecoveryUpdate {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let update = job.finish(now);
        if update != RecoveryUpdate::Idle {
            return update;
        }
        assert!(Instant::now() < deadline, "the recovery worker did not finish");
        thread::sleep(Duration::from_millis(10));
    }
}

/// The merged regions and the remaining unmerged cells of the first page.
fn grid(editor: &Jueony, version: DocumentVersion) -> (Vec<(u16, u16)>, Vec<(u16, u16)>) {
    let layout = editor.page_layout(version, 0..1).unwrap();
    let page = &layout.pages[0];
    let mut merged: Vec<_> = page.merged_cells.iter().map(|cell| (cell.row, cell.column)).collect();
    let mut cells: Vec<_> = page.table_cells.iter().map(|cell| (cell.row, cell.column)).collect();
    merged.sort_unstable();
    cells.sort_unstable();
    (merged, cells)
}

fn recovery_scope(base: &std::path::Path) -> ProfileDirectory {
    ProfileDirectory::from_local_app_data(base, ProfileArea::Recovery).unwrap().scope_recovery().unwrap()
}

#[test]
fn g035_unsaved_merged_table_draft_reopens_only_in_its_owner_workspace() {
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let base = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(base.path(), ProfileArea::Recovery).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "이웃 업무" }).unwrap();
        let foreign = workspaces.state().active_workspace().unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "병합 업무" }).unwrap();
        let owner = workspaces.state().active_workspace().unwrap();
        assert_ne!(owner, foreign);
        let location = recovery_scope(base.path());
        assert_eq!(location.recovery_workspace(), Some(owner.get()));

        // An unsaved merge in a document of the requested format.
        let mut editor = open();
        let seed = editor.open_document(include_bytes!("../tests/fixtures/narrow-table.hwpx")).unwrap();
        let bytes = editor.encode_document(seed, format).unwrap();
        let opened = editor.open_document(&bytes).unwrap();
        assert_eq!(grid(&editor, opened), (Vec::new(), vec![(0, 0), (0, 1), (1, 0), (1, 1)]));
        let table = editor.page_layout(opened, 0..1).unwrap().pages[0].table_cells[0].table;
        let merged = editor.edit_table_span(opened, table, TableSpanEdit::Merge { start: (0, 0), end: (0, 1) }).unwrap();
        let shown = grid(&editor, merged);
        assert_eq!(shown, (vec![(0, 0)], vec![(1, 0), (1, 1)]));
        assert!(editor.history_availability(merged).0);
        let captured = DraftRecoveryMetadata {
            workspace_id: None, display_name: "병합 업무 초안".into(), dirty: true, captured_at_ms: 35,
        };

        // The window's recovery writer publishes it after the quiet period.
        let mut recovery = AutoRecovery::new(location);
        let now = Instant::now();
        assert_eq!(recovery.poll(now, Some(merged), |_| panic!("captured before the quiet period")), RecoveryUpdate::Idle);
        let later = now + QUIET_PERIOD;
        recovery.poll(later, Some(merged), |version| {
            Ok(DraftSnapshot::capture(&editor, version, format)?.with_metadata(captured.clone()))
        });
        assert_eq!(finish(&mut recovery, later), RecoveryUpdate::Published);
        drop(recovery);

        // A restart while the other workspace is active offers nothing of the owner's.
        workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: foreign }).unwrap();
        let elsewhere = recovery_scope(base.path());
        assert_eq!(elsewhere.recovery_workspace(), Some(foreign.get()));
        if let Some(directory) = elsewhere.existing().unwrap() {
            assert!(DraftRecovery::open(&directory).unwrap().drafts().unwrap().is_empty());
        }

        // A restart in the owner workspace offers the dirty draft, which restores the merged grid
        // without the session's history and without a file binding.
        workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: owner }).unwrap();
        let home = recovery_scope(base.path());
        let directory = home.existing().unwrap().expect("the owner workspace's recovery store");
        assert_eq!(directory.file_name().and_then(|name| name.to_str()), Some(format!("workspace-{}", owner.get()).as_str()));
        let store = DraftRecovery::open(&directory).unwrap();
        let [id]: [DraftId; 1] = store.drafts().unwrap().try_into().expect("one owner draft");
        let draft = store.read(&id).unwrap().unwrap();
        assert_eq!(draft.format(), format);
        assert_eq!(draft.metadata(), Some(&DraftRecoveryMetadata { workspace_id: Some(owner.get()), ..captured.clone() }));
        assert!(draft.has_verified_integrity_envelope());
        let mut restarted = open();
        let restored = draft.restore(&mut restarted).unwrap();
        assert_eq!(restored.revision, 0);
        assert_eq!(grid(&restarted, restored), shown);
        assert_eq!(restarted.history_availability(restored), (false, false));
        assert_eq!(restarted.undo(restored), Err(DocumentError::HistoryUnavailable));
        assert_eq!(restarted.save_document(restored), Err(FileError::NoFileBinding));
    }
}
