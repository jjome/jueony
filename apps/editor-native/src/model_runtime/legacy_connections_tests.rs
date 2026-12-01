use std::fs;

use windows::{
    Win32::Security::Cryptography::CryptProtectData,
    core::PCWSTR,
};

use super::*;

const OPENAI: ProviderId = ProviderId::OpenAiResponses;
const CLAUDE: ProviderId = ProviderId::AnthropicMessages;
const GEMINI: ProviderId = ProviderId::GeminiGenerateContent;
const CLOVA: ProviderId = ProviderId::HyperClovaChatCompletions;
const OPENAI_KEY: &str = "synthetic-legacy-openai-key-for-r14";
const CLAUDE_KEY: &str = "synthetic-legacy-claude-key-for-r14";
const CLOVA_KEY: &str = "synthetic-legacy-clova-key-for-r14";
const NATIVE_KEY: &str = "synthetic-native-key-kept-for-r14";

/// Protects clear text the way the previous launcher's PowerShell helper did.
fn protect_with(entropy: &[u8], clear: &[u8]) -> Vec<u8> {
    let mut clear = clear.to_vec();
    let mut extra = entropy.to_vec();
    let input = CRYPT_INTEGER_BLOB { cbData: clear.len() as u32, pbData: clear.as_mut_ptr() };
    let entropy = CRYPT_INTEGER_BLOB { cbData: extra.len() as u32, pbData: extra.as_mut_ptr() };
    let mut output = ClearText::default();
    unsafe {
        CryptProtectData(&input, PCWSTR::null(), Some(&entropy), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output.blob)
    }.unwrap();
    // Ciphertext needs no wiping; the guard only releases the allocation.
    let bytes = unsafe { slice::from_raw_parts(output.blob.pbData, output.blob.cbData as usize) }.to_vec();
    bytes
}

fn legacy_file(directory: &Path, clear: &serde_json::Value) -> std::path::PathBuf {
    let path = directory.join(LEGACY_CONNECTIONS_FILE);
    fs::write(&path, protect_with(LEGACY_ENTROPY, clear.to_string().as_bytes())).unwrap();
    path
}

fn record(id: &str, adapter: &str, label: &str, endpoint: &str, key: &str) -> serde_json::Value {
    serde_json::json!({
        "config": { "id": id, "adapterId": adapter, "label": label, "endpoint": endpoint, "modelId": "synthetic-model" },
        "key": key,
    })
}

fn store_in(root: &Path) -> CredentialStore {
    let directory = root.join("ModelCredentials");
    fs::create_dir(&directory).unwrap();
    CredentialStore::open(&directory).unwrap()
}

fn states(preview: &LegacyKeyPreview) -> Vec<LegacyKeyState> {
    preview.entries().iter().map(|entry| entry.state).collect()
}

fn native_key(value: &str) -> ApiKey {
    ApiKey::new(value.to_owned()).unwrap()
}

#[test]
fn legacy_keys_are_previewed_then_copied_into_empty_native_slots_and_the_source_is_preserved() {
    let scratch = tempfile::tempdir().unwrap();
    let source = legacy_file(scratch.path(), &serde_json::json!({
        "version": 1,
        "connections": [
            record("first", "openai-responses", "업무용 OpenAI", "https://api.openai.com/v1", OPENAI_KEY),
            { "config": { "id": "second", "adapterId": "hyperclova", "label": "CLOVA\n검증",
                "endpoint": "https://clovastudio.stream.ntruss.com/testapp/v3/chat-completions",
                "modelId": "HCX-005", "maxOutputTokens": 2048 }, "key": CLOVA_KEY },
        ],
    }));
    let original = fs::read(&source).unwrap();
    assert!(!original.windows(OPENAI_KEY.len()).any(|bytes| bytes == OPENAI_KEY.as_bytes()));

    // The key folder does not exist yet while the user only looks at the preview.
    let preview = preview_legacy_keys(&source, None).unwrap();
    assert_eq!(states(&preview), [LegacyKeyState::Ready(OPENAI), LegacyKeyState::Ready(CLOVA)]);
    assert_eq!(preview.importable(), [OPENAI, CLOVA]);
    assert_eq!(preview.entries()[0].label, "업무용 OpenAI");
    assert_eq!(preview.entries()[1].label, "CLOVA 검증");
    assert_eq!(preview.sha256().len(), 64);
    let shown = format!("{preview:?}");
    assert!(!shown.contains(OPENAI_KEY) && !shown.contains(CLOVA_KEY));
    assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 1);

    let store = store_in(scratch.path());
    let receipt = import_previewed_legacy_keys(&source, &store, &preview).unwrap();
    assert_eq!(receipt, LegacyKeyImportReceipt { imported: vec![OPENAI, CLOVA], ..Default::default() });
    assert_eq!(store.get(OPENAI).unwrap().unwrap().expose(), OPENAI_KEY);
    assert_eq!(store.get(CLOVA).unwrap().unwrap().expose(), CLOVA_KEY);
    assert!(store.get(CLAUDE).unwrap().is_none());
    assert_eq!(fs::read(&source).unwrap(), original);
    for entry in fs::read_dir(scratch.path().join("ModelCredentials")).unwrap() {
        let bytes = fs::read(entry.unwrap().path()).unwrap();
        for key in [OPENAI_KEY, CLOVA_KEY] {
            assert!(!bytes.windows(key.len()).any(|window| window == key.as_bytes()));
        }
    }

    // A second review reports the copied keys as existing and imports nothing.
    let again = preview_legacy_keys(&source, Some(&store)).unwrap();
    assert_eq!(states(&again), [LegacyKeyState::NativeKeyExists(OPENAI), LegacyKeyState::NativeKeyExists(CLOVA)]);
    assert!(again.importable().is_empty());
    assert_eq!(import_previewed_legacy_keys(&source, &store, &again), Err(LegacyKeyError::NothingToImport));
}

