use std::process::Command;

use serde_json::Value;

use super::*;
use crate::workspaces::{MessageRole, ThreadId, WorkspaceId};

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

    fs::write(&path, br#"{"schema":2,"future_state":{}}"#).unwrap();
    assert!(matches!(WorkspaceStore::open(trial.path()), Err(WorkspaceStoreError::UnsupportedSchema(2))));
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
