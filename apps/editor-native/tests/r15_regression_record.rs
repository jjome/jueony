//! R15 (NR-26): one regression record that ties the wrapper, the editor and the engine fingerprint to the
//! pass and fail results of the same documents.
//!
//! Every document is keyed by its SHA-256. The wrapper layer opens, lays out, re-encodes and reopens it
//! through `rhwp-wrap` alone; the editor layer does the same through the public facade and also converts
//! it to the other format. Both layers must reject a truncated copy, the editor must refuse a closed
//! version, and both must report the same page count. The engine identity (fingerprint and pinned
//! patch-set hash) comes from `engine/rhwp-wrap/tests/r15_support/engine_identity.rs`, the same code the
//! wrapper-only test `engine/rhwp-wrap/tests/r15_wrapper_record.rs` uses.
//!
//! The editor's real file path (open the file, save new files in both formats, reopen them, refuse an
//! occupied target, a closed version and a truncated file) is recorded as the app layer record and
//! compared with the wrapper layer on the same documents: always with the wrapper code built into this
//! test, and with the standalone wrapper run when `JUEONY_R15_WRAPPER_RECORD` names its record. Hangul
//! 2024 results are an external follow-up: they are read only when supplied, checked against the same
//! fingerprint and reported apart from the automated status; the comparison rows mark them `후속`.
//!
//! Optional inputs: `JUEONY_R15_CORPUS` (a folder of extra `.hwp`/`.hwpx` files),
//! `JUEONY_R15_HANCOM_N041` and `JUEONY_R15_HANCOM_N042` (Hangul `comparison.json` files),
//! `JUEONY_R15_ENGINE_MANIFEST` (a prepared engine `.jueony-prepared.json`) and
//! `JUEONY_R15_WRAPPER_RECORD` (the standalone wrapper record). Outputs, each a new file:
//! `JUEONY_R15_RECORD`, `JUEONY_R15_APP_RECORD` and `JUEONY_R15_COMPARISON`.
#![cfg(windows)]

#[path = "../../../engine/rhwp-wrap/tests/r15_support/engine_identity.rs"]
mod engine_identity;

use engine_identity::{
    LayerResult, SharedDocument, all_ok, compare_layer_records, crate_record, engine_fingerprint_id, engine_record,
    layer_document, layer_record, read_json, sha256_hex, shared_documents, signature_format, step, truncated,
    wrapper_layer, write_new_json,
};
use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, FileError, Jueony, Paragraph, ReplaceText, TextPosition, TextRange,
    open,
};
use serde_json::{Value, json};
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const BODY_TEXT: &str = "R15 회귀 기록 본문";

fn editor_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn wrapper_root() -> PathBuf {
    editor_root().join("../../engine/rhwp-wrap")
}

