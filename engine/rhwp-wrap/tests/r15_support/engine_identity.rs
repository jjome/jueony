//! R15 (NR-26): the engine identity and layer records that wrapper-only and editor tests share.
//!
//! `engine/rhwp-wrap/tests/r15_wrapper_record.rs` and `apps/editor-native/tests/r15_regression_record.rs`
//! both include this file with `#[path]`, so the two crates compute the engine fingerprint, the pinned
//! patch-set hash and the wrapper layer with the same code. It compiles under the wrapper's edition 2021
//! and the editor's edition 2024: no let chains, no `gen` identifiers, no unsafe environment writes.
//!
//! * `engineFingerprintId` is the formula the Hangul kits and `scripts/Get-NativeEngineFingerprint.ps1`
//!   share: SHA-256 of `commit LF sourceId LF patchCount LF sourceManifestSha256`.
//! * `patchSetSha256` is SHA-256 of one `name TAB sha256 LF` line per patch of the prepared engine
//!   (`.jueony-prepared.json`), in ordinal name order. `checkoutPatchSetSha256` is the same hash of
//!   `engine/patches/*.patch` in this checkout; the two differ when the pinned engine is stale.
#![allow(dead_code)]

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::panic::catch_unwind;
use std::path::{Path, PathBuf};

pub const LAYER_RECORD_KIND: &str = "r15-layer-record";
pub const COMPARISON_KIND: &str = "r15-layer-comparison";
/// The Hangul 2024 comparison of the same documents is an external follow-up (N041, N042).
pub const HANCOM_FOLLOW_UP: &str = "후속";

/// Tracked documents that both layers read from disk. Existing wrapper and editor tests already save
/// and reopen each of them in its own format.
pub const SHARED_FIXTURES: [&str; 4] = [
    "engine/rhwp-wrap/tests/fixtures/direct-body-rectangle-pair.hwpx",
    "engine/rhwp-wrap/tests/fixtures/g070-equal-long-owned.hwpx",
    "engine/rhwp-wrap/tests/fixtures/g096-unicode.hwp",
    "engine/rhwp-wrap/tests/fixtures/g105-g106-caption-positive.hwp",
];

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn engine_fingerprint_id(commit: &str, source_id: &str, patch_count: usize, manifest_sha256: &str) -> String {
    sha256_hex(format!("{commit}\n{source_id}\n{patch_count}\n{manifest_sha256}").as_bytes())
}

/// SHA-256 of `name TAB sha256 LF` per patch in ordinal name order. The input order does not matter.
pub fn patch_set_sha256(patches: &[(String, String)]) -> String {
    let mut sorted: Vec<(String, String)> =
        patches.iter().map(|(name, sha256)| (name.clone(), sha256.to_ascii_lowercase())).collect();
    sorted.sort();
    let mut text = String::new();
    for (name, sha256) in &sorted {
        text.push_str(name);
        text.push('\t');
        text.push_str(sha256);
        text.push('\n');
    }
    sha256_hex(text.as_bytes())
}

/// `engine/patches/*.patch` of the checkout, hashed from the exact file bytes as the prepare step does.
pub fn checkout_patches(repository: &Path) -> Vec<(String, String)> {
    let folder = repository.join("engine/patches");
    let entries = fs::read_dir(&folder).unwrap_or_else(|error| panic!("{}: {error}", folder.display()));
    let mut patches = Vec::new();
    for entry in entries {
        let path = entry.unwrap().path();
        let is_patch = path.extension().map_or(false, |extension| extension == "patch");
        if is_patch && path.is_file() {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            patches.push((name, sha256_hex(&fs::read(&path).unwrap())));
        }
    }
    patches
}

pub fn read_json(path: &Path) -> Value {
    let bytes = fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let text = String::from_utf8(bytes).unwrap_or_else(|_| panic!("{} is not UTF-8", path.display()));
    serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Writes `value` to the new file named by `variable`, when it is set. An existing file is never replaced.
pub fn write_new_json(variable: &str, value: &Value) {
    let Some(path) = std::env::var_os(variable) else { return };
    let path = PathBuf::from(path);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap_or_else(|error| panic!("{variable} {}: {error}", path.display()));
    file.write_all(serde_json::to_string_pretty(value).unwrap().as_bytes()).unwrap();
}

/// The value of `key = "..."` inside the `[package]` table of a Cargo manifest.
pub fn package_field(manifest: &str, key: &str) -> Option<String> {
    let mut in_package = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_package = line == "[package]";
            continue;
        }
        if !in_package {
            continue;
        }
        if let Some((name, value)) = line.split_once('=') {
            if name.trim() == key {
                return Some(value.trim().trim_matches('"').to_owned());
            }
        }
    }
    None
}

