//! NR-17 recovery lifecycle through the public library, in both native formats.
//!
//! - G035: an unsaved draft restores its document bytes and dirty state after a restart, never
//!   its edit history, and leaves the saved source as it was.
//! - N044: a save refused by a real Windows sharing lock, an editor that is killed afterwards, a
//!   restoring editor that is killed while it owns the draft, the order in which drafts are
//!   offered, a discard approval that expired because a newer checkpoint arrived, and a writer
//!   stopped before it replaced its checkpoint.
//!
//! Child processes of this test binary stand in for the editor that crashes. The parent kills
//! them with `TerminateProcess` and then plays the restarted editor.

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, DraftId, DraftRecovery, DraftRecoveryMetadata, DraftSnapshot,
    FileError, Jueony, Paragraph, ReplaceText, TableSpanEdit, TextRange, open,
};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
/// A one-page document with a single 2×2 table.
const NARROW_TABLE: &[u8] = include_bytes!("fixtures/narrow-table.hwpx");
const PHASE: &str = "JUEONY_NR17_RECOVERY_PHASE";
const DIRECTORY: &str = "JUEONY_NR17_RECOVERY_DIRECTORY";
const FORMAT: &str = "JUEONY_NR17_RECOVERY_FORMAT";
const SCRATCH_PREFIX: &str = "jueony-nr17-recovery-";
const WAIT_LIMIT: Duration = Duration::from_secs(60);

fn extension(format: DocumentFormat) -> &'static str {
    match format {
        DocumentFormat::Hwp => "hwp",
        DocumentFormat::Hwpx => "hwpx",
    }
}

fn fingerprint(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

fn metadata(format: DocumentFormat, workspace_id: Option<u64>) -> DraftRecoveryMetadata {
    DraftRecoveryMetadata {
        workspace_id,
        display_name: format!("미저장 업무 문서.{}", extension(format)),
        dirty: true,
        captured_at_ms: 1_764_547_200_000,
    }
}

fn capture(editor: &Jueony, version: DocumentVersion, format: DocumentFormat) -> DraftSnapshot {
    DraftSnapshot::capture(editor, version, format).unwrap().with_metadata(metadata(format, None))
}

/// Appends `text` to the first body paragraph as one edit.
fn append(editor: &mut Jueony, version: DocumentVersion, text: &str) -> DocumentVersion {
    let end = editor.paragraph(version, BODY).unwrap().len();
    editor.replace_text(ReplaceText {
        version,
        range: TextRange { paragraph: BODY, bytes: end..end },
        replacement: text,
    }).unwrap()
}

/// The merged regions and the remaining unmerged cells of the first page, as the page shows them.
fn merged_grid(editor: &Jueony, version: DocumentVersion) -> (Vec<(u16, u16)>, Vec<(u16, u16)>) {
    let layout = editor.page_layout(version, 0..1).unwrap();
    let page = &layout.pages[0];
    let mut merged: Vec<_> = page.merged_cells.iter().map(|cell| (cell.row, cell.column)).collect();
    let mut cells: Vec<_> = page.table_cells.iter().map(|cell| (cell.row, cell.column)).collect();
    merged.sort_unstable();
    cells.sort_unstable();
    (merged, cells)
}

fn unmerged_grid() -> (Vec<(u16, u16)>, Vec<(u16, u16)>) {
    (Vec::new(), vec![(0, 0), (0, 1), (1, 0), (1, 1)])
}

fn merged_title_grid() -> (Vec<(u16, u16)>, Vec<(u16, u16)>) {
    (vec![(0, 0)], vec![(1, 0), (1, 1)])
}

/// Merges the first row of the fixture table, as the editor's merge command does.
fn merge_title_row(editor: &mut Jueony, version: DocumentVersion) -> DocumentVersion {
    assert_eq!(merged_grid(editor, version), unmerged_grid());
    let table = editor.page_layout(version, 0..1).unwrap().pages[0].table_cells[0].table;
    let merged = editor.edit_table_span(version, table, TableSpanEdit::Merge { start: (0, 0), end: (0, 1) }).unwrap();
    assert_eq!(merged_grid(editor, merged), merged_title_grid());
    merged
}

fn snapshot_records(directory: &Path) -> Vec<PathBuf> {
    let mut records: Vec<_> = fs::read_dir(directory).unwrap().map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "snapshot")).collect();
    records.sort();
    records
}

