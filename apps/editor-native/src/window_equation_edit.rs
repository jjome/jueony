//! 수식 편집기 in the window: a new equation at the caret anywhere text goes, and 고치기 and 지우기
//! on the chosen equation or the one beside the caret, whatever program made it.
use super::*;

const TOO_LONG: &str = "16384바이트 안의 수식 스크립트를 입력하세요.";

fn usable(script: &str) -> bool {
    !script.trim().is_empty() && script.len() <= 16_384
}

/// The script as the equation keeps it: its lines joined by a blank, as a line end means nothing.
fn stored(script: &str) -> String {
    script.replace("\r\n", "\n").replace(['\r', '\n'], " ")
}

impl WindowState {
    fn equation_change_ready(&self, hwnd: HWND) -> bool {
        if self.active_document_allows_cell_edit() && !self.tsf_is_composing() {
            return true;
        }
        self.set_notice(hwnd, "현재 문서의 수식을 편집할 수 없습니다.");
        false
    }

    /// 수식 고치기 (`delete` false) or 수식 지우기.
    pub(super) fn change_selected_equation(&self, hwnd: HWND, delete: bool) {
        if !self.equation_change_ready(hwnd) || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some(target) = self.preview.borrow().equation_target() else {
            return self.set_notice(hwnd, "고칠 수식을 누르거나 수식 옆에 캐럿을 놓으세요.");
        };
        let tab = self.active_document_tab();
        let epoch = self.manual_model_tab_epoch.get();
        let script = if delete {
            None
        } else {
            match crate::equation_editor::edit(hwnd, &target.script).map(|script| stored(&script)) {
                None => return,
                Some(script) if script == target.script => return,
                Some(script) if usable(&script) => Some(script),
                Some(_) => return self.set_notice(hwnd, TOO_LONG),
            }
        };
        if self.active_document_tab() != tab || self.manual_model_tab_epoch.get() != epoch || !self.equation_change_ready(hwnd) {
            return self.set_notice(hwnd, "선택한 수식이나 원본이 바뀌었습니다.");
        }
        let result = self.preview.borrow_mut().change_equation(&target, script.as_deref());
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "이 수식은 고칠 수 없습니다. 보호된 개체인지 확인하세요."),
        }
    }

    /// Ctrl+N,M: 수식 편집기, then the equation at the caret.
    pub(super) fn insert_equation(&self, hwnd: HWND) {
        if self.rectangle_caret.get().is_some() || self.group_text_highlight.borrow().is_some() {
            return self.set_notice(hwnd, "현재 편집 상태에서는 수식을 넣을 수 없습니다.");
        }
        if !self.equation_change_ready(hwnd) || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some((version, place, byte)) = self.preview.borrow().equation_place() else {
            return self.set_notice(hwnd, "수식을 넣을 본문, 표 칸이나 글상자에 캐럿을 놓으세요.");
        };
        self.insert_equation_into(hwnd, version, place, byte);
    }

    fn insert_equation_into(
        &self, hwnd: HWND, version: jueony_editor_native::DocumentVersion, place: jueony_editor_native::CommentParagraph, byte: usize,
    ) {
        let tab = self.active_document_tab();
        let epoch = self.manual_model_tab_epoch.get();
        let Some(script) = crate::equation_editor::edit(hwnd, "").map(|script| stored(&script)) else { return };
        if !usable(&script) {
            return self.set_notice(hwnd, TOO_LONG);
        }
        if self.active_document_tab() != tab || self.manual_model_tab_epoch.get() != epoch || !self.equation_change_ready(hwnd) {
            return self.set_notice(hwnd, "수식을 넣을 문서나 위치가 바뀌었습니다.");
        }
        let result = self.preview.borrow_mut().insert_equation_at(version, place, byte, &script);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "현재 위치에 이 수식을 넣을 수 없습니다."),
        }
    }

    /// The 수식 item of a 머리말/꼬리말 or 각주/미주 box, asked for at `units` (UTF-16) of `text`, its
    /// paragraph `story` as the box shows it. False when the box asked for something else.
    pub(super) fn equation_from_box(
        &self, hwnd: HWND, story: jueony_editor_native::StoryParagraph, text: &str, units: (usize, usize),
    ) -> bool {
        use crate::edit_box_conversion::{BoxComment, box_comment_target, take_equation_request};
        if !take_equation_request() {
            return false;
        }
        let Some(BoxComment::Insert(byte)) = box_comment_target(text, units) else {
            self.set_notice(hwnd, "블록을 잡은 동안에는 수식을 넣을 수 없습니다.");
            return true;
        };
        let version = self.preview.borrow().document_version();
        let place = jueony_editor_native::CommentParagraph::Story(story);
        // An equation right at the caret is opened; otherwise a new one goes in.
        let beside = self.preview.borrow().equation_beside(&place, byte);
        if let Some(target) = beside {
            let Some(script) = crate::equation_editor::edit(hwnd, &target.script).map(|script| stored(&script)) else { return true };
            if script != target.script && usable(&script) {
                let result = self.preview.borrow_mut().change_equation(&target, Some(&script));
                if result.is_ok() {
                    self.refresh_file_view(hwnd);
                } else {
                    self.set_notice(hwnd, "이 수식은 고칠 수 없습니다.");
                }
            }
            return true;
        }
        self.insert_equation_into(hwnd, version, place, byte);
        true
    }

    /// 두 번 누르기 on a chosen equation opens 수식 편집기; false when none is chosen.
    pub(super) fn double_click_equation(&self, hwnd: HWND) -> bool {
        let chosen = self.preview.try_borrow().ok().and_then(|preview| preview.selected_object())
            .is_some_and(|object| object.kind == jueony_editor_native::PageObjectKind::Equation);
        if !chosen {
            return false;
        }
        self.cancel_text_drag(hwnd);
        // After the click's own message, so the pointer is released before the editor opens.
        let _ = unsafe {
            windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                Some(hwnd), windows::Win32::UI::WindowsAndMessaging::WM_COMMAND, WPARAM(MenuCommand::EditEquation as usize), LPARAM(0),
            )
        };
        true
    }
}
