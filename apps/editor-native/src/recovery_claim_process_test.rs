use super::*;
use jueony_editor_native::{DraftRecoveryMetadata, DraftSnapshot};
use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, IsWindow, KillTimer};

const PREFIX: &str = "window::recovery_process_test::recovery_claim_process_test";
const TEXT: &str = "R12 합성 복구 초안 😀";
const DESKTOP_MARKER: &str = "r12-claim-desktop";
const OWNER_MARKER: &str = "r12-claim-owner";

#[derive(Clone, Copy)]
enum Scenario { Concurrent, Cancel, Exit }

#[test]
#[ignore = "diagnoses an outstanding native startup recovery claim boundary on a private desktop"]
fn r12_second_process_cannot_restore_an_owned_startup_draft() {
    run(Scenario::Concurrent, "r12_second_process_cannot_restore_an_owned_startup_draft");
}

#[test]
#[ignore = "requires a private Windows desktop and an isolated disposable profile"]
fn r12_cancelling_startup_recovery_allows_a_fresh_process_to_restore() {
    run(Scenario::Cancel, "r12_cancelling_startup_recovery_allows_a_fresh_process_to_restore");
}

#[test]
#[ignore = "requires a private Windows desktop and an isolated disposable profile"]
fn r12_normal_process_exit_allows_startup_recovery_retry() {
    run(Scenario::Exit, "r12_normal_process_exit_allows_startup_recovery_retry");
}

#[derive(Debug, Serialize, Deserialize)]
struct Receipt {
    pid: u32,
    owner_hwnd: usize,
    prompt_hwnd: Option<usize>,
    role: String,
    format: String,
    draft_id: String,
    draft_sha256: String,
    restored: bool,
}

fn run(scenario: Scenario, name: &str) {
    let test = format!("{PREFIX}::{name}");
    if let Some(root) = env::var_os(ROOT_ENV) {
        let root = Path::new(&root).canonicalize().unwrap();
        assert_eq!(root.parent(), Some(env::temp_dir().canonicalize().unwrap().as_path()));
        let basename = root.file_name().unwrap().to_str().unwrap();
        assert!(basename.starts_with(SCRATCH_PREFIX));
        assert_eq!(read_regular(&root, FIXTURE_MARKER).as_slice(), basename.as_bytes());
        let role = env::var(ROLE_ENV).unwrap();
        assert!(matches!(role.as_str(), "owner" | "challenger"));
        let format = match env::var(FORMAT_ENV).as_deref() {
            Ok("hwp") => DocumentFormat::Hwp,
            Ok("hwpx") => DocumentFormat::Hwpx,
            _ => panic!("invalid synthetic draft format"),
        };
        let desktop = env::var(DESKTOP_ENV).unwrap();
        assert_eq!(read_regular(&root, DESKTOP_MARKER), desktop.as_bytes());
        assert_eq!(read_regular(&root, OWNER_MARKER), test.as_bytes());
        join_test_desktop(&desktop);
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.clone()));
        run_child(&root, &desktop, &role, format, scenario);
        return;
    }

    // The existing private-desktop helper uses a function pointer. Select a
    // noncapturing entry for each exact test and retain the normal child guard.
    match scenario {
        Scenario::Concurrent => on_recovery_process_desktop("claim-concurrent", |desktop| {
            run_parent(Scenario::Concurrent, &format!("{PREFIX}::r12_second_process_cannot_restore_an_owned_startup_draft"), desktop);
        }),
        Scenario::Cancel => on_recovery_process_desktop("claim-cancel", |desktop| {
            run_parent(Scenario::Cancel, &format!("{PREFIX}::r12_cancelling_startup_recovery_allows_a_fresh_process_to_restore"), desktop);
        }),
        Scenario::Exit => on_recovery_process_desktop("claim-exit", |desktop| {
            run_parent(Scenario::Exit, &format!("{PREFIX}::r12_normal_process_exit_allows_startup_recovery_retry"), desktop);
        }),
    }
}

