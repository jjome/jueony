use super::*;

impl WindowState {
    /// Read the selected location locally using the same identity checks as the selection window.
    pub(super) fn read_response_source(&self, proof: &crate::reference_approval::ResponseSource, index: usize)
        -> std::result::Result<String, Box<dyn std::error::Error>>
    {
        use crate::reference_approval::{OpenPairCitation, SelectedWorkspaceCitation, WorkspaceCitationOrigin, read_reference_source};
        // Each WithReference selection currently approves exactly one typed hit, including paired-tab searches.
        if index != 0 || proof.labels.len() != 1 { return Err("이 요청에서 승인한 자료 위치를 선택하세요.".into()); }
        let mut store = crate::workspace_session::WorkspaceSession::store_at(&proof.profile)?;
        let check = |store: &mut WorkspaceStore| -> std::result::Result<(), Box<dyn std::error::Error>> {
            store.refresh()?;
            if store.directory() != proof.profile.as_path() || proof.workspace.is_none()
                || store.state().active_workspace() != proof.workspace || store.state().revision() != proof.revision {
                return Err("자료를 승인한 업무 또는 채팅이 바뀌어 원문을 열지 않았습니다.".into());
            }
            Ok(())
        };
        check(&mut store)?;
        let native = |store: &mut WorkspaceStore, source: &SelectedWorkspaceCitation| -> std::result::Result<String, Box<dyn std::error::Error>> {
            let (bytes, _hold) = read_reference_source(store, source)?;
            Ok(crate::reference_selection_dialog::original_text(&bytes, source.citation.location())?)
        };
        let text = match proof.source.as_ref() {
            SelectedReference::Native(source) => native(&mut store, source)?,
            SelectedReference::ClosedWithOpenTab { source, opened } => {
                let WorkspaceCitationOrigin::Folder(folder, path) = &source.origin else { return Err("연결 위치가 바뀌었습니다.".into()) };
                self.verify_open_reference_set(&mut store, opened, source.workspace, *folder, std::slice::from_ref(path))?;
                native(&mut store, source)?
            }
            SelectedReference::OpenTab(selected) => {
                let (id, _, _) = selected.navigation_target();
                let tab = crate::document_tabs::DocumentTabId::new(id).ok_or("자료를 열었던 탭을 찾을 수 없습니다.")?;
                let mut read = |preview: &Preview| -> std::result::Result<String, Box<dyn std::error::Error>> {
                    if !proof.workspace.is_some_and(|ws| self.reference_tab_is_owned(tab, preview, &store, ws)) {
                        return Err("자료를 열었던 업무 또는 문서 탭이 바뀌었습니다.".into());
                    }
                    Ok(selected.original(&mut store, (id, preview.reference_editor(), preview.document_version()))?)
                };
                if self.active_document_tab() == Some(tab) {
                    read(&self.preview.borrow())?
                } else {
                    let tabs = self.tabs.borrow();
                    let parked = tabs.as_ref().and_then(|tabs| tabs.session.parked_preview(tab))
                        .ok_or("자료를 열었던 문서 탭이 닫혔습니다.")?;
                    read(parked)?
                }
            }
            SelectedReference::OpenPair { pair, selection, companion } => {
                let _disk = companion.as_ref().map(|disk| self.verify_open_pair_disk(&mut store, disk)).transpose()?;
                match selection {
                    OpenPairCitation::Live(citation) => self.with_dirty_reference_pair(pair,
                        |active, parked| pair.original(&mut store, citation, active, parked))?,
                    OpenPairCitation::Disk(source) => {
                        let _holds = self.with_dirty_reference_pair(pair, |active, parked| pair.verify(&mut store, active, parked))?;
                        native(&mut store, source)?
                    }
                }
            }
            SelectedReference::Temporary { references, citation, .. } => {
                references.read_original_location(&mut store, citation)?.to_owned()
            }
            SelectedReference::Pdf { references, citation } => references.read_original_pdf_page(&mut store, citation)?.to_owned(),
            SelectedReference::Excel { reference, citation } => reference.read_original_cell(&mut store, citation)?.to_owned(),
            SelectedReference::Word { reference, citation } => reference.read_original_paragraph(&mut store, citation)?.to_owned(),
        };
        check(&mut store)?;
        Ok(text)
    }

