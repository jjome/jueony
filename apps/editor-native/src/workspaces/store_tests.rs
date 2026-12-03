use std::process::Command;

use serde_json::Value;

use super::*;
use crate::workspaces::{MessageRole, ThreadId, WorkspaceId};

#[test]
fn protected_original_approval_rechecks_owner_and_permission_without_chat_revision() {
    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("profile");
    let root_path = scratch.path().join("root");
    fs::create_dir(&profile).unwrap();
    fs::create_dir(&root_path).unwrap();
    let path = root_path.join("protected.hwpx");
    fs::write(&path, b"fixture bytes").unwrap();
    let path = path.canonicalize().unwrap();
    let mut store = WorkspaceStore::open(&profile).unwrap();
    let mut concurrent = WorkspaceStore::open(&profile).unwrap();
    let owner = create_workspace(&mut store, "Owner");
    let other = create_workspace(&mut store, "Other");
    let none = store.prepare_protected_original_save(&path).unwrap();
    assert!(none.is_none());
    store.commit_protected_original_save(&path, none, || Ok(())).unwrap();
    store.set_work_root(owner, Some(&root_path)).unwrap();
    assert_eq!(store.commit_protected_original_save(&path, None, || panic!("new owner")),
        Err(FileError::ExternalChange));

    for replacement in [None, Some(other)] {
        let approved = store.prepare_protected_original_save(&path).unwrap();
        assert!(approved.is_some());
        store.set_work_root(owner, None).unwrap();
        if let Some(replacement) = replacement {
            store.set_work_root(replacement, Some(&root_path)).unwrap();
        }
        assert_eq!(store.commit_protected_original_save(&path, approved, || panic!("changed owner")),
            Err(FileError::ExternalChange));
        if let Some(replacement) = replacement {
            store.set_work_root(replacement, None).unwrap();
        }
        store.set_work_root(owner, Some(&root_path)).unwrap();
    }

    let approved = store.prepare_protected_original_save(&path).unwrap();
    let root = store.state().workspace(owner).unwrap().work_root().unwrap();
    let service = WorkspaceMutations::for_workspace(root, &profile, owner).unwrap();
    service.protect_directory(&FolderRelativePath::root(), true).unwrap();
    assert_eq!(store.commit_protected_original_save(&path, approved, || panic!("late write lock")),
        Err(FileError::PermissionDenied));
    assert!(matches!(store.prepare_protected_original_save(&path), Err(FileError::PermissionDenied)));
    let root = store.state().workspace(owner).unwrap().work_root().unwrap();
    WorkspaceMutations::for_workspace(root, &profile, owner).unwrap()
        .protect_directory(&FolderRelativePath::root(), false).unwrap();

    let approved = store.prepare_protected_original_save(&path).unwrap();
    store.set_work_root(owner, None).unwrap();
    store.set_work_root(owner, Some(&root_path)).unwrap();
    store.apply(WorkspaceCommand::CreateThread { workspace: other, title: "Unrelated chat" }).unwrap();
    concurrent.refresh().unwrap();
    store.commit_protected_original_save(&path, approved, || {
        assert!(matches!(concurrent.set_work_root(owner, None), Err(WorkspaceStoreError::Busy)));
        Ok(())
    }).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"fixture bytes");
}