#[test]
fn an_existing_native_key_is_never_replaced_by_a_legacy_key() {
    let scratch = tempfile::tempdir().unwrap();
    let source = legacy_file(scratch.path(), &serde_json::json!({
        "version": 1,
        "connections": [
            record("a", "openai-responses", "이전 OpenAI", "https://api.openai.com/v1/responses", OPENAI_KEY),
            record("b", "anthropic", "이전 Claude", "https://API.Anthropic.com:443/v1", CLAUDE_KEY),
        ],
    }));
    let store = store_in(scratch.path());
    store.set(OPENAI, &native_key(NATIVE_KEY)).unwrap();
    let slot = scratch.path().join("ModelCredentials").join("openai-responses.dpapi");
    let native_bytes = fs::read(&slot).unwrap();

    let preview = preview_legacy_keys(&source, Some(&store)).unwrap();
    assert_eq!(states(&preview), [LegacyKeyState::NativeKeyExists(OPENAI), LegacyKeyState::Ready(CLAUDE)]);
    let receipt = import_previewed_legacy_keys(&source, &store, &preview).unwrap();
    assert_eq!(receipt.imported, [CLAUDE]);
    assert_eq!(fs::read(&slot).unwrap(), native_bytes);
    assert_eq!(store.get(OPENAI).unwrap().unwrap().expose(), NATIVE_KEY);
    assert_eq!(store.get(CLAUDE).unwrap().unwrap().expose(), CLAUDE_KEY);

    // The no-replace publish also holds when it is called directly.
    assert!(!store.set_if_absent(OPENAI, &native_key(OPENAI_KEY)).unwrap());
    assert_eq!(fs::read(&slot).unwrap(), native_bytes);

    // A damaged native file still occupies its slot.
    let gemini_slot = scratch.path().join("ModelCredentials").join("gemini-generate-content.dpapi");
    fs::write(&gemini_slot, b"synthetic damaged slot").unwrap();
    let source = legacy_file(scratch.path(), &serde_json::json!({
        "version": 1,
        "connections": [record("g", "gemini", "이전 Gemini", "https://generativelanguage.googleapis.com/v1beta", OPENAI_KEY)],
    }));
    let preview = preview_legacy_keys(&source, Some(&store)).unwrap();
    assert_eq!(states(&preview), [LegacyKeyState::NativeKeyExists(GEMINI)]);
    assert_eq!(fs::read(gemini_slot).unwrap(), b"synthetic damaged slot");
}

