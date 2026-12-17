//! 숨은 설명's editing screen. Hangul 2024 opens it from 고치기 on a 숨은 설명 and from 입력 >
//! 주석 > 숨은 설명, which puts a new, empty one at the caret first (12-15, 12-17): the comment's
//! paragraphs take the body's place under a `<<숨은 설명>>` heading, with a 숨은 설명 tab leading
//! the tab row that holds 숨은 설명 지우기 and 닫기 (Shift+Esc), and the caret before the first
//! letter. There they are edited as the body is: letters, 글자·문단 모양, tables and pictures.
//! Leaving puts the caret back at the comment. Hangul puts comments in table cells (merged ones
//! and cells of tables inside cells too), 머리말/꼬리말 and notes the same way (12-17).
//!
//! Jueony shows the comment's paragraphs as a document of their own in the window, in place of
//! the document, which waits aside; on 닫기 what the screen holds goes back into the comment as
//! one undo step of the document. Saving, printing, closing or showing another document closes
//! the screen first, as 닫기 does.
//!
//! Undo and redo (Hangul 2024, 12-17): Hangul undoes what was done on the screen one step at a
//! time (a run of typing is one step) and goes back into the screen to do it; past the first step
//! there it leaves the screen and undoes what came before (for a new comment, putting it in).
//! Redo goes the same way forward: putting the comment in (the caret right after it), then each
//! step on the screen, then what followed in the document. Jueony keeps the screen it closed:
//! undoing the 닫기 step opens it again and undoes its last step there, and undo on a screen with
//! nothing left to undo closes it and goes on in the document, keeping the screen's redo steps.
//! Redo there redoes the document's step, then opens the kept screen and redoes its steps; on a
//! screen with nothing left to redo whose content is what the document's next step puts in, the
//! screen closes and the document's redo goes on.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;

use jueony_editor_native::{DocumentVersion, HiddenCommentAddress, ModifyTarget};

use super::document_tab_session::TabDocument;
use super::{FileCommand, WindowState};
use crate::document_tabs::DocumentTabId;
use crate::preview::Preview;

/// What the screen says while it is open (Hangul's heading and tab).
pub(super) const SCREEN_NOTICE: &str = "<<숨은 설명>> 편집 화면입니다. 닫기는 Shift+Esc 또는 숨은 설명 탭의 닫기, 숨은 설명 지우기는 숨은 설명 탭의 숨은 설명 지우기입니다.";

/// The document waiting while its 숨은 설명 is edited, and that comment.
pub(super) struct HiddenCommentScreen {
    body: TabDocument,
    target: HiddenCommentAddress,
    /// What the document's next redo step puts into the comment, when the screen was opened
    /// again by undoing a 닫기: redoing every step there brings it back to this.
    redo: Option<Vec<u8>>,
}

/// A screen that was closed with what was edited there put into the comment: undoing that step
/// opens it again (Hangul 2024 undoes the screen's steps on the screen).
pub(super) struct ClosedHiddenCommentScreen {
    screen: TabDocument,
    target: HiddenCommentAddress,
    /// The document tab and the version the 닫기 step made, and what it put in.
    tab: Option<DocumentTabId>,
    version: DocumentVersion,
    story: Vec<u8>,
}

/// A screen that undo left with nothing left to undo there, keeping its redo steps: redo goes
/// back through the document's step and then into it (Hangul 2024's redo, 12-17).
pub(super) struct LeftHiddenCommentScreen {
    screen: TabDocument,
    target: HiddenCommentAddress,
    redo: Option<Vec<u8>>,
    tab: Option<DocumentTabId>,
    /// The document's version after the undo (or after the redo that came next).
    version: DocumentVersion,
    /// Whether the document's undone step is still to be redone before the screen opens.
    document_step: bool,
}

/// Whether undo on a screen goes on in the document: nothing is left to undo there, so the
/// screen is as it opened (Hangul's undo is the document's, so it leaves the screen).
pub(super) fn screen_undo_leaves(can_undo: bool) -> bool {
    !can_undo
}