fn run_parent(scenario: Scenario, test: &str, desktop: &str) {
    let mut duplicated = Vec::new();
    for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
        let scratch = tempfile::Builder::new().prefix(SCRATCH_PREFIX).tempdir().unwrap();
        let root = scratch.path().canonicalize().unwrap();
        let name = root.file_name().unwrap().to_str().unwrap();
        fs::write(root.join(FIXTURE_MARKER), name).unwrap();
        fs::write(root.join(DESKTOP_MARKER), desktop).unwrap();
        fs::write(root.join(OWNER_MARKER), test).unwrap();
        let (location, directory, workspace) = create_fixture(&root, format);
        let identity = draft_identity(&directory, workspace, format);

        let mut owner = TestChild::start_for(test, &root, format, "owner", desktop);
        let prompt = wait_until(WAIT_LIMIT, || try_signal(&root, "owner-prompt")).expect("owned startup recovery prompt was not observed");
        assert!(!prompt.is_empty());
        let action = if matches!(scenario, Scenario::Cancel) { b"cancel".as_slice() } else { b"accept".as_slice() };
        write_signal(&root, "owner-action", action);
        let a = read_receipt(&root, "owner", format, &identity, &mut owner);
        assert_eq!(a.prompt_hwnd.unwrap().to_string().as_bytes(), prompt.as_slice());
        assert_eq!(a.restored, !matches!(scenario, Scenario::Cancel));
        assert_eq!(draft_identity(&directory, workspace, format), identity);

        if matches!(scenario, Scenario::Exit) {
            // Stop the owner normally while keeping the verified draft intact.
            release(&root, "owner", &mut owner);
        }
        write_signal(&root, "challenger-action", b"accept");
        let mut challenger = TestChild::start_for(test, &root, format, "challenger", desktop);
        let b = read_receipt(&root, "challenger", format, &identity, &mut challenger);
        assert_ne!(a.pid, b.pid);
        assert_eq!(draft_identity(&directory, workspace, format), identity);
        eprintln!("R12 claim {format:?}: a={} b={} {:?} {:?}", a.pid, b.pid,
            serde_json::to_string(&a).unwrap(), serde_json::to_string(&b).unwrap());

        match scenario {
            Scenario::Concurrent => {
                assert!(owner.0.try_wait().unwrap().is_none(), "owner must overlap challenger");
                if b.restored {
                    assert!(b.prompt_hwnd.is_some(), "duplicate must be a user-approved restore");
                    duplicated.push(extension(format));
                }
            }
            Scenario::Cancel => {
                assert!(owner.0.try_wait().unwrap().is_none(), "cancellation releases while that process remains alive");
                assert!(b.restored && b.prompt_hwnd.is_some());
            }
            Scenario::Exit => assert!(b.restored && b.prompt_hwnd.is_some()),
        }
        release(&root, "challenger", &mut challenger);
        if !matches!(scenario, Scenario::Exit) {
            release(&root, "owner", &mut owner);
        }
        assert_eq!(draft_identity(&directory, workspace, format), identity);
        assert_eq!(location.existing().unwrap().unwrap().canonicalize().unwrap(), directory);
    }
    assert!(duplicated.is_empty(),
        "R12 claim: second process reopened the sole draft while the owner process was alive: {duplicated:?}");
}

fn fixture_paths(root: &Path, create: bool) -> (ProfileDirectory, PathBuf, u64) {
    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::Recovery).unwrap();
    let workspace = profile.with_area(ProfileArea::Workspaces);
    let workspace_path = if create { workspace.ensure().unwrap() } else { workspace.existing().unwrap().unwrap() };
    assert!(workspace_path.canonicalize().unwrap().starts_with(root));
    let mut store = WorkspaceStore::open(&workspace_path).unwrap();
    if create {
        store.apply(WorkspaceCommand::CreateWorkspace { name: "R12 구분된 합성 복구 업무" }).unwrap();
    }
    let workspace_id = store.state().active_workspace().unwrap().get();
    let location = profile.scope_recovery().unwrap();
    assert_eq!(location.recovery_workspace(), Some(workspace_id));
    let recovery = if create { location.ensure().unwrap() } else { location.existing().unwrap().unwrap() };
    let recovery = recovery.canonicalize().unwrap();
    assert!(recovery.starts_with(root));
    (location, recovery, workspace_id)
}