/// The version recorded for one package name in a Cargo.lock.
pub fn locked_version(lock: &str, package: &str) -> Option<String> {
    let wanted = format!("name = \"{package}\"");
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line.trim() == wanted {
            let version = lines.next()?.trim().strip_prefix("version = ")?;
            return Some(version.trim_matches('"').to_owned());
        }
    }
    None
}

/// The prepared engine manifest Cargo builds the wrapper against: `JUEONY_R15_ENGINE_MANIFEST`, or the
/// `.jueony-prepared.json` beside the `rhwp` path dependency of the wrapper manifest.
pub fn prepared_manifest_path(wrapper_root: &Path) -> PathBuf {
    if let Some(path) = std::env::var_os("JUEONY_R15_ENGINE_MANIFEST") {
        return PathBuf::from(path);
    }
    let manifest = fs::read_to_string(wrapper_root.join("Cargo.toml")).unwrap();
    let line = manifest.lines().map(str::trim).find(|line| line.starts_with("rhwp = ")).expect("the wrapper declares the engine");
    let marker = "path = \"";
    let start = line.find(marker).expect("the engine is a path dependency") + marker.len();
    let end = start + line[start..].find('"').unwrap();
    wrapper_root.join(&line[start..end]).join(".jueony-prepared.json")
}

/// The patch list of a prepared engine manifest as `(name, sha256)`.
pub fn manifest_patches(pin: &Value) -> Vec<(String, String)> {
    pin["patches"]
        .as_array()
        .expect("the prepared engine manifest lists its patches")
        .iter()
        .map(|patch| {
            let name = patch["name"].as_str().expect("patch name").to_owned();
            let sha256 = patch["sha256"].as_str().expect("patch sha256").to_ascii_lowercase();
            (name, sha256)
        })
        .collect()
}

/// The engine identity both layers record. `repository` locates `engine/patches` of this checkout.
pub fn engine_record(wrapper_root: &Path, repository: &Path) -> Value {
    let path = prepared_manifest_path(wrapper_root);
    let bytes = fs::read(&path).unwrap_or_else(|error| panic!("prepared engine manifest {}: {error}", path.display()));
    let pin = read_json(&path);
    let commit = pin["baseCommit"].as_str().expect("baseCommit").to_owned();
    let source_id = pin["sourceId"].as_str().expect("sourceId").to_owned();
    let patches = manifest_patches(&pin);
    let manifest_sha256 = sha256_hex(&bytes);
    let fingerprint = engine_fingerprint_id(&commit, &source_id, patches.len(), &manifest_sha256);
    let pinned = patch_set_sha256(&patches);
    let checkout = patch_set_sha256(&checkout_patches(repository));
    let matches_checkout = pinned == checkout;
    json!({
        "engineFingerprintId": fingerprint,
        "commit": commit,
        "sourceId": source_id,
        "patchCount": patches.len(),
        "sourceManifestSha256": manifest_sha256,
        "patchSetSha256": pinned,
        "checkoutPatchSetSha256": checkout,
        "patchSetMatchesCheckout": matches_checkout,
    })
}

pub fn crate_record(directory: &Path, name: &str) -> Value {
    let manifest = fs::read_to_string(directory.join("Cargo.toml")).unwrap();
    let lock = fs::read_to_string(directory.join("Cargo.lock")).unwrap();
    json!({
        "crate": name,
        "version": package_field(&manifest, "version"),
        "manifestSha256": sha256_hex(manifest.as_bytes()),
        "cargoLockSha256": sha256_hex(lock.as_bytes()),
        "lockedEngineVersion": locked_version(&lock, "rhwp"),
    })
}

/// One document both layers read from disk.
pub struct SharedDocument {
    pub name: String,
    pub path: PathBuf,
    pub bytes: Vec<u8>,
}

/// [`SHARED_FIXTURES`] and then every `.hwp`/`.hwpx` file of `JUEONY_R15_CORPUS`, sorted by file name.
pub fn shared_documents(repository: &Path) -> Vec<SharedDocument> {
    let mut documents: Vec<SharedDocument> = SHARED_FIXTURES
        .iter()
        .map(|relative| {
            let path = repository.join(relative);
            let bytes = fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            SharedDocument { name: path.file_name().unwrap().to_string_lossy().into_owned(), path, bytes }
        })
        .collect();
    let Some(folder) = std::env::var_os("JUEONY_R15_CORPUS") else { return documents };
    let mut paths: Vec<PathBuf> = fs::read_dir(PathBuf::from(folder))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .map_or(false, |extension| extension.eq_ignore_ascii_case("hwp") || extension.eq_ignore_ascii_case("hwpx"))
        })
        .collect();
    paths.sort();
    for path in paths {
        let bytes = fs::read(&path).unwrap();
        documents.push(SharedDocument { name: format!("corpus/{}", path.file_name().unwrap().to_string_lossy()), path, bytes });
    }
    documents
}