#[test]
fn custom_addresses_sign_in_tokens_and_local_connections_are_not_copied() {
    let scratch = tempfile::tempdir().unwrap();
    let refresh = "synthetic-refresh-token-for-r14";
    let source = legacy_file(scratch.path(), &serde_json::json!({
        "version": 1,
        "connections": [
            record("proxy", "openai-responses", "기관 중계", "https://relay.example.invalid/v1", OPENAI_KEY),
            record("lookalike", "anthropic", "유사 주소", "https://api.anthropic.com.example.invalid/v1", CLAUDE_KEY),
            record("userinfo", "anthropic", "계정 포함", "https://api.anthropic.com@example.invalid/v1", CLAUDE_KEY),
            record("plain", "hyperclova", "HTTP", "http://clovastudio.stream.ntruss.com/v3/chat-completions", CLOVA_KEY),
            record("local", "openai-compatible", "로컬", "http://127.0.0.1:11434/v1", "synthetic-local-key"),
            { "config": { "id": "oauth", "adapterId": "gemini", "label": "Google 로그인",
                "endpoint": "https://generativelanguage.googleapis.com/v1beta", "modelId": "synthetic" },
              "oauth": { "binding": "0".repeat(64), "refresh": refresh } },
            record("blank", "gemini", "빈 키", "https://generativelanguage.googleapis.com/v1beta", "has space"),
            { "config": { "id": "keyless", "adapterId": "hyperclova", "label": "",
                "endpoint": "https://clovastudio.stream.ntruss.com/v3/chat-completions", "modelId": "HCX-005" } },
        ],
    }));
    let store = store_in(scratch.path());
    let preview = preview_legacy_keys(&source, Some(&store)).unwrap();
    use LegacyKeyState::*;
    assert_eq!(states(&preview), [
        CustomEndpoint, CustomEndpoint, CustomEndpoint, CustomEndpoint, NoNativeSlot, NeedsGoogleSignIn,
        InvalidKey, InvalidKey,
    ]);
    assert_eq!(preview.entries()[7].label, "(이름 없음)");
    assert!(preview.importable().is_empty());
    assert!(!format!("{preview:?}").contains(refresh));
    assert_eq!(import_previewed_legacy_keys(&source, &store, &preview), Err(LegacyKeyError::NothingToImport));
    assert_eq!(fs::read_dir(scratch.path().join("ModelCredentials")).unwrap().count(), 0);
}

#[test]
fn different_keys_for_one_provider_are_refused_and_identical_keys_are_copied_once() {
    let scratch = tempfile::tempdir().unwrap();
    let store = store_in(scratch.path());
    let source = legacy_file(scratch.path(), &serde_json::json!({
        "version": 1,
        "connections": [
            record("a", "openai-responses", "첫 연결", "https://api.openai.com/v1", OPENAI_KEY),
            record("b", "openai-responses", "둘째 연결", "https://api.openai.com/v1", CLAUDE_KEY),
            record("c", "anthropic", "같은 키 1", "https://api.anthropic.com/v1", CLAUDE_KEY),
            record("d", "anthropic", "같은 키 2", "https://api.anthropic.com/v1/messages", CLAUDE_KEY),
        ],
    }));
    let preview = preview_legacy_keys(&source, Some(&store)).unwrap();
    use LegacyKeyState::*;
    assert_eq!(states(&preview), [Ambiguous(OPENAI), Ambiguous(OPENAI), Ready(CLAUDE), Ready(CLAUDE)]);
    assert_eq!(preview.importable(), [CLAUDE]);
    let receipt = import_previewed_legacy_keys(&source, &store, &preview).unwrap();
    assert_eq!(receipt.imported, [CLAUDE]);
    assert!(store.get(OPENAI).unwrap().is_none());
    assert_eq!(store.get(CLAUDE).unwrap().unwrap().expose(), CLAUDE_KEY);
}

#[test]
fn newer_versions_plaintext_and_damaged_sources_are_rejected_without_any_write() {
    let scratch = tempfile::tempdir().unwrap();
    let store = store_in(scratch.path());
    let source = scratch.path().join(LEGACY_CONNECTIONS_FILE);
    assert_eq!(preview_legacy_keys(&source, Some(&store)), Err(LegacyKeyError::Missing));
    assert_eq!(preview_legacy_keys(Path::new(LEGACY_CONNECTIONS_FILE), None), Err(LegacyKeyError::InvalidSource));

    let valid = record("a", "openai-responses", "연결", "https://api.openai.com/v1", OPENAI_KEY);
    let cases: [(serde_json::Value, LegacyKeyError); 8] = [
        (serde_json::json!({ "version": 2, "connections": [valid.clone()] }), LegacyKeyError::UnsupportedVersion(2)),
        (serde_json::json!({ "version": 2, "format": "future", "items": [] }), LegacyKeyError::UnsupportedVersion(2)),
        (serde_json::json!({ "connections": [valid.clone()] }), LegacyKeyError::Damaged),
        (serde_json::json!({ "version": "1", "connections": [valid.clone()] }), LegacyKeyError::Damaged),
        (serde_json::json!({ "version": 1, "connections": [valid.clone()], "extra": true }), LegacyKeyError::Damaged),
        (serde_json::json!({ "version": 1, "connections": [
            record("a", "future-adapter", "연결", "https://api.openai.com/v1", OPENAI_KEY)] }), LegacyKeyError::Damaged),
        (serde_json::json!({ "version": 1, "connections": [{ "config": valid["config"].clone(),
            "key": OPENAI_KEY, "password": "synthetic" }] }), LegacyKeyError::Damaged),
        (serde_json::json!({ "version": 1, "connections": vec![valid.clone(); MAX_CONNECTIONS + 1] }), LegacyKeyError::Damaged),
    ];
    for (clear, expected) in cases {
        let source = legacy_file(scratch.path(), &clear);
        let bytes = fs::read(&source).unwrap();
        let failure = preview_legacy_keys(&source, Some(&store)).unwrap_err();
        assert_eq!(failure, expected, "{clear:?}");
        assert!(!format!("{failure:?} {failure}").contains(OPENAI_KEY));
        assert_eq!(fs::read(&source).unwrap(), bytes);
    }

    // Clear text and blobs from another scope are not treated as a key store.
    let plaintext = serde_json::json!({ "version": 1, "connections": [valid.clone()] }).to_string();
    fs::write(&source, &plaintext).unwrap();
    assert!(matches!(preview_legacy_keys(&source, Some(&store)), Err(LegacyKeyError::DecryptFailed(_))));
    assert_eq!(fs::read_to_string(&source).unwrap(), plaintext);
    let foreign = protect_with(b"Jueony.Native.ModelCredential.OpenAiResponses.v1", plaintext.as_bytes());
    fs::write(&source, &foreign).unwrap();
    assert!(matches!(preview_legacy_keys(&source, Some(&store)), Err(LegacyKeyError::DecryptFailed(_))));
    fs::write(&source, protect_with(LEGACY_ENTROPY, b"not json")).unwrap();
    assert_eq!(preview_legacy_keys(&source, Some(&store)), Err(LegacyKeyError::Damaged));
    fs::write(&source, vec![0; MAX_SOURCE_BYTES + 1]).unwrap();
    assert_eq!(preview_legacy_keys(&source, Some(&store)), Err(LegacyKeyError::Damaged));
    fs::write(&source, b"").unwrap();
    assert_eq!(preview_legacy_keys(&source, Some(&store)), Err(LegacyKeyError::Damaged));

    fs::remove_file(&source).unwrap();
    fs::create_dir(&source).unwrap();
    assert!(matches!(preview_legacy_keys(&source, Some(&store)),
        Err(LegacyKeyError::InvalidSource | LegacyKeyError::File(_, _))));
    assert_eq!(fs::read_dir(scratch.path().join("ModelCredentials")).unwrap().count(), 0);
}