#[test]
fn workspace_dialog_split_preserves_legacy_and_rejects_overwrites() {
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join(SNAPSHOT_FILE);
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    store.save_workspace_dialog_split(750).unwrap();
    assert!(!path.exists(), "a view preference must not block first-run legacy import");
    create_workspace(&mut store, "업무");
    let legacy = fs::read(&path).unwrap();
    let revision = store.state().revision();
    assert_eq!(store.workspace_dialog_split(), None);
    assert!(!String::from_utf8_lossy(&legacy).contains("workspace_dialog_split"));

    let mut stale = WorkspaceStore::open(scratch.path()).unwrap();
    store.save_workspace_dialog_split(750).unwrap();
    assert_eq!(store.state().revision(), revision);
    let saved = fs::read(&path).unwrap();
    assert!(matches!(stale.save_workspace_dialog_split(500), Err(WorkspaceStoreError::StaleState)));
    assert!(matches!(store.save_workspace_dialog_split(1001), Err(WorkspaceStoreError::InvalidEntry)));
    {
        let _lock = store.lock_for_write().unwrap();
        assert!(matches!(store.save_workspace_dialog_split(500), Err(WorkspaceStoreError::Busy)));
    }
    assert_eq!(fs::read(&path).unwrap(), saved);
    assert_eq!(WorkspaceStore::open(scratch.path()).unwrap().workspace_dialog_split(), Some(750));

    let mut invalid: Value = serde_json::from_slice(&saved).unwrap();
    for value in [Value::Null, Value::from("broken"), Value::from(1001)] {
        invalid["state"]["workspace_dialog_split"] = value;
        let bytes = serde_json::to_vec(&invalid).unwrap();
        fs::write(&path, &bytes).unwrap();
        let mut reopened = WorkspaceStore::open(scratch.path()).unwrap();
        assert_eq!(reopened.workspace_dialog_split(), None);
        assert!(matches!(reopened.save_workspace_dialog_split(500), Err(WorkspaceStoreError::CorruptSnapshot)));
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
}

fn create_workspace(store: &mut WorkspaceStore, name: &str) -> WorkspaceId {
    match store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() {
        WorkspaceChange::WorkspaceCreated(workspace) => workspace,
        change => panic!("expected new workspace, got {change:?}"),
    }
}

fn create_thread(store: &mut WorkspaceStore, workspace: WorkspaceId, title: &str) -> ThreadId {
    match store.apply(WorkspaceCommand::CreateThread { workspace, title }).unwrap() {
        WorkspaceChange::ThreadCreated(thread) => thread,
        change => panic!("expected new thread, got {change:?}"),
    }
}

const LEGACY_IMPORT_PROFILE: &str = "JUEONY_LEGACY_IMPORT_TEST_PROFILE";
const LEGACY_EXPORT: &str = r#"{
  "format":"jueony-webview-workspace-export","exportVersion":1,"state":{
  "version":1,"activeWorkspaceId":"a",
  "workspaces":[{"id":"a","name":"회계","activeChatId":"ca2"},{"id":"b","name":"총무","activeChatId":"cb"}],
  "chats":[
    {"id":"ca1","workspaceId":"a","title":"이전","messages":[]},
    {"id":"cb","workspaceId":"b","title":"총무 기록","messages":[{"id":"m","role":"assistant","text":"업무 B 📝"}]},
    {"id":"ca2","workspaceId":"a","title":"검토","messages":[{"id":"m","role":"user","text":"업무 A\n초안"}]}
  ]}
}"#;

#[test]
fn imports_legacy_workspace_and_chat_ownership_across_process_restart() {
    if let Some(path) = std::env::var_os(LEGACY_IMPORT_PROFILE) {
        let directory = Path::new(&path);
        assert_eq!(fs::read(directory.join("legacy.json")).unwrap(), LEGACY_EXPORT.as_bytes());
        let reopened = WorkspaceStore::open(directory).unwrap();
        let [first, second] = reopened.state().workspaces() else { panic!("expected two workspaces") };
        assert_eq!(reopened.state().revision(), 1);
        assert_eq!(reopened.state().active_workspace(), Some(first.id()));
        assert_eq!((first.name(), second.name()), ("회계", "총무"));
        assert_eq!(first.threads()[0].title(), "이전");
        assert!(first.threads()[0].messages().is_empty());
        let a = reopened.state().thread(first.id(), first.active_thread()).unwrap();
        let b = reopened.state().thread(second.id(), second.active_thread()).unwrap();
        assert_eq!(a.title(), "검토");
        assert_eq!((a.messages()[0].role(), a.messages()[0].text()), (MessageRole::User, "업무 A\n초안"));
        assert_eq!((b.messages()[0].role(), b.messages()[0].text()), (MessageRole::Assistant, "업무 B 📝"));
        assert!(reopened.state().thread(first.id(), b.id()).is_none());
        assert!(first.linked_folders().is_empty());
        return;
    }
    let trial = tempfile::tempdir().unwrap();
    let separate = tempfile::tempdir().unwrap();
    let source = trial.path().join("legacy.json");
    fs::write(&source, LEGACY_EXPORT).unwrap();
    let mut store = WorkspaceStore::open(trial.path()).unwrap();
    let preview = WorkspaceStore::preview_legacy_profile(&source).unwrap();
    store.import_previewed_legacy_profile(&source, &preview.sha256).unwrap();
    let published = fs::read(trial.path().join(SNAPSHOT_FILE)).unwrap();
    assert!(matches!(store.import_previewed_legacy_profile(&source, &preview.sha256), Err(WorkspaceStoreError::ImportDestinationExists)));
    assert_eq!(fs::read(trial.path().join(SNAPSHOT_FILE)).unwrap(), published);
    assert!(!separate.path().join(SNAPSHOT_FILE).exists());
    assert!(WorkspaceStore::open(separate.path()).unwrap().state().workspaces().is_empty());
    drop(store);
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "workspaces::store::tests::imports_legacy_workspace_and_chat_ownership_across_process_restart"])
        .env(LEGACY_IMPORT_PROFILE, trial.path()).output().unwrap();
    assert!(output.status.success() && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
        "{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
}

