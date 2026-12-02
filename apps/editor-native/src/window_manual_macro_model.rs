use super::*;
use crate::preview::ManualTargetKind;
use jueony_editor_native::macro_store::MacroDefinition;
use jueony_editor_native::{
    macro_replay::manual_model::{ApprovedManualTransmission},
    model_runtime::{GenerationRequest, institutional_policy::{POLICY_PATH_VARIABLE, check_configured_request}},
};

pub(super) struct PendingManualModel {
    directory: PathBuf,
    workspace: WorkspaceId,
    workspace_revision: u64,
    tab_epoch: u64,
    store: MacroStore,
    kind: ManualTargetKind,
    request: ApprovedManualTransmission,
    save_as: Option<String>,
}

const CHANGED: &str = "승인한 업무, 기록, 탭 또는 문서 대상이 바뀌었습니다.";

impl WindowState {
    pub(super) fn start_manual_macro_model(
        &self, hwnd: HWND, directory: PathBuf, workspace: WorkspaceId, revision: u64,
        store: MacroStore, definition: &MacroDefinition, save: bool, remap: bool,
    ) {
        let result = (|| -> std::result::Result<(), Box<dyn std::error::Error>> {
            if self.model_session.has_request() || self.model_session.has_review() {
                return Err("이미 진행 중인 AI 요청이 있습니다.".into());
            }
            let tab = self.active_document_tab().map_or(0, |tab| tab.get());
            let tab_epoch = self.manual_model_tab_epoch.get();
            let (kind, mut prepared) = if remap {
                let kind = ManualTargetKind::SectionColumnsRemap;
                let (prepared, (recorded, selected), settings) = {
                    let preview = self.preview.borrow();
                    let context = preview.manual_model_context(workspace, tab, kind)
                        .ok_or("다른 구역의 일반 본문에 캐럿을 놓으세요.")?;
                    let prepared = preview.prepare_manual_model(&store, definition.name(), context)
                        .map_err(|_| "현재 다른 구역에 적용할 수 있는 고정 단 기록을 선택하세요.")?;
                    let (sections, settings) = preview.manual_columns_remap_confirmation(&prepared).map_err(|_| CHANGED)?;
                    (prepared, sections, settings)
                };
                if !crate::model_dialog::confirm_fixed_columns_remap(hwnd, recorded, selected, settings)? {
                    return Ok(());
                }
                (kind, prepared)
            } else {
                let preview = self.preview.borrow();
                [ManualTargetKind::Body, ManualTargetKind::Alignment, ManualTargetKind::Table, ManualTargetKind::InlinePng, ManualTargetKind::Rectangle, ManualTargetKind::SectionPaper, ManualTargetKind::SectionBackground, ManualTargetKind::MasterPosition, ManualTargetKind::SectionTabs, ManualTargetKind::SectionLineNumbers, ManualTargetKind::SectionColumns, ManualTargetKind::MasterLine].into_iter().find_map(|kind| {
                    let context = preview.manual_model_context(workspace, tab, kind)?;
                    preview.prepare_manual_model(&store, definition.name(), context).ok().map(|request| (kind, request))
                }).ok_or("현재 대상에서 실행할 수 있는 본문·정렬·표 편집·인라인 PNG 크기·사각형 한 축·구역 용지·단색 배경·바탕쪽 위치·구역 기본 탭 또는 줄 번호 기록을 선택하세요.")?
            };
            let save_as = if save {
                if !prepared.can_save_recording() {
                    return Err("별도 저장은 지원되는 표 편집·인라인 PNG 크기·사각형 한 축·구역 용지·단색 배경·바탕쪽 위치·구역 기본 탭·줄 번호 기록에서만 사용할 수 있습니다.".into());
                }
                let Some(name) = crate::story_dialog::edit_single_line(hwnd, "AI 재생 기록 저장 대상",
                    "같은 업무의 정의 이름 또는 새 이름을 입력하세요.", "")? else { return Ok(()) };
                current_macro_workspace(&mut crate::workspace_session::WorkspaceSession::store_at(&directory)?, workspace, revision)?;
                if self.manual_model_tab_epoch.get() != tab_epoch { return Err(CHANGED.into()); }
                if store.load_recording(workspace, &name)?.is_some() {
                    return Err("같은 이름에 이미 업무 기록이 있습니다.".into());
                }
                if !store.list(workspace)?.iter().any(|target| target.name() == name) {
                    let body: Vec<_> = format!("‘{name}’ 빈 업무 정의를 먼저 만들까요?\n이후 재생을 취소해도 정의는 남습니다.")
                        .encode_utf16().chain([0]).collect();
                    if unsafe { MessageBoxW(Some(hwnd), PCWSTR(body.as_ptr()), w!("새 업무 정의 확인"),
                        MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION) } != IDYES {
                        return Ok(());
                    }
                    current_macro_workspace(&mut crate::workspace_session::WorkspaceSession::store_at(&directory)?, workspace, revision)?;
                    if self.manual_model_tab_epoch.get() != tab_epoch { return Err(CHANGED.into()); }
                    store.save(workspace, &name, definition.needle_template(), definition.replacement_template())?;
                }
                prepared = prepared.with_recording_destination(&store, &name).map_err(|_| CHANGED)?;
                Some(name)
            } else {
                None
            };
            let fixed_prompt = prepared.request_preview().map_err(|_| CHANGED)?;
            let provider = self.last_provider.get();
            let (model, key) = self.model_preferences.borrow().iter().find(|entry| entry.provider == provider)
                .map_or((None, None), |entry| (Some(entry.model.clone()),
                    Some(Arc::clone(&entry.key)).filter(|key| !key.is_account_access())));
            let key = match key { Some(key) => Some(key), None => load_window_model_key(provider)?.map(Arc::new) };
            let Some(approved) = confirm_model_request(hwnd, provider, model.as_deref(), key.as_deref().into(), Some(&fixed_prompt))? else {
                return Ok(());
            };
            if self.manual_model_tab_epoch.get() != tab_epoch { return Err(CHANGED.into()); }
            if approved.prompt != fixed_prompt {
                return Err("승인한 고정 기록 계획만 전송할 수 있습니다.".into());
            }
            current_macro_workspace(&mut crate::workspace_session::WorkspaceSession::store_at(&directory)?, workspace, revision)?;
            let tab = self.active_document_tab().map_or(0, |tab| tab.get());
            let request = prepared.approve_transmission();
            let prompt = {
                let preview = self.preview.borrow();
                let current = preview.manual_model_context(workspace, tab, kind).ok_or(CHANGED)?;
                preview.manual_model_wire_plan(&request, &store, &current).map_err(|_| CHANGED)?
            };
            let policy = {
                #[cfg(all(test, feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
                let fixture = window_model_agent_test::institutional_policy_fixture();
                #[cfg(not(all(test, feature = "native-isolated-desktop-tests", feature = "model-loopback-tests")))]
                let fixture: Option<Option<std::ffi::OsString>> = None;
                fixture.unwrap_or_else(|| std::env::var_os(POLICY_PATH_VARIABLE))
            };
            check_configured_request(policy.as_deref().map(Path::new), &GenerationRequest {
                selection: &approved.selection, prompt: &prompt, consent: Some(&approved.consent),
            }, false, false).map_err(|error| error.to_string())?;
            let key = approved.replacement_key.map(Arc::new).or(key).ok_or("모델 API 키를 입력하세요.")?;
            self.model_session.start(None, None, |id| {
                if unsafe { SetTimer(Some(hwnd), id, 125, None) } == 0 {
                    return Err("AI 작업 상태 확인을 시작할 수 없습니다.");
                }
                spawn_manual_macro_job(approved.selection, prompt, approved.consent, key)
                    .map_err(|_| {
                        let _ = unsafe { KillTimer(Some(hwnd), id) };
                        "AI 요청 작업을 시작할 수 없습니다."
                    })
            })?;
            self.manual_model.replace(Some(PendingManualModel {
                directory, workspace, workspace_revision: revision, tab_epoch, store, kind, request, save_as,
            }));
            self.set_notice(hwnd, "AI 응답을 기다립니다. Ctrl+Shift+M으로 취소할 수 있습니다.");
            Ok(())
        })();
        if let Err(error) = result {
            self.set_notice(hwnd, error.to_string());
        }
    }

