use super::{WindowState, invalidate};
use crate::agent_edit_controller::{ReviewApplication, ReviewDecision};
use crate::model_job::CandidateReviewEnd;
use crate::agent_review::{
    AddBookmarkCall, AgentReviewText, AgentToolCall, AgentToolPortError, BookmarkTarget, DeleteBookmarkCall, DeleteBookmarkTarget,
    RenameBookmarkCall, RenameBookmarkTarget, SplitPrimaryCall, SplitPrimaryTarget, WindowAgentReview,
};
use crate::model_dialog::confirm_structured_agent_edit;
use jueony_editor_native::TableDateStep;
use jueony_editor_native::model_runtime::Cancellation;
use windows::Win32::Foundation::{HWND, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetActiveWindow, GetFocus, IsWindowEnabled, SetFocus,
};
use windows::Win32::UI::WindowsAndMessaging::{IsChild, IsWindow, PostMessageW, WM_APP};

pub(super) const AGENT_APPLY_MESSAGE: u32 = WM_APP + 32;
/// G048: the notice when the column width Agent is asked on an HWP document.
pub(super) const AGENT_COLUMN_WIDTH_HWPX_ONLY: &str = "열 너비(mm) 제안은 HWPX 문서의 표에서만 사용할 수 있습니다.";

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct RepeatedRowWorkspace(Option<(
    std::path::PathBuf, Option<jueony_editor_native::workspaces::WorkspaceId>, u64,
)>);

impl RepeatedRowWorkspace {
    /// A document outside every workspace, for review tests that run without a window.
    #[cfg(test)]
    pub(crate) fn unbound() -> Self {
        Self(None)
    }

    fn from_store(store: Option<&jueony_editor_native::workspaces::WorkspaceStore>) -> Self {
        Self(store.map(|store| {
            (store.directory().to_owned(), store.state().active_workspace(), store.state().revision())
        }))
    }
}

impl WindowState {
    pub(super) fn repeated_row_workspace(&self) -> std::io::Result<RepeatedRowWorkspace> {
        self.tab_protection_store().map(|store| RepeatedRowWorkspace::from_store(store.as_ref()))
    }

    pub(super) fn month_fill_workspace(&self) -> Option<RepeatedRowWorkspace> {
        if !self.tsf.try_borrow().is_ok_and(|slot|
            slot.as_ref().is_none_or(|session| !session.lock_is_active() && session.document_change_ready()))
        {
            return None;
        }
        let store = self.tab_protection_store();
        if super::window_tabs::document_protection(&store, self.preview.borrow().file_path())
            != super::document_tab_session::TabProtection::Unprotected
        {
            return None;
        }
        Some(RepeatedRowWorkspace::from_store(store.ok()?.as_ref()))
    }

    pub(super) fn stored_sum_target_is_current(&self, target: &crate::preview::table_calculation::StoredSumReview) -> bool {
        self.month_fill_workspace().as_ref() == Some(&target.workspace)
            && self.preview.borrow().check_agent_stored_sum(self.active_document_tab().map(|tab| tab.get()), target).is_ok()
    }

    pub(super) fn formula_fill_target_is_current(&self, target: &crate::preview::formula_fill_agent::FormulaFillReview) -> bool {
        self.month_fill_workspace().as_ref() == Some(&target.workspace)
            && self.preview.borrow().check_agent_formula_fill(self.active_document_tab().map(|tab| tab.get()), target).is_ok()
    }

    pub(super) fn capture_agent_formula_fill_request(&self, hwnd: HWND) -> Result<Option<crate::preview::formula_fill_agent::FormulaFillReview>, String> {
        let workspace = self.month_fill_workspace().ok_or("현재 표나 업무를 편집할 수 없습니다.")?;
        let tab = self.active_document_tab();
        let selection = self.preview.borrow().formula_fill_target().ok_or("행·열 또는 직사각형 셀 범위를 선택하세요.")?;
        let Some(template) = crate::story_dialog::edit_single_line(
            hwnd, "AI 표 수식 채우기", "선택의 첫 셀에 넣을 수식입니다. 직사각형은 왼쪽 위 셀이 기준입니다. 입력은 전송되지 않습니다.", "",
        ).map_err(|error| error.to_string())? else { return Ok(None); };
        if tab != self.active_document_tab() || self.month_fill_workspace().as_ref() != Some(&workspace) {
            return Err("현재 표나 업무가 바뀌었습니다.".into());
        }
        self.preview.borrow().capture_agent_formula_fill(tab.map(|id| id.get()), workspace, selection, template)
            .map(Some).map_err(|error| error.to_string())
    }

    pub(super) fn capture_agent_date_fill_request(
        &self, hwnd: HWND, month_shortcut: bool,
    ) -> Result<Option<crate::preview::month_fill_agent::MonthFillTarget>, String> {
        let workspace = self.month_fill_workspace().ok_or("현재 문서의 표를 편집할 수 없습니다.")?;
        let tab = self.active_document_tab();
        let step = if month_shortcut {
            TableDateStep::Months(1)
        } else {
            let selection = self.preview.borrow().agent_date_fill_selection()
                .ok_or("날짜 기준 셀이 있는 행·열이나 직사각형 범위를 선택하세요.")?;
            let Some(input) = crate::story_dialog::edit_single_line(
                hwnd, "AI 표 날짜 채우기 간격",
                "1 = 하루, 2 = 1년, 3 = 한 주. 직접 입력: 일 -2, 월 2, 년 3. 간격과 날짜는 전송되지 않습니다.", "1",
            ).map_err(|error| error.to_string())? else { return Ok(None); };
            if tab != self.active_document_tab() || self.month_fill_workspace().as_ref() != Some(&workspace)
                || self.preview.borrow().agent_date_fill_selection() != Some(selection)
            {
                return Err("현재 표나 업무가 바뀌었습니다.".into());
            }
            match input.trim() {
                "1" => TableDateStep::Days(1),
                "2" => TableDateStep::Years(1),
                "3" => TableDateStep::Days(7),
                value => {
                    let mut parts = value.split_ascii_whitespace();
                    let (Some(unit), Some(count), None) = (parts.next(), parts.next(), parts.next()) else {
                        return Err("1, 2, 3 또는 단위와 0이 아닌 정수를 입력하세요. 예: 월 -2".into());
                    };
                    let count = count.parse::<i32>().ok().filter(|count| *count != 0)
                        .ok_or("날짜 간격은 0이 아닌 정수여야 합니다.")?;
                    match unit {
                        "일" => TableDateStep::Days(count),
                        "월" => TableDateStep::Months(count),
                        "년" => TableDateStep::Years(count),
                        _ => return Err("날짜 간격 단위로 일, 월, 년 중 하나를 입력하세요.".into()),
                    }
                }
            }
        };
        self.preview.borrow().capture_agent_month_fill(tab.map(|id| id.get()), workspace, step, month_shortcut)
            .map(Some).map_err(|error| error.to_string())
    }

