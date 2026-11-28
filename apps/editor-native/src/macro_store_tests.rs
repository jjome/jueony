use super::*;
use std::fs;
use std::process::Command;

use serde_json::{Value, json};
use crate::workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore};

fn new_workspace(directory: &Path, name: &str) -> WorkspaceId {
    let mut store = WorkspaceStore::open(directory).unwrap();
    match store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() {
        WorkspaceChange::WorkspaceCreated(id) => id,
        _ => panic!("expected workspace creation"),
    }
}

#[test]
fn r11_browser_v1_template_is_not_a_native_v1_definition() {
    let scratch = tempfile::tempdir().unwrap();
    let workspace = new_workspace(scratch.path(), "합성 업무");
    let store = MacroStore::open(scratch.path()).unwrap();
    store.save(workspace, "기존", "원문", "유지").unwrap();
    let target = store.workspace_path(workspace, "json").unwrap();
    let original = fs::read(&target).unwrap();
    let source = scratch.path().join("browser-template-v1.json");
    let legacy = serde_json::to_vec(&json!({
        "version": 1,
        "operations": [{"kind":"create_document","paragraphs":["합성 본문"]}],
        "anchors": {},
    })).unwrap();
    fs::write(&source, &legacy).unwrap();
    assert!(matches!(MacroStore::preview_definition_export(&source, workspace),
        Err(MacroStoreError::CorruptSnapshot)));
    assert_eq!(fs::read(source).unwrap(), legacy);
    assert_eq!(fs::read(target).unwrap(), original);
}

#[test]
fn legacy_definition_preview_is_read_only_and_import_is_workspace_scoped() {
    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("macros");
    fs::create_dir(&profile).unwrap();
    let first = new_workspace(scratch.path(), "첫 업무");
    let other = new_workspace(scratch.path(), "둘째 업무");
    let store = MacroStore::open(&profile).unwrap();
    store.save(other, "유지", "기존", "기존 값").unwrap();
    let other_path = store.workspace_path(other, "json").unwrap();
    let other_bytes = fs::read(other_path.clone()).unwrap();
    let workspaces = fs::read(scratch.path().join("workspaces.json")).unwrap();
    let view = crate::view_preferences::ViewPreferencesStore::open(scratch.path()).unwrap();
    view.save(&view.load().unwrap(), crate::view_preferences::ViewPreferences::ActualSize).unwrap();
    let view_path = scratch.path().join("view-preferences.json");
    let view_bytes = fs::read(&view_path).unwrap();
    let source = scratch.path().join("legacy.json");
    let data = json!({"schema":1,"workspace":first,"definitions":[
        {"name":"합성 정의","needle_template":"원문","replacement_template":"수정"}
    ]});
    let bytes = serde_json::to_vec(&data).unwrap();
    fs::write(&source, &bytes).unwrap();
    let selected = MacroStore::preview_definition_export(&source, first).unwrap();
    assert_eq!(selected.names().collect::<Vec<_>>(), ["합성 정의"]);
    let target = store.workspace_path(first, "json").unwrap();
    assert!(!target.exists());
    assert!(!store.workspace_path(first, "lock").unwrap().exists());
    assert!(matches!(store.import_definition_export(&source, other, &selected), Err(MacroStoreError::WrongWorkspace)));
    assert!(matches!(MacroStore::preview_definition_export(&source, other), Err(MacroStoreError::CorruptSnapshot)));
    fs::write(&source, b"{").unwrap();
    assert!(matches!(MacroStore::preview_definition_export(&source, first), Err(MacroStoreError::CorruptSnapshot)));
    let mut positional = data.clone();
    positional["definitions"] = json!([["합성 정의", "원문", "덮어쓸 값"]]);
    let positional = serde_json::to_vec(&positional).unwrap();
    fs::write(&source, &positional).unwrap();
    assert!(matches!(MacroStore::preview_definition_export(&source, first), Err(MacroStoreError::CorruptSnapshot)));
    assert!(matches!(store.import_definition_export(&source, first, &selected), Err(MacroStoreError::CorruptSnapshot)));
    assert!(!target.exists());
    assert!(!store.workspace_path(first, "lock").unwrap().exists());
    assert_eq!(fs::read(&source).unwrap(), positional);
    let mut future = data.clone();
    future["schema"] = json!(99);
    fs::write(&source, serde_json::to_vec(&future).unwrap()).unwrap();
    assert!(matches!(MacroStore::preview_definition_export(&source, first), Err(MacroStoreError::UnsupportedSchema(99))));
    fs::write(&source, [&bytes[..], b"\n"].concat()).unwrap();
    assert!(matches!(store.import_definition_export(&source, first, &selected), Err(MacroStoreError::ChangedSnapshot)));
    assert!(!target.exists());
    fs::write(&source, &bytes).unwrap();
    store.import_definition_export(&source, first, &selected).unwrap();
    assert_eq!(MacroStore::open(&profile).unwrap().list(first).unwrap()[0].replacement_template(), "수정");
    let committed = fs::read(&target).unwrap();
    assert!(matches!(store.import_definition_export(&source, first, &selected), Err(MacroStoreError::ChangedSnapshot)));
    assert_eq!(fs::read(target).unwrap(), committed);
    assert_eq!(fs::read(other_path).unwrap(), other_bytes);
    assert_eq!(fs::read(scratch.path().join("workspaces.json")).unwrap(), workspaces);
    assert_eq!(fs::read(view_path).unwrap(), view_bytes);
    assert_eq!(fs::read(source).unwrap(), bytes);
}

#[test]
fn independent_workspaces_preserve_only_exact_named_definitions() {
    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("macros");
    fs::create_dir(&profile).unwrap();
    let first = new_workspace(scratch.path(), "첫 업무");
    let second = new_workspace(scratch.path(), "둘째 업무");
    let store = MacroStore::open(&profile).unwrap();
    assert!(store.list(first).unwrap().is_empty());
    assert_eq!(fs::read_dir(&profile).unwrap().count(), 0);

    let named = "정기 서식 📝";
    let needle = "${old}";
    let replacement = "  ${new} = $${literal}  ";
    let selected = store.save(first, named, needle, replacement).unwrap();
    let other = store.save(second, named, "고유 찾기", "").unwrap();
    let snapshot = store.workspace_path(first, "json").unwrap();
    let first_bytes = fs::read(&snapshot).unwrap();
    let decoded: Value = serde_json::from_slice(&first_bytes).unwrap();
    assert_eq!(decoded, json!({
        "schema": 1, "workspace": first, "definitions": [{
            "name": named, "needle_template": needle, "replacement_template": replacement,
        }],
    }));
    assert!(store.save(first, named, needle, replacement).unwrap() == selected);
    assert!(matches!(store.save(first, named, "어떤 문구", ""), Err(MacroStoreError::NameInUse)));
    assert_eq!(fs::read(&snapshot).unwrap(), first_bytes);

    let reopened = MacroStore::open(&profile).unwrap();
    let entries = reopened.list(first).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].workspace(), first);
    assert_eq!(entries[0].name(), named);
    assert_eq!(entries[0].needle_template(), needle);
    assert_eq!(entries[0].replacement_template(), replacement);
    assert!(reopened.list(second).unwrap() == vec![other.clone()]);
    assert!(matches!(reopened.remove(second, &selected), Err(MacroStoreError::WrongWorkspace)));
    assert!(reopened.remove(first, &selected).unwrap());
    assert!(!reopened.remove(first, &selected).unwrap());

    let newer = reopened.save(first, named, "다시 저장", "새 값").unwrap();
    assert!(matches!(store.remove(first, &selected), Err(MacroStoreError::ChangedDefinition)));
    assert!(store.list(first).unwrap() == vec![newer]);
    assert!(store.list(second).unwrap() == vec![other]);
}

#[test]
fn invalid_inputs_do_not_create_files_and_definition_counts_are_bounded() {
    let scratch = tempfile::tempdir().unwrap();
    let workspace = new_workspace(scratch.path(), "정의 업무");
    let profile = scratch.path().join("macros");
    fs::create_dir(&profile).unwrap();
    let store = MacroStore::open(&profile).unwrap();
    let zero: WorkspaceId = serde_json::from_str("0").unwrap();
    assert!(matches!(store.list(zero), Err(MacroStoreError::InvalidWorkspace)));
    for invalid in ["", " ", " trailing ", "bad\nname", &"a".repeat(MAX_NAME_BYTES + 1)] {
        assert!(matches!(store.save(workspace, invalid, "x", "y"), Err(MacroStoreError::InvalidName)));
    }
    assert!(matches!(store.save(workspace, "올바른 이름", "${bad name}", ""),
        Err(MacroStoreError::InvalidDefinition(MacroRecipeError::InvalidTemplate))));
    assert_eq!(fs::read_dir(&profile).unwrap().count(), 0);

    let definitions: Vec<_> = (0..MAX_DEFINITIONS).map(|index| Entry {
        name: format!("{index:03}"), needle_template: "찾기".into(), replacement_template: String::new(),
        local_template: None, recording_key: None,
    }).collect();
    let full = serde_json::to_vec(&Snapshot { schema: SCHEMA, workspace, definitions }).unwrap();
    let path = store.workspace_path(workspace, "json").unwrap();
    fs::write(&path, &full).unwrap();
    assert_eq!(store.list(workspace).unwrap().len(), MAX_DEFINITIONS);
    assert!(matches!(store.save(workspace, "초과", "a", "b"), Err(MacroStoreError::TooLarge)));
    assert_eq!(fs::read(&path).unwrap(), full);
    let selected = store.list(workspace).unwrap().remove(0);
    assert!(store.remove(workspace, &selected).unwrap());
    store.save(workspace, "새 정의", "a", "b").unwrap();
    assert_eq!(store.list(workspace).unwrap().len(), MAX_DEFINITIONS);
}

