//! G083 — the one place that picks the provider port a model job runs over.
//!
//! Jobs receive ports (`StrictToolPort`, `ProviderPort`, `UsageTextPort`) and never build a
//! provider adapter or choose an endpoint themselves. The isolated Win32 tests swap in their
//! synthetic loopback here, so the job code is the same in tests and in release builds.

use std::{io, sync::Arc};

use jueony_editor_native::model_runtime::{OpenAiResponses, ProviderPort, StrictToolPort, UsageTextPort};

pub(crate) type StrictPort = Arc<dyn StrictToolPort + Send + Sync>;
pub(crate) type TextPort = Arc<dyn ProviderPort + Send + Sync>;
pub(crate) type UsagePort = Arc<dyn UsageTextPort + Send + Sync>;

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