#[test]
fn a_source_or_slot_that_changes_after_the_preview_stops_the_import() {
    let scratch = tempfile::tempdir().unwrap();
    let store = store_in(scratch.path());
    let connections = serde_json::json!({
        "version": 1,
        "connections": [
            record("a", "openai-responses", "연결", "https://api.openai.com/v1", OPENAI_KEY),
            record("b", "anthropic", "연결", "https://api.anthropic.com/v1", CLAUDE_KEY),
        ],
    });
    let source = legacy_file(scratch.path(), &connections);
    let preview = preview_legacy_keys(&source, Some(&store)).unwrap();

    // Re-protecting the same clear text yields different bytes, as a rewritten file would.
    legacy_file(scratch.path(), &connections);
    assert_eq!(import_previewed_legacy_keys(&source, &store, &preview), Err(LegacyKeyError::SourceChanged));
    assert_eq!(fs::read_dir(scratch.path().join("ModelCredentials")).unwrap().count(), 0);

    // A key saved by another window after the preview changes what the user approved.
    let preview = preview_legacy_keys(&source, Some(&store)).unwrap();
    store.set(CLAUDE, &native_key(NATIVE_KEY)).unwrap();
    assert_eq!(import_previewed_legacy_keys(&source, &store, &preview), Err(LegacyKeyError::SourceChanged));
    assert!(store.get(OPENAI).unwrap().is_none());
    assert_eq!(store.get(CLAUDE).unwrap().unwrap().expose(), NATIVE_KEY);

    let preview = preview_legacy_keys(&source, Some(&store)).unwrap();
    assert_eq!(import_previewed_legacy_keys(&source, &store, &preview).unwrap().imported, [OPENAI]);
    assert_eq!(store.get(OPENAI).unwrap().unwrap().expose(), OPENAI_KEY);
}

#[test]
fn official_addresses_are_matched_by_exact_host_only() {
    let host = "api.openai.com";
    for accepted in ["https://api.openai.com", "https://api.openai.com/v1", "HTTPS://API.OPENAI.COM/v1/responses",
        "https://api.openai.com:443/v1", "https://api.openai.com?x=1"]
    {
        assert!(is_official_endpoint(accepted, host), "{accepted}");
    }
    for rejected in ["", "https://", "http://api.openai.com/v1", "https://api.openai.com.example.invalid/v1",
        "https://example.invalid/api.openai.com", "https://api.openai.com@example.invalid/", "https://api.openai.com:8443/v1",
        "https://api.openai.com./v1", "https://api.openai.com\\@example.invalid/", "https://api.openai.com /v1",
        " https://api.openai.com/v1", "https://api.openai.com\t/v1", "api.openai.com/v1", "https://xn--api-openai.com/v1"]
    {
        assert!(!is_official_endpoint(rejected, host), "{rejected:?}");
    }
}