#[test]
fn rejected_legacy_import_preserves_source_cache_and_destination() {
    use std::os::windows::fs::OpenOptionsExt;
    use WorkspaceStoreError::*;

    let trial = tempfile::tempdir().unwrap();
    let source = trial.path().join("legacy.json");
    let target = trial.path().join(SNAPSHOT_FILE);
    let mut store = WorkspaceStore::open(trial.path()).unwrap();
    let wrong_owner = LEGACY_EXPORT.replace("\"activeChatId\":\"ca2\"", "\"activeChatId\":\"cb\"");
    let wrong_version = LEGACY_EXPORT.replace("\"version\":1", "\"version\":98");
    for payload in ["{", wrong_owner.as_str(), wrong_version.as_str()] {
        fs::write(&source, payload).unwrap();
        let error = WorkspaceStore::preview_legacy_profile(&source).err().unwrap();
        if payload == wrong_version {
            assert!(matches!(error, UnsupportedLegacyVersion(98)));
        } else {
            assert!(matches!(error, InvalidLegacyProfile));
        }
        assert_eq!(fs::read(&source).unwrap(), payload.as_bytes());
        assert!(!target.exists());
        assert_eq!(store.state(), &WorkspaceState::default());
    }
    let oversized = vec![b' '; MAX_SNAPSHOT_BYTES + 1];
    fs::write(&source, &oversized).unwrap();
    assert!(matches!(WorkspaceStore::preview_legacy_profile(&source), Err(TooLarge)));
    assert_eq!(fs::read(&source).unwrap(), oversized);
    fs::write(&source, LEGACY_EXPORT).unwrap();
    let digest = WorkspaceStore::preview_legacy_profile(&source).unwrap().sha256;
    let writer = OpenOptions::new().write(true).share_mode(1 | 2).open(&source).unwrap();
    assert!(matches!(store.import_previewed_legacy_profile(&source, &digest), Err(Io(error)) if error.raw_os_error() == Some(32)));
    assert!(!target.exists());
    drop(writer);

    fs::write(&target, b"truncated destination").unwrap();
    assert!(matches!(store.import_previewed_legacy_profile(&source, &digest), Err(CorruptSnapshot)));
    assert_eq!(fs::read(&target).unwrap(), b"truncated destination");
    assert_eq!(store.state(), &WorkspaceState::default());
    let other = tempfile::tempdir().unwrap();
    let target = other.path().join(SNAPSHOT_FILE);
    let mut stale = WorkspaceStore::open(other.path()).unwrap();
    let mut winner = WorkspaceStore::open(other.path()).unwrap();
    create_workspace(&mut winner, "동시 저장");
    let published = fs::read(&target).unwrap();
    assert!(matches!(stale.import_previewed_legacy_profile(&source, &digest), Err(StaleState)));
    assert_eq!(fs::read(&target).unwrap(), published);
    assert_eq!(stale.state(), &WorkspaceState::default());
    assert_eq!(fs::read(&source).unwrap(), LEGACY_EXPORT.as_bytes());
}

#[test]
fn chat_model_settings_follow_snapshot_lifetime_and_scope() {
    let trial = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(trial.path()).unwrap();
    let workspace = create_workspace(&mut store, "합성 업무");
    let thread = store.state().workspace(workspace).unwrap().active_thread();
    let other = create_workspace(&mut store, "다른 업무");
    let revision = store.state().revision();
    let path = trial.path().join(SNAPSHOT_FILE);
    let old_snapshot = fs::read(&path).unwrap();
    assert!(!String::from_utf8_lossy(&old_snapshot).contains("model_settings"));
    let reopened = WorkspaceStore::open(trial.path()).unwrap();
    assert!(reopened.state().thread(workspace, thread).unwrap().model_settings().is_none());

    let model = ModelSelection::openai("synthetic-model".into()).unwrap();
    assert!(matches!(store.set_chat_model(other, thread, revision, Some(model.clone())),
        Err(WorkspaceStoreError::Command(WorkspaceError::ThreadNotInWorkspace))));
    assert_eq!(store.set_chat_model(workspace, thread, revision, Some(model.clone())).unwrap(),
        WorkspaceChange::Updated);
    let revision = store.state().revision();
    assert_eq!(store.set_chat_model(workspace, thread, revision, Some(model.clone())).unwrap(),
        WorkspaceChange::Unchanged);
    let mut reopened = WorkspaceStore::open(trial.path()).unwrap();
    let settings = reopened.state().thread(workspace, thread).unwrap().model_settings().unwrap();
    assert_eq!(settings.selection(), &model);
    let updated = fs::read(&path).unwrap();
    for (field, value) in [
        ("workspace", serde_json::to_value(other).unwrap()),
        ("version", serde_json::json!(2)),
        ("api_key", serde_json::json!("synthetic-secret-marker")),
        ("model", serde_json::json!("https://example.invalid")),
    ] {
        let mut corrupt: Value = serde_json::from_slice(&updated).unwrap();
        corrupt["state"]["workspaces"][0]["threads"][0]["model_settings"][field] = value;
        let corrupt = serde_json::to_vec(&corrupt).unwrap();
        fs::write(&path, &corrupt).unwrap();
        assert!(matches!(reopened.refresh(), Err(WorkspaceStoreError::CorruptSnapshot)));
        assert!(matches!(reopened.set_chat_model(workspace, thread, revision, None),
            Err(WorkspaceStoreError::CorruptSnapshot)));
        assert_eq!(fs::read(&path).unwrap(), corrupt);
    }
    fs::write(&path, updated).unwrap();
    assert_eq!(reopened.set_chat_model(workspace, thread, revision, None).unwrap(),
        WorkspaceChange::Updated);
    assert!(WorkspaceStore::open(trial.path()).unwrap()
        .state().thread(workspace, thread).unwrap().model_settings().is_none());
}

