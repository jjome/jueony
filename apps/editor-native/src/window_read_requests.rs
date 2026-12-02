use super::*;

impl WindowState {
    pub(super) fn start_read_seed_request(&self, hwnd: HWND) {
        use crate::model_dialog::{choose_local_model, confirm_read_seed_destination, confirm_read_seed_scope};
        use jueony_editor_native::{document_read_seed::ReadSeedScope, model_runtime::ChatModelApproval};

        let Some(tab) = self.active_document_tab() else {
            return self.set_notice(hwnd, "본문 주소를 읽을 문서 탭을 선택하세요.");
        };
        self.seed_followup.borrow_mut().take();
        self.read_paragraph_proof.borrow_mut().take();
        let (version, section) = self.preview.borrow().header_footer_target();
        let source = self.preview.borrow().view_source().ok();
        let chat = match WorkspaceSession::model_context(workspace_session_fixture()) {
            Ok(Some(chat)) => chat,
            Ok(None) => return self.set_notice(hwnd, "본문 주소를 요청할 업무와 채팅을 선택하세요."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let stale = "승인한 문서 탭, 구역 또는 채팅이 바뀌어 전송하지 않았습니다.";
        match confirm_read_seed_scope(hwnd, section) {
            Ok(true) => {}
            Ok(false) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        }
        let selection = match choose_local_model(hwnd, None) {
            Ok(Some(selection)) => selection,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if !self.document_read_input_ready() || self.active_document_tab() != Some(tab) {
            return self.set_notice(hwnd, stale);
        }
        let settings = match chat.confirm_local_settings(selection.clone()) {
            Ok(settings) => settings,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let scope = ReadSeedScope { tab: tab.get(), version, workspace_revision: chat.revision(), chat: settings };
        let seed = self.preview.borrow().capture_read_seed(scope.clone(), section);
        let Ok(seed) = seed else {
            return self.set_notice(hwnd, "선택한 구역에서 본문 문단 주소를 준비할 수 없습니다.");
        };
        let Ok(review) = seed.preview_payload().and_then(|bytes| {
            String::from_utf8(bytes).map_err(|_| jueony_editor_native::document_read_seed::ReadSeedError::Encoding)
        }) else { return self.set_notice(hwnd, "확인할 주소 목록을 준비할 수 없습니다."); };
        match confirm_read_seed_destination(hwnd, &selection, &review) {
            Ok(true) => {}
            Ok(false) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        }
        if !self.document_read_input_ready() || self.active_document_tab() != Some(tab) {
            return self.set_notice(hwnd, stale);
        }
        let current = match chat.confirm_local_settings(selection) {
            Ok(settings) => ReadSeedScope { chat: settings, ..scope },
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let payload = self.preview.borrow().consume_read_seed(&seed, &current, section);
        let Ok(payload) = payload else {
            return self.set_notice(hwnd, stale);
        };
        if payload != review.as_bytes() {
            return self.set_notice(hwnd, "승인한 주소 목록이 바뀌어 전송하지 않았습니다.");
        }
        let approval = ChatModelApproval::from_user_approval(&current.chat);
        let mut failure = None;
        let mut request = 0;
        let started = self.model_session.start(None, None, |id| {
            request = id;
            if unsafe { SetTimer(Some(hwnd), id, 125, None) } == 0 {
                return Err("AI 작업 상태 확인을 시작할 수 없습니다.");
            }
            crate::model_launch::local_read_seed(&current.chat, approval, review).map_err(|error| {
                let _ = unsafe { KillTimer(Some(hwnd), id) };
                failure = Some(error.to_string());
                "본문 주소 요청 작업을 시작할 수 없습니다."
            })
        });
        match started {
            Ok(()) => {
                if let Some(source) = source {
                    self.seed_followup.replace(Some(SeedFollowup { request, seed, scope: current, section, suggested: None, source }));
                }
                self.set_notice(hwnd, "본문 주소 요청의 응답을 기다립니다. Ctrl+Shift+M으로 취소할 수 있습니다.");
            }
            Err(message) => self.set_notice(hwnd, failure.unwrap_or_else(|| message.to_owned())),
        }
    }

    pub(super) fn start_seed_paragraph_request(&self, hwnd: HWND) {
        use jueony_editor_native::Paragraph;

        self.read_paragraph_proof.borrow_mut().take();
        let Some(mut followup) = self.seed_followup.borrow_mut().take() else {
            return self.set_notice(hwnd, "먼저 저장된 문서에서 본문 문단 주소를 승인하세요.");
        };
        let Ok(Some(chat)) = WorkspaceSession::model_context(workspace_session_fixture()) else {
            return self.set_notice(hwnd, "본문을 요청할 업무와 채팅을 선택하세요.");
        };
        let changed = "승인한 본문 범위, 원본 또는 채팅이 바뀌어 전송하지 않았습니다.";
        let selection = followup.scope.chat.selection().clone();
        let still_current = || {
            let preview = self.preview.borrow();
            self.document_read_input_ready()
                && self.active_document_tab().is_some_and(|tab| tab.get() == followup.scope.tab)
                && chat.revision() == followup.scope.workspace_revision
                && chat.confirm_local_settings(selection.clone()).ok().as_ref() == Some(&followup.scope.chat)
                && preview.document_version() == followup.scope.version
                && preview.view_source().ok().as_ref() == Some(&followup.source)
        };
        if !still_current() {
            return self.set_notice(hwnd, changed);
        }
        let suggested = followup.suggested.map(|paragraph| paragraph.index.to_string()).unwrap_or_default();
        let Ok(Some(input)) = crate::story_dialog::edit_single_line(
            hwnd, "승인 목록의 본문 문단", "주소 목록의 문단 번호를 확인하세요 (0부터 시작). 모델 제안은 초깃값으로만 표시합니다.", &suggested,
        ) else { return; };
        let Ok(index) = input.trim().parse::<usize>() else {
            return self.set_notice(hwnd, "주소 목록의 문단 번호를 입력하세요.");
        };
        if !still_current() {
            return self.set_notice(hwnd, changed);
        }
        let paragraph = Paragraph { section: followup.section, index };
        let reviewed = self.preview.borrow().review_seed_paragraph(&mut followup.seed, &followup.scope, paragraph);
        let Ok(text) = reviewed else {
            return self.set_notice(hwnd, "승인 목록의 평문 문단 한 개만 읽을 수 있습니다. 최대 4,000자입니다.");
        };
        match crate::model_dialog::confirm_seed_paragraph_destination(hwnd, &selection, &text) {
            Ok(true) => {}
            Ok(false) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        }
        if !still_current() {
            return self.set_notice(hwnd, changed);
        }
        let checked = self.preview.borrow().review_seed_paragraph(&mut followup.seed, &followup.scope, paragraph);
        if checked.as_deref().ok() != Some(text.as_str()) {
            return self.set_notice(hwnd, changed);
        }
        let settings = &followup.scope.chat;
        let approval = jueony_editor_native::model_runtime::ChatModelApproval::from_user_approval(settings);
        let range = jueony_editor_native::TextRange { paragraph, bytes: 0..text.len() };
        let editor = self.preview.borrow().read_paragraph_editor_identity();
        let mut failure = None;
        let mut request = 0;
        let started = self.model_session.start(None, None, |id| {
            request = id;
            if unsafe { SetTimer(Some(hwnd), id, 125, None) } == 0 {
                return Err("AI 작업 상태 확인을 시작할 수 없습니다.");
            }
            crate::model_launch::local_read_seed(settings, approval, text).map_err(|error| {
                let _ = unsafe { KillTimer(Some(hwnd), id) };
                failure = Some(error.to_string());
                "본문 한 문단 읽기 작업을 시작할 수 없습니다."
            })
        });
        match started {
            Ok(()) => {
                self.pending_read_paragraph.replace(Some((request, ReadParagraphScope {
                    scope: followup.scope, editor, source: followup.source, range, reviewed_range: None,
                })));
                self.set_notice(hwnd, "본문 한 문단 읽기 응답을 기다립니다.");
            }
            Err(message) => self.set_notice(hwnd, failure.unwrap_or_else(|| message.to_owned())),
        }
    }

    pub(super) fn read_paragraph_scope_is_current(&self, proof: &ReadParagraphScope) -> bool {
        if self.active_document_tab().is_none_or(|tab| tab.get() != proof.scope.tab) {
            return false;
        }
        let preview = self.preview.borrow();
        if preview.document_version() != proof.scope.version
            || !std::sync::Arc::ptr_eq(&proof.editor, &preview.read_paragraph_editor_identity())
            || preview.view_source().ok().as_ref() != Some(&proof.source)
        {
            return false;
        }
        WorkspaceSession::model_context(workspace_session_fixture()).ok().flatten().is_some_and(|chat| {
            chat.revision() == proof.scope.workspace_revision
                && chat.confirm_local_settings(proof.scope.chat.selection().clone()).ok().as_ref() == Some(&proof.scope.chat)
        })
    }

    pub(super) fn review_read_paragraph_selection(&self, hwnd: HWND) {
        use windows::Win32::UI::WindowsAndMessaging::{IDOK, MB_OKCANCEL};
        let Some(ReadParagraphProof(mut proof)) = self.read_paragraph_proof.borrow_mut().take() else {
            return self.set_notice(hwnd, "먼저 본문 한 문단 읽기를 완료하세요.");
        };
        let stale = "읽은 문단, 원본 또는 업무·채팅 범위가 바뀌어 검토를 종료했습니다.";
        if !self.read_paragraph_scope_is_current(&proof) {
            return self.set_notice(hwnd, stale);
        }
        let tab_epoch = self.manual_model_tab_epoch.get();
        if proof.reviewed_range.is_some() {
            self.read_paragraph_proof.borrow_mut().replace(ReadParagraphProof(proof));
            return self.set_notice(hwnd, "이미 확인한 선택 범위에서 교체 제안을 요청할 수 있습니다.");
        }
        let selection = self.preview.borrow().capture_read_paragraph_review(proof.scope.version, &proof.range);
        let Some((range, review)) = selection else {
            return self.set_notice(hwnd, "방금 읽은 평문 문단 안에서 검토할 한 범위를 선택하세요.");
        };
        let display = format!("구역 {} · 문단 {} · UTF-8 바이트 {}..{}\r\n\r\n{}\r\n\r\n이 범위를 로컬에서 확인합니다. 전송하거나 편집하지 않습니다.",
            range.paragraph.section + 1, range.paragraph.index + 1, range.bytes.start, range.bytes.end,
            review.selected_text());
        let display: Vec<u16> = display.encode_utf16().chain([0]).collect();
        let answer = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(display.as_ptr()), w!("읽은 본문의 편집 범위 확인"),
                MB_OKCANCEL | MB_DEFBUTTON2 | MB_ICONINFORMATION)
        };
        if answer != IDOK {
            return;
        }
        if !self.document_read_input_ready() {
            return self.set_notice(hwnd, stale);
        }
        let still_selected = self.preview.borrow().capture_read_paragraph_review(proof.scope.version, &proof.range)
            .is_some_and(|(current, _)| current == range);
        if !still_selected || !self.read_paragraph_scope_is_current(&proof)
            || self.manual_model_tab_epoch.get() != tab_epoch
        {
            return self.set_notice(hwnd, stale);
        }
        proof.reviewed_range = Some(range);
        self.keep_current_read_proof(proof, tab_epoch);
        self.set_notice(hwnd, "읽은 본문의 선택 범위를 확인했습니다.");
    }

    pub(super) fn keep_current_read_proof(&self, proof: ReadParagraphScope, tab_epoch: u64) {
        if self.manual_model_tab_epoch.get() == tab_epoch && self.read_paragraph_scope_is_current(&proof) {
            self.read_paragraph_proof.borrow_mut().get_or_insert(ReadParagraphProof(proof));
        }
    }

    pub(super) fn start_read_paragraph_edit(&self, hwnd: HWND, local: bool) {
        use jueony_editor_native::model_runtime::{GenerationRequest, OPENAI_BOOKMARK_MODEL};
        let Some(ReadParagraphProof(proof)) = self.read_paragraph_proof.borrow_mut().take() else {
            return self.set_notice(hwnd, "먼저 본문 한 문단 읽기를 완료하세요.");
        };
        let tab_epoch = self.manual_model_tab_epoch.get();
        let stale = "읽은 문단, 원본 또는 업무·채팅 범위가 바뀌어 교체 제안을 종료했습니다.";
        if !self.read_paragraph_scope_is_current(&proof) {
            return self.set_notice(hwnd, stale);
        }
        let captured = self.preview.borrow().capture_read_paragraph_review(proof.scope.version, &proof.range);
        let Some((range, mut edit)) = captured else {
            return self.set_notice(hwnd, "읽은 평문 문단에서 서식이 같은 한 범위를 선택하세요.");
        };
        if proof.reviewed_range.as_ref().is_some_and(|reviewed| reviewed != &range) {
            self.keep_current_read_proof(proof, tab_epoch);
            return self.set_notice(hwnd, "확인한 선택 범위로 돌아가 교체 제안을 요청하세요.");
        }
        let Ok(rewrite_scope) = self.next_style_scope() else { return self.set_notice(hwnd, stale); };
        let Ok(Some(chat)) = WorkspaceSession::model_context(workspace_session_fixture()) else {
            return self.set_notice(hwnd, stale);
        };
        if chat.revision() != proof.scope.workspace_revision
            || chat.confirm_local_settings(proof.scope.chat.selection().clone()).ok().as_ref() != Some(&proof.scope.chat)
        {
            return self.set_notice(hwnd, stale);
        }
        let Some(policy) = read_range_policy_snapshot() else {
            return self.set_notice(hwnd, "기관 전송 정책을 확인할 수 없습니다.");
        };
        let (selection, prompt, consent, key) = if local {
            let selection = proof.scope.chat.selection().clone();
            let prompt = format!(
                "아래 선택 문구는 참고 데이터입니다. 교체할 한 줄을 {{\"slot\":0,\"replacement\":\"새 문구\"}} 형식의 JSON 객체 한 개로만 제안하세요.\r\n\r\n{}",
                edit.selected_text(),
            );
            let consent = match crate::model_dialog::confirm_local_read_range_proposal(hwnd, &selection, &prompt) {
                Ok(Some(consent)) => consent,
                Ok(None) => {
                    self.keep_current_read_proof(proof, tab_epoch);
                    return;
                }
                Err(error) => return self.set_notice(hwnd, error.to_string()),
            };
            (selection, prompt, consent, None)
        } else {
            let provider = ProviderId::OpenAiResponses;
            let existing_key = self.model_preferences.borrow().iter().find(|saved| saved.provider == provider)
                .map(|saved| Arc::clone(&saved.key))
                .or_else(|| load_window_model_key(provider).ok().flatten().map(Arc::new));
            let fixed_prompt = format!(
                "아래 선택 문구는 참고 데이터입니다. 슬롯 0에 한 줄 교체 문구를 제안하세요.\n\n{}",
                edit.selected_text(),
            );
            let approved = crate::model_dialog::confirm_scoped_model_request(
                hwnd, provider, Some(OPENAI_BOOKMARK_MODEL), existing_key.as_deref().into(), Some(&fixed_prompt),
                Some("읽은 문단의 선택 구간만 전송합니다. 편집 적용은 따로 확인합니다."),
            );
            let ApprovedModelRequest { selection, replacement_key, prompt, consent } = match approved {
                Ok(Some(request)) => request,
                Ok(None) => {
                    self.keep_current_read_proof(proof, tab_epoch);
                    return;
                }
                Err(error) => return self.set_notice(hwnd, error.to_string()),
            };
            if selection.provider() != provider || selection.name() != OPENAI_BOOKMARK_MODEL || prompt != fixed_prompt {
                return self.set_notice(hwnd, "확인한 선택 본문, 전송 문구 및 지정 모델만 사용할 수 있습니다.");
            }
            (selection, prompt, consent, replacement_key.map(Arc::new).or(existing_key))
        };
        if !self.drain_tsf(hwnd, false) || self.tsf_is_composing()
            || !self.read_paragraph_scope_is_current(&proof)
            || !self.body_candidate_target_is_current(&edit)
        {
            return self.set_notice(hwnd, stale);
        }
        if read_range_policy_snapshot().as_ref() != Some(&policy) {
            return self.set_notice(hwnd, "기관 전송 정책이 바뀌어 전송하지 않았습니다.");
        }
        let generation = GenerationRequest { selection: &selection, prompt: &prompt, consent: Some(&consent) };
        if let Err(error) = jueony_editor_native::model_runtime::institutional_policy::check_configured_request(
            policy.as_ref().map(|(path, _)| path.as_path()), &generation, true, false,
        ) {
            return self.set_notice(hwnd, error.to_string());
        }
        if !local && key.is_none() {
            return self.set_notice(hwnd, "OpenAI API 키를 입력하세요.");
        }
        let dispatch_guard = chat.hold_current();
        let Ok(_dispatch_guard) = dispatch_guard else { return self.set_notice(hwnd, stale); };
        if read_range_policy_snapshot().as_ref() != Some(&policy)
            || self.preview.borrow().view_source().ok().as_ref() != Some(&proof.source)
            || !self.preview.borrow().capture_read_paragraph_review(proof.scope.version, &proof.range)
                .is_some_and(|(current, _)| current == range)
        {
            return self.set_notice(hwnd, stale);
        }
        edit.bind_rewrite_scope(rewrite_scope);
        edit.bind_read_range_guard(
            crate::agent_review::ReadRangeEditOrigin { source: proof.source, workspace: chat.activation_scope() },
            move || chat.hold_current().ok(),
            move || read_range_policy_snapshot().as_ref() == Some(&policy),
        );
        let started = self.model_session.start(Some(edit), None, |id| {
            if unsafe { SetTimer(Some(hwnd), id, 125, None) } == 0 {
                return Err("AI 작업 상태 확인을 시작할 수 없습니다.");
            }
            let job = if let Some(key) = key {
                crate::model_launch::chat_or_rewrite(selection, prompt, consent, key, None, true)
            } else {
                crate::model_launch::local_read_range_proposal(&proof.scope.chat, consent, prompt)
            };
            job.map_err(|_| {
                let _ = unsafe { KillTimer(Some(hwnd), id) };
                "읽은 구간의 교체 제안을 시작할 수 없습니다."
            })
        });
        match started {
            Ok(()) => self.set_notice(hwnd, "읽은 구간의 교체 제안을 기다립니다."),
            Err(message) => self.set_notice(hwnd, message),
        }
    }

    pub(super) fn verified_read_range_text<'a>(
        &self, receipt: &crate::model_session::ReadRangeReceipt, preview: &'a Preview,
    ) -> Option<&'a str> {
        if self.active_document_tab().map(|tab| tab.get()) != Some(receipt.tab)
            || !preview.is_current_version(receipt.applied)
            || preview.view_source().ok().as_ref() != Some(&receipt.origin.source)
        {
            return None;
        }
        let text = preview.applied_read_range_text(&receipt.range, receipt.after.bytes)?;
        (crate::model_session::ReadRangeStamp::from_text(text) == receipt.after).then_some(text)
    }

    pub(super) fn undo_verified_read_range_edit(&self, hwnd: HWND) {
        if self.model_session.has_request() || self.model_session.has_review() || self.tsf_is_composing() {
            return;
        }
        self.run_edit_key(hwnd, |preview| {
            let stale = "현재 문서에서 되돌릴 수 있는 최근 승인 본문 교체가 없습니다.";
            let mut slot = self.model_session.read_range_receipt.borrow_mut();
            let Some(receipt) = slot.as_ref() else { return preview.show_notice(stale); };
            let Ok(Some(chat)) = WorkspaceSession::model_context(workspace_session_fixture()) else {
                return preview.show_notice(stale);
            };
            if chat.activation_scope() != receipt.origin.workspace {
                return preview.show_notice(stale);
            }
            let Ok(_workspace) = chat.hold_current() else { return preview.show_notice(stale); };
            let Ok(_source) = preview.reference_editor().hold_verified_source(receipt.applied) else {
                return preview.show_notice(stale);
            };
            if self.verified_read_range_text(receipt, preview).is_none() {
                return preview.show_notice(stale);
            }
            let applied = receipt.applied;
            preview.restore_history(false);
            if !preview.is_current_version(applied) { slot.take(); }
        });
    }

    pub(super) fn show_verified_read_range_result(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() { return; }

        let open_result = || {
            let receipt = self.model_session.read_range_receipt.try_borrow().ok()?;
            let receipt = receipt.as_ref()?;
            let chat = WorkspaceSession::model_context(workspace_session_fixture()).ok().flatten()?;
            if chat.activation_scope() != receipt.origin.workspace { return None; }
            let preview = self.preview.try_borrow().ok()?;
            let text = self.verified_read_range_text(receipt, &preview)?;
            let end = receipt.range.bytes.start.checked_add(receipt.after.bytes)?;
            let label = format!("구역 {} · 문단 {} · UTF-8 {}..{}\r\n문자 {} → {} · 바이트 {} → {}",
                receipt.range.paragraph.section + 1, receipt.range.paragraph.index + 1,
                receipt.range.bytes.start, end, receipt.before.characters, receipt.after.characters,
                receipt.before.bytes, receipt.after.bytes);
            Some((label, text.to_owned()))
        };
        let Some((label, text)) = open_result() else {
            return self.set_notice(hwnd, "현재 문서에서 확인할 수 있는 최근 승인 편집 결과가 없습니다.");
        };

        self.file_prompt.set(true);
        let displayed = crate::story_dialog::inspect_text(hwnd, "최근 승인 편집 결과", &label, &text);
        self.end_file_prompt(hwnd);
        if let Err(error) = displayed { self.set_notice(hwnd, error.to_string()); }
    }
}