fn directory_names(directory: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(directory).unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// The restore claim files a process holds in the recovery store while it owns a draft.
fn restore_claim_files(directory: &Path) -> Vec<String> {
    directory_names(directory).into_iter().filter(|name| name.starts_with(".restore-")).collect()
}

struct ChildRole {
    phase: String,
    directory: PathBuf,
    format: DocumentFormat,
}

/// The role of this process when a test started it as a child.
fn child_role() -> Option<ChildRole> {
    let phase = env::var(PHASE).ok()?;
    let directory = PathBuf::from(env::var_os(DIRECTORY).expect("child scratch directory"));
    assert!(directory.is_absolute());
    assert!(directory.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.starts_with(SCRATCH_PREFIX)));
    let format = match env::var(FORMAT).as_deref() {
        Ok("hwp") => DocumentFormat::Hwp,
        Ok("hwpx") => DocumentFormat::Hwpx,
        other => panic!("unexpected child format {other:?}"),
    };
    Some(ChildRole { phase, directory, format })
}

fn spawn_role(case: &str, phase: &str, directory: &Path, format: DocumentFormat) -> Child {
    Command::new(env::current_exe().unwrap())
        .args(["--exact", case, "--nocapture", "--test-threads=1"])
        .env(PHASE, phase)
        .env(DIRECTORY, directory)
        .env(FORMAT, extension(format))
        .spawn()
        .unwrap()
}

fn signal(marker: &Path) {
    fs::OpenOptions::new().write(true).create_new(true).open(marker).unwrap()
        .write_all(&std::process::id().to_le_bytes()).unwrap();
}

/// Waits in the parent until the child creates `marker`. A child that exits first fails the test.
fn wait_for_child(child: &mut Child, marker: &Path) {
    let deadline = Instant::now() + WAIT_LIMIT;
    while !marker.is_file() {
        if let Some(status) = child.try_wait().unwrap() {
            panic!("the child exited with {status} before {}", marker.display());
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("the child timed out before {}", marker.display());
        }
        thread::sleep(Duration::from_millis(25));
    }
}

/// Waits in a child until the parent creates `marker`.
fn wait_for_parent(marker: &Path) {
    let deadline = Instant::now() + WAIT_LIMIT;
    while !marker.is_file() {
        assert!(Instant::now() < deadline, "the parent did not create {}", marker.display());
        thread::sleep(Duration::from_millis(25));
    }
}

/// Stands in for an editor that keeps running until it is terminated.
fn park_until_killed() -> ! {
    loop {
        thread::park();
    }
}

/// Terminates a child that is still running, as a crash or a forced exit does.
fn kill(mut child: Child) {
    assert!(child.try_wait().unwrap().is_none(), "the child stopped before it was killed");
    child.kill().unwrap();
    assert!(!child.wait().unwrap().success());
}

/// Claims a draft once the killed process that owned it is gone. Windows deletes the claim file
/// when the owner's handle closes, also on termination, so no stale claim may remain.
#[cfg(windows)]
fn claim_after_exit(
    store: &DraftRecovery, directory: &Path, id: &DraftId,
) -> jueony_editor_native::DraftRestoreClaim {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !restore_claim_files(directory).is_empty() {
        assert!(Instant::now() < deadline, "a killed process left its restore claim: {:?}", restore_claim_files(directory));
        thread::sleep(Duration::from_millis(25));
    }
    store.try_claim_restore(id).unwrap().expect("no process owns the draft after the forced exit")
}

const G035_CRASH: &str = "g035_killed_writer_leaves_a_dirty_merged_table_draft_that_restores_without_history";

