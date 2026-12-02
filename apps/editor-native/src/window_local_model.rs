use super::*;

impl WindowState {
    pub(super) fn local_connection_scope(&self, hwnd: HWND) -> Option<LocalConnectionScope> {
        let owner = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const Self;
        if !std::ptr::eq(self, owner) { return None; }
        self.formatting_workspace().ok().map(|workspace| {
            (self.active_document_tab(), self.manual_model_tab_epoch.get(), workspace)
        })
    }

    pub(super) fn start_local_connection_check(&self, hwnd: HWND) {
        let Some(initial) = self.local_connection_scope(hwnd) else {
            return self.set_notice(hwnd, "연결을 확인할 창과 업무 상태를 확인할 수 없습니다.");
        };
        let selection = match crate::model_dialog::choose_local_model(hwnd, None) {
            Ok(Some(selection)) => selection,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let unchanged = || !self.tsf_is_composing() && self.local_connection_scope(hwnd).as_ref() == Some(&initial);
        let stale = "연결을 확인하던 창이나 업무가 바뀌어 전송하지 않았습니다.";
        if !unchanged() {
            return self.set_notice(hwnd, stale);
        }
        let ApprovedModelRequest { selection, prompt, consent, .. } = match crate::model_dialog::confirm_local_connection_check(hwnd, &selection) {
            Ok(Some(approved)) => approved,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if !unchanged() {
            return self.set_notice(hwnd, stale);
        }
        let mut failure = None;
        let started = self.model_session.start(None, None, |id| {
            if unsafe { SetTimer(Some(hwnd), id, 125, None) } == 0 {
                return Err("로컬 모델 연결 상태 확인을 시작할 수 없습니다.");
            }
            crate::model_launch::local_connection_check(initial, selection, prompt, consent).map_err(|error| {
                let _ = unsafe { KillTimer(Some(hwnd), id) };
                failure = Some(error.to_string());
                "로컬 모델 연결 확인을 시작할 수 없습니다."
            })
        });
        match started {
            Ok(()) => self.set_notice(hwnd, "로컬 모델 연결을 확인하는 중입니다. Ctrl+Shift+M으로 취소할 수 있습니다."),
            Err(message) => self.set_notice(hwnd, failure.unwrap_or_else(|| message.to_owned())),
        }
    }

    pub(super) fn start_local_model_request(&self, hwnd: HWND) {
        use jueony_editor_native::model_runtime::ChatModelApproval;

        let chat = match WorkspaceSession::model_context(workspace_session_fixture()) {
            Ok(Some(chat)) => chat,
            Ok(None) => return self.set_notice(hwnd, "로컬 AI를 요청할 업무와 채팅을 선택하세요."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let tab = self.active_document_tab();
        let tab_epoch = self.manual_model_tab_epoch.get();
        let version = self.preview.borrow().document_version();
        let tab_is_current = || self.active_document_tab() == tab && self.manual_model_tab_epoch.get() == tab_epoch
            && self.preview.borrow().is_current_version(version);
        let selection = match crate::model_dialog::choose_local_model(hwnd, None) {
            Ok(Some(selection)) => selection,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let choice = unsafe {
            MessageBoxW(Some(hwnd), w!("이 요청에 참고 자료 발췌를 추가할까요?"),
                w!("로컬 AI 참고 자료"), MB_YESNOCANCEL | MB_DEFBUTTON2 | MB_ICONINFORMATION)
        };
        let source = if choice == IDYES {
            match self.select_active_tab_reference(hwnd, tab, version, ModelCommand::LocalPrompt, None) {
                Ok(Some(source)) => Some(source),
                Ok(None) => return,
                Err(error) => return self.set_notice(hwnd, error.to_string()),
            }
        } else if choice == IDNO {
            None
        } else {
            return;
        };
        let approved = match crate::model_dialog::confirm_scoped_model_request(
            hwnd, selection.provider(), Some(selection.name()), crate::model_dialog::RequestCredential::Missing, None,
            source.as_ref().map(|_| "다음 창에서 선택한 발췌의 본문과 주소를 추가로 확인합니다."),
        ) {
            Ok(Some(approved)) if approved.selection == selection => approved,
            Ok(Some(_)) => return self.set_notice(hwnd, "확인한 모델 또는 포트가 바뀌었습니다."),
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let mut response_source = None;
        let references = if let Some((mut store, source)) = source {
            if !tab_is_current() {
                return self.set_notice(hwnd, "확인한 탭 또는 문서가 바뀌어 참고 자료 검토를 열지 않았습니다.");
            }
            if let Err(error) = chat.confirm_local_settings(selection.clone()) {
                return self.set_notice(hwnd, error.to_string());
            }
            match self.approve_reference_request(hwnd, &mut store, &source, &selection) {
                Ok(Some(data)) => {
                    response_source = Some(crate::reference_approval::ResponseSource::new(&store, source, &data));
                    Some(data)
                }
                Ok(None) => return self.set_notice(hwnd, "참고 자료 전송을 취소했습니다."),
                Err(error) => return self.set_notice(hwnd, error.to_string()),
            }
        } else {
            None
        };
        if !tab_is_current() {
            return self.set_notice(hwnd, "확인한 탭 또는 문서가 바뀌어 전송하지 않았습니다.");
        }
        let settings = match chat.confirm_local_settings(selection) {
            Ok(settings) => settings,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let approval = ChatModelApproval::from_user_approval(&settings);
        let prompt = approved.prompt;
        let has_references = references.is_some();
        let recording = chat.recording(&prompt);
        let recording = if has_references { recording.require_current_revision() } else { recording };
        let mut failure = None;
        let started = self.model_session.start_with_source(None, Some(recording), response_source, |id| {
            if unsafe { SetTimer(Some(hwnd), id, 125, None) } == 0 {
                return Err("AI 작업 상태 확인을 시작할 수 없습니다.");
            }
            crate::model_launch::local_text(&settings, approval, prompt, references).map_err(|error| {
                let _ = unsafe { KillTimer(Some(hwnd), id) };
                failure = Some(error.to_string());
                "로컬 AI 요청 작업을 시작할 수 없습니다."
            })
        });
        match started {
            Ok(()) => self.set_notice(hwnd, "로컬 AI 응답을 기다립니다. Ctrl+Shift+M으로 취소할 수 있습니다."),
            Err(message) => self.set_notice(hwnd, failure.unwrap_or_else(|| message.to_owned())),
        }
    }
}