    pub(super) fn reference_tab_is_owned(
        &self, tab: crate::document_tabs::DocumentTabId, preview: &Preview,
        store: &WorkspaceStore, workspace: jueony_editor_native::workspaces::WorkspaceId,
    ) -> bool {
        store.state().active_workspace() == Some(workspace)
            && self.reference_tab_scope.borrow().get(&tab).is_some_and(|scope| {
                scope.profile.as_path() == store.directory() && scope.workspace == workspace
                    && scope.document == preview.document_version().document
                    && Arc::ptr_eq(&scope.editor, &preview.reference_editor().review_identity())
            })
    }

    pub(super) fn discard_stale_reference_registration(&self, store: Option<&WorkspaceStore>) {
        let mut pending = self.reference_search_return.borrow_mut();
        if pending.as_ref().is_some_and(|resume|
            !store.is_some_and(|store| resume.source.registration_is_current(store)))
        {
            pending.take();
        }
    }

    pub(super) fn resume_reference_search(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.model_session.has_request() || self.model_session.has_review()
            || self.tsf_is_composing() || !self.drain_tsf(hwnd, true)
        {
            return;
        }
        let Some(resume) = self.reference_search_return.take() else {
            return self.set_notice(hwnd, "복귀할 참고 검색이 없습니다.");
        };
        if self.active_document_tab() != Some(resume.source_tab)
            || !self.preview.borrow().is_current_version(resume.source_version)
        {
            return self.set_notice(hwnd, "참고 원본 탭에서만 검색으로 돌아갈 수 있습니다.");
        }
        let verify = || -> std::io::Result<()> {
            let mut store = crate::workspace_session::WorkspaceSession::store_at(&resume.profile).map_err(std::io::Error::other)?;
            resume.source.open(&mut store).map(drop)
        };
        if let Err(error) = verify() {
            return self.set_notice(hwnd, error.to_string());
        }
        let request_is_current = self.tabs.borrow().as_ref()
            .and_then(|tabs| tabs.session.parked_preview(resume.request_tab))
            .is_some_and(|preview| preview.is_current_version(resume.request_version));
        if !request_is_current || self.activate_document_tab(hwnd, resume.request_tab).is_err()
            || !self.preview.borrow().is_current_version(resume.request_version)
        {
            return self.set_notice(hwnd, "검색의 요청 탭 또는 문서가 바뀌었습니다.");
        }
        if let Err(error) = verify() {
            return self.set_notice(hwnd, error.to_string());
        }
        self.run_model_command(hwnd, resume.command, resume.provider);
    }