    pub(super) fn month_fill_target_is_current(&self, target: &crate::preview::month_fill_agent::MonthFillTarget) -> bool {
        self.month_fill_workspace().as_ref() == Some(&target.workspace)
            && self.preview.borrow().check_agent_month_fill(self.active_document_tab().map(|tab| tab.get()), target).is_ok()
    }
    pub(super) fn review_local_paragraph_tabs(&self, hwnd: HWND) {
        use super::window_paragraph_tabs::{format_tabs, parse_tabs};

        if self.file_prompt.replace(true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        let staged = (|| {
            if !self.close_find_dialog() || !self.drain_tsf(hwnd, false) || self.tsf_is_composing() {
                return Err("한글 입력 조합이나 열린 대화상자를 마친 뒤 검토하세요.".to_owned());
            }
            if self.model_session.has_request() || self.model_session.has_review() {
                return Err("이미 진행 중인 AI 요청이 있습니다.".to_owned());
            }
            let scope = self.next_style_scope()?;
            let target = self.capture_formatting_target(hwnd).ok_or("현재 서식 대상을 확인할 수 없습니다.")?;
            let old = {
                let preview = self.preview.borrow();
                preview.agent_body_insert_position().map_err(|error| error.to_string())?;
                preview.current_paragraph_tabs().map_err(|_| "일반 본문 문단의 탭 설정을 읽을 수 없습니다.")?.2
            };
            let initial = format_tabs(&old).ok_or("현재 문단의 탭 종류를 편집할 수 없습니다.")?;
            let edit = crate::story_dialog::edit_single_line(
                hwnd, "문단 탭 설정 검토", "자동 탭(0/1); 위치(HWPUNIT):정렬:채움(0–3)", &initial,
            ).map_err(|error| error.to_string())?;
            let Some(edit) = edit else { return Ok(None) };
            let tabs = parse_tabs(&edit).ok_or("자동 탭과 위치:정렬:채움 값을 확인하세요.")?;
            let preview = self.preview.borrow();
            if !self.formatting_target_matches(&preview, &target) || scope != self.next_style_scope()? {
                return Err("서식을 열었을 때의 대상이 변경되었습니다.".to_owned());
            }
            self.model_session.prepare_paragraph_tabs(&preview, scope, tabs).map(Some)
        })();
        match staged {
            Ok(Some(review)) => self.confirm_staged_agent_review(hwnd, Ok(review)),
            Ok(None) => {}
            Err(message) => self.set_notice(hwnd, message),
        }
        self.file_prompt.set(false);
        self.tsf_update(hwnd);
    }

    pub(super) fn review_local_numbering_clear(&self, hwnd: HWND) {
        if self.file_prompt.replace(true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        let staged = (|| {
            if !self.close_find_dialog() || !self.drain_tsf(hwnd, false) || self.tsf_is_composing() {
                return Err("한글 입력 조합이나 열린 대화상자를 마친 뒤 검토하세요.".to_owned());
            }
            let scope = self.next_style_scope()?;
            self.model_session.prepare_numbering_clear(&self.preview.borrow(), scope)
        })();
        self.confirm_staged_agent_review(hwnd, staged);
        self.file_prompt.set(false);
        self.tsf_update(hwnd);
    }

    pub(super) fn review_local_numbering_creation(&self, hwnd: HWND) {
        self.review_local_list_creation(hwnd, || self.choose_basic_list_creation(hwnd, false));
    }

    pub(super) fn review_local_bullet_creation(&self, hwnd: HWND) {
        self.review_local_list_creation(hwnd, || self.choose_basic_list_creation(hwnd, true));
    }

    fn review_local_list_creation(
        &self, hwnd: HWND,
        choose: impl FnOnce() -> Result<Option<crate::agent_review::basic_list_create::BasicListCreation>, &'static str>,
    ) {
        if self.file_prompt.replace(true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        let staged = (|| {
            if !self.close_find_dialog() || !self.drain_tsf(hwnd, false) || self.tsf_is_composing() {
                return Err("한글 입력 조합이나 열린 대화상자를 마친 뒤 검토하세요.".to_owned());
            }
            if self.model_session.has_request() || self.model_session.has_review() {
                return Err("이미 진행 중인 AI 요청이 있습니다.".into());
            }
            let scope = self.next_style_scope()?;
            let target = self.capture_formatting_target(hwnd).ok_or("현재 서식 대상을 확인할 수 없습니다.")?;
            if self.preview.borrow().agent_body_insert_position().is_err() {
                return Err("목록이 없는 일반 본문 문단에 캐럿을 놓으세요.".into());
            }
            let Some(list) = choose()? else {
                return Ok(None);
            };
            let preview = self.preview.borrow();
            if !self.formatting_target_matches(&preview, &target) || scope != self.next_style_scope()? {
                return Err("서식을 열었을 때의 대상이 변경되었습니다.".into());
            }
            self.model_session.prepare_basic_list_create(&preview, scope, list).map(Some)
        })();
        match staged {
            Ok(Some(review)) => self.confirm_staged_agent_review(hwnd, Ok(review)),
            Ok(None) => {}
            Err(message) => self.set_notice(hwnd, message),
        }
        self.file_prompt.set(false);
        self.tsf_update(hwnd);
    }

    pub(super) fn review_local_header_footer(&self, hwnd: HWND, kind: jueony_editor_native::HeaderFooterKind, delete: bool) {
        if self.file_prompt.replace(true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        if self.close_find_dialog() && self.drain_tsf(hwnd, false) && !self.tsf_is_composing() {
            let staged = self.active_document_tab().ok_or_else(|| "검토할 문서 탭을 선택하세요.".to_owned())
                .and_then(|tab| {
                    let preview = self.preview.borrow();
                    if delete {
                        self.model_session.prepare_header_footer_deletion(&preview, tab, kind)
                    } else {
                        self.model_session.prepare_header_footer_creation(&preview, tab, kind)
                    }
                });
            self.confirm_staged_agent_review(hwnd, staged);
        } else {
            self.set_notice(hwnd, "한글 입력 조합이나 열린 대화상자를 마친 뒤 검토하세요.");
        }
        self.file_prompt.set(false);
        self.tsf_update(hwnd);
    }

    pub(super) fn candidate_workspace_changed(&self, hwnd: HWND) {
        self.candidate_activity.take();
        self.model_session.stop_candidate_for_workspace_change();
        if self.preview.borrow().notice().is_some_and(|message| message.starts_with("AI 본문 후보 요청 ")) {
            self.set_notice(hwnd, "업무 또는 채팅이 바뀌어 AI 후보 요청을 중지했습니다.");
        }
    }

    pub(super) fn show_candidate_progress(&self, hwnd: HWND, id: usize) {
        let Some(summary) = self.model_session.candidate_summary(id) else { return };
        if summary.end.is_some() || summary.calls.is_empty() { return; }
        let reported = summary.calls.iter().filter(|usage| matches!(usage,
            Some(jueony_editor_native::model_runtime::OpenAiUsage::Reported { .. })
        )).count();
        let message = format!("AI 본문 후보 요청 {}/{}회 시작 · 공급자 사용량 보고 {}회 · Ctrl+Shift+M으로 취소", summary.calls.len(), summary.limit, reported);
        if self.preview.borrow().notice() != Some(message.as_str()) {
            self.set_notice(hwnd, message);
        }
    }

    pub(super) fn review_local_cell_width(&self, hwnd: HWND, millimeters: &str) {
        if self.file_prompt.get() || self.model_session.has_request() || self.model_session.has_review()
            || self.tsf_is_composing() || !self.drain_tsf(hwnd, true)
        {
            return;
        }
        let Some(width) = crate::page_setup_dialog::parse_mm(millimeters) else {
            return self.set_notice(hwnd, "유효한 열 너비(mm)를 입력하세요.");
        };
        let prepared = self.preview.borrow().prepare_agent_cell_width(width);
        match prepared {
            Ok(prepared) => self.confirm_prepared_cell_width(hwnd, prepared),
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
    }

    pub(super) fn capture_agent_cell_width_request(&self, hwnd: HWND) -> Result<Option<crate::preview::table_cell_size::PreparedCellWidth>, String> {
        let (target, _) = self.preview.borrow().table_cell_size_target().ok_or("본문 표 셀 하나를 선택하세요.")?;
        let value = crate::story_dialog::edit_single_line(hwnd, "OpenAI 열 너비 제안", "새 열 너비(mm)를 입력하세요.", "");
        let Some(value) = value.map_err(|error| error.to_string())? else { return Ok(None) };
        let width = crate::page_setup_dialog::parse_mm(&value).ok_or("유효한 열 너비(mm)를 입력하세요.")?;
        let preview = self.preview.borrow();
        preview.verify_table_cell_target(&target).map_err(|_| "검토하던 셀 또는 문서가 바뀌었습니다.")?;
        preview.prepare_agent_cell_width(width).map(Some).map_err(|error| error.to_string())
    }

    /// G048: the new width of the selected cell's column is entered locally, parsed as the size
    /// dialog parses it, and the cell is captured only afterwards; nothing is sent before both pass.
    pub(super) fn capture_agent_column_width_geometry(&self, hwnd: HWND) -> Result<Option<crate::model_job::OpenAiEditRequest>, String> {
        let tab = self.active_document_tab().ok_or("현재 문서 탭이 없습니다.")?;
        if !self.active_document_allows_cell_edit() {
            return Err("현재 문서의 편집 잠금을 확인하세요.".into());
        }
        // The Agent changes HWPX column widths only, so an HWP document is refused before the entry.
        if self.preview.borrow().preferred_format() != jueony_editor_native::DocumentFormat::Hwpx {
            return Err(AGENT_COLUMN_WIDTH_HWPX_ONLY.into());
        }
        let (target, _) = self.preview.borrow().table_cell_size_target().ok_or("본문 표 셀 하나를 선택하세요.")?;
        let value = crate::story_dialog::edit_single_line(hwnd, "OpenAI 열 너비(mm) 제안", "선택한 열의 새 너비(mm)를 입력하세요.", "");
        let Some(value) = value.map_err(|error| error.to_string())? else { return Ok(None) };
        let width = crate::page_setup_dialog::parse_mm(&value).filter(|width| width.0 > 0)
            .ok_or("유효한 열 너비(mm)를 입력하세요.")?;
        if self.active_document_tab() != Some(tab) || self.tsf_is_composing() || !self.active_document_allows_cell_edit() {
            return Err("검토하던 셀 또는 문서가 바뀌었습니다.".into());
        }
        let preview = self.preview.borrow();
        preview.verify_table_cell_target(&target).map_err(|_| "검토하던 셀 또는 문서가 바뀌었습니다.")?;
        preview.capture_agent_column_width(tab.get(), width)
            .map(|captured| Some(crate::model_job::OpenAiEditRequest::TableGeometry(tab.get(), captured)))
            .map_err(|error| error.to_string())
    }

    pub(super) fn capture_agent_row_height_request(&self, hwnd: HWND) -> Result<Option<crate::preview::table_cell_size::PreparedRowHeight>, String> {
        let tab = self.active_document_tab().ok_or("현재 문서 탭이 없습니다.")?;
        if !self.active_document_allows_cell_edit() {
            return Err("현재 문서의 편집 잠금을 확인하세요.".into());
        }
        let (target, _) = self.preview.borrow().table_cell_size_target().ok_or("본문 표 셀 하나를 선택하세요.")?;
        let value = crate::story_dialog::edit_single_line(hwnd, "OpenAI 행 높이 제안", "새 행 높이(mm)를 입력하세요.", "");
        let Some(value) = value.map_err(|error| error.to_string())? else { return Ok(None) };
        let height = crate::page_setup_dialog::parse_mm(&value).ok_or("유효한 행 높이(mm)를 입력하세요.")?;
        if self.active_document_tab() != Some(tab) || self.tsf_is_composing() || !self.active_document_allows_cell_edit() {
            return Err("검토하던 셀 또는 문서가 바뀌었습니다.".into());
        }
        let preview = self.preview.borrow();
        preview.verify_table_cell_target(&target).map_err(|_| "검토하던 셀 또는 문서가 바뀌었습니다.")?;
        preview.prepare_agent_row_height(height).map(|(target, review, comparison)| Some((tab, target, review, comparison))).map_err(|error| error.to_string())
    }

    pub(super) fn capture_agent_cell_padding_request(&self, hwnd: HWND) -> Result<Option<crate::preview::table_cell_size::PreparedCellPadding>, String> {
        let tab = self.active_document_tab().ok_or("현재 문서 탭이 없습니다.")?;
        if !self.active_document_allows_cell_edit() {
            return Err("현재 문서의 편집 잠금을 확인하세요.".into());
        }
        if self.preview.borrow().preferred_format() != jueony_editor_native::DocumentFormat::Hwpx {
            return Err("HWPX 일반 본문 표의 셀 하나를 선택하세요.".into());
        }
        let (target, _) = self.preview.borrow().table_cell_padding_target().ok_or("HWPX 일반 본문 표의 셀 하나를 선택하세요.")?;
        let value = crate::story_dialog::edit_single_line(hwnd, "OpenAI 셀 안 여백 제안",
            "왼쪽, 오른쪽, 위, 아래 값을 쉼표로 구분해 입력하세요 (mm). 비워 두면 표 기본값으로 되돌립니다.", "");
        let Some(value) = value.map_err(|error| error.to_string())? else { return Ok(None) };
        // An empty value returns the cell to the table default, as in the manual dialog (G045).
        let units = super::window_table_cell_padding::parse_padding(&value).ok_or("0~100 mm의 네 값을 쉼표로 구분해 입력하세요.")?;
        if self.active_document_tab() != Some(tab) || !self.active_document_allows_cell_edit() {
            return Err("검토하던 셀 또는 문서가 바뀌었습니다.".into());
        }
        let preview = self.preview.borrow();
        preview.verify_table_cell_target(&target).map_err(|_| "검토하던 셀 또는 문서가 바뀌었습니다.")?;
        match units {
            Some(units) => preview.prepare_agent_cell_padding(units),
            None => preview.prepare_agent_cell_padding_reset(),
        }.map(|(target, review, comparison)| Some((tab, target, review, comparison))).map_err(|error| error.to_string())
    }

    pub(super) fn simple_row_target_is_current(&self, prepared: &crate::preview::table_cell_size::PreparedSimpleRow) -> bool {
        if let Some(workspace) = &prepared.repeated_workspace {
            if self.tsf_is_composing() || !self.repeated_row_workspace().is_ok_and(|current| current == *workspace) {
                return false;
            }
        }
        self.active_document_tab() == prepared.tab
            && self.active_document_allows_cell_edit()
            && self.preview.borrow().verify_agent_simple_row_target(prepared).is_ok()
    }

    pub(super) fn confirm_prepared_simple_row(&self, hwnd: HWND, prepared: crate::preview::table_cell_size::PreparedSimpleRow) {
        self.confirm_simple_row(hwnd, prepared, false);
    }

    pub(super) fn run_local_reviewed_row_insert(
        &self, hwnd: HWND, insertion: crate::agent_review::agent_simple_row::RowInsertion,
    ) {
        use crate::agent_review::agent_simple_row::RowInsertion;
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) { return; }
        self.cancel_text_drag(hwnd);
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서에서는 행을 추가할 수 없습니다.");
        }
        let Some((tab, workspace)) = self.active_document_tab().zip(self.repeated_row_workspace().ok()) else {
            return self.set_notice(hwnd, "업무와 문서 탭을 확인하세요.");
        };
        let prepared = self.preview.borrow().prepare_agent_simple_row(Some(tab), insertion);
        match prepared {
            Ok(prepared) if insertion == RowInsertion::AfterLastRepeatedTitleRow
                && !prepared.review.inserts_trailing_title() =>
            {
                self.set_notice(hwnd, "마지막 반복 제목 뒤에 추가하려면 첫 본문 행에서 셀을 선택하세요.");
            }
            Ok(mut prepared) => {
                prepared.repeated_workspace = Some(workspace);
                self.confirm_simple_row(hwnd, prepared, true);
            }
            Err(_) if insertion == RowInsertion::AfterLastRepeatedTitleRow =>
                self.set_notice(hwnd, "반복 제목 뒤에 빈 제목 행을 추가할 수 있는 첫 본문 셀을 선택하세요."),
            Err(_) => self.set_notice(hwnd, "행을 추가할 수 있는 세로 병합 경계의 오른쪽 셀을 선택하세요."),
        }
    }

    fn confirm_simple_row(&self, hwnd: HWND, prepared: crate::preview::table_cell_size::PreparedSimpleRow, local: bool) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.simple_row_target_is_current(&prepared) {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        let focus = unsafe { GetFocus() };
        self.file_prompt.set(true);
        let accepted = crate::model_dialog::confirm_agent_simple_row(
            hwnd, prepared.review.structure_units(), &prepared.comparison.before, &prepared.comparison.after, local);
        self.file_prompt.set(false);
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
            return;
        }
        restore_review_focus(hwnd, focus);
        match accepted {
            Ok(false) => return self.set_notice(hwnd, "빈 행 추가를 취소했습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
            Ok(true) => {}
        }
        if self.tsf_is_composing() || !self.simple_row_target_is_current(&prepared) {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        let vertical = prepared.review.inserts_inside_vertical_merge();
        let title = prepared.review.inserts_repeated_title();
        let before_last_title = prepared.review.inserts_before_last_title();
        let trailing_title = prepared.review.inserts_trailing_title();
        self.run_edit_key(hwnd, |preview| {
            let applied = if local && trailing_title {
                preview.apply_local_trailing_title_row(prepared)
            } else {
                preview.apply_agent_simple_row(prepared)
            };
            match applied {
                Ok(_) if before_last_title => preview.show_notice("마지막 제목 행 바로 앞에 빈 제목 행을 추가했습니다."),
                Ok(_) if trailing_title => preview.show_notice("마지막 제목과 첫 본문 사이에 빈 제목 행을 추가했습니다."),
                Ok(_) if title => preview.show_notice("반복 제목 맨 위에 빈 제목 행을 추가했습니다."),
                Ok(_) if vertical => preview.show_notice("세로 병합을 유지하며 선택 행 위에 빈 행을 추가했습니다."),
                Ok(_) => preview.show_notice("선택 행 아래에 빈 행을 추가했습니다."),
                Err(_) => preview.show_notice("검토하던 셀 또는 문서가 바뀌었습니다."),
            }
        });
    }

    pub(super) fn empty_row_delete_target_is_current(&self, prepared: &crate::preview::table_cell_size::PreparedEmptyRowDelete) -> bool {
        if let Some(workspace) = &prepared.repeated_workspace {
            if self.tsf_is_composing() || !self.repeated_row_workspace().is_ok_and(|current| current == *workspace) {
                return false;
            }
        }
        self.active_document_tab() == prepared.tab
            && self.active_document_allows_cell_edit()
            && self.preview.borrow().verify_table_cell_target(&prepared.target).is_ok()
    }

    pub(super) fn confirm_prepared_empty_row_delete(&self, hwnd: HWND, prepared: crate::preview::table_cell_size::PreparedEmptyRowDelete) {
        self.confirm_empty_row_delete(hwnd, prepared, false);
    }

    pub(super) fn run_local_reviewed_row_delete(
        &self, hwnd: HWND, kind: crate::agent_review::agent_empty_row_delete::RowDeletion,
    ) {
        use crate::agent_review::agent_empty_row_delete::RowDeletion;
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서에서는 행을 삭제할 수 없습니다.");
        }
        let tab = self.active_document_tab();
        let workspace = match self.repeated_row_workspace() {
            Ok(workspace) => workspace,
            Err(_) => return self.set_notice(hwnd, "현재 업무를 확인할 수 없습니다."),
        };
        let prepared = self.preview.borrow().prepare_agent_empty_row_delete(tab, Some(workspace), kind);
        match prepared {
            Ok(prepared) => self.confirm_empty_row_delete(hwnd, prepared, true),
            Err(_) if kind == RowDeletion::LastTitle =>
                self.set_notice(hwnd, "지원되는 표의 마지막 빈 반복 제목 행에서 셀을 선택하세요."),
            Err(_) => self.set_notice(hwnd, "지원되는 세로 병합 표의 오른쪽 가운데 빈 셀을 선택하세요."),
        }
    }

    fn confirm_empty_row_delete(&self, hwnd: HWND, prepared: crate::preview::table_cell_size::PreparedEmptyRowDelete, local: bool) {
        use crate::agent_review::agent_empty_row_delete::RowDeletion;
        if self.file_prompt.get() || self.tsf_is_composing() || !self.empty_row_delete_target_is_current(&prepared) {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        let focus = unsafe { GetFocus() };
        self.file_prompt.set(true);
        let kind = prepared.review.kind();
        let repeated = kind == RowDeletion::RepeatedBody;
        let accepted = crate::model_dialog::confirm_agent_empty_row_delete(
            hwnd, prepared.review.structure_units(), &prepared.comparison.before, &prepared.comparison.after, kind, local);
        self.file_prompt.set(false);
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
            return;
        }
        restore_review_focus(hwnd, focus);
        match accepted {
            Ok(false) => return self.set_notice(hwnd, if repeated { "첫 본문 행 삭제를 취소했습니다." } else { "빈 행 삭제를 취소했습니다." }),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
            Ok(true) => {}
        }
        if self.tsf_is_composing() || !self.empty_row_delete_target_is_current(&prepared) {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        self.run_edit_key(hwnd, |preview| {
            match preview.apply_agent_empty_row_delete(prepared) {
                Ok(_) => preview.show_notice(if repeated { "첫 본문 행을 삭제했습니다." } else { "선택한 빈 행을 삭제했습니다." }),
                Err(_) => preview.show_notice("검토하던 셀 또는 문서가 바뀌었습니다."),
            }
        });
    }

    pub(super) fn empty_column_delete_target_is_current(&self, prepared: &crate::preview::table_cell_size::PreparedEmptyColumnDelete) -> bool {
        self.active_document_tab() == prepared.tab
            && self.active_document_allows_cell_edit()
            && self.preview.borrow().verify_agent_empty_column_delete(prepared).is_ok()
    }

    pub(super) fn confirm_prepared_empty_column_delete(&self, hwnd: HWND, prepared: crate::preview::table_cell_size::PreparedEmptyColumnDelete) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.empty_column_delete_target_is_current(&prepared) {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        let focus = unsafe { GetFocus() };
        self.file_prompt.set(true);
        let accepted = crate::model_dialog::confirm_agent_empty_column_delete(
            hwnd, prepared.review.structure_units(), &prepared.comparison.before, &prepared.comparison.after);
        self.file_prompt.set(false);
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
            return;
        }
        restore_review_focus(hwnd, focus);
        match accepted {
            Ok(false) => return self.set_notice(hwnd, "빈 열 삭제를 취소했습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
            Ok(true) => {}
        }
        if self.tsf_is_composing() || !self.empty_column_delete_target_is_current(&prepared) {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        self.run_edit_key(hwnd, |preview| {
            if prepared.review.is_reverse() && (self.active_document_tab() != prepared.tab || self.tsf_is_composing()
                || super::window_tabs::document_protection(&self.tab_protection_store(), preview.file_path())
                    != super::document_tab_session::TabProtection::Unprotected)
            {
                return preview.show_notice("검토하던 셀 또는 문서가 바뀌었습니다.");
            }
            match preview.apply_agent_empty_column_delete(prepared) {
                Ok(_) => preview.show_notice("선택한 빈 열을 삭제했습니다."),
                Err(_) => preview.show_notice("검토하던 셀 또는 문서가 바뀌었습니다."),
            }
        });
    }

    pub(super) fn simple_column_target_is_current(&self, prepared: &crate::preview::table_cell_size::PreparedSimpleColumn) -> bool {
        self.active_document_tab() == prepared.tab
            && self.active_document_allows_cell_edit()
            && self.preview.borrow().verify_agent_simple_column(prepared).is_ok()
    }

    pub(super) fn confirm_prepared_simple_column(&self, hwnd: HWND, prepared: crate::preview::table_cell_size::PreparedSimpleColumn) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.simple_column_target_is_current(&prepared) {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        let focus = unsafe { GetFocus() };
        self.file_prompt.set(true);
        let accepted = crate::model_dialog::confirm_agent_simple_column(
            hwnd, prepared.review.structure_units(), &prepared.comparison.before, &prepared.comparison.after);
        self.file_prompt.set(false);
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
            return;
        }
        restore_review_focus(hwnd, focus);
        match accepted {
            Ok(false) => return self.set_notice(hwnd, "빈 열 추가를 취소했습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
            Ok(true) => {}
        }
        if self.tsf_is_composing() || !self.simple_column_target_is_current(&prepared) {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        self.run_edit_key(hwnd, |preview| {
            if prepared.merged && (self.active_document_tab() != prepared.tab || self.tsf_is_composing()
                || super::window_tabs::document_protection(&self.tab_protection_store(), preview.file_path())
                    != super::document_tab_session::TabProtection::Unprotected)
            {
                return preview.show_notice("검토하던 셀 또는 문서가 바뀌었습니다.");
            }
            match preview.apply_agent_simple_column(prepared) {
                Ok(_) => preview.show_notice("선택 열 오른쪽에 빈 열을 추가했습니다."),
                Err(_) => preview.show_notice("검토하던 셀 또는 문서가 바뀌었습니다."),
            }
        });
    }

    pub(super) fn confirm_prepared_cell_width(&self, hwnd: HWND, (target, review, comparison): crate::preview::table_cell_size::PreparedCellWidth) {
        if self.file_prompt.get() || self.tsf_is_composing()
            || self.preview.borrow().verify_table_cell_target(&target).is_err()
        {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        let tab = self.active_document_tab();
        let focus = unsafe { GetFocus() };
        self.file_prompt.set(true);
        let accepted = crate::model_dialog::confirm_agent_cell_width(hwnd, review.structure_units(), &comparison.before, &comparison.after);
        self.file_prompt.set(false);
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
            return;
        }
        restore_review_focus(hwnd, focus);
        match accepted {
            Ok(false) => return self.set_notice(hwnd, "열 너비 변경을 취소했습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
            Ok(true) => {}
        }
        if self.active_document_tab() != tab || self.tsf_is_composing() {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        self.run_edit_key(hwnd, |preview| {
            match preview.apply_agent_cell_width(target, review.approve()) {
                Ok(_) => preview.show_notice("선택한 열의 너비를 변경했습니다."),
                Err(_) => preview.show_notice("검토하던 셀 또는 문서가 바뀌었습니다."),
            }
        });
    }

    pub(super) fn confirm_prepared_row_height(&self, hwnd: HWND, (tab, target, review, comparison): crate::preview::table_cell_size::PreparedRowHeight) {
        if self.file_prompt.get() || self.tsf_is_composing() || self.active_document_tab() != Some(tab)
            || !self.active_document_allows_cell_edit()
            || self.preview.borrow().verify_agent_row_height(&target, &review).is_err()
        {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        let focus = unsafe { GetFocus() };
        self.file_prompt.set(true);
        let accepted = crate::model_dialog::confirm_agent_row_height(hwnd, review.structure_units(), &comparison.before, &comparison.after);
        self.file_prompt.set(false);
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
            return;
        }
        restore_review_focus(hwnd, focus);
        match accepted {
            Ok(false) => return self.set_notice(hwnd, "행 높이 변경을 취소했습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
            Ok(true) => {}
        }
        if self.active_document_tab() != Some(tab) || self.tsf_is_composing() || !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        self.run_edit_key(hwnd, |preview| {
            match preview.apply_agent_row_height(target, review.approve()) {
                Ok(_) => preview.show_notice("선택한 행의 높이를 변경했습니다."),
                Err(jueony_editor_native::DocumentError::TableRowWouldChangeLayout) => preview.show_notice("내용 또는 표 배치 때문에 지정한 실제 행 높이를 유지할 수 없습니다."),
                Err(_) => preview.show_notice("검토하던 셀 또는 문서가 바뀌었습니다."),
            }
        });
    }

    pub(super) fn confirm_prepared_cell_padding(&self, hwnd: HWND, (tab, target, review, comparison): crate::preview::table_cell_size::PreparedCellPadding) {
        if self.file_prompt.get() || self.tsf_is_composing() || self.active_document_tab() != Some(tab)
            || !self.active_document_allows_cell_edit()
            || self.preview.borrow().verify_agent_cell_padding(&target, &review).is_err()
        {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        let focus = unsafe { GetFocus() };
        self.file_prompt.set(true);
        let accepted = crate::model_dialog::confirm_agent_cell_padding(hwnd, review.structure_units(), &comparison.before, &comparison.after);
        self.file_prompt.set(false);
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
            return;
        }
        restore_review_focus(hwnd, focus);
        match accepted {
            Ok(false) => return self.set_notice(hwnd, "셀 안 여백 변경을 취소했습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
            Ok(true) => {}
        }
        if self.active_document_tab() != Some(tab) || self.tsf_is_composing() || !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        self.run_edit_key(hwnd, |preview| {
            match preview.apply_agent_cell_padding(target, review.approve()) {
                Ok(_) => preview.show_notice("선택한 셀의 안 여백를 변경했습니다."),
                Err(_) => preview.show_notice("검토하던 셀 또는 문서가 바뀌었습니다."),
            }
        });
    }

    pub(super) fn capture_agent_cell_bold_request(
        &self, hwnd: HWND,
    ) -> Result<Option<crate::preview::table_cell_size::PreparedCellBold>, String> {
        let tab = self.active_document_tab().ok_or("현재 문서 탭이 없습니다.")?;
        if !self.active_document_allows_cell_edit() {
            return Err("현재 문서의 편집 잠금을 확인하세요.".into());
        }
        let target = self.preview.borrow().single_table_cell_target()
            .ok_or("일반 본문 표의 셀 하나를 선택하세요.")?;
        let choice = crate::story_dialog::edit_single_line(hwnd, "OpenAI 셀 글자 서식 제안",
            "굵게, 보통, 글자 크기(1–200pt 정수), 또는 글자색(#RRGGBB)을 입력하세요.", "");
        let Some(choice) = choice.map_err(|error| error.to_string())? else { return Ok(None) };
        let requested = parse_cell_character_format(choice.trim())?;
        if self.active_document_tab() != Some(tab) || !self.active_document_allows_cell_edit() {
            return Err("검토하던 셀 또는 문서가 바뀌었습니다.".into());
        }
        let preview = self.preview.borrow();
        preview.verify_table_cell_target(&target).map_err(|_| "검토하던 셀 또는 문서가 바뀌었습니다.")?;
        let (target, review, comparison) = preview.prepare_agent_cell_bold(Some(requested))
            .map_err(|error| error.to_string())?;
        Ok(Some((tab, target, review, comparison)))
    }

    pub(super) fn capture_agent_cell_alignment_request(
        &self, hwnd: HWND,
    ) -> Result<Option<crate::preview::table_cell_size::PreparedCellAlignment>, String> {
        let tab = self.active_document_tab().ok_or("현재 문서 탭이 없습니다.")?;
        if !self.active_document_allows_cell_edit() {
            return Err("현재 문서의 편집 잠금을 확인하세요.".into());
        }
        let (target, _) = self.preview.borrow().table_cell_size_target()
            .ok_or("일반 본문 표의 셀 하나를 선택하세요.")?;
        let choice = crate::story_dialog::edit_single_line(hwnd, "OpenAI 셀 가로 정렬 제안",
            "왼쪽, 가운데, 오른쪽 중 하나를 입력하세요.", "");
        let Some(choice) = choice.map_err(|error| error.to_string())? else { return Ok(None) };
        use jueony_editor_native::ParagraphAlignment;
        let alignment = match choice.trim() {
            "왼쪽" => ParagraphAlignment::Left,
            "가운데" => ParagraphAlignment::Center,
            "오른쪽" => ParagraphAlignment::Right,
            _ => return Err("왼쪽, 가운데, 오른쪽 중 하나를 입력하세요.".into()),
        };
        if self.active_document_tab() != Some(tab) || !self.active_document_allows_cell_edit() {
            return Err("검토하던 셀 또는 문서가 바뀌었습니다.".into());
        }
        let preview = self.preview.borrow();
        preview.verify_table_cell_target(&target).map_err(|error| format!("{error:?}"))?;
        let (target, review, comparison) = preview.prepare_agent_cell_alignment(alignment)
            .map_err(|error| error.to_string())?;
        Ok(Some((tab, target, review, comparison)))
    }

    pub(super) fn review_local_cell_bold(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.model_session.has_request() || self.model_session.has_review()
            || self.tsf_is_composing() || !self.drain_tsf(hwnd, true)
        {
            return;
        }
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "현재 문서의 편집 잠금을 확인하세요.");
        }
        let Some(tab) = self.active_document_tab() else { return };
        let prepared = self.preview.borrow().prepare_agent_cell_bold(None);
        match prepared {
            Ok((target, review, comparison)) => self.confirm_prepared_cell_bold(hwnd, (tab, target, review, comparison)),
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
    }

    pub(super) fn confirm_prepared_cell_bold(
        &self, hwnd: HWND, (tab, target, review, comparison): crate::preview::table_cell_size::PreparedCellBold,
    ) {
        if self.file_prompt.get() || self.tsf_is_composing() || self.active_document_tab() != Some(tab)
            || !self.active_document_allows_cell_edit()
            || self.preview.borrow().verify_agent_cell_bold(&target, &review).is_err()
        {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        let focus = unsafe { GetFocus() };
        self.file_prompt.set(true);
        let accepted = confirm_structured_agent_edit(hwnd, review.structure_units(), &comparison.before, &comparison.after);
        self.file_prompt.set(false);
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
            return;
        }
        restore_review_focus(hwnd, focus);
        let bold = review.is_bold_change();
        match accepted {
            Ok(true) => {}
            Ok(false) => return self.set_notice(hwnd, if bold { "셀 글자 굵기 변경을 취소했습니다." } else { "셀 글자 서식 변경을 취소했습니다." }),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        }
        if self.active_document_tab() != Some(tab) || self.tsf_is_composing() || !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        self.run_edit_key(hwnd, |preview| match preview.apply_agent_cell_bold(target, review) {
            Ok(true) => preview.show_notice(if bold { "선택한 셀의 글자 굵기를 변경했습니다." } else { "선택한 셀의 글자 서식을 변경했습니다." }),
            _ => preview.show_notice("검토하던 셀 또는 문서가 바뀌었습니다."),
        });
    }

    pub(super) fn confirm_prepared_cell_alignment(
        &self, hwnd: HWND, (tab, target, review, comparison): crate::preview::table_cell_size::PreparedCellAlignment,
    ) {
        if self.file_prompt.get() || self.tsf_is_composing() || self.active_document_tab() != Some(tab)
            || !self.active_document_allows_cell_edit()
            || self.preview.borrow().verify_agent_cell_alignment(&target, &review).is_err()
        {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        let focus = unsafe { GetFocus() };
        self.file_prompt.set(true);
        let accepted = confirm_structured_agent_edit(hwnd, review.structure_units(), &comparison.before, &comparison.after);
        self.file_prompt.set(false);
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
            return;
        }
        restore_review_focus(hwnd, focus);
        match accepted {
            Ok(true) => {}
            Ok(false) => return self.set_notice(hwnd, "셀 문단 정렬 변경을 취소했습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        }
        if self.active_document_tab() != Some(tab) || self.tsf_is_composing() || !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        self.run_edit_key(hwnd, |preview| match preview.apply_agent_cell_alignment(target, review) {
            Ok(true) => preview.show_notice("선택한 셀의 문단 정렬를 변경했습니다."),
            _ => preview.show_notice("검토하던 셀 또는 문서가 바뀌었습니다."),
        });
    }

    pub(super) fn review_local_cell_fill(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.model_session.has_request() || self.model_session.has_review()
            || self.tsf_is_composing() || !self.drain_tsf(hwnd, true)
        {
            return;
        }
        let Some(tab) = self.active_document_tab() else { return };
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "현재 문서의 편집 잠금을 확인하세요.");
        }
        let Some((captured, _)) = self.preview.borrow().table_cell_size_target() else {
            return self.set_notice(hwnd, "일반 본문 표의 셀 하나를 선택하세요.");
        };
        let choice = crate::story_dialog::edit_single_line(hwnd, "셀 배경색",
            "#RRGGBB 또는 채우기 없음을 입력하세요.", "");
        let value = match choice {
            Ok(Some(value)) => value,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let color = match value.trim() {
            "채우기 없음" => None,
            raw => {
                let Some(hex) = raw.strip_prefix('#').filter(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit())) else {
                    return self.set_notice(hwnd, "#RRGGBB 또는 채우기 없음을 입력하세요.");
                };
                let Ok(rgb) = u32::from_str_radix(hex, 16) else { return };
                let [_, red, green, blue] = rgb.to_be_bytes();
                Some([red, green, blue])
            }
        };
        if self.active_document_tab() != Some(tab) || !self.active_document_allows_cell_edit()
            || self.preview.borrow().verify_table_cell_target(&captured).is_err()
        {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        let prepared = self.preview.borrow().prepare_agent_cell_fill(color);
        let (target, review, comparison) = match prepared {
            Ok(value) => value,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if self.file_prompt.get() || self.tsf_is_composing() || self.active_document_tab() != Some(tab)
            || !self.active_document_allows_cell_edit()
            || self.preview.borrow().verify_agent_cell_fill(&target, &review).is_err()
        {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        let focus = unsafe { GetFocus() };
        self.file_prompt.set(true);
        let accepted = confirm_structured_agent_edit(hwnd, review.structure_units(), &comparison.before, &comparison.after);
        self.file_prompt.set(false);
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
            return;
        }
        restore_review_focus(hwnd, focus);
        match accepted {
            Ok(true) => {}
            Ok(false) => return self.set_notice(hwnd, "셀 배경색 변경을 취소했습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        }
        if self.active_document_tab() != Some(tab) || self.tsf_is_composing() || !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        self.run_edit_key(hwnd, |preview| match preview.apply_agent_cell_fill(target, review) {
            Ok(true) => preview.show_notice("선택한 셀의 배경색을 변경했습니다."),
            _ => preview.show_notice("검토하던 셀 또는 문서가 바뀌었습니다."),
        });
    }

    pub(super) fn review_local_cell_vertical_alignment(&self, hwnd: HWND) {
        use jueony_editor_native::CellVerticalAlignment;
        if self.file_prompt.get() || self.model_session.has_request() || self.model_session.has_review()
            || self.tsf_is_composing() || !self.drain_tsf(hwnd, true)
        {
            return;
        }
        let Some(tab) = self.active_document_tab() else { return };
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "현재 문서의 편집 잠금을 확인하세요.");
        }
        let Some((captured, _)) = self.preview.borrow().table_cell_size_target() else {
            return self.set_notice(hwnd, "일반 본문 표의 셀 하나를 선택하세요.");
        };
        let choice = crate::story_dialog::edit_single_line(hwnd, "셀 세로 정렬",
            "위, 가운데, 아래 중 하나를 입력하세요.", "");
        let alignment = match choice.as_ref().map(|value| value.as_deref().map(str::trim)) {
            Ok(Some("위")) => CellVerticalAlignment::Top,
            Ok(Some("가운데")) => CellVerticalAlignment::Center,
            Ok(Some("아래")) => CellVerticalAlignment::Bottom,
            Ok(None) => return,
            Ok(Some(_)) => return self.set_notice(hwnd, "위, 가운데, 아래 중 하나를 입력하세요."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if self.active_document_tab() != Some(tab) || !self.active_document_allows_cell_edit()
            || self.preview.borrow().verify_table_cell_target(&captured).is_err()
        {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        let prepared = self.preview.borrow().prepare_agent_cell_vertical_alignment(alignment);
        let (target, review, comparison) = match prepared {
            Ok(value) => value,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if self.file_prompt.get() || self.tsf_is_composing() || self.active_document_tab() != Some(tab)
            || !self.active_document_allows_cell_edit()
            || self.preview.borrow().verify_agent_cell_vertical_alignment(&target, &review).is_err()
        {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        let focus = unsafe { GetFocus() };
        self.file_prompt.set(true);
        let accepted = confirm_structured_agent_edit(hwnd, review.structure_units(), &comparison.before, &comparison.after);
        self.file_prompt.set(false);
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
            return;
        }
        restore_review_focus(hwnd, focus);
        match accepted {
            Ok(true) => {}
            Ok(false) => return self.set_notice(hwnd, "셀 세로 정렬 변경을 취소했습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        }
        if self.active_document_tab() != Some(tab) || self.tsf_is_composing() || !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        self.run_edit_key(hwnd, |preview| match preview.apply_agent_cell_vertical_alignment(target, review) {
            Ok(true) => preview.show_notice("선택한 셀의 세로 정렬을 변경했습니다."),
            _ => preview.show_notice("검토하던 셀 또는 문서가 바뀌었습니다."),
        });
    }

    pub(super) fn review_local_cell_padding(&self, hwnd: HWND, units: [i16; 4]) {
        if self.file_prompt.get() || self.model_session.has_request() || self.model_session.has_review()
            || self.tsf_is_composing() || !self.drain_tsf(hwnd, true)
        {
            return;
        }
        let tab = self.active_document_tab();
        let prepared = self.preview.borrow().prepare_agent_cell_padding(units);
        let (target, review, comparison) = match prepared {
            Ok(prepared) => prepared,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let focus = unsafe { GetFocus() };
        self.file_prompt.set(true);
        let accepted = crate::model_dialog::confirm_agent_cell_padding(hwnd, review.structure_units(), &comparison.before, &comparison.after);
        self.file_prompt.set(false);
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
            return;
        }
        restore_review_focus(hwnd, focus);
        match accepted {
            Ok(false) => return self.set_notice(hwnd, "셀 안 여백 변경을 취소했습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
            Ok(true) => {}
        }
        if self.active_document_tab() != tab || self.tsf_is_composing() {
            return self.set_notice(hwnd, "검토하던 셀 또는 문서가 바뀌었습니다.");
        }
        self.run_edit_key(hwnd, |preview| {
            match preview.apply_agent_cell_padding(target, review.approve()) {
                Ok(_) => preview.show_notice("선택한 셀의 안 여백을 변경했습니다."),
                Err(_) => preview.show_notice("검토하던 셀 또는 문서가 바뀌었습니다."),
            }
        });
    }

    /// Local candidates share one selection captured before any modal can dispatch messages.
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(super) fn review_local_body_candidates(&self, hwnd: HWND, replacements: &[String]) {
        if self.file_prompt.replace(true) {
            return;
        }
        self.review_body_candidates(hwnd, replacements, None);
        self.file_prompt.set(false);
    }

    /// The caller holds the window's modal guard through final approval.
    pub(super) fn review_body_candidates(&self, hwnd: HWND, replacements: &[String], run: Option<usize>) {
        let chosen = self.choose_local_body_candidate(hwnd, replacements);
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
            return;
        }
        match chosen {
            Ok(Some((review, comparison))) => {
                let staged = self.model_session.stage_prepared_document_review(&self.preview.borrow(), review, comparison);
                self.confirm_staged_review(hwnd, staged, run);
            }
            Ok(None) => {
                if let Some(run) = run { self.model_session.finish_candidate_review(run, CandidateReviewEnd::Cancelled); }
                self.set_notice(hwnd, "AI 후보 검토를 취소했습니다.");
            }
            Err(message) => {
                if let Some(run) = run { self.model_session.finish_candidate_review(run, CandidateReviewEnd::Rejected); }
                self.set_notice(hwnd, message);
            }
        }
    }

    pub(super) fn review_converged_body_candidate(&self, hwnd: HWND, run: usize, review: WindowAgentReview, replacement: String) {
        let staged = self.model_session.prepare_document_review(&self.preview.borrow(), review, |review| review.receive(vec![AgentToolCall {
            id: "converged_candidate".into(), name: crate::agent_review::REPLACE_BODY_TOOL.into(), slot: 0, replacement,
        }]));
        self.confirm_staged_review(hwnd, staged, Some(run));
    }

    fn choose_local_body_candidate(
        &self, hwnd: HWND, replacements: &[String],
    ) -> Result<Option<(WindowAgentReview, AgentReviewText)>, String> {
        if !(2..=3).contains(&replacements.len()) {
            return Err("본문 후보는 두 개 또는 세 개여야 합니다.".into());
        }
        if replacements.iter().enumerate().any(|(index, text)| replacements[..index].contains(text)) {
            return Err("같은 문구의 후보가 둘 이상 있습니다.".into());
        }
        if self.model_session.has_request() || self.model_session.has_review() || self.tsf_is_composing() {
            return Err("진행 중인 AI 요청 또는 입력을 먼저 마치세요.".into());
        }
        let candidates = {
            let preview = self.preview.borrow();
            replacements.iter().enumerate().map(|(index, replacement)| {
                let mut review = preview.capture_agent_tool_review(None).map_err(|error| error.to_string())?;
                let comparison = review.receive(vec![AgentToolCall {
                    id: format!("local_candidate_{index}"),
                    name: crate::agent_review::REPLACE_BODY_TOOL.into(),
                    slot: 0,
                    replacement: replacement.clone(),
                }]).map_err(|error| error.to_string())?;
                if comparison.changed == 0 {
                    return Err("변경 내용이 없는 후보가 있습니다.".into());
                }
                Ok((review, comparison))
            }).collect::<Result<Vec<_>, String>>()?
        };
        for (index, (review, comparison)) in candidates.iter().enumerate() {
            let current = {
                let preview = self.preview.borrow();
                preview.is_current_version(review.version()) && preview.matches_agent_review_selection(review)
            };
            if !current {
                return Err("검토 대상 문서 또는 선택 범위가 바뀌었습니다.".into());
            }
            use crate::review_structure::{StructureKind, StructureSource};
            let source = review.structure_units()
                .map_or_else(|| StructureSource::from(StructureKind::Paragraph), StructureSource::Typed);
            if !crate::model_dialog::inspect_agent_candidate(
                hwnd, index + 1, candidates.len(), source, &comparison.before, &comparison.after,
            ).map_err(|error| error.to_string())? || !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
                return Ok(None);
            }
        }
        let choice = crate::story_dialog::edit_single_line(
            hwnd, "AI 본문 후보 선택", &format!("검토한 후보 번호를 입력하세요 (1–{}).", candidates.len()), "",
        ).map_err(|error| error.to_string())?;
        let Some(choice) = choice else { return Ok(None) };
        let index = choice.trim().parse::<usize>().ok().and_then(|number| number.checked_sub(1));
        let selected = index.and_then(|index| candidates.into_iter().nth(index)).ok_or("검토한 후보 번호를 입력하세요.")?;
        Ok(Some(selected))
    }

    pub(super) fn review_agent_tools(
        &self, hwnd: HWND, review: WindowAgentReview, calls: Vec<AgentToolCall>,
    ) {
        self.review_agent_response(hwnd, review, |review| review.receive(calls));
    }

    pub(super) fn review_openai_tools(
        &self, hwnd: HWND, review: WindowAgentReview, bytes: &[u8], cancellation: &Cancellation,
    ) {
        self.review_agent_response(hwnd, review, |review| review.receive_openai_response(bytes, cancellation));
    }

    pub(super) fn review_anthropic_tools(
        &self, hwnd: HWND, review: WindowAgentReview, bytes: &[u8], cancellation: &Cancellation,
    ) {
        self.review_agent_response(hwnd, review, |review| review.receive_anthropic_response(bytes, cancellation));
    }

    pub(super) fn review_gemini_tools(
        &self, hwnd: HWND, review: WindowAgentReview, bytes: &[u8], cancellation: &Cancellation,
    ) {
        self.review_agent_response(hwnd, review, |review| review.receive_gemini_response(bytes, cancellation));
    }

    pub(super) fn review_hyperclova_tools(
        &self, hwnd: HWND, review: WindowAgentReview, bytes: &[u8], cancellation: &Cancellation,
    ) {
        self.review_agent_response(hwnd, review, |review| review.receive_hyperclova_response(bytes, cancellation));
    }

    fn review_agent_response(
        &self, hwnd: HWND, review: WindowAgentReview,
        receive: impl FnOnce(&mut WindowAgentReview) -> Result<AgentReviewText, AgentToolPortError>,
    ) {
        let staged = if review.rewrite_scope().is_some() && self.next_style_scope().ok() != review.rewrite_scope() {
            Err("확인한 업무나 문서 탭이 바뀌었습니다.".into())
        } else {
            self.model_session.prepare_document_review(&self.preview.borrow(), review, receive)
        };
        self.confirm_staged_agent_review(hwnd, staged);
    }

    /// Internal entry point for point-bookmark proposals. Provider responses do not route here.
    pub(super) fn review_agent_bookmark(&self, hwnd: HWND, target: BookmarkTarget, calls: Vec<AddBookmarkCall>) {
        let staged = self.model_session.prepare_bookmark_review(&self.preview.borrow(), target, calls);
        self.confirm_staged_agent_review(hwnd, staged);
    }

    pub(super) fn review_agent_bookmark_rename(&self, hwnd: HWND, target: RenameBookmarkTarget, calls: Vec<RenameBookmarkCall>) {
        let staged = self.model_session.prepare_bookmark_rename(&self.preview.borrow(), target, calls);
        self.confirm_staged_agent_review(hwnd, staged);
    }

    pub(super) fn review_agent_bookmark_delete(&self, hwnd: HWND, target: DeleteBookmarkTarget, calls: Vec<DeleteBookmarkCall>) {
        let staged = self.model_session.prepare_bookmark_delete(&self.preview.borrow(), target, calls);
        self.confirm_staged_agent_review(hwnd, staged);
    }

    pub(super) fn review_agent_split_primary(&self, hwnd: HWND, target: SplitPrimaryTarget, calls: &[SplitPrimaryCall]) {
        let staged = self.model_session.prepare_split_primary(&self.preview.borrow(), target, calls);
        self.confirm_staged_agent_review(hwnd, staged);
    }

    pub(super) fn review_agent_replace_primary(
        &self, hwnd: HWND, target: crate::agent_review::ReplacePrimaryTarget, calls: &[crate::agent_review::ReplacePrimaryCall],
    ) {
        let staged = self.model_session.prepare_replace_primary(&self.preview.borrow(), target, calls);
        self.confirm_staged_agent_review(hwnd, staged);
    }

    pub(super) fn subdivision_thirds_scope(&self) -> Option<crate::agent_review::agent_cell_subdivision::SubdivisionScope> {
        if self.tsf_is_composing() || !self.active_document_allows_cell_edit() {
            return None;
        }
        let tab = self.active_document_tab()?.get();
        let RepeatedRowWorkspace(workspace) = self.repeated_row_workspace().ok()?;
        Some(crate::agent_review::agent_cell_subdivision::SubdivisionScope { tab, workspace })
    }

    pub(super) fn capture_agent_bounded_subdivision_request(
        &self, hwnd: HWND,
    ) -> Result<Option<crate::agent_review::SubdivisionTarget>, String> {
        let scope = self.subdivision_thirds_scope().ok_or("편집 가능한 문서 탭에서 셀을 선택하세요.")?;
        let selection = self.preview.borrow().capture_agent_subdivision_selection(scope.clone())
            .map_err(|error| error.to_string())?;
        let choices = "행×열을 입력하세요. 각 축은 1~8이며, 예를 들어 2x3 또는 5x5를 입력할 수 있습니다.";
        let choice = crate::story_dialog::edit_single_line(hwnd, "OpenAI 셀 행·열 지정 분할",
            choices, "");
        let Some(choice) = choice.map_err(|error| error.to_string())? else { return Ok(None) };
        let (rows, columns) = super::window_table_cell_size::parse_manual_subdivision(&choice)
            .filter(|&(rows, columns)| crate::agent_review::agent_cell_subdivision::supports_bounded_subdivision(rows, columns))
            .ok_or(choices)?;
        if self.subdivision_thirds_scope().as_ref() != Some(&scope) {
            return Err("검토하던 문서나 업무가 바뀌었습니다.".into());
        }
        self.preview.borrow().prepare_agent_bounded_subdivision(selection, rows, columns)
            .map(Some).map_err(|error| error.to_string())
    }

    /// N005: seals the selected plain body cell without a grid, then takes the short instruction
    /// the model chooses rows and columns from. Only the instruction is sent with the fixed prompt.
    pub(super) fn capture_agent_chosen_subdivision_request(
        &self, hwnd: HWND,
    ) -> Result<Option<(crate::agent_review::agent_cell_subdivision::SubdivisionSelection, String)>, String> {
        use crate::agent_review::agent_cell_subdivision::{CHOSEN_GRID_INSTRUCTION_CHARS, chosen_grid_prompt};
        let scope = self.subdivision_thirds_scope().ok_or("편집 가능한 문서 탭에서 셀을 선택하세요.")?;
        let selection = self.preview.borrow().capture_agent_chosen_subdivision(scope.clone())
            .map_err(|error| error.to_string())?;
        let label = format!(
            "선택한 셀을 어떻게 나눌지 한 줄로 적으세요 (최대 {CHOSEN_GRID_INSTRUCTION_CHARS}자, 예: 세 항목을 두 줄로). \
             모델이 각 축 1~8의 행·열을 제안하며 이 지시만 전송합니다."
        );
        let input = crate::story_dialog::edit_single_line(hwnd, "OpenAI 셀 격자 분할 제안", &label, "")
            .map_err(|error| error.to_string())?;
        let Some(input) = input else { return Ok(None) };
        let prompt = chosen_grid_prompt(&input)
            .ok_or_else(|| format!("분할 지시는 1~{CHOSEN_GRID_INSTRUCTION_CHARS}자의 한 줄 문구로 입력하세요."))?;
        if self.subdivision_thirds_scope().as_ref() != Some(&scope) {
            return Err("검토하던 문서나 업무가 바뀌었습니다.".into());
        }
        self.preview.borrow().verify_agent_subdivision_selection(&selection).map_err(|error| error.to_string())?;
        Ok(Some((selection, prompt)))
    }

    /// N005: the model's grid for the sealed cell goes through the same dry run, review, approval
    /// and apply as the fixed grids. A grid outside the shared gate leaves the document unchanged.
    pub(super) fn review_agent_chosen_subdivision(
        &self, hwnd: HWND, selection: crate::agent_review::agent_cell_subdivision::SubdivisionSelection,
        rows: u16, columns: u16,
    ) {
        if selection.scope() != self.subdivision_thirds_scope().as_ref() {
            return self.set_notice(hwnd, "검토하던 셀이나 업무가 바뀌었습니다.");
        }
        let prepared = self.preview.borrow().prepare_agent_chosen_subdivision(selection, rows, columns);
        match prepared {
            Ok(target) => self.review_agent_subdivision(hwnd, target, Some(&[crate::agent_review::SubdivisionCall { slot: 0 }])),
            Err(crate::agent_review::AgentEditError::InvalidRange) => self.set_notice(hwnd,
                format!("모델이 지원하지 않는 {rows}행 × {columns}열 분할을 제안해 문서를 바꾸지 않았습니다.")),
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
    }

    pub(super) fn review_agent_subdivision(
        &self, hwnd: HWND, target: crate::agent_review::SubdivisionTarget,
        calls: Option<&[crate::agent_review::SubdivisionCall]>,
    ) {
        if target.scope().is_some_and(|scope| self.subdivision_thirds_scope().as_ref() != Some(scope)) {
            return self.set_notice(hwnd, "검토하던 셀이나 업무가 바뀌었습니다.");
        }
        let staged = self.model_session.prepare_subdivision(&self.preview.borrow(), target, calls);
        self.confirm_staged_agent_review(hwnd, staged);
    }

    pub(super) fn next_style_scope(&self) -> Result<crate::agent_review::next_paragraph_style::NextStyleScope, String> {
        let tab = self.active_document_tab().ok_or("현재 문서 탭이 없습니다.")?;
        Ok((Some(tab), self.formatting_workspace().map_err(|error| error.to_string())?))
    }

    pub(super) fn capture_agent_outline(
        &self, hwnd: HWND,
    ) -> Result<Option<crate::agent_review::paragraph_outline::OutlineReview>, String> {
        let target = self.capture_formatting_target(hwnd).ok_or("현재 서식 대상을 확인할 수 없습니다.")?;
        let scope = self.next_style_scope()?;
        let (_, outline) = self.preview.borrow().current_paragraph_outline().map_err(|error| format!("{error:?}"))?;
        let levels: Vec<_> = (0..7).filter(|&level| outline.supports_level(level)).map(|level| (level + 1).to_string()).collect();
        let label = format!("구역 개요 {} · 지원 수준 {} · 해제 0", outline.definition_id, levels.join(", "));
        let Some(value) = crate::story_dialog::edit_single_line(hwnd, "AI 문단 개요 수준", &label, "")
            .map_err(|error| error.to_string())? else { return Ok(None) };
        let level = match value.trim().parse::<u8>() {
            Ok(0) => None,
            Ok(level) if outline.supports_level(level - 1) => Some(level - 1),
            _ => return Err("기존 구역 개요의 지원 수준을 입력하세요.".into()),
        };
        let preview = self.preview.borrow();
        if !self.formatting_target_matches(&preview, &target) || self.next_style_scope()? != scope {
            return Err("선택 중 문서나 업무가 바뀌었습니다.".into());
        }
        preview.prepare_outline_review(outline.definition_id, level, scope).map(Some).map_err(|error| error.to_string())
    }

    pub(super) fn review_agent_outline(&self, hwnd: HWND, target: crate::agent_review::paragraph_outline::OutlineReview) {
        let staged = self.next_style_scope().and_then(|scope| self.model_session.prepare_outline(&self.preview.borrow(), scope, target));
        self.confirm_staged_agent_review(hwnd, staged);
    }

    pub(super) fn capture_agent_numbering_clone(
        &self, hwnd: HWND,
    ) -> Result<Option<crate::agent_review::numbering_clone::NumberingCloneReview>, String> {
        let target = self.capture_formatting_target(hwnd).ok_or("현재 서식 대상을 확인할 수 없습니다.")?;
        let scope = self.next_style_scope()?;
        let sources = {
            let preview = self.preview.borrow();
            preview.basic_numbering_target().ok_or("목록이 없는 일반 본문 문단을 확인하세요.")?;
            preview.cloneable_basic_numberings().map_err(|_| "저장된 번호 모양을 읽을 수 없습니다.")?
        };
        let first = sources.first().ok_or("복제할 수 있는 기본 번호 모양이 없습니다.")?;
        let ids = sources.iter().map(u16::to_string).collect::<Vec<_>>().join(", ");
        let label = format!("원본 번호 ID:수준 (1–7) · 복제 가능한 ID {ids}");
        let Some(value) = crate::story_dialog::edit_single_line(hwnd, "AI 문단 번호 모양 복제", &label, &format!("{first}:1"))
            .map_err(|error| error.to_string())? else { return Ok(None) };
        let (source, level) = super::window_paragraph_tabs::parse_numbering_clone_choice(&value, &sources)
            .ok_or("복제 가능한 번호 ID와 수준을 확인하세요.")?;
        let preview = self.preview.borrow();
        if !self.formatting_target_matches(&preview, &target) || self.next_style_scope()? != scope {
            return Err("선택 중 문서나 업무가 바뀌었습니다.".into());
        }
        preview.prepare_numbering_clone_review(source, level, scope).map(Some).map_err(|error| error.to_string())
    }

    pub(super) fn review_agent_numbering_clone(
        &self, hwnd: HWND, target: crate::agent_review::numbering_clone::NumberingCloneReview,
    ) {
        let staged = self.next_style_scope()
            .and_then(|scope| self.model_session.prepare_numbering_clone(&self.preview.borrow(), scope, target));
        self.confirm_staged_agent_review(hwnd, staged);
    }

    pub(super) fn choose_next_style_review(
        &self, hwnd: HWND,
    ) -> Result<Option<crate::agent_review::next_paragraph_style::NextStyleReview>, String> {
        let scope = self.capture_formatting_target(hwnd).ok_or("현재 서식 대상을 확인할 수 없습니다.")?;
        let review_scope = self.next_style_scope()?;
        let (source, choices) = {
            let preview = self.preview.borrow();
            let source = preview.current_style_rename_id().ok_or("현재 본문 문단 스타일을 확인하세요.")?;
            let (_, choices) = preview.stored_body_styles().map_err(|_| "문단 스타일 목록을 읽을 수 없습니다.")?;
            (source, choices)
        };
        let point = super::window_body_style::style_menu_position()?;
        let selected = crate::preview::body_font_menu::choose_declaration(hwnd, point.x, point.y, &choices, None)
            .map_err(|_| "다음 문단 스타일 목록을 열 수 없습니다.")?;
        let Some(next) = selected else { return Ok(None) };
        let preview = self.preview.borrow();
        if !self.formatting_target_matches(&preview, &scope) {
            return Err("선택 중 문서나 업무가 바뀌었습니다.".into());
        }
        preview.prepare_next_style_review(source, next, review_scope).map(Some).map_err(|error| error.to_string())
    }

    pub(super) fn review_agent_next_style(
        &self, hwnd: HWND, target: crate::agent_review::next_paragraph_style::NextStyleReview,
    ) {
        let staged = self.next_style_scope().and_then(|scope| {
            self.model_session.prepare_next_style(&self.preview.borrow(), scope, target)
        });
        self.confirm_staged_agent_review(hwnd, staged);
    }

    pub(super) fn capture_agent_body_weight(
        &self, hwnd: HWND,
    ) -> Result<Option<crate::agent_review::body_weight::BodyWeightReview>, String> {
        use crate::agent_review::body_weight::BodyFormatChoice;
        use jueony_editor_native::{FontSlant, FontWeight};
        let target = self.capture_formatting_target(hwnd).ok_or("현재 서식 대상을 확인할 수 없습니다.")?;
        let scope = self.next_style_scope()?;
        let input = crate::story_dialog::edit_single_line(hwnd, "선택 본문 글자 서식",
            "굵게 1/2 · 기울임 3/4 · 밑줄 5/6 · 취소선 7/8 · 글꼴 F1–F7 · 크기 S12 · 색 #112233", "")
            .map_err(|error| error.to_string())?;
        let Some(input) = input else { return Ok(None) };
        let choice = match input.trim() {
            "1" => BodyFormatChoice::Weight(FontWeight::Bold),
            "2" => BodyFormatChoice::Weight(FontWeight::Regular),
            "3" => BodyFormatChoice::Slant(FontSlant::Italic),
            "4" => BodyFormatChoice::Slant(FontSlant::Upright),
            "5" => BodyFormatChoice::Underline(true),
            "6" => BodyFormatChoice::Underline(false),
            "7" => BodyFormatChoice::Strike(true),
            "8" => BodyFormatChoice::Strike(false),
            value if value.starts_with('#') => {
                let hex = &value[1..];
                if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                    return Err("글자색을 #RRGGBB로 입력하세요.".into());
                }
                let rgb = u32::from_str_radix(hex, 16).map_err(|_| "글자색을 #RRGGBB로 입력하세요.")?;
                let [_, red, green, blue] = rgb.to_be_bytes();
                BodyFormatChoice::Color([red, green, blue])
            }
            value if value.starts_with(['S', 's']) => {
                let points = value[1..].parse::<i32>().ok().filter(|points| (1..=200).contains(points))
                    .ok_or("글자 크기는 S 뒤에 1–200 사이의 정수 포인트로 입력하세요.")?;
                BodyFormatChoice::Size(points * 100)
            }
            value => {
                let language = value.strip_prefix(['F', 'f']).and_then(|slot| slot.parse::<usize>().ok())
                    .filter(|slot| (1..=7).contains(slot)).map(|slot| slot - 1)
                    .ok_or("1–8, 글꼴 F1–F7, 크기 S1–S200 또는 색상 #RRGGBB를 입력하세요.")?;
                let captured = {
                    let preview = self.preview.borrow();
                    if !self.formatting_target_matches(&preview, &target) || scope != self.next_style_scope()? {
                        return Err("서식을 열었을 때의 대상이 변경되었습니다.".into());
                    }
                    preview.capture_body_font_menu(language).map_err(|_| "선택한 본문의 저장 글꼴 목록을 읽을 수 없습니다.")?
                };
                let point = super::window_body_style::style_menu_position()?;
                let Some(id) = captured.choose_stored(hwnd, point.x, point.y).map_err(|error| error.to_string())?
                    else { return Ok(None) };
                BodyFormatChoice::Font { language, id }
            }
        };
        let preview = self.preview.borrow();
        if !self.formatting_target_matches(&preview, &target) || scope != self.next_style_scope()? {
            return Err("서식을 열었을 때의 대상이 변경되었습니다.".into());
        }
        preview.prepare_body_weight_review(scope, choice).map(Some).map_err(|error| error.to_string())
    }
    pub(super) fn capture_agent_body_paragraph_format(
        &self, hwnd: HWND,
    ) -> Result<Option<crate::model_job::BodyParagraphEdit>, String> {
        use crate::agent_review::body_paragraph_format::ParagraphFormatChoice;
        use crate::agent_review::paragraph_decoration::ParagraphDecoration;
        use crate::model_job::BodyParagraphEdit;
        let target = self.capture_formatting_target(hwnd).ok_or("현재 서식 대상을 확인할 수 없습니다.")?;
        let scope = self.next_style_scope()?;
        let label = "1~9 서식 · 10 배경색/없음 · 11 왼쪽 탭 mm · 12 실선색/없음 · 13 자동 탭 좌/우 0·1 · 14 탭 목록";
        let input = crate::story_dialog::edit_single_line(hwnd, "본문 문단 서식", label, "")
            .map_err(|error| error.to_string())?;
        let Some(input) = input else { return Ok(None) };
        let preview = self.preview.borrow();
        if !self.formatting_target_matches(&preview, &target) || scope != self.next_style_scope()? {
            return Err("서식을 열었을 때의 대상이 변경되었습니다.".into());
        }
        let mut fields = input.split_whitespace();
        let option = fields.next();
        if option == Some("13") {
            let (left, right) = match (fields.next(), fields.next(), fields.next()) {
                (Some(left @ ("0" | "1")), Some(right @ ("0" | "1")), None) => (left == "1", right == "1"),
                _ => return Err("자동 탭은 왼쪽과 오른쪽을 각각 0 또는 1로 입력하세요. 예: 13 1 0".into()),
            };
            let (_, _, mut tabs) = preview.current_paragraph_tabs().map_err(|_| "일반 본문 문단의 탭 설정을 읽을 수 없습니다.")?;
            tabs.auto_left = left;
            tabs.auto_right = right;
            return preview.prepare_paragraph_tabs_review(scope, tabs)
                .map(BodyParagraphEdit::Tabs).map(Some).map_err(|error| error.to_string());
        }
        if option == Some("11") {
            let position = fields.next().and_then(crate::page_setup_dialog::parse_mm)
                .map(|length| length.0)
                .filter(|units| fields.next().is_none() && super::window_paragraph_tabs::TAB_POSITION_UNITS.contains(units))
                .ok_or("왼쪽 탭 위치를 0.002~1000.003 mm 범위에서 소수 셋째 자리까지 입력하세요. 예: 11 12.5")?;
            let (_, _, mut tabs) = preview.current_paragraph_tabs().map_err(|_| "일반 본문 문단의 탭 설정을 읽을 수 없습니다.")?;
            if tabs.stops.len() > 1 || tabs.stops.iter().any(|stop| stop.alignment != 0 || stop.leader != 0) {
                return Err("사용자 탭이 없거나 채움 없는 왼쪽 탭 한 개일 때만 변경할 수 있습니다.".into());
            }
            tabs.stops = vec![jueony_editor_native::ParagraphTabStop { position, alignment: 0, leader: 0 }];
            return preview.prepare_paragraph_tabs_review(scope, tabs)
                .map(BodyParagraphEdit::Tabs).map(Some).map_err(|error| error.to_string());
        }
        if option == Some("14") {
            // A017: the whole tab setting in the manual paragraph-tab format, so user stops
            // of every alignment and leader, several stops, or none (clearing) can be proposed.
            let tabs = input.trim_start().strip_prefix("14").and_then(super::window_paragraph_tabs::parse_tabs)
                .ok_or("탭 목록은 14 자동왼쪽:0; 자동오른쪽:1; 7200:왼쪽:0 형식으로 입력하세요. 사용자 탭을 지우려면 위치 없이 자동 탭만 입력하세요.")?;
            return preview.prepare_paragraph_tabs_review(scope, tabs)
                .map(BodyParagraphEdit::Tabs).map(Some).map_err(|error| error.to_string());
        }
        let decoration = match option {
            Some("10") => Some(ParagraphDecoration::Background),
            Some("12") => Some(ParagraphDecoration::Border),
            _ => None,
        };
        if let Some(kind) = decoration {
            const DECORATION_INPUT: &str = "배경은 10 #RRGGBB, 4면 실선은 12 #RRGGBB, 지우기는 10 없음 또는 12 없음으로 입력하세요.";
            let value = fields.next().filter(|_| fields.next().is_none()).ok_or(DECORATION_INPUT)?;
            // A016: "없음" proposes removing the background or the border.
            let review = if value == "없음" {
                preview.prepare_paragraph_decoration_clear_review(scope, kind)
            } else {
                let color = super::parse_solid_background(value).ok().flatten().ok_or(DECORATION_INPUT)?;
                preview.prepare_paragraph_decoration_review(scope, kind, color)
            };
            return review.map(BodyParagraphEdit::Decoration).map(Some).map_err(|error| error.to_string());
        }
        let choice = ParagraphFormatChoice::from_input(&input)
            .ok_or("1/2/3 정렬, 4 뒤6pt, 5/6/7 앞/뒤/첫줄 pt, 8 좌우 pt, 9 줄 간격 100~300%를 입력하세요.")?;
        preview.prepare_body_paragraph_format_review(scope, choice)
            .map(BodyParagraphEdit::Format).map(Some).map_err(|error| error.to_string())
    }

    pub(super) fn review_agent_body_weight(&self, hwnd: HWND, target: crate::agent_review::body_weight::BodyWeightReview) {
        let staged = self.next_style_scope().and_then(|scope| {
            self.model_session.prepare_body_weight(&self.preview.borrow(), scope, target)
        });
        self.confirm_staged_agent_review(hwnd, staged);
    }
    pub(super) fn review_agent_body_paragraph_format(&self, hwnd: HWND, target: crate::model_job::BodyParagraphEdit) {
        use crate::model_job::BodyParagraphEdit;
        let staged = self.next_style_scope().and_then(|scope| {
            let preview = self.preview.borrow();
            match target {
                BodyParagraphEdit::Format(target) => self.model_session.prepare_body_paragraph_format(&preview, scope, target),
                BodyParagraphEdit::Decoration(target) => self.model_session.prepare_model_paragraph_decoration(&preview, scope, target),
                BodyParagraphEdit::Tabs(target) => self.model_session.prepare_model_paragraph_tabs(&preview, scope, target),
            }
        });
        self.confirm_staged_agent_review(hwnd, staged);
    }

    pub(super) fn capture_agent_apply_style(
        &self, hwnd: HWND,
    ) -> Result<Option<crate::agent_review::style_apply::ApplyStyleReview>, String> {
        let scope = self.capture_formatting_target(hwnd).ok_or("현재 서식 대상을 확인할 수 없습니다.")?;
        let review_scope = self.next_style_scope()?;
        let choices = {
            let preview = self.preview.borrow();
            let source = preview.current_body_style_id().ok_or("현재 본문 문단 스타일을 확인하세요.")?;
            let (_, mut choices) = preview.stored_body_styles().map_err(|_| "문단 스타일 목록을 읽을 수 없습니다.")?;
            let declarations = choices.clone();
            choices.retain(|(id, _)| *id != source && crate::agent_review::style_apply::unique_name(&declarations, *id).is_ok());
            if choices.is_empty() { return Err("적용할 기존 문단 스타일이 없습니다.".into()); }
            choices
        };
        let point = super::window_body_style::style_menu_position()?;
        let selected = crate::preview::body_font_menu::choose_declaration(hwnd, point.x, point.y, &choices, None)
            .map_err(|_| "문단 스타일 목록을 열 수 없습니다.")?;
        let Some(style) = selected else { return Ok(None) };
        let preview = self.preview.borrow();
        if !self.formatting_target_matches(&preview, &scope) {
            return Err("선택 중 문서나 업무가 바뀌었습니다.".into());
        }
        preview.prepare_apply_style_review(style, review_scope).map(Some).map_err(|error| error.to_string())
    }

    pub(super) fn review_agent_apply_style(
        &self, hwnd: HWND, target: crate::agent_review::style_apply::ApplyStyleReview,
    ) {
        let staged = self.next_style_scope().and_then(|scope| {
            self.model_session.prepare_apply_style(&self.preview.borrow(), scope, target)
        });
        self.confirm_staged_agent_review(hwnd, staged);
    }

    pub(super) fn capture_agent_blank_table(
        &self, hwnd: HWND,
    ) -> Result<Option<(u64, crate::agent_review::blank_table::BlankTableReview)>, String> {
        let tab = self.active_document_tab().ok_or("현재 문서 탭이 없습니다.")?;
        let captured = self.preview.borrow().agent_body_insert_position().map_err(|error| error.to_string())?;
        let Some(options) = crate::insert_table_dialog::insert_table_options(hwnd).map_err(|error| error.to_string())? else {
            return Ok(None);
        };
        if self.active_document_tab() != Some(tab) {
            return Err("표 설정 중 현재 문서 탭이 바뀌었습니다.".into());
        }
        self.preview.borrow().prepare_agent_blank_table(captured, options.dimensions, options.width)
            .map(|review| Some((tab.get(), review))).map_err(|error| error.to_string())
    }

    pub(super) fn capture_agent_body_insert(
        &self, hwnd: HWND,
    ) -> Result<Option<(crate::agent_review::next_paragraph_style::NextStyleScope, crate::agent_review::body_paragraph_insert::BodyParagraphInsertReview)>, String> {
        let scope = self.next_style_scope()?;
        let captured = self.preview.borrow().agent_body_insert_position().map_err(|error| error.to_string())?;
        let Some(insertion) = crate::story_dialog::edit_body_insert_paragraphs(hwnd).map_err(|error| error.to_string())? else {
            return Ok(None);
        };
        if self.next_style_scope()? != scope {
            return Err("입력하는 동안 업무나 문서 탭이 바뀌었습니다.".into());
        }
        self.preview.borrow().prepare_agent_body_insert(captured, &insertion)
            .map(|review| Some((scope, review))).map_err(|error| error.to_string())
    }

    pub(super) fn capture_agent_style_create(
        &self, hwnd: HWND,
    ) -> Result<Option<(crate::agent_review::style_create::CreateStyleReview, AgentReviewText)>, String> {
        let tab = self.active_document_tab().ok_or("현재 문서 탭이 없습니다.")?;
        let scope = self.capture_formatting_target(hwnd).ok_or("현재 서식 대상을 확인할 수 없습니다.")?;
        let source = self.preview.borrow().current_body_style_id().ok_or("일반 본문 문단을 선택하세요.")?;
        let name = crate::story_dialog::edit_single_line(
            hwnd, "AI 새 문단 스타일", "문서 안에서만 사용할 새 이름", "",
        ).map_err(|error| error.to_string())?;
        let Some(name) = name else { return Ok(None) };
        let preview = self.preview.borrow();
        if !self.formatting_target_matches(&preview, &scope) {
            return Err("이름 입력 중 문서 또는 선택이 바뀌었습니다.".into());
        }
        preview.capture_style_creation(tab, source, &name).map(Some).map_err(|error| error.to_string())
    }

    pub(super) fn review_agent_style_create(
        &self, hwnd: HWND, target: crate::agent_review::style_create::CreateStyleReview, comparison: AgentReviewText,
    ) {
        let staged = self.model_session.prepare_style_create(
            &self.preview.borrow(), self.active_document_tab(), target, comparison,
        );
        self.confirm_staged_agent_review(hwnd, staged);
    }

    pub(super) fn capture_agent_style_rename(
        &self, hwnd: HWND,
    ) -> Result<Option<(crate::agent_review::style_rename::RenameReview, AgentReviewText)>, String> {
        let tab = self.active_document_tab().ok_or("현재 문서 탭이 없습니다.")?;
        let scope = self.capture_formatting_target(hwnd).ok_or("현재 서식 대상을 확인할 수 없습니다.")?;
        let id = self.preview.borrow().current_style_rename_id().ok_or("이름을 바꿀 일반 본문 스타일을 선택하세요.")?;
        let name = crate::story_dialog::edit_single_line(
            hwnd, "AI 문단 스타일 새 이름", "문서 안에서만 사용할 새 이름", "",
        ).map_err(|error| error.to_string())?;
        let Some(name) = name else { return Ok(None) };
        let preview = self.preview.borrow();
        if !self.formatting_target_matches(&preview, &scope) {
            return Err("이름 입력 중 문서 또는 선택이 바뀌었습니다.".into());
        }
        preview.review_current_style_rename(tab, id, &name).map_err(|error| error.to_string())?
            .map(Some).ok_or_else(|| "이 문서의 스타일 참조를 검증할 수 없습니다.".into())
    }

    pub(super) fn review_agent_style_rename(
        &self, hwnd: HWND, target: crate::agent_review::style_rename::RenameReview, comparison: AgentReviewText,
    ) {
        let staged = self.model_session.prepare_style_rename(
            &self.preview.borrow(), self.active_document_tab(), target, comparison,
        );
        self.confirm_staged_agent_review(hwnd, staged);
    }

    pub(super) fn review_agent_line_numbers(&self, hwnd: HWND, target: crate::agent_review::LineNumberTarget) {
        let tab = self.active_document_tab().map(|id| id.get());
        let staged = self.model_session.prepare_line_numbers(&self.preview.borrow(), tab, target);
        self.confirm_staged_agent_review(hwnd, staged);
    }

    pub(super) fn confirm_staged_agent_review(&self, hwnd: HWND, staged: Result<(usize, AgentReviewText), String>) {
        self.confirm_staged_review(hwnd, staged, None);
    }

    fn confirm_staged_review(&self, hwnd: HWND, staged: Result<(usize, AgentReviewText), String>, run: Option<usize>) {
        let finish_candidate = |end| {
            if let Some(run) = run { self.model_session.finish_candidate_review(run, end); }
        };
        let (id, comparison) = match staged {
            Ok(staged) => staged,
            Err(message) => {
                finish_candidate(CandidateReviewEnd::Rejected);
                return self.set_notice(hwnd, message);
            }
        };
        let original_focus = unsafe { GetFocus() };
        let accepted = confirm_structured_agent_edit(
            hwnd, self.model_session.review_outline(id), &comparison.before, &comparison.after);
        let declined = matches!(&accepted, Ok(false));
        restore_review_focus(hwnd, original_focus);

        match self.model_session.resolve_document_review(id, accepted.map_err(|error| error.to_string())) {
            ReviewDecision::Ignored => finish_candidate(CandidateReviewEnd::Cancelled),
            ReviewDecision::Notice(message) => {
                finish_candidate(if declined { CandidateReviewEnd::Cancelled } else { CandidateReviewEnd::Rejected });
                self.set_notice(hwnd, message);
            }
            ReviewDecision::Queue => {
                if unsafe { PostMessageW(Some(hwnd), AGENT_APPLY_MESSAGE, WPARAM(id), Default::default()) }.is_err() {
                    self.model_session.discard_document_review(id);
                    finish_candidate(CandidateReviewEnd::Rejected);
                    self.set_notice(hwnd, "AI 제안 적용을 예약하지 못했습니다.");
                } else if let Some(run) = run {
                    self.bind_candidate_activity_review(run, id);
                    finish_candidate(CandidateReviewEnd::Approved);
                    self.set_notice(hwnd, "AI 제안 편집을 승인했습니다. 적용을 기다립니다.");
                }
            }
        }
    }

    pub(super) fn cancel_agent_review(&self) {
        self.model_session.cancel_review();
    }

    fn publish_agent_hwp_sum_copy(&self, hwnd: HWND, target: crate::preview::table_calculation::StoredSumReview) {
        const STALE: &str = "검토하던 업무, 표 선택 또는 HWP 원본이 바뀌었습니다.";
        if self.file_prompt.get() || !self.stored_sum_target_is_current(&target) {
            return self.set_notice(hwnd, STALE);
        }
        self.file_prompt.set(true);
        let destination = crate::file_dialog::save_hwp_sum_copy(hwnd, "검증된 HWP 갱신 사본 저장");
        self.file_prompt.set(false);
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool() { return; }
        let path = match destination {
            Ok(Some(path)) => path,
            Ok(None) => return self.set_notice(hwnd, "HWP 갱신 사본 저장을 취소했습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if !self.stored_sum_target_is_current(&target) {
            return self.set_notice(hwnd, STALE);
        }
        let saved = self.preview.borrow().save_agent_hwp_sum_copy(target, path);
        match saved {
            Ok(()) => self.set_notice(hwnd, "검증된 HWP 갱신 사본을 저장했습니다."),
            Err(error) => self.set_notice(hwnd, super::file_error_message(error)),
        }
    }

    pub(super) fn apply_queued_agent_review(&self, hwnd: HWND, id: usize) {
        if self.model_session.confirmed_subdivision_scope(id)
            .is_some_and(|scope| self.subdivision_thirds_scope().as_ref() != Some(&scope))
        {
            self.model_session.discard_document_review(id);
            return self.set_notice(hwnd, "검토하던 셀이나 업무가 바뀌었습니다.");
        }
        if self.model_session.confirmed_table_edit_workspace(id)
            .is_some_and(|captured| self.month_fill_workspace().as_ref() != Some(&captured))
        {
            self.model_session.discard_document_review(id);
            return self.set_notice(hwnd, "검토하던 업무나 표 편집 상태가 바뀌었습니다.");
        }
        if let Some(target) = self.model_session.take_confirmed_hwp_sum_copy(id) {
            return self.publish_agent_hwp_sum_copy(hwnd, target);
        }
        // N013: number keys are not document edits; the window applies them to its keys.
        if let Some(review) = self.model_session.take_confirmed_style_shortcut(id) {
            return self.apply_agent_style_shortcut(hwnd, review);
        }
        let application = self.model_session.apply_document_review(id, &self.preview, self.active_document_tab().map(|tab| tab.get()), || {
            // OnEndComposition can queue a text commit before the document reflects it.
            self.file_prompt.get() || !self.tsf.try_borrow().is_ok_and(|slot| {
                slot.as_ref().is_none_or(|session| !session.lock_is_active() && session.document_change_ready())
            })
        }, || self.next_style_scope(), || {
            use crate::profile_directory::{ProfileArea, ProfileDirectory};
            if let Some(directory) = super::workspace_session_fixture() {
                return Ok(Some(directory));
            }
            let profile = self.view_profile.borrow();
            #[cfg(test)]
            if profile.is_none() { return Ok(None); }
            let directory = match profile.as_ref() {
                Some(profile) => Ok(profile.with_area(ProfileArea::Workspaces)),
                None => ProfileDirectory::for_current_user(ProfileArea::Workspaces),
            };
            directory.and_then(|directory| directory.existing()).map_err(|error| error.to_string())
        });
        let agent_loop = self.agent_loop_review_outcome(id, &application);
        use jueony_editor_native::workspaces::ActivityEditOutcome;
        let outcome = match &application {
            ReviewApplication::Changed | ReviewApplication::ChangedWithHistoryError
            | ReviewApplication::ChangedWithUnverifiedReadRange { .. } => Some(ActivityEditOutcome::Applied),
            ReviewApplication::Unchanged => Some(ActivityEditOutcome::NotApplied),
            ReviewApplication::Notice(_) => Some(ActivityEditOutcome::Failed),
            ReviewApplication::Ignored => None,
        };
        match application {
            ReviewApplication::Ignored => {}
            ReviewApplication::Unchanged => self.set_notice(hwnd, "변경 전과 변경 후가 같습니다."),
            ReviewApplication::Notice(message) => self.set_notice(hwnd, message),
            changed @ (ReviewApplication::Changed | ReviewApplication::ChangedWithHistoryError
                | ReviewApplication::ChangedWithUnverifiedReadRange { .. }) => {
                let visible = {
                    let mut preview = self.preview.borrow_mut();
                    self.sync_active_tsf(&mut preview);
                    preview.page().is_some()
                };
                if let ReviewApplication::ChangedWithUnverifiedReadRange { history_failed } = changed {
                    let notice = if history_failed {
                        "AI 제안을 적용했지만 변경 결과를 확인하지 못했고 업무 문서 이력도 기록하지 못했습니다."
                    } else {
                        "AI 제안을 적용했지만 변경 결과를 확인하지 못했습니다."
                    };
                    self.set_notice(hwnd, notice);
                } else if matches!(changed, ReviewApplication::ChangedWithHistoryError) {
                    self.set_notice(hwnd, "AI 제안을 적용했지만 업무 문서 이력을 기록하지 못했습니다.");
                } else if visible {
                    let notice = self.model_session.read_range_receipt.borrow()
                        .as_ref().filter(|receipt| receipt.review_id == id).map(|receipt| {
                        format!("AI 제안 적용 완료 · 구역 {} 문단 {} · 원본 UTF-8 {}..{} · {}→{}자 · 리비전 {}→{}",
                            receipt.range.paragraph.section + 1, receipt.range.paragraph.index + 1,
                            receipt.range.bytes.start, receipt.range.bytes.end,
                            receipt.before.characters, receipt.after.characters,
                            receipt.original.revision, receipt.applied.revision)
                    });
                    self.set_notice(hwnd, notice.as_deref().unwrap_or("AI 제안을 본문에 적용했습니다."));
                } else {
                    invalidate(hwnd);
                }
            }
        }
        if let Some(outcome) = outcome {
            self.finish_candidate_activity(hwnd, None, Some(id), outcome);
        }
        if let Some(agent_loop) = agent_loop {
            self.resume_agent_loop(hwnd, agent_loop);
        }
    }
}

fn restore_review_focus(owner: HWND, previous: HWND) {
    unsafe {
        let current = GetFocus();
        if GetActiveWindow() == owner
            && (current == owner || current.0.is_null())
            && IsWindow(Some(previous)).as_bool()
            && IsWindowEnabled(previous).as_bool()
            && (previous == owner || IsChild(owner, previous).as_bool())
        {
            let _ = SetFocus(Some(previous));
        }
    }
}


fn parse_cell_character_format(value: &str) -> Result<jueony_editor_native::CellCharacterFormat, String> {
    use jueony_editor_native::CellCharacterFormat;
    match value {
        "굵게" => return Ok(CellCharacterFormat::Bold(true)),
        "보통" => return Ok(CellCharacterFormat::Bold(false)),
        _ => {}
    }
    if let Some(hex) = value.strip_prefix('#') {
        if hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            let [_, red, green, blue] = u32::from_str_radix(hex, 16).map_err(|error| error.to_string())?.to_be_bytes();
            return Ok(CellCharacterFormat::TextColor([red, green, blue]));
        }
    } else if let Ok(size) = value.parse::<i32>() {
        if (1..=200).contains(&size) {
            return Ok(CellCharacterFormat::FontSize(size * 100));
        }
    }
    Err("굵게, 보통, 1–200 사이의 정수 또는 올바른 #RRGGBB 색을 입력하세요.".into())
}
