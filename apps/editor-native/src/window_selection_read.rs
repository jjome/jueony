use windows::{
    Win32::{Foundation::HWND, UI::WindowsAndMessaging::{IDOK, MB_DEFBUTTON2, MB_OKCANCEL, MessageBoxW}},
    core::{PCWSTR, w},
};
use std::path::PathBuf;
use jueony_editor_native::{NestedCaptionDirection, NestedVerticalCaption};
use crate::preview::nested_table_read::nested_caption_label;
use super::{WindowState, WorkspaceSession, workspace_session_fixture};

#[path = "window_nested_caption_lifecycle.rs"]
mod window_nested_caption_lifecycle;
#[path = "window_deep_nested_cell.rs"]
mod window_deep_nested_cell;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_nested_caption_lifecycle_test.rs"]
mod window_nested_caption_lifecycle_test;

impl WindowState {
    pub(super) fn capture_agent_positioned_nested_caption_request(
        &self, hwnd: HWND, request: crate::preview::nested_table_read::NestedCaptionCommand,
    ) -> Result<Option<crate::preview::nested_table_read::PositionedNestedCaptionReview>, crate::agent_review::AgentEditError>
    {
        use crate::agent_review::AgentEditError;
        use crate::preview::nested_table_read::NestedCaptionCommand;
        let vertical = match request {
            NestedCaptionCommand::Replace(vertical) => vertical,
            NestedCaptionCommand::Create(direction) =>
                return self.capture_agent_nested_caption_lifecycle_request(hwnd, direction, true),
            NestedCaptionCommand::Remove(direction) =>
                return self.capture_agent_nested_caption_lifecycle_request(hwnd, direction, false),
        };
        if self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return Err(AgentEditError::ChangedContext);
        }
        let scope = self.next_style_scope().map_err(|_| AgentEditError::ChangedContext)?;
        let target = self.preview.borrow().capture_agent_positioned_nested_caption(scope, vertical.map(NestedCaptionDirection::Vertical))?;
        let title = format!("AI 중첩 표 {} 캡션", nested_caption_label(target.direction()));
        let instruction = match target.direction() {
            NestedCaptionDirection::Vertical(NestedVerticalCaption::Top) =>
                "같은 길이로 바꾸거나 지원되는 한글 캡션의 끝 글자 한 자를 추가·삭제하세요. 입력값은 이 장치에만 남습니다.",
            NestedCaptionDirection::Vertical(NestedVerticalCaption::Bottom) =>
                "같은 길이로 바꾸거나 캡션 끝의 영문자 한 자를 추가·삭제하세요. 입력값은 이 장치에만 남습니다.",
            _ => "같은 길이의 새 캡션을 입력하세요. 입력값은 이 장치에만 남습니다.",
        };
        let Some(replacement) = crate::story_dialog::edit_single_line(
            hwnd, &title, instruction, target.source(),
        ).map_err(|_| AgentEditError::InvalidReplacement)? else { return Ok(None); };
        if self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return Err(AgentEditError::ChangedContext);
        }
        let scope = self.next_style_scope().map_err(|_| AgentEditError::ChangedContext)?;
        self.preview.borrow().prepare_agent_positioned_nested_caption(scope, target, replacement).map(Some)
    }

    pub(super) fn approve_model_read_selection(&self, hwnd: HWND, expected: &str) -> bool {
        let Some((review, description)) = self.preview.borrow().review_local_selection_read() else { return false };
        if description.contains('\0') { return false; }
        let Some(approval) = review.respond(show(hwnd, w!("문서 읽기 승인"), &description)) else { return false };
        self.document_read_input_ready()
            && self.preview.borrow().finish_local_selection_read(approval).as_deref() == Some(expected)
    }

    pub(super) fn approve_model_read_replan(&self, hwnd: HWND) -> bool {
        show(hwnd, w!("본문 읽기 제안 재계획"), "공급자가 일시적으로 응답하지 못했습니다 (503). 같은 선택 범위로 한 번만 다시 요청할까요?")
    }

    pub(super) fn approve_layout_body_read(
        &self, hwnd: HWND,
    ) -> Option<jueony_editor_native::selection_read::ApprovedSelectionRead> {
        self.approve_local_body_read(hwnd, w!("배치 점검의 선택 본문 읽기 승인"))
    }

    pub(super) fn approve_local_body_read(
        &self, hwnd: HWND, title: PCWSTR,
    ) -> Option<jueony_editor_native::selection_read::ApprovedSelectionRead> {
        let (review, description) = self.preview.borrow().review_local_selection_read()?;
        if description.contains('\0') {
            return None;
        }
        review.respond(show(hwnd, title, &description))
    }

    pub(super) fn confirm_local_selection_read(&self, hwnd: HWND) {
        if self.file_prompt.get() || !self.document_read_input_ready() {
            return;
        }
        if self.preview.borrow().has_deep_nested_selection() {
            return self.confirm_deep_nested_read(hwnd);
        }
        if self.preview.borrow().has_nested_read_selection() {
            return self.confirm_local_nested_read(hwnd, nested_workspace_directory());
        }
        let prepared = self.preview.borrow().review_local_selection_read();
        let Some((review, description)) = prepared else {
            self.set_notice(hwnd, "한 본문 문단에서 1~4,000자를 선택하세요.");
            return;
        };
        if description.contains('\0') {
            self.set_notice(hwnd, "이 본문 범위를 표시할 수 없습니다.");
            return;
        }
        let tab = self.active_document_tab();
        let source = {
            let preview = self.preview.borrow();
            preview.file_path().map(|_| preview.view_source())
        };
        let session = || WorkspaceSession::existing(workspace_session_fixture()).map(|session| {
            session.map(|session| (session.store().directory().to_owned(), session.active_generation()))
        });
        let (source, work) = match (source.transpose(), session()) {
            (Ok(source), Ok(work)) => (source, work),
            _ => return self.set_notice(hwnd, "업무 또는 원본 파일을 확인할 수 없습니다."),
        };
        self.file_prompt.set(true);
        let approved = review.respond(show(hwnd, w!("문서 읽기 승인"), &description));
        if let Some(approval) = approved {
            let current = self.document_read_input_ready()
                && self.active_document_tab() == tab && session().ok().as_ref() == Some(&work)
                && {
                    let preview = self.preview.borrow();
                    preview.file_path().map(|_| preview.view_source()).transpose().ok().as_ref() == Some(&source)
                };
            let result = current.then(|| self.preview.borrow().finish_local_selection_read(approval)).flatten();
            match result {
                Some(text) => { show(hwnd, w!("문서 읽기 결과"), &text); }
                None => self.set_notice(hwnd, "문서나 선택이 바뀌었습니다. 다시 선택하세요."),
            }
        }
        self.end_document_read_modal();
    }

    pub(super) fn confirm_local_nested_word(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        let directory = nested_workspace_directory();
        let live_scope = || {
            let session = WorkspaceSession::existing(directory.clone()).ok()??;
            let (workspace, thread) = session.active_chat()?;
            Some((workspace.id(), thread, workspace.name().to_owned()))
        };
        let Some((workspace, thread, name)) = live_scope() else {
            return self.set_notice(hwnd, "중첩 셀을 바꾸려면 먼저 업무와 대화를 선택하세요.");
        };
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "수정 금지 상태이거나 보호 정책을 확인할 수 없습니다.");
        }
        let writable_source = |preview: &crate::preview::Preview| {
            preview.view_source().ok().filter(|(path, _)| {
                std::fs::metadata(path).is_ok_and(|metadata| !metadata.permissions().readonly())
            })
        };
        let tab = self.active_document_tab();
        let prepared = {
            let preview = self.preview.borrow();
            writable_source(&preview).zip(preview.capture_nested_table_read(workspace, thread).ok())
                .map(|(file, target)| (file, target, preview.preferred_format()))
        };
        let Some((file, target, format)) = prepared else {
            return self.set_notice(hwnd, "저장된 HWP 또는 HWPX 문서에서 지원되는 중첩 셀을 선택하세요.");
        };
        self.file_prompt.set(true);
        let input = crate::story_dialog::edit_single_line(hwnd, "중첩 셀 바꿀 문구",
            "셀 문단 전체를 바꿉니다. 문자·숫자·단어 사이 공백만 최대 64자.", "");
        let review = match input {
            Ok(Some(replacement)) => self.preview.borrow().review_nested_word(target, workspace, thread, &replacement),
            Ok(None) | Err(_) => { self.file_prompt.set(false); return; }
        };
        let Ok(review) = review else {
            self.file_prompt.set(false);
            return self.set_notice(hwnd, "기존 문구와 새 문구에 문자·숫자와 단어 사이 공백 한 칸만 사용하세요. 최대 64자입니다.");
        };
        let summary = format!("파일: {}\n형식: {format:?}\n업무: {name}\n\n{}", file.0.display(), review.description());
        let approved = review.respond(show(hwnd, w!("중첩 셀 한 줄 바꾸기 확인"), &summary));
        self.file_prompt.set(false);
        let Some(approved) = approved else { return; };
        let current = live_scope().is_some_and(|(current_workspace, current_thread, _)| {
            (current_workspace, current_thread) == (workspace, thread)
        }) && self.active_document_tab() == tab && !self.tsf_is_composing()
            && self.active_document_allows_cell_edit()
            && self.preview.borrow().preferred_format() == format;
        if !current {
            return self.set_notice(hwnd, "업무·파일·문서가 바뀌어 바꾸지 않았습니다.");
        }
        self.run_edit_key(hwnd, |preview| {
            if writable_source(preview).as_ref() != Some(&file) {
                return preview.show_notice("원본이 바뀌었거나 읽기 전용이라 바꾸지 않았습니다.");
            }
            match preview.apply_nested_word(approved, workspace, thread) {
                Ok(()) => preview.show_notice("중첩 셀 문구를 바꿨습니다."),
                Err(_) => preview.show_notice("문서나 선택이 바뀌었거나 바꾸기를 지원하지 않습니다."),
            }
        });
    }

    pub(super) fn confirm_local_nested_caption(&self, hwnd: HWND, vertical: Option<NestedVerticalCaption>) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        let directory = nested_workspace_directory();
        let live_scope = || {
            let session = WorkspaceSession::existing(directory.clone()).ok()??;
            let (workspace, thread) = session.active_chat()?;
            Some((workspace.id(), thread))
        };
        let Some((workspace, thread)) = live_scope() else {
            return self.set_notice(hwnd, "먼저 업무와 대화를 선택하세요.");
        };
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "수정 금지 상태이거나 보호 정책을 확인할 수 없습니다.");
        }
        let tab = self.active_document_tab();
        let prepared = (|| {
            let preview = self.preview.borrow();
            let file = preview.view_source().ok()?;
            let target = preview.capture_nested_caption_target(workspace, thread).ok()?;
            let (direction, source, end_edit) = match preview.capture_nested_caption_direction(
                &target, workspace, thread, vertical.map(NestedCaptionDirection::Vertical))
            {
                Ok((direction, source)) => (direction, source, false),
                Err(_) if vertical == Some(NestedVerticalCaption::Top) => (
                    NestedCaptionDirection::Vertical(NestedVerticalCaption::Top),
                    preview.read_nested_top_caption_end_target(&target, workspace, thread).ok()?, true,
                ),
                Err(_) => return None,
            };
            (source.chars().take(257).count() <= 256).then(|| (file, target, direction, source.to_owned(), end_edit))
        })();
        let Some((file, target, direction, source, end_edit)) = prepared else {
            return self.set_notice(hwnd, "저장된 문서에서 해당 방향 캡션이 보이는 중첩 표의 셀을 선택하세요.");
        };
        let hangul_end_available = direction == NestedCaptionDirection::Vertical(NestedVerticalCaption::Top)
            && jueony_editor_native::is_manual_nested_hangul_caption_end_change(&source, &format!("{source}가"));
        let hangul_end = |replacement: &str| hangul_end_available
            && jueony_editor_native::is_manual_nested_hangul_caption_end_change(&source, replacement);
        let bottom_end_available = direction == NestedCaptionDirection::Vertical(NestedVerticalCaption::Bottom);
        let bottom_hangul = |replacement: &str| {
            jueony_editor_native::is_manual_nested_hangul_caption_end_change(&source, replacement)
                && !jueony_editor_native::is_nested_hangul_caption_end_change(&source, replacement)
        };
        let bottom_end = |replacement: &str| bottom_end_available
            && (jueony_editor_native::is_nested_caption_end_change(&source, replacement) || bottom_hangul(replacement));
        let needs_stamp = |replacement: &str| end_edit || hangul_end(replacement) || bottom_end(replacement);
        let workspace_stamp = if end_edit {
            let Some(stamp @ (Some(current), _)) = self.formatting_workspace().ok().flatten() else {
                return self.set_notice(hwnd, "업무 상태를 확인할 수 없습니다.");
            };
            if current != workspace { return self.set_notice(hwnd, "현재 업무를 다시 선택하세요."); }
            Some(stamp)
        } else if hangul_end_available || bottom_end_available {
            self.formatting_workspace().ok().flatten().filter(|stamp| stamp.0 == Some(workspace))
        } else { None };
        let workspace_still_current = |required: bool| !required || workspace_stamp.is_some_and(|stamp| {
            self.formatting_workspace().ok().flatten() == Some(stamp)
        });
        let label = nested_caption_label(direction);
        self.file_prompt.set(true);
        let input = crate::story_dialog::edit_single_line(hwnd, &format!("중첩 표 {label} 캡션 바꾸기"),
            if end_edit { "한 줄의 끝에서 영문자 한 글자를 추가하거나 삭제합니다." }
            else if hangul_end_available { "같은 길이로 바꾸거나 끝 완성형 한글 한 글자만 추가·삭제합니다." }
            else if bottom_end_available && bottom_hangul(&format!("{source}가")) {
                "같은 길이로 바꾸거나 끝 완성형 한글·영문 한 글자를 추가·삭제합니다."
            }
            else if bottom_end_available { "같은 길이로 바꾸거나 끝 영문자 한 글자만 추가·삭제합니다." }
            else if vertical.is_some() { "가운데 정렬된 한 줄의 캡션을 같은 길이의 글자로 바꿉니다." }
            else { "한 줄의 캡션을 같은 길이의 글자로 바꿉니다." }, &source);
        let result = match input {
            Ok(Some(replacement)) if source == replacement => Err("캡션 내용이 같습니다."),
            Ok(Some(replacement)) if end_edit && !jueony_editor_native::is_nested_caption_end_change(&source, &replacement) =>
                Err("기존 문구를 유지하고 끝 영문자 한 글자만 추가하거나 삭제하세요."),
            Ok(Some(replacement)) if needs_stamp(&replacement) && workspace_stamp.is_none() =>
                Err("업무 상태를 확인할 수 없습니다."),
            Ok(Some(replacement)) if replacement.trim() != replacement
                || replacement.chars().any(char::is_control)
                || !needs_stamp(&replacement)
                    && !source.chars().map(char::len_utf16).eq(replacement.chars().map(char::len_utf16)) =>
                Err("캡션과 같은 길이의 한 줄을 입력하세요."),
            Ok(Some(replacement)) => {
                let summary = format!("{}\n{}\n{label} 캡션\n\n기존 캡션: {source}\n새 캡션: {replacement}",
                    file.0.display(), target.description());
                Ok(show(hwnd, w!("중첩 표 캡션 편집 승인"), &summary).then_some(replacement))
            }
            Ok(None) => Ok(None),
            Err(_) => Err("캡션 입력 창을 열 수 없습니다."),
        };
        self.file_prompt.set(false);
        let replacement = match result {
            Ok(Some(replacement)) => replacement,
            Ok(None) => return self.set_notice(hwnd, "캡션 바꾸기를 취소했습니다."),
            Err(message) => return self.set_notice(hwnd, message),
        };
        if live_scope() != Some((workspace, thread)) || self.active_document_tab() != tab
            || !workspace_still_current(needs_stamp(&replacement)) || self.tsf_is_composing()
            || self.preview.borrow().view_source().ok().as_ref() != Some(&file)
        {
            return self.set_notice(hwnd, "업무·탭·원본이 바뀌어 적용하지 않았습니다.");
        }
        self.run_edit_key(hwnd, |preview| {
            if super::window_tabs::document_protection(&self.tab_protection_store(), preview.file_path())
                != super::document_tab_session::TabProtection::Unprotected
            {
                return preview.show_notice("수정 금지 상태이거나 보호 정책을 확인할 수 없습니다.");
            }
            if preview.view_source().ok().as_ref() != Some(&file) {
                return preview.show_notice("원본 파일이 바뀌어 적용하지 않았습니다.");
            }
            if !workspace_still_current(needs_stamp(&replacement)) {
                return preview.show_notice("업무가 바뀌어 적용하지 않았습니다.");
            }
            let applied = if hangul_end(&replacement) {
                preview.apply_nested_top_caption_hangul_end(target, workspace, thread, &source, &replacement)
            } else if bottom_end(&replacement) {
                preview.apply_nested_bottom_caption_end(target, workspace, thread, &source, &replacement)
            } else if end_edit {
                preview.apply_nested_top_caption_end(target, workspace, thread, &source, &replacement)
            } else {
                preview.apply_positioned_nested_caption(target, workspace, thread, &source, &replacement, direction)
            };
            match applied {
                Ok(()) => preview.show_notice(format!("중첩 표 {label} 캡션을 바꿨습니다.")),
                Err(jueony_editor_native::DocumentError::ProtectedDocument) =>
                    preview.show_notice("수정 금지 상태이거나 보호 정책을 확인할 수 없습니다."),
                Err(_) => preview.show_notice("선택이 바뀌었거나 기존 캡션 서식·배치를 보존할 수 없습니다."),
            }
        });
    }

    pub(super) fn confirm_nested_vertical_caption_removal(&self, hwnd: HWND, direction: NestedVerticalCaption) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        let label = nested_caption_label(NestedCaptionDirection::Vertical(direction));
        let directory = nested_workspace_directory();
        let live_scope = || {
            let session = WorkspaceSession::existing(directory.clone()).ok()??;
            session.active_generation()
        };
        let Some(stamp @ (workspace, thread, _)) = live_scope() else {
            return self.set_notice(hwnd, "먼저 업무와 대화를 선택하세요.");
        };
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "업무 또는 문서의 수정 권한을 확인할 수 없습니다.");
        }
        let tab = self.active_document_tab();
        let writable_source = |preview: &crate::preview::Preview| {
            preview.view_source().ok().filter(|(path, _)| {
                std::fs::metadata(path).is_ok_and(|metadata| !metadata.permissions().readonly())
            })
        };
        let prepared = (|| {
            let preview = self.preview.borrow();
            let file = writable_source(&preview)?;
            let target = preview.capture_nested_caption_target(workspace, thread).ok()?;
            let source = preview.inspect_nested_vertical_caption_removal(&target, workspace, thread, direction).ok()?;
            Some((file, target, source))
        })();
        let Some((file, target, source)) = prepared else {
            return self.set_notice(hwnd, &format!("저장된 문서에서 삭제할 수 있는 {label} 캡션이 있는 중첩 표의 셀을 선택하세요."));
        };
        let summary = format!("{}\n{}\n\n삭제할 {label} 캡션: {source}\n\n표는 유지합니다.",
            file.0.display(), target.description());
        self.file_prompt.set(true);
        let title = match direction {
            NestedVerticalCaption::Top => w!("중첩 표 위쪽 캡션 삭제 확인"),
            NestedVerticalCaption::Bottom => w!("중첩 표 아래쪽 캡션 삭제 확인"),
        };
        let approved = show(hwnd, title, &summary);
        self.file_prompt.set(false);
        if !approved { return; }

        let same_scope = || live_scope() == Some(stamp)
            && self.active_document_tab() == tab;
        if !same_scope() || self.tsf_is_composing() || !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "업무·탭 또는 문서 권한이 바뀌어 삭제하지 않았습니다.");
        }
        self.run_edit_key(hwnd, |preview| {
            if !same_scope() || writable_source(preview).as_ref() != Some(&file)
                || super::window_tabs::document_protection(&self.tab_protection_store(), preview.file_path())
                    != super::document_tab_session::TabProtection::Unprotected
            {
                return preview.show_notice("업무·탭·원본 또는 문서 권한이 바뀌어 삭제하지 않았습니다.");
            }
            match preview.apply_nested_vertical_caption_removal(target, workspace, thread, direction, &source) {
                Ok(()) => preview.show_notice(format!("중첩 표 {label} 캡션을 삭제했습니다.")),
                Err(_) => preview.show_notice("선택이 바뀌었거나 삭제 후 문서 보존을 확인할 수 없습니다."),
            }
        });
    }

    pub(super) fn confirm_nested_vertical_caption_creation(&self, hwnd: HWND, direction: NestedVerticalCaption) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        let label = nested_caption_label(NestedCaptionDirection::Vertical(direction));
        let directory = nested_workspace_directory();
        let live_scope = || {
            let session = WorkspaceSession::existing(directory.clone()).ok()??;
            session.active_generation()
        };
        let Some(stamp @ (workspace, thread, _)) = live_scope() else {
            return self.set_notice(hwnd, "먼저 업무와 대화를 선택하세요.");
        };
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "업무 또는 문서의 수정 권한을 확인할 수 없습니다.");
        }
        let tab = self.active_document_tab();
        let writable_source = |preview: &crate::preview::Preview| {
            preview.view_source().ok().filter(|(path, _)| {
                std::fs::metadata(path).is_ok_and(|metadata| !metadata.permissions().readonly())
            })
        };
        let prepared = (|| {
            let preview = self.preview.borrow();
            let file = writable_source(&preview)?;
            let target = preview.capture_nested_caption_target(workspace, thread).ok()?;
            preview.inspect_nested_vertical_caption_creation(&target, workspace, thread, direction).ok()?;
            Some((file, target))
        })();
        let Some((file, target)) = prepared else {
            return self.set_notice(hwnd, &format!("저장된 문서에서 {label} 캡션을 추가할 중첩 표의 셀을 선택하세요."));
        };
        self.file_prompt.set(true);
        let input = crate::story_dialog::edit_single_line(
            hwnd, &format!("중첩 표 {label} 캡션 추가"), "추가할 한 줄의 캡션을 입력하세요.", "",
        );
        let approved = match input {
            Ok(Some(text)) if !text.is_empty() && text.trim() == text
                && text.chars().take(161).count() <= 160
                && !text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{fffc}' | '\u{2028}' | '\u{2029}')) =>
            {
                let summary = format!("{}\n{}\n\n추가할 {label} 캡션: {text}", file.0.display(), target.description());
                Ok(show(hwnd, w!("중첩 표 캡션 추가 확인"), &summary).then_some(text))
            }
            Ok(Some(_)) => Err("앞뒤 공백 없이 160자 이내 한 줄을 입력하세요."),
            Ok(None) => Ok(None),
            Err(_) => Err("캡션 입력 창을 열 수 없습니다."),
        };
        self.file_prompt.set(false);
        let text = match approved {
            Ok(Some(text)) => text,
            Ok(None) => return,
            Err(message) => return self.set_notice(hwnd, message),
        };

        let same_scope = || live_scope() == Some(stamp)
            && self.active_document_tab() == tab;
        if !same_scope() || self.tsf_is_composing() || !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "업무·탭 또는 문서 권한이 바뀌어 추가하지 않았습니다.");
        }
        self.run_edit_key(hwnd, |preview| {
            if !same_scope() || writable_source(preview).as_ref() != Some(&file)
                || super::window_tabs::document_protection(&self.tab_protection_store(), preview.file_path())
                    != super::document_tab_session::TabProtection::Unprotected
            {
                return preview.show_notice("업무·탭·원본 또는 문서 권한이 바뀌어 추가하지 않았습니다.");
            }
            match preview.apply_nested_vertical_caption_creation(target, workspace, thread, direction, &text) {
                Ok(()) => preview.show_notice(format!("중첩 표 {label} 캡션을 추가했습니다. 저장하면 파일에 반영됩니다.")),
                Err(_) => preview.show_notice("선택이 바뀌었거나 추가 후 문서 보존을 확인할 수 없습니다."),
            }
        });
    }

    fn confirm_local_nested_read(&self, hwnd: HWND, directory: Option<PathBuf>) {
        let live_scope = || {
            let session = WorkspaceSession::existing(directory.clone()).ok()??;
            let (workspace, thread) = session.active_chat()?;
            Some((workspace.id(), thread))
        };
        let Some((workspace, thread)) = live_scope() else {
            return self.set_notice(hwnd, "중첩 셀을 읽으려면 먼저 업무와 대화를 선택하세요.");
        };
        let tab = self.active_document_tab();
        let target = self.preview.borrow().capture_nested_table_read(workspace, thread);
        let Ok(target) = target else {
            return self.set_notice(hwnd, "한 단계 중첩 표의 지원되는 셀 문단에 캐럿을 놓으세요.");
        };
        let caption = self.preview.borrow().read_nested_caption_target(&target, workspace, thread)
            .ok().filter(|text| text.chars().take(4001).count() <= 4000).map(str::to_owned);
        let mut description = target.description();
        if caption.is_some() {
            description.push_str("\n같은 표의 한 줄 캡션도 이 창에 표시합니다.");
        }
        self.file_prompt.set(true);
        let accepted = show(hwnd, w!("중첩 셀 읽기 확인"), &description);
        if accepted {
            let text = live_scope().filter(|_| self.active_document_tab() == tab && self.document_read_input_ready())
                .and_then(|(workspace, thread)| {
                    let preview = self.preview.borrow();
                    let text = preview.read_nested_table_target(&target, workspace, thread).ok()
                        .filter(|text| !text.contains('\0') && text.chars().take(4001).count() <= 4000)?;
                    if let Some(expected) = caption.as_deref() {
                        let actual = preview.read_nested_caption_target(&target, workspace, thread).ok()?;
                        if actual != expected { return None; }
                        Some(format!("{text}\n\n표 캡션\n{actual}"))
                    } else {
                        Some(text.to_owned())
                    }
                });
            match text {
                Some(text) => { show(hwnd, w!("중첩 셀 읽기 결과"), &text); }
                None => self.set_notice(hwnd, "업무·문서·선택이 바뀌었거나 표시할 수 없는 셀입니다."),
            }
        }
        self.end_document_read_modal();
    }
}