#[test]
fn malformed_foreign_and_future_snapshots_remain_untouched() {
    let scratch = tempfile::tempdir().unwrap();
    let first = new_workspace(scratch.path(), "첫 업무");
    let second = new_workspace(scratch.path(), "둘째 업무");
    let store = MacroStore::open(scratch.path()).unwrap();
    let selected = store.save(first, "정의", "첫 문구", "${new}").unwrap();
    let path = store.workspace_path(first, "json").unwrap();
    let original: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();

    let mut foreign = original.clone();
    foreign["workspace"] = json!(second);
    let mut duplicate = original.clone();
    duplicate["definitions"].as_array_mut().unwrap().push(original["definitions"][0].clone());
    let mut unsafe_field = original.clone();
    unsafe_field["definitions"][0]["variables"] = json!({"new":"synthetic binding"});
    let mut legacy_with_alias = original.clone();
    legacy_with_alias["schema"] = json!(LOCAL_TEMPLATE_SCHEMA);
    legacy_with_alias["definitions"][0]["recording_key"] = json!("기존 이름");
    let mut duplicate_alias = duplicate.clone();
    duplicate_alias["schema"] = json!(RECORDING_ALIAS_SCHEMA);
    duplicate_alias["definitions"][0]["name"] = json!("가");
    duplicate_alias["definitions"][0]["recording_key"] = json!("기존 이름");
    duplicate_alias["definitions"][1]["recording_key"] = json!("기존 이름");
    let mut bad_template = original.clone();
    bad_template["definitions"][0]["needle_template"] = json!("${bad name}");
    let mut missing_workspace = original;
    missing_workspace.as_object_mut().unwrap().remove("workspace");
    let mut bad_inputs = vec![b"[bad JSON".to_vec()];
    bad_inputs.extend([foreign, duplicate, unsafe_field, legacy_with_alias, duplicate_alias, bad_template, missing_workspace].iter().map(|value| {
        serde_json::to_vec(value).unwrap()
    }));
    for bytes in bad_inputs {
        fs::write(&path, &bytes).unwrap();
        assert!(matches!(store.list(first), Err(MacroStoreError::CorruptSnapshot)));
        assert!(matches!(store.save(first, "정의2", "A", "B"), Err(MacroStoreError::CorruptSnapshot)));
        assert!(matches!(store.remove(first, &selected), Err(MacroStoreError::CorruptSnapshot)));
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
    fs::write(&path, br#"{"schema":99,"future":[]}"#).unwrap();
    assert!(matches!(store.list(first), Err(MacroStoreError::UnsupportedSchema(99))));
    let oversized_length = MAX_SNAPSHOT_BYTES as u64 + 1;
    File::create(&path).unwrap().set_len(oversized_length).unwrap();
    assert!(matches!(store.save(first, "확인", "A", "B"), Err(MacroStoreError::TooLarge)));
    assert_eq!(fs::metadata(path).unwrap().len(), oversized_length);
    let other = store.save(second, "다른 업무", "여기", "").unwrap();
    assert!(store.list(second).unwrap() == vec![other]);
}

#[test]
fn failed_windows_replacement_preserves_bytes_and_retry_succeeds() {
    let scratch = tempfile::tempdir().unwrap();
    let workspace = new_workspace(scratch.path(), "임시 업무");
    let profile = scratch.path().join("macros");
    fs::create_dir(&profile).unwrap();
    let store = MacroStore::open(&profile).unwrap();
    let first = store.save(workspace, "첫 정의", "a", "b").unwrap();
    let path = store.workspace_path(workspace, "json").unwrap();
    let previous = fs::read(&path).unwrap();
    let blocker = OpenOptions::new().read(true).share_mode(SHARE_READ | SHARE_WRITE).open(&path).unwrap();
    assert!(matches!(store.save(workspace, "둘째 정의", "c", "d"),
        Err(MacroStoreError::Io(error)) if matches!(error.raw_os_error(), Some(5 | 32))));
    assert!(store.list(workspace).unwrap() == vec![first]);
    assert_eq!(fs::read(&path).unwrap(), previous);
    assert_eq!(fs::read_dir(&profile).unwrap().count(), 2);
    drop(blocker);

    let pinned = snapshot_bytes(&path).unwrap().unwrap();
    store.save(workspace, "둘째 정의", "c", "d").unwrap();
    let latest = fs::read(&path).unwrap();
    assert!(matches!(store.publish(&path, Some(&pinned), workspace, SCHEMA, &[], decode_snapshot), Err(MacroStoreError::ChangedSnapshot)));
    assert_eq!(fs::read(path).unwrap(), latest);
    assert_eq!(store.list(workspace).unwrap().len(), 2);
}

const CHILD_ROOT: &str = "JUEONY_MACRO_TEST_ROOT";
const CHILD_MODE: &str = "JUEONY_MACRO_TEST_MODE";
const PREFIX: &str = "jueony-macro-store-";

#[test]
fn writer_gate_is_per_workspace_across_windows_processes() {
    if let Some(root) = std::env::var_os(CHILD_ROOT) {
        let root = PathBuf::from(root).canonicalize().unwrap();
        assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
        assert!(root.file_name().unwrap().to_str().unwrap().starts_with(PREFIX));
        let workspaces = WorkspaceStore::open(&root).unwrap();
        let workspaces = workspaces.state().workspaces();
        let first = workspaces[0].id();
        let other = workspaces[1].id();
        let store = MacroStore::open(&root).unwrap();
        assert_eq!(store.list(first).unwrap().len(), 1);
        match std::env::var(CHILD_MODE).as_deref() {
            Ok("busy") => {
                assert!(matches!(store.save(first, "같은 업무", "a", "b"), Err(MacroStoreError::Busy)));
                store.save(other, "다른 업무", "c", "d").unwrap();
            }
            Ok("retry") => { store.save(first, "같은 업무", "a", "b").unwrap(); }
            _ => panic!("unknown macro-store child mode"),
        }
        return;
    }

    let scratch = tempfile::Builder::new().prefix(PREFIX).tempdir().unwrap();
    let first = new_workspace(scratch.path(), "첫 업무");
    let second = new_workspace(scratch.path(), "둘째 업무");
    let store = MacroStore::open(scratch.path()).unwrap();
    store.save(first, "기존 정의", "기존", "").unwrap();
    let exclusive = lock_writers(&store.workspace_path(first, "lock").unwrap()).unwrap();
    let run = |mode: &str| {
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "macro_store::tests::writer_gate_is_per_workspace_across_windows_processes"])
            .env(CHILD_ROOT, scratch.path()).env(CHILD_MODE, mode).output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success() && stdout.contains("1 passed"), "{stdout}\n{}", String::from_utf8_lossy(&output.stderr));
    };
    run("busy");
    assert_eq!(store.list(first).unwrap().len(), 1);
    assert_eq!(store.list(second).unwrap().len(), 1);
    drop(exclusive);
    run("retry");
    assert_eq!(store.list(first).unwrap().len(), 2);
    assert_eq!(store.list(second).unwrap().len(), 1);
}

#[test]
#[ignore = "requires permission to create a Windows junction in the temporary fixture"]
fn reparse_directory_snapshot_and_gate_do_not_redirect_reads_or_writes() {
    let scratch = tempfile::tempdir().unwrap();
    let workspace = new_workspace(scratch.path(), "재분석 확인 업무");
    let profile = scratch.path().join("profile");
    let previous = scratch.path().join("previous");
    let outside = scratch.path().join("outside");
    for directory in [&profile, &outside] {
        fs::create_dir(directory).unwrap();
    }
    let marker = outside.join("synthetic.txt");
    fs::write(&marker, b"stay outside").unwrap();
    let store = MacroStore::open(&profile).unwrap();
    let saved = store.save(workspace, "기존 정의", "a", "b").unwrap();
    let path = store.workspace_path(workspace, "json").unwrap();
    let lock = store.workspace_path(workspace, "lock").unwrap();
    let original = fs::read(&path).unwrap();

    fs::rename(&profile, &previous).unwrap();
    junction_to(&profile, &outside);
    assert!(matches!(MacroStore::open(&profile), Err(MacroStoreError::InvalidDirectory)));
    assert!(matches!(store.list(workspace), Err(MacroStoreError::InvalidDirectory)));
    assert!(matches!(store.save(workspace, "잘못된 경로", "c", "d"), Err(MacroStoreError::InvalidDirectory)));
    assert_eq!(fs::read(previous.join(path.file_name().unwrap())).unwrap(), original);
    fs::remove_dir(&profile).unwrap();
    fs::rename(&previous, &profile).unwrap();
    assert!(store.list(workspace).unwrap() == vec![saved]);

    fs::remove_file(&path).unwrap();
    junction_to(&path, &outside);
    assert!(matches!(store.list(workspace), Err(MacroStoreError::InvalidEntry)));
    assert!(matches!(store.save(workspace, "잘못된 파일", "c", "d"), Err(MacroStoreError::InvalidEntry)));
    assert_ne!(fs::symlink_metadata(&path).unwrap().file_attributes() & REPARSE_POINT, 0);
    fs::remove_dir(&path).unwrap();

    fs::remove_file(&lock).unwrap();
    junction_to(&lock, &outside);
    assert!(store.save(workspace, "잠금 연결", "c", "d").is_err());
    assert_ne!(fs::symlink_metadata(&lock).unwrap().file_attributes() & REPARSE_POINT, 0);
    assert!(!path.exists());
    fs::remove_dir(&lock).unwrap();

    // A file symlink may need broader Windows privileges than a directory junction.
    match std::os::windows::fs::symlink_file(&marker, &path) {
        Ok(()) => {
            assert!(matches!(store.list(workspace), Err(MacroStoreError::InvalidEntry)));
            assert!(matches!(store.save(workspace, "연결 파일", "c", "d"), Err(MacroStoreError::InvalidEntry)));
            fs::remove_file(&path).unwrap();
        }
        Err(error) if matches!(error.raw_os_error(), Some(5 | 1314)) => {
            eprintln!("Windows file symlink permission unavailable; actual junction fixtures passed");
        }
        Err(error) => panic!("failed to set up file symlink fixture: {error}"),
    }
    assert_eq!(fs::read(&marker).unwrap(), b"stay outside");
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 1);
}

