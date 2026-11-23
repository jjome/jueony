use super::*;
use std::{env, fs, process::Command, thread, time::{Duration, Instant}};

fn percent(value: u16) -> ViewPreferences {
    ViewPreferences::Percent(ZoomPercent::new(value).unwrap())
}

#[test]
fn a_missing_preference_is_read_only_and_every_mode_survives_reopening() {
    let scratch = tempfile::tempdir().unwrap();
    assert!(matches!(ViewPreferencesStore::open(&scratch.path().join("missing")), Err(ViewPreferencesError::InvalidDirectory)));
    assert!(matches!(ViewPreferencesStore::open(Path::new("relative")), Err(ViewPreferencesError::InvalidDirectory)));
    let store = ViewPreferencesStore::open(scratch.path()).unwrap();
    let before = store.load().unwrap();
    assert_eq!(before.value(), None);
    assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 0);
    assert!(ZoomPercent::new(14).is_none());
    assert!(ZoomPercent::new(301).is_none());
    assert_eq!(ZoomPercent::new(237).unwrap().get(), 237);

    let target = scratch.path().join(SNAPSHOT_FILE);
    let mut revision = before;
    for (index, value) in [ViewPreferences::FitPage, ViewPreferences::ActualSize, percent(15), percent(100), percent(237), percent(300)].into_iter().enumerate() {
        revision = store.save(&revision, value).unwrap();
        assert_eq!(revision.value(), Some(value));
        let reopened = ViewPreferencesStore::open(scratch.path()).unwrap().load().unwrap();
        assert_eq!(reopened.value(), Some(value));
        let bytes = fs::read(&target).unwrap();
        assert!(bytes.len() < MAX_BYTES as usize);
        let snapshot: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(snapshot["schema"], 1);
        assert_eq!(snapshot["generation"], index + 1);
        if let ViewPreferences::Percent(value) = value {
            assert_eq!(snapshot["view"]["percent"], value.get());
        }
        assert_eq!(store.save(&reopened, value).unwrap().value(), Some(value));
        assert_eq!(fs::read(&target).unwrap(), bytes);
    }
}

