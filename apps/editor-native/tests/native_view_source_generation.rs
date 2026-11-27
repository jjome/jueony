#![cfg(windows)]

use jueony_editor_native::{FileError, open, view_preferences::ViewSourceGeneration};
use std::{fs, path::Path, process::Command};

const ROOT: &str = "JUEONY_N016_SOURCE_GENERATION_ROOT";
const FILTER: &str = "n016_verified_file_generation_survives_process_restart";

#[test]
fn n016_verified_file_generation_survives_process_restart() {
    if let Some(path) = std::env::var_os(ROOT) {
        let path = std::path::PathBuf::from(path);
        for extension in ["hwp", "hwpx"] {
            verify_in_child(&path, extension);
        }
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    for (extension, bytes) in [
        ("hwp", include_bytes!("fixtures/win32-input-field.hwp").as_slice()),
        ("hwpx", include_bytes!("fixtures/win32-input-field.hwpx").as_slice()),
    ] {
        let path = scratch.path().join(format!("source.{extension}"));
        fs::write(&path, bytes).unwrap();
        let mut editor = open();
        let version = editor.open_file(path.clone()).unwrap();
        let original = editor.verified_view_source(version).unwrap();
        fs::write(scratch.path().join(format!("proof-{extension}.json")),
            serde_json::to_vec(&original.generation).unwrap()).unwrap();
        assert_eq!(editor.view_source(version).unwrap(), (original.path, original.content));
        let archived = scratch.path().join(format!("original.{extension}"));
        fs::rename(&path, &archived).unwrap();
        fs::write(&path, bytes).unwrap();
        assert_eq!(editor.verified_view_source(version), Err(FileError::ExternalChange));
        assert_eq!(fs::read(&path).unwrap(), fs::read(&archived).unwrap());
    }

    let child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", FILTER, "--nocapture"])
        .env(ROOT, scratch.path()).output().unwrap();
    let stdout = String::from_utf8_lossy(&child.stdout);
    let stderr = String::from_utf8_lossy(&child.stderr);
    assert!(child.status.success() && stdout.contains("hwp: different generation")
        && stdout.contains("hwpx: different generation"), "{stdout} {stderr}");
}

fn verify_in_child(root: &Path, extension: &str) {
    let path = root.join(format!("source.{extension}"));
    let archived = root.join(format!("original.{extension}"));
    let expected: ViewSourceGeneration = serde_json::from_slice(
        &fs::read(root.join(format!("proof-{extension}.json"))).unwrap(),
    ).unwrap();
    let mut editor = open();
    let version = editor.open_file(path.clone()).unwrap();
    let replacement = editor.verified_view_source(version).unwrap();
    assert_ne!(replacement.generation, expected);

    fs::rename(&path, root.join(format!("replacement.{extension}"))).unwrap();
    fs::rename(&archived, &path).unwrap();
    assert_eq!(editor.verified_view_source(version), Err(FileError::ExternalChange));
    let mut original = open();
    let version = original.open_file(path.clone()).unwrap();
    let restored = original.verified_view_source(version).unwrap();
    assert_eq!(restored.path, replacement.path);
    assert_eq!(restored.content, replacement.content);
    assert_eq!(restored.generation, expected);
    assert_eq!(fs::read(path).unwrap(), fs::read(root.join(format!("replacement.{extension}"))).unwrap());
    println!("{extension}: different generation; original entry reproduced the saved proof");
}
