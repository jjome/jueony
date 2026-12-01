//! G083 — the one place that picks the provider port a model job runs over.
//!
//! Jobs receive ports (`StrictToolPort`, `ProviderPort`, `UsageTextPort`) and never build a
//! provider adapter or choose an endpoint themselves. The isolated Win32 tests swap in their
//! synthetic loopback here, so the job code is the same in tests and in release builds.

use std::{io, sync::Arc};

use jueony_editor_native::model_runtime::{
    AnthropicMessages, BodyToolPort, GeminiGenerateContent, HyperClovaChatCompletions, OpenAiResponses, ProviderId,
    ProviderPort, ShapedTextPort, StrictToolPort, UsageTextPort,
};

pub(crate) type StrictPort = Arc<dyn StrictToolPort + Send + Sync>;
pub(crate) type TextPort = Arc<dyn ProviderPort + Send + Sync>;
pub(crate) type UsagePort = Arc<dyn UsageTextPort + Send + Sync>;
pub(crate) type ShapedPort = Arc<dyn ShapedTextPort + Send + Sync>;
pub(crate) type BodyToolsPort = Arc<dyn BodyToolPort + Send + Sync>;

/// The OpenAI Responses adapter of this build. `purpose` names the job in a missing-port error.
fn openai(purpose: &str) -> io::Result<OpenAiResponses> {
    #[cfg(all(test, feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
    let provider = crate::window::take_openai_edit_test_port().map(OpenAiResponses::loopback)
        .ok_or_else(|| io::Error::other(format!("missing {purpose} loopback port")));
    #[cfg(not(all(test, feature = "native-isolated-desktop-tests", feature = "model-loopback-tests")))]
    let provider = {
        let _ = purpose;
        Ok(OpenAiResponses::new())
    };
    provider
}

/// One strict OpenAI tool call per request (structured edit menus, agent loop steps).
pub(crate) fn openai_strict(purpose: &str) -> io::Result<StrictPort> {
    openai(purpose).map(|provider| Arc::new(provider) as StrictPort)
}

/// Plain OpenAI text (read suggestions, agent loop on other OpenAI models).
pub(crate) fn openai_text(purpose: &str) -> io::Result<TextPort> {
    openai(purpose).map(|provider| Arc::new(provider) as TextPort)
}

/// OpenAI text with reported token usage (bounded candidate rounds).
pub(crate) fn openai_usage(purpose: &str) -> io::Result<UsagePort> {
    openai(purpose).map(|provider| Arc::new(provider) as UsagePort)
}

/// OpenAI text in a fixed reply shape (A001 body draft, G125 layout observation).
pub(crate) fn openai_shaped(purpose: &str) -> io::Result<ShapedPort> {
    openai(purpose).map(|provider| Arc::new(provider) as ShapedPort)
}

/// The official body replacement tool port of `provider` (Ctrl+Shift+R rewrite).
/// The isolated tests keep choosing their synthetic transports in `ModelJob::spawn_chat_or_rewrite`.
pub(crate) fn body_tools(provider: ProviderId) -> io::Result<BodyToolsPort> {
    Ok(match provider {
        ProviderId::OpenAiResponses => Arc::new(OpenAiResponses::new()) as BodyToolsPort,
        ProviderId::AnthropicMessages => Arc::new(AnthropicMessages::new()) as BodyToolsPort,
        ProviderId::GeminiGenerateContent => Arc::new(GeminiGenerateContent::new()) as BodyToolsPort,
        ProviderId::HyperClovaChatCompletions => Arc::new(HyperClovaChatCompletions::new()) as BodyToolsPort,
        ProviderId::OpenAiCompatibleLoopback(_) => {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "the local model has no body replacement tool"));
        }
    })
}

/// Plain text over the official adapter of any hosted provider (general questions, with or
/// without approved reference data). Unlike `openai_text`, the isolated tests' loopback is not
/// swapped in here, so the bytes sent are those the adapters always sent. The local model runs
/// through `ModelJob::spawn_local_text` instead.
pub(crate) fn provider_text(provider: ProviderId) -> io::Result<TextPort> {
    match provider {
        ProviderId::OpenAiResponses => Ok(Arc::new(OpenAiResponses::new()) as TextPort),
        provider => hosted_text(provider),
    }
}

/// Plain text over the hosted providers other than OpenAI (agent loop turns). OpenAI text goes
/// through `openai_text`, and the local model through its own loopback port.
pub(crate) fn hosted_text(provider: ProviderId) -> io::Result<TextPort> {
    Ok(match provider {
        ProviderId::AnthropicMessages => Arc::new(AnthropicMessages::new()) as TextPort,
        ProviderId::GeminiGenerateContent => Arc::new(GeminiGenerateContent::new()) as TextPort,
        ProviderId::HyperClovaChatCompletions => Arc::new(HyperClovaChatCompletions::new()) as TextPort,
        ProviderId::OpenAiResponses | ProviderId::OpenAiCompatibleLoopback(_) => {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "OpenAI and the local model have their own text ports"));
        }
    })
}

#[cfg(test)]
mod hosted_text_tests {
    use super::*;

    #[test]
    fn r12_hosted_text_gives_ports_only_to_providers_without_their_own() {
        for provider in [ProviderId::AnthropicMessages, ProviderId::GeminiGenerateContent, ProviderId::HyperClovaChatCompletions] {
            assert!(hosted_text(provider).is_ok(), "{provider:?}");
        }
        assert_eq!(hosted_text(ProviderId::OpenAiResponses).err().map(|error| error.kind()), Some(io::ErrorKind::InvalidInput));
    }
}