fn nested_workspace_directory() -> Option<PathBuf> {
    let directory = workspace_session_fixture();
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    let directory = tests::WORKSPACE.with_borrow(|path| path.clone()).or(directory);
    directory
}

fn show(owner: HWND, title: PCWSTR, text: &str) -> bool {
    let wide: Vec<_> = text.encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(Some(owner), PCWSTR(wide.as_ptr()), title, MB_OKCANCEL | MB_DEFBUTTON2) == IDOK }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use crate::window::{Window, WindowState, dpi, window_tabs_test::on_test_desktop};
    use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
    use windows::Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::WindowsAndMessaging::{FindWindowExW, GetWindow, GetWindowTextW, GW_ENABLEDPOPUP, GW_OWNER,
            GWLP_USERDATA, GetWindowLongPtrW, IDCANCEL, KillTimer, MSG, PeekMessageW, SendMessageW, SetTimer, SetWindowTextW, ShowWindow, SW_SHOWNOACTIVATE, WM_COMMAND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_QUIT},
    };
    use std::cell::{Cell, RefCell};

    thread_local! {
        static CAPTION_TRACE: Cell<bool> = const { Cell::new(false) };
        static SHOWN: Cell<bool> = const { Cell::new(false) };
        static LOCATION: Cell<bool> = const { Cell::new(false) };
        static CHANGED: Cell<bool> = const { Cell::new(false) };
        pub(super) static WORKSPACE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    }

    unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) { return; }
        let mut title = [0; 64];
        let length = unsafe { GetWindowTextW(dialog, &mut title) };
        let title = String::from_utf16_lossy(&title[..length.max(0) as usize]);
        let button = match title.as_str() {
            "중첩 표 위쪽 캡션 삭제 확인" => {
                let mut child = None;
                while let Ok(item) = unsafe { FindWindowExW(Some(dialog), child, w!("Static"), PCWSTR::null()) } {
                    let mut text = [0; 1024];
                    let size = unsafe { GetWindowTextW(item, &mut text) };
                    let text = String::from_utf16_lossy(&text[..size.max(0) as usize]);
                    if text.contains("삭제할 위쪽 캡션: Nested proof") { CAPTION_TRACE.set(true); }
                    child = Some(item);
                }
                if timer % 10 == 1 { IDCANCEL } else { IDOK }
            }
            "중첩 표 위쪽 캡션 바꾸기" | "중첩 표 아래쪽 캡션 바꾸기"
            | "중첩 표 왼쪽 캡션 바꾸기" | "중첩 표 오른쪽 캡션 바꾸기" => {
                let Ok(edit) = (unsafe { FindWindowExW(Some(dialog), None, w!("Edit"), PCWSTR::null()) }) else { return; };
                let replacement = if timer % 10 == 4 { w!("짧음") } else {
                    match timer / 10 {
                        606 => w!("Nested 🍎proofx"),
                        607 => w!("Nested 🍎proo"),
                        608 => w!("과일 표 🍎 설명서용"),
                        609 => w!("과일 표 🍎 설명"),
                        610 => w!("Nested proofx"),
                        611 => w!("Nested proo"),
                        612 => w!("과일 표 설명서용"),
                        _ => w!("Nested porof"),
                    }
                };
                if unsafe { SetWindowTextW(edit, replacement) }.is_err() { return; }
                if timer % 10 == 4 { unsafe { let _ = KillTimer(Some(owner), timer); } }
                unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None); }
                return;
            }
            "중첩 표 캡션 편집 승인" => {
                let mut current = None;
                while let Ok(child) = unsafe { FindWindowExW(Some(dialog), current, w!("Static"), PCWSTR::null()) } {
                    let mut text = [0; 1024];
                    let size = unsafe { GetWindowTextW(child, &mut text) };
                    let text = String::from_utf16_lossy(&text[..size.max(0) as usize]);
                    let direction = match timer / 10 {
                        602 | 606 | 607 | 608 | 609 | 612 => "위쪽 캡션",
                        603 | 610 | 611 => "아래쪽 캡션",
                        604 => "왼쪽 캡션",
                        605 => "오른쪽 캡션",
                        _ => return,
                    };
                    let (before, after) = match timer / 10 {
                        606 => ("Nested 🍎proof", "새 캡션: Nested 🍎proofx"),
                        607 => ("Nested 🍎proof", "새 캡션: Nested 🍎proo"),
                        608 => ("과일 표 🍎 설명서", "새 캡션: 과일 표 🍎 설명서용"),
                        609 => ("과일 표 🍎 설명서", "새 캡션: 과일 표 🍎 설명"),
                        610 => ("Nested proof", "새 캡션: Nested proofx"),
                        611 => ("Nested proof", "새 캡션: Nested proo"),
                        612 => ("과일 표 설명서", "새 캡션: 과일 표 설명서용"),
                        _ => ("Nested proof", "Nested porof"),
                    };
                    if ["부모 셀", direction, before, after].iter().all(|part| text.contains(part)) {
                        CAPTION_TRACE.set(true);
                    }
                    current = Some(child);
                }
                if timer % 10 == 6 {
                    CHANGED.set(WORKSPACE.with_borrow(|path| {
                        let Some(path) = path else { return false; };
                        let Ok(mut store) = WorkspaceStore::open(path) else { return false; };
                        let Some(workspace) = store.state().active_workspace() else { return false; };
                        let name = format!("합성 업무 {}", store.state().revision());
                        store.apply(WorkspaceCommand::RenameWorkspace { workspace, name: &name }).is_ok()
                    }));
                }
                if timer % 10 == 3 {
                    let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() };
                    CHANGED.set(state.and_then(|state| state.preview.borrow().file_path().map(PathBuf::from))
                        .is_some_and(|path| replace_bound_source_with_copy(&path).is_ok()));
                }
                if timer % 10 == 5 {
                    CHANGED.set(WORKSPACE.with_borrow(|path| {
                        use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceMutations};
                        let directory = path.as_ref().unwrap();
                        let store = WorkspaceStore::open(directory).unwrap();
                        let workspace = store.state().active_workspace().unwrap();
                        let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
                        WorkspaceMutations::for_workspace(root, directory, workspace).unwrap()
                            .protect_directory(&FolderRelativePath::root(), true).is_ok()
                    }));
                }
                if timer % 10 == 1 { IDCANCEL } else { IDOK }
            }
            "중첩 셀 바꿀 문구" => {
                let Ok(edit) = (unsafe { FindWindowExW(Some(dialog), None, w!("Edit"), PCWSTR::null()) }) else { return };
                if unsafe { SetWindowTextW(edit, w!("가쪽 칸")) }.is_err() { return; }
                unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None); }
                return;
            }
            "중첩 셀 한 줄 바꾸기 확인" => {
                let mut child = None;
                while let Ok(item) = unsafe { FindWindowExW(Some(dialog), child, w!("Static"), PCWSTR::null()) } {
                    let mut text = [0; 1024];
                    let size = unsafe { GetWindowTextW(item, &mut text) };
                    let text = String::from_utf16_lossy(&text[..size.max(0) as usize]);
                    if ["파일:", "형식:", "업무:", "리비전", "부모 셀", "선택 셀", "왼쪽", "가쪽 칸"]
                        .iter().all(|part| text.contains(part)) {
                        LOCATION.set(true);
                    }
                    child = Some(item);
                }
                if timer == 6013 {
                    CHANGED.set(WORKSPACE.with_borrow(|path| path.as_deref()
                        .and_then(|path| WorkspaceStore::open(path).ok())
                        .is_some_and(|mut store| store.apply(WorkspaceCommand::CreateWorkspace { name: "바뀐 합성 업무" }).is_ok())));
                }
                if timer == 6014 {
                    let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() };
                    CHANGED.set(state.and_then(|state| state.preview.borrow().file_path().map(PathBuf::from))
                        .is_some_and(|path| replace_bound_source_with_copy(&path).is_ok()));
                }
                if timer == 6015 {
                    let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() };
                    let path = state.unwrap().preview.borrow().file_path().map(PathBuf::from).unwrap();
                    let mut permissions = std::fs::metadata(&path).unwrap().permissions();
                    permissions.set_readonly(true);
                    std::fs::set_permissions(path, permissions).unwrap();
                    CHANGED.set(true);
                }
                if timer == 6011 { IDCANCEL } else { IDOK }
            }
            "중첩 셀 읽기 확인" => {
                let mut current = None;
                while let Ok(child) = unsafe { FindWindowExW(Some(dialog), current, w!("Static"), PCWSTR::null()) } {
                    let mut text = [0; 512];
                    let size = unsafe { GetWindowTextW(child, &mut text) };
                    let text = String::from_utf16_lossy(&text[..size.max(0) as usize]);
                    if ["부모 셀", "부모 문단", "선택 셀", "읽기 전용"].iter().all(|part| text.contains(part)) {
                        LOCATION.set(true);
                    }
                    if matches!(timer, 6005 | 6006) && text.contains("한 줄 캡션") && !text.contains("Nested proof") {
                        CAPTION_TRACE.set(true);
                    }
                    current = Some(child);
                }
                if timer == 6003 {
                    CHANGED.set(WORKSPACE.with_borrow(|path| path.as_deref()
                        .and_then(|path| WorkspaceStore::open(path).ok())
                        .is_some_and(|mut store| store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 합성 업무" }).is_ok())));
                } else if timer == 6004 {
                    let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() };
                    CHANGED.set(state.is_some_and(|state| state.preview.borrow_mut().advance_nested_read_test_revision().is_ok()));
                }
                if matches!(timer, 6001 | 6005) { IDCANCEL } else { IDOK }
            }
            "중첩 셀 읽기 결과" => {
                let expected = if timer == 6006 { "왼쪽\n\n표 캡션\nNested proof" } else { "왼쪽" };
                let mut current = None;
                while let Ok(child) = unsafe { FindWindowExW(Some(dialog), current, w!("Static"), PCWSTR::null()) } {
                    let mut text = [0; 512];
                    let size = unsafe { GetWindowTextW(child, &mut text) };
                    if String::from_utf16_lossy(&text[..size.max(0) as usize]).replace("\r\n", "\n") == expected {
                        SHOWN.set(true);
                    }
                    current = Some(child);
                }
                IDOK
            }
            _ => return,
        };
        if !matches!(timer, 6002 | 6006) || title == "중첩 셀 읽기 결과" {
            unsafe { let _ = KillTimer(Some(owner), timer); }
        }
        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None); }
    }

    fn replace_bound_source_with_copy(path: &std::path::Path) -> std::io::Result<()> {
        let suffix = path.extension().unwrap().to_string_lossy();
        let replacement = path.with_extension(format!("{suffix}.replacement"));
        let displaced = path.with_extension(format!("{suffix}.displaced"));
        std::fs::copy(path, &replacement)?;
        std::fs::rename(path, displaced)?;
        std::fs::rename(replacement, path)
    }

    #[test]
    fn native_n038_records_and_replays_split_top_caption() {
        exercise_caption_macro(false);
    }

    #[test]
    fn native_n038_records_and_replays_spaced_bottom_caption() {
        exercise_caption_macro(true);
    }

    fn exercise_caption_macro(bottom: bool) {
        mod fixture {
            include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/nested_caption_audit_fixture.rs"));
        }
        use crate::profile_directory::{MACRO_TEST_PROFILE, ProfileArea, ProfileDirectory};
        use crate::window::window_form_copy_test::{before_macro_review_response, run_macro_steps, set_macro_test_input};
        use jueony_editor_native::{DocumentFormat, macro_store::MacroStore, workspaces::{FolderRelativePath, WorkspaceMutations}};
        use std::{collections::VecDeque, os::windows::fs::OpenOptionsExt};
        use windows::Win32::UI::WindowsAndMessaging::IDOK;

        fn exercise(bottom: bool) {
            let scratch = tempfile::tempdir().unwrap();
            MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
            let macros = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
            let store = MacroStore::open(&macros).unwrap();
            let mut workspaces = WorkspaceStore::open(&profile).unwrap();
            workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 합성 업무" }).unwrap();
            let other_workspace = workspaces.state().active_workspace().unwrap();
            let window = Window::create().unwrap();
            unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            let run = |record: bool, approval: Option<bool>| {
                let (action, input, review, after) = if bottom {
                    (1834, "아래쪽 캡션 끝 글자 기록", "중첩 표 아래쪽 캡션 기록 확인", "Nested proofx")
                } else {
                    (1826, "위쪽 캡션 끝 글자 기록", "중첩 표 위쪽 캡션 기록 확인", "Nested 🍎proofx")
                };
                set_macro_test_input(record.then_some(after));
                let mut steps = VecDeque::from([("저장된 반복 치환", action)]);
                if record { steps.push_back((input, IDOK.0 as usize)); }
                if let Some(accepted) = approval {
                    steps.push_back((review, if accepted { IDOK.0 } else { IDCANCEL.0 } as usize));
                }
                run_macro_steps(&window, steps, None, true);
            };
            let select = || {
                let (width, height) = window.state.document_viewport(window.hwnd).unwrap();
                let point = {
                    let preview = window.state.preview.borrow();
                    let rect = preview.page().unwrap().text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
                    let view = window.state.view.get().page(width, height, preview.sheet());
                    let pixels = f64::from(dpi(window.hwnd)) / 96.0;
                    let x = (f64::from(view.left) + (rect.x + rect.width / 2.0) * f64::from(view.zoom)) * pixels
                + f64::from(window.state.document_client_left(window.hwnd));
                    let y = (f64::from(view.top) + (rect.y + rect.height / 2.0) * f64::from(view.zoom)) * pixels;
                    LPARAM(((y.round() as isize + window.state.tab_height.get() as isize) << 16) | x.round() as isize)
                };
                unsafe {
                    SendMessageW(window.hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
                    SendMessageW(window.hwnd, WM_LBUTTONUP, None, Some(point));
                }
            };
            let mut reader = jueony_editor_native::open();
            let fixture = if bottom { fixture::nested_spaced_bottom_caption() } else { fixture::nested_top_emoji_caption() };
            let fixture = reader.open_document(&fixture).unwrap();
            let read_caption = |reader: &jueony_editor_native::Jueony, version, address: &jueony_editor_native::NestedCellAddress| {
                if bottom {
                    reader.read_positioned_nested_caption(version, 0, address,
                        jueony_editor_native::NestedCaptionDirection::Vertical(jueony_editor_native::NestedVerticalCaption::Bottom))
                } else {
                    reader.read_nested_top_caption_for_end_edit(version, 0, address)
                }.map(str::to_owned)
            };
            let stamp = || window.state.preview.borrow().document_version();
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                workspaces.apply(WorkspaceCommand::CreateWorkspace { name: ext }).unwrap();
                let workspace = workspaces.state().active_workspace().unwrap();
                let root = scratch.path().join(ext);
                std::fs::create_dir(&root).unwrap();
                workspaces.set_work_root(workspace, Some(&root)).unwrap();
                store.save(workspace, "캡션 기록", "old", "new").unwrap();
                let bytes = reader.encode_document(fixture, format).unwrap();
                let source = root.join(format!("source.{ext}"));
                let twin = root.join(format!("other.{ext}"));
                std::fs::write(&source, &bytes).unwrap();
                std::fs::write(&twin, &bytes).unwrap();
                window.state.open_document_path(window.hwnd, source.clone());
                select();
                let session = WorkspaceSession::existing(Some(profile.clone())).unwrap().unwrap();
                let (_, thread) = session.active_chat().unwrap();
                let address = window.state.preview.borrow().capture_nested_table_read(workspace, thread).unwrap().selected_address().clone();
                let version = stamp();
                run(true, Some(false));
                assert_eq!(stamp(), version);
                let late_source = source.clone();
                before_macro_review_response(move || replace_bound_source_with_copy(&late_source).unwrap());
                run(true, Some(true));
                assert_eq!(stamp(), version);
                std::fs::remove_file(&source).unwrap();
                std::fs::rename(source.with_extension(format!("{ext}.displaced")), &source).unwrap();
                let late_profile = profile.clone();
                before_macro_review_response(move || {
                    WorkspaceStore::open(&late_profile).unwrap()
                        .apply(WorkspaceCommand::SwitchWorkspace { workspace: other_workspace }).unwrap();
                });
                run(true, Some(true));
                assert_eq!(stamp(), version);
                workspaces = WorkspaceStore::open(&profile).unwrap();
                workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
                let gate = macros.join(format!("macro-definitions-{}.recordings.lock", workspace.get()));
                let blocker = std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(gate).unwrap();
                run(true, Some(true));
                drop(blocker);
                assert_eq!(stamp(), version);
                assert!(store.load_recording(workspace, "캡션 기록").unwrap().is_none());
                window.state.preview.borrow_mut().restore_history(false);
                assert_eq!(stamp(), version);
                run(true, Some(true));
                assert_eq!(stamp().revision, version.revision + 1);
                let recorded_path = macros.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
                let recorded = std::fs::read(&recorded_path).unwrap();
                let recipe = store.load_recording(workspace, "캡션 기록").unwrap().unwrap();
                let source_copy = reader.open_document(&bytes).unwrap();
                let other_format = if format == DocumentFormat::Hwp { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
                let replay = if bottom { jueony_editor_native::macro_replay::DocumentMacro::preview_recorded_bottom_caption }
                    else { jueony_editor_native::macro_replay::DocumentMacro::preview_recorded_nested_caption };
                assert!(replay(&recipe, &reader, source_copy, 0, &address, other_format).is_err());
                let mut forged: serde_json::Value = serde_json::from_slice(&recorded).unwrap();
                assert_eq!(forged["schema"], if bottom { 28 } else { 26 });
                let evidence = &mut forged["definitions"][0]["recipe"]["commands"][0]["evidence"][0];
                *evidence = serde_json::json!(evidence.as_u64().unwrap() ^ 1);
                std::fs::write(&recorded_path, serde_json::to_vec(&forged).unwrap()).unwrap();
                window.state.open_document_path(window.hwnd, twin.clone());
                select();
                let version = stamp();
                run(false, None);
                assert_eq!(stamp(), version);
                std::fs::write(&recorded_path, &recorded).unwrap();
                run(false, Some(false));
                assert_eq!(stamp(), version);
                let path = workspaces.state().workspace(workspace).unwrap().work_root().unwrap().clone();
                let (late_path, late_profile) = (path.clone(), profile.clone());
                before_macro_review_response(move || {
                    WorkspaceMutations::for_workspace(&late_path, &late_profile, workspace).unwrap()
                        .protect_directory(&FolderRelativePath::root(), true).unwrap();
                });
                run(false, Some(true));
                assert_eq!(stamp(), version);
                WorkspaceMutations::for_workspace(&path, &profile, workspace).unwrap()
                    .protect_directory(&FolderRelativePath::root(), false).unwrap();
                run(false, Some(true));
                assert_eq!(stamp().revision, version.revision + 1);
                let output = scratch.path().join(format!("after.{ext}"));
                window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let reopened = reader.open_file(output).unwrap();
                assert_eq!(read_caption(&reader, reopened, &address).unwrap(), if bottom { "Nested proofx" } else { "Nested 🍎proofx" });
                window.state.preview.borrow_mut().restore_history(false);
                let output = scratch.path().join(format!("undo.{ext}"));
                window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let reopened = reader.open_file(output).unwrap();
                assert_eq!(read_caption(&reader, reopened, &address).unwrap(), if bottom { "Nested proof" } else { "Nested 🍎proof" });
                let undone = stamp();
                window.state.preview.borrow_mut().restore_history(false);
                assert_eq!(stamp(), undone);
                assert_eq!(std::fs::read(source).unwrap(), bytes);
                assert_eq!(std::fs::read(twin).unwrap(), bytes);
                assert_eq!(std::fs::read(recorded_path).unwrap(), recorded);
                assert!(!window.state.model_session.has_request());
            }
            set_macro_test_input(None);
        }
        if bottom {
            on_test_desktop("N038BottomCaptionMacro", |_| exercise(true));
        } else {
            on_test_desktop("N038CaptionMacro", |_| exercise(false));
        }
    }

    #[test]
    fn native_n006_edits_positioned_caption_after_approval() {
        use crate::window::window_tabs_test::on_worker_desktop;
        on_worker_desktop("native_n006_edits_positioned_caption_after_approval", || {
            exercise_nested_caption_edit(false);
        });
    }

    #[test]
    fn native_n006_edits_plain_hangul_top_caption_after_approval() {
        use crate::window::window_tabs_test::on_worker_desktop;
        on_worker_desktop("native_n006_edits_plain_hangul_top_caption_after_approval", || {
            exercise_nested_caption_edit(true);
        });
    }

    fn exercise_nested_caption_edit(plain_only: bool) {
        mod fixture {
            include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/nested_caption_audit_fixture.rs"));
        }
        {
            use jueony_editor_native::DocumentFormat;
            use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceMutations};
            use crate::profile_directory::{ProfileArea, ProfileDirectory};
            use crate::window::MenuCommand;
            let temp = tempfile::tempdir().unwrap();
            let profile = ProfileDirectory::from_local_app_data(temp.path(), ProfileArea::ViewPreferences).unwrap();
            let work = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
            let sources = temp.path().join("sources");
            std::fs::create_dir(&sources).unwrap();
            let mut store = WorkspaceStore::open(&work).unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무".into() }).unwrap();
            let owner = store.state().active_workspace().unwrap();
            store.set_work_root(owner, Some(&sources)).unwrap();
            WORKSPACE.set(Some(work.clone()));
            let mut reader = jueony_editor_native::open();
            let window = Window::create().unwrap();
            window.state.load_view_profile(profile);
            unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            let mut exercised = 0;
            for (side, command, offset, format, ext) in [
                ("TOP", MenuCommand::ReplaceNestedTopCaption, 0, DocumentFormat::Hwp, "hwp"),
                ("TOP", MenuCommand::ReplaceNestedTopCaption, 0, DocumentFormat::Hwpx, "hwpx"),
                ("BOTTOM", MenuCommand::ReplaceNestedBottomCaption, 10, DocumentFormat::Hwp, "hwp"),
                ("BOTTOM", MenuCommand::ReplaceNestedBottomCaption, 10, DocumentFormat::Hwpx, "hwpx"),
                ("LEFT", MenuCommand::ReplaceNestedSideCaption, 20, DocumentFormat::Hwp, "hwp"),
                ("LEFT", MenuCommand::ReplaceNestedSideCaption, 20, DocumentFormat::Hwpx, "hwpx"),
                ("RIGHT", MenuCommand::ReplaceNestedSideCaption, 30, DocumentFormat::Hwp, "hwp"),
                ("RIGHT", MenuCommand::ReplaceNestedSideCaption, 30, DocumentFormat::Hwpx, "hwpx"),
                ("TOP-APPEND", MenuCommand::ReplaceNestedTopCaption, 40, DocumentFormat::Hwp, "hwp"),
                ("TOP-APPEND", MenuCommand::ReplaceNestedTopCaption, 40, DocumentFormat::Hwpx, "hwpx"),
                ("TOP-DELETE", MenuCommand::ReplaceNestedTopCaption, 50, DocumentFormat::Hwp, "hwp"),
                ("TOP-DELETE", MenuCommand::ReplaceNestedTopCaption, 50, DocumentFormat::Hwpx, "hwpx"),
                ("HANGUL-APPEND", MenuCommand::ReplaceNestedTopCaption, 60, DocumentFormat::Hwp, "hwp"),
                ("HANGUL-APPEND", MenuCommand::ReplaceNestedTopCaption, 60, DocumentFormat::Hwpx, "hwpx"),
                ("HANGUL-DELETE", MenuCommand::ReplaceNestedTopCaption, 70, DocumentFormat::Hwp, "hwp"),
                ("HANGUL-DELETE", MenuCommand::ReplaceNestedTopCaption, 70, DocumentFormat::Hwpx, "hwpx"),
                ("BOTTOM-APPEND", MenuCommand::ReplaceNestedBottomCaption, 80, DocumentFormat::Hwp, "hwp"),
                ("BOTTOM-APPEND", MenuCommand::ReplaceNestedBottomCaption, 80, DocumentFormat::Hwpx, "hwpx"),
                ("BOTTOM-DELETE", MenuCommand::ReplaceNestedBottomCaption, 90, DocumentFormat::Hwp, "hwp"),
                ("BOTTOM-DELETE", MenuCommand::ReplaceNestedBottomCaption, 90, DocumentFormat::Hwpx, "hwpx"),
                ("PLAIN-HANGUL-APPEND", MenuCommand::ReplaceNestedTopCaption, 100, DocumentFormat::Hwp, "hwp"),
                ("PLAIN-HANGUL-APPEND", MenuCommand::ReplaceNestedTopCaption, 100, DocumentFormat::Hwpx, "hwpx"),
                ("REMOVE-TOP", MenuCommand::DeleteNestedTopCaption, 110, DocumentFormat::Hwp, "hwp"),
                ("REMOVE-TOP", MenuCommand::DeleteNestedTopCaption, 110, DocumentFormat::Hwpx, "hwpx"),
                ("REMOVE-TOP-NEIGHBOR", MenuCommand::DeleteNestedTopCaption, 120, DocumentFormat::Hwp, "hwp"),
            ] {
                if (offset == 100) != plain_only {
                    continue;
                }
                let end_edit = (40..80).contains(&offset);
                let plain_hangul = offset == 100;
                let hangul = (60..80).contains(&offset) || plain_hangul;
                let bottom_end = (80..100).contains(&offset);
                let removing = command == MenuCommand::DeleteNestedTopCaption;
                let moving_neighbor = offset == 120;
                let fixture = if moving_neighbor { fixture::nested_removable_top_caption() }
                    else if removing { fixture::isolated_removable_top_caption() }
                    else if plain_hangul { fixture::nested_top_plain_hangul_caption() }
                    else if bottom_end { fixture::nested_spaced_bottom_caption() }
                    else if hangul { fixture::nested_top_hangul_caption() }
                    else if end_edit { fixture::nested_top_emoji_caption() }
                    else if offset < 20 { fixture::nested_centered_vertical_caption(side) }
                    else { fixture::nested_side_caption(side, 0, false) };
                let seed = reader.open_document(&fixture).unwrap();
                let bytes = reader.encode_document(seed, format).unwrap();
                let file = sources.join(format!("caption-{side}.{ext}"));
                std::fs::write(&file, &bytes).unwrap();
                let scenarios: &[usize] = if moving_neighbor { &[6022] }
                    else if removing { &[6021, 6022] }
                    else if end_edit || bottom_end || plain_hangul { &[6021, 6023, 6024, 6025, 6026, 6022] }
                    else if offset < 20 { &[6021, 6023, 6024, 6025, 6022] }
                    else { &[6021, 6022, 6023] };
                for &timer in scenarios {
                    window.state.open_document_path(window.hwnd, file.clone());
                    if offset < 20 && timer == 6021 {
                        let preview_version = window.state.preview.borrow().document_version();
                        window.state.set_notice(window.hwnd, "중첩 표 캡션을 바꿨습니다.");
                        unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None); }
                        let preview = window.state.preview.borrow();
                        assert_eq!(preview.notice(), Some("저장된 문서에서 해당 방향 캡션이 보이는 중첩 표의 셀을 선택하세요."));
                        assert_eq!(preview.document_version(), preview_version);
                    }
                    let (width, height) = window.state.document_viewport(window.hwnd).unwrap();
                    let point = {
                        let preview = window.state.preview.borrow();
                        let rect = preview.page().unwrap().text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
                        let view = window.state.view.get().page(width, height, preview.sheet());
                        let pixels = f64::from(dpi(window.hwnd)) / 96.0;
                        let x = (f64::from(view.left) + (rect.x + rect.width / 2.0) * f64::from(view.zoom)) * pixels
                + f64::from(window.state.document_client_left(window.hwnd));
                        let y = (f64::from(view.top) + (rect.y + rect.height / 2.0) * f64::from(view.zoom)) * pixels;
                        LPARAM(((y.round() as isize + window.state.tab_height.get() as isize) << 16) | x.round() as isize)
                    };
                    unsafe {
                        SendMessageW(window.hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
                        SendMessageW(window.hwnd, WM_LBUTTONUP, None, Some(point));
                    }
                    let (workspace, thread) = WORKSPACE.with_borrow(|path| {
                        let session = WorkspaceSession::existing(path.clone()).unwrap().unwrap();
                        let (workspace, thread) = session.active_chat().unwrap();
                        (workspace.id(), thread)
                    });
                    let address = window.state.preview.borrow().capture_nested_table_read(workspace, thread)
                        .unwrap().selected_address().clone();
                    let stamp = || window.state.preview.borrow().page_with_version().unwrap().0;
                    let before = stamp();
                    CAPTION_TRACE.set(false);
                    CHANGED.set(false);
                    window.state.set_notice(window.hwnd, "이전 작업에서 캡션을 바꿨습니다.");
                    unsafe {
                        assert_ne!(SetTimer(Some(window.hwnd), timer + offset, 15, Some(drive)), 0);
                        SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None);
                        let _ = KillTimer(Some(window.hwnd), timer + offset);
                    }
                    assert_eq!(CAPTION_TRACE.get(), timer != 6024, "{side}/{ext}/{timer}");
                    assert_eq!(CHANGED.get(), matches!(timer, 6023 | 6025 | 6026));
                    assert_eq!(std::fs::read(&file).unwrap(), bytes);
                    if removing {
                        if moving_neighbor {
                            assert_eq!(window.state.preview.borrow().notice(),
                                Some("선택이 바뀌었거나 삭제 후 문서 보존을 확인할 수 없습니다."));
                            assert_eq!(stamp(), before);
                            unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); }
                            assert_eq!(stamp(), before);
                            assert_eq!(std::fs::read(&file).unwrap(), bytes);
                            continue;
                        }
                        if timer == 6021 {
                            assert_eq!(stamp(), before);
                            unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); }
                            assert_eq!(stamp(), before);
                            continue;
                        }
                        assert_eq!(window.state.preview.borrow().notice(), Some("중첩 표 위쪽 캡션을 삭제했습니다."));
                        assert_eq!(stamp().revision, before.revision + 1);
                        for (step, present) in [("delete", false), ("undo-delete", true)] {
                            if present {
                                unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); }
                                assert_eq!(stamp().revision, before.revision + 2);
                            }
                            let output = temp.path().join(format!("{step}-{side}.{ext}"));
                            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                            let reopened = reader.open_file(output).unwrap();
                            assert_eq!(reader.nested_cell_text(reopened, &address), Ok("왼쪽"));
                            let layout = reader.page_layout(reopened, 0..1).unwrap();
                            assert_eq!(layout.total_pages, 1);
                            assert_eq!(layout.pages[0].text.iter().any(|run| run.text == "Nested proof"), present);
                            if present {
                                assert_eq!(reader.read_nested_table_caption(reopened, 0, &address), Ok("Nested proof"));
                            }
                        }
                        assert_eq!(std::fs::read(&file).unwrap(), bytes);
                        continue;
                    }
                    if timer != 6022 {
                        assert_eq!(stamp(), before);
                        let expected = match timer {
                            6021 => "캡션 바꾸기를 취소했습니다.",
                            6023 | 6026 => "업무·탭·원본이 바뀌어 적용하지 않았습니다.",
                            6024 if end_edit && !hangul => "기존 문구를 유지하고 끝 영문자 한 글자만 추가하거나 삭제하세요.",
                            6024 => "캡션과 같은 길이의 한 줄을 입력하세요.",
                            6025 => "수정 금지 상태이거나 보호 정책을 확인할 수 없습니다.",
                            _ => unreachable!(),
                        };
                        assert_eq!(window.state.preview.borrow().notice(), Some(expected), "{side}/{ext}/{timer}");
                        unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); }
                        assert_eq!(stamp(), before, "{side}/{ext}/{timer} created history");
                        if timer == 6025 {
                            unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None); }
                            assert_eq!(window.state.preview.borrow().notice(), Some(expected));
                            assert_eq!(stamp(), before);
                            let root = store.state().workspace(owner).unwrap().work_root().unwrap();
                            WorkspaceMutations::for_workspace(root, &work, owner).unwrap()
                                .protect_directory(&FolderRelativePath::root(), false).unwrap();
                        }
                        continue;
                    }
                    assert!(window.state.preview.borrow().notice().unwrap().ends_with("캡션을 바꿨습니다."));
                    assert_eq!(stamp().revision, before.revision + 1, "{ext}");
                    let (original, edited) = match offset {
                        40 => ("Nested 🍎proof", "Nested 🍎proofx"),
                        50 => ("Nested 🍎proof", "Nested 🍎proo"),
                        60 => ("과일 표 🍎 설명서", "과일 표 🍎 설명서용"),
                        70 => ("과일 표 🍎 설명서", "과일 표 🍎 설명"),
                        80 => ("Nested proof", "Nested proofx"),
                        90 => ("Nested proof", "Nested proo"),
                        100 => ("과일 표 설명서", "과일 표 설명서용"),
                        _ => ("Nested proof", "Nested porof"),
                    };
                    for (step, command, expected) in [
                        ("edit", None, edited),
                        ("undo", Some(MenuCommand::Undo), original),
                        ("redo", Some(MenuCommand::Redo), edited),
                    ] {
                        if let Some(command) = command {
                            let revision = stamp().revision;
                            unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None); }
                            assert_eq!(stamp().revision, revision + 1);
                        }
                        let output = temp.path().join(format!("{step}-{side}.{ext}"));
                        window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let reopened = reader.open_file(output).unwrap();
                        let read = if end_edit && !hangul { reader.read_nested_top_caption_for_end_edit(reopened, 0, &address) }
                            else { reader.read_nested_table_caption(reopened, 0, &address) };
                        assert_eq!(read, Ok(expected));
                    }
                }
                exercised += 1;
            }
            assert_eq!(exercised, if plain_only { 2 } else { 23 });
            if plain_only {
                println!("N006: plain Hangul top caption, HWP/HWPX source preservation and edit/undo/redo");
            } else {
                println!("G018: HWP/HWPX vertical verdicts, empty undo for rejected requests, valid edit/undo/redo");
            }
            let hwnd = window.hwnd;
            drop(window);
            use windows::Win32::UI::WindowsAndMessaging::{IsWindow, PM_NOREMOVE};
            assert!(!unsafe { IsWindow(Some(hwnd)) }.as_bool());
            let mut quit = MSG::default();
            assert!(!unsafe { PeekMessageW(&mut quit, None, WM_QUIT, WM_QUIT, PM_NOREMOVE) }.as_bool());
            WORKSPACE.take();
        }
    }

    #[test]
    fn native_n006_reads_only_the_selected_nested_caption() {
        mod fixture {
            include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/nested_caption_audit_fixture.rs"));
        }
        on_test_desktop("N006NestedCaption", |_| {
            use jueony_editor_native::DocumentFormat;
            let temp = tempfile::tempdir().unwrap();
            let work = temp.path().join("workspaces");
            std::fs::create_dir(&work).unwrap();
            WorkspaceStore::open(&work).unwrap()
                .apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무".into() }).unwrap();
            WORKSPACE.set(Some(work));
            let mut reader = jueony_editor_native::open();
            let window = Window::create().unwrap();
            unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            for (side, format, ext) in [
                ("RIGHT", DocumentFormat::Hwp, "hwp"),
                ("RIGHT", DocumentFormat::Hwpx, "hwpx"),
                ("LEFT", DocumentFormat::Hwp, "hwp"),
                ("LEFT", DocumentFormat::Hwpx, "hwpx"),
                ("TOP", DocumentFormat::Hwp, "hwp"),
                ("TOP", DocumentFormat::Hwpx, "hwpx"),
                ("BOTTOM", DocumentFormat::Hwp, "hwp"),
                ("BOTTOM", DocumentFormat::Hwpx, "hwpx"),
            ] {
                let seed_bytes = if side == "RIGHT" {
                    fixture::nested_right_caption(0, false)
                } else {
                    fixture::nested_side_caption(side, 0, false)
                };
                let seed = reader.open_document(&seed_bytes).unwrap();
                let bytes = reader.encode_document(seed, format).unwrap();
                let file = temp.path().join(format!("caption-{side}.{ext}"));
                std::fs::write(&file, &bytes).unwrap();
                window.state.open_document_path(window.hwnd, file.clone());
                let (width, height) = window.state.document_viewport(window.hwnd).unwrap();
                let point = {
                    let preview = window.state.preview.borrow();
                    let rect = preview.page().unwrap().text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
                    let view = window.state.view.get().page(width, height, preview.sheet());
                    let pixels = f64::from(dpi(window.hwnd)) / 96.0;
                    let x = (f64::from(view.left) + (rect.x + rect.width / 2.0) * f64::from(view.zoom)) * pixels
                + f64::from(window.state.document_client_left(window.hwnd));
                    let y = (f64::from(view.top) + (rect.y + rect.height / 2.0) * f64::from(view.zoom)) * pixels;
                    LPARAM(((y.round() as isize + window.state.tab_height.get() as isize) << 16) | x.round() as isize)
                };
                unsafe {
                    SendMessageW(window.hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
                    SendMessageW(window.hwnd, WM_LBUTTONUP, None, Some(point));
                }
                assert!(window.state.preview.borrow().has_nested_read_selection(), "{ext}");
                let stamp = || window.state.preview.borrow().page_with_version().unwrap().0;
                let before = stamp();
                for timer in [6005, 6006] {
                    CAPTION_TRACE.set(false);
                    SHOWN.set(false);
                    unsafe {
                        assert_ne!(SetTimer(Some(window.hwnd), timer, 15, Some(drive)), 0);
                        SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(1700)), None);
                        let _ = KillTimer(Some(window.hwnd), timer);
                    }
                    assert!(CAPTION_TRACE.get(), "{side}/{ext} timer {timer}: caption was not offered");
                    assert_eq!(SHOWN.get(), timer == 6006, "{side}/{ext} timer {timer}");
                    assert_eq!(stamp(), before);
                    assert_eq!(std::fs::read(&file).unwrap(), bytes);
                }
            }
            use windows::Win32::UI::WindowsAndMessaging::{IsWindow, PM_NOREMOVE};
            let hwnd = window.hwnd;
            drop(window);
            assert!(!unsafe { IsWindow(Some(hwnd)) }.as_bool());
            let mut quit = MSG::default();
            assert!(!unsafe { PeekMessageW(&mut quit, None, WM_QUIT, WM_QUIT, PM_NOREMOVE) }.as_bool());
            WORKSPACE.take();
        });
    }

    #[test]
    fn native_n006_nested_cell_read_displays_only_after_confirmation() {
        on_test_desktop("N006NestedRead", |_| {
            let temp = tempfile::tempdir().unwrap();
            let work = temp.path().join("workspaces");
            std::fs::create_dir(&work).unwrap();
            let mut store = WorkspaceStore::open(&work).unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
            drop(store);
            let fixture = include_bytes!("../tests/fixtures/g132-nested-span.hwpx");
            let mut reader = jueony_editor_native::open();
            let seed = reader.open_document(fixture).unwrap();
            let hwp = reader.encode_document(seed, jueony_editor_native::DocumentFormat::Hwp).unwrap();
            WORKSPACE.set(Some(work));
            // Reuse one HWND for both input formats.
            let window = Window::create().unwrap();
            unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            let mut hwpx_address = None;
            for (ext, bytes) in [("hwpx", fixture.as_slice()), ("hwp", hwp.as_slice())] {
                let file = temp.path().join(format!("nested.{ext}"));
                std::fs::write(&file, bytes).unwrap();
                window.state.open_document_path(window.hwnd, file.clone());
                let (width, height) = window.state.document_viewport(window.hwnd).unwrap();
                let point = {
                    let preview = window.state.preview.borrow();
                    let rect = preview.page().unwrap().text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
                    let view = window.state.view.get().page(width, height, preview.sheet());
                    let pixels = f64::from(dpi(window.hwnd)) / 96.0;
                    let x = (f64::from(view.left) + (rect.x + rect.width / 2.0) * f64::from(view.zoom)) * pixels
                + f64::from(window.state.document_client_left(window.hwnd));
                    let y = (f64::from(view.top) + (rect.y + rect.height / 2.0) * f64::from(view.zoom)) * pixels;
                    LPARAM(((y.round() as isize + window.state.tab_height.get() as isize) << 16) | x.round() as isize)
                };
                unsafe {
                    SendMessageW(window.hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
                    SendMessageW(window.hwnd, WM_LBUTTONUP, None, Some(point));
                }
                assert!(window.state.preview.borrow().has_nested_read_selection());
                let stamp = || window.state.preview.borrow().page_with_version().unwrap().0;
                let original = stamp();
                let (workspace, thread) = WORKSPACE.with_borrow(|path| {
                    let session = WorkspaceSession::existing(path.clone()).unwrap().unwrap();
                    let (workspace, thread) = session.active_chat().unwrap();
                    (workspace.id(), thread)
                });
                let target = window.state.preview.borrow().capture_nested_table_read(workspace, thread).unwrap();
                let address = target.selected_address();
                assert_eq!(address.path.len(), 2);
                let reopened = reader.open_file(file.clone()).unwrap();
                assert_eq!(reader.nested_cell_text(reopened, address), Ok("왼쪽"));
                assert_eq!(window.state.preview.borrow().read_nested_table_target(&target, workspace, thread), Ok("왼쪽"));
                if ext == "hwpx" {
                    hwpx_address = Some(address.clone());
                } else {
                    assert_eq!(Some(address), hwpx_address.as_ref());
                }
                for timer in [6011, 6013, 6015, 6012] {
                    LOCATION.set(false);
                    CHANGED.set(false);
                    let before = stamp();
                    unsafe {
                        assert_ne!(SetTimer(Some(window.hwnd), timer, 15, Some(drive)), 0);
                        SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(1797)), None);
                        let _ = KillTimer(Some(window.hwnd), timer);
                    }
                    assert!(LOCATION.get(), "write {ext} timer {timer}");
                    assert_eq!(CHANGED.get(), matches!(timer, 6013 | 6015));
                    if timer == 6015 {
                        let mut permissions = std::fs::metadata(&file).unwrap().permissions();
                        assert!(permissions.readonly());
                        permissions.set_readonly(false);
                        std::fs::set_permissions(&file, permissions).unwrap();
                        assert_eq!(window.state.preview.borrow().notice(),
                            Some("원본이 바뀌었거나 읽기 전용이라 바꾸지 않았습니다."));
                        unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(crate::window::MenuCommand::Undo as usize)), None); }
                        assert_eq!(stamp(), before);
                        assert_eq!(std::fs::read(&file).unwrap(), bytes);
                    }
                    if timer == 6012 {
                        assert_eq!(stamp().revision, before.revision + 1);
                        let saved = temp.path().join(format!("changed.{ext}"));
                        window.state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
                        let version = reader.open_file(saved).unwrap();
                        assert_eq!(reader.nested_cell_text(version, address), Ok("가쪽 칸"));
                        assert_eq!(std::fs::read(&file).unwrap(), bytes);
                        unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(crate::window::MenuCommand::Undo as usize)), None); }
                        let undone = temp.path().join(format!("undone.{ext}"));
                        window.state.preview.borrow_mut().save_new_file(undone.clone()).unwrap();
                        let version = reader.open_file(undone).unwrap();
                        assert_eq!(reader.nested_cell_text(version, address), Ok("왼쪽"));
                    } else {
                        assert_eq!(stamp(), before);
                    }
                }
                window.state.open_document_path(window.hwnd, file.clone());
                unsafe {
                    SendMessageW(window.hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
                    SendMessageW(window.hwnd, WM_LBUTTONUP, None, Some(point));
                }
                let original = stamp();
                for timer in [6001, 6002, 6003, 6004] {
                    SHOWN.set(false);
                    LOCATION.set(false);
                    CHANGED.set(false);
                    unsafe {
                        assert_ne!(SetTimer(Some(window.hwnd), timer, 15, Some(drive)), 0);
                        SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(1700)), None);
                        let _ = KillTimer(Some(window.hwnd), timer);
                    }
                    assert!(LOCATION.get(), "{ext} timer {timer}");
                    assert_eq!(SHOWN.get(), timer == 6002);
                    assert_eq!(CHANGED.get(), timer >= 6003);
                    assert_eq!(stamp() == original, timer != 6004);
                }
                window.state.open_document_path(window.hwnd, file.clone());
                unsafe {
                    SendMessageW(window.hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
                    SendMessageW(window.hwnd, WM_LBUTTONUP, None, Some(point));
                }
                let before_replacement = stamp();
                LOCATION.set(false);
                CHANGED.set(false);
                unsafe {
                    assert_ne!(SetTimer(Some(window.hwnd), 6014, 15, Some(drive)), 0);
                    SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(1797)), None);
                    let _ = KillTimer(Some(window.hwnd), 6014);
                }
                assert!(LOCATION.get() && CHANGED.get(), "{ext} confirmation-time replacement");
                assert_eq!(stamp(), before_replacement);
                assert_eq!(window.state.preview.borrow().view_source(), Err(jueony_editor_native::FileError::ExternalChange));
                assert_eq!(window.state.preview.borrow_mut().save_file(), Err(jueony_editor_native::FileError::ExternalChange));
                assert_eq!(std::fs::read(file.with_extension(format!("{ext}.displaced"))).unwrap(), bytes);
                let version = reader.open_file(file.clone()).unwrap();
                assert_eq!(reader.nested_cell_text(version, address), Ok("왼쪽"));
                assert_eq!(std::fs::read(file).unwrap(), bytes);
            }
            use windows::Win32::UI::WindowsAndMessaging::{IsWindow, PM_NOREMOVE};
            let hwnd = window.hwnd;
            drop(window);
            assert!(!unsafe { IsWindow(Some(hwnd)) }.as_bool());
            let mut quit = MSG::default();
            assert!(!unsafe { PeekMessageW(&mut quit, None, WM_QUIT, WM_QUIT, PM_NOREMOVE) }.as_bool());
            WORKSPACE.take();
        });
    }
}
