//! Confirmation windows for reading or replacing a cell nested two or more tables deep.
//!
//! Both windows show the whole owner chain and the chain fingerprint before anything is read or
//! changed. The one-level commands (1700 and 1797) keep refusing these cells.

use windows::{Win32::Foundation::HWND, core::w};

use super::{nested_workspace_directory, show};
use super::super::{WindowState, WorkspaceSession};

impl WindowState {
    pub(in crate::window) fn confirm_deep_nested_read(&self, hwnd: HWND) {
        if self.file_prompt.get() || !self.document_read_input_ready() {
            return;
        }
        let directory = nested_workspace_directory();
        let live_scope = || {
            let session = WorkspaceSession::existing(directory.clone()).ok()??;
            let (workspace, thread) = session.active_chat()?;
            Some((workspace.id(), thread))
        };
        let Some((workspace, thread)) = live_scope() else {
            return self.set_notice(hwnd, "깊은 중첩 셀을 읽으려면 먼저 업무와 대화를 선택하세요.");
        };
        let tab = self.active_document_tab();
        let target = self.preview.borrow().capture_deep_nested_target(workspace, thread);
        let Ok(target) = target else {
            return self.set_notice(hwnd, "두 단계 이상 중첩된 표의 지원되는 셀 문단에 캐럿을 놓으세요.");
        };
        self.file_prompt.set(true);
        let accepted = show(hwnd, w!("깊은 중첩 셀 읽기 확인"), &target.description());
        if accepted {
            let text = live_scope().filter(|_| self.active_document_tab() == tab && self.document_read_input_ready())
                .and_then(|(workspace, thread)| {
                    let preview = self.preview.borrow();
                    preview.read_deep_nested_target(&target, workspace, thread).ok()
                        .filter(|text| !text.contains('\0') && text.chars().take(4001).count() <= 4000)
                        .map(str::to_owned)
                });
            match text {
                Some(text) => { show(hwnd, w!("깊은 중첩 셀 읽기 결과"), &text); }
                None => self.set_notice(hwnd, "업무·문서·선택이 바뀌었거나 표시할 수 없는 셀입니다."),
            }
        }
        self.end_document_read_modal();
    }

    pub(in crate::window) fn confirm_deep_nested_word(&self, hwnd: HWND) {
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
            return self.set_notice(hwnd, "깊은 중첩 셀을 바꾸려면 먼저 업무와 대화를 선택하세요.");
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
            writable_source(&preview).zip(preview.capture_deep_nested_target(workspace, thread).ok())
                .map(|(file, target)| (file, target, preview.preferred_format()))
        };
        let Some((file, target, format)) = prepared else {
            return self.set_notice(hwnd, "저장된 HWP 또는 HWPX 문서에서 두 단계 이상 중첩된 셀을 선택하세요.");
        };
        self.file_prompt.set(true);
        let input = crate::story_dialog::edit_single_line(hwnd, "깊은 중첩 셀 바꿀 문구",
            "셀 문단 전체를 바꿉니다. 문자·숫자·단어 사이 공백만 최대 64자.", "");
        let review = match input {
            Ok(Some(replacement)) => self.preview.borrow().review_deep_nested_word(target, workspace, thread, &replacement),
            Ok(None) | Err(_) => { self.file_prompt.set(false); return; }
        };
        let Ok(review) = review else {
            self.file_prompt.set(false);
            return self.set_notice(hwnd, "기존 문구와 새 문구에 문자·숫자와 단어 사이 공백 한 칸만 사용하세요. 최대 64자입니다.");
        };
        let summary = format!("파일: {}\n형식: {format:?}\n업무: {name}\n\n{}", file.0.display(), review.description());
        let approved = review.respond(show(hwnd, w!("깊은 중첩 셀 한 줄 바꾸기 확인"), &summary));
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
            match preview.apply_deep_nested_word(approved, workspace, thread) {
                Ok(()) => preview.show_notice("깊은 중첩 셀 문구를 바꿨습니다."),
                Err(_) => preview.show_notice("문서나 선택이 바뀌었거나 바꾸기를 지원하지 않습니다."),
            }
        });
    }
}