    pub(super) fn select_active_tab_reference(
        &self, hwnd: HWND, tab: Option<crate::document_tabs::DocumentTabId>, version: DocumentVersion,
        command: ModelCommand, provider: Option<ProviderId>,
    ) -> std::result::Result<Option<crate::reference_source::ReferenceSource>, Box<dyn std::error::Error>> {
        let capture = |store: &mut WorkspaceStore, workspace, revision, folder, relative: &_| {
            let Some(active_tab) = self.active_document_tab() else { return Ok(None) };
            let preview = self.preview.borrow();
            if Some(active_tab) != tab || !preview.is_current_version(version) {
                return Err(std::io::Error::other("참고 자료 선택 중 탭 또는 문서가 바뀌었습니다."));
            }
            if !self.reference_tab_is_owned(active_tab, &preview, store, workspace) {
                return Ok(None);
            }
            let Some(path) = preview.file_path() else { return Ok(None) };
            jueony_editor_native::reference_open_snapshot::OpenReferenceSnapshot::capture(
                store, workspace, revision, folder, relative, active_tab.get(),
                preview.reference_editor(), version, path,
            )
        };
        let verify = |store: &mut WorkspaceStore, snapshot: &_, workspace, folder, closed: &[_]| {
            self.verify_open_reference_set(store, snapshot, workspace, folder, closed)
        };
        let dirty = self.preview.borrow().dirty_version() == Some(version);
        let capture_pair = |store: &mut WorkspaceStore, workspace, revision, folder, paths: &[_]| {
            if !dirty { return Ok(None); }
            let tabs = self.tabs.borrow();
            let Some(tabs) = tabs.as_ref() else { return Ok(None) };
            let session = &tabs.session;
            let mut dirty_parked = session.entries().iter().filter_map(|entry| {
                let parked = session.parked_preview(entry.id)?;
                Some((entry.id, parked, parked.dirty_version()?, parked.file_path()?))
            });
            let Some((parked_tab, parked, parked_version, parked_path)) = dirty_parked.next() else { return Ok(None) };
            if dirty_parked.next().is_some() { return Ok(None); }
            let mut opened = None;
            for (position, path) in paths.iter().enumerate() {
                if let Some(snapshot) = capture(store, workspace, revision, folder, path)? {
                    if opened.replace((position, snapshot)).is_some() {
                        return Err(std::io::Error::other("활성 참고 문서가 중복 선택됐습니다."));
                    }
                }
            }
            let Some((active_position, opened)) = opened else { return Ok(None) };
            if !self.reference_tab_is_owned(parked_tab, parked, store, workspace) {
                return Err(std::io::Error::other("비활성 참고 탭의 업무 또는 문서가 바뀌었습니다."));
            }
            let mut parked_source = None;
            let mut disk_position = None;
            for (position, path) in paths.iter().enumerate().filter(|(position, _)| *position != active_position) {
                let captured = jueony_editor_native::reference_open_snapshot::OpenReferenceSnapshot::capture(
                    store, workspace, revision, folder, path, parked_tab.get(),
                    parked.reference_editor(), parked_version, parked_path,
                )?;
                if let Some(snapshot) = captured {
                    if parked_source.replace((position, snapshot)).is_some() {
                        return Err(std::io::Error::other("비활성 참고 문서가 중복 선택됐습니다."));
                    }
                } else {
                    disk_position = Some(position);
                }
            }
            let Some((parked_position, parked)) = parked_source else { return Ok(None) };
            Ok(Some((OpenReferencePair::new(opened, parked, active_position < parked_position)?, disk_position)))
        };
        let verify_pair = |store: &mut WorkspaceStore, pair: &OpenReferencePair| {
            self.with_dirty_reference_pair(pair, |active, parked| pair.verify(store, active, parked))
        };
        let verify_disk = |store: &mut WorkspaceStore, disk: &crate::reference_approval::OpenPairDisk| {
            self.verify_open_pair_disk(store, disk)
        };
        let open_original = |snapshot, source, profile| {
            let request_tab = tab.ok_or_else(|| "참고 검색의 요청 탭을 찾을 수 없습니다.".to_owned())?;
            if self.active_document_tab() != tab || !self.preview.borrow().is_current_version(version) {
                return Err("참고 자료 선택 중 탭 또는 문서가 바뀌었습니다.".to_owned());
            }
            let (preview, point) = Preview::new_linked_original(snapshot)
                .map_err(|_| "원본 문서의 선택 위치를 확인할 수 없습니다.".to_owned())?;
            let source_version = preview.document_version();
            self.reference_search_return.take();
            if !self.publish_document_tab(hwnd, preview) {
                return Err("원본 문서의 읽기 전용 탭을 열 수 없습니다.".to_owned());
            }
            let source_is_current = || {
                let preview = self.preview.borrow();
                preview.is_current_version(source_version) && preview.content_read_only()
            };
            let wrong_source = || "참고 원본 탭을 확인할 수 없습니다.".to_owned();
            let source_tab = self.active_document_tab()
                .filter(|current| *current != request_tab && source_is_current())
                .ok_or_else(wrong_source)?;
            if let Some((width, height)) = self.document_viewport(hwnd) {
                let mut view = self.view.get();
                view.reveal_page_point(point.0, point.1, width, height, self.preview.borrow().sheet());
                self.view.set(view);
                self.refresh_file_view(hwnd);
            }
            if self.active_document_tab() != Some(source_tab) || !source_is_current() {
                return Err(wrong_source());
            }
            self.reference_search_return.replace(Some(ReferenceSearchReturn {
                source_tab, source_version,
                request_tab, request_version: version, profile, source, command, provider,
            }));
            self.set_notice(hwnd, "참고 원본 탐색 후 AI 메뉴에서 원래 요청 탭의 참고 검색을 다시 시작할 수 있습니다.");
            Ok(())
        };
        let access = crate::reference_selection_dialog::OpenTabAccess {
            open_original: &open_original,
            capture: &capture,
            verify_set: dirty.then_some(&verify),
            capture_pair: &capture_pair,
            verify_pair: &verify_pair,
            verify_disk: &verify_disk,
        };
        open_reference_source_with_tab(hwnd, Some(&access))
    }