    pub(super) fn finish_manual_macro_model(&self, hwnd: HWND, pending: PendingManualModel, text: &str) {
        let result = (|| -> std::result::Result<(), Box<dyn std::error::Error>> {
            let PendingManualModel { directory, workspace, workspace_revision, tab_epoch, store, kind, request, save_as } = pending;
            let mut workspaces = crate::workspace_session::WorkspaceSession::store_at(&directory)?;
            current_macro_workspace(&mut workspaces, workspace, workspace_revision)?;
            let current_context = || {
                if self.manual_model_tab_epoch.get() != tab_epoch { return Err(CHANGED); }
                let tab = self.active_document_tab().map_or(0, |tab| tab.get());
                self.preview.borrow().manual_model_context(workspace, tab, kind).ok_or(CHANGED)
            };
            let current = current_context()?;
            let review = self.preview.borrow().accept_manual_model_response(request, text, &store, &current)
                .map_err(|_| "AI 응답이 승인한 계획과 다르거나 문서 대상이 변경됐습니다.")?;
            let (mut before, mut after) = self.preview.borrow().manual_model_review_text(&review).map_err(|_| CHANGED)?;
            if matches!(kind, ManualTargetKind::MasterLine | ManualTargetKind::SectionColumnsRemap) {
                let preview = self.preview.borrow();
                let file = preview.file_path().map_or_else(
                    || "저장되지 않은 문서".into(),
                    |path| path.to_string_lossy(),
                );
                before = format!("{file}\n\n{before}");
            }
            if let Some(name) = &save_as {
                after.push_str(&format!("\n\n업무 기록 저장 이름: {name}"));
            }
            if !crate::model_dialog::confirm_manual_macro_model(hwnd, &before, &after)? {
                return Ok(());
            }
            current_macro_workspace(&mut workspaces, workspace, workspace_revision)?;
            let current = current_context()?;
            // A completed TSF composition can still have a queued edit awaiting reflection in Preview.
            if !self.tsf.try_borrow().is_ok_and(|slot| {
                slot.as_ref().is_none_or(|session| !session.lock_is_active() && session.document_change_ready())
            }) {
                return Err("한글 입력 조합 또는 반영 대기 중이라 기록 적용을 취소했습니다.".into());
            }
            let approved = review.approve();
            self.preview.borrow_mut().apply_manual_model(approved, &store, &current, save_as.as_deref())
                .map_err(|_| "문서 대상이 변경됐거나 편집할 수 없습니다.")?;
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.refresh_file_view(hwnd);
            self.set_notice(hwnd, if save_as.is_some() { "승인한 편집과 업무 기록을 함께 저장했습니다." } else { "승인한 기록을 재생했습니다." });
            Ok(())
        })();
        if let Err(error) = result {
            self.set_notice(hwnd, error.to_string());
        }
    }
}

pub(super) fn spawn_manual_macro_job(
    selection: ModelSelection, prompt: String,
    consent: jueony_editor_native::model_runtime::NetworkConsent, key: Arc<ApiKey>,
) -> std::io::Result<ModelJob> {
    #[cfg(all(test, feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
    if selection.provider() == ProviderId::OpenAiResponses {
        let port = window_model_agent_test::take_openai_loopback_port()
            .ok_or_else(|| std::io::Error::other("missing manual macro localhost transport"))?;
        let provider = jueony_editor_native::model_runtime::OpenAiResponses::loopback(port);
        return ModelJob::spawn_with(provider, selection, prompt, consent, key, None);
    }
    crate::model_launch::chat_or_rewrite(selection, prompt, consent, key, None, false)
}
