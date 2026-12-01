//! R15 (NR-26): one regression record that ties the wrapper, the editor and the engine fingerprint to the
//! pass and fail results of the same documents.
//!
//! Every document is keyed by its SHA-256. The wrapper layer opens, lays out, re-encodes and reopens it
//! through `rhwp-wrap` alone; the editor layer does the same through the public facade and also converts
//! it to the other format. Both layers must reject a truncated copy, the editor must refuse a closed
//! version, and both must report the same page count. The engine fingerprint is the shared formula used
//! by `scripts/Get-NativeEngineFingerprint.ps1` and the Hangul kits. Hangul 2024 results are an external
//! follow-up: they are read only when supplied, checked against the same fingerprint and reported apart
//! from the automated status.
//!
//! Optional inputs: `JUEONY_R15_CORPUS` (a folder of extra `.hwp`/`.hwpx` files),
//! `JUEONY_R15_HANCOM_N041` and `JUEONY_R15_HANCOM_N042` (Hangul `comparison.json` files),
//! `JUEONY_R15_ENGINE_MANIFEST` (a prepared engine `.jueony-prepared.json`), and `JUEONY_R15_RECORD`
//! (a new file that receives the record).
#![cfg(windows)]

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, Jueony, Paragraph, ReplaceText, TextPosition, TextRange, open,
};
use rhwp_wrap::{DocumentFormat as WrapperFormat, PageRange};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const BODY_TEXT: &str = "R15 회귀 기록 본문";

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn editor_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn wrapper_root() -> PathBuf {
    editor_root().join("../../engine/rhwp-wrap")
}

fn read_json(path: &Path) -> Value {
    let bytes = fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let text = String::from_utf8(bytes).unwrap();
    serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap()
}

/// The shared engine fingerprint: SHA-256 of `commit LF sourceId LF patchCount LF sourceManifestSha256`.
fn engine_fingerprint_id(commit: &str, source_id: &str, patch_count: usize, manifest_sha256: &str) -> String {
    sha256_hex(format!("{commit}\n{source_id}\n{patch_count}\n{manifest_sha256}").as_bytes())
}