/// What redo does on a screen with nothing left to redo there: closes it and goes on with the
/// document's redo when what it holds is what that step puts in (`now` against `redo`).
pub(super) fn screen_redo_leaves(can_redo: bool, now: Option<&[u8]>, redo: Option<&[u8]>) -> bool {
    !can_redo && now.is_some() && now == redo
}

/// File commands that leave the screen first: they save, print or close the document, or show
/// another one.
pub(super) fn leaves_screen(command: &FileCommand) -> bool {
    matches!(command,
        FileCommand::New | FileCommand::Open | FileCommand::NewTab | FileCommand::OpenInNewTab | FileCommand::CloseTab
        | FileCommand::OpenRecent(_) | FileCommand::Save | FileCommand::SaveNew | FileCommand::SavePasswordCopy
        | FileCommand::ExportReviewBundle | FileCommand::OpenReviewBundle | FileCommand::OpenReviewBundleAttachment
        | FileCommand::ArchiveReviewBundle | FileCommand::ExportPdf | FileCommand::Print(_) | FileCommand::PrintFit
        | FileCommand::PrintOrdered(_) | FileCommand::PrintPreview | FileCommand::Recover | FileCommand::Close
        | FileCommand::ImportDocxCopy | FileCommand::ImportPdfCopy | FileCommand::ImportPdfOcrCopy
        | FileCommand::BusinessTemplates)
}

impl WindowState {
    pub(super) fn hidden_comment_screen_open(&self) -> bool {
        self.hidden_comment_screen.try_borrow().map_or(true, |screen| screen.is_some())
    }

    /// 입력 > 주석 > 숨은 설명 (Hangul 2024's `Comment`): a new, empty 숨은 설명 at the caret (the
    /// body, a table cell, a nested cell, the end of a chosen merged cell or a chosen text box) as
    /// one undo step, opened on its editing screen.
    pub(super) fn insert_hidden_comment(&self, hwnd: HWND) {
        if self.hidden_comment_screen_open() {
            return self.set_notice(hwnd, "숨은 설명 편집 화면에서는 숨은 설명을 넣을 수 없습니다. 먼저 숨은 설명을 닫으세요.");
        }
        if !self.drain_tsf(hwnd, true) {
            return;
        }
        let placed = self.preview.borrow_mut().insert_hidden_comment_here();
        self.open_new_hidden_comment(hwnd, placed);
    }

    /// The screen of a comment just put in (or the notice that it could not go in).
    pub(super) fn open_new_hidden_comment(&self, hwnd: HWND, placed: Result<HiddenCommentAddress, jueony_editor_native::DocumentError>) {
        match placed {
            Ok(target) => {
                self.forget_hidden_comment_screens();
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                if !self.open_hidden_comment_screen_at(hwnd, target) {
                    self.refresh_file_view(hwnd);
                    self.set_notice(hwnd, "숨은 설명을 넣었지만 편집 화면을 열 수 없습니다.");
                }
            }
            Err(_) => self.set_notice(hwnd, "이 위치에는 숨은 설명을 넣을 수 없습니다. 블록을 잡은 동안에는 넣을 수 없습니다."),
        }
    }

    /// 고치기 on a body 숨은 설명: its editing screen takes the document's place. False when it
    /// could not open (the caller may fall back to the comment's text window).
    pub(super) fn open_hidden_comment_screen(&self, hwnd: HWND, target: ModifyTarget) -> bool {
        self.open_hidden_comment_screen_at(hwnd, HiddenCommentAddress::of_body(&target))
    }

    /// 고치기 on a 숨은 설명 anywhere: its editing screen takes the document's place. False when
    /// it could not open.
    pub(super) fn open_hidden_comment_screen_at(&self, hwnd: HWND, target: HiddenCommentAddress) -> bool {
        if self.hidden_comment_screen_open() {
            self.set_notice(hwnd, "숨은 설명 편집 화면에서는 다른 숨은 설명을 고칠 수 없습니다. 먼저 숨은 설명을 닫으세요.");
            return true;
        }
        let story = self.preview.borrow().hidden_comment_story_of(&target);
        let Ok(screen) = story.and_then(|story| Preview::new_hidden_comment_screen(&story)) else {
            return false;
        };
        if self.tab_change_blocked(hwnd) || !self.drain_tsf(hwnd, true) {
            return true;
        }
        self.forget_hidden_comment_screens();
        self.enter_hidden_comment_screen(hwnd, TabDocument { preview: screen, view: self.view.get(), recovery: None, document_view: None }, target, None);
        self.show_screen_change(hwnd);
        true
    }

