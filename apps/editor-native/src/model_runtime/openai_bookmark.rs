use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use super::{OpenAiResponses, request_input, request_payload};
use crate::model_runtime::{
    ApiKey, Cancellation, GenerationRequest, ModelFailure, ModelReferenceData, ProviderId, RequestBudget,
    winhttp::post_json,
};

#[path = "openai_nested_agent.rs"]
mod nested_agent;

const TOOL: &str = "add_body_bookmark";
pub const OPENAI_BOOKMARK_MODEL: &str = "gpt-4.1-mini";

#[derive(Deserialize)]
struct BookmarkResponse {
    status: String,
    output: Vec<BookmarkOutput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BookmarkOutput {
    #[serde(rename = "type")]
    kind: String,
    status: String,
    name: String,
    call_id: String,
    arguments: String,
    #[serde(rename = "id")]
    _id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BookmarkArguments {
    slot: usize,
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SingleSlotArguments {
    slot: usize,
}

impl OpenAiResponses {
    #[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
    pub fn generate_bookmark_loopback(
        port: u16, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        Self::loopback(port).generate_bookmark(request, key, cancellation, timeout)
    }

    pub fn generate_bookmark(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        self.generate_bookmark_name(request, key, cancellation, timeout, TOOL,
            "Propose one point bookmark name at the locally selected body caret.")
    }

    pub fn generate_bookmark_rename(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        self.generate_bookmark_name(request, key, cancellation, timeout, "rename_body_bookmark",
            "Propose one new name for the existing point bookmark selected locally.")
    }

    fn generate_bookmark_name(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
        tool: &str, description: &str,
    ) -> Result<String, ModelFailure> {
        let arguments = self.send_strict_tool(request, key, cancellation, timeout, None, tool, description, json!({
            "type": "object",
            "properties": {"slot":{"type":"integer","enum":[0]}, "name":{"type":"string"}},
            "required": ["slot", "name"],
            "additionalProperties": false
        }))?;
        let BookmarkArguments { slot: 0, name } = serde_json::from_str(&arguments)
            .map_err(|_| ModelFailure::InvalidResponse)?
        else { return Err(ModelFailure::InvalidResponse) };
        Ok(name)
    }

    pub fn generate_bookmark_delete(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        self.send_single_slot_tool(
            request, key, cancellation, timeout, "delete_body_bookmark",
            "Propose removing the one point bookmark selected locally.",
        )
    }

    #[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
    pub fn generate_replace_primary_loopback(
        port: u16, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        Self::loopback(port).generate_replace_primary(request, key, cancellation, timeout)
    }

    pub fn generate_replace_primary(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        self.generate_replace_primary_bounded(request, key, cancellation, timeout, None, false, false)
    }

    pub fn generate_replace_primary_char(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        self.generate_replace_primary_bounded(request, key, cancellation, timeout, None, true, false)
    }

    pub fn generate_simple_cell_text(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
        references: Option<ModelReferenceData>,
    ) -> Result<String, ModelFailure> {
        if references.as_ref().is_some_and(|data| !data.is_single_excel_cell()) {
            return Err(ModelFailure::InvalidReferenceData);
        }
        self.generate_replace_primary_bounded(request, key, cancellation, timeout, references, false, true)
    }

    fn generate_replace_primary_bounded(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
        references: Option<ModelReferenceData>, single: bool, simple_cell: bool,
    ) -> Result<String, ModelFailure> {
        let limit = if single { 1 } else { 4000 };
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Arguments {
            slot: usize,
            replacement: String,
        }
        let mut value = json!({"type":"string","maxLength":limit});
        if single { value["minLength"] = json!(1); }
        let arguments = self.send_strict_tool(
            request, key, cancellation, timeout, references,
            if simple_cell { "replace_simple_cell_text" } else { "replace_primary_cell_range" },
            if simple_cell { "Propose plain replacement text for the locally selected table cell excerpt." }
            else { "Propose replacement text for the locally captured merged primary cell range." },
            json!({
                "type":"object",
                "properties":{"slot":{"type":"integer","enum":[0]},"replacement":value},
                "required":["slot","replacement"],"additionalProperties":false
            }),
        )?;
        let Arguments { slot: 0, replacement } = serde_json::from_str(&arguments)
            .map_err(|_| ModelFailure::InvalidResponse)?
        else { return Err(ModelFailure::InvalidResponse) };
        if (single && replacement.chars().count() != 1) || replacement.chars().count() > limit || replacement.chars().any(|ch| ch.is_control() || ch == '\u{fffc}') {
            return Err(ModelFailure::InvalidResponse);
        }
        Ok(replacement)
    }

    pub fn generate_split_primary(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        self.send_single_slot_tool(
            request, key, cancellation, timeout, "split_primary_merged_cell",
            "Propose splitting the one horizontal merged primary cell selected locally.",
        )
    }

    #[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
    pub fn generate_subdivision_loopback(
        port: u16, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        Self::loopback(port).generate_subdivision(request, key, cancellation, timeout)
    }

    pub const RECTANGLE_MERGE_PROMPT: &'static str = "로컬에서 확인한 사각 셀 병합을 제안하세요.";

    pub fn generate_rectangle_merge(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::RECTANGLE_MERGE_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "merge_table_cells",
            "Propose the locally verified rectangular table merge at slot 0.")
    }

    pub const REPEAT_TITLES_PROMPT: &'static str = "로컬에서 확인한 제목행 반복 변경을 제안하세요.";

    pub const TABLE_PAGE_BREAK_PROMPT: &'static str = "로컬에서 확인한 표 쪽 나눔 모드 변경을 제안하세요.";

    pub const SECTION_MERGE_PROMPT: &'static str = "로컬에서 확인한 인접 본문 구역 합치기를 제안하세요.";
    pub const EMPTY_SECTION_REMOVAL_PROMPT: &'static str = "로컬에서 확인한 빈 본문 구역 삭제를 제안하세요.";

    pub fn generate_empty_section_removal(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::EMPTY_SECTION_REMOVAL_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "remove_empty_body_section",
            "Propose removing the locally verified empty body section at slot 0.")
    }

    pub fn generate_section_merge(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::SECTION_MERGE_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "merge_adjacent_body_sections",
            "Propose merging the locally verified adjacent body sections at slot 0.")
    }

