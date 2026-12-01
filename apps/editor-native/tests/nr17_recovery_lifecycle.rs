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

const N044_CRASH: &str = "n044_sharing_denied_save_then_killed_writer_and_restorer_keep_the_draft_in_both_formats";
const LOCKED_EDIT: &str = "잠긴 원본의 미저장 편집";

#[cfg(windows)]
#[test]
fn n044_sharing_denied_save_then_killed_writer_and_restorer_keep_the_draft_in_both_formats() {
    use std::os::windows::fs::OpenOptionsExt;

    if let Some(role) = child_role() {
        let source = role.directory.join(format!("원본.{}", extension(role.format)));
        let recovery = role.directory.join("recovery");
        match role.phase.as_str() {
            "writer" => {
                let mut editor = open();
                let opened = editor.open_file(source).unwrap();
                signal(&role.directory.join("opened.ok"));
                wait_for_parent(&role.directory.join("locked.ok"));
                let edited = editor.replace_text(ReplaceText {
                    version: opened,
                    range: TextRange { paragraph: BODY, bytes: 0..0 },
                    replacement: LOCKED_EDIT,
                }).unwrap();
                let names = directory_names(&role.directory);
                assert!(matches!(editor.save_document(edited), Err(FileError::PermissionDenied | FileError::WriteFailed)));
                assert_eq!(directory_names(&role.directory), names, "a refused save left a file behind");
                assert_eq!(editor.paragraph(edited, BODY).unwrap(), LOCKED_EDIT);
                assert!(editor.history_availability(edited).0);
                DraftRecovery::open(&recovery).unwrap().publish(None, &capture(&editor, edited, role.format)).unwrap();
                signal(&role.directory.join("published.ok"));
                park_until_killed();
            }
            "restorer" => {
                let store = DraftRecovery::open(&recovery).unwrap();
                let [id]: [DraftId; 1] = store.drafts().unwrap().try_into().expect("one draft");
                let _claim = store.try_claim_restore(&id).unwrap().expect("the first restorer owns the draft");
                let mut editor = open();
                let restored = store.read(&id).unwrap().unwrap().restore(&mut editor).unwrap();
                assert_eq!(editor.paragraph(restored, BODY).unwrap(), LOCKED_EDIT);
                signal(&role.directory.join("restored.ok"));
                park_until_killed();
            }
            phase => panic!("unexpected child phase {phase}"),
        }
    }

    for format in FORMATS {
        let scratch = tempfile::Builder::new().prefix(SCRATCH_PREFIX).tempdir().unwrap();
        let directory = scratch.path();
        let source = directory.join(format!("원본.{}", extension(format)));
        let recovery = directory.join("recovery");
        fs::create_dir(&recovery).unwrap();
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let original = seed.encode_document(blank, format).unwrap();
        fs::write(&source, &original).unwrap();

        // Another process keeps the original readable but refuses its replacement or removal
        // until the writer was killed after its refused save.
        let mut writer = spawn_role(N044_CRASH, "writer", directory, format);
        wait_for_child(&mut writer, &directory.join("opened.ok"));
        let lock = fs::OpenOptions::new().read(true).share_mode(3).open(&source).unwrap();
        signal(&directory.join("locked.ok"));
        wait_for_child(&mut writer, &directory.join("published.ok"));
        kill(writer);
        drop(lock);
        assert_eq!(fingerprint(&fs::read(&source).unwrap()), fingerprint(&original));

        let store = DraftRecovery::open(&recovery).unwrap();
        let [id]: [DraftId; 1] = store.drafts().unwrap().try_into().expect("the killed writer's draft");
        let [record]: [PathBuf; 1] = snapshot_records(&recovery).try_into().expect("one checkpoint file");
        let checkpoint = fs::read(&record).unwrap();

        // A restoring editor owns the draft until it is killed too.
        let mut restorer = spawn_role(N044_CRASH, "restorer", directory, format);
        wait_for_child(&mut restorer, &directory.join("restored.ok"));
        assert!(store.try_claim_restore(&id).unwrap().is_none(), "a running restorer owns the draft");
        assert!(store.read(&id).unwrap().is_some());
        kill(restorer);

        let claim = claim_after_exit(&store, &recovery, &id);
        let draft = store.read(&id).unwrap().unwrap();
        assert_eq!(draft.format(), format);
        assert_eq!(draft.metadata(), Some(&metadata(format, None)));
        assert!(draft.has_verified_integrity_envelope());
        let mut restarted = open();
        let restored = draft.restore(&mut restarted).unwrap();
        assert_eq!(restarted.paragraph(restored, BODY).unwrap(), LOCKED_EDIT);
        assert_eq!(restarted.history_availability(restored), (false, false));
        assert_eq!(restarted.save_document(restored), Err(FileError::NoFileBinding));
        let copy = directory.join(format!("복구 사본.{}", extension(format)));
        assert_eq!(restarted.save_new_file(restored, copy.clone()).unwrap().format, format);
        let mut reader = open();
        let reopened = reader.open_file(copy).unwrap();
        assert_eq!(reader.paragraph(reopened, BODY).unwrap(), LOCKED_EDIT);
        drop(claim);
        assert!(restore_claim_files(&recovery).is_empty());
        assert_eq!(fs::read(&record).unwrap(), checkpoint, "restoring never rewrites the checkpoint");
        assert_eq!(fingerprint(&fs::read(&source).unwrap()), fingerprint(&original));
        eprintln!("{format:?}: sharing denial, killed writer and restorer; source {}, checkpoint {}",
            fingerprint(&original), fingerprint(&checkpoint));
    }
}

