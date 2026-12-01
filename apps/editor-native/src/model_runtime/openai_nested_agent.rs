//! Fixed-slot strict tools of the nested table agents: the N006 one-line cell replacement and the
//! G132 merge or split of nested cells. The edit is sealed and proven locally before the request,
//! so the model only confirms slot 0 and nothing it returns becomes document content.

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

    pub const NESTED_SPAN_MERGE_PROMPT: &'static str = "로컬에서 확인한 중첩 표 한 행 셀 병합을 제안하세요.";
    pub const NESTED_SPAN_SPLIT_PROMPT: &'static str = "로컬에서 확인한 중첩 표 병합 셀 분할을 제안하세요.";

    /// G132: the fixed prompt, tool name and tool description of a nested merge or split.
    pub fn nested_span_wire(split: bool) -> (&'static str, &'static str, &'static str) {
        if split {
            (Self::NESTED_SPAN_SPLIT_PROMPT, "split_nested_table_cell",
                "Propose splitting the locally selected merged cell of the nested table at slot 0.")
        } else {
            (Self::NESTED_SPAN_MERGE_PROMPT, "merge_nested_table_cells",
                "Propose merging the locally selected cells in one row of the nested table at slot 0.")
        }
    }

    pub fn generate_nested_span(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration, split: bool,
    ) -> Result<(), ModelFailure> {
        let (prompt, tool, description) = Self::nested_span_wire(split);
        if request.prompt != prompt {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, tool, description)
    }
}