#[test]
fn chat_model_dispatch_rechecks_disk_revision_active_chat_and_provider() {
    let trial = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(trial.path()).unwrap();
    let workspace = create_workspace(&mut store, "합성 업무");
    let thread = store.state().workspace(workspace).unwrap().active_thread();
    let first = ModelSelection::openai("same-model".into()).unwrap();
    let second = ModelSelection::anthropic("same-model".into()).unwrap();
    store.set_chat_model(workspace, thread, store.state().revision(), Some(first.clone())).unwrap();
    let revision = store.state().revision();
    let approved = store.state().thread(workspace, thread).unwrap().model_settings().unwrap().clone();
    let (selection, _) = store.confirm_chat_model(revision, ChatModelApproval::from_user_approval(&approved)).unwrap();
    assert_eq!(selection, first);

    let mut other_window = WorkspaceStore::open(trial.path()).unwrap();
    other_window.set_chat_model(workspace, thread, revision, Some(second)).unwrap();
    assert!(matches!(store.confirm_chat_model(revision, ChatModelApproval::from_user_approval(&approved)),
        Err(WorkspaceStoreError::StaleState)));
    assert!(matches!(store.confirm_chat_model(store.state().revision(), ChatModelApproval::from_user_approval(&approved)),
        Err(WorkspaceStoreError::ModelApprovalRequired)));
    other_window.set_chat_model(workspace, thread, other_window.state().revision(), Some(first.clone())).unwrap();
    let other_thread = create_thread(&mut other_window, workspace, "다른 채팅");
    other_window.set_chat_model(workspace, other_thread, other_window.state().revision(), Some(first)).unwrap();
    assert!(matches!(store.confirm_chat_model(other_window.state().revision(), ChatModelApproval::from_user_approval(&approved)),
        Err(WorkspaceStoreError::ModelApprovalRequired)));
}

#[test]
fn reopens_independent_workspaces_threads_and_messages() {
    let trial = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(trial.path()).unwrap();
    assert!(store.state().active_workspace().is_none());
    let first = create_workspace(&mut store, " 총무 ");
    let first_thread = store.state().workspace(first).unwrap().active_thread();
    assert_eq!(store.state().thread(first, first_thread).unwrap().title(), "첫 채팅");
    let second = create_workspace(&mut store, "");
    assert_eq!(store.state().workspace(second).unwrap().name(), "새 업무");
    let second_thread = store.state().workspace(second).unwrap().active_thread();
    let extra_thread = create_thread(&mut store, first, " ");
    assert_eq!(store.state().thread(first, extra_thread).unwrap().title(), "새 채팅");
    assert_eq!(store.state().active_workspace(), Some(second));
    store.apply(WorkspaceCommand::RenameWorkspace { workspace: first, name: "회계팀" }).unwrap();
    store.apply(WorkspaceCommand::RenameThread { workspace: first, thread: extra_thread, title: "검토 📝" }).unwrap();
    store.apply(WorkspaceCommand::AppendMessage {
        workspace: first, thread: extra_thread, role: MessageRole::User, text: "안녕하세요.\n검토 부탁합니다.",
    }).unwrap();
    store.apply(WorkspaceCommand::AppendMessage {
        workspace: second, thread: second_thread, role: MessageRole::Assistant, text: "두 번째 업무 기록",
    }).unwrap();

    let expected = store.state().clone();
    let cross_thread = [
        WorkspaceCommand::SwitchThread { workspace: second, thread: extra_thread },
        WorkspaceCommand::RenameThread { workspace: second, thread: extra_thread, title: "바꾸지 않음" },
        WorkspaceCommand::AppendMessage { workspace: second, thread: extra_thread, role: MessageRole::User, text: "격리" },
    ];
    for command in cross_thread {
        assert!(matches!(store.apply(command), Err(WorkspaceStoreError::Command(WorkspaceError::ThreadNotInWorkspace))));
    }
    assert!(matches!(store.apply(WorkspaceCommand::RenameWorkspace { workspace: first, name: "" }),
        Err(WorkspaceStoreError::Command(WorkspaceError::InvalidLabel))));
    assert!(matches!(store.apply(WorkspaceCommand::AppendMessage {
        workspace: first, thread: extra_thread, role: MessageRole::Assistant, text: "잘못된\0입력",
    }), Err(WorkspaceStoreError::Command(WorkspaceError::InvalidMessage))));
    assert_eq!(store.state(), &expected);
    assert_eq!(store.apply(WorkspaceCommand::SwitchWorkspace { workspace: second }).unwrap(), WorkspaceChange::Unchanged);
    assert_eq!(store.state(), &expected);
    drop(store);

    let mut reopened = WorkspaceStore::open(trial.path()).unwrap();
    assert_eq!(reopened.state(), &expected);
    assert_eq!(reopened.state().workspaces().iter().map(|workspace| workspace.id()).collect::<Vec<_>>(), vec![first, second]);
    reopened.apply(WorkspaceCommand::SwitchWorkspace { workspace: first }).unwrap();
    assert_eq!(reopened.state().workspace(first).unwrap().active_thread(), extra_thread);
    let thread = reopened.state().thread(first, extra_thread).unwrap();
    assert_eq!(thread.id(), extra_thread);
    assert_eq!(thread.title(), "검토 📝");
    assert_eq!(thread.messages()[0].role(), MessageRole::User);
    assert_eq!(thread.messages()[0].text(), "안녕하세요.\n검토 부탁합니다.");
    assert!(reopened.state().thread(first, first_thread).unwrap().messages().is_empty());
    assert_eq!(reopened.state().thread(second, second_thread).unwrap().messages()[0].text(), "두 번째 업무 기록");
    reopened.apply(WorkspaceCommand::SwitchThread { workspace: first, thread: first_thread }).unwrap();
    let last = WorkspaceStore::open(trial.path()).unwrap();
    assert_eq!(last.state().active_workspace(), Some(first));
    assert_eq!(last.state().workspace(first).unwrap().active_thread(), first_thread);
    assert_eq!(last.state().workspace(first).unwrap().threads().len(), 2);
}

