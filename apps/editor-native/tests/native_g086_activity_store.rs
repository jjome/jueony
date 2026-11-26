#![cfg(windows)]

use std::{fs, fs::OpenOptions, io::Write};

use jueony_editor_native::workspaces::{
    ActivityEditOutcome, ActivityEnd, ActivityRecord, ActivityRunId, ActivityUsage, WorkspaceChange,
    WorkspaceCommand, WorkspaceError, WorkspaceStore, WorkspaceStoreError,
};

#[test]
fn g086_activity_restart_and_single_write() {
    let scratch = tempfile::tempdir().unwrap();
    let snapshot = scratch.path().join("workspaces.json");
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(WorkspaceCommand::CreateWorkspace { name: "Synthetic" }).unwrap()
        else { panic!("workspace") };
    let thread = store.state().workspace(workspace).unwrap().active_thread();
    store.append_exchange(workspace, thread, store.state().revision(), "existing user", "existing assistant").unwrap();
    let original = fs::read(&snapshot).unwrap();
    let legacy: serde_json::Value = serde_json::from_slice(&original).unwrap();
    assert_eq!(legacy["schema"], 1);
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    assert!(store.state().thread(workspace, thread).unwrap().activity().is_empty());

    let cancelled = ActivityRecord {
        run: ActivityRunId::new().unwrap(), limit: 2, calls: Vec::new(),
        end: ActivityEnd::Cancelled, edit: ActivityEditOutcome::NotApplied,
    };
    drop(store.review_activity_record(workspace, thread, cancelled.clone()).unwrap());
    assert_eq!(fs::read(&snapshot).unwrap(), original);
    let review = store.review_activity_record(workspace, thread, cancelled.clone()).unwrap();
    let duplicate = store.review_activity_record(workspace, thread, cancelled.clone()).unwrap();
    assert_eq!(store.append_approved_activity(review.approve()).unwrap(), WorkspaceChange::Updated);
    let saved = fs::read(&snapshot).unwrap();
    assert!(matches!(store.append_approved_activity(duplicate.approve()), Err(WorkspaceStoreError::StaleState)));
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let duplicate = store.review_activity_record(workspace, thread, cancelled.clone()).unwrap();
    assert_eq!(store.append_approved_activity(duplicate.approve()).unwrap(), WorkspaceChange::Unchanged);
    let conflict = ActivityRecord { end: ActivityEnd::Stale, ..cancelled.clone() };
    let review = store.review_activity_record(workspace, thread, conflict).unwrap();
    assert!(matches!(store.append_approved_activity(review.approve()),
        Err(WorkspaceStoreError::Command(WorkspaceError::ActivityConflict))));
    assert_eq!(fs::read(&snapshot).unwrap(), saved);

    let failure = ActivityRecord {
        run: ActivityRunId::new().unwrap(), calls: vec![ActivityUsage::Unconfirmed],
        end: ActivityEnd::RequestFailed, ..cancelled.clone()
    };
    let completed = ActivityRecord {
        run: ActivityRunId::new().unwrap(), calls: vec![ActivityUsage::Missing,
            ActivityUsage::Reported { input_tokens: 3, output_tokens: 2 }],
        end: ActivityEnd::Completed, edit: ActivityEditOutcome::Applied, ..cancelled.clone()
    };
    for record in [&failure, &completed] {
        let review = store.review_activity_record(workspace, thread, record.clone()).unwrap();
        store.append_approved_activity(review.approve()).unwrap();
    }
    let reopened = WorkspaceStore::open(scratch.path()).unwrap();
    let chat = reopened.state().thread(workspace, thread).unwrap();
    assert_eq!(chat.activity(), &[cancelled, failure, completed]);
    assert_eq!(chat.messages().iter().map(|message| message.text()).collect::<Vec<_>>(),
        ["existing user", "existing assistant"]);
    let json: serde_json::Value = serde_json::from_slice(&fs::read(snapshot).unwrap()).unwrap();
    assert_eq!(json["schema"], 2);
    let state = &json["state"]["workspaces"][0]["threads"][0];
    for entry in state["activity"].as_array().unwrap() {
        let keys = entry.as_object().unwrap().keys().map(String::as_str).collect::<Vec<_>>();
        assert_eq!(keys, ["calls", "edit", "end", "limit", "run"]);
        assert!(!entry.to_string().contains("existing"));
    }
}

#[test]
fn g086_activity_rejects_busy_replaced_and_stale_context() {
    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(WorkspaceCommand::CreateWorkspace { name: "Synthetic" }).unwrap()
        else { panic!("workspace") };
    let thread = store.state().workspace(workspace).unwrap().active_thread();
    let record = ActivityRecord { run: ActivityRunId::new().unwrap(), limit: 3, calls: Vec::new(),
        end: ActivityEnd::Cancelled, edit: ActivityEditOutcome::NotApplied };
    let snapshot = scratch.path().join("workspaces.json");
    let original = fs::read(&snapshot).unwrap();
    let lock = OpenOptions::new().read(true).write(true).open(scratch.path().join("workspaces.lock")).unwrap();
    lock.try_lock().unwrap();
    let review = store.review_activity_record(workspace, thread, record.clone()).unwrap();
    assert!(matches!(store.append_approved_activity(review.approve()), Err(WorkspaceStoreError::Busy)));
    assert_eq!(fs::read(&snapshot).unwrap(), original);
    drop(lock);

    let review = store.review_activity_record(workspace, thread, record.clone()).unwrap();
    let other_review = WorkspaceStore::open(scratch.path()).unwrap()
        .review_activity_record(workspace, thread, record.clone()).unwrap();
    let replacement = original.clone();
    let mut staged = tempfile::NamedTempFile::new_in(scratch.path()).unwrap();
    staged.write_all(&replacement).unwrap();
    staged.persist(&snapshot).unwrap();
    assert!(matches!(store.append_approved_activity(review.approve()), Err(WorkspaceStoreError::StaleState)));
    store.refresh().unwrap();
    assert!(matches!(store.append_approved_activity(other_review.approve()), Err(WorkspaceStoreError::StaleState)));
    assert_eq!(fs::read(&snapshot).unwrap(), replacement);

    let captured_at_run = store.capture_activity_scope(workspace, thread).unwrap();
    let review = store.review_activity_record(workspace, thread, record.clone()).unwrap();
    let WorkspaceChange::WorkspaceCreated(other) = store.apply(WorkspaceCommand::CreateWorkspace { name: "Other" }).unwrap()
        else { panic!("workspace") };
    store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
    assert!(matches!(store.review_activity_record(workspace, thread, record.clone()),
        Err(WorkspaceStoreError::Command(WorkspaceError::InactiveChat))));
    store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
    assert!(matches!(captured_at_run.review(&store, record), Err(WorkspaceStoreError::StaleState)));
    let after_switch = fs::read(&snapshot).unwrap();
    assert!(matches!(store.append_approved_activity(review.approve()), Err(WorkspaceStoreError::StaleState)));
    assert_eq!(fs::read(&snapshot).unwrap(), after_switch);
}
