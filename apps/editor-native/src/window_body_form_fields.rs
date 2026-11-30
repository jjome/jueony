use super::*;

use crate::macro_dialog::{BodyFormInput, read_body_form_values};
use jueony_editor_native::{
    business_form::{BodyFormFields, BodyFormSuggestionInput, BodyFormSuggestions, BusinessFormTemplate},
    model_runtime::{GenerationRequest, institutional_policy::check_configured_request},
};
use std::collections::BTreeMap;

type CopyResult = std::result::Result<Option<PathBuf>, Box<dyn std::error::Error>>;

#[derive(Clone, PartialEq, Eq)]
struct FormContext {
    tab_epoch: u64,
    tab: Option<crate::document_tabs::DocumentTabId>,
    document: DocumentVersion,
    workspace: Option<FormWorkspace>,
}

#[derive(Clone, PartialEq, Eq)]
struct FormWorkspace {
    directory: PathBuf,
    active: Option<u64>,
    revision: u64,
}

struct FormSuggestionScope {
    document: FormContext,
    workspace: Option<(PathBuf, Option<crate::model_job::BodyDraftGeneration>)>,
    policy: Option<(PathBuf, [u8; 32])>,
}

pub(super) struct PendingFormSuggestions {
    id: usize,
    scope: FormSuggestionScope,
    source: PathBuf,
    form: BodyFormFields,
    input: BodyFormSuggestionInput,
}

impl WindowState {
    pub(super) fn fill_body_form_fields(&self, hwnd: HWND) {
        let result = (|| -> CopyResult {
            let context = self.form_context()?;
            let Some(source) = file_dialog::open_document(hwnd).map_err(|error| error.to_string())? else { return Ok(None) };
            self.check_form_context(&context)?;
            let form = BusinessFormTemplate::open(source.clone()).map_err(file_error_message)?.discover_body_fields()?;
            let mut previous = None;
            loop {
                let Some(action) = read_body_form_values(hwnd, &form, previous.as_deref())? else { return Ok(None) };
                self.check_form_context(&context)?;
                match action {
                    BodyFormInput::Review(values) => return self.review_and_save_form(hwnd, &source, form, &values, &context,
                        || self.check_form_context(&context)),
                    BodyFormInput::Suggest(input) => {
                        let Some((id, scope)) = self.request_form_suggestions(hwnd, &context, &form, &input)? else {
                            previous = Some(form.suggestion_value_lines(&input));
                            continue;
                        };
                        self.pending_form_suggestions.replace(Some(PendingFormSuggestions { id, scope, source, form, input }));
                        self.set_notice(hwnd, "빈 서술형 항목 제안을 기다립니다. Ctrl+Shift+M으로 취소할 수 있습니다.");
                        return Ok(None);
                    }
                }
            }
        })();
        self.show_form_copy_result(hwnd, result);
    }

    /// Starts the same reviewed local suggestion for a form that another flow already opened.
    /// Returns whether a request is now pending; the answer continues in the ordinary form review.
    pub(super) fn start_body_form_suggestions(
        &self, hwnd: HWND, source: PathBuf, form: BodyFormFields, input: BodyFormSuggestionInput,
    ) -> std::result::Result<bool, Box<dyn std::error::Error>> {
        let context = self.form_context()?;
        let Some((id, scope)) = self.request_form_suggestions(hwnd, &context, &form, &input)? else { return Ok(false) };
        self.pending_form_suggestions.replace(Some(PendingFormSuggestions { id, scope, source, form, input }));
        self.set_notice(hwnd, "빈 서술형 항목 제안을 기다립니다. Ctrl+Shift+M으로 취소할 수 있습니다.");
        Ok(true)
    }

    fn request_form_suggestions(
        &self, hwnd: HWND, context: &FormContext, form: &BodyFormFields, input: &BodyFormSuggestionInput,
    ) -> std::result::Result<Option<(usize, FormSuggestionScope)>, Box<dyn std::error::Error>> {
        if self.model_session.has_request() || self.model_session.has_review() {
            return Err("이미 진행 중인 AI 요청이 있습니다.".into());
        }
        let scope = FormSuggestionScope {
            document: context.clone(),
            workspace: self.model_workspace_environment().ok_or("업무 상태를 확인할 수 없습니다.")?,
            policy: read_range_policy_snapshot().ok_or("기관 전송 정책을 확인할 수 없습니다.")?,
        };
        let check = || {
            self.check_form_suggestion_scope(&scope)?;
            form.verify_source()?;
            Ok::<_, Box<dyn std::error::Error>>(())
        };
        check()?;
        let Some(memo) = crate::story_dialog::edit_single_line(hwnd, "서술형 작성 메모",
            "빈 서술형 항목에 참고할 내용을 한 줄 800자 이내로 직접 입력하세요.", "")? else { return Ok(None) };
        let prompt = input.prompt(&memo)?;
        check()?;
        let Some(selection) = crate::model_dialog::choose_local_model(hwnd, None)? else { return Ok(None) };
        check()?;
        let Some(consent) = crate::model_dialog::confirm_local_form_suggestions(hwnd, &selection, &prompt)? else { return Ok(None) };
        let request = GenerationRequest { selection: &selection, prompt: &prompt, consent: Some(&consent) };
        check_configured_request(scope.policy.as_ref().map(|(path, _)| path.as_path()), &request, false, false).map_err(|error| error.to_string())?;
        check()?;
        let names = input.names().to_vec();
        let mut id = 0;
        self.model_session.start(None, None, |timer| {
            id = timer;
            if unsafe { SetTimer(Some(hwnd), timer, 125, None) } == 0 {
                return Err("양식 제안 상태 확인을 시작할 수 없습니다.");
            }
            ModelJob::spawn_local_form_suggestions(names, selection, prompt, consent).map_err(|_| {
                let _ = unsafe { KillTimer(Some(hwnd), timer) };
                "로컬 양식 제안을 시작할 수 없습니다."
            })
        })?;
        Ok(Some((id, scope)))
    }

