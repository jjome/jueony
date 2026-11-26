use super::*;
use crate::document_tabs::DocumentTabId;
use jueony_editor_native::BodyObjectAddress;
use windows::Win32::UI::WindowsAndMessaging::IDYES;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct CapturedInlinePng {
    tab: Option<DocumentTabId>,
    version: DocumentVersion,
    pub(super) page: u32,
    owner: BodyObjectAddress,
}

impl WindowState {
    pub(super) fn capture_inline_png(&self, hwnd: HWND) {
        self.inline_png.set(None);
        let source = self.preview.borrow().capture_inline_png_copy();
        let Ok((version, page, owner)) = source else {
            return self.set_notice(hwnd, "표시된 쪽의 지원되는 인라인 PNG 한 개를 선택하세요.");
        };
        self.inline_png.set(Some(CapturedInlinePng { tab: self.active_document_tab(), version, page, owner }));
        self.set_notice(hwnd, "PNG를 복사했습니다. 같은 문서의 다른 본문 문단에서 앱 전용 붙여넣기를 사용하세요.");
    }

    pub(super) fn paste_inline_png(&self, hwnd: HWND) {
        let Some(source) = self.inline_png.get() else {
            return self.set_notice(hwnd, "먼저 본문 PNG를 앱 전용으로 복사하세요.");
        };
        if self.active_document_tab() != source.tab {
            return self.set_notice(hwnd, "PNG를 복사한 문서 탭에서만 붙여넣을 수 있습니다.");
        }
        let destination = self.preview.borrow().inline_png_copy_destination(source.version, source.owner);
        let Ok(at) = destination else {
            return self.set_notice(hwnd, "복사한 문서에서 다른 일반 본문 문단에 선택 없이 캐럿을 놓으세요. 문서가 바뀌었다면 다시 복사하세요.");
        };
        let accepted = unsafe {
            MessageBoxW(Some(hwnd), w!("현재 본문 위치에 같은 바이트와 크기의 PNG를 붙여넣을까요?"),
                w!("본문 PNG 붙여넣기"), MB_YESNO | MB_DEFBUTTON2)
        } == IDYES;
        if !accepted { return; }
        if self.active_document_tab() != source.tab || self.inline_png.get() != Some(source) {
            return self.set_notice(hwnd, "확인한 PNG 또는 문서 탭이 바뀌었습니다.");
        }
        let result = self.preview.borrow_mut().apply_inline_png_copy(source.version, source.page, source.owner, at);
        if result.is_err() {
            return self.set_notice(hwnd, "위치가 바뀌었거나 원본과 대상 쪽을 보존할 수 없어 붙여넣지 않았습니다.");
        }
        self.inline_png.set(None);
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
    }
}

impl WindowState {
    pub(super) fn capture_png_body_page(&self, hwnd: HWND) {
        self.png_body_page.set(None);
        self.png_capture_scope.set(None);
        let captured = self.preview.borrow().capture_png_body_page();
        let Ok((version, page, owner)) = captured else {
            return self.set_notice(hwnd, "지원되는 본문 한 문단과 PNG 하나가 있는 중간 쪽에서 그림을 선택하세요.");
        };
        let tab = self.active_document_tab();
        self.png_body_page.set(Some(CapturedInlinePng { tab, version, page, owner }));
        self.png_capture_scope.set(png_workspace().ok().map(|workspace| PngTabScope { document: version.document, workspace }));
        self.set_notice(hwnd, "본문 문단과 PNG를 복사했습니다. 같은 문서 마지막 문단 끝에서 새 쪽으로 붙이세요.");
    }

