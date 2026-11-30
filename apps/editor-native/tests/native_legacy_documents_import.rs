#![cfg(windows)]
//! R14: export version 2 carries the documents each previous-editor workspace
//! had open, their tab order and the active one. Version 1 stays strict.

use std::fs;

use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore, WorkspaceStoreError};
use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange, open};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for chunk in bytes.chunks(3) {
        let quad = (u32::from(chunk[0]) << 16) | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8) | u32::from(*chunk.get(2).unwrap_or(&0));
        for position in 0..4 {
            if position <= chunk.len() {
                text.push(ALPHABET[(quad >> (18 - 6 * position) & 63) as usize] as char);
            } else {
                text.push('=');
            }
        }
    }
    text
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

fn documents() -> (Vec<u8>, Vec<u8>) {
    let mut writer = open();
    let blank = writer.create_document().unwrap();
    let version = writer.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
        replacement: "이전 편집기의 열린 문서 😀",
    }).unwrap();
    (writer.encode_document(version, DocumentFormat::Hwp).unwrap(), writer.encode_document(version, DocumentFormat::Hwpx).unwrap())
}

fn export(hwp: &[u8], hwpx: &[u8]) -> Value {
    json!({
        "format": "jueony-webview-workspace-export",
        "exportVersion": 2,
        "state": {
            "version": 1,
            "activeWorkspaceId": "a",
            "workspaces": [
                { "id": "a", "name": "합성 회계", "activeChatId": "a1", "activeDocumentId": "binary",
                  "documentOrder": ["package", "binary"] },
                { "id": "b", "name": "합성 총무", "activeChatId": "b1" }
            ],
            "chats": [
                { "id": "a1", "workspaceId": "a", "title": "검토", "messages": [{ "id": "m1", "role": "user", "text": "합성 질문" }] },
                { "id": "b1", "workspaceId": "b", "title": "기록", "messages": [] }
            ]
        },
        "documents": [
            { "id": "binary", "workspaceId": "a", "name": "보고서.hwp", "format": "hwp",
              "bytes": base64(hwp), "sha256": sha256(hwp), "dirty": true },
            { "id": "package", "workspaceId": "a", "name": "보고서.hwpx", "format": "hwpx",
              "bytes": base64(hwpx), "sha256": sha256(hwpx) }
        ]
    })
}

#[test]
fn r14_base64_fixture_encoder_matches_known_values() {
    assert_eq!(base64(b""), "");
    assert_eq!(base64(b"f"), "Zg==");
    assert_eq!(base64(b"fo"), "Zm8=");
    assert_eq!(base64(b"foo"), "Zm9v");
    assert_eq!(base64(b"foobar"), "Zm9vYmFy");
}

#[test]
fn r14_version_two_export_imports_open_documents_in_tab_order_with_the_active_one() {
    let scratch = tempfile::tempdir().unwrap();
    let (hwp, hwpx) = documents();
    let source = scratch.path().join("legacy-v2.json");
    let bytes = serde_json::to_vec(&export(&hwp, &hwpx)).unwrap();
    fs::write(&source, &bytes).unwrap();

    let preview = WorkspaceStore::preview_legacy_profile(&source).unwrap();
    assert_eq!(preview.workspaces.len(), 2);
    assert_eq!(WorkspaceStore::preview_legacy_documents(&source).unwrap(), 2);

    let profile = scratch.path().join("profile");
    fs::create_dir(&profile).unwrap();
    let mut store = WorkspaceStore::open(&profile).unwrap();
    let (added, opened) = store.import_previewed_legacy_with_documents(&source, &preview.sha256).unwrap();
    assert!(added);
    let [accounting] = opened.as_slice() else { panic!("only workspace a had open documents") };
    let names: Vec<_> = accounting.documents.iter().map(|document| document.name.as_str()).collect();
    assert_eq!(names, ["보고서.hwpx", "보고서.hwp"]);
    assert_eq!(accounting.active, Some(1));
    assert_eq!(accounting.documents[0].bytes, hwpx);
    assert_eq!(accounting.documents[1].bytes, hwp);
    assert_eq!(accounting.documents[1].format, DocumentFormat::Hwp);
    assert!(accounting.documents[1].dirty && !accounting.documents[0].dirty);
    let state = store.state();
    assert_eq!(state.workspace(accounting.workspace).unwrap().name(), "합성 회계");
    assert_eq!(state.active_workspace(), Some(accounting.workspace));
    assert_eq!(fs::read(&source).unwrap(), bytes);

    // Adding to a profile that already has work keeps its active workspace.
    let existing = scratch.path().join("existing");
    fs::create_dir(&existing).unwrap();
    let mut store = WorkspaceStore::open(&existing).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "현재 업무" }).unwrap();
    let current = store.state().active_workspace().unwrap();
    let (added, opened) = store.import_previewed_legacy_with_documents(&source, &preview.sha256).unwrap();
    assert!(added);
    assert_eq!(store.state().active_workspace(), Some(current));
    assert_ne!(opened[0].workspace, current);
    assert_eq!(store.state().workspace(opened[0].workspace).unwrap().name(), "합성 회계");

    // A changed file after the preview is refused.
    fs::write(&source, serde_json::to_vec(&export(&hwpx, &hwp)).unwrap()).unwrap();
    let mut fresh = WorkspaceStore::open(&scratch.path().join("profile")).unwrap();
    assert!(matches!(fresh.import_previewed_legacy_with_documents(&source, &preview.sha256),
        Err(WorkspaceStoreError::LegacySourceChanged)));
}

