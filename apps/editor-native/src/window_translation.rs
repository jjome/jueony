//! 번역 (도구 > 번역): a block, the caret's paragraph or the whole document into another language
//! through the user's AI model. The dialog asks for the range, the languages and where the result
//! goes; the same two windows as every other AI request then show all that is sent and where to,
//! and nothing is sent before they are confirmed. A document whose copying is restricted is never
//! sent. The text goes in pieces, with the progress on the notice line and 번역 취소 (or
//! Ctrl+Shift+M) to stop. What replaces or follows text in this document is reviewed first and is
//! one undo step; a new document opens in a tab of its own.

use std::cell::RefCell;

use super::*;
use crate::model_job::translation::{Progress, Task, Translated};
use crate::preview::clip_piece::translation::TranslationSource;
use crate::translation::{self, Choice, Destination, Plan, Unit};

thread_local! {
    /// The translation under way: its request and how far it is.
    static RUNNING: RefCell<Option<(usize, Arc<Progress>)>> = const { RefCell::new(None) };
}

/// Where a translation came from and goes, kept with its request.
pub(crate) struct TranslationTarget {
    tab: Option<crate::document_tabs::DocumentTabId>,
    source: TranslationSource,
    texts: Vec<Vec<String>>,
    plan: Plan,
    choice: Choice,
}

