use std::error::Error;
use std::path::Path;
use std::sync::Arc;

use jueony_editor_native::{DocumentFormat, DocumentSourceLocation, DocumentVersion};
use jueony_editor_native::view_preferences::DocumentContentFingerprint;
use jueony_editor_native::workspaces::{OpenedLinkedOriginal, WorkspaceStore};
use windows::Win32::Foundation::HWND;

use super::{Preview, SelectedReference, WindowState};
use crate::document_tabs::DocumentTabId;
use crate::reference_approval::{
    OpenPairCitation, ResponseSource, SelectedWorkspaceCitation, WorkspaceCitationOrigin, read_reference_source,
};
use crate::workspace_session::WorkspaceSession;

type NavigationResult<T> = Result<T, Box<dyn Error>>;

struct ResponseOrigin<'a> {
    proof: &'a ResponseSource,
    tab: DocumentTabId,
    epoch: u64,
    version: DocumentVersion,
    editor: Arc<()>,
}

#[cfg(all(test, feature = "model-loopback-tests"))]
thread_local! {
    pub(super) static BEFORE_RESPONSE_TAB_EXPOSURE: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        const { std::cell::RefCell::new(None) };
}

impl WindowState {
    pub(super) fn navigate_response_source(&self, hwnd: HWND, proof: &ResponseSource) -> NavigationResult<()> {
        if !proof.can_navigate() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return Err("현재 원문 위치로 이동할 수 없습니다.".into());
        }
        let origin = {
            let preview = self.preview.borrow();
            ResponseOrigin { proof, tab: self.active_document_tab().ok_or("현재 문서 탭을 찾을 수 없습니다.")?,
                epoch: self.manual_model_tab_epoch.get(), version: preview.document_version(),
                editor: preview.reference_editor().review_identity() }
        };
        let text = self.read_response_source(proof, 0)?;
        let mut store = WorkspaceSession::store_at(&proof.profile)?;
        let (tab, version, location) = match proof.source.as_ref() {
            SelectedReference::Native(source) | SelectedReference::ClosedWithOpenTab { source, .. }
            | SelectedReference::OpenPair { selection: OpenPairCitation::Disk(source), .. } => {
                return self.navigate_saved_response_source(hwnd, store, source, &text, &origin);
            }
            SelectedReference::OpenTab(source) => source.navigation_target(),
            SelectedReference::OpenPair { pair, selection: OpenPairCitation::Live(citation), .. } => {
                pair.navigation_target(citation)?
            }
            _ => return Err("지원되는 HWP 또는 HWPX 자료를 선택하세요.".into()),
        };
        let tab = DocumentTabId::new(tab).ok_or("승인한 원본 탭을 찾을 수 없습니다.")?;
        let workspace = proof.workspace.ok_or("승인한 업무가 없습니다.")?;
        {
            let active = self.preview.borrow();
            let tabs = self.tabs.borrow();
            let session = &tabs.as_ref().ok_or("열린 문서 탭이 없습니다.")?.session;
            let preview = if tab == session.active() { &*active } else {
                session.parked_preview(tab).ok_or("승인한 원본 탭이 닫혔습니다.")?
            };
            if !self.reference_tab_is_owned(tab, preview, &store, workspace) {
                return Err("다른 업무의 원본 탭으로 이동할 수 없습니다.".into());
            }
        }
        self.expose_response_tab(&origin, &mut store, Some(tab), || self.focus_response_tab(hwnd, tab, version, location, &text))
    }

    fn navigate_saved_response_source(
        &self, hwnd: HWND, mut store: WorkspaceStore, source: &SelectedWorkspaceCitation, text: &str,
        origin: &ResponseOrigin<'_>,
    ) -> NavigationResult<()> {
        // Keep the named source held through matching an existing tab or publishing its verified bytes.
        let (bytes, _hold) = read_reference_source(&mut store, source)?;
        let path = match &source.origin {
            WorkspaceCitationOrigin::Folder(folder, relative) => store.state().linked_folder(source.workspace, *folder)
                .ok_or("승인한 폴더 연결이 바뀌었습니다.")?.directory().join(relative.as_path()),
            WorkspaceCitationOrigin::File(id) => store.state().workspace(source.workspace)
                .and_then(|workspace| workspace.linked_reference_files().iter().find(|file| file.id() == *id))
                .ok_or("승인한 파일 연결이 바뀌었습니다.")?.path().to_owned(),
        }.canonicalize()?;
        let location = source.citation.location();
        if let Some((tab, version)) = self.saved_response_tab(&store, source, &path)? {
            return self.expose_response_tab(origin, &mut store, Some(tab), || self.focus_response_tab(hwnd, tab, version, location, text));
        }
        let format = match path.extension().and_then(|ext| ext.to_str()).map(str::to_ascii_lowercase).as_deref() {
            Some("hwp") if bytes.starts_with(b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1") => DocumentFormat::Hwp,
            Some("hwpx") if bytes.starts_with(b"PK\x03\x04") => DocumentFormat::Hwpx,
            _ => return Err("승인한 HWP 또는 HWPX 원본을 확인할 수 없습니다.".into()),
        };
        let file_name = path.file_name().and_then(|name| name.to_str()).ok_or("원본 파일 이름을 확인할 수 없습니다.")?.to_owned();
        let (preview, point) = Preview::new_linked_original(OpenedLinkedOriginal {
            profile: source.profile.clone(), workspace: source.workspace, identity: source.source_identity,
            canonical_path: path, file_name, bytes, format, location,
        }).map_err(|_| "승인한 원본의 문단 또는 셀을 표시할 수 없습니다.")?;
        self.expose_response_tab(origin, &mut store, None, || {
            if !self.publish_document_tab(hwnd, preview) {
                return Err("읽기 전용 원본 탭을 열 수 없습니다.".into());
            }
            self.reveal_response_point(hwnd, point);
            Ok(())
        })
    }

    fn expose_response_tab(
        &self, origin: &ResponseOrigin<'_>, store: &mut WorkspaceStore, destination: Option<DocumentTabId>,
        expose: impl FnOnce() -> NavigationResult<()>,
    ) -> NavigationResult<()> {
        #[cfg(all(test, feature = "model-loopback-tests"))]
        if let Some(change) = BEFORE_RESPONSE_TAB_EXPOSURE.take() { change(); }
        let workspace = origin.proof.workspace.ok_or("승인한 업무가 없습니다.")?;
        if store.directory() != origin.proof.profile || self.active_document_tab() != Some(origin.tab)
            || self.manual_model_tab_epoch.get() != origin.epoch {
            return Err("자료를 확인하던 업무 또는 문서 탭이 바뀌었습니다.".into());
        }
        // Pin the same workspace and active-chat revision through both tab publication and focus.
        let _guard = store.guard_workspace_activation(workspace.get(), origin.proof.revision)
            .map_err(|_| "자료를 승인한 업무 또는 채팅을 확인할 수 없어 원문을 열지 않았습니다.")?;
        let switching = destination != Some(origin.tab);
        {
            let mut preview = self.preview.borrow_mut();
            if !preview.is_current_version(origin.version) || !Arc::ptr_eq(&origin.editor, &preview.reference_editor().review_identity()) {
                return Err("자료를 확인하던 문서가 바뀌었습니다.".into());
            }
            if switching { preview.remember_response_return_selection(); }
        }
        let result = expose();
        if switching && self.active_document_tab() == Some(origin.tab) {
            // No tab was parked, or the attempted activation returned to the requesting tab.
            self.preview.borrow_mut().restore_response_return_selection();
        }
        result
    }

    fn saved_response_tab(
        &self, store: &WorkspaceStore, source: &SelectedWorkspaceCitation, path: &Path,
    ) -> NavigationResult<Option<(DocumentTabId, DocumentVersion)>> {
        let tabs = self.tabs.borrow();
        let session = &tabs.as_ref().ok_or("열린 문서 탭이 없습니다.")?.session;
        let active = self.preview.borrow();
        let content = DocumentContentFingerprint::from_sha256(source.source_sha256);
        let mut matched = None;
        for entry in session.entries() {
            let preview = if entry.id == session.active() { &*active } else {
                session.parked_preview(entry.id).ok_or("원본 후보 탭이 닫혔습니다.")?
            };
            if let Some(original) = preview.linked_original_source() {
                if original.canonical_path != path || original.identity != source.source_identity { continue; }
                if original.profile != source.profile || original.workspace != source.workspace || original.content != content {
                    return Err("열려 있는 원본 탭의 업무 또는 파일 버전이 다릅니다.".into());
                }
            } else if let Some(opened) = preview.file_path() {
                let same_path = opened == path || opened.file_name().zip(path.file_name())
                    .is_some_and(|(left, right)| left.eq_ignore_ascii_case(right))
                    && opened.canonicalize().is_ok_and(|canonical| canonical == path);
                if !same_path {
                    continue;
                }
                if !self.reference_tab_is_owned(entry.id, preview, store, source.workspace) || preview.has_unsaved_changes() {
                    return Err("원본 탭의 업무가 다르거나 저장 전 편집이 있습니다.".into());
                }
                let (bound, fingerprint) = preview.view_source().map_err(|_| "원본 탭의 파일이 바뀌었습니다.")?;
                if bound != path || fingerprint != content {
                    return Err("원본 탭과 승인한 파일 버전이 다릅니다.".into());
                }
            } else { continue; }
            if matched.replace((entry.id, preview.document_version())).is_some() {
                return Err("같은 원본이 여러 탭에 열려 있습니다.".into());
            }
        }
        Ok(matched)
    }

    fn focus_response_tab(
        &self, hwnd: HWND, tab: DocumentTabId, version: DocumentVersion, location: DocumentSourceLocation, text: &str,
    ) -> NavigationResult<()> {
        let previous = self.active_document_tab().ok_or("현재 문서 탭을 찾을 수 없습니다.")?;
        self.activate_document_tab(hwnd, tab)?;
        let point = (|| -> NavigationResult<_> {
            let mut preview = self.preview.borrow_mut();
            if !preview.is_current_version(version) || preview.reference_editor().source_text(version, location).ok() != Some(text) {
                return Err("승인한 원본의 문단 또는 셀이 바뀌었습니다.".into());
            }
            Ok(preview.focus_reference_location(location).map_err(|_| "승인한 원본의 문단 또는 셀을 표시할 수 없습니다.")?)
        })();
        match point {
            Ok(point) => { self.reveal_response_point(hwnd, point); Ok(()) }
            Err(error) => { self.activate_document_tab(hwnd, previous)?; Err(error) }
        }
    }

    fn reveal_response_point(&self, hwnd: HWND, point: (f32, f32)) {
        if let Some((width, height)) = self.document_viewport(hwnd) {
            let mut view = self.view.get();
            view.reveal_page_point(point.0, point.1, width, height, self.preview.borrow().sheet());
            self.view.set(view);
        }
        self.refresh_file_view(hwnd);
        self.tsf_update(hwnd);
    }
}