#[test]
fn invalid_snapshots_are_preserved_and_never_create_a_writer_gate() {
    use ViewPreferencesError as Error;

    let scratch = tempfile::tempdir().unwrap();
    let store = ViewPreferencesStore::open(scratch.path()).unwrap();
    let missing = store.load().unwrap();
    let target = scratch.path().join(SNAPSHOT_FILE);
    let oversized = vec![b' '; MAX_BYTES as usize + 1];
    let case = [
        (r#"{"schema":99,"view":{"anything":true}}"#.as_bytes(), "schema"),
        (r#"{"schema":1,"generation":1,"view":{}"#.as_bytes(), "corrupt"),
        (r#"{"schema":1,"generation":0,"view":{"mode":"actual_size"}}"#.as_bytes(), "corrupt"),
        (r#"{"schema":1,"generation":1,"view":{"mode":"percent","percent":14}}"#.as_bytes(), "corrupt"),
        (r#"{"schema":1,"generation":1,"view":{"mode":"percent","percent":301}}"#.as_bytes(), "corrupt"),
        (r#"{"schema":1,"generation":1,"view":{"mode":"percent","percent":37.0}}"#.as_bytes(), "corrupt"),
        (r#"{"schema":1,"generation":1,"view":{"mode":"percent","percent":"37"}}"#.as_bytes(), "corrupt"),
        (r#"{"schema":1,"generation":1,"view":{"mode":"actual_size","unexpected":2}}"#.as_bytes(), "corrupt"),
        (r#"{"schema":1,"generation":1,"view":{"mode":"actual_size","percent":null}}"#.as_bytes(), "corrupt"),
        (r#"{"schema":1,"generation":1,"view":{"mode":"desktop"}}"#.as_bytes(), "corrupt"),
        (oversized.as_slice(), "size"),
    ];
    for (bytes, kind) in case {
        fs::write(&target, bytes).unwrap();
        for error in [store.load().unwrap_err(), store.save(&missing, percent(75)).unwrap_err()] {
            assert!(matches!((kind, &error), ("schema", Error::UnsupportedSchema(99))
                | ("corrupt", Error::CorruptSnapshot) | ("size", Error::TooLarge)), "unexpected error for {bytes:?}: {error:?}");
        }
        assert_eq!(fs::read(&target).unwrap(), bytes);
        assert!(!scratch.path().join(LOCK_FILE).exists());
    }

    let exhausted = br#"{"schema":1,"generation":18446744073709551615,"view":{"mode":"actual_size"}}"#;
    fs::write(&target, exhausted).unwrap();
    let revision = store.load().unwrap();
    assert!(matches!(store.save(&revision, percent(100)), Err(Error::GenerationExhausted)));
    assert_eq!(fs::read(&target).unwrap(), exhausted);
    assert!(!scratch.path().join(LOCK_FILE).exists());
}

#[test]
fn a_busy_gate_and_denied_replace_preserve_the_active_snapshot() {
    let scratch = tempfile::tempdir().unwrap();
    let store = ViewPreferencesStore::open(scratch.path()).unwrap();
    let first = store.save(&store.load().unwrap(), ViewPreferences::FitPage).unwrap();
    let target = scratch.path().join(SNAPSHOT_FILE);
    let original = fs::read(&target).unwrap();
    let writer = lock_writers(&scratch.path().join(LOCK_FILE)).unwrap();
    assert!(matches!(store.save(&first, percent(125)), Err(ViewPreferencesError::Busy)));
    assert_eq!(fs::read(&target).unwrap(), original);
    drop(writer);

    let deny_delete = OpenOptions::new().read(true).share_mode(SHARE_READ | SHARE_WRITE).open(&target).unwrap();
    assert!(store.save(&first, percent(125)).is_err());
    assert_eq!(fs::read(&target).unwrap(), original);
    assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 2);
    drop(deny_delete);
    assert_eq!(store.save(&first, percent(125)).unwrap().value(), Some(percent(125)));

    let another = tempfile::tempdir().unwrap();
    let wrong_store = ViewPreferencesStore::open(another.path()).unwrap();
    assert!(matches!(wrong_store.save(&first, percent(200)), Err(ViewPreferencesError::Conflict)));
    assert_eq!(fs::read_dir(another.path()).unwrap().count(), 0);
}

const CHILD_ROOT: &str = "JUEONY_NATIVE_VIEW_PREFERENCES_TEST_DIRECTORY";
const CHILD_MARKER: &str = "synthetic-test-profile.txt";
const CHILD_MARKER_BYTES: &[u8] = b"temporary view preferences subprocess fixture";

#[test]
fn document_views_follow_workspace_and_document_after_restart() {
    use crate::workspaces::{MessageRole, WorkspaceChange, WorkspaceCommand, WorkspaceStore};

    const PROFILE: &str = "JUEONY_DOCUMENT_VIEW_RESTART_TEST_PROFILE";
    let check = |directory: &Path| {
        let workspaces = WorkspaceStore::open(directory).unwrap();
        let workspaces = workspaces.state().workspaces();
        assert_eq!(workspaces.len(), 2);
        let document = fs::canonicalize(directory.join("공유 문서.hwp")).unwrap();
        let other_document = fs::canonicalize(directory.join("다른 문서.hwp")).unwrap();
        for (workspace, value) in workspaces.iter().zip([percent(125), ViewPreferences::ActualSize]) {
            let chat = workspace.threads().iter().find(|thread| thread.id() == workspace.active_thread()).unwrap();
            assert_eq!(chat.title(), workspace.name());
            assert_eq!(chat.messages()[0].text(), workspace.name());
            assert!(workspace.threads()[0].messages().is_empty());
            let store = ViewPreferencesStore::open_document(directory, workspace.id(), &document).unwrap();
            assert_eq!(store.load().unwrap().value(), Some(value));
            let other = ViewPreferencesStore::open_document(directory, workspace.id(), &other_document).unwrap();
            assert_eq!(other.load().unwrap().value(), None);
        }
        assert_eq!(ViewPreferencesStore::open(directory).unwrap().load().unwrap().value(), Some(ViewPreferences::FitPage));
    };
    if let Some(directory) = env::var_os(PROFILE) {
        let directory = Path::new(&directory);
        assert_eq!(fs::read(directory.join(CHILD_MARKER)).unwrap(), CHILD_MARKER_BYTES);
        check(directory);
        return;
    }

    let profile = tempfile::tempdir().unwrap();
    let directory = fs::canonicalize(profile.path()).unwrap();
    fs::write(directory.join(CHILD_MARKER), CHILD_MARKER_BYTES).unwrap();
    let startup = ViewPreferencesStore::open(&directory).unwrap();
    let startup_revision = startup.save(&startup.load().unwrap(), ViewPreferences::FitPage).unwrap();
    let mut workspaces = WorkspaceStore::open(&directory).unwrap();
    fs::write(directory.join("공유 문서.hwp"), b"document identity fixture").unwrap();
    fs::write(directory.join("다른 문서.hwp"), b"other document identity fixture").unwrap();
    let document = fs::canonicalize(directory.join("공유 문서.hwp")).unwrap();
    for (name, value) in [("회계", percent(125)), ("총무", ViewPreferences::ActualSize)] {
        let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() else {
            panic!("workspace must be created");
        };
        let WorkspaceChange::ThreadCreated(thread) = workspaces.apply(WorkspaceCommand::CreateThread { workspace, title: name }).unwrap() else {
            panic!("chat must be created");
        };
        workspaces.apply(WorkspaceCommand::AppendMessage { workspace, thread, role: MessageRole::User, text: name }).unwrap();
        let store = ViewPreferencesStore::open_document(&directory, workspace, &document).unwrap();
        let initial = store.load().unwrap();
        assert!(matches!(store.save(&startup_revision, value), Err(ViewPreferencesError::Conflict)));
        store.save(&initial, value).unwrap();
        assert!(matches!(store.save(&initial, percent(200)), Err(ViewPreferencesError::Conflict)));
    }
    drop(workspaces);
    drop(startup);
    let output = Command::new(env::current_exe().unwrap())
        .args(["--exact", "view_preferences::tests::document_views_follow_workspace_and_document_after_restart"])
        .env(PROFILE, &directory).output().unwrap();
    assert!(output.status.success() && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
        "{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
}

#[test]
fn a_separate_process_saves_and_an_older_generation_cannot_overwrite_it() {
    let scratch = tempfile::tempdir().unwrap();
    fs::write(scratch.path().join(CHILD_MARKER), CHILD_MARKER_BYTES).unwrap();
    let store = ViewPreferencesStore::open(scratch.path()).unwrap();
    let stale = store.save(&store.load().unwrap(), ViewPreferences::FitPage).unwrap();
    let mut child = Command::new(env::current_exe().unwrap())
        .args(["--exact", "view_preferences::tests::write_from_fixture_process", "--ignored"])
        .env(CHILD_ROOT, scratch.path()).spawn().unwrap();
    let end = Instant::now() + Duration::from_secs(40);
    let status = loop {
        if let Ok(Some(status)) = child.try_wait() {
            break status;
        }
        if Instant::now() >= end {
            let _ = child.kill();
            let _ = child.wait();
            panic!("view preference fixture process did not exit");
        }
        thread::sleep(Duration::from_millis(20));
    };
    assert!(status.success());
    let reopened = ViewPreferencesStore::open(scratch.path()).unwrap().load().unwrap();
    assert_eq!(reopened.value(), Some(ViewPreferences::FitPage));
    assert_ne!(reopened.bytes, stale.bytes);
    let target = scratch.path().join(SNAPSHOT_FILE);
    let original = fs::read(&target).unwrap();
    assert!(matches!(store.save(&stale, ViewPreferences::ActualSize), Err(ViewPreferencesError::Conflict)));
    assert_eq!(fs::read(&target).unwrap(), original);
    assert_eq!(store.save(&reopened, ViewPreferences::ActualSize).unwrap().value(), Some(ViewPreferences::ActualSize));
}

#[test]
#[ignore = "launched by the owning synthetic subprocess test"]
fn write_from_fixture_process() {
    let Some(directory) = env::var_os(CHILD_ROOT).map(PathBuf::from) else { return };
    assert_eq!(fs::read(directory.join(CHILD_MARKER)).unwrap(), CHILD_MARKER_BYTES);
    let store = ViewPreferencesStore::open(&directory).unwrap();
    let first = store.load().unwrap();
    assert_eq!(first.value(), Some(ViewPreferences::FitPage));
    let second = store.save(&first, percent(200)).unwrap();
    store.save(&second, ViewPreferences::FitPage).unwrap();
}

#[cfg(feature = "workspace-reparse-tests")]
#[test]
#[ignore = "creates Windows junctions only in the temporary profile fixture"]
fn reparse_directory_snapshot_and_gate_keep_external_bytes_unchanged() {
    use ViewPreferencesError as Error;

    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("profile");
    let moved = scratch.path().join("moved");
    let outside = scratch.path().join("outside");
    fs::create_dir(&profile).unwrap();
    fs::create_dir(&outside).unwrap();
    let marker = outside.join("leave-intact.txt");
    fs::write(&marker, b"untouched fixture").unwrap();
    let store = ViewPreferencesStore::open(&profile).unwrap();
    let missing = store.load().unwrap();
    let saved = store.save(&missing, percent(170)).unwrap();
    let original = fs::read(profile.join(SNAPSHOT_FILE)).unwrap();

    fs::rename(&profile, &moved).unwrap();
    junction(&profile, &outside);
    assert!(matches!(ViewPreferencesStore::open(&profile), Err(Error::InvalidDirectory)));
    assert!(matches!(store.load(), Err(Error::InvalidDirectory)));
    assert!(matches!(store.save(&saved, percent(125)), Err(Error::InvalidDirectory)));
    assert_eq!(fs::read(moved.join(SNAPSHOT_FILE)).unwrap(), original);
    fs::remove_dir(&profile).unwrap();
    fs::rename(&moved, &profile).unwrap();
    assert_eq!(store.load().unwrap().value(), Some(percent(170)));

    let target = profile.join(SNAPSHOT_FILE);
    fs::remove_file(&target).unwrap();
    junction(&target, &outside);
    assert!(matches!(store.load(), Err(Error::InvalidEntry)));
    assert!(matches!(store.save(&missing, percent(250)), Err(Error::InvalidEntry)));
    assert_ne!(fs::symlink_metadata(&target).unwrap().file_attributes() & REPARSE_POINT, 0);
    fs::remove_dir(&target).unwrap();

    let gate = profile.join(LOCK_FILE);
    fs::remove_file(&gate).unwrap();
    junction(&gate, &outside);
    assert!(store.save(&missing, percent(250)).is_err());
    assert_ne!(fs::symlink_metadata(&gate).unwrap().file_attributes() & REPARSE_POINT, 0);
    assert!(!target.exists());
    fs::remove_dir(&gate).unwrap();
    assert_eq!(fs::read(&marker).unwrap(), b"untouched fixture");
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 1);
}

#[cfg(feature = "workspace-reparse-tests")]
fn junction(link: &Path, target: &Path) {
    let result = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", "$ErrorActionPreference = 'Stop'; New-Item -ItemType Junction -Path $env:JUEONY_TEST_VIEW_LINK -Target $env:JUEONY_TEST_VIEW_TARGET | Out-Null"])
        .env("JUEONY_TEST_VIEW_LINK", link)
        .env("JUEONY_TEST_VIEW_TARGET", target)
        .output().unwrap();
    assert!(result.status.success(), "junction fixture: {}", String::from_utf8_lossy(&result.stderr));
}
