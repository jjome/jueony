use std::{process::{Command, Stdio}, thread, time::{Duration, Instant}};

use serde_json::{Value, json};

use super::*;
use crate::workspaces::MessageRole;

const USER: &str = "  확인할 질문 🧭\r\n다음 줄  ";
const ASSISTANT: &str = " 답변의 원문 e\u{0301}\n끝 ";

fn create_workspace(store: &mut WorkspaceStore, name: &str) -> (WorkspaceId, ThreadId) {
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap()
    else { panic!("expected a workspace") };
    let thread = store.state().workspace(workspace).unwrap().active_thread();
    (workspace, thread)
}

fn seed_messages(path: &Path, count: usize, text: &str) -> Vec<u8> {
    let snapshot = path.join(SNAPSHOT_FILE);
    let mut persisted: Value = serde_json::from_slice(&fs::read(&snapshot).unwrap()).unwrap();
    let one = json!({"role":"user","text":text});
    persisted["state"]["workspaces"][0]["threads"][0]["messages"] =
        Value::Array(vec![one; count]);
    let bytes = serde_json::to_vec(&persisted).unwrap();
    fs::write(snapshot, &bytes).unwrap();
    bytes
}

#[test]
fn publishes_both_exact_roles_and_texts_in_one_revision_after_old_append() {
    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let (workspace, thread) = create_workspace(&mut store, "합성 업무");
    store.apply(WorkspaceCommand::AppendMessage {
        workspace, thread, role: MessageRole::Assistant, text: "이전 방식으로 저장한 기록",
    }).unwrap();
    let expected_revision = store.state().revision();
    assert_eq!(store.append_exchange(workspace, thread, expected_revision, USER, ASSISTANT).unwrap(),
        WorkspaceChange::Updated);
    let reopened = WorkspaceStore::open(scratch.path()).unwrap();
    assert_eq!(reopened.state(), store.state());
    assert_eq!(reopened.state().revision(), expected_revision + 1);
    let saved = reopened.state().thread(workspace, thread).unwrap().messages();
    let messages: Vec<_> = saved.iter().map(|message| (message.role(), message.text())).collect();
    assert_eq!(messages, [
        (MessageRole::Assistant, "이전 방식으로 저장한 기록"),
        (MessageRole::User, USER),
        (MessageRole::Assistant, ASSISTANT),
    ]);
    assert!(matches!(store.append_exchange(workspace, thread, expected_revision, USER, ASSISTANT),
        Err(WorkspaceStoreError::StaleState)));
    assert_eq!(WorkspaceStore::open(scratch.path()).unwrap().state(), reopened.state());
}

#[test]
fn rejects_a_stale_revision_and_an_inactive_or_foreign_chat() {
    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let (other, other_thread) = create_workspace(&mut store, "다른 업무");
    let (workspace, earlier_thread) = create_workspace(&mut store, "현재 업무");
    let earlier_revision = store.state().revision();
    let WorkspaceChange::ThreadCreated(current_thread) = store.apply(
        WorkspaceCommand::CreateThread { workspace, title: "현재 채팅" },
    ).unwrap() else { panic!("expected a new thread") };
    let revision = store.state().revision();
    let committed = fs::read(scratch.path().join(SNAPSHOT_FILE)).unwrap();
    let cached = store.state().clone();

    assert!(matches!(
        store.append_exchange(workspace, earlier_thread, earlier_revision, USER, ASSISTANT),
        Err(WorkspaceStoreError::StaleState)
    ));
    for (target, thread) in [(workspace, earlier_thread), (other, other_thread), (workspace, other_thread)] {
        assert!(matches!(store.append_exchange(target, thread, revision, USER, ASSISTANT),
            Err(WorkspaceStoreError::Command(WorkspaceError::InactiveChat))));
    }
    assert_eq!(store.state(), &cached);
    assert_eq!(fs::read(scratch.path().join(SNAPSHOT_FILE)).unwrap(), committed);
    assert!(store.state().thread(workspace, current_thread).unwrap().messages().is_empty());
}

#[test]
fn validates_both_texts_and_reserves_two_message_slots() {
    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let (workspace, thread) = create_workspace(&mut store, "합성 업무");
    let valid_at_limit = "한".repeat(65_536 / 3) + "x";
    let too_large = valid_at_limit.clone() + "x";
    let revision = store.state().revision();
    let path = scratch.path().join(SNAPSHOT_FILE);
    let original = fs::read(&path).unwrap();
    for (user, response) in [
        ("", ASSISTANT),
        (USER, " \r\n "),
        ("잘못된\0질문", ASSISTANT),
        (USER, "잘못된\0답변"),
        (too_large.as_str(), ASSISTANT),
        (USER, too_large.as_str()),
    ] {
        assert!(matches!(store.append_exchange(workspace, thread, revision, user, response),
            Err(WorkspaceStoreError::Command(WorkspaceError::InvalidMessage))));
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(store.state().thread(workspace, thread).unwrap().messages().is_empty());
    }

    let one_slot = seed_messages(scratch.path(), 1_023, "기존 기록");
    store.refresh().unwrap();
    assert!(matches!(store.append_exchange(workspace, thread, revision, USER, ASSISTANT),
        Err(WorkspaceStoreError::Command(WorkspaceError::LimitReached))));
    assert_eq!(fs::read(&path).unwrap(), one_slot);
    assert_eq!(store.state().thread(workspace, thread).unwrap().messages().len(), 1_023);

    seed_messages(scratch.path(), 1_022, "기존 기록");
    store.refresh().unwrap();
    store.append_exchange(workspace, thread, revision, &valid_at_limit, ASSISTANT).unwrap();
    let messages = store.state().thread(workspace, thread).unwrap().messages();
    assert_eq!(messages.len(), 1_024);
    assert_eq!(messages[1_022].text(), valid_at_limit);
    assert_eq!(messages[1_023].text(), ASSISTANT);
}