/// The value of `key = "..."` inside the `[package]` table of a Cargo manifest.
fn package_field(manifest: &str, key: &str) -> Option<String> {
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

/// The prepared engine manifest that Cargo builds the wrapper against.
fn engine_manifest_path() -> PathBuf {
    if let Some(path) = std::env::var_os("JUEONY_R15_ENGINE_MANIFEST") {
        return PathBuf::from(path);
    }
    let manifest = fs::read_to_string(wrapper_root().join("Cargo.toml")).unwrap();
    let line = manifest.lines().map(str::trim).find(|line| line.starts_with("rhwp = ")).expect("the wrapper declares the engine");
    let marker = "path = \"";
    let start = line.find(marker).expect("the engine is a path dependency") + marker.len();
    let end = start + line[start..].find('"').unwrap();
    wrapper_root().join(&line[start..end]).join(".jueony-prepared.json")
}

fn engine_record() -> Value {
    let path = engine_manifest_path();
    let bytes = fs::read(&path).unwrap_or_else(|error| panic!("prepared engine manifest {}: {error}", path.display()));
    let pin = read_json(&path);
    let commit = pin["baseCommit"].as_str().expect("baseCommit").to_owned();
    let source_id = pin["sourceId"].as_str().expect("sourceId").to_owned();
    let patch_count = pin["patches"].as_array().expect("patches").len();
    let manifest_sha256 = sha256_hex(&bytes);
    json!({
        "engineFingerprintId": engine_fingerprint_id(&commit, &source_id, patch_count, &manifest_sha256),
        "commit": commit,
        "sourceId": source_id,
        "patchCount": patch_count,
        "sourceManifestSha256": manifest_sha256,
    })
}

/// The version recorded for one package name in a Cargo.lock.
fn locked_version(lock: &str, package: &str) -> Option<String> {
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

fn crate_record(directory: &Path, name: &str) -> Value {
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

struct Sample {
    name: String,
    bytes: Vec<u8>,
    origin: Option<PathBuf>,
}

fn push_both_formats(editor: &Jueony, name: &str, version: DocumentVersion, samples: &mut Vec<Sample>) {
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let bytes = editor.encode_document(version, format).unwrap();
        samples.push(Sample { name: format!("{name}.{extension}"), bytes, origin: None });
    }
}

/// Blank, one body paragraph and many paragraphs, each saved as HWP and HWPX by the editor.
fn synthetic_samples() -> Vec<Sample> {
    let mut editor = open();
    let mut samples = Vec::new();
    let blank = editor.create_document().unwrap();
    push_both_formats(&editor, "blank", blank, &mut samples);
    let body = editor
        .replace_text(ReplaceText { version: blank, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: BODY_TEXT })
        .unwrap();
    push_both_formats(&editor, "body", body, &mut samples);
    let mut version = body;
    let mut caret = TextPosition { paragraph: BODY, byte: BODY_TEXT.len() };
    for _ in 0..60 {
        let receipt = editor.split_paragraph(version, caret).unwrap();
        version = receipt.version;
        caret = receipt.caret;
    }
    push_both_formats(&editor, "paragraphs", version, &mut samples);
    samples
}

/// Extra documents from `JUEONY_R15_CORPUS`, sorted by file name.
fn corpus_samples() -> Vec<Sample> {
    let Some(folder) = std::env::var_os("JUEONY_R15_CORPUS") else { return Vec::new() };
    let mut paths: Vec<PathBuf> = fs::read_dir(PathBuf::from(folder))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("hwp") || extension.eq_ignore_ascii_case("hwpx"))
        })
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| Sample {
            name: path.file_name().unwrap().to_string_lossy().into_owned(),
            bytes: fs::read(&path).unwrap(),
            origin: Some(path),
        })
        .collect()
}

fn signature_format(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        Some("hwp")
    } else if bytes.starts_with(b"PK\x03\x04") {
        Some("hwpx")
    } else {
        None
    }
}

fn truncated(bytes: &[u8]) -> &[u8] {
    &bytes[..(bytes.len() / 2).clamp(1, 512).min(bytes.len())]
}

fn step(name: &str, ok: bool, detail: String) -> Value {
    json!({ "step": name, "ok": ok, "detail": detail })
}

fn all_ok(steps: &[Value]) -> bool {
    steps.iter().all(|step| step["ok"].as_bool() == Some(true))
}

/// One layer's page count, normal steps and expected-failure steps.
struct LayerResult {
    pages: Option<u32>,
    normal: Vec<Value>,
    failures: Vec<Value>,
}

