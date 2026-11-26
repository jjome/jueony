#![cfg(windows)]

use jueony_editor_native::{
    macro_replay::DocumentMacro, macro_store::{MacroStore, MacroStoreError},
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};
use std::os::windows::fs::OpenOptionsExt;

#[test]
fn r11_rename_definition_is_atomic_and_workspace_scoped() {
    let dir = tempfile::tempdir().unwrap();
    let store = MacroStore::open(dir.path()).unwrap();
    let mut workspaces = WorkspaceStore::open(dir.path()).unwrap();
    let mut create = |name| match workspaces.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() {
        WorkspaceChange::WorkspaceCreated(workspace) => workspace,
        _ => panic!("create workspace"),
    };
    let a = create("합성 업무 A");
    let b = create("합성 업무 B");
    let original = store.save(a, "원래 이름", "${term}", "새 값").unwrap();
    let peer = store.save(b, original.name(), "별도", "정의").unwrap();
    store.save(a, "사용 중", "전", "후").unwrap();
    assert!(matches!(store.rename_definition(a, &peer, "다른 이름"), Err(MacroStoreError::WrongWorkspace)));
    assert!(matches!(store.rename_definition(a, &original, "사용 중"), Err(MacroStoreError::NameInUse)));

    let mut legacy = DocumentMacro::default();
    legacy.add_replacement("old", "new").unwrap();
    store.save_recording(a, "이전 기록", &legacy).unwrap();
    store.save_recording(b, original.name(), &legacy).unwrap();
    let record_path = dir.path().join(format!("macro-definitions-{}.recordings.json", a.get()));
    let recording = std::fs::read(&record_path).unwrap();
    assert!(matches!(store.rename_definition(a, &original, "이전 기록"), Err(MacroStoreError::RecordingNameReserved)));
    let bound = store.save(a, "연결", "이전", "새").unwrap();
    store.save_reviewed_recording(&bound, None, &legacy).unwrap();
    let recording_with_bound = std::fs::read(&record_path).unwrap();
    assert_ne!(recording_with_bound, recording);
    assert!(matches!(store.rename_definition(a, &bound, "새 연결"), Err(MacroStoreError::RecordingNameReserved)));

    let definitions = dir.path().join(format!("macro-definitions-{}.json", a.get()));
    let before = std::fs::read(&definitions).unwrap();
    let blocker = std::fs::OpenOptions::new().read(true).share_mode(1).open(&definitions).unwrap();
    assert!(store.rename_definition(a, &original, "새 이름").is_err());
    assert_eq!(std::fs::read(&definitions).unwrap(), before);
    drop(blocker);

    let renamed = store.rename_definition(a, &original, "새 이름").unwrap();
    assert_eq!(renamed.needle_template(), original.needle_template());
    assert_eq!(renamed.replacement_template(), original.replacement_template());
    assert!(matches!(store.rename_definition(a, &original, "다시 변경"), Err(MacroStoreError::ChangedDefinition)));
    assert!(store.list(b).unwrap() == vec![peer]);
    assert_eq!(store.load_recording(b, original.name()).unwrap(), Some(legacy));
    assert_eq!(std::fs::read(record_path).unwrap(), recording_with_bound);
    let after = std::fs::read(&definitions).unwrap();
    store.rename_definition(a, &renamed, renamed.name()).unwrap();
    assert_eq!(std::fs::read(&definitions).unwrap(), after);
}