fn junction_to(junction: &Path, target: &Path) {
    let output = Command::new("cmd.exe").args(["/d", "/c", "mklink", "/J"])
        .arg(junction).arg(target).output().unwrap();
    assert!(output.status.success(), "junction creation: {}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn nr23_recording_reopen_replays_variable_combinations_and_preserves_invalid_snapshots() {
    use std::collections::BTreeMap;
    use crate::macro_replay::{ReplayError, VariableType};
    use crate::{DocumentFormat, Paragraph, ReplaceText, TextRange, open};

    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("macros");
    fs::create_dir(&profile).unwrap();
    let workspace = new_workspace(scratch.path(), "기록 업무");
    let store = MacroStore::open(&profile).unwrap();
    let name = "업무 기록";
    let mut editor = open();
    let version = editor.create_document().unwrap();
    let source = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let mut recording = DocumentMacro::default();
    recording.record_replace(&mut editor, ReplaceText {
        version,
        range: TextRange { paragraph, bytes: 0..0 },
        replacement: "PLACEHOLDER",
    }).unwrap();
    recording.declare_variable("title", VariableType::Text).unwrap();
    recording.declare_variable("count", VariableType::Integer).unwrap();
    recording.declare_variable("ready", VariableType::Boolean).unwrap();
    recording.add_replacement("PLACEHOLDER", "${title} / ${count} / ${ready}").unwrap();

    store.save_recording(workspace, name, &recording).unwrap();
    let snapshot = store.workspace_path(workspace, "recordings.json").unwrap();
    let baseline = fs::read(&snapshot).unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&baseline).unwrap()["schema"], 1);
    let reopened = MacroStore::open(&profile).unwrap();
    let loaded = reopened.load_recording(workspace, name).unwrap().unwrap();
    assert_eq!(loaded, recording);
    reopened.save_recording(workspace, name, &loaded).unwrap();
    assert_eq!(fs::read(&snapshot).unwrap(), baseline);

    let values = |title: &str, count: &str, ready: &str| BTreeMap::from([
        ("title".into(), title.into()),
        ("count".into(), count.into()),
        ("ready".into(), ready.into()),
    ]);
    for (title, count, ready) in [("정기 📝", "0", "false"), ("${literal}", "-9", "true")] {
        let bytes = loaded.replay(&source, DocumentFormat::Hwp, &values(title, count, ready)).unwrap();
        let mut output = open();
        let version = output.open_document(&bytes).unwrap();
        assert_eq!(output.paragraph(version, paragraph).unwrap(), format!("{title} / {count} / {ready}"));
    }
    for (name, inputs) in [
        ("title", values("잘못\n된 값", "1", "true")),
        ("count", values("제목", "9223372036854775808", "true")),
        ("ready", values("제목", "1", "True")),
    ] {
        assert_eq!(loaded.replay(&source, DocumentFormat::Hwp, &inputs), Err(ReplayError::InvalidVariable(name.into())));
    }

    let lock_path = store.workspace_path(workspace, "recordings.lock").unwrap();
    let lock = lock_writers(&lock_path).unwrap();
    assert!(matches!(reopened.save_recording(workspace, "새 이름", &loaded), Err(MacroStoreError::Busy)));
    assert_eq!(fs::read(&snapshot).unwrap(), baseline);
    drop(lock);

    let blocker = OpenOptions::new().read(true).share_mode(SHARE_READ | SHARE_WRITE)
        .open(&snapshot).unwrap();
    assert!(matches!(reopened.save_recording(workspace, "새 이름", &loaded),
        Err(MacroStoreError::Io(error)) if matches!(error.raw_os_error(), Some(5 | 32))));
    assert_eq!(fs::read(&snapshot).unwrap(), baseline);
    assert_eq!(fs::read_dir(&profile).unwrap().count(), 2);
    drop(blocker);
    reopened.save_recording(workspace, "새 이름", &loaded).unwrap();

    let future_schema = LATEST_RECORDING_SCHEMA + 1;
    let future_snapshot = format!(r#"{{"schema":{future_schema}}}"#);
    for (invalid, future) in [(b"{".as_slice(), false), (future_snapshot.as_bytes(), true)] {
        fs::write(&snapshot, invalid).unwrap();
        for result in [
            reopened.load_recording(workspace, name).map(|_| ()),
            reopened.save_recording(workspace, "다른 이름", &loaded),
        ] {
            if future {
                assert!(matches!(result, Err(MacroStoreError::UnsupportedSchema(schema)) if schema == future_schema));
            } else {
                assert!(matches!(result, Err(MacroStoreError::CorruptSnapshot)));
            }
        }
        assert_eq!(fs::read(&snapshot).unwrap(), invalid);
    }
}

#[test]
fn nr23_section_recording_upgrades_only_the_recording_schema() {
    use crate::macro_replay::SectionPageSetupProposal;
    use crate::{DocumentFormat, PageLength, open};

    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("macros");
    fs::create_dir(&profile).unwrap();
    let workspace = new_workspace(scratch.path(), "구역 기록 업무");
    let store = MacroStore::open(&profile).unwrap();
    store.save(workspace, "기존 정의", "a", "b").unwrap();
    let definitions = store.workspace_path(workspace, "json").unwrap();
    let definition_bytes = fs::read(&definitions).unwrap();
    let old = DocumentMacro::default();
    store.save_recording(workspace, "이전 기록", &old).unwrap();
    let path = store.workspace_path(workspace, "recordings.json").unwrap();
    let schema = |bytes: &[u8]| serde_json::from_slice::<Value>(bytes).unwrap()["schema"].as_u64().unwrap();
    assert_eq!(schema(&fs::read(&path).unwrap()), 1);

    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let source = editor.encode_document(blank, DocumentFormat::Hwp).unwrap();
    let mut after = editor.section_page_setup(blank, 0).unwrap();
    after.margins.right = PageLength(after.margins.right.0 + 700);
    let mut recording = DocumentMacro::default();
    let approved = SectionPageSetupProposal::preview(&editor, blank, 0, after).unwrap().approve();
    recording.record_section_page_setup(&mut editor, blank, approved).unwrap();
    store.save_recording(workspace, "구역 기록", &recording).unwrap();

    let upgraded = fs::read(&path).unwrap();
    assert_eq!(schema(&upgraded), 2);
    assert_eq!(fs::read(definitions).unwrap(), definition_bytes);
    let reopened = MacroStore::open(&profile).unwrap();
    assert_eq!(reopened.load_recording(workspace, "이전 기록").unwrap(), Some(old));
    let loaded = reopened.load_recording(workspace, "구역 기록").unwrap().unwrap();
    assert_eq!(loaded, recording);
    let output = loaded.replay(&source, DocumentFormat::Hwp, &Default::default()).unwrap();
    let replayed = editor.open_document(&output).unwrap();
    assert_eq!(editor.section_page_setup(replayed, 0).unwrap(), after);

    let mut malformed: Value = serde_json::from_slice(&upgraded).unwrap();
    malformed["schema"] = json!(1);
    let malformed = serde_json::to_vec(&malformed).unwrap();
    fs::write(&path, &malformed).unwrap();
    assert!(matches!(reopened.load_recording(workspace, "구역 기록"), Err(MacroStoreError::CorruptSnapshot)));
    assert!(matches!(reopened.save_recording(workspace, "구역 기록", &loaded), Err(MacroStoreError::CorruptSnapshot)));
    assert_eq!(fs::read(path).unwrap(), malformed);
}

#[test]
fn nr23_cell_recording_replays_reviewed_copies_and_preserves_old_schemas() {
    use crate::business_form::BusinessForm;
    use crate::macro_replay::{CellParagraphProposal, ReplayError, SectionPageSetupProposal};
    use crate::{CellParagraph, DocumentError, DocumentFormat, PageLength, Paragraph, TextPosition, open};

    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let scratch = tempfile::tempdir().unwrap();
        let workspace = new_workspace(scratch.path(), "표 기록");
        let profile = scratch.path().join("macros");
        fs::create_dir(&profile).unwrap();
        let store = MacroStore::open(&profile).unwrap();
        let snapshot = store.workspace_path(workspace, "recordings.json").unwrap();
        let mut body = DocumentMacro::default();
        body.add_replacement("a", "b").unwrap();
        store.save_recording(workspace, "본문", &body).unwrap();

        let anchor = Paragraph { section: 0, index: 0 };
        let mut original = open();
        let blank = original.create_document().unwrap();
        let table = original.insert_table(blank, TextPosition { paragraph: anchor, byte: 0 }, 2, 2).unwrap();
        let source = scratch.path().join(format!("source.{ext}"));
        original.save_new_file(table, source.clone()).unwrap();
        let bytes = fs::read(&source).unwrap();
        let mut editor = open();
        let version = editor.open_document(&bytes).unwrap();
        let target = CellParagraph { table: editor.tables(version, anchor).unwrap()[0], row: 1, column: 1, paragraph: 0 };

        let mut section = DocumentMacro::default();
        let mut section_editor = open();
        let section_version = section_editor.create_document().unwrap();
        let mut setup = section_editor.section_page_setup(section_version, 0).unwrap();
        setup.margins.left = PageLength(setup.margins.left.0 + 700);
        let approved = SectionPageSetupProposal::preview(&section_editor, section_version, 0, setup).unwrap().approve();
        section.record_section_page_setup(&mut section_editor, section_version, approved).unwrap();
        store.save_recording(workspace, "구역", &section).unwrap();

        let text = "검토된 셀 📝";
        let preview = || CellParagraphProposal::preview(&editor, version, target, text).unwrap();
        assert_eq!(preview().review().after, text);
        let approved = preview().approve();
        let stale = preview().approve();
        let foreign = preview().approve();
        let mut record = DocumentMacro::default();
        let mut other = open();
        let other_version = other.open_document(&bytes).unwrap();
        assert_ne!(other_version.document, version.document);
        assert_eq!(other_version.revision, version.revision);
        assert_eq!(record.record_cell_paragraph(&mut other, other_version, foreign),
            Err(ReplayError::Recipe(MacroRecipeError::StaleDocument)));
        let edited = record.record_cell_paragraph(&mut editor, version, approved).unwrap();
        assert_eq!(edited.revision, version.revision + 1);
        assert_eq!(record.record_cell_paragraph(&mut editor, edited, stale),
            Err(ReplayError::Recipe(MacroRecipeError::StaleRevision)));
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.cell_paragraph(undone, target).unwrap(), "");
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.cell_paragraph(redone, target).unwrap(), text);
        let wrong_context = editor.encode_document(redone, format).unwrap();

        store.save_recording(workspace, "표", &record).unwrap();
        let upgraded = fs::read(&snapshot).unwrap();
        let mut wire: Value = serde_json::from_slice(&upgraded).unwrap();
        assert_eq!(wire["schema"], 4);
        let reopened = MacroStore::open(&profile).unwrap();
        assert_eq!(reopened.load_recording(workspace, "본문").unwrap(), Some(body));
        assert_eq!(reopened.load_recording(workspace, "구역").unwrap(), Some(section));
        let loaded = reopened.load_recording(workspace, "표").unwrap().unwrap();
        assert_eq!(loaded, record);
        let empty = Default::default();
        assert_eq!(loaded.replay(&wrong_context, format, &empty), Err(ReplayError::ChangedCellText));
        let mut different = open();
        let blank = different.create_document().unwrap();
        let narrow = different.insert_table_with_width(
            blank, TextPosition { paragraph: anchor, byte: 0 }, 2, 2, PageLength(21_501),
        ).unwrap();
        let wrong_path = scratch.path().join(format!("different.{ext}"));
        different.save_new_file(narrow.version, wrong_path.clone()).unwrap();
        let wrong_geometry = fs::read(&wrong_path).unwrap();
        assert_eq!(loaded.replay(&wrong_geometry, format, &empty), Err(ReplayError::ChangedCellGeometry));
        assert_eq!(fs::read(&wrong_path).unwrap(), wrong_geometry);
        assert_eq!(fs::read(&snapshot).unwrap(), upgraded);
        let (mut staged, applied) = loaded.stage(&bytes, &empty).unwrap();
        let undone = staged.undo(applied).unwrap();
        assert_eq!(staged.cell_paragraph(undone, target).unwrap(), "");
        assert_eq!(staged.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = staged.redo(undone).unwrap();
        assert_eq!(staged.cell_paragraph(redone, target).unwrap(), text);

        let review = BusinessForm::new(bytes.clone(), loaded).preview(&empty).unwrap();
        let output = scratch.path().join(format!("output.{ext}"));
        assert_eq!(review.approve().save_new_file(output.clone()).unwrap().format, format);
        let reopened_output = other.open_file(output).unwrap();
        assert_eq!(other.cell_paragraph(reopened_output, target).unwrap(), text);
        assert_eq!(fs::read(source).unwrap(), bytes);

        wire["schema"] = json!(3);
        let invalid = serde_json::to_vec(&wire).unwrap();
        fs::write(&snapshot, &invalid).unwrap();
        assert!(matches!(reopened.save_recording(workspace, "표", &record), Err(MacroStoreError::CorruptSnapshot)));
        assert_eq!(fs::read(&snapshot).unwrap(), invalid);

        let commands = wire["definitions"].as_array_mut().unwrap().iter_mut()
            .find(|entry| entry["name"] == "표").unwrap()["recipe"]["commands"].as_array_mut().unwrap();
        commands[0].as_object_mut().unwrap().remove("geometry").unwrap();
        let legacy_bytes = serde_json::to_vec(&wire).unwrap();
        fs::write(&snapshot, &legacy_bytes).unwrap();
        let legacy = reopened.load_recording(workspace, "표").unwrap().unwrap();
        assert_eq!(legacy.replay(&wrong_geometry, format, &empty), Err(ReplayError::MissingCellGeometry));
        assert_eq!(fs::read(snapshot).unwrap(), legacy_bytes);
        assert_eq!(fs::read(wrong_path).unwrap(), wrong_geometry);
    }
}