#[test]
fn r14_version_two_documents_are_checked_before_anything_is_imported() {
    let scratch = tempfile::tempdir().unwrap();
    let (hwp, hwpx) = documents();
    let cases: Vec<(&str, Box<dyn Fn(&mut Value)>)> = vec![
        ("unknown order id", Box::new(|value| value["state"]["workspaces"][0]["documentOrder"] = json!(["missing"]))),
        ("repeated order id", Box::new(|value| value["state"]["workspaces"][0]["documentOrder"] = json!(["binary", "binary"]))),
        ("active not owned", Box::new(|value| value["state"]["workspaces"][1]["activeDocumentId"] = json!("binary"))),
        ("digest", Box::new(|value| value["documents"][0]["sha256"] = json!("0".repeat(64)))),
        ("uppercase digest", Box::new(|value| {
            let upper = value["documents"][0]["sha256"].as_str().unwrap().to_ascii_uppercase();
            value["documents"][0]["sha256"] = json!(upper);
        })),
        ("format signature", Box::new(|value| value["documents"][0]["format"] = json!("hwpx"))),
        ("base64", Box::new(|value| value["documents"][0]["bytes"] = json!("not base64!"))),
        ("unknown workspace", Box::new(|value| value["documents"][0]["workspaceId"] = json!("z"))),
        ("duplicate id", Box::new(|value| value["documents"][1]["id"] = json!("binary"))),
        ("blank name", Box::new(|value| value["documents"][1]["name"] = json!(" "))),
        ("unknown field", Box::new(|value| value["documents"][0]["path"] = json!("C:\\synthetic.hwp"))),
        ("credentials", Box::new(|value| value["state"]["credentials"] = json!("synthetic-not-a-key"))),
    ];
    for (name, change) in cases {
        let mut value = export(&hwp, &hwpx);
        change(&mut value);
        let source = scratch.path().join(format!("{}.json", name.replace(' ', "-")));
        let bytes = serde_json::to_vec(&value).unwrap();
        fs::write(&source, &bytes).unwrap();
        assert!(matches!(WorkspaceStore::preview_legacy_profile(&source), Err(WorkspaceStoreError::InvalidLegacyProfile)), "{name}");
        assert!(WorkspaceStore::preview_legacy_documents(&source).is_err(), "{name}");
        assert_eq!(fs::read(&source).unwrap(), bytes);
    }

    // Version 1 still refuses document fields, and version 2 without documents imports chats only.
    let mut v1 = export(&hwp, &hwpx);
    v1["exportVersion"] = json!(1);
    let source = scratch.path().join("v1-with-documents.json");
    fs::write(&source, serde_json::to_vec(&v1).unwrap()).unwrap();
    assert!(matches!(WorkspaceStore::preview_legacy_profile(&source), Err(WorkspaceStoreError::InvalidLegacyProfile)));
    let mut bare = export(&hwp, &hwpx);
    bare.as_object_mut().unwrap().remove("documents");
    bare["state"]["workspaces"][0].as_object_mut().unwrap().remove("activeDocumentId");
    bare["state"]["workspaces"][0].as_object_mut().unwrap().remove("documentOrder");
    let source = scratch.path().join("v2-without-documents.json");
    fs::write(&source, serde_json::to_vec(&bare).unwrap()).unwrap();
    assert_eq!(WorkspaceStore::preview_legacy_documents(&source).unwrap(), 0);
    let profile = scratch.path().join("chats-only");
    fs::create_dir(&profile).unwrap();
    let digest = WorkspaceStore::preview_legacy_profile(&source).unwrap().sha256;
    let (added, opened) = WorkspaceStore::open(&profile).unwrap()
        .import_previewed_legacy_with_documents(&source, &digest).unwrap();
    assert!(added && opened.is_empty());
}