#[cfg(windows)]
#[test]
fn n044_newest_draft_is_offered_first_and_a_locked_checkpoint_survives_a_refused_update() {
    use std::os::windows::fs::OpenOptionsExt;

    let scratch = tempfile::tempdir().unwrap();
    for format in FORMATS {
        let directory = scratch.path().join(extension(format));
        fs::create_dir(&directory).unwrap();
        let store = DraftRecovery::open(&directory).unwrap();
        let mut editor = open();
        let neighbor_document = editor.create_document().unwrap();
        let neighbor = append(&mut editor, neighbor_document, "이웃 초안");
        let neighbor_id = store.publish(None, &capture(&editor, neighbor, format)).unwrap();
        // Candidates are ordered by the time their checkpoint was published.
        thread::sleep(Duration::from_millis(50));
        let before = snapshot_records(&directory);
        let latest_document = editor.create_document().unwrap();
        let blank_snapshot = capture(&editor, latest_document, format);
        let latest = append(&mut editor, latest_document, "최신 초안");
        let latest_id = store.publish(None, &capture(&editor, latest, format)).unwrap();
        let [record]: [PathBuf; 1] = snapshot_records(&directory).into_iter()
            .filter(|path| !before.contains(path)).collect::<Vec<_>>().try_into().expect("the latest checkpoint file");
        assert_eq!(store.drafts().unwrap(), vec![latest_id.clone(), neighbor_id.clone()]);

        // A newer checkpoint cannot replace the latest one while another handle denies deletion.
        let updated = append(&mut editor, latest, " 갱신");
        let updated_snapshot = capture(&editor, updated, format);
        let checkpoint = fs::read(&record).unwrap();
        let lock = fs::OpenOptions::new().read(true).share_mode(3).open(&record).unwrap();
        assert!(store.publish(Some(&latest_id), &updated_snapshot).is_err());
        assert_eq!(fs::read(&record).unwrap(), checkpoint);
        assert!(directory_names(&directory).iter().all(|name| !name.starts_with(".stage-")), "a refused update left its stage");

        // A restart still offers the newest verified checkpoint first, unbound.
        let restarted = DraftRecovery::open(&directory).unwrap();
        assert_eq!(restarted.drafts().unwrap(), vec![latest_id.clone(), neighbor_id.clone()]);
        let mut reader = open();
        let offered = restarted.read(&latest_id).unwrap().unwrap().restore(&mut reader).unwrap();
        assert_eq!(reader.paragraph(offered, BODY).unwrap(), "최신 초안");
        assert_eq!(reader.save_document(offered), Err(FileError::NoFileBinding));
        drop(lock);

        // After the lock is gone an older checkpoint of the same draft is still refused and the
        // newer one replaces it under the same ID.
        let stale = restarted.publish(Some(&latest_id), &blank_snapshot).unwrap_err();
        assert!(stale.diagnostic().contains("recovery_kind=StaleRevision"), "{}", stale.diagnostic());
        assert_eq!(fs::read(&record).unwrap(), checkpoint);
        assert_eq!(restarted.publish(Some(&latest_id), &updated_snapshot).unwrap(), latest_id);
        assert_ne!(fs::read(&record).unwrap(), checkpoint);
        assert_eq!(restarted.drafts().unwrap(), vec![latest_id.clone(), neighbor_id.clone()]);
        let advanced = restarted.read(&latest_id).unwrap().unwrap().restore(&mut reader).unwrap();
        assert_eq!(reader.paragraph(advanced, BODY).unwrap(), "최신 초안 갱신");
        let kept = restarted.read(&neighbor_id).unwrap().unwrap().restore(&mut reader).unwrap();
        assert_eq!(reader.paragraph(kept, BODY).unwrap(), "이웃 초안");
    }
}

