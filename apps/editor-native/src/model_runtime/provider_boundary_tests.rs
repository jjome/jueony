//! R09 and G131 checks that need no network: chat settings, consent, DPAPI provider slots,
//! the transport's provider check, tool capability, fixed routes and the institution policy.
//! The loopback half is `provider_boundary_wire_tests.rs` under `model-loopback-tests`.
use super::{
    ApiKey, ChatModelApproval, ChatModelSettings, GenerationRequest, HyperClovaChatCompletions, ModelFailure,
    ModelSelection, NetworkConsent, ProviderId, REPLACE_BODY_TOOL,
    institutional_policy::{InstitutionalPolicy, PolicyError, UploadClass, check_configured_request},
    model_credentials::{CredentialError, CredentialStore},
    winhttp::{Endpoint, post_json},
};
use crate::workspaces::{ThreadId, WorkspaceId};
use zeroize::Zeroizing;

const PROVIDERS: [ProviderId; 4] = [
    ProviderId::OpenAiResponses,
    ProviderId::AnthropicMessages,
    ProviderId::GeminiGenerateContent,
    ProviderId::HyperClovaChatCompletions,
];

fn selection(provider: ProviderId) -> ModelSelection {
    match provider {
        ProviderId::OpenAiResponses => ModelSelection::openai("openai-synthetic".to_owned()),
        ProviderId::AnthropicMessages => ModelSelection::anthropic("claude-synthetic".to_owned()),
        ProviderId::GeminiGenerateContent => ModelSelection::gemini("gemini-synthetic".to_owned()),
        ProviderId::HyperClovaChatCompletions => ModelSelection::hyperclova("HCX-005".to_owned()),
        ProviderId::OpenAiCompatibleLoopback(_) => unreachable!("not an official provider"),
    }.unwrap()
}

fn chat(workspace: u64, thread: u64) -> (WorkspaceId, ThreadId) {
    serde_json::from_value(serde_json::json!([workspace, thread])).unwrap()
}

#[test]
fn r09_chat_settings_restore_each_provider_adapter_and_bind_consent_to_it() {
    let (workspace, thread) = chat(1, 2);
    let expected_routes = [
        "https://api.openai.com/v1/responses",
        "https://api.anthropic.com/v1/messages",
        "https://generativelanguage.googleapis.com/v1beta/models/gemini-synthetic:generateContent",
        "https://clovastudio.stream.ntruss.com/v3/chat-completions/HCX-005",
    ];
    for (provider, route) in PROVIDERS.into_iter().zip(expected_routes) {
        let chosen = selection(provider);
        let stored = ChatModelSettings::new(workspace, thread, chosen.clone()).encode().unwrap();
        let restored = ChatModelSettings::load(&stored, workspace, thread).unwrap();
        assert_eq!(restored.selection(), &chosen);
        assert_eq!(restored.selection().provider(), provider);
        assert_eq!(restored.selection().destination(), route);

        // The approval of the restored chat setting is consent for exactly that selection.
        let consent = ChatModelApproval::from_user_approval(&restored).into_network_consent(&restored).unwrap();
        let request = GenerationRequest { selection: restored.selection(), prompt: "synthetic", consent: Some(&consent) };
        assert_eq!(request.validate(provider), Ok(()));
        for other in PROVIDERS.into_iter().filter(|other| *other != provider) {
            // Another adapter refuses the selection, and the consent never covers its model.
            assert_eq!(request.validate(other), Err(ModelFailure::InvalidModel));
            let foreign = selection(other);
            assert!(!consent.permits(&foreign));
            let changed = ChatModelSettings::new(workspace, thread, foreign);
            assert_eq!(ChatModelApproval::from_user_approval(&restored).into_network_consent(&changed).err(),
                Some(ModelFailure::ConsentRequired));
        }
    }
}