fn repository() -> PathBuf {
    editor_root().join("../..")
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

/// The shared tracked fixtures and the `JUEONY_R15_CORPUS` documents, read from disk.
fn disk_samples() -> Vec<Sample> {
    shared_documents(&repository())
        .into_iter()
        .map(|document| Sample { name: document.name, bytes: document.bytes, origin: Some(document.path) })
        .collect()
}

/// Marks a conversion the engine refused with `ContentLoss` before anything was written.
const REFUSED: &str = "refused before writing: ContentLoss";

/// A conversion the engine cannot make without loss is refused with `ContentLoss`. That refusal is a
/// correct result for a real document, so it passes there; an editor-made document must convert.
fn conversion_step(label: &str, outcome: Result<u32, String>, pages: Option<u32>, refusal_allowed: bool) -> Value {
    let refused = outcome.as_ref().err().is_some_and(|error| error == REFUSED);
    let ok = matches!(outcome, Ok(count) if Some(count) == pages) || (refusal_allowed && refused);
    step(label, ok, format!("{outcome:?}"))
}

/// The editor in memory: open, lay out, encode in both formats and reopen, refuse a closed version and a
/// truncated copy.
fn app_layer(editor: &mut Jueony, bytes: &[u8], format: &str, refusal_allowed: bool) -> LayerResult {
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
            for (label, target, may_refuse) in
                [("encode-same-format-and-reopen", same, false), ("encode-other-format-and-reopen", other, refusal_allowed)]
            {
                let reopened = match editor.encode_document(version, target) {
                    Err(DocumentError::ContentLoss) => Err(REFUSED.to_owned()),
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
                result.normal.push(conversion_step(label, reopened, result.pages, may_refuse));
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

/// Opens `path` in a separate reader and returns its page count.
fn reopen_file(reader: &mut Jueony, path: &Path) -> Result<u32, String> {
    let copy = reader.open_file(path.to_path_buf()).map_err(|error| format!("reopen: {error:?}"))?;
    let pages = reader.page_layout(copy, 0..1).map(|layout| layout.total_pages).map_err(|error| format!("{error:?}"));
    let _ = reader.close_document(copy);
    pages
}

/// The editor's real file path for one document copied into `scratch`: open the file, save a new file in
/// the same format and one in the other format, reopen both in a separate reader. Expected failures: an
/// occupied target leaves its bytes, a closed version is not found, a truncated file does not open.
fn app_file_layer(editor: &mut Jueony, reader: &mut Jueony, document: &SharedDocument, format: &str, scratch: &Path, index: usize) -> LayerResult {
    let mut result = LayerResult { pages: None, normal: Vec::new(), failures: Vec::new() };
    let other_extension = if format == "hwp" { "hwpx" } else { "hwp" };
    let source = scratch.join(format!("{index:02}-source.{format}"));
    let same_path = scratch.join(format!("{index:02}-saved.{format}"));
    let other_path = scratch.join(format!("{index:02}-converted.{other_extension}"));
    let truncated_path = scratch.join(format!("{index:02}-truncated.{format}"));
    fs::write(&source, &document.bytes).unwrap();
    match editor.open_file(source.clone()) {
        Err(error) => result.normal.push(step("open-file", false, format!("{error:?}"))),
        Ok(opened) => {
            result.normal.push(step("open-file", true, String::new()));
            match editor.page_layout(opened, 0..1) {
                Ok(layout) => {
                    result.pages = Some(layout.total_pages);
                    result.normal.push(step("layout", true, format!("pages={}", layout.total_pages)));
                }
                Err(error) => result.normal.push(step("layout", false, format!("{error:?}"))),
            }
            let mut current = opened;
            let same = match editor.save_new_file(current, same_path.clone()) {
                Err(error) => Err(format!("save: {error:?}")),
                Ok(receipt) => {
                    current = receipt.version;
                    reopen_file(reader, &same_path)
                }
            };
            result.normal.push(conversion_step("save-new-file-same-format-and-reopen", same, result.pages, false));
            let other = match editor.save_new_file(current, other_path.clone()) {
                Err(FileError::Document(DocumentError::ContentLoss)) if !other_path.exists() => Err(REFUSED.to_owned()),
                Err(error) => Err(format!("save: {error:?}")),
                Ok(receipt) => {
                    current = receipt.version;
                    reopen_file(reader, &other_path)
                }
            };
            result.normal.push(conversion_step("save-new-file-other-format-and-reopen", other, result.pages, true));

            let before = fs::read(&same_path).ok();
            let occupied = editor.save_new_file(current, same_path.clone());
            let kept = before.is_some() && fs::read(&same_path).ok() == before;
            let ok = occupied == Err(FileError::TargetExists) && kept;
            result.failures.push(step("occupied-target-refused", ok, format!("{occupied:?}, target kept {kept}")));
            let closed = editor.close_document(current).and_then(|()| editor.page_layout(current, 0..1).map(|_| ()));
            let ok = closed == Err(DocumentError::DocumentNotFound);
            result.failures.push(step("closed-version-rejected", ok, format!("{closed:?}")));
        }
    }
    fs::write(&truncated_path, truncated(&document.bytes)).unwrap();
    let attempt = catch_unwind(AssertUnwindSafe(|| reader.open_file(truncated_path.clone())));
    let (ok, detail) = match attempt {
        Err(_) => (false, "panicked".to_owned()),
        Ok(Err(error)) => (true, format!("{error:?}")),
        Ok(Ok(version)) => {
            let _ = reader.close_document(version);
            (false, "a truncated file opened".to_owned())
        }
    };
    result.failures.push(step("truncated-file-open-rejected", ok, detail));
    let copied = fs::read(&source).map(|bytes| bytes == document.bytes).unwrap_or(false);
    if !copied {
        result.normal.push(step("source-copy-unchanged", false, source.display().to_string()));
    }
    result
}

/// Whether the file a document came from still has the bytes that were tested.
fn source_unchanged(path: &Path, sha256: &str) -> bool {
    fs::read(path).map(|bytes| sha256_hex(&bytes) == sha256).unwrap_or(false)
}

/// The app layer record: the editor's real file path on the shared documents.
fn app_file_record() -> Value {
    let engine = engine_record(&wrapper_root(), &repository());
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let mut reader = open();
    let documents: Vec<Value> = shared_documents(&repository())
        .iter()
        .enumerate()
        .map(|(index, document)| {
            let sha256 = sha256_hex(&document.bytes);
            let layer = match signature_format(&document.bytes) {
                Some(format) => app_file_layer(&mut editor, &mut reader, document, format, scratch.path(), index),
                None => LayerResult { pages: None, normal: vec![step("signature", false, "neither HWP nor HWPX".to_owned())], failures: Vec::new() },
            };
            let format = signature_format(&document.bytes).unwrap_or("unknown");
            layer_document(&document.name, &sha256, format, &layer, source_unchanged(&document.path, &sha256))
        })
        .collect();
    layer_record("app", engine, crate_record(&editor_root(), env!("CARGO_PKG_NAME")), documents)
}

/// The wrapper layer record of the shared documents, built into this test's binary.
fn in_process_wrapper_record() -> Value {
    let engine = engine_record(&wrapper_root(), &repository());
    let documents: Vec<Value> = shared_documents(&repository())
        .iter()
        .map(|document| {
            let sha256 = sha256_hex(&document.bytes);
            let format = signature_format(&document.bytes).unwrap_or("unknown");
            let layer = wrapper_layer(&document.bytes, format);
            layer_document(&document.name, &sha256, format, &layer, source_unchanged(&document.path, &sha256))
        })
        .collect();
    layer_record("wrapper", engine, crate_record(&wrapper_root(), "rhwp-wrap"), documents)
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
    let app = app_layer(editor, &sample.bytes, format, sample.origin.is_some());
    let preserved = match &sample.origin {
        Some(path) => source_unchanged(path, &sha256),
        None => true,
    };
    document_entry(&sample.name, &sha256, format, wrapper, app, preserved)
}

/// A supplied Hangul result is used only when it names the same engine fingerprint.
fn hancom_entry(result: Option<&Value>, kind: &str, fingerprint: &str) -> Value {
    let Some(result) = result else {
        return json!({ "kind": kind, "status": "NOT_RUN", "reason": "후속: run the Hangul 2024 kit on the same engine fingerprint." });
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
    let engine = engine_record(&wrapper_root(), &repository());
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
    let engine = engine_record(&wrapper_root(), &repository());
    assert!(is_hex(&engine["engineFingerprintId"], 64), "{engine}");
    assert!(is_hex(&engine["commit"], 40), "{engine}");
    assert!(is_hex(&engine["sourceId"], 16), "{engine}");
    assert!(engine["patchCount"].as_u64().is_some_and(|count| count > 0), "{engine}");
    assert!(is_hex(&engine["patchSetSha256"], 64), "{engine}");
    assert_eq!(engine["patchSetMatchesCheckout"], true, "the prepared engine is stale against engine/patches:\n{engine}");
}

#[test]
fn r15_record_ties_wrapper_app_and_engine_to_the_same_documents() {
    let mut samples = synthetic_samples();
    samples.extend(disk_samples());
    let record = regression_record(&samples);
    let text = serde_json::to_string_pretty(&record).unwrap();
    write_new_json("JUEONY_R15_RECORD", &record);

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

    // A lossy conversion refusal passes only for a real document.
    let refusal = || Err(REFUSED.to_owned());
    assert_eq!(conversion_step("other", refusal(), Some(2), true)["ok"], true);
    assert_eq!(conversion_step("other", refusal(), Some(2), false)["ok"], false);
    assert_eq!(conversion_step("other", Err("encode: Unsupported".to_owned()), Some(2), true)["ok"], false);
    assert_eq!(conversion_step("other", Err("save: Document(ContentLoss)".to_owned()), Some(2), true)["ok"], false, "a write before the refusal fails");
    assert_eq!(conversion_step("other", Ok(3), Some(2), true)["ok"], false);
    assert_eq!(conversion_step("other", Ok(2), Some(2), false)["ok"], true);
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

#[test]
fn r15_app_file_path_record_matches_the_wrapper_on_the_same_engine_and_documents() {
    let app = app_file_record();
    write_new_json("JUEONY_R15_APP_RECORD", &app);
    let text = serde_json::to_string_pretty(&app).unwrap();
    assert_eq!(app["engine"]["patchSetMatchesCheckout"], true, "the prepared engine is stale against engine/patches:\n{}", app["engine"]);
    for document in app["documents"].as_array().unwrap() {
        assert_eq!(document["failures"].as_array().map(Vec::len), Some(3), "{document}");
    }
    assert_eq!(app["status"], "LAYER_PASS", "{text}");

    let built_in = compare_layer_records(&in_process_wrapper_record(), &app);
    assert_eq!(built_in["status"], "R15_LAYERS_AGREE", "{built_in}");

    match std::env::var_os("JUEONY_R15_WRAPPER_RECORD") {
        Some(path) => {
            let standalone = read_json(Path::new(&path));
            let comparison = compare_layer_records(&standalone, &app);
            write_new_json("JUEONY_R15_COMPARISON", &comparison);
            assert_eq!(comparison["status"], "R15_LAYERS_AGREE", "{}", serde_json::to_string_pretty(&comparison).unwrap());
            println!(
                "R15 comparison: engine {} patch set {}, {} documents agree between the standalone wrapper and the editor file path; Hangul {}",
                comparison["engineFingerprintId"], comparison["patchSetSha256"], comparison["documents"].as_array().unwrap().len(), comparison["hancomStatus"],
            );
        }
        None => println!(
            "R15 comparison: the standalone wrapper record was not supplied (JUEONY_R15_WRAPPER_RECORD); compared with the built-in wrapper layer only."
        ),
    }
}

#[test]
fn r15_layer_comparison_rejects_another_engine_a_stale_patch_set_or_a_disagreeing_document() {
    let sha = |digit: &str| digit.repeat(64);
    let engine = json!({
        "engineFingerprintId": sha("a"), "patchSetSha256": sha("b"), "sourceManifestSha256": sha("c"),
        "patchSetMatchesCheckout": true,
    });
    let document = |sha256: &str, pages: u32, ok: bool| json!({ "name": format!("{}.hwpx", &sha256[..4]), "sha256": sha256, "format": "hwpx", "pageCount": pages, "ok": ok });
    let record = |layer: &str, documents: Vec<Value>| json!({
        "schema": 1, "kind": "r15-layer-record", "layer": layer, "engineFingerprintId": sha("a"), "engine": engine.clone(),
        "crate": { "lockedEngineVersion": "0.8.7" }, "documents": documents,
    });
    let wrapper = record("wrapper", vec![document(&sha("1"), 2, true), document(&sha("2"), 1, true)]);
    let app = record("app", vec![document(&sha("2"), 1, true), document(&sha("1"), 2, true)]);
    let agree = compare_layer_records(&wrapper, &app);
    assert_eq!(agree["status"], "R15_LAYERS_AGREE", "{agree}");
    assert_eq!(agree["documents"].as_array().unwrap().len(), 2, "documents are joined by SHA-256, not by order");
    assert!(agree["documents"].as_array().unwrap().iter().all(|row| row["hancom"] == "후속"));
    assert_eq!(agree["hancomStatus"], "후속");

    let differs = |app: &Value, needle: &str| {
        let result = compare_layer_records(&wrapper, app);
        assert_eq!(result["status"], "R15_LAYERS_DIFFER", "{needle}: {result}");
        let text = result.to_string();
        assert!(text.contains(needle), "{needle}: {result}");
    };
    let mut other_engine = app.clone();
    other_engine["engine"]["engineFingerprintId"] = json!(sha("d"));
    differs(&other_engine, "engineFingerprintId differs");
    let mut other_patches = app.clone();
    other_patches["engine"]["patchSetSha256"] = json!(sha("e"));
    differs(&other_patches, "patchSetSha256 differs");
    let mut stale = app.clone();
    stale["engine"]["patchSetMatchesCheckout"] = json!(false);
    differs(&stale, "differs from engine/patches");
    let mut other_lock = app.clone();
    other_lock["crate"]["lockedEngineVersion"] = json!("0.8.8");
    differs(&other_lock, "locked engine versions differ");
    let pages = record("app", vec![document(&sha("1"), 3, true), document(&sha("2"), 1, true)]);
    differs(&pages, "\"samePageCount\":false");
    let failed = record("app", vec![document(&sha("1"), 2, false), document(&sha("2"), 1, true)]);
    differs(&failed, "\"disagreements\":[\"1111.hwpx\"]");
    let missing = record("app", vec![document(&sha("1"), 2, true)]);
    differs(&missing, "\"app\":null");
    let swapped = record("wrapper", vec![document(&sha("1"), 2, true), document(&sha("2"), 1, true)]);
    differs(&swapped, "not a schema 1 app layer record");
}