fn create_fixture(root: &Path, format: DocumentFormat) -> (ProfileDirectory, PathBuf, u64) {
    let (location, directory, workspace) = fixture_paths(root, true);
    let store = DraftRecovery::open(&directory).unwrap();
    assert!(store.drafts().unwrap().is_empty());
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let version = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: TEXT,
    }).unwrap();
    let snapshot = DraftSnapshot::capture(&editor, version, format).unwrap().with_metadata(DraftRecoveryMetadata {
        workspace_id: Some(workspace), display_name: "R12 synthetic".into(), dirty: true, captured_at_ms: 1,
    });
    store.publish(None, &snapshot).unwrap();
    (location, directory, workspace)
}

fn draft_identity(directory: &Path, workspace: u64, format: DocumentFormat) -> (String, String) {
    let store = DraftRecovery::open(directory).unwrap();
    let [draft] = store.drafts().unwrap().try_into().expect("one exact synthetic draft");
    let snapshot = store.read(&draft).unwrap().unwrap();
    assert!(snapshot.has_verified_integrity_envelope());
    assert_eq!(snapshot.format(), format);
    assert_eq!(snapshot.metadata().unwrap().workspace_id, Some(workspace));
    let mut editor = open();
    let version = snapshot.restore(&mut editor).unwrap();
    assert_eq!(editor.paragraph(version, BODY).unwrap(), TEXT);
    let mut entries = fs::read_dir(directory).unwrap().map(|entry| entry.unwrap())
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "snapshot"));
    let entry = entries.next().expect("snapshot file exists");
    assert!(entries.next().is_none());
    let name = entry.file_name();
    let name = name.to_str().unwrap();
    let bytes = read_regular(directory, name);
    (name.trim_end_matches(".snapshot").to_owned(), format!("{:x}", Sha256::digest(bytes)))
}

fn read_regular(directory: &Path, name: &str) -> Vec<u8> {
    let path = directory.join(name);
    assert!(fs::symlink_metadata(&path).unwrap().file_type().is_file());
    let path = path.canonicalize().unwrap();
    assert_eq!(path.parent(), Some(directory));
    fs::read(path).unwrap()
}

fn try_signal(root: &Path, name: &str) -> Option<Vec<u8>> {
    root.join(name).exists().then(|| read_regular(root, name))
}

fn read_receipt(root: &Path, role: &str, format: DocumentFormat, identity: &(String, String), child: &mut TestChild) -> Receipt {
    let bytes = wait_until(WAIT_LIMIT, || try_signal(root, &format!("{role}-receipt"))).expect("child receipt timed out");
    let receipt: Receipt = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(receipt.pid, child.0.id());
    assert_eq!(receipt.role, role);
    assert_eq!(receipt.format, extension(format));
    assert_ne!(receipt.owner_hwnd, 0);
    assert_eq!((&receipt.draft_id, &receipt.draft_sha256), (&identity.0, &identity.1));
    assert!(child.0.try_wait().unwrap().is_none(), "reporting child must still own its window");
    receipt
}

fn release(root: &Path, role: &str, child: &mut TestChild) {
    write_signal(root, &format!("{role}-release"), b"close-test-window");
    assert!(child.wait_for_exit(WAIT_LIMIT).expect("owned test child exit timed out").success());
}