#[cfg(windows)]
#[test]
fn g035_killed_writer_leaves_a_dirty_merged_table_draft_that_restores_without_history() {
    if let Some(role) = child_role() {
        assert_eq!(role.phase, "writer");
        let source = role.directory.join(format!("병합 업무.{}", extension(role.format)));
        let mut editor = open();
        let opened = editor.open_file(source).unwrap();
        let merged = merge_title_row(&mut editor, opened);
        assert_eq!(editor.history_availability(merged), (true, false));
        let snapshot = DraftSnapshot::capture(&editor, merged, role.format).unwrap()
            .with_metadata(metadata(role.format, Some(35)));
        DraftRecovery::open(&role.directory.join("recovery")).unwrap().publish(None, &snapshot).unwrap();
        signal(&role.directory.join("published.ok"));
        park_until_killed();
    }

    for format in FORMATS {
        let scratch = tempfile::Builder::new().prefix(SCRATCH_PREFIX).tempdir().unwrap();
        let directory = scratch.path();
        let source = directory.join(format!("병합 업무.{}", extension(format)));
        let recovery = directory.join("recovery");
        fs::create_dir(&recovery).unwrap();
        let mut seed = open();
        let table = seed.open_document(NARROW_TABLE).unwrap();
        let original = seed.encode_document(table, format).unwrap();
        fs::write(&source, &original).unwrap();

        let mut writer = spawn_role(G035_CRASH, "writer", directory, format);
        wait_for_child(&mut writer, &directory.join("published.ok"));
        kill(writer);

        let store = DraftRecovery::open(&recovery).unwrap();
        let [id]: [DraftId; 1] = store.drafts().unwrap().try_into().expect("the killed writer's draft");
        let [record]: [PathBuf; 1] = snapshot_records(&recovery).try_into().expect("one checkpoint file");
        let checkpoint = fs::read(&record).unwrap();
        let draft = store.read(&id).unwrap().unwrap();
        assert_eq!(draft.format(), format);
        assert_eq!(draft.metadata(), Some(&metadata(format, Some(35))));
        assert!(draft.has_verified_integrity_envelope());

        let claim = claim_after_exit(&store, &recovery, &id);
        let mut restarted = open();
        let restored = draft.restore(&mut restarted).unwrap();
        assert_eq!(restored.revision, 0);
        assert_eq!(merged_grid(&restarted, restored), merged_title_grid());
        // The merge was one undo step in the killed session. Its history is not part of the draft.
        assert_eq!(restarted.history_availability(restored), (false, false));
        assert_eq!(restarted.undo(restored), Err(DocumentError::HistoryUnavailable));
        assert_eq!(restarted.save_document(restored), Err(FileError::NoFileBinding));

        // The unsaved merge never reached the source.
        let mut reader = open();
        let reopened = reader.open_file(source.clone()).unwrap();
        assert_eq!(merged_grid(&reader, reopened), unmerged_grid());
        drop(claim);
        assert!(restore_claim_files(&recovery).is_empty());
        assert_eq!(fs::read(&record).unwrap(), checkpoint, "restoring never rewrites the checkpoint");
        assert_eq!(fingerprint(&fs::read(&source).unwrap()), fingerprint(&original));
        eprintln!("{format:?}: killed writer, merged draft restored without history, source {}", fingerprint(&original));
    }
}

#[test]
fn g035_both_formats_restore_draft_bytes_and_dirty_state_after_a_store_restart() {
    let scratch = tempfile::tempdir().unwrap();
    let recovery = scratch.path().join("recovery");
    fs::create_dir(&recovery).unwrap();
    for format in FORMATS {
        let source = scratch.path().join(format!("병합.{}", extension(format)));
        let mut seed = open();
        let table = seed.open_document(NARROW_TABLE).unwrap();
        let original = seed.encode_document(table, format).unwrap();
        fs::write(&source, &original).unwrap();

        let mut editor = open();
        let opened = editor.open_file(source.clone()).unwrap();
        let merged = merge_title_row(&mut editor, opened);
        let expected = metadata(format, Some(35));
        let snapshot = DraftSnapshot::capture(&editor, merged, format).unwrap().with_metadata(expected.clone());
        let id = DraftRecovery::open(&recovery).unwrap().publish(None, &snapshot).unwrap();
        assert_eq!(fs::read(&source).unwrap(), original, "publishing a draft never saves the source");

        // A restart opens the store and the editor anew.
        let restarted_store = DraftRecovery::open(&recovery).unwrap();
        assert!(restarted_store.drafts().unwrap().contains(&id));
        let draft = restarted_store.read(&id).unwrap().unwrap();
        assert_eq!(draft.format(), format);
        assert_eq!(draft.metadata(), Some(&expected));
        assert!(draft.has_verified_integrity_envelope());
        let mut restarted = open();
        let restored = draft.restore(&mut restarted).unwrap();
        assert_ne!(restored.document, merged.document);
        assert_eq!(restored.revision, 0);
        assert_eq!(merged_grid(&restarted, restored), merged_title_grid());
        assert_eq!(restarted.history_availability(restored), (false, false));
        assert_eq!(restarted.undo(restored), Err(DocumentError::HistoryUnavailable));
        assert_eq!(restarted.save_document(restored), Err(FileError::NoFileBinding));
        // The live session keeps its own history and its binding.
        assert!(editor.history_availability(merged).0);

        // A copy saved from the restored draft reopens merged; the source keeps its fingerprint.
        let copy = scratch.path().join(format!("복구 사본.{}", extension(format)));
        assert_eq!(restarted.save_new_file(restored, copy.clone()).unwrap().format, format);
        let mut reader = open();
        let reopened = reader.open_file(copy).unwrap();
        assert_eq!(merged_grid(&reader, reopened), merged_title_grid());
        assert_eq!(fingerprint(&fs::read(&source).unwrap()), fingerprint(&original));
        assert!(restarted_store.discard(&id).unwrap());
        assert!(restarted_store.read(&id).unwrap().is_none());
    }
}
