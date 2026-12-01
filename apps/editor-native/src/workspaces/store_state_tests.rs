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