    pub(super) fn with_dirty_reference_pair<T>(
        &self, pair: &OpenReferencePair,
        action: impl FnOnce(OpenReferenceView<'_>, OpenReferenceView<'_>) -> std::io::Result<T>,
    ) -> std::io::Result<T> {
        let changed = || std::io::Error::other("선택한 열린 참고 탭이 닫혔거나 문서가 바뀌었습니다.");
        let (active_tab, parked_tab) = pair.tabs();
        if self.active_document_tab().map(|tab| tab.get()) != Some(active_tab) { return Err(changed()); }
        let active = self.preview.borrow();
        let tabs = self.tabs.borrow();
        let session = &tabs.as_ref().ok_or_else(changed)?.session;
        let parked_id = crate::document_tabs::DocumentTabId::new(parked_tab).ok_or_else(changed)?;
        let parked = session.parked_preview(parked_id).ok_or_else(changed)?;
        if session.entries().iter().any(|entry| entry.id != parked_id
            && session.parked_preview(entry.id).is_some_and(|other| {
                other.file_path().is_some() && other.dirty_version().is_some()
            }))
        {
            return Err(changed());
        }
        action(
            (active_tab, active.reference_editor(), active.dirty_version().ok_or_else(changed)?),
            (parked_tab, parked.reference_editor(), parked.dirty_version().ok_or_else(changed)?),
        )
    }

    pub(super) fn verify_open_pair_disk(
        &self, store: &mut WorkspaceStore, disk: &crate::reference_approval::OpenPairDisk,
    ) -> std::io::Result<jueony_editor_native::workspaces::LinkedDocumentHold> {
        let hold = disk.verify(store)?;
        let root = store.state().linked_folder(disk.workspace, disk.folder)
            .ok_or_else(|| std::io::Error::other("저장 참고 문서의 연결이 바뀌었습니다."))?;
        let canonical = root.directory().join(disk.path.as_path()).canonicalize()?;
        let tabs = self.tabs.borrow();
        let session = &tabs.as_ref().ok_or_else(|| std::io::Error::other("참고 자료 탭 세션이 닫혔습니다."))?.session;
        if session.entries().iter().filter_map(|entry| session.parked_preview(entry.id))
            .filter_map(Preview::file_path).any(|path| path == canonical.as_path()
                || path.file_name().zip(canonical.file_name())
                    .is_some_and(|(opened, selected)| opened.eq_ignore_ascii_case(selected))
                    && path.canonicalize().is_ok_and(|opened| opened == canonical))
        {
            return Err(std::io::Error::other("세 번째 참고 자료는 닫힌 파일이어야 합니다."));
        }
        Ok(hold)
    }

    pub(super) fn verify_open_reference_set(
        &self, store: &mut WorkspaceStore,
        opened: &jueony_editor_native::reference_open_snapshot::OpenReferenceSnapshot,
        workspace: jueony_editor_native::workspaces::WorkspaceId,
        folder: jueony_editor_native::workspaces::FolderId,
        closed: &[jueony_editor_native::workspaces::FolderRelativePath],
    ) -> std::io::Result<()> {
        let changed = || std::io::Error::other("열린 문서나 참고 자료 선택이 바뀌었습니다.");
        let tab = self.active_document_tab().ok_or_else(changed)?;
        let preview = self.preview.borrow();
        let version = preview.dirty_version().ok_or_else(changed)?;
        let _hold = opened.verify(store, tab.get(), preview.reference_editor(), version)?;
        let root = store.state().linked_folder(workspace, folder).ok_or_else(changed)?;
        let tabs = self.tabs.borrow();
        let session = &tabs.as_ref().ok_or_else(changed)?.session;
        let mut clean_selected = false;
        for entry in session.entries() {
            let Some(parked) = session.parked_preview(entry.id) else { continue };
            let Some(path) = parked.file_path() else { continue };
            // Another dirty file must not silently contribute its saved bytes
            // through a second path to the same file.
            let must_close = || std::io::Error::other("참고 파일을 연 다른 탭을 닫거나 저장한 뒤 다시 시도하세요.");
            if parked.dirty_version().is_some() {
                return Err(must_close());
            }
            let matches_path = |selected: &jueony_editor_native::workspaces::FolderRelativePath| {
                if !path.file_name().zip(selected.as_path().file_name())
                    .is_some_and(|(parked, selected)| parked.eq_ignore_ascii_case(selected))
                {
                    return false;
                }
                let requested = root.directory().join(selected.as_path());
                path == requested.as_path() || path.canonicalize().ok()
                    .zip(requested.canonicalize().ok()).is_some_and(|(left, right)| left == right)
            };
            if matches_path(opened.relative_path()) {
                return Err(must_close());
            }
            let Some(selected) = closed.iter().find(|candidate| matches_path(candidate)) else { continue };
            if clean_selected || !self.reference_tab_is_owned(entry.id, parked, store, workspace) {
                return Err(must_close());
            }
            let (bytes, identity, _hold) = store.read_linked_original_held(workspace, folder, selected)
                .map_err(std::io::Error::other)?;
            let canonical = root.directory().join(selected.as_path()).canonicalize()?;
            let fingerprint = jueony_editor_native::view_preferences::DocumentContentFingerprint::of(&bytes);
            if identity == opened.original_identity()
                || parked.view_source().map_err(|_| changed())? != (canonical, fingerprint)
            {
                return Err(changed());
            }
            clean_selected = true;
        }
        // The clean parked tab remains a disk source. No editor text or
        // cursor state from that tab is used to construct its citation.
        Ok(())
    }

