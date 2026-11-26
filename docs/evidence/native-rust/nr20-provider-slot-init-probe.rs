#[test]
#[ignore = "requires isolated Windows DPAPI and localhost"]
fn saved_provider_initialization_keeps_other_slots_and_dispatches() {
    use crate::{load_saved_key, model_runtime::model_credentials::CredentialStore, profile_directory::{MACRO_TEST_PROFILE, ProfileArea, ProfileDirectory}};
    use std::fs;

    let _gate = NETWORK_TEST.lock().unwrap();
    let scratch = tempfile::tempdir().unwrap();
    MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
    let profile = ProfileDirectory::for_current_user(ProfileArea::ModelCredentials).unwrap();
    assert!(load_saved_key(ProviderId::GeminiGenerateContent).unwrap().is_none());
    assert!(profile.existing().unwrap().is_none());
    let directory = profile.ensure().unwrap();
    let providers = [
        (ProviderId::OpenAiResponses, "openai-responses.dpapi", "synthetic-slot-openai"),
        (ProviderId::AnthropicMessages, "anthropic-messages.dpapi", "synthetic-slot-claude"),
        (ProviderId::GeminiGenerateContent, "gemini-generate-content.dpapi", "synthetic-slot-gemini"),
        (ProviderId::HyperClovaChatCompletions, "hyperclova-chat-completions.dpapi", "synthetic-slot-hcx"),
    ];
    {
        let store = CredentialStore::open(&directory).unwrap();
        for (provider, _, key) in providers {
            store.set(provider, &ApiKey::new(key.into()).unwrap()).unwrap();
        }
    }
    fs::write(directory.join(providers[2].1), b"malformed synthetic credential").unwrap();
    let captured = providers.map(|(_, file, _)| fs::read(directory.join(file)).unwrap());
    let mut hcx_key = None;
    for (index, (provider, _, expected)) in providers.into_iter().enumerate() {
        let loaded = load_saved_key(provider);
        if index == 2 {
            assert!(loaded.is_err());
        } else {
            let loaded = loaded.unwrap().unwrap();
            assert!(loaded.expose() == expected);
            if provider == ProviderId::HyperClovaChatCompletions { hcx_key = Some(loaded); }
        }
    }

    let (port, server) = mock(|request, mut stream| {
        assert_eq!(request.line, "POST /v3/chat-completions/HCX-005 HTTP/1.1");
        assert!(request.authorization.as_deref() == Some("Bearer synthetic-slot-hcx"));
        reply(&mut stream, "200 OK", "", br#"{"status":{"code":"20000"},"result":{"message":{"role":"assistant","content":"synthetic ok"},"finishReason":"stop"}}"#).unwrap();
    });
    let selection = ModelSelection::hyperclova("HCX-005".into()).unwrap();
    let consent = NetworkConsent::from_user_approval(&selection);
    let outcome = HyperClovaChatCompletions::loopback(port).generate(
        GenerationRequest { selection: &selection, prompt: "합성 초기화", consent: Some(&consent) },
        &hcx_key.unwrap(), &Cancellation::default(), TIMEOUT,
    ).unwrap();
    server.join().unwrap();
    assert_eq!(outcome.text, "synthetic ok");
    for (index, (_, file, _)) in providers.into_iter().enumerate() {
        assert!(fs::read(directory.join(file)).unwrap() == captured[index]);
    }
    assert_released();
}