    pub fn generate_table_page_break(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::TABLE_PAGE_BREAK_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "change_table_page_break",
            "Propose the locally verified table page-break mode change at slot 0.")
    }

    pub const ASSIGN_TITLES_PROMPT: &'static str = "로컬에서 확인한 연속 제목행 지정을 제안하세요.";

    pub fn generate_assign_titles(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::ASSIGN_TITLES_PROMPT { return Err(ModelFailure::InvalidPrompt); }
        self.send_single_slot_tool(request, key, cancellation, timeout, "set_table_header",
            "Propose the locally reviewed heading rows and repeat setting at slot 0.")
    }

    pub fn generate_repeat_titles(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::REPEAT_TITLES_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "toggle_table_header_repeat",
            "Propose the locally verified table header repeat change at slot 0.")
    }

    /// G047: the fixed request for a locally checked equal column width change.
    pub const EQUAL_COLUMNS_PROMPT: &'static str = "로컬에서 확인한 표 열 너비 같게 변경을 제안하세요.";

    pub fn generate_equal_columns(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::EQUAL_COLUMNS_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "equalize_table_columns",
            "Propose the locally verified equal column widths of the selected full-height band at slot 0.")
    }

    /// G049: the fixed request for a locally checked equal row height change.
    pub const EQUAL_ROWS_PROMPT: &'static str = "로컬에서 확인한 표 행 높이 같게 변경을 제안하세요.";

    pub fn generate_equal_rows(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::EQUAL_ROWS_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "equalize_table_rows",
            "Propose the locally verified equal row heights of the selected full-width band at slot 0.")
    }

    pub const JOIN_TABLES_PROMPT: &'static str = "로컬에서 지정한 다음 표 붙이기를 제안하세요.";

    pub fn generate_join_tables(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::JOIN_TABLES_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(
            request, key, cancellation, timeout, "join_table_with_next",
            "Propose joining the locally validated tables at slot 0.",
        )
    }

    pub const CELL_WIDTH_PROMPT: &'static str = "로컬에서 지정한 열 너비 변경을 제안하세요.";

    pub fn generate_cell_width(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::CELL_WIDTH_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "set_table_column_width",
            "Propose the locally specified column width at slot 0.")
    }

    pub const ROW_HEIGHT_PROMPT: &'static str = "로컬에서 지정한 행 높이 변경을 제안하세요.";

    pub fn generate_row_height(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::ROW_HEIGHT_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "set_table_row_height",
            "Propose the locally specified row height at slot 0.")
    }

    pub const CELL_BOLD_PROMPT: &'static str = "로컬에서 확정한 셀 굵기 변경을 제안하세요.";

    pub fn generate_cell_bold(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::CELL_BOLD_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "set_simple_cell_bold",
            "Propose the locally fixed cell weight change at slot 0.")
    }

    pub const CELL_FONT_PROMPT: &'static str = "로컬에서 확정한 셀 글자 서식 변경을 제안하세요.";

    pub fn generate_cell_font(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::CELL_FONT_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "set_simple_cell_font",
            "Propose the locally fixed cell character formatting at slot 0.")
    }

    pub const CELL_ALIGNMENT_PROMPT: &'static str = "로컬에서 확정한 셀 문단 가로 정렬 변경을 제안하세요.";

    pub fn generate_cell_alignment(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::CELL_ALIGNMENT_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "align_simple_cell_paragraph",
            "Propose the locally fixed cell paragraph alignment at slot 0.")
    }

    pub const CELL_PADDING_PROMPT: &'static str = "로컬에서 지정한 셀 안 여백 변경을 제안하세요.";

    pub fn generate_cell_padding(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::CELL_PADDING_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "set_table_cell_padding",
            "Propose the locally specified cell padding at slot 0.")
    }

    pub const SIMPLE_ROW_PROMPT: &'static str = "로컬에서 지정한 빈 행 삽입을 제안하세요.";

    pub fn generate_simple_row(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::SIMPLE_ROW_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "insert_simple_table_row",
            "Propose inserting the locally specified empty row at slot 0.")
    }

    pub const REPEATED_BODY_ROW_PROMPT: &'static str = "반복 제목 표의 첫 본문 행 앞에 빈 행 삽입을 제안하세요.";

    pub fn generate_repeated_body_row(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::REPEATED_BODY_ROW_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "insert_repeated_table_first_body_row",
            "Propose inserting one empty row before the first body row of the repeated-title table at slot 0.")
    }

    pub const REPEATED_BODY_ROW_DELETE_PROMPT: &'static str = "반복 제목 표에서 로컬로 지정한 첫 본문 행 삭제를 제안하세요.";

    pub const VERTICAL_MERGE_ROW_PROMPT: &'static str = "로컬에서 지정한 세로 병합 경계에 빈 행 삽입을 제안하세요.";
    pub const FIRST_REPEATED_TITLE_ROW_PROMPT: &'static str = "로컬에서 지정한 반복 제목 표의 맨 위에 빈 제목 행 삽입을 제안하세요.";

    pub fn generate_first_repeated_title_row(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::FIRST_REPEATED_TITLE_ROW_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "insert_first_repeated_title_row",
            "Propose inserting the locally selected first empty repeated heading row at slot 0.")
    }

    pub const LAST_REPEATED_TITLE_ROW_PROMPT: &'static str = "로컬에서 지정한 반복 제목 표의 마지막 제목과 첫 본문 사이에 빈 제목 행 삽입을 제안하세요.";
    pub const BEFORE_LAST_REPEATED_TITLE_ROW_PROMPT: &'static str = "로컬에서 지정한 반복 제목 표의 마지막 제목 행 바로 앞에 빈 제목 행 삽입을 제안하세요.";

    pub fn generate_last_repeated_title_row(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        let description = match request.prompt {
            Self::LAST_REPEATED_TITLE_ROW_PROMPT =>
                "Propose inserting a blank heading immediately before the locally selected first body row at slot 0.",
            Self::BEFORE_LAST_REPEATED_TITLE_ROW_PROMPT =>
                "Propose inserting a blank heading immediately before the locally selected last title row at slot 0.",
            _ => return Err(ModelFailure::InvalidPrompt),
        };
        self.send_single_slot_tool(request, key, cancellation, timeout, "insert_last_repeated_title_row", description)
    }

    pub fn generate_vertical_merge_row(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::VERTICAL_MERGE_ROW_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "insert_vertical_merge_row",
            "Propose inserting an empty row at the locally selected vertical merge boundary at slot 0.")
    }

    pub fn generate_repeated_body_row_delete(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::REPEATED_BODY_ROW_DELETE_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "delete_repeated_table_first_body_row",
            "Propose deleting the locally specified first body row of the repeated-title table at slot 0.")
    }

    pub const EMPTY_ROW_DELETE_PROMPT: &'static str = "로컬에서 지정한 빈 행 삭제를 제안하세요.";

    pub const VERTICAL_MERGE_ROW_DELETE_PROMPT: &'static str = "로컬에서 지정한 세로 병합 표의 가운데 빈 행 삭제를 제안하세요.";
    pub const EMPTY_FIRST_TITLE_ROW_DELETE_PROMPT: &'static str = "로컬에서 지정한 반복 제목 표의 첫 빈 제목 행 삭제를 제안하세요.";

    pub fn generate_empty_first_title_row_delete(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::EMPTY_FIRST_TITLE_ROW_DELETE_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "delete_empty_first_title_row",
            "Propose deleting the locally selected first empty repeated heading row at slot 0.")
    }

    pub const EMPTY_LAST_TITLE_ROW_DELETE_PROMPT: &'static str = "로컬에서 지정한 반복 제목 표의 마지막 빈 제목 행 삭제를 제안하세요.";

    pub fn generate_empty_last_title_row_delete(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::EMPTY_LAST_TITLE_ROW_DELETE_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "delete_empty_last_title_row",
            "Propose deleting the locally selected last empty repeated heading row at slot 0.")
    }

    pub fn generate_vertical_merge_row_delete(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::VERTICAL_MERGE_ROW_DELETE_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "delete_vertical_merge_row",
            "Propose deleting the locally selected empty row at slot 0 while preserving the vertical merge.")
    }

    pub fn generate_empty_row_delete(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::EMPTY_ROW_DELETE_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "delete_empty_table_row",
            "Propose deleting the locally specified empty row at slot 0.")
    }

    pub const EMPTY_COLUMN_DELETE_PROMPT: &'static str = "로컬에서 지정한 빈 열 삭제를 제안하세요.";

    pub fn generate_empty_column_delete(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::EMPTY_COLUMN_DELETE_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "delete_empty_table_column",
            "Propose deleting the locally specified empty column at slot 0.")
    }

    pub const SIMPLE_COLUMN_PROMPT: &'static str = "로컬에서 지정한 빈 열 삽입을 제안하세요.";

    pub fn generate_simple_column(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::SIMPLE_COLUMN_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "insert_simple_table_column",
            "Propose inserting the locally specified empty column at slot 0.")
    }

    pub fn generate_subdivision(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        self.send_single_slot_tool(
            request, key, cancellation, timeout, "split_table_cell_into",
            "Propose applying the locally selected subdivision to slot 0.",
        )
    }

    /// N005: the fixed start of a chosen-grid request. The approved request continues with the
    /// user's short instruction only; the selected cell's text, address and file are not sent.
    pub const SUBDIVISION_GRID_PROMPT: &'static str = "로컬에서 선택한 비병합 셀 하나를 사용자 지시에 맞게 나눌 행 수와 열 수를 제안하세요. 각 축은 1~8이며 1행 × 1열은 제안하지 마세요.";
    /// The longest approved chosen-grid request, in bytes.
    pub const SUBDIVISION_GRID_PROMPT_BYTES: usize = 1024;

    /// N005: the model chooses the grid of the locally sealed cell. Returns rows and columns that
    /// pass the shared body cell gate (1..=8 per axis, not 1×1); anything else is refused here.
    /// The caller still binds the grid to the sealed cell and dry-runs it on a copy before review.
    pub fn generate_subdivision_grid(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(u16, u16), ModelFailure> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Arguments {
            rows: u16,
            columns: u16,
        }
        if !request.prompt.starts_with(Self::SUBDIVISION_GRID_PROMPT)
            || request.prompt.len() > Self::SUBDIVISION_GRID_PROMPT_BYTES
        {
            return Err(ModelFailure::InvalidPrompt);
        }
        let arguments = self.send_strict_tool(
            request, key, cancellation, timeout, None, "split_table_cell_into",
            "Propose the number of rows and columns into which the locally selected unmerged table cell is split.",
            json!({
                "type":"object",
                "properties":{
                    "rows":{"type":"integer","enum":[1,2,3,4,5,6,7,8]},
                    "columns":{"type":"integer","enum":[1,2,3,4,5,6,7,8]}
                },
                "required":["rows","columns"],"additionalProperties":false
            }),
        )?;
        let Arguments { rows, columns } = serde_json::from_str(&arguments).map_err(|_| ModelFailure::InvalidResponse)?;
        if !crate::supports_body_cell_subdivision_dimensions(rows, columns) {
            return Err(ModelFailure::InvalidResponse);
        }
        Ok((rows, columns))
    }

    #[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
    pub fn generate_line_numbers_loopback(
        port: u16, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        Self::loopback(port).generate_line_numbers(request, key, cancellation, timeout)
    }

    pub fn generate_line_numbers(&self, request: GenerationRequest<'_>, key: &ApiKey,
        cancellation: &Cancellation, timeout: Duration) -> Result<(), ModelFailure> {
        self.send_single_slot_tool(
            request, key, cancellation, timeout, "set_section_line_numbers",
            "Propose applying the locally selected line-number settings to slot 0.",
        )
    }

    #[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
    pub fn generate_style_rename_loopback(
        port: u16, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        Self::loopback(port).generate_style_rename(request, key, cancellation, timeout)
    }

    pub const STYLE_RENAME_PROMPT: &str = "로컬 슬롯의 문단 스타일 이름 변경을 제안하세요.";

    pub fn generate_style_rename(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::STYLE_RENAME_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(
            request, key, cancellation, timeout, "rename_paragraph_style",
            "Propose the locally specified paragraph style rename at slot 0.",
        )
    }

    pub const SOLID_BACKGROUND_PROMPT: &str = "로컬에서 지정한 구역 단색 배경을 적용하는 도구를 제안하세요.";

    pub fn generate_solid_background(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::SOLID_BACKGROUND_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "set_section_solid_background",
            "Propose the locally selected solid page background at slot 0.")
    }

    pub const MASTER_LINE_PROMPT: &str = "로컬에서 지정한 한 줄 바탕쪽을 적용하는 도구를 제안하세요.";

    pub fn generate_master_line(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::MASTER_LINE_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "set_section_master_line",
            "Propose applying the locally selected master page line at slot 0.")
    }

    pub const DELETE_MASTER_LINE_PROMPT: &str = "로컬에서 지정한 한 줄 바탕쪽을 삭제하는 도구를 제안하세요.";

    pub fn generate_delete_master_line(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::DELETE_MASTER_LINE_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "delete_section_master_line",
            "Propose deleting the locally selected master page line at slot 0.")
    }

    pub const HEADER_FOOTER_ALIGNMENT_PROMPT: &str = "로컬에서 선택한 머리말 또는 꼬리말의 가운데 정렬 도구를 제안하세요.";

    pub fn generate_header_footer_alignment(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::HEADER_FOOTER_ALIGNMENT_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "center_header_footer_paragraph",
            "Propose centering the locally selected header or footer paragraph at slot 0.")
    }

    pub const NEXT_STYLE_PROMPT: &str = "로컬 슬롯의 다음 문단 스타일 변경을 제안하세요.";
    pub const BODY_FORMAT_PROMPT: &str = "로컬에서 검토한 선택 본문 글자 서식 변경을 제안하세요.";
    pub const BODY_WEIGHT_PROMPT: &str = "로컬에서 검토한 선택 본문 굵기 변경을 제안하세요.";
    pub const BODY_PARAGRAPH_FORMAT_PROMPT: &str = "로컬에서 검토한 본문 한 문단의 서식 변경을 제안하세요.";
    pub const APPLY_STYLE_PROMPT: &str = "로컬 슬롯의 기존 문단 스타일 적용을 제안하세요.";
    pub const STORED_LIST_PROMPT: &str = "로컬 슬롯에서 확인한 저장 문단 목록 변경을 제안하세요.";
    pub const BASIC_LIST_CREATE_PROMPT: &str = "로컬 슬롯에서 확인한 기본 목록 생성을 제안하세요.";
    pub const OUTLINE_PROMPT: &str = "로컬 슬롯의 구역 개요 수준 변경을 제안하세요.";
    pub const NUMBERING_CLONE_PROMPT: &str = "로컬 슬롯의 문단 번호 모양 복제를 제안하세요.";

    pub fn generate_outline(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::OUTLINE_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "set_paragraph_outline",
            "Propose the locally specified paragraph outline change at slot 0.")
    }

    pub fn generate_numbering_clone(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::NUMBERING_CLONE_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "clone_paragraph_numbering",
            "Propose the locally specified paragraph numbering clone at slot 0.")
    }

    pub fn generate_next_style(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::NEXT_STYLE_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "set_next_paragraph_style",
            "Propose the locally specified next paragraph style at slot 0.")
    }

    pub fn generate_body_weight(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration, weight: bool,
    ) -> Result<(), ModelFailure> {
        let (prompt, tool, description) = if weight {
            (Self::BODY_WEIGHT_PROMPT, "set_body_selection_weight",
                "Propose the locally configured body selection weight at slot 0.")
        } else {
            (Self::BODY_FORMAT_PROMPT, "set_body_selection_format",
                "Propose the locally configured body selection formatting at slot 0.")
        };
        if request.prompt != prompt {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, tool, description)
    }
    pub fn generate_body_paragraph_format(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::BODY_PARAGRAPH_FORMAT_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "set_body_paragraph_format",
            "Propose the locally configured body paragraph formatting at slot 0.")
    }

    pub fn generate_apply_style(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::APPLY_STYLE_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "apply_stored_paragraph_style",
            "Propose the locally selected stored paragraph style at slot 0.")
    }

    pub const NESTED_TOP_CAPTION_PROMPT: &'static str = "로컬에서 선택한 중첩 표의 위쪽 캡션 변경을 제안하세요.";
    pub const NESTED_BOTTOM_CAPTION_PROMPT: &'static str = "로컬에서 선택한 중첩 표의 아래쪽 캡션 변경을 제안하세요.";
    pub const NESTED_LEFT_CAPTION_PROMPT: &'static str = "로컬에서 선택한 중첩 표의 왼쪽 캡션 변경을 제안하세요.";
    pub const NESTED_RIGHT_CAPTION_PROMPT: &'static str = "로컬에서 선택한 중첩 표의 오른쪽 캡션 변경을 제안하세요.";

    pub fn generate_nested_side_caption(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
        direction: crate::NestedCaptionDirection,
    ) -> Result<(), ModelFailure> {
        let (prompt, tool, description) = match direction {
            crate::NestedCaptionDirection::Left => (Self::NESTED_LEFT_CAPTION_PROMPT, "replace_nested_left_caption",
                "Propose the locally configured nested table left caption replacement at slot 0."),
            crate::NestedCaptionDirection::Right => (Self::NESTED_RIGHT_CAPTION_PROMPT, "replace_nested_right_caption",
                "Propose the locally configured nested table right caption replacement at slot 0."),
            crate::NestedCaptionDirection::Vertical(_) => return Err(ModelFailure::InvalidPrompt),
        };
        if request.prompt != prompt { return Err(ModelFailure::InvalidPrompt); }
        self.send_single_slot_tool(request, key, cancellation, timeout, tool, description)
    }

    pub fn generate_nested_bottom_caption(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::NESTED_BOTTOM_CAPTION_PROMPT { return Err(ModelFailure::InvalidPrompt); }
        self.send_single_slot_tool(request, key, cancellation, timeout, "replace_nested_bottom_caption",
            "Propose the locally configured nested table lower caption replacement at slot 0.")
    }

    pub fn generate_nested_top_caption(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::NESTED_TOP_CAPTION_PROMPT { return Err(ModelFailure::InvalidPrompt); }
        self.send_single_slot_tool(request, key, cancellation, timeout, "replace_nested_top_caption",
            "Propose the locally configured nested table upper caption replacement at slot 0.")
    }

    pub const NESTED_TOP_CAPTION_CREATE_PROMPT: &'static str = "로컬에서 선택한 중첩 표의 위쪽 캡션 추가를 제안하세요.";
    pub const NESTED_BOTTOM_CAPTION_CREATE_PROMPT: &'static str = "로컬에서 선택한 중첩 표의 아래쪽 캡션 추가를 제안하세요.";
    pub const NESTED_TOP_CAPTION_DELETE_PROMPT: &'static str = "로컬에서 선택한 중첩 표의 위쪽 캡션 삭제를 제안하세요.";
    pub const NESTED_BOTTOM_CAPTION_DELETE_PROMPT: &'static str = "로컬에서 선택한 중첩 표의 아래쪽 캡션 삭제를 제안하세요.";

    /// The fixed prompt, tool name and tool description for adding or deleting one nested table caption.
    pub fn nested_caption_lifecycle_wire(
        direction: crate::NestedVerticalCaption, create: bool,
    ) -> (&'static str, &'static str, &'static str) {
        use crate::NestedVerticalCaption::{Bottom, Top};
        match (direction, create) {
            (Top, true) => (Self::NESTED_TOP_CAPTION_CREATE_PROMPT, "create_nested_top_caption",
                "Propose adding the locally written upper caption to the selected nested table at slot 0."),
            (Bottom, true) => (Self::NESTED_BOTTOM_CAPTION_CREATE_PROMPT, "create_nested_bottom_caption",
                "Propose adding the locally written lower caption to the selected nested table at slot 0."),
            (Top, false) => (Self::NESTED_TOP_CAPTION_DELETE_PROMPT, "delete_nested_top_caption",
                "Propose deleting the locally confirmed upper caption of the selected nested table at slot 0."),
            (Bottom, false) => (Self::NESTED_BOTTOM_CAPTION_DELETE_PROMPT, "delete_nested_bottom_caption",
                "Propose deleting the locally confirmed lower caption of the selected nested table at slot 0."),
        }
    }

    pub fn generate_nested_caption_lifecycle(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
        direction: crate::NestedVerticalCaption, create: bool,
    ) -> Result<(), ModelFailure> {
        let (prompt, tool, description) = Self::nested_caption_lifecycle_wire(direction, create);
        if request.prompt != prompt { return Err(ModelFailure::InvalidPrompt); }
        self.send_single_slot_tool(request, key, cancellation, timeout, tool, description)
    }

    pub const TABLE_ROW_SPLIT_PROMPT: &'static str = "로컬에서 확인한 행 경계에서 표를 나누도록 제안하세요.";

    pub fn generate_table_row_split(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::TABLE_ROW_SPLIT_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "split_table",
            "Propose splitting the table at the locally confirmed row boundary at slot 0.")
    }

    pub const SECTION_COLUMNS_PROMPT: &'static str = "로컬에서 선택한 구역 단 설정을 제안하세요.";

    pub fn generate_section_columns(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::SECTION_COLUMNS_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "set_columns",
            "Propose applying the locally chosen section columns at slot 0.")
    }

    pub fn generate_basic_list_edit(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
        stored: bool,
    ) -> Result<(), ModelFailure> {
        let (prompt, tool, description) = if stored {
            (Self::STORED_LIST_PROMPT, "change_stored_paragraph_list",
                "Propose the locally selected stored paragraph list change at slot 0.")
        } else {
            (Self::BASIC_LIST_CREATE_PROMPT, "create_basic_paragraph_list",
                "Propose the locally configured basic paragraph list creation at slot 0.")
        };
        if request.prompt != prompt {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, tool, description)
    }

    pub const SECTION_BREAK_PROMPT: &'static str = "로컬에서 확인한 본문 구역 나누기를 제안하세요.";

    pub fn generate_section_break(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::SECTION_BREAK_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "split_body_section",
            "Propose splitting the locally verified body section at slot 0.")
    }

    pub fn generate_page_hide(&self, request: GenerationRequest<'_>, key: &ApiKey,
        cancellation: &Cancellation, timeout: Duration) -> Result<(), ModelFailure> {
        self.send_single_slot_tool(
            request, key, cancellation, timeout, "set_page_hide",
            "Propose applying the local page hiding settings to slot 0.",
        )
    }

    pub const HEADER_FOOTER_CREATION_PROMPT: &str = "로컬에서 확인한 빈 머리말 또는 꼬리말 만들기를 제안하세요.";
    pub const HEADER_FOOTER_DELETION_PROMPT: &str = "로컬에서 확인한 직접 선언 머리말 또는 꼬리말 삭제를 제안하세요.";

    pub fn generate_header_footer_deletion(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::HEADER_FOOTER_DELETION_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "delete_direct_header_footer",
            "Propose deleting the locally verified direct header or footer at slot 0.")
    }

    pub fn generate_header_footer_creation(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::HEADER_FOOTER_CREATION_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "create_empty_header_footer",
            "Propose the locally verified empty header or footer at slot 0.")
    }

    pub const HEADER_FOOTER_BOLD_PROMPT: &str = "로컬에서 선택한 머리말 또는 꼬리말을 굵게 하는 도구를 제안하세요.";

    pub fn generate_header_footer_bold(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::HEADER_FOOTER_BOLD_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "bold_header_footer_line",
            "Propose bolding the locally selected header or footer line at slot 0.")
    }

    pub const BLANK_TABLE_PROMPT: &str = "로컬 슬롯의 빈 표 삽입을 제안하세요.";

    pub fn generate_blank_table(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::BLANK_TABLE_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "insert_blank_table",
            "Propose inserting the locally reviewed blank table at slot 0.")
    }

    pub const BODY_PARAGRAPH_INSERT_PROMPT: &str = "로컬 슬롯의 본문 여러 문단 삽입을 제안하세요.";

    pub fn generate_body_paragraph_insert(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::BODY_PARAGRAPH_INSERT_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "insert_body_paragraphs",
            "Propose inserting the locally entered body paragraphs at slot 0.")
    }

    pub const STYLE_CREATE_PROMPT: &str = "로컬 슬롯의 문단 스타일 생성을 제안하세요.";

    pub fn generate_style_create(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::STYLE_CREATE_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "create_paragraph_style",
            "Propose creating the locally specified paragraph style at slot 0.")
    }

    pub const HEADER_FOOTER_TEXT_PROMPT: &str = "로컬에서 지정한 머리말 또는 꼬리말의 한 줄 치환 도구를 제안하세요.";

    pub fn generate_header_footer_text(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::HEADER_FOOTER_TEXT_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "replace_header_footer_line",
            "Propose applying the locally entered header or footer line at slot 0.")
    }

    pub const STORED_SUM_PROMPT: &str = "로컬 슬롯의 저장 합계 갱신을 제안하세요.";

    pub fn generate_stored_sum(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::STORED_SUM_PROMPT { return Err(ModelFailure::InvalidPrompt); }
        self.send_single_slot_tool(request, key, cancellation, timeout, "refresh_stored_sum",
            "Propose refreshing the locally reviewed stored table sum at slot 0.")
    }

    /// The request continues with the current expression and number format of the local slot.
    pub const STORED_FORMULA_EDIT_PROMPT: &str = "로컬 슬롯의 저장 수식과 표시 형식 변경을 제안하세요. 직접 셀 참조의 SUM 또는 AVERAGE만 씁니다.";

    /// Returns the proposed expression and number format. The caller evaluates both on the document.
    pub fn generate_stored_formula_edit(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(String, String), ModelFailure> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Arguments {
            slot: usize,
            expression: String,
            format: String,
        }
        const FORMATS: [&str; 6] = ["%.0f", "%.1f", "%.2f", "%.0f,", "%.1f,", "%.2f,"];
        if !request.prompt.starts_with(Self::STORED_FORMULA_EDIT_PROMPT) || request.prompt.len() > 256 {
            return Err(ModelFailure::InvalidPrompt);
        }
        let arguments = self.send_strict_tool(
            request, key, cancellation, timeout, None, "edit_stored_table_formula",
            "Propose a direct SUM or AVERAGE cell reference expression and a number format for the stored table formula at slot 0.",
            json!({
                "type":"object",
                "properties":{
                    "slot":{"type":"integer","enum":[0]},
                    "expression":{"type":"string","maxLength":40},
                    "format":{"type":"string","enum":FORMATS}
                },
                "required":["slot","expression","format"],"additionalProperties":false
            }),
        )?;
        let Arguments { slot: 0, expression, format } = serde_json::from_str(&arguments)
            .map_err(|_| ModelFailure::InvalidResponse)?
        else { return Err(ModelFailure::InvalidResponse) };
        if expression.len() > 40 || !(expression.starts_with("=SUM(") || expression.starts_with("=AVERAGE("))
            || !expression.ends_with(')') || !expression.bytes().all(|byte| byte.is_ascii_graphic())
            || !FORMATS.contains(&format.as_str())
        {
            return Err(ModelFailure::InvalidResponse);
        }
        Ok((expression, format))
    }

    pub const FORMULA_FILL_PROMPT: &str = "로컬 슬롯의 표 수식 채우기를 제안하세요.";

    pub fn generate_formula_fill(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::FORMULA_FILL_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "fill_table_formulas",
            "Propose applying the locally prepared table formula fill at slot 0.")
    }

    pub const COPY_FILL_PROMPT: &str = "로컬 슬롯의 같은 값 채우기를 제안하세요.";

    pub fn generate_copy_fill(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::COPY_FILL_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "fill_table_copies",
            "Propose copying the locally prepared seed cell values at slot 0.")
    }

    pub const MONTH_FILL_PROMPT: &str = "로컬 슬롯의 한 달 간격 날짜 채우기를 제안하세요.";

    pub fn generate_month_fill(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::MONTH_FILL_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "fill_month_dates",
            "Propose the locally prepared monthly date fill at slot 0.")
    }

    pub const DATE_INTERVAL_FILL_PROMPT: &str = "로컬 슬롯의 표 날짜 채우기를 제안하세요.";

    pub fn generate_date_interval_fill(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::DATE_INTERVAL_FILL_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "fill_interval_dates",
            "Propose applying the locally prepared date fill at slot 0.")
    }

    pub const SECTION_TABS_PROMPT: &str = "로컬 슬롯의 구역 기본 탭 간격 적용을 제안하세요.";

    pub fn generate_section_tabs(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::SECTION_TABS_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "set_section_default_tabs",
            "Propose applying the local section default tab interval to slot 0.")
    }

    pub const SECTION_PAPER_PROMPT: &str = "로컬 슬롯의 구역 용지 설정 적용을 제안하세요.";

    pub fn generate_section_paper(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::SECTION_PAPER_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "set_section_paper",
            "Propose applying the locally specified paper setup to slot 0.")
    }

    /// G053: the scope and inclusion stay local; only this prompt and slot 0 are sent.
    pub const SECTION_PAGE_BORDER_PROMPT: &str = "로컬 슬롯의 구역 쪽 테두리 범위 적용을 제안하세요.";

    pub fn generate_section_page_border(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::SECTION_PAGE_BORDER_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "set_section_page_border",
            "Propose applying the locally specified page border scope and inclusion to slot 0.")
    }

    /// G054: the colors, angle and parity stay local; only this prompt and slot 0 are sent.
    pub const SECTION_GRADIENT_PROMPT: &str = "로컬 슬롯의 구역 두 색 그러데이션 배경 적용을 제안하세요.";

    pub fn generate_section_gradient(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::SECTION_GRADIENT_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "set_section_page_gradient",
            "Propose applying the locally specified two-color page gradient to slot 0.")
    }

    /// G056: the section range and its paper stay local; only this prompt and slot 0 are sent.
    pub const SECTION_PAPER_RANGE_PROMPT: &str = "로컬 슬롯의 구역 범위 용지 설정 적용을 제안하세요.";

    pub fn generate_section_paper_range(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::SECTION_PAPER_RANGE_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "set_section_paper_range",
            "Propose applying the locally specified paper setup to the section range at slot 0.")
    }

    /// G057: the master text and its position stay local; only this prompt and slot 0 are sent.
    pub const MASTER_POSITION_PROMPT: &str = "로컬 슬롯의 바탕쪽 가로 위치 적용을 제안하세요.";

    pub fn generate_master_position(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(), ModelFailure> {
        if request.prompt != Self::MASTER_POSITION_PROMPT {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.send_single_slot_tool(request, key, cancellation, timeout, "set_section_master_position",
            "Propose moving the locally specified one-line master text to the position at slot 0.")
    }

    fn send_single_slot_tool(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
        tool: &str, description: &str,
    ) -> Result<(), ModelFailure> {
        let arguments = self.send_strict_tool(
            request, key, cancellation, timeout, None, tool, description,
            json!({
                "type": "object", "properties": {"slot":{"type":"integer","enum":[0]}},
                "required": ["slot"], "additionalProperties": false
            }),
        )?;
        match serde_json::from_str(&arguments) {
            Ok(SingleSlotArguments { slot: 0 }) => Ok(()),
            _ => Err(ModelFailure::InvalidResponse),
        }
    }

    fn send_strict_tool(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
        references: Option<ModelReferenceData>, tool: &str, description: &str, parameters: Value,
    ) -> Result<String, ModelFailure> {
        let budget = RequestBudget::new(cancellation, timeout)?;
        budget.remaining()?;
        request.validate(ProviderId::OpenAiResponses)?;
        if request.selection.name() != OPENAI_BOOKMARK_MODEL {
            return Err(ModelFailure::InvalidModel);
        }
        if let Some(port) = self.strict_port() {
            let tool = crate::model_runtime::StrictTool { name: tool, description, parameters };
            return port.call_strict_tool(request, references, tool, key, cancellation, budget.remaining()?);
        }
        let mut payload = request_payload(&request, request_input(&request, references)?);
        payload["tools"] = json!([{
            "type": "function", "name": tool, "strict": true,
            "description": description,
            "parameters": parameters
        }]);
        payload["tool_choice"] = json!({"type":"function","name":tool});
        payload["parallel_tool_calls"] = json!(false);
        let bytes = serde_json::to_vec(&payload).map_err(|_| ModelFailure::InvalidPrompt)?;
        let response = post_json(
            self.endpoint, request.selection, key, bytes, &budget,
        )?;
        budget.remaining()?;
        completed_arguments(&response, tool)
    }
}

impl crate::model_runtime::StrictToolPort for OpenAiResponses {
    fn call_strict_tool(
        &self, request: GenerationRequest<'_>, references: Option<ModelReferenceData>,
        tool: crate::model_runtime::StrictTool<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        self.send_strict_tool(request, key, cancellation, timeout, references, tool.name, tool.description, tool.parameters)
    }

    fn supports_strict_tool(&self, selection: &crate::model_runtime::ModelSelection) -> bool {
        crate::model_runtime::tool_support::supports_tool(selection, crate::model_runtime::tool_support::AgentTool::StrictFunction)
    }
}

fn completed_arguments(bytes: &[u8], tool: &str) -> Result<String, ModelFailure> {
    let response: BookmarkResponse = serde_json::from_slice(bytes).map_err(|_| ModelFailure::InvalidResponse)?;
    complete(&response.status)?;
    let [item]: [BookmarkOutput; 1] = response.output.try_into().map_err(|_| ModelFailure::InvalidResponse)?;
    if item.kind != "function_call" || item.name != tool || item.call_id.is_empty() || item.call_id.len() > 128
        || !item.call_id.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
    {
        return Err(ModelFailure::InvalidResponse);
    }
    complete(&item.status)?;
    Ok(item.arguments)
}

fn complete(status: &str) -> Result<(), ModelFailure> {
    match status {
        "completed" => Ok(()),
        "incomplete" | "queued" | "in_progress" => Err(ModelFailure::Incomplete),
        _ => Err(ModelFailure::InvalidResponse),
    }
}