    fn enter_hidden_comment_screen(&self, hwnd: HWND, mut screen: TabDocument, target: HiddenCommentAddress, redo: Option<Vec<u8>>) {
        screen.preview.show_notice(SCREEN_NOTICE);
        self.persist_document_view_before_transition(hwnd);
        let body = self.exchange_tab(screen);
        *self.hidden_comment_screen.borrow_mut() = Some(HiddenCommentScreen { body, target, redo });
        self.show_hidden_comment_tab(true);
    }

    /// The kept screens no longer match the document's history.
    fn forget_hidden_comment_screens(&self) {
        if let Ok(mut closed) = self.hidden_comment_closed.try_borrow_mut() {
            *closed = None;
        }
        if let Ok(mut left) = self.hidden_comment_left.try_borrow_mut() {
            *left = None;
        }
    }

    /// 닫기 (Shift+Esc): what the screen holds goes into the comment as one undo step and the
    /// document comes back with the caret at the comment. False when no screen is open or it
    /// cannot close now.
    pub(super) fn close_hidden_comment_screen(&self, hwnd: HWND) -> bool {
        let Some((target, story, screen, _)) = self.leave_hidden_comment_screen(hwnd) else { return false };
        let result = match story {
            Ok(Some(story)) => self.preview.borrow_mut().set_hidden_comment_story_of(&target, &story).map(|()| Some(story)),
            Ok(None) => {
                let version = self.preview.borrow().document_version();
                self.preview.borrow_mut().return_to_hidden_comment(&target, version);
                Ok(None)
            }
            Err(error) => Err(error),
        };
        match result {
            Ok(Some(story)) => {
                let version = self.preview.borrow().document_version();
                *self.hidden_comment_closed.borrow_mut() = Some(ClosedHiddenCommentScreen { screen, target, tab: self.active_document_tab(), version, story });
            }
            Ok(None) => {}
            Err(_) => {
                let version = self.preview.borrow().document_version();
                self.preview.borrow_mut().return_to_hidden_comment(&target, version);
                self.set_notice(hwnd, "숨은 설명 편집 화면의 내용을 숨은 설명에 넣지 못했습니다. 숨은 설명은 그대로입니다.");
            }
        }
        self.show_screen_change(hwnd);
        true
    }

    /// 숨은 설명 지우기 on the screen: it closes and the comment goes with all it holds, as one undo
    /// step.
    pub(super) fn delete_hidden_comment_from_screen(&self, hwnd: HWND) {
        let Some((target, _, _, _)) = self.leave_hidden_comment_screen(hwnd) else {
            return self.set_notice(hwnd, "숨은 설명 편집 화면이 열려 있지 않습니다.");
        };
        self.show_screen_change(hwnd);
        self.delete_hidden_comment(hwnd, &target);
    }

