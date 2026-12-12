use super::*;

use std::collections::BTreeMap;

use crate::macro_dialog::{BodyFormInput, read_body_form_values};
use jueony_editor_native::DocumentFormat;
use jueony_editor_native::business_template::{
    BusinessTemplate, BusinessTemplateError, BusinessTemplateKind, BusinessTemplateStore, InspectedForm,
    MacroFormImport, TemplateLabel, TemplateReviewSheet, save_synthetic_official_letter,
};

#[path = "business_template_dialog.rs"]
mod dialog;
use dialog::{BusinessTemplateAction, TemplateRow};

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_business_templates_test.rs"]
mod tests;

type TemplateError = Box<dyn std::error::Error>;
type TemplateDocument = (u64, Option<crate::document_tabs::DocumentTabId>, DocumentVersion);

/// Where one catalog action leaves the user.
enum TemplateStep {
    /// Back to the catalog, optionally with a line of status.
    Catalog(Option<String>),
    /// The catalog closes, optionally leaving a notice on the document window.
    Finished(Option<String>),
}

/// The active workspace exactly as the catalog showed it.
struct TemplateScope {
    workspaces: WorkspaceStore,
    workspace: WorkspaceId,
    revision: u64,
    workspace_name: String,
    location: ProfileDirectory,
}

impl TemplateScope {
    fn observe(profile: &ProfileDirectory) -> std::result::Result<Self, TemplateError> {
        let missing = "업무 템플릿을 관리할 업무를 먼저 선택하세요.";
        let directory = match workspace_session_fixture() {
            Some(directory) => directory,
            None => profile.existing()?.ok_or(missing)?,
        };
        let workspaces = WorkspaceSession::store_at(&directory)?;
        let state = workspaces.state();
        let workspace = state.active_workspace().ok_or(missing)?;
        let workspace_name = state.workspace(workspace).ok_or(missing)?.name().to_owned();
        let revision = state.revision();
        Ok(Self {
            workspaces, workspace, revision, workspace_name,
            location: profile.with_area(ProfileArea::BusinessTemplates),
        })
    }

    fn templates(&self) -> std::result::Result<Vec<BusinessTemplate>, TemplateError> {
        Ok(match self.location.existing()? {
            Some(directory) => WorkspaceSession::business_template_store_at(&directory)?.list(self.workspace)?,
            None => Vec::new(),
        })
    }

    fn check_current(&mut self) -> std::result::Result<(), TemplateError> {
        self.workspaces.refresh()?;
        let state = self.workspaces.state();
        if state.active_workspace() == Some(self.workspace) && state.revision() == self.revision {
            Ok(())
        } else {
            Err("작업하는 동안 업무가 바뀌었습니다. 업무 템플릿을 다시 선택하세요.".into())
        }
    }

    /// Runs one file publication while this exact workspace state stays pinned.
    fn guarded<T>(
        &mut self, action: impl FnOnce() -> std::result::Result<T, TemplateError>,
    ) -> std::result::Result<T, TemplateError> {
        self.check_current()?;
        let _workspace = self.workspaces.guard_workspace_activation(self.workspace.get(), self.revision)?;
        action()
    }

    fn publish<T>(
        &mut self, change: impl FnOnce(&BusinessTemplateStore) -> std::result::Result<T, BusinessTemplateError>,
    ) -> std::result::Result<T, TemplateError> {
        let store = WorkspaceSession::business_template_store_at(&self.location.ensure()?)?;
        self.guarded(|| Ok(change(&store)?))
    }
}

fn shown(text: &str) -> String {
    crate::model_dialog::display_single_line(text)
}

fn template_row(template: &BusinessTemplate) -> TemplateRow {
    let agency = if template.agency().is_empty() { "지정 안 함".to_owned() } else { shown(template.agency()) };
    let narrative = template.fields().iter().filter(|field| field.narrative()).count();
    let mut detail = format!(
        "이름: {}\r\n기관: {agency}\r\n문서 종류: {}\r\n양식 파일: {}\r\n입력 항목 {}개 (일반 {} · 서술형 {narrative})\r\n",
        shown(template.name()), template.kind().label(), shown(&template.form_path().to_string_lossy()),
        template.fields().len(), template.fields().len() - narrative,
    );
    for field in template.fields() {
        detail.push_str(&match (field.narrative(), template.defaults().get(field.name())) {
            (true, _) => format!("· {} (서술형)\r\n", field.name()),
            (false, Some(saved)) => format!("· {} = {}\r\n", field.name(), shown(saved)),
            (false, None) => format!("· {}\r\n", field.name()),
        });
    }
    let label = if template.agency().is_empty() {
        format!("{} · {}", shown(template.name()), template.kind().label())
    } else {
        format!("{} · {} · {}", shown(template.name()), template.kind().label(), shown(template.agency()))
    };
    TemplateRow { label, detail, usable: template.open_original().is_ok() }
}