fn wrapper_layer(bytes: &[u8], format: &str) -> LayerResult {
    let mut result = LayerResult { pages: None, normal: Vec::new(), failures: Vec::new() };
    let target = if format == "hwp" { WrapperFormat::Hwp } else { WrapperFormat::Hwpx };
    match rhwp_wrap::open_document(bytes) {
        Err(error) => result.normal.push(step("open", false, format!("{error:?}"))),
        Ok(document) => {
            result.normal.push(step("open", true, String::new()));
            match document.layout(PageRange(0..1)) {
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
                    Ok(copy) => copy.layout(PageRange(0..1)).map(|layout| layout.total_pages).map_err(|error| format!("{error:?}")),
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

fn app_layer(editor: &mut Jueony, bytes: &[u8], format: &str) -> LayerResult {
    let mut result = LayerResult { pages: None, normal: Vec::new(), failures: Vec::new() };
    let (same, other) = if format == "hwp" {
        (DocumentFormat::Hwp, DocumentFormat::Hwpx)
    } else {
        (DocumentFormat::Hwpx, DocumentFormat::Hwp)
    };
    match editor.open_document(bytes) {
        Err(error) => result.normal.push(step("open", false, format!("{error:?}"))),
        Ok(version) => {
            result.normal.push(step("open", true, String::new()));
            match editor.page_layout(version, 0..1) {
                Ok(layout) => {
                    result.pages = Some(layout.total_pages);
                    result.normal.push(step("layout", true, format!("pages={}", layout.total_pages)));
                }
                Err(error) => result.normal.push(step("layout", false, format!("{error:?}"))),
            }
            for (label, target) in [("encode-same-format-and-reopen", same), ("encode-other-format-and-reopen", other)] {
                let reopened = match editor.encode_document(version, target) {
                    Err(error) => Err(format!("encode: {error:?}")),
                    Ok(saved) => match editor.open_document(&saved) {
                        Err(error) => Err(format!("reopen: {error:?}")),
                        Ok(copy) => {
                            let again = editor.page_layout(copy, 0..1).map(|layout| layout.total_pages).map_err(|error| format!("{error:?}"));
                            let _ = editor.close_document(copy);
                            again
                        }
                    },
                };
                let ok = matches!(reopened, Ok(count) if Some(count) == result.pages);
                result.normal.push(step(label, ok, format!("{reopened:?}")));
            }
            let closed = editor.close_document(version).and_then(|()| editor.page_layout(version, 0..1).map(|_| ()));
            let ok = closed == Err(DocumentError::DocumentNotFound);
            result.failures.push(step("closed-version-rejected", ok, format!("{closed:?}")));
        }
    }
    let attempt = catch_unwind(AssertUnwindSafe(|| editor.open_document(truncated(bytes))));
    let (ok, detail) = match attempt {
        Err(_) => (false, "panicked".to_owned()),
        Ok(Err(error)) => (true, format!("{error:?}")),
        Ok(Ok(version)) => {
            let _ = editor.close_document(version);
            (false, "a truncated copy opened".to_owned())
        }
    };
    result.failures.push(step("truncated-open-rejected", ok, detail));
    result
}

/// The record entry of one document. Both layers must pass every step and agree on the page count.
fn document_entry(name: &str, sha256: &str, format: &str, wrapper: LayerResult, app: LayerResult, preserved: bool) -> Value {
    let same_pages = wrapper.pages.is_some() && wrapper.pages == app.pages;
    let ok = same_pages
        && preserved
        && all_ok(&wrapper.normal)
        && all_ok(&wrapper.failures)
        && all_ok(&app.normal)
        && all_ok(&app.failures)
        && !wrapper.failures.is_empty()
        && !app.failures.is_empty();
    json!({
        "name": name,
        "sha256": sha256,
        "format": format,
        "wrapper": { "pageCount": wrapper.pages, "normal": wrapper.normal, "failures": wrapper.failures },
        "app": { "pageCount": app.pages, "normal": app.normal, "failures": app.failures },
        "samePageCount": same_pages,
        "sourcePreserved": preserved,
        "ok": ok,
    })
}

fn document_result(editor: &mut Jueony, sample: &Sample) -> Value {
    let sha256 = sha256_hex(&sample.bytes);
    let Some(format) = signature_format(&sample.bytes) else {
        let failed = LayerResult { pages: None, normal: vec![step("signature", false, "neither HWP nor HWPX".to_owned())], failures: Vec::new() };
        let app = LayerResult { pages: None, normal: Vec::new(), failures: Vec::new() };
        return document_entry(&sample.name, &sha256, "unknown", failed, app, true);
    };
    let wrapper = wrapper_layer(&sample.bytes, format);
    let app = app_layer(editor, &sample.bytes, format);
    let preserved = match &sample.origin {
        Some(path) => fs::read(path).map(|bytes| sha256_hex(&bytes) == sha256).unwrap_or(false),
        None => true,
    };
    document_entry(&sample.name, &sha256, format, wrapper, app, preserved)
}

/// A supplied Hangul result is used only when it names the same engine fingerprint.
fn hancom_entry(result: Option<&Value>, kind: &str, fingerprint: &str) -> Value {
    let Some(result) = result else {
        return json!({ "kind": kind, "status": "NOT_RUN", "reason": "External follow-up: run the Hangul 2024 kit." });
    };
    if result["schema"] != json!(1) || result["kind"] != json!(kind) {
        return json!({ "kind": kind, "status": "FINGERPRINT_MISMATCH", "reason": format!("Not a schema 1 {kind} result.") });
    }
    if result["engineFingerprintId"].as_str() != Some(fingerprint) {
        return json!({ "kind": kind, "status": "FINGERPRINT_MISMATCH", "reason": "The Hangul result names another engine fingerprint." });
    }
    let status = match result["status"].as_str() {
        Some(status @ ("HANCOM_AUDIT_PASS" | "HANCOM_AUDIT_DIFF" | "HANCOM_AUDIT_FAIL" | "NOT_RUN")) => status,
        _ => "HANCOM_AUDIT_FAIL",
    };
    json!({ "kind": kind, "status": status, "hancom": result["hancom"].clone() })
}

fn hancom_status(entries: &[Value]) -> &'static str {
    for candidate in ["FINGERPRINT_MISMATCH", "HANCOM_AUDIT_FAIL", "HANCOM_AUDIT_DIFF", "NOT_RUN"] {
        if entries.iter().any(|entry| entry["status"] == candidate) {
            return candidate;
        }
    }
    "HANCOM_AUDIT_PASS"
}

/// The automated status depends on the documents alone; Hangul results are reported beside it.
fn assemble_record(engine: Value, wrapper: Value, app: Value, documents: Vec<Value>, hancom: Vec<Value>) -> Value {
    let failures: Vec<Value> = documents.iter().filter(|document| document["ok"].as_bool() != Some(true)).map(|document| document["name"].clone()).collect();
    let automated = if !documents.is_empty() && failures.is_empty() { "AUTOMATED_PASS" } else { "AUTOMATED_FAIL" };
    json!({
        "schema": 1,
        "kind": "r15-regression-record",
        "engineFingerprintId": engine["engineFingerprintId"].clone(),
        "engine": engine,
        "wrapper": wrapper,
        "app": app,
        "documents": documents,
        "automatedStatus": automated,
        "automatedFailures": failures,
        "hancomStatus": hancom_status(&hancom),
        "hancom": hancom,
    })
}

fn optional_hancom(variable: &str) -> Option<Value> {
    std::env::var_os(variable).map(|path| read_json(Path::new(&path)))
}

fn regression_record(samples: &[Sample]) -> Value {
    let engine = engine_record();
    let fingerprint = engine["engineFingerprintId"].as_str().unwrap().to_owned();
    let mut editor = open();
    let documents: Vec<Value> = samples.iter().map(|sample| document_result(&mut editor, sample)).collect();
    let n041 = optional_hancom("JUEONY_R15_HANCOM_N041");
    let n042 = optional_hancom("JUEONY_R15_HANCOM_N042");
    let hancom = vec![
        hancom_entry(n041.as_ref(), "n041-roundtrip", &fingerprint),
        hancom_entry(n042.as_ref(), "n042-print", &fingerprint),
    ];
    let wrapper = crate_record(&wrapper_root(), "rhwp-wrap");
    let app = crate_record(&editor_root(), env!("CARGO_PKG_NAME"));
    assemble_record(engine, wrapper, app, documents, hancom)
}

fn is_hex(value: &Value, length: usize) -> bool {
    value.as_str().is_some_and(|text| text.len() == length && text.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
}

#[test]
fn r15_engine_fingerprint_formula_matches_the_shared_vectors() {
    assert_eq!(
        engine_fingerprint_id(&"1".repeat(40), &"2".repeat(16), 1, &"3".repeat(64)),
        "c2a8732d87133395c24b5682ce39b402ee819ef3813ad28f4c0ec923457adf65",
    );
    assert_eq!(
        engine_fingerprint_id("abcdef0123456789abcdef0123456789abcdef01", "0123456789abcdef", 256, &"ab".repeat(32)),
        "51cd84e998f4d4e8742239f830453bc1dc9de8fccf2d4038d73c23fa0a57dcb0",
    );
    let engine = engine_record();
    assert!(is_hex(&engine["engineFingerprintId"], 64), "{engine}");
    assert!(is_hex(&engine["commit"], 40), "{engine}");
    assert!(is_hex(&engine["sourceId"], 16), "{engine}");
    assert!(engine["patchCount"].as_u64().is_some_and(|count| count > 0), "{engine}");
}

#[test]
fn r15_record_ties_wrapper_app_and_engine_to_the_same_documents() {
    let mut samples = synthetic_samples();
    samples.extend(corpus_samples());
    let record = regression_record(&samples);
    let text = serde_json::to_string_pretty(&record).unwrap();
    if let Some(path) = std::env::var_os("JUEONY_R15_RECORD") {
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(PathBuf::from(path)).unwrap();
        file.write_all(text.as_bytes()).unwrap();
    }

    assert_eq!(record["engineFingerprintId"], record["engine"]["engineFingerprintId"]);
    assert_eq!(record["app"]["version"], env!("CARGO_PKG_VERSION"));
    assert!(is_hex(&record["wrapper"]["cargoLockSha256"], 64));
    assert!(is_hex(&record["app"]["cargoLockSha256"], 64));
    assert_eq!(record["wrapper"]["lockedEngineVersion"], record["app"]["lockedEngineVersion"]);
    let documents = record["documents"].as_array().unwrap();
    assert_eq!(documents.len(), samples.len());
    for (document, sample) in documents.iter().zip(&samples) {
        assert_eq!(document["sha256"], sha256_hex(&sample.bytes));
        assert_eq!(document["wrapper"]["pageCount"], document["app"]["pageCount"], "{document}");
        assert!(document["wrapper"]["failures"].as_array().is_some_and(|steps| !steps.is_empty()));
        assert!(document["app"]["failures"].as_array().is_some_and(|steps| steps.len() == 2));
    }
    if std::env::var_os("JUEONY_R15_HANCOM_N041").is_none() && std::env::var_os("JUEONY_R15_HANCOM_N042").is_none() {
        assert_eq!(record["hancomStatus"], "NOT_RUN");
    }
    assert_eq!(record["automatedStatus"], "AUTOMATED_PASS", "{text}");
    println!(
        "R15 record: engine {} with {} documents, automated {}, Hangul {}",
        record["engineFingerprintId"], documents.len(), record["automatedStatus"], record["hancomStatus"],
    );
}

#[test]
fn r15_record_fails_a_document_on_layer_disagreement_or_an_accepted_bad_input() {
    let pass = |pages: u32| LayerResult {
        pages: Some(pages),
        normal: vec![step("open", true, String::new())],
        failures: vec![step("truncated-open-rejected", true, String::new())],
    };
    let good = document_entry("a.hwp", &"0".repeat(64), "hwp", pass(2), pass(2), true);
    assert_eq!(good["ok"], true);
    let disagreement = document_entry("a.hwp", &"0".repeat(64), "hwp", pass(2), pass(1), true);
    assert_eq!((disagreement["ok"].clone(), disagreement["samePageCount"].clone()), (json!(false), json!(false)));
    let mut accepted = pass(2);
    accepted.failures = vec![step("truncated-open-rejected", false, "a truncated copy opened".to_owned())];
    assert_eq!(document_entry("a.hwp", &"0".repeat(64), "hwp", pass(2), accepted, true)["ok"], false);
    let mut untested = pass(2);
    untested.failures.clear();
    assert_eq!(document_entry("a.hwp", &"0".repeat(64), "hwp", untested, pass(2), true)["ok"], false);
    assert_eq!(document_entry("a.hwp", &"0".repeat(64), "hwp", pass(2), pass(2), false)["ok"], false);

    let record = assemble_record(json!({ "engineFingerprintId": "f" }), json!({}), json!({}), vec![good, disagreement], Vec::new());
    assert_eq!(record["automatedStatus"], "AUTOMATED_FAIL");
    assert_eq!(record["automatedFailures"], json!(["a.hwp"]));
    let empty = assemble_record(json!({ "engineFingerprintId": "f" }), json!({}), json!({}), Vec::new(), Vec::new());
    assert_eq!(empty["automatedStatus"], "AUTOMATED_FAIL", "a record without documents proves nothing");
}

#[test]
fn r15_hangul_results_are_reported_apart_and_only_for_the_same_fingerprint() {
    let fingerprint = "a".repeat(64);
    let result = |kind: &str, id: &str, status: &str| {
        json!({ "schema": 1, "kind": kind, "engineFingerprintId": id, "status": status, "hancom": { "version": "13.0" } })
    };
    assert_eq!(hancom_entry(None, "n041-roundtrip", &fingerprint)["status"], "NOT_RUN");
    let diff = result("n041-roundtrip", &fingerprint, "HANCOM_AUDIT_DIFF");
    assert_eq!(hancom_entry(Some(&diff), "n041-roundtrip", &fingerprint)["status"], "HANCOM_AUDIT_DIFF");
    let other_engine = result("n041-roundtrip", &"b".repeat(64), "HANCOM_AUDIT_PASS");
    assert_eq!(hancom_entry(Some(&other_engine), "n041-roundtrip", &fingerprint)["status"], "FINGERPRINT_MISMATCH");
    let other_kind = result("n042-print", &fingerprint, "HANCOM_AUDIT_PASS");
    assert_eq!(hancom_entry(Some(&other_kind), "n041-roundtrip", &fingerprint)["status"], "FINGERPRINT_MISMATCH");
    let unknown = result("n042-print", &fingerprint, "LOOKS_FINE");
    assert_eq!(hancom_entry(Some(&unknown), "n042-print", &fingerprint)["status"], "HANCOM_AUDIT_FAIL");

    let entry = |status: &str| json!({ "status": status });
    assert_eq!(hancom_status(&[entry("HANCOM_AUDIT_PASS"), entry("HANCOM_AUDIT_PASS")]), "HANCOM_AUDIT_PASS");
    assert_eq!(hancom_status(&[entry("HANCOM_AUDIT_PASS"), entry("NOT_RUN")]), "NOT_RUN");
    assert_eq!(hancom_status(&[entry("HANCOM_AUDIT_DIFF"), entry("NOT_RUN")]), "HANCOM_AUDIT_DIFF");
    assert_eq!(hancom_status(&[entry("HANCOM_AUDIT_FAIL"), entry("FINGERPRINT_MISMATCH")]), "FINGERPRINT_MISMATCH");

    let passing = document_entry(
        "a.hwpx", &"0".repeat(64), "hwpx",
        LayerResult { pages: Some(1), normal: vec![step("open", true, String::new())], failures: vec![step("truncated-open-rejected", true, String::new())] },
        LayerResult { pages: Some(1), normal: vec![step("open", true, String::new())], failures: vec![step("truncated-open-rejected", true, String::new())] },
        true,
    );
    let failing_hangul = vec![hancom_entry(Some(&result("n041-roundtrip", &fingerprint, "HANCOM_AUDIT_FAIL")), "n041-roundtrip", &fingerprint)];
    let record = assemble_record(json!({ "engineFingerprintId": fingerprint.clone() }), json!({}), json!({}), vec![passing], failing_hangul);
    assert_eq!(record["automatedStatus"], "AUTOMATED_PASS");
    assert_eq!(record["hancomStatus"], "HANCOM_AUDIT_FAIL");
}
