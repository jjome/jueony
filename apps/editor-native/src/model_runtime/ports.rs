//! G083 — provider ports for the remaining single-request menus.
//!
//! * [`ShapedTextPort`]: one text reply in a fixed shape (A001 body draft, G125 layout observation).
//! * [`BodyToolPort`]: one body replacement tool round (Ctrl+Shift+R rewrite on every provider).
//!
//! Jobs hold these ports, not adapters. The adapters keep their wire format and checks.

use std::{sync::Arc, time::Duration};

use super::{
    AnthropicMessages, ApiKey, Cancellation, GeminiGenerateContent, GenerationOutcome, GenerationRequest,
    HyperClovaChatCompletions, ModelFailure, OpenAiResponses,
};

/// The reply shape a [`ShapedTextPort`] request asks for and checks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextShape {
    /// One short plain-text body paragraph, at most 1024 characters.
    BodyDraft,
    /// One plain-text observation; structured or fenced replies are refused.
    LayoutObservation,
}

pub trait ShapedTextPort {
    fn generate_shaped(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
        shape: TextShape,
    ) -> Result<GenerationOutcome, ModelFailure>;
}

impl ShapedTextPort for OpenAiResponses {
    fn generate_shaped(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
        shape: TextShape,
    ) -> Result<GenerationOutcome, ModelFailure> {
        match shape {
            TextShape::BodyDraft => {
                let selection = request.selection.clone();
                self.generate_body_draft(request, key, cancellation, timeout)
                    .map(|text| GenerationOutcome { selection, text })
            }
            TextShape::LayoutObservation => self.generate_layout_observation(request, key, cancellation, timeout),
        }
    }
}

impl<T: ShapedTextPort + ?Sized> ShapedTextPort for Arc<T> {
    fn generate_shaped(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
        shape: TextShape,
    ) -> Result<GenerationOutcome, ModelFailure> {
        (**self).generate_shaped(request, key, cancellation, timeout, shape)
    }
}

/// One body replacement tool round. The reply bytes are the provider's own wire response;
/// the local review decodes them with the matching provider decoder.
pub trait BodyToolPort {
    fn send_body_tools(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<Vec<u8>, ModelFailure>;
}

macro_rules! body_tool_port {
    ($($adapter:ty),+ $(,)?) => {$(
        impl BodyToolPort for $adapter {
            fn send_body_tools(
                &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
            ) -> Result<Vec<u8>, ModelFailure> {
                self.generate_body_tools(request, key, cancellation, timeout)
            }
        }
    )+};
}

body_tool_port!(OpenAiResponses, AnthropicMessages, GeminiGenerateContent, HyperClovaChatCompletions);

impl<T: BodyToolPort + ?Sized> BodyToolPort for Arc<T> {
    fn send_body_tools(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<Vec<u8>, ModelFailure> {
        (**self).send_body_tools(request, key, cancellation, timeout)
    }
}
