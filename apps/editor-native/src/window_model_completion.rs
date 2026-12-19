use super::*;

use crate::chat_record::ChatActivationScope;
use crate::document_tabs::DocumentTabId;
use crate::model_job::ProviderCallReceipt;
use jueony_editor_native::model_runtime::ModelFailure;

pub(super) struct ProviderFailureDetails {
    request: usize,
    tab: Option<DocumentTabId>,
    chat: Option<ChatActivationScope>,
    details: Option<String>,
}

impl ProviderFailureDetails {
    pub(super) fn new(request: usize, tab: Option<DocumentTabId>, chat: Option<ChatActivationScope>) -> Self {
        Self { request, tab, chat, details: None }
    }

    fn is_current(&self, state: &WindowState) -> bool {
        self.tab == state.active_document_tab() && WorkspaceSession::model_context(workspace_session_fixture())
            .is_ok_and(|chat| chat.map(|chat| chat.activation_scope()) == self.chat)
    }
}

impl WindowState {
    pub(super) fn provider_failure_notice(&self, error: ModelFailure, receipt: Option<(usize, &ProviderCallReceipt)>) -> String {
        let Some((id, receipt)) = receipt else { return error.to_string() };
        if error == ModelFailure::Cancelled { return error.to_string(); }
        let mut slot = self.provider_failure.borrow_mut();
        let Some(failure) = slot.as_mut().filter(|failure| failure.request == id) else {
            return error.to_string();
        };
        if !failure.is_current(self) {
            slot.take();
            return "요청을 보낸 문서나 업무가 바뀌어 오류 상세를 표시하지 않았습니다.".into();
        }
        let notice = error.to_string();
        if let Some(fingerprint) = &receipt.request_id_sha256 {
            failure.details = Some(format!("{notice}\r\n요청 지문 (SHA-256) {fingerprint}"));
            format!("{notice} AI 메뉴에서 요청 오류 상세 보기를 여세요.")
        } else {
            failure.details = Some(notice.clone());
            notice
        }
    }

    pub(super) fn current_provider_failure(&self) -> Option<String> {
        self.provider_failure.borrow().as_ref()
            .filter(|failure| failure.is_current(self)).and_then(|failure| failure.details.clone())
    }

    pub(super) fn show_provider_failure(&self, hwnd: HWND) {
        let Some(details) = self.current_provider_failure() else {
            return self.set_notice(hwnd, "현재 문서와 업무에서 확인할 요청 오류 상세가 없습니다.");
        };
        self.file_prompt.set(true);
        let shown = crate::story_dialog::inspect_selected_text(hwnd, "요청 오류 상세 보기", "Ctrl+C로 오류 상세 복사", &details);
        self.end_file_prompt(hwnd);
        if let Err(error) = shown { self.set_notice(hwnd, error.to_string()); }
    }

    pub(super) fn check_candidate_dispatch_target(&self, id: Option<usize>) {
        self.model_session.check_candidate_dispatch(id, |tab, edit| {
            // Reentrant UI work can hold either borrow while an issued permit is pending.
            // Treat an unobservable target as invalid rather than leaving the permit live.
            let (Ok(preview), Ok(tabs)) = (self.preview.try_borrow(), self.tabs.try_borrow()) else { return Some(false) };
            Some(tab == tabs.as_ref().map(|tabs| tabs.session.active().get()) && preview.matches_body_candidate_target(edit))
        });
    }

