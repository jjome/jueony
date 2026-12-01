//! R06 and G006 acceptance: workspace and chat separation, recovery, damaged
//! state and lifetime across a new process, through the public store port.

use std::process::Command;

use super::*;
use crate::workspaces::{MessageRole, Workspace};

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

fn run_child(test: &str, variable: &str, profile: &Path) {
    let result = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("workspaces::store::state_tests::{test}"), "--nocapture"])
        .env(variable, profile).output().unwrap();
    assert!(result.status.success() && String::from_utf8_lossy(&result.stdout).contains("1 passed"),
        "{} {}", String::from_utf8_lossy(&result.stdout), String::from_utf8_lossy(&result.stderr));
}

fn texts(workspace: &Workspace, index: usize) -> Vec<String> {
    workspace.threads()[index].messages().iter().map(|message| message.text().to_owned()).collect()
}

const R06_CHILD: &str = "JUEONY_R06_SECOND_PROCESS";

/// R06: another process writing one workspace through its own handle
/// publishes only that change. The other workspace's name, chats and
/// messages stay as they were, a handle opened before the write is refused
/// with its cache kept until it reads again, and chats are reached only
/// through their own workspace.
#[test]
fn r06_another_process_updates_one_workspace_without_overwriting_the_others() {
    if let Some(profile) = std::env::var_os(R06_CHILD) {
        let mut store = WorkspaceStore::open(Path::new(&profile)).unwrap();
        let (first, thread) = {
            let [first, _] = store.state().workspaces() else { panic!("two workspaces expected") };
            (first.id(), first.active_thread())
        };
        store.apply(WorkspaceCommand::RenameWorkspace { workspace: first, name: "다른 프로세스" }).unwrap();
        store.apply(WorkspaceCommand::AppendMessage {
            workspace: first, thread, role: MessageRole::User, text: "다른 프로세스의 질문",
        }).unwrap();
        return;
    }

    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path();
    let mut store = WorkspaceStore::open(profile).unwrap();
    let first = create_workspace(&mut store, "첫 업무");
    let second = create_workspace(&mut store, "둘째 업무");
    let extra = create_thread(&mut store, second, "둘째 업무 검토");
    store.apply(WorkspaceCommand::AppendMessage {
        workspace: second, thread: extra, role: MessageRole::Assistant, text: "둘째 업무의 답변",
    }).unwrap();
    let before = store.state().clone();
    let mut stale = WorkspaceStore::open(profile).unwrap();
    assert_eq!(stale.state(), &before);

    run_child("r06_another_process_updates_one_workspace_without_overwriting_the_others", R06_CHILD, profile);

    let after = WorkspaceStore::open(profile).unwrap();
    assert_eq!(after.state().revision(), before.revision() + 2);
    assert_eq!(after.state().workspace(second), before.workspace(second), "the other workspace is untouched");
    let renamed = after.state().workspace(first).unwrap();
    assert_eq!(renamed.name(), "다른 프로세스");
    assert_eq!(texts(renamed, 0), ["다른 프로세스의 질문"]);
    assert_eq!(renamed.threads().len(), before.workspace(first).unwrap().threads().len());

    assert!(matches!(stale.apply(WorkspaceCommand::RenameWorkspace { workspace: second, name: "오래된 쓰기" }),
        Err(WorkspaceStoreError::StaleState)));
    assert_eq!(stale.state(), &before, "a refused writer keeps its cache");
    stale.refresh().unwrap();
    assert_eq!(stale.state(), after.state());
    for command in [
        WorkspaceCommand::SwitchThread { workspace: first, thread: extra },
        WorkspaceCommand::AppendMessage { workspace: first, thread: extra, role: MessageRole::User, text: "격리" },
    ] {
        assert!(matches!(stale.apply(command), Err(WorkspaceStoreError::Command(WorkspaceError::ThreadNotInWorkspace))));
    }
    assert_eq!(WorkspaceStore::open(profile).unwrap().state(), after.state());
}

/// R06: a damaged or newer workspace file is refused for reading and writing
/// without resetting the cached state or rewriting the file, and a temporary
/// file left by an interrupted save is ignored. Once the file is good again
/// the same handle reads it and writes, and the change reopens.
#[test]
fn r06_damaged_snapshot_is_refused_and_the_store_recovers_once_the_file_is_restored() {
    let trial = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(trial.path()).unwrap();
    let workspace = create_workspace(&mut store, "복구 업무");
    let path = trial.path().join(SNAPSHOT_FILE);
    let good = fs::read(&path).unwrap();
    let expected = store.state().clone();

    let mut interrupted = NamedTempFile::new_in(trial.path()).unwrap();
    interrupted.write_all(b"{\"schema\":").unwrap();
    let interrupted = interrupted.into_temp_path().keep().unwrap();
    assert_eq!(WorkspaceStore::open(trial.path()).unwrap().state(), &expected);

    for damaged in [b"{\"schema\":".as_slice(), br#"{"schema":99,"state":{}}"#.as_slice()] {
        fs::write(&path, damaged).unwrap();
        assert!(WorkspaceStore::open(trial.path()).is_err());
        assert!(store.refresh().is_err());
        assert!(store.apply(WorkspaceCommand::RenameWorkspace { workspace, name: "쓰지 않음" }).is_err());
        assert_eq!(store.state(), &expected);
        assert_eq!(fs::read(&path).unwrap(), damaged);
    }

    fs::write(&path, &good).unwrap();
    store.refresh().unwrap();
    assert_eq!(store.state(), &expected);
    assert_eq!(store.apply(WorkspaceCommand::RenameWorkspace { workspace, name: "복구 뒤 이름" }).unwrap(),
        WorkspaceChange::Updated);
    assert_eq!(WorkspaceStore::open(trial.path()).unwrap().state().workspace(workspace).unwrap().name(), "복구 뒤 이름");
    assert_eq!(fs::read(&interrupted).unwrap(), b"{\"schema\":");
}