pub fn signature_format(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        Some("hwp")
    } else if bytes.starts_with(b"PK\x03\x04") {
        Some("hwpx")
    } else {
        None
    }
}

/// The first half of a document, at most 512 bytes: a copy every layer must reject.
pub fn truncated(bytes: &[u8]) -> &[u8] {
    &bytes[..(bytes.len() / 2).clamp(1, 512).min(bytes.len())]
}

pub fn step(name: &str, ok: bool, detail: String) -> Value {
    json!({ "step": name, "ok": ok, "detail": detail })
}

pub fn all_ok(steps: &[Value]) -> bool {
    steps.iter().all(|step| step["ok"].as_bool() == Some(true))
}

/// One layer's page count, normal steps and expected-failure steps for one document.
pub struct LayerResult {
    pub pages: Option<u32>,
    pub normal: Vec<Value>,
    pub failures: Vec<Value>,
}

/// The wrapper alone: open, lay out, encode in the same format, reopen, and reject a truncated copy.
pub fn wrapper_layer(bytes: &[u8], format: &str) -> LayerResult {
    let mut result = LayerResult { pages: None, normal: Vec::new(), failures: Vec::new() };
    let target = if format == "hwp" { rhwp_wrap::DocumentFormat::Hwp } else { rhwp_wrap::DocumentFormat::Hwpx };
    match rhwp_wrap::open_document(bytes) {
        Err(error) => result.normal.push(step("open", false, format!("{error:?}"))),
        Ok(document) => {
            result.normal.push(step("open", true, String::new()));
            match document.layout(rhwp_wrap::PageRange(0..1)) {
                Ok(layout) => {
                    result.pages = Some(layout.total_pages);
                    result.normal.push(step("layout", true, format!("pages={}", layout.total_pages)));
                }
                Err(error) => result.normal.push(step("layout", false, format!("{error:?}"))),
            }
            let reopened = match document.encode(target) {
                Err(error) => Err(format!("encode: {error:?}")),
                Ok(saved) => match rhwp_wrap::open_document(&saved) {
                    Err(error) => Err(format!("reopen: {error:?}")),
                    Ok(copy) => copy
                        .layout(rhwp_wrap::PageRange(0..1))
                        .map(|layout| layout.total_pages)
                        .map_err(|error| format!("{error:?}")),
                },
            };
            let ok = matches!(reopened, Ok(count) if Some(count) == result.pages);
            result.normal.push(step("encode-same-format-and-reopen", ok, format!("{reopened:?}")));
        }
    }
    let rejected = catch_unwind(|| rhwp_wrap::open_document(truncated(bytes)).is_err());
    let detail = if rejected.is_err() { "panicked".to_owned() } else { String::new() };
    result.failures.push(step("truncated-open-rejected", rejected.unwrap_or(false), detail));
    result
}

/// A layer record entry. A document passes when every step passes, at least one expected failure was
/// tried, a page count was read and the source file is unchanged.
pub fn layer_document(name: &str, sha256: &str, format: &str, layer: &LayerResult, preserved: bool) -> Value {
    let ok = layer.pages.is_some() && preserved && all_ok(&layer.normal) && all_ok(&layer.failures) && !layer.failures.is_empty();
    json!({
        "name": name,
        "sha256": sha256,
        "format": format,
        "pageCount": layer.pages,
        "normal": layer.normal,
        "failures": layer.failures,
        "sourcePreserved": preserved,
        "ok": ok,
    })
}

/// The record one layer writes: its engine identity, its crate and its document results.
pub fn layer_record(layer: &str, engine: Value, crate_info: Value, documents: Vec<Value>) -> Value {
    let failed: Vec<Value> = documents.iter().filter(|document| document["ok"].as_bool() != Some(true)).map(|document| document["name"].clone()).collect();
    let status = if !documents.is_empty() && failed.is_empty() { "LAYER_PASS" } else { "LAYER_FAIL" };
    json!({
        "schema": 1,
        "kind": LAYER_RECORD_KIND,
        "layer": layer,
        "engineFingerprintId": engine["engineFingerprintId"].clone(),
        "engine": engine,
        "crate": crate_info,
        "documents": documents,
        "status": status,
        "failedDocuments": failed,
    })
}