#[test]
fn an_equivalent_snapshot_with_different_bytes_is_preserved_until_refresh() {
    let trial = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(trial.path()).unwrap();
    let workspace = create_workspace(&mut store, "회계");
    let target = trial.path().join(SNAPSHOT_FILE);
    let mut externally_saved = fs::read(&target).unwrap();
    externally_saved.push(b'\n');
    fs::write(&target, &externally_saved).unwrap();

    let command = WorkspaceCommand::RenameWorkspace { workspace, name: "총무" };
    assert!(matches!(store.apply(command), Err(WorkspaceStoreError::StaleState)));
    assert_eq!(store.state().workspace(workspace).unwrap().name(), "회계");
    assert_eq!(fs::read(&target).unwrap(), externally_saved);
    store.refresh().unwrap();
    assert_eq!(store.apply(command).unwrap(), WorkspaceChange::Updated);
}

#[test]
fn stale_writer_keeps_the_old_cache_and_never_overwrites_the_published_state() {
    let trial = tempfile::tempdir().unwrap();
    let mut first = WorkspaceStore::open(trial.path()).unwrap();
    let mut second = WorkspaceStore::open(trial.path()).unwrap();
    let owner = create_workspace(&mut first, "먼저 저장");
    assert!(matches!(second.apply(WorkspaceCommand::CreateWorkspace { name: "오래된 상태" }),
        Err(WorkspaceStoreError::StaleState)));
    assert_eq!(second.state(), &WorkspaceState::default());
    assert_eq!(WorkspaceStore::open(trial.path()).unwrap().state(), first.state());
    second.refresh().unwrap();
    second.apply(WorkspaceCommand::RenameWorkspace { workspace: owner, name: "새 이름" }).unwrap();
    assert_eq!(second.state().revision(), first.state().revision() + 1);
    assert_eq!(WorkspaceStore::open(trial.path()).unwrap().state(), second.state());
}

