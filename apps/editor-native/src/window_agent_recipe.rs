use super::*;
use jueony_editor_native::{
    agent_context::AgentInstruction,
    agent_recipe::RecipeCatalog,
    model_runtime::{GenerationRequest, institutional_policy::{POLICY_PATH_VARIABLE, check_configured_request}},
};

/// G087: an approved request for the agent to choose one saved recipe of the active workspace.
pub(super) struct PendingAgentRecipe {
    directory: PathBuf,
    location: ProfileDirectory,
    workspace: WorkspaceId,
    workspace_revision: u64,
    tab_epoch: u64,
    catalog: RecipeCatalog,
}

const CHANGED: &str = "AI 요청을 승인한 뒤 업무, 반복 치환 정의 또는 문서 탭이 바뀌었습니다. 문서는 바뀌지 않았습니다.";
const NOT_RUN: &str = "AI가 고른 반복 명령을 실행하지 않았습니다. 문서는 바뀌지 않았습니다.";

impl WindowState {
    pub(super) fn run_agent_recipe_command(&self, hwnd: HWND) {
        self.start_agent_recipe_in(hwnd, ProfileDirectory::for_current_user(ProfileArea::Workspaces));
    }

    /// Asks for the task, shows the exact request (the instruction and this workspace's saved
    /// definitions, no document text) for approval, and sends it as one model request.
    pub(super) fn start_agent_recipe_in(&self, hwnd: HWND, profile: std::result::Result<ProfileDirectory, ProfileError>) {
        if self.agent_loop_busy() || self.model_session.has_request() || self.model_session.has_review()
            || self.manual_model.borrow().is_some() || self.agent_recipe.borrow().is_some()
        {
            return self.set_notice(hwnd, "진행 중인 AI 요청을 마치거나 Ctrl+Shift+M으로 취소한 뒤 다시 실행하세요.");
        }
        if !self.begin_file_prompt(hwnd) {
            return;
        }
        let result = (|| -> std::result::Result<(), Box<dyn std::error::Error>> {
            let MacroLibraryObservation { directory, workspace, revision, workspace_name, location, definitions, .. } =
                WorkspaceSession::observe_macro_library(&profile?)?;
            let catalog = RecipeCatalog::new(workspace, &definitions)?;
            let tab_epoch = self.manual_model_tab_epoch.get();
            let label = format!(
                "‘{workspace_name}’ 업무에 저장된 반복 치환 정의 {}개 중 하나를 AI가 고르고 변수 값을 정합니다. \
                 실행 전에 바꿀 문구와 개수를 검토합니다. 할 일을 적으세요.",
                catalog.recipes().len(),
            );
            let Some(text) = crate::story_dialog::edit_single_line(hwnd, "AI로 업무 반복 명령 고르기", &label, "")?
                else { return Ok(()) };
            let instruction = AgentInstruction::new(&text).map_err(|_| "할 일을 2,000자 안에서 입력하세요.")?;
            let prompt = catalog.request(&instruction);
            let provider = self.last_provider.get();
            let (model, key) = self.model_preferences.borrow().iter().find(|entry| entry.provider == provider)
                .map_or((None, None), |entry| (Some(entry.model.clone()),
                    Some(Arc::clone(&entry.key)).filter(|key| !key.is_account_access())));
            let key = match key { Some(key) => Some(key), None => load_window_model_key(provider)?.map(Arc::new) };
            let Some(approved) = confirm_model_request(hwnd, provider, model.as_deref(), key.as_deref().into(), Some(&prompt))? else {
                return Ok(());
            };
            if approved.prompt != prompt {
                return Err("승인한 반복 명령 요청만 전송할 수 있습니다.".into());
            }
            current_macro_workspace(&mut WorkspaceSession::store_at(&directory)?, workspace, revision)?;
            if self.manual_model_tab_epoch.get() != tab_epoch {
                return Err(CHANGED.into());
            }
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
                super::window_manual_macro_model::spawn_manual_macro_job(approved.selection, prompt, approved.consent, key)
                    .map_err(|_| {
                        let _ = unsafe { KillTimer(Some(hwnd), id) };
                        "AI 요청 작업을 시작할 수 없습니다."
                    })
            })?;
            self.agent_recipe.replace(Some(PendingAgentRecipe {
                directory, location, workspace, workspace_revision: revision, tab_epoch, catalog,
            }));
            self.set_notice(hwnd, "AI가 반복 명령을 고르기를 기다립니다. Ctrl+Shift+M으로 취소할 수 있습니다.");
            Ok(())
        })();
        if let Err(error) = result {
            self.set_notice(hwnd, error.to_string());
        }
        self.end_file_prompt(hwnd);
    }

    /// Reads the agent's choice. Only a definition the request offered, still saved unchanged in
    /// the same workspace, with exactly its variables, reaches the macro library's recipe review.
    /// A refusal or a foreign command is shown as a refusal and changes nothing (G018).
    pub(super) fn finish_agent_recipe(&self, hwnd: HWND, pending: PendingAgentRecipe, text: &str) {
        let result = (|| -> std::result::Result<Option<String>, Box<dyn std::error::Error>> {
            use windows::Win32::UI::WindowsAndMessaging::{IDOK, MB_DEFBUTTON2, MB_OKCANCEL};
            let PendingAgentRecipe { directory, location, workspace, workspace_revision, tab_epoch, catalog } = pending;
            let mut workspaces = WorkspaceSession::store_at(&directory)?;
            current_macro_workspace(&mut workspaces, workspace, workspace_revision)?;
            if self.manual_model_tab_epoch.get() != tab_epoch {
                return Err(CHANGED.into());
            }
            let proposal = match catalog.accept(text) {
                Ok(proposal) => proposal,
                Err(end) => return Ok(Some(end.describe())),
            };
            let store = WorkspaceSession::macro_store(&location)?;
            if !proposal.is_current(&store.list(workspace)?) {
                return Err(CHANGED.into());
            }
            let body: Vec<u16> = format!(
                "AI가 고른 업무 반복 명령입니다.\n\n{}\n\n이 값으로 바꿀 문구와 개수를 검토할까요?", proposal.describe(),
            ).encode_utf16().chain([0]).collect();
            if unsafe { MessageBoxW(Some(hwnd), PCWSTR(body.as_ptr()), w!("AI 반복 명령 확인"), MB_OKCANCEL | MB_DEFBUTTON2) } != IDOK {
                return Ok(Some(NOT_RUN.into()));
            }
            current_macro_workspace(&mut workspaces, workspace, workspace_revision)?;
            if self.manual_model_tab_epoch.get() != tab_epoch {
                return Err(CHANGED.into());
            }
            let name = proposal.name().to_owned();
            let (recipe, needle_template, replacement_template, variables) = proposal.into_parts();
            // The review below replaces this notice when it reports its own refusal.
            self.set_notice(hwnd, NOT_RUN);
            let applied = self.apply_reviewed_macro(hwnd, MacroDialogInput { recipe, needle_template, replacement_template, variables });
            Ok(applied.then(|| format!("AI가 고른 ‘{name}’ 반복 명령을 검토·승인한 대로 실행했습니다.")))
        })();
        match result {
            Ok(Some(notice)) => self.set_notice(hwnd, notice),
            Ok(None) => {}
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
    }
}