fn is_hex_text(value: &Value, length: usize) -> bool {
    value.as_str().map_or(false, |text| text.len() == length && text.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
}

/// Joins a wrapper-only record and an editor record. They agree when both are layer records of their
/// own layer, both name the same 64-hex engine fingerprint, prepared manifest and pinned patch set, both
/// were built from a patch set equal to `engine/patches`, both lock the same engine version, both list
/// the same documents by SHA-256, and every document passes in both with the same page count. The Hangul
/// column of every row is the follow-up marker.
pub fn compare_layer_records(wrapper: &Value, app: &Value) -> Value {
    let mut problems: Vec<String> = Vec::new();
    for (record, layer) in [(wrapper, "wrapper"), (app, "app")] {
        if record["schema"] != json!(1) || record["kind"] != json!(LAYER_RECORD_KIND) || record["layer"] != json!(layer) {
            problems.push(format!("the {layer} input is not a schema 1 {layer} layer record"));
        }
        if record["engine"]["patchSetMatchesCheckout"] != json!(true) {
            problems.push(format!("the {layer} record was built from a pinned patch set that differs from engine/patches"));
        }
    }
    for field in ["engineFingerprintId", "patchSetSha256", "sourceManifestSha256"] {
        let (left, right) = (&wrapper["engine"][field], &app["engine"][field]);
        if !is_hex_text(left, 64) || !is_hex_text(right, 64) {
            problems.push(format!("engine {field} is missing or not lowercase SHA-256 hex"));
        } else if left != right {
            problems.push(format!("engine {field} differs: wrapper {left}, app {right}"));
        }
    }
    if wrapper["engineFingerprintId"] != wrapper["engine"]["engineFingerprintId"] || app["engineFingerprintId"] != app["engine"]["engineFingerprintId"] {
        problems.push("a record's top-level engineFingerprintId differs from its engine section".to_owned());
    }
    let (wrapper_lock, app_lock) = (&wrapper["crate"]["lockedEngineVersion"], &app["crate"]["lockedEngineVersion"]);
    if !wrapper_lock.is_string() || wrapper_lock != app_lock {
        problems.push(format!("locked engine versions differ: wrapper {wrapper_lock}, app {app_lock}"));
    }

    let empty: Vec<Value> = Vec::new();
    let wrapper_documents: &[Value] = wrapper["documents"].as_array().unwrap_or(&empty).as_slice();
    let app_documents: &[Value] = app["documents"].as_array().unwrap_or(&empty).as_slice();
    let find = |documents: &[Value], sha256: &Value| documents.iter().find(|document| &document["sha256"] == sha256).cloned();
    let mut order: Vec<Value> = Vec::new();
    for document in wrapper_documents.iter().chain(app_documents) {
        if !order.contains(&document["sha256"]) {
            order.push(document["sha256"].clone());
        }
    }
    let mut rows = Vec::new();
    for sha256 in &order {
        let left = find(wrapper_documents, sha256);
        let right = find(app_documents, sha256);
        let named = left.as_ref().or(right.as_ref()).unwrap();
        let summary = |document: &Option<Value>| match document {
            Some(document) => json!({ "ok": document["ok"].clone(), "pageCount": document["pageCount"].clone() }),
            None => Value::Null,
        };
        let both = match (&left, &right) {
            (Some(left), Some(right)) => Some((left, right)),
            _ => None,
        };
        let same_pages = both.map_or(false, |(left, right)| left["pageCount"].is_u64() && left["pageCount"] == right["pageCount"]);
        let ok = same_pages && both.map_or(false, |(left, right)| left["ok"] == json!(true) && right["ok"] == json!(true));
        rows.push(json!({
            "name": named["name"].clone(),
            "sha256": sha256.clone(),
            "format": named["format"].clone(),
            "wrapper": summary(&left),
            "app": summary(&right),
            "samePageCount": same_pages,
            "ok": ok,
            "hancom": HANCOM_FOLLOW_UP,
        }));
    }
    let disagreements: Vec<Value> = rows.iter().filter(|row| row["ok"] != json!(true)).map(|row| row["name"].clone()).collect();
    if rows.is_empty() {
        problems.push("the records list no documents".to_owned());
    }
    let status = if problems.is_empty() && disagreements.is_empty() { "R15_LAYERS_AGREE" } else { "R15_LAYERS_DIFFER" };
    json!({
        "schema": 1,
        "kind": COMPARISON_KIND,
        "engineFingerprintId": wrapper["engine"]["engineFingerprintId"].clone(),
        "patchSetSha256": wrapper["engine"]["patchSetSha256"].clone(),
        "status": status,
        "problems": problems,
        "disagreements": disagreements,
        "documents": rows,
        "hancomStatus": HANCOM_FOLLOW_UP,
        "hancomNote": "한글 2024 비교는 후속: N041·N042 키트 결과를 같은 engineFingerprintId로 따로 기록한다.",
    })
}