#[test]
fn corrupt_or_oversized_snapshots_are_rejected_without_resetting_state() {
    let trial = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(trial.path()).unwrap();
    create_workspace(&mut store, "첫 업무");
    create_workspace(&mut store, "다른 업무");
    let expected = store.state().clone();
    let path = trial.path().join(SNAPSHOT_FILE);
    let original: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();

    let mut duplicate = original.clone();
    duplicate["state"]["workspaces"][1]["id"] = original["state"]["workspaces"][0]["id"].clone();
    let mut cross_thread = original.clone();
    cross_thread["state"]["workspaces"][1]["active_thread"] =
        original["state"]["workspaces"][0]["active_thread"].clone();
    let mut duplicate_thread = original.clone();
    let stolen = original["state"]["workspaces"][0]["threads"][0]["id"].clone();
    duplicate_thread["state"]["workspaces"][1]["threads"][0]["id"] = stolen.clone();
    duplicate_thread["state"]["workspaces"][1]["active_thread"] = stolen;
    let mut wrong_allocator = original.clone();
    wrong_allocator["state"]["next_id"] = 1.into();
    let mut no_active = original;
    no_active["state"]["active_workspace"] = Value::Null;

    let mut invalid = vec![b"{invalid json".to_vec()];
    invalid.extend([duplicate, cross_thread, duplicate_thread, wrong_allocator, no_active]
        .iter().map(|value| serde_json::to_vec(value).unwrap()));
    for bytes in invalid {
        fs::write(&path, &bytes).unwrap();
        assert!(matches!(WorkspaceStore::open(trial.path()), Err(WorkspaceStoreError::CorruptSnapshot)));
        assert!(matches!(store.refresh(), Err(WorkspaceStoreError::CorruptSnapshot)));
        assert!(matches!(store.apply(WorkspaceCommand::CreateWorkspace { name: "쓰지 않음" }),
            Err(WorkspaceStoreError::CorruptSnapshot)));
        assert_eq!(store.state(), &expected);
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }

    fs::write(&path, br#"{"schema":4,"future_state":{}}"#).unwrap();
    assert!(matches!(WorkspaceStore::open(trial.path()), Err(WorkspaceStoreError::UnsupportedSchema(4))));
    File::create(&path).unwrap().set_len(MAX_SNAPSHOT_BYTES as u64 + 1).unwrap();
    assert!(matches!(store.refresh(), Err(WorkspaceStoreError::TooLarge)));
    assert_eq!(store.state(), &expected);
}

#[cfg(windows)]
#[test]
fn blocked_windows_publish_preserves_the_original_file_and_cache() {
    use std::os::windows::fs::OpenOptionsExt;

    let trial = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(trial.path()).unwrap();
    let workspace = create_workspace(&mut store, "기존 이름");
    let path = trial.path().join(SNAPSHOT_FILE);
    let original = fs::read(&path).unwrap();
    let cached = store.state().clone();
    // With FILE_SHARE_READ alone the old file can be read but cannot be overwritten or unlinked.
    let sharing_guard = OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();
    let command = WorkspaceCommand::RenameWorkspace { workspace, name: "바뀐 이름" };
    assert!(matches!(store.apply(command), Err(WorkspaceStoreError::Io(error))
        if matches!(error.raw_os_error(), Some(5 | 32))));
    assert_eq!(store.state(), &cached);
    assert_eq!(fs::read(&path).unwrap(), original);
    drop(sharing_guard);

    assert_eq!(store.apply(command).unwrap(), WorkspaceChange::Updated);
    assert_eq!(WorkspaceStore::open(trial.path()).unwrap().state().workspace(workspace).unwrap().name(), "바뀐 이름");
}

#[test]
fn lock_prevents_a_concurrent_process_from_publishing_and_releases_after_exit() {
    const DIRECTORY: &str = "JUEONY_WORKSPACE_TEST_DIRECTORY";
    const EXPECT_BUSY: &str = "JUEONY_WORKSPACE_TEST_EXPECT_BUSY";
    if let Some(directory) = std::env::var_os(DIRECTORY) {
        let mut store = WorkspaceStore::open(Path::new(&directory)).unwrap();
        assert_eq!(store.state().workspaces().len(), 1);
        if std::env::var_os(EXPECT_BUSY).is_some() {
            assert!(matches!(store.apply(WorkspaceCommand::CreateWorkspace { name: "대기" }), Err(WorkspaceStoreError::Busy)));
        } else {
            create_workspace(&mut store, "다른 프로세스");
        }
        return;
    }

    let trial = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(trial.path()).unwrap();
    create_workspace(&mut store, "처음");
    let original = fs::read(trial.path().join(SNAPSHOT_FILE)).unwrap();
    let run_child = |busy: bool| {
        let mut child = Command::new(std::env::current_exe().unwrap());
        child.args(["--exact", "workspaces::store::tests::lock_prevents_a_concurrent_process_from_publishing_and_releases_after_exit"])
            .env(DIRECTORY, trial.path());
        if busy {
            child.env(EXPECT_BUSY, "1");
        } else {
            child.env_remove(EXPECT_BUSY);
        }
        let output = child.output().unwrap();
        assert!(output.status.success() && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
            "{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    };
    let gate = store.lock_for_write().unwrap();
    run_child(true);
    assert_eq!(fs::read(trial.path().join(SNAPSHOT_FILE)).unwrap(), original);
    drop(gate);
    run_child(false);
    store.refresh().unwrap();
    assert_eq!(store.state().workspaces().len(), 2);
    let active = store.state().workspace(store.state().active_workspace().unwrap()).unwrap();
    assert_eq!(active.name(), "다른 프로세스");
}

const WORK_ROOT_RESTART: &str = "JUEONY_WORK_ROOT_RESTART_TEST";

#[test]
fn work_root_isolated_and_reopened_in_another_process() {
    let relative = FolderRelativePath::parse(Path::new("sub/document.hwpx")).unwrap();
    if let Some(profile) = std::env::var_os(WORK_ROOT_RESTART) {
        let reopened = WorkspaceStore::open(Path::new(&profile)).unwrap();
        let [first, second] = reopened.state().workspaces() else { panic!("two workspaces expected") };
        for (workspace, expected) in [(first, b"first".as_slice()), (second, b"second".as_slice())] {
            let folder = reopened.resolve_work_root_directory(
                workspace.id(), &FolderRelativePath::parse(Path::new("sub")).unwrap(),
            ).unwrap();
            assert_eq!(folder.path().file_name().unwrap(), "sub");
            let opened = reopened.open_work_root_file(workspace.id(), &relative).unwrap();
            let mut bytes = Vec::new();
            opened.file().read_to_end(&mut bytes).unwrap();
            assert_eq!(bytes, expected);
            assert!(!workspace.linked_folders().is_empty() || workspace.id() == second.id());
        }
        return;
    }

    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("profile");
    fs::create_dir(&profile).unwrap();
    let mut store = WorkspaceStore::open(&profile).unwrap();
    let first = create_workspace(&mut store, "첫 업무");
    let second = create_workspace(&mut store, "둘째 업무");
    let path_a = scratch.path().join("first");
    let path_b = scratch.path().join("second");
    for (root, bytes) in [(&path_a, b"first".as_slice()), (&path_b, b"second".as_slice())] {
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join(relative.as_path()), bytes).unwrap();
    }
    let old_profile = fs::read(profile.join(SNAPSHOT_FILE)).unwrap();
    assert!(!String::from_utf8_lossy(&old_profile).contains("work_root"));
    let old = WorkspaceStore::open(&profile).unwrap();
    assert!(old.state().workspace(first).unwrap().work_root().is_none());
    assert!(FolderRelativePath::parse(Path::new("../second/sub")).is_err());
    store.attach_folder(first, &path_b).unwrap();
    store.set_work_root(first, Some(&path_a)).unwrap();
    assert!(matches!(store.set_work_root(second, Some(&path_a.join("sub"))),
        Err(WorkspaceStoreError::Command(WorkspaceError::OverlappingWorkRoot))));
    store.set_work_root(second, Some(&path_b)).unwrap();
    assert_eq!(store.set_work_root(second, Some(&path_b)).unwrap(), WorkspaceChange::Unchanged);
    assert!(matches!(old.open_work_root_file(first, &relative),
        Err(WorkspaceRootError::Store(WorkspaceStoreError::StaleState))));
    let published = fs::read(profile.join(SNAPSHOT_FILE)).unwrap();
    let result = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "workspaces::store::tests::work_root_isolated_and_reopened_in_another_process", "--nocapture"])
        .env(WORK_ROOT_RESTART, &profile).output().unwrap();
    assert!(result.status.success() && String::from_utf8_lossy(&result.stdout).contains("1 passed"),
        "{} {}", String::from_utf8_lossy(&result.stdout), String::from_utf8_lossy(&result.stderr));

    use std::os::windows::fs::OpenOptionsExt;
    let locked = OpenOptions::new().read(true).share_mode(0).open(path_a.join(relative.as_path())).unwrap();
    assert!(matches!(store.open_work_root_file(first, &relative),
        Err(WorkspaceRootError::Folder(LinkedFolderError::Io(error))) if error.raw_os_error() == Some(32)));
    drop(locked);
    let moved = scratch.path().join("moved");
    fs::rename(&path_a, &moved).unwrap();
    assert!(matches!(store.resolve_work_root_directory(first, &FolderRelativePath::root()),
        Err(WorkspaceRootError::Folder(LinkedFolderError::Io(error))) if error.kind() == io::ErrorKind::NotFound));
    fs::create_dir(&path_a).unwrap();
    assert!(matches!(store.resolve_work_root_directory(first, &FolderRelativePath::root()),
        Err(WorkspaceRootError::IdentityChanged)));
    assert_eq!(fs::read(profile.join(SNAPSHOT_FILE)).unwrap(), published);
    assert_eq!(fs::read(moved.join(relative.as_path())).unwrap(), b"first");
    assert_eq!(fs::read(path_b.join(relative.as_path())).unwrap(), b"second");
    assert!(store.open_work_root_file(second, &relative).is_ok());
}

