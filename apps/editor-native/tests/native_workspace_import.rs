#![cfg(windows)]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use jueony_editor_native::workspaces::WorkspaceStore;
use serde_json::Value;

const EXPORT: &str = r#"{
  "format":"jueony-webview-workspace-export","exportVersion":1,"state":{
  "version":1,"activeWorkspaceId":"a",
  "workspaces":[{"id":"a","name":"회계","activeChatId":"a2"},{"id":"b","name":"총무","activeChatId":"b1"}],
  "chats":[
    {"id":"a1","workspaceId":"a","title":"이전","messages":[]},
    {"id":"a2","workspaceId":"a","title":"검토","messages":[{"id":"m1","role":"user","text":"회계 원문 📝"}]},
    {"id":"b1","workspaceId":"b","title":"기록","messages":[{"id":"m2","role":"assistant","text":"총무 원문"}]}
  ]}
}"#;

fn preview(source: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_jueony-workspace")).arg("preview").arg(source).output().unwrap()
}

fn inspect(profile: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_jueony-workspace")).arg("inspect").arg(profile).output().unwrap()
}

fn import(source: &Path, profile: &Path, digest: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_jueony-workspace"))
        .arg("import").arg(source).arg(profile).arg(digest).output().unwrap()
}

fn json(output: Output) -> Value {
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn preview_is_read_only_and_a_fresh_process_inspects_the_imported_profile() {
    let source_dir = tempfile::tempdir().unwrap();
    let destination = tempfile::tempdir().unwrap();
    let separate = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("이전 업무.json");
    fs::write(&source, EXPORT).unwrap();
    let examined = preview(&source);
    assert!(!String::from_utf8_lossy(&examined.stdout).contains("회계 원문"));
    let examined = json(examined);
    let digest = examined["sha256"].as_str().unwrap();
    assert_eq!(digest.len(), 64);
    assert_eq!(examined["workspaces"][0]["name"], "회계");
    assert_eq!(examined["workspaces"][0]["active_chat"], "검토");
    assert_eq!(examined["workspaces"][1]["messages"], 1);
    assert_eq!(fs::read_dir(source_dir.path()).unwrap().count(), 1);
    assert_eq!(json(inspect(destination.path())), serde_json::json!([]));
    assert_eq!(fs::read_dir(destination.path()).unwrap().count(), 0);

    let output = import(&source, destination.path(), digest);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(json(inspect(destination.path())), examined["workspaces"]);
    assert_eq!(json(inspect(separate.path())), serde_json::json!([]));
    assert_eq!(fs::read_dir(separate.path()).unwrap().count(), 0);
    let store = WorkspaceStore::open(destination.path()).unwrap();
    let [a, b] = store.state().workspaces() else { panic!("expected two workspaces") };
    let active_a = store.state().thread(a.id(), a.active_thread()).unwrap();
    let active_b = store.state().thread(b.id(), b.active_thread()).unwrap();
    assert_eq!(active_a.messages()[0].text(), "회계 원문 📝");
    assert_eq!(active_b.messages()[0].text(), "총무 원문");
    assert!(store.state().thread(a.id(), active_b.id()).is_none());
    assert_eq!(fs::read(source).unwrap(), EXPORT.as_bytes());
}

#[test]
fn public_import_preserves_changed_source_and_corrupt_or_existing_destination() {
    let source_dir = tempfile::tempdir().unwrap();
    let destination = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("source.json");
    fs::write(&source, EXPORT).unwrap();
    let examined = json(preview(&source));
    let digest = examined["sha256"].as_str().unwrap();
    let edited = format!("{EXPORT}\n");
    for replacement in [edited.as_str(), "{"] {
        fs::write(&source, replacement).unwrap();
        assert!(!import(&source, destination.path(), digest).status.success());
        assert_eq!(fs::read(&source).unwrap(), replacement.as_bytes());
        assert_eq!(fs::read_dir(destination.path()).unwrap().count(), 0);
    }
    assert!(!preview(&source).status.success());
    assert_eq!(fs::read_dir(source_dir.path()).unwrap().count(), 1);

    fs::write(&source, EXPORT).unwrap();
    let target = destination.path().join("workspaces.json");
    fs::write(&target, b"corrupt existing snapshot").unwrap();
    assert!(!import(&source, destination.path(), digest).status.success());
    assert!(!inspect(destination.path()).status.success());
    assert_eq!(fs::read(&target).unwrap(), b"corrupt existing snapshot");
    assert_eq!(fs::read_dir(destination.path()).unwrap().count(), 1);
    fs::remove_file(&target).unwrap();
    assert!(import(&source, destination.path(), digest).status.success());
    let published = fs::read(&target).unwrap();
    assert!(!import(&source, destination.path(), digest).status.success());
    assert_eq!(fs::read(&target).unwrap(), published);
    assert_eq!(fs::read(&source).unwrap(), EXPORT.as_bytes());
}

#[test]
fn public_preview_requires_an_explicit_versioned_webview_export_projection() {
    use sha2::{Digest, Sha256};

    let trial = tempfile::tempdir().unwrap();
    let destination = tempfile::tempdir().unwrap();
    let source = trial.path().join("사용자 지정.json");
    let envelope: Value = serde_json::from_str(EXPORT).unwrap();
    let raw = envelope["state"].to_string();
    let foreign = EXPORT.replace("jueony-webview-workspace-export", "other-export");
    let unknown_version = EXPORT.replace("\"exportVersion\":1", "\"exportVersion\":9");
    let duplicate = EXPORT.replace("\"exportVersion\":1", "\"exportVersion\":1,\"exportVersion\":1");
    let extra = EXPORT.replace("\"activeWorkspaceId\":\"a\"", "\"activeWorkspaceId\":\"a\",\"folders\":[]");
    let mut positional = envelope.clone();
    positional["state"]["workspaces"][0] = serde_json::json!(["a", "회계", "a2"]);
    for rejected in [raw, foreign, unknown_version, duplicate, extra, positional.to_string()] {
        fs::write(&source, &rejected).unwrap();
        assert!(!preview(&source).status.success());
        let digest = format!("{:x}", Sha256::digest(rejected.as_bytes()));
        assert!(!import(&source, destination.path(), &digest).status.success());
        assert_eq!(fs::read(&source).unwrap(), rejected.as_bytes());
        assert_eq!(fs::read_dir(destination.path()).unwrap().count(), 0);
    }
    let database = trial.path().join("synthetic.log");
    fs::write(&database, EXPORT).unwrap();
    assert!(!preview(&database).status.success());
    assert_eq!(fs::read(database).unwrap(), EXPORT.as_bytes());
}

#[test]
fn mixed_legacy_imports_preserve_workspace_and_document_selection_after_restart() {
    verify_mixed_legacy_imports(false);
}

#[test]
#[ignore = "requires Windows DPAPI in a disposable profile"]
fn mixed_legacy_imports_preserve_native_dpapi_slot_after_restart() {
    verify_mixed_legacy_imports(true);
}

fn verify_mixed_legacy_imports(verify_dpapi: bool) {
    use jueony_editor_native::{Paragraph, TextPosition};
    use jueony_editor_native::model_runtime::{ApiKey, ProviderId, model_credentials::CredentialStore};
    use sha2::{Digest, Sha256};
    use jueony_editor_native::macro_store::{MacroStore, MacroStoreError};
    use jueony_editor_native::view_preferences::{
        DocumentContentFingerprint, DocumentViewState, StoredBodySelection, ViewPreferences,
        ViewPreferencesError, ViewPreferencesStore,
    };

    const CHILD: &str = "JUEONY_R14_MIXED_SYNTHETIC_FIXTURE";
    const FAKE_KEY_STORE: &[u8] = b"R14 synthetic opaque key-store marker";
    const DPAPI_FIXTURE_PREFIX: &str = "jueony-r14-mixed-dpapi-";
    const PROVIDER_SLOT: &str = "openai-responses.dpapi";
    let provider = ProviderId::OpenAiResponses;
    let verify_native_slot = |root: &Path| {
        if !verify_dpapi {
            return;
        }
        let directory = root.join("credentials");
        let ciphertext = fs::read(directory.join(PROVIDER_SLOT)).unwrap();
        let expected = fs::read(root.join("native-slot.sha256")).unwrap();
        assert_eq!(Sha256::digest(&ciphertext).to_vec(), expected);
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);
        let credentials = CredentialStore::open(&directory).unwrap();
        assert!(credentials.get(provider).unwrap().is_some(), "the seeded DPAPI slot should remain readable");
    };
    let check = |root: &Path| {
        assert_eq!(fs::read(root.join("fake-legacy-key-store.bin")).unwrap(), FAKE_KEY_STORE);
        verify_native_slot(root);
        let workspaces = WorkspaceStore::open(&root.join("workspaces")).unwrap();
        let active = workspaces.state().active_workspace().unwrap();
        let [a, b] = workspaces.state().workspaces() else { panic!("expected two workspaces") };
        assert_eq!(active, a.id());
        let first = workspaces.state().thread(a.id(), a.active_thread()).unwrap();
        let second = workspaces.state().thread(b.id(), b.active_thread()).unwrap();
        assert_eq!(first.messages()[0].text(), "회계 원문 📝");
        assert_eq!(second.messages()[0].text(), "총무 원문");
        assert!(workspaces.state().thread(a.id(), b.active_thread()).is_none());
        let macros = MacroStore::open(&root.join("macros")).unwrap();
        assert_eq!(macros.list(a.id()).unwrap()[0].name(), "이전 정의");
        assert_eq!(macros.list(b.id()).unwrap()[0].name(), "유지");
        let profile = root.join("views");
        assert_eq!(ViewPreferencesStore::open(&profile).unwrap().load().unwrap().value(), Some(ViewPreferences::ActualSize));
        let p = Paragraph { section: 0, index: 0 };
        for (suffix, data) in [("hwp", include_bytes!("fixtures/story.hwp").as_slice()),
            ("hwpx", include_bytes!("fixtures/story.hwpx").as_slice())]
        {
            let path = fs::canonicalize(root.join(format!("story.{suffix}"))).unwrap();
            let actual = fs::read(&path).unwrap();
            assert_eq!(actual, data);
            let mut editor = jueony_editor_native::open();
            let version = editor.open_file(path.clone()).unwrap();
            let view = ViewPreferencesStore::open_document(&profile, a.id(), &path).unwrap();
            let state = view.load().unwrap().document_state().unwrap();
            assert_eq!(state.view, ViewPreferences::FitPage);
            let (anchor, focus) = state.selection.unwrap().restore(DocumentContentFingerprint::of(&actual),
                |paragraph| editor.paragraph(version, paragraph).ok()).unwrap();
            assert_eq!((anchor, focus), (TextPosition { paragraph: p, byte: 6 }, TextPosition { paragraph: p, byte: 0 }));
            assert!(ViewPreferencesStore::open_document(&profile, b.id(), &path).unwrap().load().unwrap().document_state().is_none());
        }
    };
    if let Some(root) = std::env::var_os(CHILD) {
        let root = Path::new(&root);
        assert_eq!(fs::read(root.join("synthetic-marker")).unwrap(), b"R14 test fixture");
        if verify_dpapi {
            assert!(root.is_absolute());
            assert!(root.file_name().unwrap().to_string_lossy().starts_with(DPAPI_FIXTURE_PREFIX));
        }
        check(root);
        return;
    }
    let trial = if verify_dpapi {
        tempfile::Builder::new().prefix(DPAPI_FIXTURE_PREFIX).tempdir().unwrap()
    } else {
        tempfile::tempdir().unwrap()
    };
    let root = trial.path();
    fs::write(root.join("synthetic-marker"), b"R14 test fixture").unwrap();
    for name in ["workspaces", "macros", "views"] { fs::create_dir(root.join(name)).unwrap(); }
    fs::write(root.join("fake-legacy-key-store.bin"), FAKE_KEY_STORE).unwrap();
    if verify_dpapi {
        let directory = root.join("credentials");
        fs::create_dir(&directory).unwrap();
        let credentials = CredentialStore::open(&directory).unwrap();
        let synthetic = format!("r14-credential-fixture-{}", std::process::id());
        credentials.set(provider, &ApiKey::new(synthetic.clone()).unwrap()).unwrap();
        let ciphertext = fs::read(directory.join(PROVIDER_SLOT)).unwrap();
        assert!(!ciphertext.windows(synthetic.len()).any(|part| part == synthetic.as_bytes()));
        fs::write(root.join("native-slot.sha256"), Sha256::digest(&ciphertext)).unwrap();
    }
    let workspace_file = root.join("workspaces.json");
    fs::write(&workspace_file, EXPORT).unwrap();
    let review = json(preview(&workspace_file));
    assert!(import(&workspace_file, &root.join("workspaces"), review["sha256"].as_str().unwrap()).status.success());
    let workspaces = WorkspaceStore::open(&root.join("workspaces")).unwrap();
    let [a, b] = workspaces.state().workspaces() else { panic!("expected two workspaces") };
    let macros = MacroStore::open(&root.join("macros")).unwrap();
    macros.save(b.id(), "유지", "앞", "뒤").unwrap();
    let views = ViewPreferencesStore::open(&root.join("views")).unwrap();
    let mut editor = jueony_editor_native::open();
    let p = Paragraph { section: 0, index: 0 };
    for (suffix, data) in [("hwp", include_bytes!("fixtures/story.hwp").as_slice()),
        ("hwpx", include_bytes!("fixtures/story.hwpx").as_slice())]
    {
        let path = root.join(format!("story.{suffix}"));
        fs::write(&path, data).unwrap();
        let path = fs::canonicalize(path).unwrap();
        let version = editor.open_file(path.clone()).unwrap();
        let selection = StoredBodySelection::capture(DocumentContentFingerprint::of(data),
            TextPosition { paragraph: p, byte: 6 }, TextPosition { paragraph: p, byte: 0 },
            |paragraph| editor.paragraph(version, paragraph).ok()).unwrap();
        let store = ViewPreferencesStore::open_document(&root.join("views"), a.id(), &path).unwrap();
        store.save_document_state(&store.load().unwrap(), DocumentViewState {
            view: ViewPreferences::FitPage, scroll: None, selection: Some(selection),
        }).unwrap();
    }
    let macro_file = root.join("macro-v1.json");
    let macro_v1 = serde_json::json!({"schema":1,"workspace":a.id(),"definitions":[
        {"name":"이전 정의","needle_template":"원문","replacement_template":"수정"}
    ]});
    let macro_bytes = serde_json::to_vec(&macro_v1).unwrap();
    fs::write(&macro_file, &macro_bytes).unwrap();
    let reviewed = MacroStore::preview_definition_export(&macro_file, a.id()).unwrap();
    macros.import_definition_export(&macro_file, a.id(), &reviewed).unwrap();
    let settings = br#"{"format":"jueony-startup-view","version":1,"view":{"mode":"actual_size"}}"#;
    let settings_file = root.join("settings.json");
    fs::write(&settings_file, settings).unwrap();
    let previous_startup_view = views.load().unwrap();
    let current_startup_view = views
        .import_startup_view(&previous_startup_view, &fs::read(&settings_file).unwrap())
        .unwrap();
    let saved = |module| {
        let mut entries = fs::read_dir(root.join(module)).unwrap().map(|entry| entry.unwrap().path()).collect::<Vec<_>>();
        entries.sort();
        entries.into_iter().map(|path| fs::read(path).unwrap()).collect::<Vec<_>>()
    };
    let before = (saved("workspaces"), saved("macros"), saved("views"));
    let stale_settings = br#"{"format":"jueony-startup-view","version":1,"view":{"mode":"fit_page"}}"#;
    assert!(matches!(
        views.import_startup_view(&previous_startup_view, stale_settings),
        Err(ViewPreferencesError::Conflict)
    ));
    let foreign_settings = br#"{"format":"jueony-other-view","version":1,"view":{"mode":"fit_page"}}"#;
    assert!(matches!(
        views.import_startup_view(&current_startup_view, foreign_settings),
        Err(ViewPreferencesError::CorruptSnapshot)
    ));
    let future_settings = br#"{"format":"jueony-startup-view","version":2,"view":{"mode":"fit_page"}}"#;
    assert!(matches!(
        views.import_startup_view(&current_startup_view, future_settings),
        Err(ViewPreferencesError::UnsupportedSchema(2))
    ));
    assert_eq!((saved("workspaces"), saved("macros"), saved("views")), before);
    // A WebView database can contain open documents; the v1 workspace export cannot.
    let tab_export = root.join("workspace-with-tabs.json");
    fs::write(&tab_export, EXPORT).unwrap();
    let approved_digest = WorkspaceStore::preview_legacy_profile(&tab_export).unwrap().sha256;
    let mut tabs: Value = serde_json::from_str(EXPORT).unwrap();
    tabs["state"]["workspaces"][0]["activeDocumentId"] = serde_json::json!("binary");
    tabs["documents"] = serde_json::json!([
        {"id":"binary","workspaceId":"a","name":"story.hwp","dirty":false},
        {"id":"package","workspaceId":"a","name":"story.hwpx","dirty":true}
    ]);
    let tab_bytes = serde_json::to_vec(&tabs).unwrap();
    fs::write(&tab_export, &tab_bytes).unwrap();
    use jueony_editor_native::workspaces::WorkspaceStoreError;
    assert!(matches!(WorkspaceStore::preview_legacy_profile(&tab_export),
        Err(WorkspaceStoreError::InvalidLegacyProfile)));
    let vacant = tempfile::tempdir_in(root).unwrap();
    let mut destination = WorkspaceStore::open(vacant.path()).unwrap();
    assert!(matches!(destination.import_previewed_legacy_profile(&tab_export, &approved_digest),
        Err(WorkspaceStoreError::LegacySourceChanged)));
    assert!(destination.state().workspaces().is_empty());
    assert!(!vacant.path().join("workspaces.json").exists());
    assert_eq!(fs::read(&tab_export).unwrap(), tab_bytes);

    // Version 2 is the export that carries open documents; version 3 is unknown.
    let future_workspace = root.join("workspace-future.json");
    fs::write(&future_workspace, EXPORT.replace("\"exportVersion\":1", "\"exportVersion\":3")).unwrap();
    assert!(matches!(
        WorkspaceStore::preview_legacy_profile(&future_workspace),
        Err(WorkspaceStoreError::UnsupportedLegacyExportVersion(3))
    ));
    assert!(!preview(&future_workspace).status.success());
    assert!(!import(&workspace_file, &root.join("workspaces"), review["sha256"].as_str().unwrap()).status.success());
    let mut future = macro_v1;
    future["schema"] = serde_json::json!(99);
    let future_macro = root.join("macro-future.json");
    fs::write(&future_macro, serde_json::to_vec(&future).unwrap()).unwrap();
    assert!(matches!(MacroStore::preview_definition_export(&future_macro, a.id()), Err(MacroStoreError::UnsupportedSchema(99))));
    let mut unexpected: Value = serde_json::from_str(EXPORT).unwrap();
    unexpected["state"]["credentials"] = serde_json::json!("synthetic-not-a-key");
    let unexpected_file = root.join("workspace-extra.json");
    fs::write(&unexpected_file, serde_json::to_vec(&unexpected).unwrap()).unwrap();
    assert!(!preview(&unexpected_file).status.success());
    assert!(!import(&unexpected_file, &root.join("workspaces"), review["sha256"].as_str().unwrap()).status.success());

    let mut unexpected: Value = serde_json::from_slice(&macro_bytes).unwrap();
    unexpected["definitions"][0]["credentials"] = serde_json::json!("synthetic-not-a-key");
    let unexpected_file = root.join("macro-extra.json");
    fs::write(&unexpected_file, serde_json::to_vec(&unexpected).unwrap()).unwrap();
    assert!(MacroStore::preview_definition_export(&unexpected_file, a.id()).is_err());
    assert!(views.import_startup_view(&views.load().unwrap(),
        br#"{"format":"jueony-startup-view","version":1,"view":{"mode":"fit_page"},"credentials":"synthetic-not-a-key"}"#).is_err());
    assert_eq!(fs::read(root.join("fake-legacy-key-store.bin")).unwrap(), FAKE_KEY_STORE);
    assert_eq!((saved("workspaces"), saved("macros"), saved("views")), before);
    assert_eq!(fs::read(workspace_file).unwrap(), EXPORT.as_bytes());
    assert_eq!(fs::read(macro_file).unwrap(), macro_bytes);
    assert_eq!(fs::read(settings_file).unwrap(), settings);
    verify_native_slot(root);
    let mut child = Command::new(std::env::current_exe().unwrap());
    let name = if verify_dpapi {
        child.arg("--ignored");
        "mixed_legacy_imports_preserve_native_dpapi_slot_after_restart"
    } else {
        "mixed_legacy_imports_preserve_workspace_and_document_selection_after_restart"
    };
    let output = child.args(["--exact", name]).env(CHILD, root).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
    assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
}
