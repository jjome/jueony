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
    let original = store.list(a).unwrap().into_iter().find(|item| item.name() == original.name()).unwrap();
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
    // A definition with an ordinary recording is renamed and keeps the recording under its storage key.
    let bound = store.rename_definition(a, &bound, "새 연결").unwrap();
    assert_eq!(store.load_recording(a, bound.name()).unwrap(), Some(legacy.clone()));
    let original = store.list(a).unwrap().into_iter().find(|item| item.name() == original.name()).unwrap();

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

#[test]
fn r11_identical_v1_recreation_rejects_the_old_definition_selection() {
    let dir = tempfile::tempdir().unwrap();
    let store = MacroStore::open(dir.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = WorkspaceStore::open(dir.path()).unwrap()
        .apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap()
    else { panic!("workspace creation") };
    let selected = store.save(workspace, "정의", "이전", "이후").unwrap();
    let mut recipe = DocumentMacro::default();
    recipe.add_replacement("이전", "이후").unwrap();
    store.save_reviewed_recording(&selected, None, &recipe).unwrap();

    let filename = format!("macro-definitions-{}", workspace.get());
    let definition_path = dir.path().join(format!("{filename}.json"));
    let recording_path = dir.path().join(format!("{filename}.recordings.json"));
    let definition_bytes = std::fs::read(&definition_path).unwrap();
    let recording_bytes = std::fs::read(&recording_path).unwrap();
    assert!(store.remove(workspace, &selected).unwrap());
    let fresh = store.save(workspace, selected.name(), selected.needle_template(), selected.replacement_template()).unwrap();
    assert_eq!(std::fs::read(&definition_path).unwrap(), definition_bytes);
    assert!(fresh != selected);

    assert!(matches!(store.remove(workspace, &selected), Err(MacroStoreError::ChangedDefinition)));
    assert!(matches!(store.rename_definition(workspace, &selected, "오래된 이름"), Err(MacroStoreError::ChangedDefinition)));
    assert!(matches!(store.save_reviewed_recording(&selected, Some(&recipe), &recipe), Err(MacroStoreError::ChangedDefinition)));
    assert!(matches!(store.save_recording_for_reviewed_definition(&selected, &recipe), Err(MacroStoreError::ChangedDefinition)));
    assert!(matches!(store.insert_recording_for_reviewed_definition(&selected, &recipe), Err(MacroStoreError::ChangedDefinition)));

    let reopened = MacroStore::open(dir.path()).unwrap();
    let listed = reopened.list(workspace).unwrap().remove(0);
    assert!(listed == fresh);
    reopened.save_reviewed_recording(&listed, Some(&recipe), &recipe).unwrap();
    assert_eq!(reopened.load_recording(workspace, listed.name()).unwrap(), Some(recipe));
    assert_eq!(std::fs::read(recording_path).unwrap(), recording_bytes);
    MacroStore::preview_definition_export(&definition_path, workspace).unwrap();
}


/// The name predates 380f2b3ed (11-29): ordinary recording names are still reserved, but a
/// final two-line recording no longer blocks a definition rename.
#[test]
fn r11_rename_reserves_two_line_names_and_preserves_snapshots() {
    use jueony_editor_native::macro_store::final_two_line::{
        FinalTwoLineDirection, FinalTwoLineFormat, FinalTwoLineRecording,
    };

    let dir = tempfile::tempdir().unwrap();
    let store = MacroStore::open(dir.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = WorkspaceStore::open(dir.path()).unwrap()
        .apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap()
    else { panic!("workspace creation") };
    store.save(workspace, "기록 연결", "전", "후").unwrap();
    store.save(workspace, "변경 가능", "이전", "이후").unwrap();

    let legacy = FinalTwoLineRecording {
        format: FinalTwoLineFormat::Hwp,
        source: "기존".into(),
        lines: ["첫째".into(), "둘째".into()],
        local_style: "본문".into(),
        english_style: "Body".into(),
        direction: FinalTwoLineDirection::Ltr,
        resolved_format: None,
    };
    let current = FinalTwoLineRecording {
        format: FinalTwoLineFormat::Hwpx,
        resolved_format: Some([7; 32]),
        ..legacy.clone()
    };
    store.save_final_two_line_recording(workspace, "기록 연결", &legacy).unwrap();
    store.save_final_two_line_recording(workspace, "예약 대상", &current).unwrap();

    let mut ordinary = DocumentMacro::default();
    ordinary.add_replacement("old", "new").unwrap();
    store.save_recording(workspace, "일반 기록", &ordinary).unwrap();
    let snapshot = |suffix| {
        std::fs::read(dir.path().join(format!("macro-definitions-{}{}", workspace.get(), suffix))).unwrap()
    };
    let definitions = snapshot(".json");
    let ordinary_bytes = snapshot(".recordings.json");
    let two_line_bytes = snapshot(".final-two-line-recordings.json");

    let rows = store.list(workspace).unwrap();
    let selected = |name| rows.iter().find(|row| row.name() == name).unwrap();
    // An ordinary recording's name stays reserved, and the refusal writes nothing.
    assert!(matches!(
        store.rename_definition(workspace, selected("변경 가능"), "일반 기록"),
        Err(MacroStoreError::RecordingNameReserved)
    ));
    assert_eq!(snapshot(".json"), definitions);
    assert_eq!(snapshot(".recordings.json"), ordinary_bytes);
    assert_eq!(snapshot(".final-two-line-recordings.json"), two_line_bytes);

    // Since 380f2b3ed a final two-line recording is independent of definition names (see
    // `window_form_copy_test`): a definition sharing a two-line name is renamed, onto another
    // two-line name too, and both two-line recordings stay where they are.
    let moved = store.rename_definition(workspace, selected("기록 연결"), "예약 대상").unwrap();
    assert_eq!(moved.name(), "예약 대상");
    assert_eq!(snapshot(".recordings.json"), ordinary_bytes);
    assert_eq!(snapshot(".final-two-line-recordings.json"), two_line_bytes);
    assert_eq!(store.load_final_two_line_recording(workspace, "기록 연결").unwrap(), Some(legacy.clone()));
    assert_eq!(store.load_final_two_line_recording(workspace, "예약 대상").unwrap(), Some(current.clone()));
    let rows = store.list(workspace).unwrap();
    let selected = |name| rows.iter().find(|row| row.name() == name).unwrap();

    let renamed = store.rename_definition(workspace, selected("변경 가능"), "새 이름").unwrap();
    assert_eq!(renamed.name(), "새 이름");
    assert_eq!(renamed.needle_template(), "이전");
    assert_eq!(renamed.replacement_template(), "이후");
    drop(store);

    let reopened = MacroStore::open(dir.path()).unwrap();
    let rows = reopened.list(workspace).unwrap();
    assert!(!rows.iter().any(|row| row.name() == "변경 가능"));
    let persisted = rows.iter().find(|row| row.name() == "새 이름").unwrap();
    assert_eq!(persisted.needle_template(), "이전");
    assert_eq!(persisted.replacement_template(), "이후");
    assert_eq!(snapshot(".recordings.json"), ordinary_bytes);
    assert_eq!(snapshot(".final-two-line-recordings.json"), two_line_bytes);
}