    /// A 숨은 설명 anywhere taken away with what it holds, as one undo step (Delete on it, or 숨은
    /// 설명 지우기).
    pub(super) fn delete_hidden_comment(&self, hwnd: HWND, target: &HiddenCommentAddress) {
        let result = self.preview.borrow_mut().delete_hidden_comment_of(target);
        match result {
            Ok(()) => {
                self.forget_hidden_comment_screens();
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 숨은 설명은 지울 수 없습니다."),
        }
    }

    /// Before the document is saved, printed or closed or another is shown, an open screen
    /// closes as 닫기 does. False when it is still open.
    pub(super) fn finish_hidden_comment_screen(&self, hwnd: HWND) -> bool {
        !self.hidden_comment_screen_open() || self.close_hidden_comment_screen(hwnd)
    }

    /// 되돌리기 where 숨은 설명's editing screen has a part (Hangul 2024, 12-17): on a screen with
    /// nothing left to undo it closes, keeping its redo steps, and the document's undo goes on;
    /// right after a 닫기 that changed the comment, the screen opens again and its last step is
    /// undone there. True when the undo was done here.
    pub(super) fn undo_through_hidden_comment(&self, hwnd: HWND) -> bool {
        if self.hidden_comment_screen.try_borrow().is_ok_and(|screen| screen.is_some()) {
            let leaves = self.preview.try_borrow().is_ok_and(|screen| screen_undo_leaves(screen.history_menu_availability().0));
            if !leaves {
                return false;
            }
            // The screen's own undo is used up: it closes as it is and the document's undo goes
            // on; a screen that cannot close now takes the undo with nothing done.
            let Some((target, story, screen, redo)) = self.leave_hidden_comment_screen(hwnd) else { return true };
            if let Ok(Some(story)) = story {
                // Something was changed there after all: it goes in as 닫기 would.
                let _ = self.preview.borrow_mut().set_hidden_comment_story_of(&target, &story);
            }
            let keeps = screen.preview.history_menu_availability().1;
            self.run_edit_key(hwnd, |preview| preview.restore_history(false));
            if keeps {
                let version = self.preview.borrow().document_version();
                *self.hidden_comment_left.borrow_mut() = Some(LeftHiddenCommentScreen {
                    screen, target, redo, tab: self.active_document_tab(), version, document_step: true,
                });
            }
            self.show_screen_change(hwnd);
            return true;
        }
        let reopens = self.hidden_comment_closed.try_borrow().is_ok_and(|closed| closed.as_ref().is_some_and(|closed| {
            closed.tab == self.active_document_tab()
                && self.preview.try_borrow().is_ok_and(|preview| preview.document_version() == closed.version)
        }));
        if !reopens {
            return false;
        }
        if self.tab_change_blocked(hwnd) || !self.drain_tsf(hwnd, true) {
            return true;
        }
        let Some(closed) = self.hidden_comment_closed.borrow_mut().take() else { return false };
        // The 닫기 step goes first: the comment is as it was before the screen's changes.
        self.preview.borrow_mut().restore_history(false);
        let undone = self.preview.try_borrow().is_ok_and(|preview| {
            preview.document_version() != closed.version && preview.hidden_comment_exists(&closed.target)
        });
        if !undone {
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.refresh_file_view(hwnd);
            return true;
        }
        self.enter_hidden_comment_screen(hwnd, closed.screen, closed.target, Some(closed.story));
        {
            let mut screen = self.preview.borrow_mut();
            screen.restore_history(false);
            screen.show_notice(SCREEN_NOTICE);
        }
        self.show_screen_change(hwnd);
        true
    }

    /// 다시 실행 where 숨은 설명's editing screen has a part (Hangul 2024, 12-17: redo puts the
    /// comment back with the caret after it, then redoes each step on the screen, then what
    /// followed in the document). True when the redo was done here.
    pub(super) fn redo_through_hidden_comment(&self, hwnd: HWND) -> bool {
        if self.hidden_comment_screen.try_borrow().is_ok_and(|screen| screen.is_some()) {
            let (can_redo, now) = self.preview.try_borrow().map_or((true, None), |screen| {
                (screen.history_menu_availability().1, screen.hidden_comment_screen_story().ok().flatten())
            });
            let leaves = self.hidden_comment_screen.try_borrow().is_ok_and(|screen| screen.as_ref().is_some_and(|screen| {
                screen_redo_leaves(can_redo, now.as_deref(), screen.redo.as_deref())
            }));
            if !leaves {
                return false;
            }
            // The screen is where the document's next step leaves the comment: that step is
            // redone in the document instead, so the steps after it can follow.
            let Some((target, _, screen, _)) = self.leave_hidden_comment_screen(hwnd) else { return true };
            self.run_edit_key(hwnd, |preview| preview.restore_history(true));
            let version = self.preview.borrow().document_version();
            self.preview.borrow_mut().return_to_hidden_comment(&target, version);
            if let Some(story) = now {
                *self.hidden_comment_closed.borrow_mut() = Some(ClosedHiddenCommentScreen { screen, target, tab: self.active_document_tab(), version, story });
            }
            self.show_screen_change(hwnd);
            return true;
        }
        let matches = self.hidden_comment_left.try_borrow().is_ok_and(|left| left.as_ref().is_some_and(|left| {
            left.tab == self.active_document_tab()
                && self.preview.try_borrow().is_ok_and(|preview| preview.document_version() == left.version)
        }));
        if !matches {
            return false;
        }
        let document_step = self.hidden_comment_left.borrow().as_ref().is_some_and(|left| left.document_step);
        if document_step {
            // The document's step first: the comment comes back, the caret right after it.
            self.run_edit_key(hwnd, |preview| preview.restore_history(true));
            let version = self.preview.borrow().document_version();
            if let Some(left) = self.hidden_comment_left.borrow_mut().as_mut() {
                left.version = version;
                left.document_step = false;
                let target = left.target.clone();
                self.preview.borrow_mut().return_to_hidden_comment(&target, version);
            }
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.refresh_file_view(hwnd);
            return true;
        }
        if self.tab_change_blocked(hwnd) || !self.drain_tsf(hwnd, true) {
            return true;
        }
        let Some(left) = self.hidden_comment_left.borrow_mut().take() else { return false };
        if !self.preview.borrow().hidden_comment_exists(&left.target) {
            return false;
        }
        self.enter_hidden_comment_screen(hwnd, left.screen, left.target, left.redo);
        {
            let mut screen = self.preview.borrow_mut();
            screen.restore_history(true);
            screen.show_notice(SCREEN_NOTICE);
        }
        self.show_screen_change(hwnd);
        true
    }

    /// The document back in the window, with the comment, what the screen holds now (none when
    /// nothing changed there), the screen itself and what the document's next redo puts in.
    #[allow(clippy::type_complexity)]
    fn leave_hidden_comment_screen(
        &self, hwnd: HWND,
    ) -> Option<(HiddenCommentAddress, Result<Option<Vec<u8>>, jueony_editor_native::DocumentError>, TabDocument, Option<Vec<u8>>)> {
        if !self.hidden_comment_screen.try_borrow().is_ok_and(|screen| screen.is_some()) || !self.drain_tsf(hwnd, true) {
            return None;
        }
        let HiddenCommentScreen { body, target, redo } = self.hidden_comment_screen.borrow_mut().take()?;
        let story = self.preview.borrow().hidden_comment_screen_story();
        let screen = self.exchange_tab(body);
        self.show_hidden_comment_tab(false);
        Some((target, story, screen, redo))
    }

    fn show_screen_change(&self, hwnd: HWND) {
        self.publish_accessible_page(None);
        self.clear_tsf_viewport();
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        let _ = unsafe { SetFocus(Some(hwnd)) };
        self.refresh_file_view(hwnd);
    }
}

#[cfg(test)]
mod tests {
    /// Undo on the screen stays there while it has a step to undo; otherwise it leaves the
    /// screen and goes on in the document, as Hangul's undo does (12-17).
    #[test]
    fn screen_undo_leaves_only_when_nothing_is_left_there() {
        assert!(!super::screen_undo_leaves(true));
        assert!(super::screen_undo_leaves(false));
    }

    /// Redo on the screen stays there while it has a step to redo; with none left it goes on in
    /// the document only when the screen holds what the document's next step puts in (12-17).
    #[test]
    fn screen_redo_leaves_only_where_the_document_step_puts_the_comment() {
        let story: &[u8] = b"PK story";
        assert!(!super::screen_redo_leaves(true, Some(story), Some(story)));
        assert!(super::screen_redo_leaves(false, Some(story), Some(story)));
        assert!(!super::screen_redo_leaves(false, Some(story), Some(b"PK other")));
        assert!(!super::screen_redo_leaves(false, Some(story), None));
        assert!(!super::screen_redo_leaves(false, None, None));
    }

    /// 입력 > 주석 > 숨은 설명 has its own command id (4870) and reaches the window.
    #[test]
    fn insert_hidden_comment_is_a_menu_command() {
        use crate::document_menu::MenuCommand;
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        assert_eq!(MenuCommand::InsertHiddenComment as usize, 4870);
        assert_eq!(MenuCommand::from_window_message(WPARAM(4870), LPARAM(0)), Some(MenuCommand::InsertHiddenComment));
    }
}