#[cfg(windows)]
#[test]
fn n044_stale_discard_approval_keeps_the_newer_checkpoint_in_both_formats() {
    let scratch = tempfile::tempdir().unwrap();
    for format in FORMATS {
        let directory = scratch.path().join(extension(format));
        fs::create_dir(&directory).unwrap();
        let store = DraftRecovery::open(&directory).unwrap();
        let mut editor = open();
        let neighbor_document = editor.create_document().unwrap();
        let neighbor = append(&mut editor, neighbor_document, "이웃 초안");
        let neighbor_id = store.publish(None, &capture(&editor, neighbor, format)).unwrap();
        let target_document = editor.create_document().unwrap();
        let shown = append(&mut editor, target_document, "폐기 대상");
        let target_id = store.publish(None, &capture(&editor, shown, format)).unwrap();

        // The user chooses to discard the checkpoint the list showed.
        let (listed, approval) = store.inspect_for_discard(&target_id).unwrap().expect("listed draft");
        assert_eq!(listed, Some(format));
        assert!(store.check_discard(&approval).unwrap());

        // Before the user confirms, another writer of the same store advances that draft.
        let newer = append(&mut editor, shown, " 갱신");
        let writer = DraftRecovery::open(&directory).unwrap();
        assert_eq!(writer.publish(Some(&target_id), &capture(&editor, newer, format)).unwrap(), target_id);
        assert!(store.check_discard(&approval).unwrap_err().is_discard_changed());
        assert!(store.discard_approved(approval.clone()).unwrap_err().is_discard_changed());
        let mut reader = open();
        let kept = store.read(&target_id).unwrap().expect("the newer checkpoint stays").restore(&mut reader).unwrap();
        assert_eq!(reader.paragraph(kept, BODY).unwrap(), "폐기 대상 갱신");
        let neighbor_kept = store.read(&neighbor_id).unwrap().unwrap().restore(&mut reader).unwrap();
        assert_eq!(reader.paragraph(neighbor_kept, BODY).unwrap(), "이웃 초안");

        // A fresh approval of the newer checkpoint discards exactly that draft, and the expired
        // approval cannot remove anything afterwards.
        let (_, fresh) = store.inspect_for_discard(&target_id).unwrap().expect("still listed");
        assert!(store.discard_approved(fresh).unwrap());
        assert!(store.read(&target_id).unwrap().is_none());
        assert!(!store.discard_approved(approval).unwrap());
        assert_eq!(store.drafts().unwrap(), vec![neighbor_id]);
    }
}

#[test]
fn n044_writer_stopped_before_replacing_keeps_the_checkpoint_and_the_same_id_retries() {
    let scratch = tempfile::tempdir().unwrap();
    for format in FORMATS {
        let directory = scratch.path().join(extension(format));
        fs::create_dir(&directory).unwrap();
        let store = DraftRecovery::open(&directory).unwrap();
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let first = append(&mut editor, blank, "이전 초안");
        let first_snapshot = capture(&editor, first, format);
        let second = append(&mut editor, first, " 재시도");
        let second_snapshot = capture(&editor, second, format);
        let other = match format {
            DocumentFormat::Hwp => DocumentFormat::Hwpx,
            DocumentFormat::Hwpx => DocumentFormat::Hwp,
        };
        let conflicting = DraftSnapshot::capture(&editor, second, other).unwrap().with_metadata(metadata(format, None));
        let id = store.publish(None, &first_snapshot).unwrap();
        let [record]: [PathBuf; 1] = snapshot_records(&directory).try_into().expect("one checkpoint file");
        let checkpoint = fs::read(&record).unwrap();

        // A writer stopped between staging and replacing leaves only its partial stage file.
        fs::write(directory.join(".stage-n044InterruptedWriter000"), &checkpoint[..checkpoint.len() / 2]).unwrap();
        let restarted = DraftRecovery::open(&directory).unwrap();
        assert_eq!(restarted.drafts().unwrap(), vec![id.clone()]);
        let mut reader = open();
        let kept = restarted.read(&id).unwrap().unwrap().restore(&mut reader).unwrap();
        assert_eq!(reader.paragraph(kept, BODY).unwrap(), "이전 초안");
        assert_eq!(fs::read(&record).unwrap(), checkpoint);

        // The restarted writer retries under the same ID. Repeating the same checkpoint is harmless.
        assert_eq!(restarted.publish(Some(&id), &second_snapshot).unwrap(), id);
        assert_eq!(restarted.publish(Some(&id), &second_snapshot).unwrap(), id);
        let advanced = fs::read(&record).unwrap();
        assert_ne!(advanced, checkpoint);

        // An older checkpoint, or other bytes for the same revision, never replace it.
        let stale = restarted.publish(Some(&id), &first_snapshot).unwrap_err();
        assert!(stale.diagnostic().contains("recovery_kind=StaleRevision"), "{}", stale.diagnostic());
        let conflict = restarted.publish(Some(&id), &conflicting).unwrap_err();
        assert!(conflict.diagnostic().contains("recovery_kind=VersionConflict"), "{}", conflict.diagnostic());
        assert_eq!(fs::read(&record).unwrap(), advanced);
        let retried = restarted.read(&id).unwrap().unwrap();
        assert_eq!(retried.format(), format);
        let retried = retried.restore(&mut reader).unwrap();
        assert_eq!(reader.paragraph(retried, BODY).unwrap(), "이전 초안 재시도");
        assert_eq!(restarted.drafts().unwrap(), vec![id]);
    }
}