    pub(super) fn finish_body_form_suggestions(
        &self, hwnd: HWND, id: usize, pending: PendingFormSuggestions, suggestions: BodyFormSuggestions,
    ) {
        if pending.id != id { return; }
        let result = (|| -> CopyResult {
            let PendingFormSuggestions { scope, source, form, input, .. } = pending;
            self.check_form_suggestion_scope(&scope)?;
            let values = input.merge(suggestions)?;
            self.review_and_save_form(hwnd, &source, form, &values, &scope.document,
                || self.check_form_suggestion_scope(&scope))
        })();
        self.show_form_copy_result(hwnd, result);
    }

    fn form_context(&self) -> std::result::Result<FormContext, Box<dyn std::error::Error>> {
        let workspace = WorkspaceSession::existing(workspace_session_fixture())?.map(|session| {
            let store = session.store();
            FormWorkspace {
                directory: store.directory().to_owned(),
                active: store.state().active_workspace().map(|id| id.get()),
                revision: store.state().revision(),
            }
        });
        Ok(FormContext { tab_epoch: self.manual_model_tab_epoch.get(), tab: self.active_document_tab(),
            document: self.preview.borrow().document_version(), workspace })
    }

    fn check_form_context(&self, context: &FormContext) -> std::result::Result<(), Box<dyn std::error::Error>> {
        let current = self.form_context()?;
        if current.workspace != context.workspace {
            return Err("검토 중 업무가 바뀌었습니다. 양식을 다시 선택하세요.".into());
        }
        if &current != context {
            return Err("검토 중 문서 탭이 바뀌었습니다. 양식을 다시 선택하세요.".into());
        }
        Ok(())
    }

    fn check_form_suggestion_scope(&self, scope: &FormSuggestionScope) -> std::result::Result<(), Box<dyn std::error::Error>> {
        self.check_form_context(&scope.document)?;
        if self.model_workspace_environment().as_ref() != Some(&scope.workspace)
            || read_range_policy_snapshot().as_ref() != Some(&scope.policy)
        {
            return Err("업무 또는 전송 정책이 바뀌어 양식 제안을 중단했습니다.".into());
        }
        Ok(())
    }

    fn review_and_save_form(
        &self, hwnd: HWND, source: &Path, form: BodyFormFields, values: &BTreeMap<String, String>,
        context: &FormContext, check_context: impl Fn() -> std::result::Result<(), Box<dyn std::error::Error>>,
    ) -> CopyResult {
        let format = form.format();
        let review = form.preview(values)?;
        let (before, after) = review.text();
        if !crate::model_dialog::confirm_body_form_copy(hwnd, source, before, after)? { return Ok(None); }
        check_context()?;
        let Some(target) = file_dialog::save_new_document(hwnd, format).map_err(|error| error.to_string())?
            else { return Ok(None) };
        check_context()?;
        let _workspace_guard = context.workspace.as_ref().map(|workspace| {
            WorkspaceStore::open(&workspace.directory).and_then(|mut store| {
                store.guard_workspace_activation_snapshot(workspace.active, workspace.revision)
            })
        }).transpose().map_err(|_| "업무 상태를 고정할 수 없어 양식 사본을 저장하지 않았습니다.")?;
        let saved = review.approve().save_new_file(target).map_err(file_error_message)?;
        Ok(Some(saved.path))
    }

    fn show_form_copy_result(&self, hwnd: HWND, result: CopyResult) {
        match result {
            Ok(Some(path)) => {
                if self.create_document_tab(hwnd, Some(path)) {
                    self.record_recent_document(hwnd);
                    self.set_notice(hwnd, "기관 양식 사본을 저장했습니다.");
                } else {
                    self.set_notice(hwnd, "기관 양식 사본을 저장했습니다. 새 탭에서 열지 못했습니다.");
                }
            }
            Ok(None) => {}
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
    }
}