#[test]
fn work_root_listing_remains_scoped_and_refuses_detached_or_replaced_paths() {
    use crate::workspaces::FolderEntryKind::{Directory, File};

    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("profile");
    let alpha = scratch.path().join("첫 업무");
    let beta = scratch.path().join("둘째 업무");
    let sub = "한글 하위";
    for directory in [&profile, &alpha, &beta] { fs::create_dir(directory).unwrap(); }
    for directory in [&alpha, &beta] { fs::create_dir(directory.join(sub)).unwrap(); }
    fs::write(alpha.join("가나다.HWP"), b"A").unwrap();
    fs::write(alpha.join(sub).join("상세.hwpx"), b"child").unwrap();
    fs::write(alpha.join("외부참고.pdf"), b"reference").unwrap();
    fs::write(beta.join("다른.HwPx"), b"B").unwrap();
    let junction = alpha.join("연결점");
    let command = Command::new("cmd.exe").args(["/d", "/c", "mklink", "/j"])
        .arg(&junction).arg(&beta).output().unwrap();
    assert!(command.status.success(), "{}", String::from_utf8_lossy(&command.stderr));

    let mut store = WorkspaceStore::open(&profile).unwrap();
    let first = create_workspace(&mut store, "A");
    let second = create_workspace(&mut store, "B");
    store.set_work_root(first, Some(&alpha)).unwrap();
    store.set_work_root(second, Some(&beta)).unwrap();
    let reference = store.attach_folder(second, &alpha).unwrap();
    let listing = |listing: FolderListing| listing.entries.into_iter()
        .map(|entry| (entry.kind, entry.path.as_path().file_name().unwrap().to_owned())).collect::<Vec<_>>();
    let root = FolderRelativePath::root();
    let mut reopened = WorkspaceStore::open(&profile).unwrap();
    let alpha_listing = reopened.list_work_root(first, &root).unwrap();
    assert_eq!(alpha_listing.skipped, 1);
    assert_eq!(listing(alpha_listing), [(Directory, sub.into()), (File, "가나다.HWP".into())]);
    assert_eq!(listing(reopened.list_work_root(second, &root).unwrap()),
        [(Directory, sub.into()), (File, "다른.HwPx".into())]);
    let under = FolderRelativePath::parse(Path::new(sub)).unwrap();
    assert_eq!(listing(reopened.list_work_root(first, &under).unwrap()), [(File, "상세.hwpx".into())]);
    assert!(reopened.list_work_root(second, &under).unwrap().entries.is_empty());
    let trusted_reference = reopened.list_folder(second, reference, &root).unwrap();
    assert!(trusted_reference.entries.iter().any(|entry| entry.path.as_path() == Path::new("외부참고.pdf")));
    let linked_path = FolderRelativePath::parse(Path::new("연결점")).unwrap();
    assert!(matches!(reopened.list_work_root(first, &linked_path),
        Err(WorkspaceRootError::Folder(LinkedFolderError::ReparsePoint))));
    fs::remove_dir(&junction).unwrap();

    let moved = scratch.path().join("옮긴 루트");
    fs::rename(&alpha, &moved).unwrap();
    assert!(matches!(reopened.list_work_root(first, &root),
        Err(WorkspaceRootError::Folder(LinkedFolderError::Io(error))) if error.kind() == io::ErrorKind::NotFound));
    fs::create_dir(&alpha).unwrap();
    fs::write(alpha.join("새 파일.hwp"), b"replacement").unwrap();
    assert!(matches!(reopened.list_work_root(first, &root), Err(WorkspaceRootError::IdentityChanged)));
    store.set_work_root(first, None).unwrap();
    assert!(matches!(reopened.list_work_root(first, &root),
        Err(WorkspaceRootError::Store(WorkspaceStoreError::StaleState))));
    reopened.refresh().unwrap();
    assert!(matches!(reopened.list_work_root(first, &root), Err(WorkspaceRootError::NotAssigned)));
    assert_eq!(listing(reopened.list_work_root(second, &root).unwrap()),
        [(Directory, sub.into()), (File, "다른.HwPx".into())]);
    assert_eq!(fs::read(moved.join("가나다.HWP")).unwrap(), b"A");
    assert_eq!(fs::read(beta.join("다른.HwPx")).unwrap(), b"B");
}

