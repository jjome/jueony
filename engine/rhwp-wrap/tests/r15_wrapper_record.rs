//! R15 (NR-26): the wrapper-only half of the regression record.
//!
//! This crate is built alone, with its own `Cargo.lock`, against the prepared engine named in
//! `Cargo.toml`. The test records that engine's fingerprint and pinned patch-set hash, checks that the
//! patch set equals `engine/patches` of the checkout, and records open, layout, same-format save and
//! reopen, and truncated-copy rejection for every shared document. With `JUEONY_R15_WRAPPER_RECORD` set
//! it writes the record to that new file; `apps/editor-native/tests/r15_regression_record.rs` then reads
//! it and compares it with the editor's real file path on the same documents. Optional:
//! `JUEONY_R15_CORPUS`, `JUEONY_R15_ENGINE_MANIFEST`. The Hangul 2024 column stays a follow-up.

#[path = "r15_support/engine_identity.rs"]
mod engine_identity;

use engine_identity::{
    checkout_patches, compare_layer_records, crate_record, engine_fingerprint_id, engine_record, layer_document,
    layer_record, patch_set_sha256, sha256_hex, shared_documents, signature_format, step, wrapper_layer,
    write_new_json, LayerResult, SHARED_FIXTURES,
};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

fn wrapper_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn repository() -> PathBuf {
    wrapper_root().join("../..")
}

/// The wrapper layer record of the shared documents.
fn wrapper_record() -> Value {
    let engine = engine_record(&wrapper_root(), &repository());
    let documents: Vec<Value> = shared_documents(&repository())
        .iter()
        .map(|document| {
            let sha256 = sha256_hex(&document.bytes);
            let preserved = |sha256: &str| fs::read(&document.path).map(|bytes| sha256_hex(&bytes) == sha256).unwrap_or(false);
            match signature_format(&document.bytes) {
                Some(format) => {
                    let layer = wrapper_layer(&document.bytes, format);
                    layer_document(&document.name, &sha256, format, &layer, preserved(&sha256))
                }
                None => {
                    let layer = LayerResult { pages: None, normal: vec![step("signature", false, "neither HWP nor HWPX".to_owned())], failures: Vec::new() };
                    layer_document(&document.name, &sha256, "unknown", &layer, preserved(&sha256))
                }
            }
        })
        .collect();
    layer_record("wrapper", engine, crate_record(&wrapper_root(), "rhwp-wrap"), documents)
}

#[test]
fn r15_wrapper_record_names_the_pinned_patch_set_and_passes_the_shared_documents() {
    let record = wrapper_record();
    write_new_json("JUEONY_R15_WRAPPER_RECORD", &record);
    let text = serde_json::to_string_pretty(&record).unwrap();

    let engine = &record["engine"];
    assert_eq!(record["engineFingerprintId"], engine["engineFingerprintId"]);
    assert_eq!(
        engine["patchSetMatchesCheckout"], true,
        "the prepared engine was built from another patch set than engine/patches; prepare the engine again:\n{engine}",
    );
    assert_eq!(engine["patchCount"].as_u64(), Some(checkout_patches(&repository()).len() as u64), "{engine}");
    assert!(record["crate"]["lockedEngineVersion"].is_string(), "{}", record["crate"]);
    let documents = record["documents"].as_array().unwrap();
    assert!(documents.len() >= SHARED_FIXTURES.len());
    for document in documents {
        assert_eq!(document["failures"].as_array().map(Vec::len), Some(1), "{document}");
    }
    assert_eq!(record["status"], "LAYER_PASS", "{text}");
    println!(
        "R15 wrapper record: engine {} patch set {} with {} documents, {}",
        record["engineFingerprintId"], engine["patchSetSha256"], documents.len(), record["status"],
    );
}

#[test]
fn r15_patch_set_hash_is_order_free_and_matches_the_shared_vectors() {
    let a = ("a.patch".to_owned(), "a".repeat(64));
    let b = ("b.patch".to_owned(), "B".repeat(64));
    // printf 'a.patch\t<64 a>\nb.patch\t<64 b>\n' | sha256sum
    let expected = "3d2bdc6c9ce1fd95ecb40ca1b687444d2ed84fdd4efc2d8e568983759da22ddb";
    assert_eq!(patch_set_sha256(&[a.clone(), b.clone()]), expected);
    assert_eq!(patch_set_sha256(&[b.clone(), a.clone()]), expected, "the input order does not matter");
    assert_ne!(patch_set_sha256(&[a.clone()]), expected, "a missing patch changes the hash");
    let changed = ("b.patch".to_owned(), "c".repeat(64));
    assert_ne!(patch_set_sha256(&[a.clone(), changed]), expected, "a changed patch changes the hash");
    assert_eq!(patch_set_sha256(&[]), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    assert_eq!(
        engine_fingerprint_id(&"1".repeat(40), &"2".repeat(16), 1, &"3".repeat(64)),
        "c2a8732d87133395c24b5682ce39b402ee819ef3813ad28f4c0ec923457adf65",
    );

    let checkout = checkout_patches(&repository());
    assert!(checkout.len() > 100, "engine/patches was not found");
    assert!(checkout.iter().all(|(name, sha256)| name.ends_with(".patch") && sha256.len() == 64));
}

#[test]
fn r15_wrapper_record_compares_with_itself_and_not_with_another_engine() {
    let record = wrapper_record();
    let mut as_app = record.clone();
    as_app["layer"] = json!("app");
    let same = compare_layer_records(&record, &as_app);
    assert_eq!(same["status"], "R15_LAYERS_AGREE", "{same}");
    assert!(same["documents"].as_array().unwrap().iter().all(|row| row["hancom"] == "후속"));

    let mut other = as_app.clone();
    other["engine"]["patchSetSha256"] = json!("0".repeat(64));
    let differ = compare_layer_records(&record, &other);
    assert_eq!(differ["status"], "R15_LAYERS_DIFFER");
    assert!(differ["problems"].as_array().unwrap().iter().any(|problem| problem.as_str().unwrap().contains("patchSetSha256")), "{differ}");
}