#[test]
fn r11_legacy_v1_reopens_through_macro_and_form_ports_in_both_formats() {
    use std::collections::BTreeMap;
    use crate::{DocumentFormat, Paragraph, ReplaceText, TextRange};
    use crate::business_form::BusinessForm;
    use crate::macro_replay::ReplayError;

    let scratch = tempfile::tempdir().unwrap();
    let workspace = new_workspace(scratch.path(), "합성 v1");
    let other = new_workspace(scratch.path(), "별도 업무");
    let store = MacroStore::open(scratch.path()).unwrap();
    let export = scratch.path().join("macro-v1.json");
    let bytes = serde_json::to_vec(&json!({"schema":1,"workspace":workspace,"definitions":[
        {"name":"v1","needle_template":"${target}","replacement_template":"${value}"}
    ]})).unwrap();
    fs::write(&export, &bytes).unwrap();
    let approved = MacroStore::preview_definition_export(&export, workspace).unwrap();
    store.import_definition_export(&export, workspace, &approved).unwrap();
    assert!(store.list(other).unwrap().is_empty());
    let definitions = store.list(workspace).unwrap();
    let definition = &definitions[0];
    let replace = BodyReplacementRecipe::new(definition.needle_template(), definition.replacement_template()).unwrap();

    let first = json!({
        "kind":"replace","section":0,"paragraph":0,"start":0,"end":2,
        "paragraph_before":"AA BB AA","replacement":"picked"
    });
    let recordings = json!({"schema":1,"workspace":workspace,"definitions":[
        {"name":"a-selection","recipe":{"variables":{},"commands":[first.clone()]}},
        {"name":"b-failing","recipe":{"variables":{},"commands":[first,
            {"kind":"replace","section":0,"paragraph":0,"start":0,"end":2,
             "paragraph_before":"stale","replacement":"unexpected"}
        ]}},
        {"name":"c-form","recipe":{"variables":{"target":"text","value":"text"},"commands":[
            {"kind":"replace_all","needle":"${target}","replacement":"${value}"}
        ]}}
    ]});
    let recording_path = store.workspace_path(workspace, "recordings.json").unwrap();
    let recording_bytes = serde_json::to_vec(&recordings).unwrap();
    fs::write(&recording_path, &recording_bytes).unwrap();
    assert!(store.load_recording(other, "a-selection").unwrap().is_none());
    let selection = store.load_recording(workspace, "a-selection").unwrap().unwrap();
    let failing = store.load_recording(workspace, "b-failing").unwrap().unwrap();
    let form_recipe = store.load_recording(workspace, "c-form").unwrap().unwrap();

    let paragraph = Paragraph { section: 0, index: 0 };
    let initial = "AA BB AA";
    let values = |target: &str, value: &str| BTreeMap::from([
        ("target".into(), target.into()), ("value".into(), value.into()),
    ]);
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let mut editor = crate::open();
        let blank = editor.create_document().unwrap();
        let seeded = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: initial,
        }).unwrap();
        let source = scratch.path().join(format!("source.{ext}"));
        editor.save_new_file(seeded, source.clone()).unwrap();
        let original = fs::read(&source).unwrap();
        let current = editor.open_file(source.clone()).unwrap();

        for (target, matches) in [("missing", 0), ("BB", 1), ("AA", 2)] {
            let proposal = replace.preview(&editor, current, &values(target, "new")).unwrap();
            assert_eq!(proposal.review().matches, matches);
        }
        let stale = replace.preview(&editor, current, &values("BB", "stale")).unwrap().approve();
        let proposal = replace.preview(&editor, current, &values("AA", "new")).unwrap();
        let edited = proposal.approve().apply(&mut editor, current).unwrap().version;
        assert_eq!(edited.revision, current.revision + 1);
        assert_eq!(editor.paragraph(edited, paragraph), Ok("new BB new"));
        assert!(stale.apply(&mut editor, edited).is_err());
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.paragraph(undone, paragraph), Ok(initial));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.paragraph(redone, paragraph), Ok("new BB new"));

        let current = editor.open_document(&original).unwrap();
        let wrong = TextRange { paragraph, bytes: 6..8 };
        assert!(matches!(selection.preview_recorded_body(&editor, current, wrong), Err(ReplayError::ChangedText)));
        let exact = TextRange { paragraph, bytes: 0..2 };
        let approved = selection.preview_recorded_body(&editor, current, exact).unwrap()
            .approve();
        let selected = DocumentMacro::default().record_approved_body(&mut editor, current, approved).unwrap();
        assert_eq!(editor.paragraph(selected, paragraph), Ok("picked BB AA"));
        let restored = editor.undo(selected).unwrap();
        assert_eq!(editor.paragraph(restored, paragraph), Ok(initial));
        let invalid = BusinessForm::open_template(source.clone(), failing.clone()).unwrap();
        assert!(matches!(invalid.preview(&BTreeMap::new()), Err(ReplayError::ChangedText)));
        let form = BusinessForm::open_template(source.clone(), form_recipe.clone()).unwrap();
        assert!(matches!(form.preview(&values("missing", "new")), Err(ReplayError::MissingMatch)));
        assert!(matches!(form.preview(&BTreeMap::new()), Err(ReplayError::InvalidVariable(_))));
        let output = scratch.path().join(format!("approved.{ext}"));
        let cancelled = form.preview(&values("BB", "cancelled")).unwrap();
        drop(cancelled);
        assert!(!output.exists());
        let review = form.preview(&values("BB", "new")).unwrap();
        assert_eq!(review.paragraph(paragraph), Ok("AA new AA"));
        assert_eq!(review.approve().save_new_file(output.clone()).unwrap().format, format);
        let reopened = editor.open_file(output).unwrap();
        assert_eq!(editor.paragraph(reopened, paragraph), Ok("AA new AA"));
        let bound = editor.open_file(source.clone()).unwrap();
        let pending = replace.preview(&editor, bound, &values("AA", "new")).unwrap().approve();
        let before_change = editor.encode_document(bound, format).unwrap();
        let changed = b"concurrent external writer";
        fs::write(&source, changed).unwrap();
        assert_eq!(pending.apply(&mut editor, bound), Err(crate::macro_recipe::MacroRecipeError::ChangedSource));
        assert!(editor.encode_document(bound, format).unwrap() == before_change);
        assert_eq!(editor.undo(bound), Err(crate::DocumentError::HistoryUnavailable));
        assert_eq!(fs::read(&source).unwrap(), changed);
        fs::write(&source, &original).unwrap();
        assert_eq!(fs::read(source).unwrap(), original);
        assert_eq!(fs::read(&recording_path).unwrap(), recording_bytes);
        assert_eq!(fs::read(&export).unwrap(), bytes);
    }

    // An unknown command and a known post-v1 command are both rejected in v1.
    for kind in ["unknown_command", "set_section_background"] {
        let mut invalid = recordings.clone();
        invalid["definitions"][0]["recipe"]["commands"][0] =
            json!({"kind":kind,"section":0,"before":null,"after":[1,2,3]});
        let invalid_bytes = serde_json::to_vec(&invalid).unwrap();
        fs::write(&recording_path, &invalid_bytes).unwrap();
        assert!(matches!(store.load_recording(workspace, "a-selection"), Err(MacroStoreError::CorruptSnapshot)));
        assert_eq!(fs::read(&recording_path).unwrap(), invalid_bytes);
    }
}