    pub(super) fn append_png_body_page(&self, hwnd: HWND) {
        let Some(source) = self.png_body_page.get() else {
            return self.set_notice(hwnd, "먼저 텍스트와 PNG가 있는 본문 쪽을 복사하세요.");
        };
        if self.active_document_tab() != source.tab {
            return self.append_parked_png_body_page(hwnd, source);
        }
        let reviewed = self.preview.borrow().review_png_body_page_append(source.version, source.page, source.owner);
        let Ok(approval) = reviewed else {
            return self.set_notice(hwnd, "복사한 문서의 마지막 일반 문단 끝에 캐럿을 놓으세요. 수정했다면 다시 복사하세요.");
        };
        let prompt = format!("{}쪽의 다음 본문과 PNG 하나를 문서 끝에 새 쪽으로 붙일까요?\n\n{}", source.page + 1, approval.text());
        let prompt: Vec<_> = prompt.encode_utf16().chain([0]).collect();
        if unsafe { MessageBoxW(Some(hwnd), PCWSTR(prompt.as_ptr()), w!("본문과 PNG를 새 쪽으로 붙이기"),
            MB_YESNO | MB_DEFBUTTON2) } != IDYES {
            return;
        }
        if self.active_document_tab() != source.tab || self.png_body_page.get() != Some(source) {
            return self.set_notice(hwnd, "확인한 원본 쪽 또는 문서 탭이 바뀌었습니다.");
        }
        let result = self.preview.borrow_mut().apply_png_body_page_append(approval);
        if result.is_err() {
            return self.set_notice(hwnd, "문서나 캐럿이 바뀌었거나 새 쪽을 검증할 수 없어 붙이지 않았습니다.");
        }
        self.png_body_page.set(None);
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct PngTabScope {
    pub(super) document: jueony_editor_native::DocumentId,
    pub(super) workspace: Option<WorkspaceId>,
}

fn png_workspace() -> std::result::Result<Option<WorkspaceId>, DocumentError> {
    WorkspaceSession::existing(workspace_session_fixture())
        .map(|session| session.and_then(|session| session.active_workspace_id()))
        .map_err(|_| DocumentError::Unsupported)
}

impl WindowState {
    pub(super) fn stamp_open_tab_scopes(&self) {
        let Some(tab) = self.active_document_tab() else { return };
        let mut scopes = self.png_tab_scope.borrow_mut();
        scopes.remove(&tab);
        self.reference_tab_scope.borrow_mut().remove(&tab);
        let preview = self.preview.borrow();
        if let (Ok(session), Some((version, _))) = (
            WorkspaceSession::existing(workspace_session_fixture()), preview.page_with_version(),
        ) {
            let workspace = session.as_ref().and_then(WorkspaceSession::active_workspace_id);
            scopes.insert(tab, PngTabScope { document: version.document, workspace });
            if let (Some(session), Some(workspace), Some(_)) = (session, workspace, preview.file_path()) {
                self.reference_tab_scope.borrow_mut().insert(tab, super::ReferenceTabScope {
                    profile: session.store().directory().to_owned(), workspace,
                    document: version.document, editor: preview.reference_editor().review_identity(),
                });
            }
        }
    }

    fn png_transfer_scope(
        &self, source: CapturedInlinePng, target: DocumentTabId,
    ) -> std::result::Result<Option<WorkspaceId>, DocumentError> {
        let workspace = png_workspace()?;
        let source_tab = source.tab.ok_or(DocumentError::InvalidRange)?;
        let destination = self.preview.borrow().page_with_version()
            .map(|(version, _)| version).ok_or(DocumentError::StaleVersion)?;
        let scopes = self.png_tab_scope.borrow();
        let original_scope = PngTabScope { document: source.version.document, workspace };
        if self.png_capture_scope.get() != Some(original_scope)
            || scopes.get(&source_tab) != Some(&original_scope)
            || scopes.get(&target) != Some(&PngTabScope { document: destination.document, workspace })
        {
            return Err(DocumentError::StaleVersion);
        }
        Ok(workspace)
    }

    fn append_parked_png_body_page(&self, hwnd: HWND, source: CapturedInlinePng) {
        let (Some(source_tab), Some(target_tab)) = (source.tab, self.active_document_tab()) else { return; };
        let review = (|| {
            let scope = self.png_transfer_scope(source, target_tab)?;
            let tabs = self.tabs.borrow();
            let session = &tabs.as_ref().ok_or(DocumentError::StaleVersion)?.session;
            let origin = session.parked_preview(source_tab).ok_or(DocumentError::StaleVersion)?;
            let label = |id| session.entries().iter().find(|entry| entry.id == id)
                .map(|entry| entry.label.as_str()).ok_or(DocumentError::StaleVersion);
            let reviewed = self.preview.borrow().review_parked_png_page(origin, source.version, source.page, source.owner)?;
            Ok::<_, DocumentError>((scope, label(source_tab)?.to_owned(), label(target_tab)?.to_owned(), reviewed))
        })();
        let Ok((scope, origin, target_label, (target, approval))) = review else {
            return self.set_notice(hwnd, "같은 업무의 호환 문서 두 개를 열고 대상의 마지막 일반 문단 끝에 캐럿을 놓으세요.");
        };
        let prompt = format!("원본 탭: {origin}\n대상 탭: {target_label}\n\n본문과 PNG를 대상 문서 끝에 새 쪽으로 붙일까요?");
        let prompt: Vec<_> = prompt.encode_utf16().chain([0]).collect();
        if unsafe { MessageBoxW(Some(hwnd), PCWSTR(prompt.as_ptr()), w!("다른 문서 끝에 본문과 PNG 붙이기"),
            MB_YESNO | MB_DEFBUTTON2) } != IDYES {
            return;
        }
        if self.active_document_tab() != Some(target_tab) || self.png_body_page.get() != Some(source)
            || self.png_transfer_scope(source, target_tab) != Ok(scope)
        {
            return self.set_notice(hwnd, "확인한 업무·탭·문서가 바뀌었습니다.");
        }
        let result = (|| {
            let tabs = self.tabs.borrow();
            let origin = tabs.as_ref().and_then(|tabs| tabs.session.parked_preview(source_tab))
                .ok_or(DocumentError::StaleVersion)?;
            self.preview.borrow_mut().apply_parked_png_page(origin, source.version, target, approval)
        })();
        if result.is_err() {
            return self.set_notice(hwnd, "확인한 원본 또는 대상이 바뀌었거나 새 쪽을 검증할 수 없습니다.");
        }
        self.png_body_page.set(None);
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
    }
}