impl WindowState {
    /// 번역...: the dialog, then the confirmation and the job. `unit` is chosen at first.
    pub(super) fn open_translation(&self, hwnd: HWND, unit: Option<Unit>) {
        if self.file_prompt.get() {
            return;
        }
        if !self.preview.try_borrow().is_ok_and(|preview| preview.copy_allowed()) {
            return self.set_notice(hwnd, "복사를 제한한 배포용 문서의 내용은 AI에 보낼 수 없습니다.");
        }
        if self.model_session.has_request() || self.model_session.has_review() {
            return self.set_notice(hwnd, "진행 중인 AI 요청이 있습니다. 끝나거나 취소한 뒤 번역하세요.");
        }
        self.finish_box_editor(hwnd);
        self.cancel_text_drag(hwnd);
        if !self.close_find_dialog() || !self.drain_tsf(hwnd, true) || self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 입력 조합이나 열린 대화상자를 마친 뒤 번역하세요.");
        }
        let (block, editable) = {
            let preview = self.preview.borrow();
            (preview.translates_block(), preview.translation_place_editable() && self.active_document_allows_cell_edit())
        };
        let start = translation::kept_choice(unit.unwrap_or(if block { Unit::Block } else { Unit::Paragraph }));
        self.file_prompt.set(true);
        let choice = crate::translation_dialog::show(hwnd, start, block, editable);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if let Some(choice) = choice {
            translation::keep_choice(&choice);
            self.start_translation(hwnd, choice);
        }
        self.tsf_update(hwnd);
    }

    fn start_translation(&self, hwnd: HWND, choice: Choice) {
        // The whole document holds what is typed on an editing screen too.
        if choice.unit == Unit::Document && !self.finish_hidden_comment_screen(hwnd) {
            return self.set_notice(hwnd, "편집 화면을 닫지 못해 문서를 번역하지 않았습니다.");
        }
        let source = self.preview.borrow().translation_source(choice.unit);
        let source = match source {
            Ok(source) => source,
            Err(message) => return self.set_notice(hwnd, message),
        };
        let Some(texts) = jueony_editor_native::translation_texts(&source.bytes) else {
            return self.set_notice(hwnd, "번역할 글을 읽지 못했습니다.");
        };
        let Some(plan) = Plan::new(&texts) else { return self.set_notice(hwnd, "번역할 글이 없습니다.") };
        self.file_prompt.set(true);
        let started = self.confirm_and_send_translation(hwnd, source, texts, plan, choice);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        match started {
            Ok(Some(notice)) | Err(notice) => self.set_notice(hwnd, notice),
            Ok(None) => {}
        }
    }

    /// None when the user cancelled a confirmation: nothing was sent then.
    fn confirm_and_send_translation(
        &self, hwnd: HWND, source: TranslationSource, texts: Vec<Vec<String>>, plan: Plan, choice: Choice,
    ) -> std::result::Result<Option<String>, String> {
        use jueony_editor_native::model_runtime::{
            GenerationRequest, institutional_policy::{POLICY_PATH_VARIABLE, check_configured_request},
        };
        let tab = self.active_document_tab();
        let mut chat = WorkspaceSession::model_context(workspace_session_fixture()).map_err(|error| error.to_string())?;
        let fallback = self.last_provider.get();
        let (provider, chat_model) = chat.as_ref().map_or((fallback, None), |chat| {
            let (provider, model) = chat.preferred_model(None, fallback);
            (provider, model.map(str::to_owned))
        });
        let (session_model, mut key) = {
            let preferences = self.model_preferences.borrow();
            preferences.iter().find(|saved| saved.provider == provider).map_or((None, None), |saved| (
                Some(saved.model.clone()), Some(Arc::clone(&saved.key)).filter(|key| !key.is_account_access()),
            ))
        };
        let mut preferred = if chat.is_some() { chat_model } else { session_model };
        if key.is_none() {
            key = load_window_model_key(provider).map_err(|error| error.to_string())?.map(Arc::new);
        }
        let mut instruction = translation::instruction(choice.from, choice.to);
        let confirmations = plan.confirmations();
        let policy_path = std::env::var_os(POLICY_PATH_VARIABLE);
        let mut approval = None;
        for (index, shown) in confirmations.iter().enumerate() {
            let data = translation::array(&plan.entries()[shown.clone()]);
            let prompt = format!("{instruction}\n\n{data}");
            let mut scope = match choice.unit {
                Unit::Document => format!("문서 전체의 글({}문단)을 여러 번에 나누어 보냅니다.", plan.translated_paragraphs()),
                _ => "고른 글만 보냅니다.".to_owned(),
            };
            if confirmations.len() > 1 {
                scope.push_str(&format!(" 확인 {}/{}: 모두 확인한 뒤에 보냅니다.", index + 1, confirmations.len()));
            }
            let request = crate::model_dialog::confirm_scoped_model_request(
                hwnd, provider, preferred.as_deref(), key.as_deref().into(), Some(&prompt), Some(&scope),
            ).map_err(|error| error.to_string())?;
            let Some(ApprovedModelRequest { selection, replacement_key, prompt, consent }) = request else { return Ok(None) };
            let Some(approved_order) = prompt.strip_suffix(&data).map(str::trim).filter(|order| !order.is_empty()) else {
                return Err("번역할 글은 확인 창에서 고칠 수 없습니다. 앞의 지시문만 고치세요. 아무것도 보내지 않았습니다.".into());
            };
            // The order may be changed on the first window; the rest goes with the same one.
            if index == 0 {
                instruction = approved_order.to_owned();
            } else if instruction != approved_order {
                return Err("지시문은 첫 확인 창에서만 고칠 수 있습니다. 아무것도 보내지 않았습니다.".into());
            }
            let generation = GenerationRequest { selection: &selection, prompt: &prompt, consent: Some(&consent) };
            check_configured_request(policy_path.as_deref().map(Path::new), &generation, true, false).map_err(|error| error.to_string())?;
            if let Some(replacement) = replacement_key {
                let label = provider_label(provider);
                let question: Vec<u16> = format!("입력한 {label} 키를 이 Windows 계정에 암호화해 저장할까요?").encode_utf16().chain([0]).collect();
                let answer = unsafe {
                    MessageBoxW(Some(hwnd), PCWSTR(question.as_ptr()), w!("모델 키 저장"), MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION)
                };
                if answer == IDYES {
                    if let Err(error) = remember_key(provider, &replacement) {
                        show_file_error(hwnd, &error.to_string());
                    }
                }
                key = Some(Arc::new(replacement));
            }
            preferred = Some(selection.name().to_owned());
            match &approval {
                None => approval = Some((selection, consent)),
                Some((first, _)) if *first == selection => {}
                Some(_) => return Err("모든 확인 창에서 같은 모델을 고르세요. 아무것도 보내지 않았습니다.".into()),
            }
        }
        let Some((selection, consent)) = approval else { return Ok(None) };
        let Some(key) = key else { return Err(format!("{} API 키를 입력하세요.", provider_label(provider))) };
        if self.active_document_tab() != tab || !self.preview.borrow().holds_translation_source(&source) {
            return Err("확인하는 동안 문서가 바뀌어 보내지 않았습니다.".into());
        }
        let (selection, consent) = match chat.as_mut() {
            Some(chat) => chat.confirm(selection).map_err(|error| error.to_string())?,
            None => (selection, consent),
        };
        let failure_chat = chat.as_ref().map(|chat| chat.activation_scope());
        let progress = Progress::new(plan.entries().len());
        let task = Task { instruction, entries: plan.entries().to_vec(), pieces: plan.pieces(), progress: Arc::clone(&progress) };
        let model = selection.name().to_owned();
        let target = TranslationTarget { tab, source, texts, plan, choice };
        let started = self.model_session.start(None, None, |id| {
            if unsafe { SetTimer(Some(hwnd), id, 125, None) } == 0 {
                return Err("AI 작업 상태 확인을 시작할 수 없습니다.");
            }
            let job = crate::model_job::ModelJob::spawn_translation(task, target, selection, consent, Arc::clone(&key));
            if job.is_ok() {
                RUNNING.set(Some((id, progress)));
                self.provider_failure.replace(Some(window_model_completion::ProviderFailureDetails::new(id, tab, failure_chat)));
            }
            job.map_err(|_| {
                let _ = unsafe { KillTimer(Some(hwnd), id) };
                "번역 작업을 시작할 수 없습니다."
            })
        });
        started.map_err(str::to_owned)?;
        self.last_provider.set(provider);
        let mut preferences = self.model_preferences.borrow_mut();
        preferences.retain(|saved| saved.provider != provider);
        preferences.push(ModelPreferences { provider, model, key });
        Ok(Some("번역을 시작했습니다. 번역 취소나 Ctrl+Shift+M으로 멈출 수 있습니다.".into()))
    }

    pub(super) fn translation_running(&self) -> bool {
        self.model_session.has_request() && RUNNING.with_borrow(Option::is_some)
    }

    /// 번역 취소: nothing of the translation goes into a document.
    pub(super) fn cancel_translation(&self, hwnd: HWND) {
        if self.translation_running() && self.model_session.cancel_request() {
            self.set_notice(hwnd, "번역을 취소하는 중입니다.");
        } else {
            self.set_notice(hwnd, "진행 중인 번역이 없습니다.");
        }
    }

    /// How far the translation `id` is, on the notice line.
    pub(super) fn show_translation_progress(&self, hwnd: HWND, id: usize) {
        let Some((done, total)) = RUNNING.with_borrow(|running| {
            running.as_ref().filter(|(request, _)| *request == id).map(|(_, progress)| (progress.done(), progress.total))
        }) else { return };
        let message = format!("번역 중 {}% ({done}/{total}) · 번역 취소 또는 Ctrl+Shift+M으로 멈춤", done * 100 / total.max(1));
        if self.preview.borrow().notice() != Some(message.as_str()) {
            self.set_notice(hwnd, message);
        }
    }

    /// The request ended, however it did.
    pub(super) fn end_translation_progress(&self, id: usize) {
        RUNNING.with_borrow_mut(|running| {
            if running.as_ref().is_some_and(|(request, _)| *request == id) {
                *running = None;
            }
        });
    }

    /// The answers are in: the review, then this document or a new one takes the translation.
    pub(super) fn finish_translation(&self, hwnd: HWND, done: Translated) {
        let Translated { target: TranslationTarget { tab, source, texts, plan, choice }, answers, stopped } = done;
        let (paragraphs, missing) = plan.paragraphs(&texts, &answers, choice.to);
        let here = choice.destination != Destination::NewDocument;
        if here && missing > 0 {
            return self.set_notice(hwnd, stopped.map_or_else(
                || "번역을 모두 받지 못해 문서를 바꾸지 않았습니다.".to_owned(), |error| format!("{error} 문서는 바꾸지 않았습니다."),
            ));
        }
        if missing == plan.translated_paragraphs() {
            return self.set_notice(hwnd, "번역을 받지 못했습니다.");
        }
        let same = here && self.active_document_tab() == tab && self.preview.borrow().holds_translation_source(&source)
            && self.active_document_allows_cell_edit();
        let after = same && choice.destination == Destination::After;
        let Some(translated) = jueony_editor_native::translated_document(&source.bytes, &paragraphs, after) else {
            return self.set_notice(hwnd, "번역한 내용을 문서로 만들지 못했습니다.");
        };
        if same {
            let lines = |texts: &mut dyn Iterator<Item = String>| texts.collect::<Vec<_>>().join("\r\n");
            let before = lines(&mut texts.iter().map(|parts| parts.concat()));
            let shown = lines(&mut texts.iter().zip(&paragraphs).map(|(parts, new)| new.as_ref().unwrap_or(parts).concat()));
            let (old, new) = if after { (String::new(), shown) } else { (before, shown) };
            self.file_prompt.set(true);
            let approved = crate::model_dialog::confirm_agent_edit(hwnd, &old, &new);
            self.file_prompt.set(false);
            let _ = unsafe { SetFocus(Some(hwnd)) };
            match approved {
                Ok(true) => {}
                Ok(false) => return self.set_notice(hwnd, "번역을 넣지 않았습니다."),
                Err(error) => return show_file_error(hwnd, &error.to_string()),
            }
            let placed = self.preview.borrow_mut().put_translation(&source, &translated, after);
            return match placed {
                Ok(()) => {
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    self.set_notice(hwnd, format!("{}로 번역했습니다.", choice.to));
                }
                Err(_) => self.set_notice(hwnd, "번역을 이 자리에 넣지 못했습니다. 문서는 그대로입니다."),
            };
        }
        let Ok(preview) = crate::preview::Preview::new_translated_document(&source, &translated) else {
            return self.set_notice(hwnd, "번역한 문서를 열 수 없습니다.");
        };
        if self.tab_change_blocked(hwnd) || !self.drain_tsf(hwnd, true) {
            return self.set_notice(hwnd, "지금은 새 탭을 열 수 없어 번역한 문서를 열지 못했습니다.");
        }
        self.persist_document_view_before_transition(hwnd);
        if !self.publish_document_tab(hwnd, preview) {
            return;
        }
        self.set_notice(hwnd, match (missing, here) {
            (0, true) => "번역하는 동안 문서가 바뀌어 번역을 새 문서로 열었습니다.".to_owned(),
            (0, false) => format!("{}로 번역한 새 문서입니다.", choice.to),
            (missing, _) => format!("{}로 번역한 새 문서입니다. {missing}문단은 번역을 받지 못해 원문 그대로입니다.", choice.to),
        });
    }
}