#[test]
fn n038_table_row_break_records_and_replays_atomically_in_both_formats() {
    use crate::{CellParagraph, DocumentFormat, Paragraph, TablePageBreak, TextPosition};
    use crate::macro_replay::{TableRowBreakProposal, ReplayError};
    use std::{collections::BTreeMap, fs::OpenOptions, os::windows::fs::OpenOptionsExt};

    let scratch = tempfile::tempdir().unwrap();
    let store = MacroStore::open(scratch.path()).unwrap();
    let workspace = new_workspace(scratch.path(), "합성 셀");
    let other = new_workspace(scratch.path(), "별도 업무");
    let mut legacy = DocumentMacro::default();
    legacy.add_replacement("old", "new").unwrap();
    store.save_recording(workspace, "legacy", &legacy).unwrap();
    store.save_recording(other, "legacy", &legacy).unwrap();
    let path = store.workspace_path(workspace, "recordings.json").unwrap();
    let separate = store.workspace_path(other, "recordings.json").unwrap();
    let separate_bytes = fs::read(&separate).unwrap();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let mut editor = crate::open();
        let blank = editor.create_document().unwrap();
        let anchor = Paragraph { section: 0, index: 0 };
        let seeded = editor.insert_table(blank, TextPosition { paragraph: anchor, byte: 0 }, 2, 2).unwrap();
        let anchor = crate::Paragraph { section: 0, index: 0 };
        let table = editor.tables(seeded, anchor).unwrap()[0];
        let settings = editor.table_pagination(seeded, table).unwrap();
        let seeded = editor.set_table_pagination(seeded, table, crate::TablePagination {
            page_break: crate::TablePageBreak::None, ..settings
        }).unwrap();
        let source = scratch.path().join(format!("source.{ext}"));
        editor.save_new_file(seeded, source.clone()).unwrap();
        let original = fs::read(&source).unwrap();
        let version = editor.open_file(source.clone()).unwrap();
        let table = editor.tables(version, anchor).unwrap()[0];
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let neighbor = CellParagraph { column: 1, ..cell };
        let before = editor.table_pagination(version, table).unwrap();
        let approved = |editor: &crate::Jueony| TableRowBreakProposal::preview(editor, version, cell).unwrap().approve();
        let existing = fs::read(&path).unwrap();
        let blocker = OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();
        assert!(approved(&editor).record(&mut editor, version, |r| store.insert_recording(workspace, ext, r)).unwrap().is_err());
        assert_eq!(editor.table_pagination(version, table).unwrap(), before);
        assert!(editor.undo(version).is_err());
        assert_eq!(fs::read(&path).unwrap(), existing);
        drop(blocker);

        let source_write = || OpenOptions::new().write(true).share_mode(7).open(&source);
        let renamed = scratch.path().join(format!("renamed-source.{ext}"));
        assert!(source_write().is_ok());
        let edited = approved(&editor).record(&mut editor, version, |recipe| {
            assert_eq!(source_write().unwrap_err().raw_os_error(), Some(32));
            assert!(fs::rename(&source, &renamed).is_err());
            store.insert_recording(workspace, ext, recipe)
        }).unwrap().unwrap();
        assert!(source_write().is_ok());
        assert_eq!(edited.revision, version.revision + 1);
        assert_eq!(editor.table_pagination(edited, table).unwrap().page_break, TablePageBreak::Row);
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.table_pagination(undone, table).unwrap(), before);
        let recorded = fs::read(&path).unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&recorded).unwrap()["schema"], 9);
        let current = editor.open_document(&original).unwrap();
        let recipe = store.load_recording(workspace, ext).unwrap().unwrap();
        assert!(store.load_recording(other, ext).unwrap().is_none());
        assert!(matches!(recipe.preview_recorded_table_row_break(&editor, current, neighbor), Err(ReplayError::ChangedTableRowBreak)));
        let approval = recipe.preview_recorded_table_row_break(&editor, current, cell).unwrap().approve();
        assert!(matches!(approval.record(&mut editor, current, |r| store.insert_recording(workspace, ext, r)).unwrap(), Err(MacroStoreError::NameInUse)));
        assert_eq!(editor.table_pagination(current, table).unwrap(), before);
        let output = scratch.path().join(format!("result.{ext}"));
        fs::write(&output, recipe.replay(&original, format, &BTreeMap::new()).unwrap()).unwrap();
        let reopened = editor.open_file(output).unwrap();
        assert_eq!(editor.table_pagination(reopened, table).unwrap().page_break, TablePageBreak::Row);
        assert_eq!(fs::read(source).unwrap(), original);
        assert_eq!(fs::read(&path).unwrap(), recorded);
        assert_eq!(store.load_recording(workspace, "legacy").unwrap(), Some(legacy.clone()));
        assert_eq!(fs::read(&separate).unwrap(), separate_bytes);
    }
}

#[test]
fn n038_single_inline_png_resize_recipe_preserves_source_and_history() {
    use crate::{DocumentFormat, PageLength, Paragraph, TextPosition};
    use crate::business_form::BusinessForm;
    use crate::macro_replay::{InlinePngResizeProposal, ReplayError};
    use std::{collections::BTreeMap, fs::OpenOptions, os::windows::fs::OpenOptionsExt};

    let scratch = tempfile::tempdir().unwrap();
    let store = MacroStore::open(scratch.path()).unwrap();
    let workspace = new_workspace(scratch.path(), "PNG 기록");
    let other = new_workspace(scratch.path(), "별도 업무");
    let mut old = DocumentMacro::default();
    old.add_replacement("old", "new").unwrap();
    store.save_recording(workspace, "legacy", &old).unwrap();
    let path = store.workspace_path(workspace, "recordings.json").unwrap();
    let before = (PageLength(3000), PageLength(2200));
    let after = (PageLength(3800), PageLength(2600));
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let mut editor = crate::open();
        let fixture = editor.open_document(include_bytes!("../tests/fixtures/picture-caption.hwpx")).unwrap();
        let png = editor.page_layout(fixture, 0..1).unwrap().pages[0].pictures[0].png.clone();
        let blank = editor.create_document().unwrap();
        let anchor = Paragraph { section: 0, index: 0 };
        let at = TextPosition { paragraph: anchor, byte: 0 };
        let seeded = editor.insert_inline_png(blank, at, before.0, before.1, &png).unwrap();
        let source = scratch.path().join(format!("source.{ext}"));
        editor.save_new_file(seeded, source.clone()).unwrap();
        let bytes = fs::read(&source).unwrap();
        let version = editor.open_file(source.clone()).unwrap();
        let layout = editor.page_layout(version, 0..1).unwrap();
        let owner = layout.pages[0].pictures[0].owner.unwrap();
        let preview = |editor: &crate::Jueony| InlinePngResizeProposal::preview(editor, version, owner, after).unwrap();
        assert_eq!(preview(&editor).review(), [before, after]);
        assert!(InlinePngResizeProposal::preview(&editor, version, owner, (PageLength(0), after.1)).is_err());
        drop(preview(&editor));
        let stale = preview(&editor).approve();
        let snapshot = fs::read(&path).unwrap();
        let pending_replay = preview(&editor).approve();
        let pending_record = preview(&editor).approve();
        let encoded_before = editor.encode_document(version, format).unwrap();
        let external = b"synthetic external replacement after approval";
        fs::write(&source, external).unwrap();
        let changed_source = || ReplayError::Recipe(crate::macro_recipe::MacroRecipeError::ChangedSource);
        assert_eq!(pending_replay.apply(&mut editor, version), Err(changed_source()));
        assert_eq!(pending_record.record(&mut editor, version, |_| -> Result<(), ()> {
            panic!("a replaced source must not invoke publication")
        }), Err(changed_source()));
        assert_eq!(editor.encode_document(version, format).unwrap(), encoded_before);
        assert_eq!(editor.inline_png_size(version, owner), Ok(before));
        assert_eq!(editor.undo(version), Err(crate::DocumentError::HistoryUnavailable));
        assert_eq!(fs::read(&path).unwrap(), snapshot);
        assert_eq!(fs::read(&source).unwrap(), external);
        fs::write(&source, &bytes).unwrap();
        let blocker = OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();
        assert!(preview(&editor).approve().record(&mut editor, version, |r| store.insert_recording(workspace, ext, r)).unwrap().is_err());
        assert_eq!(editor.inline_png_size(version, owner), Ok(before));
        assert!(editor.undo(version).is_err());
        assert_eq!(fs::read(&path).unwrap(), snapshot);
        drop(blocker);
        let updated = preview(&editor).approve().record(&mut editor, version, |r| store.insert_recording(workspace, ext, r)).unwrap().unwrap();
        assert_eq!(updated.revision, version.revision + 1);
        assert!(stale.apply(&mut editor, updated).is_err());
        assert_eq!(editor.inline_png_size(updated, owner), Ok(after));
        let undone = editor.undo(updated).unwrap();
        assert_eq!(editor.inline_png_size(undone, owner), Ok(before));
        let recipe = store.load_recording(workspace, ext).unwrap().unwrap();
        assert!(store.load_recording(other, ext).unwrap().is_none());
        let wrong_owner = crate::BodyObjectAddress { control: owner.control + 1, ..owner };
        assert!(matches!(recipe.preview_recorded_inline_png_resize(&editor, undone, wrong_owner), Err(ReplayError::ChangedInlinePng)));
        let blank = editor.create_document().unwrap();
        let split = editor.split_paragraph(blank, at).unwrap();
        let sibling = editor.insert_inline_png(split.version, split.caret, before.0, before.1, &png).unwrap();
        let sibling = editor.insert_inline_png(sibling, at, before.0, before.1, &png).unwrap();
        assert_eq!(editor.page_layout(sibling, 0..1).unwrap().pages[0].pictures.len(), 2);
        assert!(matches!(recipe.preview_recorded_inline_png_resize(&editor, sibling, owner), Err(ReplayError::ChangedInlinePng)));
        let review = BusinessForm::open_template(source.clone(), recipe).unwrap().preview(&BTreeMap::new()).unwrap();
        let output = scratch.path().join(format!("resize.{ext}"));
        assert_eq!(review.approve().save_new_file(output.clone()).unwrap().format, format);
        let reopened = editor.open_file(output).unwrap();
        assert_eq!(editor.inline_png_size(reopened, owner), Ok(after));
        assert_eq!(editor.page_layout(reopened, 0..1).unwrap().pages[0].pictures[0].png, png);
        assert_eq!(fs::read(source).unwrap(), bytes);
        assert_eq!(store.load_recording(workspace, "legacy").unwrap(), Some(old.clone()));
        assert_eq!(serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap()["schema"], 10);
    }
}