#[test]
fn total_snapshot_size_failure_keeps_both_memory_and_disk_intact() {
    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let (workspace, thread) = create_workspace(&mut store, "합성 업무");
    let prior = seed_messages(scratch.path(), 63, &"a".repeat(64 * 1024));
    let message = "b".repeat(40 * 1024);
    assert!(prior.len() + message.len() < MAX_SNAPSHOT_BYTES);
    assert!(prior.len() + message.len() * 2 > MAX_SNAPSHOT_BYTES);
    store.refresh().unwrap();
    let cached = store.state().clone();
    assert!(matches!(store.append_exchange(workspace, thread, cached.revision(), &message, &message),
        Err(WorkspaceStoreError::TooLarge)));
    assert_eq!(fs::read(scratch.path().join(SNAPSHOT_FILE)).unwrap(), prior);
    assert_eq!(store.state(), &cached);
}

#[test]
fn windows_share_violation_preserves_both_messages_until_a_successful_retry() {
    use std::os::windows::fs::OpenOptionsExt;

    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let (workspace, thread) = create_workspace(&mut store, "합성 업무");
    let path = scratch.path().join(SNAPSHOT_FILE);
    let original = fs::read(&path).unwrap();
    let revision = store.state().revision();
    let shared_read = OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();
    assert!(matches!(store.append_exchange(workspace, thread, revision, USER, ASSISTANT),
        Err(WorkspaceStoreError::Io(error)) if matches!(error.raw_os_error(), Some(5 | 32))));
    assert_eq!(fs::read(&path).unwrap(), original);
    assert_eq!(store.state().revision(), revision);
    assert!(store.state().thread(workspace, thread).unwrap().messages().is_empty());
    drop(shared_read);

    store.append_exchange(workspace, thread, revision, USER, ASSISTANT).unwrap();
    assert_eq!(WorkspaceStore::open(scratch.path()).unwrap().state(), store.state());
    assert_eq!(store.state().thread(workspace, thread).unwrap().messages().len(), 2);
}

#[test]
fn another_process_observes_the_lock_and_its_commit_expires_the_prior_approval() {
    const DIRECTORY: &str = "JUEONY_ATOMIC_EXCHANGE_TEST_DIRECTORY";
    const STAGE: &str = "JUEONY_ATOMIC_EXCHANGE_TEST_STAGE";
    const TEST_NAME: &str =
        "workspaces::store::exchange_tests::another_process_observes_the_lock_and_its_commit_expires_the_prior_approval";

    if let Some(directory) = std::env::var_os(DIRECTORY) {
        let mut store = WorkspaceStore::open(Path::new(&directory)).unwrap();
        let workspace = store.state().active_workspace().unwrap();
        let thread = store.state().workspace(workspace).unwrap().active_thread();
        let revision = store.state().revision();
        let result = store.append_exchange(workspace, thread, revision, USER, ASSISTANT);
        match std::env::var(STAGE).unwrap().as_str() {
            "busy" => assert!(matches!(result, Err(WorkspaceStoreError::Busy))),
            "commit" => assert_eq!(result.unwrap(), WorkspaceChange::Updated),
            _ => panic!("unexpected child test stage"),
        }
        return;
    }

    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let (workspace, chat) = create_workspace(&mut store, "처음 승인한 업무");
    let approved_revision = store.state().revision();
    let original = fs::read(scratch.path().join(SNAPSHOT_FILE)).unwrap();
    let run_child = |stage| {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST_NAME])
            .env(DIRECTORY, scratch.path())
            .env(STAGE, stage)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn().unwrap();
        let deadline = Instant::now() + Duration::from_secs(20);
        while child.try_wait().unwrap().is_none() {
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("workspace exchange child exceeded its test deadline");
            }
            thread::sleep(Duration::from_millis(10));
        }
        let result = child.wait_with_output().unwrap();
        assert!(result.status.success() && String::from_utf8_lossy(&result.stdout).contains("1 passed"),
            "{}\n{}", String::from_utf8_lossy(&result.stdout), String::from_utf8_lossy(&result.stderr));
    };
    let lock = store.lock_for_write().unwrap();
    run_child("busy");
    assert_eq!(fs::read(scratch.path().join(SNAPSHOT_FILE)).unwrap(), original);
    drop(lock);
    run_child("commit");
    assert!(matches!(store.append_exchange(workspace, chat, approved_revision, "중복 질문", "중복 답변"),
        Err(WorkspaceStoreError::StaleState)));
    assert_eq!(store.state().revision(), approved_revision);
    assert!(store.state().thread(workspace, chat).unwrap().messages().is_empty());
    store.refresh().unwrap();
    assert!(matches!(store.append_exchange(workspace, chat, approved_revision, "중복 질문", "중복 답변"),
        Err(WorkspaceStoreError::StaleState)));
    let reopened = WorkspaceStore::open(scratch.path()).unwrap();
    assert_eq!(reopened.state(), store.state());
    assert_eq!(reopened.state().revision(), approved_revision + 1);
    let messages = reopened.state().thread(workspace, chat).unwrap().messages();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0].text(), USER);
    assert_eq!(messages[1].text(), ASSISTANT);
}