    pub(super) fn finish_model_if_ready(&self, hwnd: HWND, id: usize) {
        if self.file_prompt.get() || self.tsf_is_composing()
            || self.find_dialog.borrow().as_ref().and_then(FindDialog::window).is_some()
        {
            return;
        }
        self.check_candidate_dispatch_target(Some(id));
        self.show_candidate_progress(hwnd, id);
        self.show_translation_progress(hwnd, id);
        let Some(ModelCompletion { result, provider_receipt, cancellation, edit, recording, source, candidate_invalidated }) = self.model_session.finish_current(id) else { return };
        self.end_translation_progress(id);
        let receipt = provider_receipt.as_ref().map(|receipt| (id, receipt));
        let read_scope = self.read_suggestion_scope.borrow_mut().take();
        if candidate_invalidated || edit.as_ref().is_some_and(|edit| !self.body_candidate_target_is_current(edit)) {
            self.candidate_activity.take();
        }
        let pending = self.pending_read_paragraph.borrow_mut().take();
        let reading = read_scope.is_some()
            || pending.as_ref().is_some_and(|(request, _)| *request == id)
            || self.seed_followup.borrow().as_ref().is_some_and(|seed| seed.request == id)
            || matches!(&result, Ok(Ok(ModelOutput::LayoutAudit(..) | ModelOutput::LocalSelectionSummary(..))));
        let mut stale_paragraph_reply = false;
        if let Some((request, proof)) = pending {
            if request == id && !candidate_invalidated && !cancellation.is_cancelled()
                && matches!(&result, Ok(Ok(ModelOutput::Text(_))))
            {
                if self.read_paragraph_scope_is_current(&proof) {
                    self.read_paragraph_proof.replace(Some(ReadParagraphProof(proof)));
                } else {
                    stale_paragraph_reply = true;
                }
            }
        }
        if candidate_invalidated || cancellation.is_cancelled() || !matches!(&result, Ok(Ok(ModelOutput::Text(_)))) {
            let mut followup = self.seed_followup.borrow_mut();
            if followup.as_ref().is_some_and(|seed| seed.request == id) {
                followup.take();
            }
        } else if let Ok(Ok(ModelOutput::Text(outcome))) = &result {
            if let Some(followup) = self.seed_followup.borrow_mut().as_mut().filter(|seed| seed.request == id) {
                followup.suggested = followup.seed.proposed_paragraph(&outcome.text);
            }
        }
        let _ = unsafe { KillTimer(Some(hwnd), id) };
        self.file_prompt.set(true);
        self.cancel_text_drag(hwnd);
        let manual = self.manual_model.borrow_mut().take();
        let agent_recipe = self.agent_recipe.borrow_mut().take();
        let form_suggestions = self.pending_form_suggestions.borrow_mut().take();
        match result {
            // N031 turns close their own run, including on cancellation and invalidation.
            result if self.is_agent_loop_turn(id) => {
                self.continue_agent_loop(hwnd, id, result, cancellation.is_cancelled(), candidate_invalidated);
            }
            // A turn whose run already ended is discarded. Nothing is shown or applied.
            Ok(Ok(ModelOutput::AgentTurn(_))) => self.set_notice(hwnd, "AI 실행이 이미 끝나 늦게 도착한 응답을 버렸습니다."),
            _ if candidate_invalidated => self.set_notice(hwnd, "검토 대상 문서 또는 선택 범위가 바뀌었습니다."),
            _ if cancellation.is_cancelled() => self.set_notice(hwnd, "AI 요청을 취소했습니다."),
            _ if stale_paragraph_reply => self.set_notice(hwnd, "읽은 문단, 원본 또는 업무·채팅 범위가 바뀌어 응답을 표시하지 않았습니다."),
            Ok(Ok(ModelOutput::Translation(done))) => {
                self.file_prompt.set(false);
                self.finish_translation(hwnd, *done);
            }
            Ok(Ok(ModelOutput::StaleBodyCandidates)) => self.set_notice(hwnd, "검토 대상 문서 또는 선택 범위가 바뀌었습니다."),
            Ok(Ok(ModelOutput::BodyCandidatePolicyBlocked(error))) => self.set_notice(hwnd, error.to_string()),
            Ok(Ok(ModelOutput::BodyCandidateOutputOverrun)) => self.set_notice(hwnd, "공급자가 요청 한도보다 많은 출력 토큰을 보고해 후보 생성을 중지했습니다."),
            Ok(Ok(ModelOutput::OpenAiBodyDraft(generation, text))) => {
                self.file_prompt.set(false);
                self.review_current_body_draft(hwnd, generation, &text);
            }
            Ok(Ok(ModelOutput::LayoutAudit(target, result))) => self.review_model_layout_audit(hwnd, &target, &result),
            Ok(Ok(ModelOutput::LocalSelectionSummary(scope, result))) => self.review_local_selection_summary(hwnd, scope, result),
            Ok(Ok(ModelOutput::LocalConnectionCheck(scope, result))) => {
                if self.local_connection_scope(hwnd) == Some(scope) {
                    self.present_model_response(hwnd, &result.selection, &result.text, None);
                } else {
                    self.set_notice(hwnd, "연결을 확인하던 창이나 업무가 바뀌어 응답을 표시하지 않았습니다.");
                }
            }
            Ok(Ok(ModelOutput::LocalFormSuggestions(suggestions))) => {
                if let Some(pending) = form_suggestions {
                    self.finish_body_form_suggestions(hwnd, id, pending, suggestions);
                }
            }
            Ok(Ok(ModelOutput::ReadSuggestion { retry, result })) => {
                if let Some((scope, edit)) = read_scope.as_ref().zip(edit.as_ref())
                    .filter(|(scope, edit)| self.read_suggestion_is_current(scope, edit))
                {
                    match result {
                        Err(error) if !retry && jueony_editor_native::document_read_loop::PlannerFailure::from(error)
                            == jueony_editor_native::document_read_loop::PlannerFailure::TemporarilyUnavailable => {
                            if !self.approve_model_read_replan(hwnd) {
                                self.set_notice(hwnd, "본문 읽기 제안 재계획을 취소했습니다.");
                            } else if self.read_suggestion_is_current(scope, edit) {
                                self.start_model_request(hwnd, ModelCommand::ReadSuggestion { retry: true }, Some(ProviderId::OpenAiResponses));
                            } else {
                                self.set_notice(hwnd, "검토 대상 문서 또는 선택 범위가 바뀌었습니다.");
                            }
                        }
                        Ok(result) => self.present_model_response(hwnd, &result.selection, &result.text, None),
                        Err(error) => self.set_notice(hwnd, error.to_string()),
                    }
                } else {
                    self.set_notice(hwnd, "검토 대상 문서 또는 선택 범위가 바뀌었습니다.");
                }
            }
            Ok(Ok(ModelOutput::OpenAiBookmark(target, name))) => {
                self.review_agent_bookmark(hwnd, target, vec![crate::agent_review::AddBookmarkCall { slot: 0, name }]);
            }
            Ok(Ok(ModelOutput::OpenAiBookmarkRename(target, name))) => {
                self.review_agent_bookmark_rename(hwnd, target, vec![crate::agent_review::RenameBookmarkCall { slot: 0, name }]);
            }
            Ok(Ok(ModelOutput::OpenAiBookmarkDelete(target))) => {
                self.review_agent_bookmark_delete(hwnd, target, vec![crate::agent_review::DeleteBookmarkCall { slot: 0 }]);
            }
            Ok(Ok(ModelOutput::OpenAiSplitPrimary(target))) => {
                self.review_agent_split_primary(hwnd, target, &[crate::agent_review::SplitPrimaryCall { slot: 0 }]);
            }
            Ok(Ok(ModelOutput::OpenAiRectangleMerge(tab, target))) => {
                if self.active_document_tab().map(|current| current.get()) != Some(tab) {
                    return self.set_notice(hwnd, "표를 선택한 문서 탭이 바뀌었습니다.");
                }
                let staged = self.model_session.prepare_rectangle_merge(&self.preview.borrow(), tab, target);
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiRepeatTitles(tab, target))) => {
                if self.active_document_tab().map(|current| current.get()) != Some(tab) {
                    return self.set_notice(hwnd, "표를 선택한 문서 탭이 바뀌었습니다.");
                }
                let staged = self.model_session.prepare_repeat_titles(&self.preview.borrow(), tab, target);
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiTableGeometry(tab, target))) => {
                if self.active_document_tab().map(|current| current.get()) != Some(tab) {
                    return self.set_notice(hwnd, "표를 선택한 문서 탭이 바뀌었습니다.");
                }
                let staged = self.model_session.prepare_table_geometry(&self.preview.borrow(), tab, target);
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiTablePageBreak(tab, review, text))) => {
                if self.active_document_tab().map(|current| current.get()) != Some(tab) {
                    return self.set_notice(hwnd, "표를 선택한 문서 탭이 바뀌었습니다.");
                }
                let staged = self.model_session.prepare_table_page_break(&self.preview.borrow(), tab, review, text);
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiJoinTables(target))) => {
                let staged = self.model_session.prepare_join_tables(&self.preview.borrow(), target, self.active_document_tab().map(|tab| tab.get()));
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiHeaderFooterText(target))) => {
                let staged = self.model_session.prepare_header_footer_text(&self.preview.borrow(), self.active_document_tab(), target);
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiHeaderFooterBold(target))) => {
                let staged = self.model_session.prepare_header_footer_bold(&self.preview.borrow(), self.active_document_tab(), target);
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiHeaderFooterCreation(target))) => {
                if self.month_fill_workspace().as_ref() != target.workspace() {
                    return self.set_notice(hwnd, "확인한 머리말·꼬리말의 업무나 문서 보호가 바뀌었습니다.");
                }
                let staged = self.model_session.stage_provider_header_footer_creation(&self.preview.borrow(), self.active_document_tab(), target);
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiHeaderFooterDeletion(target, comparison))) => {
                if self.month_fill_workspace().as_ref() != target.workspace() {
                    return self.set_notice(hwnd, "확인한 머리말·꼬리말의 업무나 문서 보호가 바뀌었습니다.");
                }
                let staged = self.model_session.stage_provider_header_footer_deletion(&self.preview.borrow(),
                    self.active_document_tab(), target, comparison);
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiHeaderFooterAlignment(original_tab, target))) => {
                let tab = self.active_document_tab().map(|id| id.get());
                let staged = self.model_session.prepare_header_footer_alignment(&self.preview.borrow(), tab, original_tab, target);
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiMasterLine(original_tab, target))) => {
                let tab = self.active_document_tab().map(|id| id.get());
                let staged = self.model_session.prepare_master_line(&self.preview.borrow(), tab, original_tab, target);
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiSolidBackground(original_tab, target))) => {
                let tab = self.active_document_tab().map(|id| id.get());
                let staged = self.model_session.prepare_solid_background(&self.preview.borrow(), tab, original_tab, target);
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiNextStyle(target))) => self.review_agent_next_style(hwnd, target),
            Ok(Ok(ModelOutput::OpenAiBodyWeight(target))) => self.review_agent_body_weight(hwnd, target),
            Ok(Ok(ModelOutput::OpenAiBodyParagraphFormat(target))) => self.review_agent_body_paragraph_format(hwnd, target),
            Ok(Ok(ModelOutput::OpenAiApplyStyle(target))) => self.review_agent_apply_style(hwnd, target),
            Ok(Ok(ModelOutput::OpenAiBlankTable(captured_tab, target))) => {
                let tab = self.active_document_tab().map(|tab| tab.get());
                let staged = self.model_session.prepare_blank_table(&self.preview.borrow(), tab, captured_tab, target);
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiBasicListCreate(target))) => self.review_agent_basic_list_create(hwnd, target),
            Ok(Ok(ModelOutput::OpenAiBodyParagraphInsert(captured_scope, target))) => {
                let staged = self.next_style_scope().and_then(|scope|
                    self.model_session.prepare_body_paragraph_insert(&self.preview.borrow(), scope, captured_scope, target));
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiStyleCreate(target, comparison))) => {
                self.review_agent_style_create(hwnd, target, comparison);
            }
            Ok(Ok(ModelOutput::OpenAiOutline(target))) => self.review_agent_outline(hwnd, target),
            Ok(Ok(ModelOutput::OpenAiNumberingClone(target))) => self.review_agent_numbering_clone(hwnd, target),
            Ok(Ok(ModelOutput::OpenAiStyleRename(target, comparison))) => {
                self.review_agent_style_rename(hwnd, target, comparison);
            }
            Ok(Ok(ModelOutput::OpenAiStoredSum(target))) => {
                if !self.stored_sum_target_is_current(&target) {
                    self.set_notice(hwnd, "확인한 업무나 표 편집 상태가 바뀌었습니다.");
                } else {
                    let tab = self.active_document_tab().map(|tab| tab.get());
                    let staged = self.model_session.prepare_stored_sum(&self.preview.borrow(), tab, target);
                    self.confirm_staged_agent_review(hwnd, staged);
                }
            }
            Ok(Ok(ModelOutput::OpenAiFormulaFill(target))) => {
                if !self.formula_fill_target_is_current(&target) {
                    self.set_notice(hwnd, "확인한 업무나 표 편집 상태가 바뀌었습니다.");
                } else {
                    let tab = self.active_document_tab().map(|tab| tab.get());
                    let staged = self.model_session.prepare_formula_fill(&self.preview.borrow(), tab, target);
                    self.confirm_staged_agent_review(hwnd, staged);
                }
            }
            Ok(Ok(ModelOutput::OpenAiMonthFill(target))) => {
                if self.month_fill_workspace().as_ref() != Some(&target.workspace) {
                    self.set_notice(hwnd, "확인한 업무나 표 편집 상태가 바뀌었습니다.");
                } else {
                    let tab = self.active_document_tab().map(|tab| tab.get());
                    let staged = self.model_session.prepare_month_fill(&self.preview.borrow(), tab, target);
                    self.confirm_staged_agent_review(hwnd, staged);
                }
            }
            Ok(Ok(ModelOutput::OpenAiSectionTabs(target))) => {
                let tab = self.active_document_tab().map(|tab| tab.get());
                let staged = self.model_session.prepare_section_tabs(&self.preview.borrow(), tab, target);
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiPositionedNestedCaption(review))) => {
                if self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
                    self.set_notice(hwnd, "편집 상태가 바뀌어 캡션 검토를 중단했습니다.");
                } else {
                    let staged = self.next_style_scope().and_then(|scope| {
                        self.model_session.prepare_positioned_nested_caption(&self.preview.borrow(), scope, review)
                    });
                    self.confirm_staged_agent_review(hwnd, staged);
                }
            }
            Ok(Ok(ModelOutput::OpenAiNestedCellText(review))) => {
                if self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
                    self.set_notice(hwnd, "편집 상태가 바뀌어 중첩 셀 검토를 중단했습니다.");
                } else {
                    let staged = self.next_style_scope().and_then(|scope| {
                        self.model_session.prepare_nested_cell_text(&self.preview.borrow(), scope, review)
                    });
                    self.confirm_staged_agent_review(hwnd, staged);
                }
            }
            Ok(Ok(ModelOutput::OpenAiNestedSpan(review))) => {
                if self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
                    self.set_notice(hwnd, "편집 상태가 바뀌어 중첩 표 셀 검토를 중단했습니다.");
                } else {
                    let staged = self.next_style_scope().and_then(|scope| {
                        self.model_session.prepare_nested_span(&self.preview.borrow(), scope, review)
                    });
                    self.confirm_staged_agent_review(hwnd, staged);
                }
            }
            Ok(Ok(ModelOutput::OpenAiTableRowSplit(review))) => {
                let staged = self.next_style_scope().and_then(|scope| {
                    self.model_session.prepare_table_row_split(&self.preview.borrow(), scope, review)
                });
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiSectionColumns(review))) => {
                let tab = self.active_document_tab().map(|id| id.get());
                let staged = self.model_session.prepare_section_columns(&self.preview.borrow(), tab, review);
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiSectionPaper(target))) => {
                let tab = self.active_document_tab().map(|tab| tab.get());
                let staged = self.model_session.prepare_section_paper(&self.preview.borrow(), tab, target);
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiSectionLayout(target))) => {
                let tab = self.active_document_tab().map(|tab| tab.get());
                let staged = self.model_session.prepare_section_layout(&self.preview.borrow(), tab, target);
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiSectionBreak(target))) => {
                let tab = self.active_document_tab().map(|id| id.get());
                let staged = self.model_session.prepare_section_break(&self.preview.borrow(), tab, target);
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiSectionMerge(tab, review))) => {
                if self.active_document_tab().map(|current| current.get()) != Some(tab)
                    || (review.removes_empty_section() && self.month_fill_workspace().as_ref() != review.workspace())
                {
                    return self.set_notice(hwnd, "구역을 선택한 문서 탭이 바뀌었습니다.");
                }
                let staged = self.model_session.prepare_section_merge(&self.preview.borrow(), tab, review);
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiPageHide(target))) => {
                let tab = self.active_document_tab().map(|id| id.get());
                let staged = self.model_session.prepare_page_hide(&self.preview.borrow(), tab, target);
                self.confirm_staged_agent_review(hwnd, staged);
            }
            Ok(Ok(ModelOutput::OpenAiLineNumbers(target))) => self.review_agent_line_numbers(hwnd, target),
            Ok(Ok(ModelOutput::OpenAiSimpleRow(prepared))) => {
                self.file_prompt.set(false);
                self.confirm_prepared_simple_row(hwnd, prepared);
            }
            Ok(Ok(ModelOutput::OpenAiEmptyRowDelete(prepared))) => {
                self.file_prompt.set(false);
                self.confirm_prepared_empty_row_delete(hwnd, prepared);
            }
            Ok(Ok(ModelOutput::OpenAiEmptyColumnDelete(prepared))) => {
                self.file_prompt.set(false);
                self.confirm_prepared_empty_column_delete(hwnd, prepared);
            }
            Ok(Ok(ModelOutput::OpenAiSimpleColumn(prepared))) => {
                self.file_prompt.set(false);
                self.confirm_prepared_simple_column(hwnd, prepared);
            }
            Ok(Ok(ModelOutput::OpenAiCellBold(target))) => {
                self.file_prompt.set(false);
                self.confirm_prepared_cell_bold(hwnd, target);
            }
            Ok(Ok(ModelOutput::OpenAiCellAlignment(target))) => {
                self.file_prompt.set(false);
                self.confirm_prepared_cell_alignment(hwnd, target);
            }
            Ok(Ok(ModelOutput::OpenAiCellPadding(target))) => {
                self.file_prompt.set(false);
                self.confirm_prepared_cell_padding(hwnd, target);
            }
            Ok(Ok(ModelOutput::OpenAiRowHeight(target))) => {
                self.file_prompt.set(false);
                self.confirm_prepared_row_height(hwnd, target);
            }
            Ok(Ok(ModelOutput::OpenAiCellWidth(target))) => {
                self.file_prompt.set(false);
                self.confirm_prepared_cell_width(hwnd, target);
            }
            Ok(Ok(ModelOutput::OpenAiSubdivision(target))) => {
                self.review_agent_subdivision(hwnd, target, Some(&[crate::agent_review::SubdivisionCall { slot: 0 }]));
            }
            Ok(Ok(ModelOutput::OpenAiChosenSubdivision(selection, rows, columns))) => {
                self.review_agent_chosen_subdivision(hwnd, selection, rows, columns);
            }
            Ok(Ok(ModelOutput::OpenAiSimpleCellText(target, replacement))) => {
                let tab = target.tab();
                if target.workspace().is_none() || self.month_fill_workspace().as_ref() != target.workspace()
                    || self.active_document_tab().map(|current| current.get()) != Some(tab) || !self.active_document_allows_cell_edit()
                {
                    self.set_notice(hwnd, "선택한 문서 탭 또는 편집 잠금이 변경되었습니다.");
                } else {
                    let staged = self.model_session.prepare_simple_cell_text(&self.preview.borrow(), tab, target, replacement);
                    self.confirm_staged_agent_review(hwnd, staged);
                }
            }
            Ok(Ok(ModelOutput::OpenAiReplacePrimary(target, replacement))) => {
                self.review_agent_replace_primary(hwnd, target, &[crate::agent_review::ReplacePrimaryCall { slot: 0, replacement }]);
            }
            Ok(Ok(ModelOutput::ConvergedBodyCandidate(replacement))) => match edit {
                Some(edit) if self.body_candidate_target_is_current(&edit) => self.review_converged_body_candidate(hwnd, id, edit, replacement),
                _ => self.set_notice(hwnd, "검토 대상 문서 또는 선택 범위가 바뀌었습니다."),
            },
            Ok(Ok(ModelOutput::OpenAiBodyCandidates(candidates))) => {
                if edit.is_some_and(|edit| self.body_candidate_target_is_current(&edit)) {
                    self.review_body_candidates(hwnd, &candidates, Some(id));
                } else {
                    self.set_notice(hwnd, "검토 대상 문서 또는 선택 범위가 바뀌었습니다.");
                }
            }
            Ok(Ok(ModelOutput::OpenAiRewrite(bytes))) => match edit {
                Some(edit) => self.review_agent_response(hwnd, edit, receipt, |review| review.receive_openai_response(&bytes, &cancellation)),
                None => self.set_notice(hwnd, "현재 요청에 본문 변경 응답을 사용할 수 없습니다."),
            },
            Ok(Ok(ModelOutput::AnthropicRewrite(bytes))) => match edit {
                Some(edit) => self.review_agent_response(hwnd, edit, receipt, |review| review.receive_anthropic_response(&bytes, &cancellation)),
                None => self.set_notice(hwnd, "현재 요청에 본문 변경 응답을 사용할 수 없습니다."),
            },
            Ok(Ok(ModelOutput::GeminiRewrite(bytes))) => match edit {
                Some(edit) => self.review_agent_response(hwnd, edit, receipt, |review| review.receive_gemini_response(&bytes, &cancellation)),
                None => self.set_notice(hwnd, "현재 요청에 본문 변경 응답을 사용할 수 없습니다."),
            },
            Ok(Ok(ModelOutput::HyperClovaRewrite(bytes))) => match edit {
                Some(edit) => self.review_agent_response(hwnd, edit, receipt, |review| review.receive_hyperclova_response(&bytes, &cancellation)),
                None => self.set_notice(hwnd, "현재 요청에 본문 변경 응답을 사용할 수 없습니다."),
            },
            Ok(Ok(ModelOutput::LocalReadRangeProposal(replacement))) => match edit {
                Some(edit) => self.review_agent_tools(hwnd, edit, vec![AgentToolCall {
                    id: "local-read-range".to_owned(), name: REPLACE_BODY_TOOL.to_owned(), slot: 0, replacement,
                }]),
                None => self.set_notice(hwnd, "현재 읽은 범위에 교체 제안을 사용할 수 없습니다."),
            },
            Ok(Ok(ModelOutput::Text(result))) if manual.is_some() => {
                self.finish_manual_macro_model(hwnd, manual.unwrap(), &result.text);
            }
            Ok(Ok(ModelOutput::Text(result))) if agent_recipe.is_some() => {
                self.finish_agent_recipe(hwnd, agent_recipe.unwrap(), &result.text);
            }
            Ok(Ok(ModelOutput::Text(result))) => match edit {
                Some(edit) => self.review_agent_tools(hwnd, edit, vec![AgentToolCall {
                    // Text-only rewrite providers return a literal paragraph for the selected slot.
                    id: "rewrite".to_owned(), name: REPLACE_BODY_TOOL.to_owned(), slot: 0,
                    replacement: result.text,
                }]),
                None => self.present_response_with_source(hwnd, &result.selection, &result.text, recording, source.as_ref()),
            },
            Ok(Err(error)) => self.set_notice(hwnd, self.provider_failure_notice(error, receipt)),
            Err(_) => self.set_notice(hwnd, "AI 요청 작업이 중단됐습니다."),
        }
        if reading {
            self.end_document_read_modal();
        } else {
            self.file_prompt.set(false);
        }
        self.finish_candidate_activity(hwnd, Some(id), None, jueony_editor_native::workspaces::ActivityEditOutcome::NotApplied);
        if !reading {
            self.tsf_update(hwnd);
        }
    }

    pub(super) fn present_model_response(&self, hwnd: HWND, model: &ModelSelection, text: &str, recording: Option<ChatRecording>) {
        self.present_response_with_source(hwnd, model, text, recording, None);
    }

    fn present_response_with_source(&self, hwnd: HWND, model: &ModelSelection, text: &str,
        recording: Option<ChatRecording>, source: Option<&crate::reference_approval::ResponseSource>) {
        // The completion handler owns the modal guard through display and save.
        debug_assert!(recording.is_none() || self.file_prompt.get());
        if let Some(destination) = &recording {
            let hosted = matches!(model.provider(), ProviderId::AnthropicMessages | ProviderId::GeminiGenerateContent);
            match destination.destination_rejection(hosted) {
                Ok(None) => {}
                Ok(Some(notice)) => return self.set_notice(hwnd, notice),
                Err(error) => return self.set_notice(hwnd, error.to_string()),
            }
        }
        let shown = match source {
            Some(bound) => crate::model_dialog::choose_response_source_navigation(hwnd, model, text, &bound.labels,
                &|index| self.read_response_source(bound, index).map_err(|error| error.to_string()), bound.can_navigate()),
            None => show_model_response(hwnd, model, text).map(|_| None),
        };
        let navigate = match shown {
            Ok(choice) => choice,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let mut notice = format!("{} 응답을 확인했습니다.", provider_label(model.provider()));
        if let (Some(source), Some(index)) = (source, navigate) {
            let result = if index == 0 { self.navigate_response_source(hwnd, source) }
                else { Err("이 요청에서 승인한 자료 위치를 선택하세요.".into()) };
            notice = match result {
                Ok(()) => "승인한 자료의 문서 위치를 열었습니다.".to_owned(),
                Err(error) => format!("승인한 문서 위치를 열 수 없습니다. {error}"),
            };
        }
        if let Some(recording) = recording {
            match recording.save_destination_is_current() {
                Ok(true) => {}
                Ok(false) => return self.set_notice(hwnd, "업무 채팅 상태가 바뀌어 저장 확인을 열지 않았습니다."),
                Err(error) => return self.set_notice(hwnd, error.to_string()),
            }
            let prompt: Vec<_> = format!("이 질문과 응답을 다음 업무 채팅에 저장할까요?\n\n{}", recording.destination())
                .encode_utf16().chain([0]).collect();
            let save = unsafe {
                MessageBoxW(Some(hwnd), PCWSTR(prompt.as_ptr()), w!("업무 채팅에 저장"),
                    MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION)
            } == IDYES;
            if save {
                return match recording.save(text) {
                    Ok(()) if navigate.is_some() => self.set_notice(hwnd, format!("{notice} 질문과 응답을 해당 업무 채팅에 저장했습니다.")),
                    Ok(()) => self.set_notice(hwnd, "질문과 응답을 해당 업무 채팅에 저장했습니다."),
                    Err(error) => self.set_notice(hwnd, error.to_string()),
                };
            }
        }
        self.set_notice(hwnd, notice);
    }
}