    pub(super) fn approve_reference_request(
        &self, hwnd: HWND, store: &mut WorkspaceStore, source: &SelectedReference, model: &ModelSelection,
    ) -> std::result::Result<Option<ModelReferenceData>, Box<dyn std::error::Error>> {
        if let SelectedReference::OpenPair { pair, selection, companion } = source {
            use crate::reference_approval::{OpenPairCitation, review_native};
            if !matches!(model.provider(), ProviderId::OpenAiResponses | ProviderId::OpenAiCompatibleLoopback(_)) {
                return Err("열린 문서 인용을 지원하는 모델을 선택하세요.".into());
            }
            let verify = |store: &mut WorkspaceStore| {
                let pair_holds = self.with_dirty_reference_pair(pair, |active, parked| pair.verify(store, active, parked))?;
                let disk_hold = companion.as_ref().map(|disk| self.verify_open_pair_disk(store, disk)).transpose()?;
                Ok::<_, std::io::Error>((pair_holds, disk_hold))
            };
            drop(verify(store)?);
            return match selection {
                OpenPairCitation::Live(citation) => {
                    let review = pair.review(model, citation)?;
                    let Some(approved) = confirm_reference_transfer(hwnd, review)? else { return Ok(None) };
                    let _disk_hold = companion.as_ref().map(|disk| self.verify_open_pair_disk(store, disk)).transpose()?;
                    Ok(Some(self.with_dirty_reference_pair(pair, |active, parked| {
                        pair.consume_approval(citation, approved, store, active, parked, model)
                            .map(ModelReferenceData::from_approved)
                    })?))
                }
                OpenPairCitation::Disk(source) => {
                    let approved = review_native(store, source, model, |review| confirm_reference_transfer(hwnd, review))?;
                    if approved.is_some() { let _holds = verify(store)?; }
                    Ok(approved)
                }
            };
        }
        if let SelectedReference::ClosedWithOpenTab { source, opened } = source {
            use crate::reference_approval::{WorkspaceCitationOrigin, check_reference_source, review_native};
            let WorkspaceCitationOrigin::Folder(folder, path) = &source.origin else {
                return Err("저장 문서의 연결 위치를 확인할 수 없습니다.".into());
            };
            self.verify_open_reference_set(store, opened, source.workspace, *folder, std::slice::from_ref(path))?;
            let approved = review_native(store, source, model, |review| confirm_reference_transfer(hwnd, review))?;
            if approved.is_some() {
                let _hold = check_reference_source(store, source)?;
                self.verify_open_reference_set(store, opened, source.workspace, *folder, std::slice::from_ref(path))?;
            }
            return Ok(approved);
        }
        let SelectedReference::OpenTab(selected) = source else { return approve_reference_request(hwnd, store, source, model) };
        if !matches!(model.provider(), ProviderId::OpenAiResponses | ProviderId::OpenAiCompatibleLoopback(_)) {
            return Err("열린 문서 인용을 지원하는 모델을 선택하세요.".into());
        }
        let review = selected.review(model)?;
        let Some(approved) = confirm_reference_transfer(hwnd, review)? else { return Ok(None) };
        let tab = self.active_document_tab().ok_or("참고 자료를 선택한 탭이 닫혔습니다.")?;
        let preview = self.preview.borrow();
        let data = selected.consume_approval(
            approved, store, tab.get(), preview.reference_editor(), preview.document_version(), model,
        )?;
        Ok(Some(ModelReferenceData::from_approved(data)))
    }
}
