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