#[test]
fn r09_each_provider_key_lives_in_its_own_dpapi_slot() {
    let scratch = tempfile::tempdir().unwrap();
    let store = CredentialStore::open(scratch.path()).unwrap();
    let key_for = |provider: ProviderId| format!("synthetic-r09-key-{provider:?}").replace(['(', ')'], "");
    for provider in PROVIDERS {
        store.set(provider, &ApiKey::new(key_for(provider)).unwrap()).unwrap();
    }
    assert_eq!(std::fs::read_dir(scratch.path()).unwrap().count(), PROVIDERS.len());
    for entry in std::fs::read_dir(scratch.path()).unwrap() {
        let bytes = std::fs::read(entry.unwrap().path()).unwrap();
        for provider in PROVIDERS {
            let plain = key_for(provider);
            assert!(!bytes.windows(plain.len()).any(|window| window == plain.as_bytes()));
        }
    }
    for provider in PROVIDERS {
        assert_eq!(store.get(provider).unwrap().unwrap().expose(), key_for(provider));
    }
    // The local compatible adapter has no slot, and an account token never enters a key slot.
    let port = std::num::NonZeroU16::new(43210).unwrap();
    let local = ApiKey::new("synthetic-local-key".to_owned()).unwrap();
    assert_eq!(store.set(ProviderId::OpenAiCompatibleLoopback(port), &local), Err(CredentialError::InvalidEntry));
    let account = ApiKey::google_account_bearer(Zeroizing::new("synthetic-account".to_owned()), "synthetic-quota").unwrap();
    assert_eq!(store.set(ProviderId::GeminiGenerateContent, &account), Err(CredentialError::InvalidEntry));
    // Removing one provider's key leaves the others.
    assert!(store.delete(ProviderId::AnthropicMessages).unwrap());
    assert!(store.get(ProviderId::AnthropicMessages).unwrap().is_none());
    for provider in PROVIDERS.into_iter().filter(|provider| *provider != ProviderId::AnthropicMessages) {
        assert_eq!(store.get(provider).unwrap().unwrap().expose(), key_for(provider));
    }
}

#[test]
fn r09_transport_refuses_a_selection_for_another_provider_before_opening_winhttp() {
    let key = ApiKey::new("synthetic-r09-transport".to_owned()).unwrap();
    let cancellation = super::Cancellation::default();
    let budget = super::RequestBudget::new(&cancellation, std::time::Duration::from_secs(5)).unwrap();
    for provider in PROVIDERS {
        for other in PROVIDERS.into_iter().filter(|other| *other != provider) {
            assert_eq!(post_json(Endpoint::Official(provider), &selection(other), &key, b"{}".to_vec(), &budget),
                Err(ModelFailure::InvalidModel));
        }
    }
}

#[test]
fn g131_only_hcx005_is_tool_capable_and_every_route_is_fixed() {
    for (model, tools) in [("HCX-005", true), ("HCX-007", false), ("HCX-DASH-002", false)] {
        let chosen = ModelSelection::hyperclova(model.to_owned()).unwrap();
        assert_eq!(HyperClovaChatCompletions::supports_body_tools(&chosen), tools, "{model}");
    }
    for provider in PROVIDERS.into_iter().filter(|provider| *provider != ProviderId::HyperClovaChatCompletions) {
        assert!(!HyperClovaChatCompletions::supports_body_tools(&selection(provider)));
    }
    assert!(ModelSelection::hyperclova("HCX-999".to_owned()).is_err());
    assert_eq!(REPLACE_BODY_TOOL, "replace_body_text");
    // A model name cannot name a server, a path or a header.
    for injected in ["https://other.invalid/x", "model/../tools", "model?tool=x", "model\r\nHost: other.invalid"] {
        for constructor in [ModelSelection::openai, ModelSelection::anthropic, ModelSelection::gemini, ModelSelection::hyperclova] {
            assert_eq!(constructor(injected.to_owned()), Err(ModelFailure::InvalidModel));
        }
    }
    for provider in PROVIDERS {
        assert!(selection(provider).destination().starts_with("https://"));
    }
}

