//! Fixed-slot strict tools of the nested table agents, starting with the N006 one-line cell
//! replacement. The edit is sealed and proven locally before the request, so the model only
//! confirms slot 0 and nothing it returns becomes document content.

use std::time::Duration;

use crate::model_runtime::{ApiKey, Cancellation, GenerationRequest, ModelFailure, OpenAiResponses};

impl OpenAiResponses {
    pub const NESTED_CELL_TEXT_PROMPT: &'static str = "로컬에서 확인한 중첩 표 셀 한 줄 바꾸기를 제안하세요.";

    /// The fixed tool name and description of the nested cell line replacement.
    pub fn nested_cell_text_wire() -> (&'static str, &'static str) {
        ("replace_nested_cell_text",
            "Propose the locally written one-line replacement of the selected nested table cell at slot 0.")
    }

    pub fn generate_nested_cell_text(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::NESTED_CELL_TEXT_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        let (tool, description) = Self::nested_cell_text_wire();
        self.send_single_slot_tool(request, key, cancellation, timeout, tool, description)
    }
}