#[test]
fn n039_explicit_paragraph_style_recording_keeps_identity_and_history() {
    use crate::{DocumentFormat, Paragraph, ReplaceText, TextRange};
    use crate::business_form::BusinessForm;
    use crate::macro_replay::{ParagraphStyleProposal, ReplayError};
    use std::{collections::BTreeMap, fs::OpenOptions, os::windows::fs::OpenOptionsExt};

    let scratch = tempfile::tempdir().unwrap();
    let store = MacroStore::open(scratch.path()).unwrap();
    let workspace = new_workspace(scratch.path(), "합성 스타일");
    let other = new_workspace(scratch.path(), "별도 업무");
    let mut legacy = DocumentMacro::default();
    legacy.add_replacement("old", "new").unwrap();
    store.save_recording(workspace, "legacy", &legacy).unwrap();
    let path = store.workspace_path(workspace, "recordings.json").unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };

    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let mut editor = crate::open();
        let blank = editor.create_document().unwrap();
        let seeded = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "합성 본문 스타일 검토",
        }).unwrap();
        let source = scratch.path().join(format!("source.{ext}"));
        editor.save_new_file(seeded, source.clone()).unwrap();
        let original = fs::read(&source).unwrap();
        let version = editor.open_file(source.clone()).unwrap();
        let styles = editor.paragraph_style_declarations(version).unwrap();
        let before_id = editor.paragraph_style(version, paragraph).unwrap();
        let before = styles.iter().find(|(id, _)| *id == before_id).unwrap();
        let after = styles.iter().find(|(_, name)| name == "본문").unwrap();
        let preview = |editor: &crate::Jueony| ParagraphStyleProposal::preview(editor, version, paragraph, (after.0, &after.1)).unwrap();
        assert_eq!(preview(&editor).review(), [(before.0, before.1.as_str()), (after.0, "본문")]);
        assert!(ParagraphStyleProposal::preview(&editor, version, paragraph, (after.0, "이름 불일치")).is_err());
        drop(preview(&editor));
        assert!(store.load_recording(workspace, ext).unwrap().is_none());
        let stale = preview(&editor).approve();
        let snapshot = fs::read(&path).unwrap();
        let blocker = OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();
        assert!(preview(&editor).approve().record(&mut editor, version, |r| store.insert_recording(workspace, ext, r)).unwrap().is_err());
        assert_eq!(editor.paragraph_style(version, paragraph), Ok(before.0));
        assert_eq!(editor.undo(version), Err(crate::DocumentError::HistoryUnavailable));
        assert_eq!(fs::read(&path).unwrap(), snapshot);
        drop(blocker);

        let updated = preview(&editor).approve().record(&mut editor, version, |r| store.insert_recording(workspace, ext, r)).unwrap().unwrap();
        assert_eq!(updated.revision, version.revision + 1);
        assert_eq!(editor.paragraph_style(updated, paragraph), Ok(after.0));
        assert!(stale.apply(&mut editor, updated).is_err());
        let undone = editor.undo(updated).unwrap();
        assert_eq!(editor.paragraph_style(undone, paragraph), Ok(before.0));
        assert_eq!(editor.undo(undone), Err(crate::DocumentError::HistoryUnavailable));
        let recipe = store.load_recording(workspace, ext).unwrap().unwrap();
        assert!(store.load_recording(other, ext).unwrap().is_none());
        assert!(matches!(recipe.preview_recorded_paragraph_style(&editor, undone, Paragraph { index: 1, ..paragraph }),
            Err(ReplayError::ChangedParagraphStyle)));
        let renamed = editor.rename_paragraph_style(undone, after.0, "다른 이름").unwrap();
        assert!(matches!(recipe.preview_recorded_paragraph_style(&editor, renamed, paragraph), Err(ReplayError::ChangedParagraphStyle)));

        let review = BusinessForm::open_template(source.clone(), recipe).unwrap().preview(&BTreeMap::new()).unwrap();
        let output = scratch.path().join(format!("result.{ext}"));
        assert_eq!(review.approve().save_new_file(output.clone()).unwrap().format, format);
        let saved = editor.open_file(output).unwrap();
        assert_eq!(editor.paragraph_style(saved, paragraph), Ok(after.0));
        assert!(editor.paragraph_style_declarations(saved).unwrap().contains(after));
        assert_eq!(editor.paragraph(saved, paragraph), Ok("합성 본문 스타일 검토"));
        assert_eq!(fs::read(source).unwrap(), original);
        assert_eq!(store.load_recording(workspace, "legacy").unwrap(), Some(legacy.clone()));
        assert_eq!(serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap()["schema"], 11);
    }
}

#[test]
fn n038_heading_repeat_records_only_existing_headings_and_rolls_back() {
    use crate::{CellParagraph, DocumentFormat, Paragraph, TablePageBreak, TablePagination, TextPosition};
    use crate::business_form::BusinessForm;
    use crate::macro_replay::TableHeadingRepeatProposal;
    use std::{collections::BTreeMap, fs::OpenOptions, os::windows::fs::OpenOptionsExt};

    let scratch = tempfile::tempdir().unwrap();
    let store = MacroStore::open(scratch.path()).unwrap();
    let workspace = new_workspace(scratch.path(), "합성 제목 행");
    let other = new_workspace(scratch.path(), "별도 업무");
    let mut legacy = DocumentMacro::default();
    legacy.add_replacement("old", "new").unwrap();
    store.save_recording(workspace, "legacy", &legacy).unwrap();
    let path = store.workspace_path(workspace, "recordings.json").unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let before = TablePagination { page_break: TablePageBreak::Row, header_rows: 1, repeat_header: false };
    let after = TablePagination { repeat_header: true, ..before };
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let mut editor = crate::open();
        let blank = editor.create_document().unwrap();
        let simple = editor.insert_table(blank, TextPosition { paragraph, byte: 0 }, 3, 2).unwrap();
        let table = editor.tables(simple, paragraph).unwrap()[0];
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        assert!(TableHeadingRepeatProposal::preview(&editor, simple, cell).is_err());
        let seeded = editor.set_table_pagination(simple, table, before).unwrap();
        let source = scratch.path().join(format!("source.{ext}"));
        editor.save_new_file(seeded, source.clone()).unwrap();
        let bytes = fs::read(&source).unwrap();
        let version = editor.open_file(source.clone()).unwrap();
        let proposal = |editor: &crate::Jueony| TableHeadingRepeatProposal::preview(editor, version, cell).unwrap();
        assert_eq!(proposal(&editor).review(), [before, after]);
        drop(proposal(&editor));
        assert!(store.load_recording(workspace, ext).unwrap().is_none());
        let stale = proposal(&editor).approve();
        let existing = fs::read(&path).unwrap();
        let blocker = OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();
        assert!(proposal(&editor).approve().record(&mut editor, version, |r| store.insert_recording(workspace, ext, r)).unwrap().is_err());
        assert_eq!(fs::read(&path).unwrap(), existing);
        assert_eq!(editor.table_pagination(version, table), Ok(before));
        assert_eq!(editor.undo(version), Err(crate::DocumentError::HistoryUnavailable));
        drop(blocker);

        let edited = proposal(&editor).approve().record(&mut editor, version, |r| store.insert_recording(workspace, ext, r)).unwrap().unwrap();
        assert_eq!(edited.revision, version.revision + 1);
        assert_eq!(editor.table_pagination(edited, table), Ok(after));
        assert!(stale.apply(&mut editor, edited).is_err());
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.table_pagination(undone, table), Ok(before));
        let recipe = store.load_recording(workspace, ext).unwrap().unwrap();
        assert!(store.load_recording(other, ext).unwrap().is_none());
        assert!(recipe.preview_recorded_table_heading_repeat(&editor, undone, CellParagraph { column: 1, ..cell }).is_err());
        assert!(recipe.preview_recorded_table_row_break(&editor, undone, cell).is_err());
        let output = scratch.path().join(format!("result.{ext}"));
        let review = BusinessForm::open_template(source.clone(), recipe).unwrap().preview(&BTreeMap::new()).unwrap();
        assert_eq!(review.approve().save_new_file(output.clone()).unwrap().format, format);
        let reopened = editor.open_file(output).unwrap();
        assert_eq!(editor.table_pagination(reopened, table), Ok(after));
        assert_eq!(fs::read(source).unwrap(), bytes);
        assert_eq!(serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap()["schema"], 12);
        assert_eq!(store.load_recording(workspace, "legacy").unwrap(), Some(legacy.clone()));
    }
}

#[test]
fn final_two_line_store_shares_gate_and_preserves_legacy_on_failure() {
    use super::final_two_line::{FinalTwoLineDirection, FinalTwoLineFormat, FinalTwoLineRecording};
    let scratch = tempfile::tempdir().unwrap();
    let workspace = new_workspace(scratch.path(), "두 줄");
    let other = new_workspace(scratch.path(), "별도 업무");
    let store = MacroStore::open(scratch.path()).unwrap();
    let legacy = store.workspace_path(workspace, "recordings.json").unwrap();
    let path = store.workspace_path(workspace, "final-two-line-recordings.json").unwrap();
    let gate = store.workspace_path(workspace, "recordings.lock").unwrap();
    let recipe = FinalTwoLineRecording {
        format: FinalTwoLineFormat::Hwp,
        source: "기존🙂".into(),
        lines: ["첫🚀".into(), "둘째".into()],
        local_style: "본문".into(),
        english_style: "Body".into(),
        direction: FinalTwoLineDirection::Ltr,
        resolved_format: None,
    };
    let hwpx = FinalTwoLineRecording {
        format: FinalTwoLineFormat::Hwpx, resolved_format: Some([7; 32]), ..recipe.clone()
    };
    let command = json!({
        "kind":"replace","section":0,"paragraph":0,"start":0,"end":1,
        "paragraph_before":"a","replacement":"b"
    });
    let old_snapshot = |schema| serde_json::to_vec(&json!({"schema":schema,"workspace":workspace,"definitions":[
        {"name":"동명","recipe":{"variables":{},"commands":[command.clone()]}}
    ]})).unwrap();
    fs::write(&legacy, old_snapshot(1)).unwrap();
    store.save_final_two_line_recording(workspace, "동명", &recipe).unwrap();
    for schema in 1..=LATEST_RECORDING_SCHEMA {
        let before = old_snapshot(schema);
        fs::write(&legacy, &before).unwrap();
        assert!(store.load_recording(workspace, "동명").unwrap().is_some());
        store.save_final_two_line_recording(workspace, "동명", &recipe).unwrap();
        assert_eq!(fs::read(&legacy).unwrap(), before);
    }
    let old_bytes = fs::read(&legacy).unwrap();
    let previous = fs::read(&path).unwrap();
    let lock = lock_writers(&gate).unwrap();
    assert!(matches!(store.save_final_two_line_recording(workspace, "HWPX", &hwpx), Err(MacroStoreError::Busy)));
    assert_eq!(store.load_final_two_line_recording(other, "동명").unwrap(), None);
    store.save_final_two_line_recording(other, "동명", &hwpx).unwrap();
    drop(lock);

    let blocker = OpenOptions::new().read(true).share_mode(SHARE_READ | SHARE_WRITE).open(&path).unwrap();
    assert!(matches!(store.save_final_two_line_recording(workspace, "HWPX", &hwpx),
        Err(MacroStoreError::Io(error)) if matches!(error.raw_os_error(), Some(5 | 32))));
    assert_eq!(fs::read(&path).unwrap(), previous);
    drop(blocker);
    store.save_final_two_line_recording(workspace, "HWPX", &hwpx).unwrap();
    let reopened = MacroStore::open(scratch.path()).unwrap();
    assert_eq!(reopened.load_final_two_line_recording(workspace, "동명").unwrap(), Some(recipe.clone()));
    assert_eq!(reopened.load_final_two_line_recording(workspace, "HWPX").unwrap(), Some(hwpx.clone()));
    assert!(matches!(reopened.save_final_two_line_recording(workspace, "동명", &hwpx), Err(MacroStoreError::NameInUse)));

    let mut malformed: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(malformed["schema"], 2);
    malformed["definitions"][0]["recipe"]["resolved_format"] = json!([7]);
    let bad_digest = serde_json::to_vec(&malformed).unwrap();
    fs::write(&path, &bad_digest).unwrap();
    assert!(matches!(reopened.load_final_two_line_recording(workspace, "HWPX"), Err(MacroStoreError::CorruptSnapshot)));
    assert!(matches!(reopened.save_final_two_line_recording(workspace, "HWPX", &hwpx), Err(MacroStoreError::CorruptSnapshot)));
    assert_eq!(fs::read(&path).unwrap(), bad_digest);

    let corrupt = b"{broken";
    fs::write(&path, corrupt).unwrap();
    assert!(matches!(reopened.save_final_two_line_recording(workspace, "동명", &recipe), Err(MacroStoreError::CorruptSnapshot)));
    assert_eq!(fs::read(&path).unwrap(), corrupt);
    assert_eq!(fs::read(&legacy).unwrap(), old_bytes);
    assert_eq!(reopened.load_final_two_line_recording(other, "동명").unwrap(), Some(hwpx));
}

