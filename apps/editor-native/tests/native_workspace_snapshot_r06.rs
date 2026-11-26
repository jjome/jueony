use std::fs;

use jueony_editor_native::workspaces::{
    MessageRole, WorkspaceChange, WorkspaceCommand, WorkspaceId, WorkspaceStore, WorkspaceStoreError,
};

fn workspace(store: &mut WorkspaceStore, name: &str) -> WorkspaceId {
    let WorkspaceChange::WorkspaceCreated(id) = store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap()
    else { panic!("expected workspace creation") };
    id
}

#[test]
fn native_r06_stale_and_refreshed_writes_preserve_workspace_slices() {
    let profile = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let root_a = files.path().join("a");
    let root_b = files.path().join("b");
    let additional = files.path().join("added");
    for path in [&root_a, &root_b, &additional] {
        fs::create_dir(path).unwrap();
    }
    let original_a = root_a.join("original.txt");
    let original_b = root_b.join("original.txt");
    fs::write(&original_a, b"first workspace").unwrap();
    fs::write(&original_b, b"second workspace").unwrap();

    let mut first = WorkspaceStore::open(profile.path()).unwrap();
    let b = workspace(&mut first, "이웃 업무");
    let thread_b = first.state().workspace(b).unwrap().active_thread();
    let folder_b = first.attach_folder(b, &root_b).unwrap();
    let a = workspace(&mut first, "원래 업무");
    let main_chat = first.state().workspace(a).unwrap().active_thread();
    let WorkspaceChange::ThreadCreated(review) = first.apply(WorkspaceCommand::CreateThread {
        workspace: a, title: "검토",
    }).unwrap() else { panic!("expected chat creation") };
    let folder_a = first.attach_folder(a, &root_a).unwrap();
    let mut second = WorkspaceStore::open(profile.path()).unwrap();
    let decoded_b = second.state().workspace(b).unwrap().clone();
    let snapshot = profile.path().join("workspaces.json");
    let stale_state = second.state().clone();

    first.apply(WorkspaceCommand::AppendMessage {
        workspace: a, thread: review, role: MessageRole::User, text: "현재 채팅",
    }).unwrap();
    let chat_bytes = fs::read(&snapshot).unwrap();
    let rename = WorkspaceCommand::RenameWorkspace { workspace: a, name: "검토 업무" };
    assert!(matches!(second.apply(rename), Err(WorkspaceStoreError::StaleState)));
    assert!(matches!(second.attach_folder(a, &additional), Err(WorkspaceStoreError::StaleState)));
    assert_eq!(second.state(), &stale_state);
    assert_eq!(fs::read(&snapshot).unwrap(), chat_bytes);

    second.refresh().unwrap();
    second.apply(rename).unwrap();
    let renamed_bytes = fs::read(&snapshot).unwrap();
    assert!(matches!(
        first.apply(WorkspaceCommand::RenameWorkspace { workspace: a, name: "오래된 이름" }),
        Err(WorkspaceStoreError::StaleState)
    ));
    assert_eq!(fs::read(&snapshot).unwrap(), renamed_bytes);
    first.refresh().unwrap();
    let added = first.attach_folder(a, &additional).unwrap();
    let final_bytes = fs::read(&snapshot).unwrap();
    assert!(matches!(second.detach_folder(a, folder_a), Err(WorkspaceStoreError::StaleState)));
    assert_eq!(fs::read(&snapshot).unwrap(), final_bytes);
    drop((first, second));

    let reopened = WorkspaceStore::open(profile.path()).unwrap();
    let state = reopened.state();
    let owner = state.workspace(a).unwrap();
    assert_eq!(state.active_workspace(), Some(a));
    assert_eq!(owner.name(), "검토 업무");
    assert_eq!(owner.active_thread(), review);
    let messages = state.thread(a, review).unwrap().messages();
    assert_eq!(messages.len(), 1);
    assert_eq!((messages[0].role(), messages[0].text()), (MessageRole::User, "현재 채팅"));
    assert!(state.thread(a, main_chat).unwrap().messages().is_empty());
    assert!(state.thread(b, review).is_none() && state.thread(a, thread_b).is_none());
    assert!(state.linked_folder(a, folder_b).is_none() && state.linked_folder(b, added).is_none());
    assert_eq!(state.linked_folder(a, folder_a).unwrap().directory(), root_a.canonicalize().unwrap());
    assert_eq!(state.linked_folder(a, added).unwrap().directory(), additional.canonicalize().unwrap());
    assert_eq!(state.workspace(b), Some(&decoded_b));
    assert_eq!(fs::read(original_a).unwrap(), b"first workspace");
    assert_eq!(fs::read(original_b).unwrap(), b"second workspace");
}