fn run_child(root: &Path, desktop: &str, role: &str, format: DocumentFormat, scenario: Scenario) {
    let (location, directory, workspace) = fixture_paths(root, false);
    let identity = draft_identity(&directory, workspace, format);
    let window = show_test_window();
    window.state.enable_document_tabs(window.hwnd).unwrap();
    let owner_hwnd = window.hwnd.0.addr();
    let pid = std::process::id();
    let mut hwnd_pid = 0;
    assert_ne!(unsafe { GetWindowThreadProcessId(window.hwnd, Some(&mut hwnd_pid)) }, 0);
    assert_eq!(hwnd_pid, pid);

    let finished = Arc::new(AtomicBool::new(false));
    let driver = {
        let finished = Arc::clone(&finished);
        let root = root.to_owned();
        let desktop = desktop.to_owned();
        let role = role.to_owned();
        thread::spawn(move || {
            join_test_desktop(&desktop);
            let owner = HWND(owner_hwnd as *mut c_void);
            let candidate = wait_until(WAIT_LIMIT, || {
                if finished.load(Ordering::Acquire) { return Some(None); }
                find_recovery_yes(owner, pid).map(Some)
            }).expect("owned startup dialog neither appeared nor completed");
            let (dialog, _) = candidate?;
            write_signal(&root, &format!("{role}-prompt"), dialog.0.addr().to_string().as_bytes());
            let action = wait_until(WAIT_LIMIT, || try_signal(&root, &format!("{role}-action")));
            let answer = if action.as_deref() == Some(b"accept") { IDYES } else { IDCANCEL };
            let button = unsafe { GetDlgItem(Some(dialog), answer.0) }.unwrap();
            assert_eq!(find_recovery_yes(owner, pid).unwrap().0, dialog);
            unsafe { PostMessageW(Some(dialog), WM_COMMAND, WPARAM(answer.0 as usize), LPARAM(button.0 as isize)) }.unwrap();
            assert!(matches!(action.as_deref(), Some(b"accept") | Some(b"cancel")));
            Some(dialog.0.addr())
        })
    };

    window.state.restore_on_startup_with(window.hwnd, Ok(location));
    finished.store(true, Ordering::Release);
    // Prevent unrelated autosave publication while this test holds the window.
    let _ = unsafe { KillTimer(Some(window.hwnd), RECOVERY_TIMER) };
    let prompt_hwnd = driver.join().unwrap();
    let preview = window.state.preview.borrow();
    let restored = preview.paragraph_snapshot().unwrap().text == TEXT;
    assert!(preview.file_path().is_none());
    assert_eq!(preview.has_unsaved_changes(), restored);
    if restored {
        assert_eq!(preview.preferred_format(), format);
    }
    drop(preview);
    if restored && role == "owner" && matches!(scenario, Scenario::Concurrent) {
        let restored_tab = window.state.active_document_tab().unwrap();
        let version = window.state.preview.borrow().document_version();
        let destination = root.join(format!("occupied.{}", extension(format)));
        fs::create_dir(&destination).unwrap();
        assert!(window.state.document_file_session().save(Some(destination.clone())).is_err());
        assert!(destination.is_dir());
        assert_eq!(window.state.preview.borrow().document_version(), version);
        assert!(window.state.preview.borrow().file_path().is_none());
        assert!(window.state.preview.borrow().has_unsaved_changes());
        let store = DraftRecovery::open(&directory).unwrap();
        let [id] = store.drafts().unwrap().try_into().expect("one exact synthetic draft");
        assert!(store.try_claim_restore(&id).unwrap().is_none());

        // Leave the restored document parked while the challenger starts.
        assert!(window.state.create_document_tab(window.hwnd, None));
        assert_ne!(window.state.active_document_tab(), Some(restored_tab));
        let _ = unsafe { KillTimer(Some(window.hwnd), RECOVERY_TIMER) };
    }
    assert!(unsafe { IsWindow(Some(window.hwnd)).as_bool() });
    assert_eq!(draft_identity(&directory, workspace, format), identity);
    let receipt = Receipt { pid, owner_hwnd, prompt_hwnd, role: role.into(), format: extension(format).into(),
        draft_id: identity.0, draft_sha256: identity.1, restored };
    write_signal(root, &format!("{role}-receipt"), &serde_json::to_vec(&receipt).unwrap());
    assert_eq!(wait_until(WAIT_LIMIT * 2, || try_signal(root, &format!("{role}-release"))).unwrap(), b"close-test-window");
    assert!(unsafe { IsWindow(Some(window.hwnd)).as_bool() });
    // Drop only this test-owned window. Do not send the dirty-document close
    // dialog or invoke any save/discard commands that could alter the draft.
    let hwnd = window.hwnd;
    drop(window);
    assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
}