#[test]
fn final_two_line_exchange_is_reviewed_scoped_and_never_replaces_targets() {
    use super::final_two_line::{FinalTwoLineDirection, FinalTwoLineFormat, FinalTwoLineRecording};
    let scratch = tempfile::tempdir().unwrap();
    let workspace = new_workspace(scratch.path(), "교환");
    let other = new_workspace(scratch.path(), "다른 업무");
    let sender = scratch.path().join("sender");
    let receiver = scratch.path().join("receiver");
    fs::create_dir(&sender).unwrap();
    fs::create_dir(&receiver).unwrap();
    let sender = MacroStore::open(&sender).unwrap();
    let receiver = MacroStore::open(&receiver).unwrap();
    let recipe = FinalTwoLineRecording {
        format: FinalTwoLineFormat::Hwp,
        source: "기존🙂".into(),
        lines: ["첫 줄".into(), "둘째 줄".into()],
        local_style: "본문".into(), english_style: "Body".into(),
        direction: FinalTwoLineDirection::Ltr, resolved_format: Some([42; 32]),
    };
    let legacy = FinalTwoLineRecording { resolved_format: None, ..recipe.clone() };
    sender.save_final_two_line_recording(workspace, "v1", &legacy).unwrap();
    let output = scratch.path().join("n039.json");
    assert!(matches!(sender.export_final_two_line_recording(workspace, "v1", &legacy, &output),
        Err(MacroStoreError::InvalidRecording)));
    assert!(!output.exists());

    for (name, format) in [("HWP", FinalTwoLineFormat::Hwp), ("HWPX", FinalTwoLineFormat::Hwpx)] {
        let recipe = FinalTwoLineRecording { format, ..recipe.clone() };
        sender.save_final_two_line_recording(workspace, name, &recipe).unwrap();
        let output = scratch.path().join(format!("{name}.json"));
        fs::write(&output, b"keep").unwrap();
        assert!(sender.export_final_two_line_recording(workspace, name, &recipe, &output).is_err());
        assert_eq!(fs::read(&output).unwrap(), b"keep");
        fs::remove_file(&output).unwrap();
        let stale = FinalTwoLineRecording { resolved_format: Some([7; 32]), ..recipe.clone() };
        assert!(matches!(sender.export_final_two_line_recording(workspace, name, &stale, &output),
            Err(MacroStoreError::ChangedSnapshot)));
        sender.export_final_two_line_recording(workspace, name, &recipe, &output).unwrap();
        let bytes = fs::read(&output).unwrap();
        assert!(matches!(MacroStore::preview_final_two_line_import(&output, other), Err(MacroStoreError::WrongWorkspace)));
        assert!(MacroStore::preview_definition_export(&output, workspace).is_err());
        let reviewed = MacroStore::preview_final_two_line_import(&output, workspace).unwrap();
        assert_eq!((reviewed.name(), reviewed.recipe()), (name, &recipe));
        let moved = output.with_extension("original");
        fs::rename(&output, &moved).unwrap();
        assert!(matches!(MacroStore::preview_final_two_line_import(&output, workspace),
            Err(MacroStoreError::InvalidEntry)));
        assert!(matches!(receiver.import_final_two_line_recording(&output, workspace, &reviewed),
            Err(MacroStoreError::InvalidEntry)));
        fs::copy(&moved, &output).unwrap();
        let records = receiver.workspace_path(workspace, "final-two-line-recordings.json").unwrap();
        let before = snapshot_bytes(&records).unwrap();
        assert!(matches!(receiver.import_final_two_line_recording(&output, workspace, &reviewed),
            Err(MacroStoreError::ChangedSnapshot)));
        assert_eq!(snapshot_bytes(&records).unwrap(), before);
        assert_eq!(fs::read(&output).unwrap(), bytes);
        fs::remove_file(&output).unwrap();
        fs::rename(moved, &output).unwrap();
        let mut package: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        package["recording"]["recipe"]["lines"][1] = json!("바뀐 줄");
        fs::write(&output, serde_json::to_vec(&package).unwrap()).unwrap();
        assert!(matches!(receiver.import_final_two_line_recording(&output, workspace, &reviewed),
            Err(MacroStoreError::ChangedSnapshot)));
        fs::write(&output, b"{broken").unwrap();
        assert!(matches!(receiver.import_final_two_line_recording(&output, workspace, &reviewed),
            Err(MacroStoreError::CorruptSnapshot)));
        fs::write(&output, &bytes).unwrap();

        let existing = receiver.save(workspace, name, "a", "b").unwrap();
        assert!(matches!(receiver.import_final_two_line_recording(&output, workspace, &reviewed),
            Err(MacroStoreError::NameInUse)));
        assert!(receiver.remove(workspace, &existing).unwrap());
        let records = receiver.workspace_path(workspace, "final-two-line-recordings.json").unwrap();
        if records.exists() {
            let old = fs::read(&records).unwrap();
            let blocker = OpenOptions::new().read(true).share_mode(SHARE_READ | SHARE_WRITE).open(&records).unwrap();
            assert!(matches!(receiver.import_final_two_line_recording(&output, workspace, &reviewed),
                Err(MacroStoreError::Io(_))));
            assert_eq!(fs::read(&records).unwrap(), old);
            drop(blocker);
        }
        receiver.import_final_two_line_recording(&output, workspace, &reviewed).unwrap();
        assert_eq!(receiver.load_final_two_line_recording(workspace, name).unwrap(), Some(recipe));
        assert!(matches!(receiver.import_final_two_line_recording(&output, workspace, &reviewed),
            Err(MacroStoreError::NameInUse)));
        assert_eq!(receiver.load_final_two_line_recording(other, name).unwrap(), None);
        assert_eq!(fs::read(&output).unwrap(), bytes);
    }
}

#[test]
fn n038_rectangle_axis_recording_checks_source_and_restores_failed_publication() {
    use crate::{DocumentError, DocumentFormat, PageLength, RectangleAxis};
    use crate::macro_replay::{RectangleResizeProposal, ReplayError};
    let scratch = tempfile::tempdir().unwrap();
    let workspace = new_workspace(scratch.path(), "사각형 기록");
    let other = new_workspace(scratch.path(), "다른 업무");
    let store = MacroStore::open(scratch.path()).unwrap();
    let mut app = crate::open();
    let seed = app.open_document(include_bytes!("../tests/fixtures/basic-rectangle.hwpx")).unwrap();
    for (name, format, axis) in [
        ("hwp", DocumentFormat::Hwp, RectangleAxis::Width),
        ("hwpx", DocumentFormat::Hwpx, RectangleAxis::Height),
    ] {
        let bytes = app.encode_document(seed, format).unwrap();
        let version = app.open_document(&bytes).unwrap();
        let before = app.encode_document(version, format).unwrap();
        let shape = app.page_layout(version, 0..1).unwrap().pages[0].basic_rectangle.unwrap();
        let selection = app.rectangle_selection(version, 0, shape.owner).unwrap();
        let (width, height) = selection.size();
        let (old, expected) = match axis {
            RectangleAxis::Width => (width, (PageLength(width.0 + 300), height)),
            RectangleAxis::Height => (height, (width, PageLength(height.0 + 300))),
        };
        let extent = PageLength(old.0 + 300);
        let review = || (axis, old, extent);
        let proposal = RectangleResizeProposal::preview(&app, selection, format, axis, extent).unwrap();
        assert_eq!(proposal.review(), review());

        let gate = store.workspace_path(workspace, "recordings.lock").unwrap();
        let blocker = lock_writers(&gate).unwrap();
        assert!(matches!(proposal.approve().record(&mut app, selection, |recipe| store.save_recording(workspace, name, recipe)),
            Ok(Err(MacroStoreError::Busy))));
        assert_eq!(app.encode_document(version, format).unwrap(), before);
        assert_eq!(app.undo(version), Err(DocumentError::HistoryUnavailable));
        drop(blocker);

        let stale = RectangleResizeProposal::preview(&app, selection, format, axis, extent).unwrap().approve();
        let recorded = RectangleResizeProposal::preview(&app, selection, format, axis, extent).unwrap()
            .approve().record(&mut app, selection, |recipe| store.save_recording(workspace, name, recipe)).unwrap().unwrap();
        assert_eq!(recorded.revision, version.revision + 1);
        assert!(stale.apply(&mut app, selection).is_err());
        assert!(store.load_recording(other, name).unwrap().is_none());
        let recipe = MacroStore::open(scratch.path()).unwrap().load_recording(workspace, name).unwrap().unwrap();
        assert_eq!(recipe.recording_schema(), 13);

        let wrong_source = app.rectangle_selection(recorded, 0, shape.owner).unwrap();
        assert!(matches!(recipe.preview_recorded_rectangle_resize(&app, wrong_source, format),
            Err(ReplayError::ChangedRectangle)));
        let fresh = app.open_document(&bytes).unwrap();
        let fresh_selection = app.rectangle_selection(fresh, 0, shape.owner).unwrap();
        let wrong_format = if format == DocumentFormat::Hwp { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
        assert!(matches!(recipe.preview_recorded_rectangle_resize(&app, fresh_selection, wrong_format),
            Err(ReplayError::ChangedRectangle)));
        drop(recipe.preview_recorded_rectangle_resize(&app, fresh_selection, format).unwrap());
        assert_eq!(app.undo(fresh), Err(DocumentError::HistoryUnavailable));
        let applied = recipe.preview_recorded_rectangle_resize(&app, fresh_selection, format).unwrap()
            .approve().apply(&mut app, fresh_selection).unwrap();
        let reopened = app.open_document(&app.encode_document(applied, format).unwrap()).unwrap();
        assert_eq!(app.rectangle_selection(reopened, 0, shape.owner).unwrap().size(), expected);
        let after = app.page_layout(reopened, 0..1).unwrap().pages[0].basic_rectangle.unwrap();
        assert_eq!(after.owner, shape.owner);
        assert_eq!((after.bounds.x, after.bounds.y, after.fill, after.stroke),
            (shape.bounds.x, shape.bounds.y, shape.fill, shape.stroke));
        let undo = app.undo(applied).unwrap();
        assert_eq!(app.encode_document(undo, format).unwrap(), before);
        assert_eq!(app.undo(undo), Err(DocumentError::HistoryUnavailable));
    }
}

#[test]
fn simple_table_row_g088_failed_publication_keeps_history_and_retry_records_once() {
    use crate::{DocumentError, DocumentFormat, macro_replay::SimpleTableRowRecipe};

    let scratch = tempfile::tempdir().unwrap();
    let workspace = new_workspace(scratch.path(), "빈 행 게시 원복");
    let store = MacroStore::open(scratch.path()).unwrap();
    for (format, name) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let mut editor = crate::open();
        let seed = editor.open_document(include_bytes!("../tests/fixtures/narrow-table.hwpx")).unwrap();
        let bytes = editor.encode_document(seed, format).unwrap();
        let baseline = editor.open_document(&bytes).unwrap();
        let baseline_bytes = editor.encode_document(baseline, format).unwrap();
        let table = editor.page_layout(baseline, 0..1).unwrap().pages[0].table_cells[0].table;
        let first = editor.insert_simple_table_row(baseline, table, 1).unwrap().version;
        let second = editor.insert_simple_table_row(first, table, 1).unwrap().version;
        let redo_bytes = editor.encode_document(second, format).unwrap();
        let current = editor.undo(second).unwrap();
        let before = editor.encode_document(current, format).unwrap();
        let snapshot = store.workspace_path(workspace, "recordings.json").unwrap();
        let before_records = snapshot_bytes(&snapshot).unwrap();
        let approve = |editor: &crate::Jueony, version| {
            SimpleTableRowRecipe::capture(editor, version, table, 1, format).unwrap().approve()
        };

        let mut attempted = 0;
        let failed = approve(&editor, current).apply_with_publication(&mut editor, current, table, format, |recipe| {
            attempted += 1;
            assert_eq!(recipe.recording_schema(), 14);
            Err("synthetic publication failure")
        }).unwrap();
        assert_eq!(failed, Err("synthetic publication failure"));
        assert_eq!(attempted, 1);
        assert!(editor.encode_document(current, format).unwrap() == before, "{format:?}: current bytes differ");
        assert_eq!(snapshot_bytes(&snapshot).unwrap(), before_records);
        assert!(store.load_recording(workspace, name).unwrap().is_none());

        let undone = editor.undo(current).unwrap();
        assert!(editor.encode_document(undone, format).unwrap() == baseline_bytes, "{format:?}: undone bytes differ");
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let restored = editor.redo(undone).unwrap();
        assert!(editor.encode_document(restored, format).unwrap() == before, "{format:?}: restored bytes differ");
        let redone = editor.redo(restored).unwrap();
        assert!(editor.encode_document(redone, format).unwrap() == redo_bytes, "{format:?}: redone bytes differ");
        let retry = editor.undo(redone).unwrap();
        let mut published = 0;
        let applied = approve(&editor, retry).apply_with_publication(&mut editor, retry, table, format, |recipe| {
            published += 1;
            store.insert_recording(workspace, name, recipe)
        }).unwrap().unwrap();
        assert_eq!(published, 1);
        assert_eq!(applied.revision, retry.revision + 1);
        assert_eq!(editor.redo(applied), Err(DocumentError::HistoryUnavailable));
        let entries = decode_recordings(snapshot_bytes(&snapshot).unwrap().as_deref(), workspace).unwrap();
        assert_eq!(entries.iter().filter(|entry| entry.name == name).count(), 1);
        let restored = editor.undo(applied).unwrap();
        assert!(editor.encode_document(restored, format).unwrap() == before, "{format:?}: restored bytes differ");
        let baseline = editor.undo(restored).unwrap();
        assert!(editor.encode_document(baseline, format).unwrap() == baseline_bytes, "{format:?}: baseline bytes differ");
        assert_eq!(editor.undo(baseline), Err(DocumentError::HistoryUnavailable));
    }
}