const G006_CHILD: &str = "JUEONY_G006_SECOND_PROCESS";

/// G006: each workspace creates, switches and renames its own chats. An
/// inactive chat's new name, each chat's messages and the active chats
/// reopen in a new process, which only reads, and no command reaches a chat
/// through another workspace.
#[test]
fn g006_chats_are_kept_per_workspace_and_reopen_in_a_new_process() {
    if let Some(profile) = std::env::var_os(G006_CHILD) {
        let store = WorkspaceStore::open(Path::new(&profile)).unwrap();
        let [first, second] = store.state().workspaces() else { panic!("two workspaces expected") };
        let titles = |workspace: &Workspace| {
            workspace.threads().iter().map(|thread| thread.title().to_owned()).collect::<Vec<_>>()
        };
        assert_eq!(titles(first), ["첫 채팅", "이름 바꾼 채팅"]);
        assert_eq!(titles(second), ["첫 채팅"]);
        assert_eq!(texts(first, 0), ["첫 업무 첫 채팅"]);
        assert_eq!(texts(first, 1), ["바꾼 채팅의 기록"]);
        assert_eq!(texts(second, 0), ["둘째 업무 기록"]);
        assert_eq!(first.active_thread(), first.threads()[0].id(), "renaming an inactive chat does not switch to it");
        assert_eq!(store.state().active_workspace(), Some(second.id()));
        return;
    }

    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path();
    let mut store = WorkspaceStore::open(profile).unwrap();
    let first = create_workspace(&mut store, "첫 업무");
    let first_chat = store.state().workspace(first).unwrap().active_thread();
    let other_chat = create_thread(&mut store, first, "새 채팅");
    for (thread, text) in [(first_chat, "첫 업무 첫 채팅"), (other_chat, "바꾼 채팅의 기록")] {
        store.apply(WorkspaceCommand::AppendMessage { workspace: first, thread, role: MessageRole::User, text }).unwrap();
    }
    store.apply(WorkspaceCommand::SwitchThread { workspace: first, thread: first_chat }).unwrap();
    store.apply(WorkspaceCommand::RenameThread { workspace: first, thread: other_chat, title: "이름 바꾼 채팅" }).unwrap();
    assert_eq!(store.state().workspace(first).unwrap().active_thread(), first_chat);
    let second = create_workspace(&mut store, "둘째 업무");
    let second_chat = store.state().workspace(second).unwrap().active_thread();
    store.apply(WorkspaceCommand::AppendMessage {
        workspace: second, thread: second_chat, role: MessageRole::Assistant, text: "둘째 업무 기록",
    }).unwrap();
    let expected = store.state().clone();
    for command in [
        WorkspaceCommand::SwitchThread { workspace: second, thread: other_chat },
        WorkspaceCommand::RenameThread { workspace: second, thread: other_chat, title: "다른 업무에서" },
        WorkspaceCommand::AppendMessage { workspace: second, thread: other_chat, role: MessageRole::User, text: "격리" },
    ] {
        assert!(matches!(store.apply(command), Err(WorkspaceStoreError::Command(WorkspaceError::ThreadNotInWorkspace))));
    }
    assert_eq!(store.state(), &expected);
    let published = fs::read(profile.join(SNAPSHOT_FILE)).unwrap();

    run_child("g006_chats_are_kept_per_workspace_and_reopen_in_a_new_process", G006_CHILD, profile);
    assert_eq!(fs::read(profile.join(SNAPSHOT_FILE)).unwrap(), published, "reopening only reads");
}

/// G006: renaming a chat from a handle that missed another window's message
/// is refused and keeps that message; after reading again the rename lands
/// and both survive a reopen.
#[test]
fn g006_a_stale_chat_rename_is_refused_and_lands_after_refresh_without_losing_messages() {
    let trial = tempfile::tempdir().unwrap();
    let mut window = WorkspaceStore::open(trial.path()).unwrap();
    let workspace = create_workspace(&mut window, "채팅 업무");
    let chat = window.state().workspace(workspace).unwrap().active_thread();
    let side = create_thread(&mut window, workspace, "옆 채팅");
    let mut other = WorkspaceStore::open(trial.path()).unwrap();
    other.apply(WorkspaceCommand::AppendMessage {
        workspace, thread: chat, role: MessageRole::User, text: "다른 창의 질문",
    }).unwrap();

    let rename = WorkspaceCommand::RenameThread { workspace, thread: side, title: "늦은 이름" };
    assert!(matches!(window.apply(rename), Err(WorkspaceStoreError::StaleState)));
    assert_eq!(window.state().thread(workspace, side).unwrap().title(), "옆 채팅");
    window.refresh().unwrap();
    assert_eq!(window.apply(rename).unwrap(), WorkspaceChange::Updated);

    let reopened = WorkspaceStore::open(trial.path()).unwrap();
    assert_eq!(reopened.state().thread(workspace, side).unwrap().title(), "늦은 이름");
    assert_eq!(reopened.state().thread(workspace, chat).unwrap().messages()[0].text(), "다른 창의 질문");
}
