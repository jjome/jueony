//! R15 (NR-26): the change-impact map names every editor and wrapper test target on disk.
//!
//! Cargo discovers an integration test for each `tests/<name>.rs` and `tests/<name>/main.rs`, and a
//! binary for each `src/bin/<name>.rs` and `src/bin/<name>/main.rs`. Each integration test must be
//! listed in exactly one `cargo-test` target of `scripts/native-verification/change-impact-map.json`,
//! and each binary with unit tests must be listed in a target's `bins`, so a change selects it. Every
//! test or binary the map names must exist.
#![cfg(windows)]

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const MANIFESTS: [&str; 2] = ["apps/editor-native/Cargo.toml", "engine/rhwp-wrap/Cargo.toml"];
const MAIN_BINARY: &str = "jueony-editor-native";

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn impact_map() -> Value {
    let path = repository().join("scripts/native-verification/change-impact-map.json");
    let text = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap()
}

fn crate_directory(manifest: &str) -> PathBuf {
    repository().join(Path::new(manifest).parent().unwrap())
}

/// `(manifest, "test" | "bin", name) -> target ids` for every name a `cargo-test` target lists.
fn mapped(map: &Value) -> BTreeMap<(String, &'static str, String), Vec<String>> {
    let mut names: BTreeMap<(String, &'static str, String), Vec<String>> = BTreeMap::new();
    for (id, target) in map["targets"].as_object().expect("targets").iter() {
        if target["kind"] != "cargo-test" {
            continue;
        }
        let manifest = target["manifest"].as_str().expect("manifest").to_owned();
        for (field, kind) in [("tests", "test"), ("bins", "bin")] {
            for name in target[field].as_array().into_iter().flatten() {
                let name = name.as_str().expect("target name").to_owned();
                names.entry((manifest.clone(), kind, name)).or_default().push(id.clone());
            }
        }
    }
    names
}

/// The integration tests of one crate and its binaries that contain unit tests.
fn discovered(manifest: &str) -> BTreeSet<(String, &'static str, String)> {
    let mut found = BTreeSet::new();
    for (directory, kind) in [("tests", "test"), ("src/bin", "bin")] {
        let Ok(entries) = fs::read_dir(crate_directory(manifest).join(directory)) else { continue };
        for entry in entries {
            let path = entry.unwrap().path();
            let (name, source) = if path.is_dir() {
                let main = path.join("main.rs");
                if !main.is_file() {
                    continue;
                }
                (path.file_name().unwrap().to_string_lossy().into_owned(), main)
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                (path.file_stem().unwrap().to_string_lossy().into_owned(), path.clone())
            } else {
                continue;
            };
            if kind == "bin" && !fs::read_to_string(&source).unwrap().contains("#[test]") {
                continue;
            }
            found.insert((manifest.to_owned(), kind, name));
        }
    }
    found
}

fn exists(manifest: &str, kind: &str, name: &str) -> bool {
    let directory = crate_directory(manifest);
    match kind {
        "test" => directory.join(format!("tests/{name}.rs")).is_file() || directory.join(format!("tests/{name}/main.rs")).is_file(),
        _ => {
            name == MAIN_BINARY
                || directory.join(format!("src/bin/{name}.rs")).is_file()
                || directory.join(format!("src/bin/{name}/main.rs")).is_file()
        }
    }
}

#[test]
fn r15_every_test_target_on_disk_is_in_the_change_impact_map() {
    let mapped = mapped(&impact_map());
    let mut missing = Vec::new();
    let mut total = 0;
    for manifest in MANIFESTS {
        for target in discovered(manifest) {
            total += 1;
            if !mapped.contains_key(&target) {
                missing.push(format!("{} {} {}", target.0, target.1, target.2));
            }
        }
    }
    assert!(total > 100, "the test targets were not found");
    assert!(
        missing.is_empty(),
        "add these test targets to a cargo-test target in scripts/native-verification/change-impact-map.json:\n{}",
        missing.join("\n"),
    );
}

#[test]
fn r15_every_mapped_test_target_exists_and_tests_have_one_group() {
    let mut stale = Vec::new();
    let mut repeated = Vec::new();
    for ((manifest, kind, name), targets) in mapped(&impact_map()) {
        if !exists(&manifest, kind, &name) {
            stale.push(format!("{manifest} {kind} {name} (named by {})", targets.join(", ")));
        }
        if kind == "test" && targets.len() > 1 {
            repeated.push(format!("{manifest} test {name} in {}", targets.join(", ")));
        }
    }
    assert!(stale.is_empty(), "the change-impact map names test targets that do not exist:\n{}", stale.join("\n"));
    assert!(repeated.is_empty(), "an integration test belongs to one group:\n{}", repeated.join("\n"));
}

#[test]
fn r15_map_check_reads_tests_and_binaries_from_targets() {
    let map: Value = serde_json::json!({
        "targets": {
            "unit": { "kind": "cargo-test", "manifest": "apps/editor-native/Cargo.toml", "tests": [], "bins": ["jueony-doc", MAIN_BINARY] },
            "first": { "kind": "cargo-test", "manifest": "apps/editor-native/Cargo.toml", "tests": ["one"], "bins": [] },
            "second": { "kind": "cargo-test", "manifest": "apps/editor-native/Cargo.toml", "tests": ["one", "two"], "bins": [] },
            "script": { "kind": "script", "script": "scripts/x.ps1", "tests": ["ignored"] },
        }
    });
    let mapped = mapped(&map);
    let editor = "apps/editor-native/Cargo.toml".to_owned();
    assert_eq!(mapped[&(editor.clone(), "test", "one".to_owned())], ["first", "second"]);
    assert_eq!(mapped[&(editor.clone(), "test", "two".to_owned())], ["second"]);
    assert_eq!(mapped[&(editor.clone(), "bin", "jueony-doc".to_owned())], ["unit"]);
    assert!(!mapped.contains_key(&(editor.clone(), "test", "ignored".to_owned())), "script targets are not cargo targets");
    assert!(exists(&editor, "bin", MAIN_BINARY));
    assert!(exists(&editor, "bin", "jueony-doc"));
    assert!(exists(&editor, "test", "r15_change_impact_map"));
    assert!(!exists(&editor, "test", "r15_no_such_target"));
    let editor_targets = discovered(&editor);
    assert!(editor_targets.contains(&(editor.clone(), "test", "r15_change_impact_map".to_owned())));
    assert!(editor_targets.contains(&(editor.clone(), "bin", "jueony-doc".to_owned())));
    assert!(!editor_targets.iter().any(|(_, _, name)| name == "support" || name == "fixtures"), "helper folders are not targets");
}