#[test]
fn g088_master_position_recording_and_replay_recheck_workspace_protection() {
    use crate::{DocumentError, DocumentFormat, PageLength};
    use crate::macro_recipe::MacroRecipeError;
    use crate::macro_replay::{MasterPositionProposal, ReplayError};
    use crate::workspaces::{FolderRelativePath, WorkspaceMutations};

    let profile = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let workspace = new_workspace(profile.path(), "합성 바탕쪽");
    let mut workspaces = WorkspaceStore::open(profile.path()).unwrap();
    workspaces.set_work_root(workspace, Some(files.path())).unwrap();
    let root = workspaces.state().workspace(workspace).unwrap().work_root().unwrap();
    let policy = WorkspaceMutations::for_workspace(root, profile.path(), workspace).unwrap();
    let store = MacroStore::open(profile.path()).unwrap();
    let recordings = store.workspace_path(workspace, "recordings.json").unwrap();

    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let mut editor = crate::open();
        let blank = editor.create_document().unwrap();
        let seeded = editor.set_section_master_line(blank, 0, Some("합성 바탕쪽")).unwrap();
        let source = files.path().join(format!("source.{ext}"));
        editor.save_new_file(seeded, source.clone()).unwrap();
        let original = fs::read(&source).unwrap();
        let bound = editor.open_file(source.clone()).unwrap();
        editor.bind_workspace_edit_policy(bound, Some(profile.path().to_owned()), source.clone());
        let before = editor.encode_document(bound, format).unwrap();
        let approve_record = |editor: &crate::Jueony| {
            MasterPositionProposal::preview(editor, bound, 0, PageLength(2600)).unwrap().approve()
        };
        let file = FolderRelativePath::parse(Path::new(source.file_name().unwrap())).unwrap();
        let before_recordings = snapshot_bytes(&recordings).unwrap();
        let pending = approve_record(&editor);
        policy.protect_file(&file, true).unwrap();
        let rejected = pending.apply_with_recording(&mut editor, bound, |_| -> Result<(), MacroStoreError> { panic!("blocked recording must not publish") });
        assert!(matches!(rejected, Err(ReplayError::Recipe(MacroRecipeError::Document(DocumentError::ProtectedDocument)))));
        assert_eq!(snapshot_bytes(&recordings).unwrap(), before_recordings);
        assert!(editor.encode_document(bound, format).unwrap() == before);
        assert_eq!(fs::read(&source).unwrap(), original);
        policy.protect_file(&file, false).unwrap();
        assert_eq!(editor.undo(bound), Err(DocumentError::HistoryUnavailable));

        let recorded = approve_record(&editor).apply_with_recording(&mut editor, bound, |recipe| {
            store.insert_recording(workspace, ext, recipe)
        }).unwrap().unwrap();
        assert_eq!(recorded.revision, bound.revision + 1);
        let restored = editor.undo(recorded).unwrap();
        let recipe = store.load_recording(workspace, ext).unwrap().unwrap();
        let approve_replay = |editor: &crate::Jueony| {
            recipe.preview_recorded_master_position(editor, restored, 0).unwrap().approve()
        };
        let pending = approve_replay(&editor);
        let saved_recordings = snapshot_bytes(&recordings).unwrap();
        policy.protect_directory(&FolderRelativePath::root(), true).unwrap();
        assert!(matches!(pending.apply(&mut editor, restored), Err(ReplayError::Recipe(MacroRecipeError::Document(DocumentError::ProtectedDocument)))));
        assert_eq!(snapshot_bytes(&recordings).unwrap(), saved_recordings);
        assert!(editor.encode_document(restored, format).unwrap() == before);
        assert_eq!(fs::read(&source).unwrap(), original);
        policy.protect_directory(&FolderRelativePath::root(), false).unwrap();
        assert_eq!(editor.undo(restored), Err(DocumentError::HistoryUnavailable));

        let replayed = approve_replay(&editor).apply(&mut editor, restored).unwrap();
        assert_eq!(replayed.revision, restored.revision + 1);
        let output = files.path().join(format!("approved.{ext}"));
        editor.save_new_file(replayed, output.clone()).unwrap();
        let mut reopened = crate::open();
        let version = reopened.open_file(output).unwrap();
        assert_eq!(reopened.section_master_position(version, 0), Ok(PageLength(2600)));
        assert_eq!(fs::read(&source).unwrap(), original);
        assert_eq!(snapshot_bytes(&recordings).unwrap(), saved_recordings);
    }
}

#[test]
fn n039_alignment_and_selection_replay_recheck_bound_source_and_parent_lock() {
    use crate::{DocumentError, DocumentFormat, Paragraph, ReplaceText, TextRange};
    use crate::macro_recipe::MacroRecipeError;
    use crate::macro_replay::{BodySelectionProposal, ReplayError};
    use crate::workspaces::{FolderRelativePath, WorkspaceMutations};

    let profile = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let workspace = new_workspace(profile.path(), "합성 재생 보호");
    let mut workspaces = WorkspaceStore::open(profile.path()).unwrap();
    workspaces.set_work_root(workspace, Some(files.path())).unwrap();
    let root = workspaces.state().workspace(workspace).unwrap().work_root().unwrap();
    let policy = WorkspaceMutations::for_workspace(root, profile.path(), workspace).unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let range = TextRange { paragraph, bytes: 0..1 };

    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let mut editor = crate::open();
        let blank = editor.create_document().unwrap();
        let seed = editor.replace_text(ReplaceText { version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "A synthetic title" }).unwrap();
        let center = DocumentMacro::center_paragraph(&editor, seed, paragraph).unwrap();
        let original = editor.encode_document(seed, format).unwrap();
        let mut selection = DocumentMacro::default();
        let approved = BodySelectionProposal::preview(&editor, seed, range.clone(), "A", "B").unwrap().approve();
        selection.record_approved_body(&mut editor, seed, approved).unwrap();
        let source = files.path().join(format!("subject.{ext}"));

        fs::write(&source, &original).unwrap();
        let bound = editor.open_file(source.clone()).unwrap();
        editor.bind_workspace_edit_policy(bound, Some(profile.path().to_owned()), source.clone());
        let before = editor.encode_document(bound, format).unwrap();
        for replace_source in [true, false] {
            let align = center.preview_center_paragraph(&editor, bound, paragraph).unwrap().approve();
            let replace = selection.preview_recorded_body(&editor, bound, range.clone()).unwrap().approve();
            let backup = source.with_extension("backup");
            let expected = if replace_source {
                fs::rename(&source, &backup).unwrap();
                fs::write(&source, &original).unwrap();
                MacroRecipeError::ChangedSource
            } else {
                policy.protect_directory(&FolderRelativePath::root(), true).unwrap();
                MacroRecipeError::Document(DocumentError::ProtectedDocument)
            };
            assert_eq!(align.apply(&mut editor, bound, paragraph), Err(ReplayError::Recipe(expected)));
            let expected = if replace_source { MacroRecipeError::ChangedSource } else {
                MacroRecipeError::Document(DocumentError::ProtectedDocument)
            };
            assert_eq!(DocumentMacro::default().record_approved_body(&mut editor, bound, replace), Err(ReplayError::Recipe(expected)));
            assert!(editor.encode_document(bound, format).unwrap() == before);
            assert_eq!(fs::read(&source).unwrap(), original);
            if replace_source {
                fs::remove_file(&source).unwrap();
                fs::rename(backup, &source).unwrap();
            } else {
                policy.protect_directory(&FolderRelativePath::root(), false).unwrap();
            }
            assert_eq!(editor.undo(bound), Err(DocumentError::HistoryUnavailable));
            assert_eq!(editor.redo(bound), Err(DocumentError::HistoryUnavailable));
        }
    }
}