#[cfg(windows)]
#[test]
fn publish_waits_out_a_reader_that_briefly_holds_the_snapshot_without_delete_sharing() {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 0x1;

    let trial = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(trial.path()).unwrap();
    let workspace = create_workspace(&mut store, "검사 중");
    let reader = OpenOptions::new().read(true).share_mode(FILE_SHARE_READ)
        .open(trial.path().join(SNAPSHOT_FILE)).unwrap();
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        drop(reader);
    });
    store.apply(WorkspaceCommand::RenameWorkspace { workspace, name: "검사 뒤" }).unwrap();
    release.join().unwrap();
    assert_eq!(WorkspaceStore::open(trial.path()).unwrap().state(), store.state());
}

#[cfg(windows)]
#[test]
fn publish_reports_a_snapshot_that_stays_locked() {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 0x1;

    let trial = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(trial.path()).unwrap();
    let workspace = create_workspace(&mut store, "잠김");
    let expected = store.state().clone();
    let _reader = OpenOptions::new().read(true).share_mode(FILE_SHARE_READ)
        .open(trial.path().join(SNAPSHOT_FILE)).unwrap();
    let error = store.apply(WorkspaceCommand::RenameWorkspace { workspace, name: "바뀌지 않음" }).unwrap_err();
    assert!(matches!(&error, WorkspaceStoreError::Io(io) if io.kind() == io::ErrorKind::PermissionDenied),
        "{error:?}");
    assert_eq!(store.state(), &expected);
}