#[test]
fn g131_institution_policy_admits_only_the_reviewed_tool_model_and_route() {
    let tool_model = ModelSelection::hyperclova("HCX-005".to_owned()).unwrap();
    let route = tool_model.destination();
    let policy = InstitutionalPolicy::read(serde_json::json!({"version":1,"rules":[{
        "provider":"hyper_clova","model":"HCX-005","destination":route,"uploads":["prompt","selected_body"],
    }]}).to_string().as_bytes()).unwrap();
    let consent = NetworkConsent::from_user_approval(&tool_model);
    let uploads = [UploadClass::Prompt, UploadClass::SelectedBody];
    assert!(policy.authorize(&tool_model, &route, &uploads, "synthetic", Some(&consent)).is_ok());

    let other_model = ModelSelection::hyperclova("HCX-007".to_owned()).unwrap();
    let other_consent = NetworkConsent::from_user_approval(&other_model);
    assert_eq!(policy.authorize(&other_model, &other_model.destination(), &uploads, "synthetic", Some(&other_consent)).err(),
        Some(PolicyError::DestinationDenied));
    for reviewed in ["http://127.0.0.1:9/v3/chat-completions/HCX-005", "https://clovastudio.stream.ntruss.com/v3/chat-completions/HCX-007"] {
        assert_eq!(policy.authorize(&tool_model, reviewed, &uploads, "synthetic", Some(&consent)).err(),
            Some(PolicyError::DestinationDenied));
    }
    assert_eq!(policy.authorize(&tool_model, &route, &[UploadClass::ReferenceExcerpt], "synthetic", Some(&consent)).err(),
        Some(PolicyError::UploadDenied));
    for approval in [None, Some(&other_consent)] {
        assert_eq!(policy.authorize(&tool_model, &route, &uploads, "synthetic", approval).err(),
            Some(PolicyError::ApprovalRequired));
    }
    let openai = selection(ProviderId::OpenAiResponses);
    let openai_consent = NetworkConsent::from_user_approval(&openai);
    assert_eq!(policy.authorize(&openai, &openai.destination(), &[UploadClass::Prompt], "synthetic", Some(&openai_consent)).err(),
        Some(PolicyError::DestinationDenied));
    // Without a configured policy file the ordinary path stays available.
    let request = GenerationRequest { selection: &tool_model, prompt: "synthetic", consent: Some(&consent) };
    assert_eq!(check_configured_request(None, &request, true, false), Ok(()));
}

#[test]
fn g131_agent_tool_support_is_decided_per_provider_and_model() {
    use super::{OPENAI_BOOKMARK_MODEL, OpenAiResponses, StrictToolPort, tool_support::{AgentTool, require_tool, supports_tool}};
    let openai_tool = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.to_owned()).unwrap();
    let openai_text = ModelSelection::openai("gpt-synthetic-text".to_owned()).unwrap();
    let local = ModelSelection::openai_compatible_loopback(
        "synthetic-local".to_owned(), std::num::NonZeroU16::new(43210).unwrap(),
    ).unwrap();
    let hcx = |name: &str| ModelSelection::hyperclova(name.to_owned()).unwrap();
    let expected = |supported: bool| if supported { Ok(()) } else { Err(ModelFailure::InvalidModel) };
    for (chosen, strict, body) in [
        (openai_tool.clone(), true, true),
        (openai_text.clone(), false, true),
        (selection(ProviderId::AnthropicMessages), false, true),
        (selection(ProviderId::GeminiGenerateContent), false, true),
        (hcx("HCX-005"), false, true),
        (hcx("HCX-007"), false, false),
        (hcx("HCX-DASH-002"), false, false),
        (local.clone(), false, false),
    ] {
        assert_eq!(supports_tool(&chosen, AgentTool::StrictFunction), strict, "{chosen:?}");
        assert_eq!(supports_tool(&chosen, AgentTool::BodyReplacement), body, "{chosen:?}");
        assert_eq!(require_tool(&chosen, AgentTool::StrictFunction), expected(strict), "{chosen:?}");
        assert_eq!(require_tool(&chosen, AgentTool::BodyReplacement), expected(body), "{chosen:?}");
    }
    // The OpenAI adapter answers from the same table, also through a shared port.
    let adapter = std::sync::Arc::new(OpenAiResponses::new());
    for (chosen, strict) in [(openai_tool, true), (openai_text, false), (local, false)] {
        assert_eq!(StrictToolPort::supports_strict_tool(&adapter, &chosen), strict, "{chosen:?}");
    }
}