fn read_template_label(
    hwnd: HWND, current: &TemplateLabel,
) -> std::result::Result<Option<TemplateLabel>, TemplateError> {
    let Some(name) = crate::story_dialog::edit_single_line(
        hwnd, "업무 템플릿 이름", "이 업무의 목록에 표시할 이름", &current.name,
    )? else { return Ok(None) };
    let Some(agency) = crate::story_dialog::edit_single_line(
        hwnd, "업무 템플릿 기관", "양식을 받은 기관 이름 (비워 둘 수 있습니다)", &current.agency,
    )? else { return Ok(None) };
    let Some(kind) = crate::story_dialog::edit_single_line(
        hwnd, "업무 템플릿 문서 종류", "공문, 계획, 결과 보고, 기타 중 하나", current.kind.label(),
    )? else { return Ok(None) };
    let kind = BusinessTemplateKind::parse_label(&kind)
        .ok_or("문서 종류는 공문, 계획, 결과 보고, 기타 중 하나로 입력하세요.")?;
    Ok(Some(TemplateLabel { name: name.trim().to_owned(), agency: agency.trim().to_owned(), kind }))
}

fn field_summary(form: &InspectedForm) -> String {
    form.fields().iter().map(|field| {
        if field.narrative() { format!("{} (서술형)", field.name()) } else { field.name().to_owned() }
    }).collect::<Vec<_>>().join(", ")
}

impl WindowState {
    /// 문서마당: the active 업무's name and its templates; `None` without an active 업무.
    pub(super) fn active_business_templates(&self) -> Option<(String, Vec<BusinessTemplate>)> {
        let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).ok()?;
        let scope = TemplateScope::observe(&profile).ok()?;
        let templates = scope.templates().ok()?;
        Some((shown(&scope.workspace_name), templates))
    }

    pub(super) fn open_business_templates(&self, hwnd: HWND) {
        let outcome = self.browse_business_templates(hwnd, ProfileDirectory::for_current_user(ProfileArea::Workspaces));
        match outcome {
            Ok(Some(notice)) => self.set_notice(hwnd, notice),
            Ok(None) => {}
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
    }

    fn browse_business_templates(
        &self, hwnd: HWND, profile: std::result::Result<ProfileDirectory, ProfileError>,
    ) -> std::result::Result<Option<String>, TemplateError> {
        let profile = profile?;
        let mut notice: Option<String> = None;
        loop {
            let mut scope = TemplateScope::observe(&profile)?;
            let templates = scope.templates()?;
            let rows: Vec<_> = templates.iter().map(template_row).collect();
            let document = self.template_document();
            let Some(action) = dialog::show_catalog(hwnd, &shown(&scope.workspace_name), &rows, notice.as_deref())?
                else { return Ok(None) };
            scope.check_current()?;
            self.check_template_document(&document)?;
            match self.run_business_template_action(hwnd, &mut scope, &templates, action) {
                Ok(TemplateStep::Finished(message)) => return Ok(message),
                Ok(TemplateStep::Catalog(message)) => notice = message,
                Err(error) => notice = Some(error.to_string()),
            }
        }
    }

    fn template_document(&self) -> TemplateDocument {
        (self.manual_model_tab_epoch.get(), self.active_document_tab(), self.preview.borrow().document_version())
    }

    fn check_template_document(&self, expected: &TemplateDocument) -> std::result::Result<(), TemplateError> {
        if &self.template_document() == expected {
            Ok(())
        } else {
            Err("작업하는 동안 문서 탭이 바뀌었습니다. 업무 템플릿을 다시 선택하세요.".into())
        }
    }

    fn run_business_template_action(
        &self, hwnd: HWND, scope: &mut TemplateScope, templates: &[BusinessTemplate], action: BusinessTemplateAction,
    ) -> std::result::Result<TemplateStep, TemplateError> {
        use BusinessTemplateAction::*;
        let listed = |index: usize| templates.get(index).ok_or("업무 템플릿을 다시 선택하세요.");
        match action {
            Register => {
                let Some(path) = file_dialog::open_document(hwnd).map_err(|error| error.to_string())?
                    else { return Ok(TemplateStep::Catalog(None)) };
                self.register_business_template(hwnd, scope, path)
            }
            CreateSample => {
                let Some(target) = file_dialog::save_new_document(hwnd, DocumentFormat::Hwpx)
                    .map_err(|error| error.to_string())? else { return Ok(TemplateStep::Catalog(None)) };
                scope.check_current()?;
                let saved = save_synthetic_official_letter(target).map_err(file_error_message)?;
                self.register_business_template(hwnd, scope, saved.path)
            }
            ImportMacroForms => self.import_macro_definition_forms(hwnd, scope),
            Fill(index) => self.fill_business_template(hwnd, scope, listed(index)?, false),
            FillInTab(index) => self.fill_business_template(hwnd, scope, listed(index)?, true),
            EditDefaults(index) => self.edit_business_template_defaults(hwnd, scope, listed(index)?, None),
            ViewOriginal(index) => self.view_business_template_original(hwnd, scope, listed(index)?),
            Relabel(index) => {
                let template = listed(index)?;
                let Some(label) = read_template_label(hwnd, &template.label())? else { return Ok(TemplateStep::Catalog(None)) };
                if label == template.label() {
                    return Ok(TemplateStep::Catalog(None));
                }
                let renamed = scope.publish(|store| store.relabel(template, &label))?;
                Ok(TemplateStep::Catalog(Some(format!("‘{}’ 템플릿의 이름·기관·종류를 저장했습니다.", shown(renamed.name())))))
            }
            Relink(index) => {
                let template = listed(index)?;
                let Some(path) = file_dialog::open_document(hwnd).map_err(|error| error.to_string())?
                    else { return Ok(TemplateStep::Catalog(None)) };
                scope.check_current()?;
                let form = InspectedForm::open(path)?;
                let kept = template.defaults().keys()
                    .filter(|name| form.fields().iter().any(|field| !field.narrative() && field.name() == name.as_str())).count();
                let question = format!(
                    "‘{}’ 템플릿의 양식을 바꿀까요?\n\n현재 양식: {}\n새 양식: {}\n새 양식의 입력 항목: {}\n\n저장된 기관 기본값 {}개 중 {kept}개를 유지합니다. 양식 파일은 복사하거나 고치지 않습니다.",
                    shown(template.name()), shown(&template.form_path().to_string_lossy()),
                    shown(&form.path().to_string_lossy()), field_summary(&form), template.defaults().len(),
                );
                if !confirm_text_import(hwnd, windows::core::w!("업무 템플릿 양식 연결 확인"), &question) {
                    return Ok(TemplateStep::Catalog(None));
                }
                let relinked = scope.publish(|store| store.relink(template, &form))?;
                Ok(TemplateStep::Catalog(Some(format!("‘{}’ 템플릿에 양식을 다시 연결했습니다.", shown(relinked.name())))))
            }
            Remove(index) => {
                let template = listed(index)?;
                let question = format!(
                    "‘{}’ 업무에서 ‘{}’ 템플릿과 저장된 기관 기본값 {}개를 삭제할까요?\n\n양식 파일 {}은 그대로 둡니다.",
                    shown(&scope.workspace_name), shown(template.name()), template.defaults().len(),
                    shown(&template.form_path().to_string_lossy()),
                );
                if !confirm_text_import(hwnd, windows::core::w!("업무 템플릿 삭제 확인"), &question) {
                    return Ok(TemplateStep::Catalog(None));
                }
                let removed = scope.publish(|store| store.remove(template))?;
                Ok(TemplateStep::Catalog(Some(if removed {
                    "선택한 업무 템플릿을 삭제했습니다.".to_owned()
                } else {
                    "선택한 업무 템플릿이 이미 없습니다.".to_owned()
                })))
            }
        }
    }

    fn register_business_template(
        &self, hwnd: HWND, scope: &mut TemplateScope, path: PathBuf,
    ) -> std::result::Result<TemplateStep, TemplateError> {
        scope.check_current()?;
        let form = InspectedForm::open(path)?;
        let suggested = TemplateLabel {
            name: form.path().file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default(),
            agency: String::new(),
            kind: BusinessTemplateKind::OfficialLetter,
        };
        let Some(label) = read_template_label(hwnd, &suggested)? else { return Ok(TemplateStep::Catalog(None)) };
        let question = format!(
            "‘{}’ 업무에 업무 템플릿을 등록할까요?\n\n이름: {}\n기관: {}\n문서 종류: {}\n양식 파일: {}\n입력 항목: {}\n\n양식 파일은 복사하지 않고 지금 내용과 위치만 기억합니다. 파일이 바뀌면 다시 연결해야 합니다.",
            shown(&scope.workspace_name), shown(&label.name),
            if label.agency.is_empty() { "지정 안 함".to_owned() } else { shown(&label.agency) },
            label.kind.label(), shown(&form.path().to_string_lossy()), field_summary(&form),
        );
        if !confirm_text_import(hwnd, windows::core::w!("업무 템플릿 등록 확인"), &question) {
            return Ok(TemplateStep::Catalog(None));
        }
        let workspace = scope.workspace;
        let registered = scope.publish(|store| store.register(workspace, &label, &form))?;
        Ok(TemplateStep::Catalog(Some(format!(
            "‘{}’ 템플릿을 등록했습니다. 목록에서 선택해 기관 기본값을 저장하거나 양식을 채우세요.", shown(registered.name()),
        ))))
    }

    /// Lists forms that this workspace's macro definitions link and adds the usable ones as templates.
    /// "예" keeps the definition links; "아니요" releases them after copying the definition file.
    fn import_macro_definition_forms(
        &self, hwnd: HWND, scope: &mut TemplateScope,
    ) -> std::result::Result<TemplateStep, TemplateError> {
        use windows::Win32::UI::WindowsAndMessaging::{
            IDNO, IDYES, MB_DEFBUTTON3, MB_ICONINFORMATION, MB_OK, MB_YESNOCANCEL, MessageBoxW,
        };
        const NONE: &str = "이 업무에 양식을 연결한 매크로 정의가 없습니다.";
        let Some(macro_directory) = scope.location.with_area(ProfileArea::MacroDefinitions).existing()? else {
            return Ok(TemplateStep::Catalog(Some(NONE.to_owned())));
        };
        let macros = WorkspaceSession::macro_store_at(&macro_directory)?;
        let templates = WorkspaceSession::business_template_store_at(&scope.location.ensure()?)?;
        let import = MacroFormImport::preview(&templates, &macros, scope.workspace)?;
        if import.rows().is_empty() {
            return Ok(TemplateStep::Catalog(Some(NONE.to_owned())));
        }
        let mut summary = format!(
            "‘{}’ 업무에서 양식을 연결한 매크로 정의 {}개를 확인했습니다.\n\n",
            shown(&scope.workspace_name), import.rows().len(),
        );
        for row in import.rows().iter().take(10) {
            summary.push_str(&format!(
                "· {} — {}\n   {}\n", shown(&row.name), row.outcome.label(), shown(&row.path.to_string_lossy()),
            ));
        }
        if import.rows().len() > 10 {
            summary.push_str(&format!("… 외 {}개\n", import.rows().len() - 10));
        }
        let message = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<_>>();
        if import.ready() == 0 {
            summary.push_str("\n업무 템플릿으로 가져올 수 있는 양식이 없습니다. {{항목}} 자리표식이 있는 양식만 가져올 수 있습니다.");
            let text = message(&summary);
            let _ = unsafe { MessageBoxW(Some(hwnd), windows::core::PCWSTR(text.as_ptr()),
                windows::core::w!("매크로 정의 양식 가져오기"), MB_OK | MB_ICONINFORMATION) };
            return Ok(TemplateStep::Catalog(None));
        }
        summary.push_str(&format!(
            "\n가져올 수 있는 양식 {}개를 정의 이름으로 업무 템플릿 목록에 추가합니다.\n\n예: 정의의 양식 연결을 그대로 둡니다. 정의 파일은 바꾸지 않습니다.\n아니요: 목록에 추가한 뒤 가져온 정의의 양식 연결을 해제합니다. 해제 전 정의 파일 사본을 업무 템플릿 폴더에 보관합니다.\n취소: 아무것도 바꾸지 않습니다.",
            import.ready(),
        ));
        let text = message(&summary);
        let answer = unsafe { MessageBoxW(Some(hwnd), windows::core::PCWSTR(text.as_ptr()),
            windows::core::w!("매크로 정의 양식 가져오기"), MB_YESNOCANCEL | MB_DEFBUTTON3 | MB_ICONINFORMATION) };
        if answer == IDYES {
            let imported = scope.guarded(|| Ok(templates.merge_macro_forms(&macros, &import)?))?;
            return Ok(TemplateStep::Catalog(Some(format!(
                "매크로 정의의 양식 {}개를 업무 템플릿으로 가져왔습니다. 정의의 양식 연결은 그대로입니다.", imported.len(),
            ))));
        }
        if answer != IDNO {
            return Ok(TemplateStep::Catalog(None));
        }
        let moved = scope.guarded(|| Ok(templates.move_macro_forms(&macros, &macro_directory, &import)?))?;
        let mut notice = format!(
            "매크로 정의의 양식 {}개를 업무 템플릿으로 옮기고 정의 {}개의 연결을 해제했습니다.",
            moved.imported.len(), moved.detached.len(),
        );
        if let Some(backup) = &moved.backup {
            notice.push_str(&format!(" 이전 정의 파일 사본: {}", shown(&backup.to_string_lossy())));
        }
        if !moved.kept.is_empty() {
            let kept: Vec<_> = moved.kept.iter().map(|name| shown(name)).collect();
            notice.push_str(&format!(" 그사이 바뀌어 연결을 유지한 정의: {}", kept.join(", ")));
        }
        Ok(TemplateStep::Catalog(Some(notice)))
    }

    fn edit_business_template_defaults(
        &self, hwnd: HWND, scope: &mut TemplateScope, template: &BusinessTemplate,
        candidates: Option<&BTreeMap<String, String>>,
    ) -> std::result::Result<TemplateStep, TemplateError> {
        let mut text = template.default_lines(candidates);
        let mut prompt = "일반 항목마다 ‘항목=값’ 한 줄로 적습니다. 값을 비운 항목은 기본값을 저장하지 않습니다.".to_owned();
        loop {
            let Some(edited) = dialog::edit_lines(hwnd, dialog::DEFAULTS_TITLE, &prompt, &text)?
                else { return Ok(TemplateStep::Catalog(None)) };
            match template.parse_default_lines(&edited) {
                Ok(defaults) => {
                    let saved = scope.publish(|store| store.save_defaults(template, &defaults))?;
                    return Ok(TemplateStep::Catalog(Some(format!(
                        "‘{}’ 템플릿에 기관 기본값 {}개를 저장했습니다.", shown(saved.name()), saved.defaults().len(),
                    ))));
                }
                Err(error) => {
                    prompt = error.to_string();
                    text = edited;
                }
            }
        }
    }

    fn view_business_template_original(
        &self, hwnd: HWND, scope: &mut TemplateScope, template: &BusinessTemplate,
    ) -> std::result::Result<TemplateStep, TemplateError> {
        let document = self.template_document();
        if !self.drain_tsf(hwnd, true) {
            return Ok(TemplateStep::Finished(None));
        }
        self.check_template_document(&document)?;
        let preview = scope.guarded(|| {
            let original = template.open_original()?;
            let bytes = original.registered_view_bytes(template.form()).map_err(file_error_message)?;
            let name = template.form_path().file_name().ok_or("등록 양식의 이름을 확인할 수 없습니다.")?
                .to_string_lossy().into_owned();
            Ok(Preview::new_read_only_reference(bytes, name).map_err(|_| "등록 양식 원본을 열 수 없습니다.")?)
        })?;
        self.persist_document_view_before_transition(hwnd);
        if !self.publish_document_tab(hwnd, preview) {
            return Ok(TemplateStep::Finished(None));
        }
        Ok(TemplateStep::Finished(Some("등록 양식 원본을 읽기 전용 탭에 열었습니다.".to_owned())))
    }

    fn fill_business_template(
        &self, hwnd: HWND, scope: &mut TemplateScope, template: &BusinessTemplate, open_tab: bool,
    ) -> std::result::Result<TemplateStep, TemplateError> {
        let document = self.template_document();
        let form = template.open_form()?;
        let format = form.format();
        let lines = template.fill_lines(&form);
        let Some(input) = read_body_form_values(hwnd, &form, Some(lines.as_str()))?
            else { return Ok(TemplateStep::Catalog(None)) };
        scope.check_current()?;
        self.check_template_document(&document)?;
        let values = match input {
            BodyFormInput::Review(values) => values,
            BodyFormInput::Suggest(input) => {
                // The answer arrives later and continues in the ordinary form review and save.
                let pending = self.start_body_form_suggestions(hwnd, template.form_path().to_owned(), form, input)?;
                return Ok(if pending { TemplateStep::Finished(None) } else { TemplateStep::Catalog(None) });
            }
        };
        form.verify_source()?;
        let review = form.preview(&values)?;
        let (before, after) = review.text();
        let sheet = TemplateReviewSheet::build(template, format, &values, before, after);
        if !sheet.blocking().is_empty() {
            return Ok(TemplateStep::Catalog(Some(sheet.blocking().join(" "))));
        }
        if !crate::model_dialog::confirm_business_template_copy(hwnd, sheet.summary(), sheet.filled(), open_tab)? {
            return Ok(TemplateStep::Catalog(None));
        }
        scope.check_current()?;
        self.check_template_document(&document)?;
        if !scope.templates()?.contains(template) {
            return Err("검토하는 동안 업무 템플릿이 바뀌었습니다. 목록을 다시 확인하세요.".into());
        }
        let mut approved = review.approve();
        let fingerprint = sheet.fingerprint_label();
        if open_tab {
            if !self.drain_tsf(hwnd, true) {
                return Ok(TemplateStep::Finished(None));
            }
            self.check_template_document(&document)?;
            let (bytes, format) = scope.guarded(|| Ok(approved.verified_copy_bytes().map_err(file_error_message)?))?;
            if !self.open_reviewed_document_copy(hwnd, &bytes, format) {
                return Ok(TemplateStep::Finished(None));
            }
            return Ok(TemplateStep::Finished(Some(format!(
                "‘{}’ 템플릿으로 채운 양식을 제목 없는 새 탭에 열었습니다. 결과 지문 {fingerprint}", shown(template.name()),
            ))));
        }
        let Some(target) = file_dialog::save_new_document(hwnd, format).map_err(|error| error.to_string())?
            else { return Ok(TemplateStep::Catalog(None)) };
        scope.check_current()?;
        self.check_template_document(&document)?;
        let saved = scope.guarded(|| Ok(approved.save_new_file(target).map_err(file_error_message)?))?;
        let kept = self.offer_business_template_defaults(hwnd, scope, template, &values);
        let opened = self.create_document_tab(hwnd, Some(saved.path));
        if opened {
            self.record_recent_document(hwnd);
        }
        Ok(TemplateStep::Finished(Some(format!(
            "‘{}’ 템플릿으로 채운 사본을 저장했습니다. 결과 지문 {fingerprint}{}{kept}",
            shown(template.name()), if opened { "" } else { " · 새 탭에서 열지 못했습니다." },
        ))))
    }

    /// After a saved copy, offers to keep the values that would change the template's agency facts.
    /// The copy is already published, so a declined or failed offer only adds a line to the notice.
    fn offer_business_template_defaults(
        &self, hwnd: HWND, scope: &mut TemplateScope, template: &BusinessTemplate, values: &BTreeMap<String, String>,
    ) -> &'static str {
        let Some(candidates) = template.suggested_defaults(values) else { return "" };
        let question = format!(
            "이번에 입력한 값으로 ‘{}’ 템플릿의 기관 기본값을 저장할까요?\n\n저장하기 전에 항목별 값을 고치거나 지울 수 있습니다.",
            shown(template.name()),
        );
        if !confirm_text_import(hwnd, windows::core::w!("기관 기본값 저장 확인"), &question) {
            return "";
        }
        match self.edit_business_template_defaults(hwnd, scope, template, Some(&candidates)) {
            Ok(TemplateStep::Catalog(Some(_))) => " · 기관 기본값을 저장했습니다.",
            Ok(_) => "",
            Err(_) => " · 기관 기본값은 저장하지 못했습니다.",
        }
    }
}
