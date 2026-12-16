//! 숨은 설명's editing screen. Hangul 2024 opens it from 고치기 on a 숨은 설명 (12-15, 12-17): the
//! comment's paragraphs take the body's place under a `<<숨은 설명>>` heading, with a 숨은 설명
//! tab holding 숨은 설명 지우기 and 닫기 (Shift+Esc), and the caret before the first letter.
//! There they are edited as the body is: letters, 글자·문단 모양, tables and pictures. Leaving
//! puts the caret back in the body at the comment.
//!
//! Jueony shows the comment's paragraphs as a document of their own in the window, in place of
//! the document, which waits aside; on 닫기 what the screen holds goes back into the comment as
//! one undo step of the document (Hangul makes each keystroke one). Saving, printing, closing
//! or showing another document closes the screen first, as 닫기 does.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;

use jueony_editor_native::ModifyTarget;

use super::document_tab_session::TabDocument;
use super::{FileCommand, WindowState};
use crate::preview::Preview;

/// What the screen says while it is open (Hangul's heading and tab).
pub(super) const SCREEN_NOTICE: &str = "<<숨은 설명>> 편집 화면입니다. 닫기는 Shift+Esc 또는 입력 > 숨은 설명 닫기, 숨은 설명 지우기는 입력 > 숨은 설명 지우기입니다.";

/// The document waiting while its 숨은 설명 is edited, and that comment.
pub(super) struct HiddenCommentScreen {
    body: TabDocument,
    target: ModifyTarget,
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

    /// 고치기 on a 숨은 설명: its editing screen takes the document's place. False when it could
    /// not open (the caller may fall back to the comment's text window).
    pub(super) fn open_hidden_comment_screen(&self, hwnd: HWND, target: ModifyTarget) -> bool {
        if self.hidden_comment_screen_open() {
            self.set_notice(hwnd, "숨은 설명 편집 화면에서는 다른 숨은 설명을 고칠 수 없습니다. 먼저 숨은 설명을 닫으세요.");
            return true;
        }
        let story = self.preview.borrow().hidden_comment_story(target);
        let Ok(mut screen) = story.and_then(|story| Preview::new_hidden_comment_screen(&story)) else {
            return false;
        };
        if self.tab_change_blocked(hwnd) || !self.drain_tsf(hwnd, true) {
            return true;
        }
        screen.show_notice(SCREEN_NOTICE);
        self.persist_document_view_before_transition(hwnd);
        let body = self.exchange_tab(TabDocument { preview: screen, view: self.view.get(), recovery: None, document_view: None });
        *self.hidden_comment_screen.borrow_mut() = Some(HiddenCommentScreen { body, target });
        self.show_screen_change(hwnd);
        true
    }

    /// 닫기 (Shift+Esc): what the screen holds goes into the comment as one undo step and the
    /// document comes back with the caret at the comment. False when no screen is open or it
    /// cannot close now.
    pub(super) fn close_hidden_comment_screen(&self, hwnd: HWND) -> bool {
        let Some((target, story)) = self.leave_hidden_comment_screen(hwnd) else { return false };
        let result = match story {
            Ok(Some(story)) => self.preview.borrow_mut().set_hidden_comment_story(target, &story),
            Ok(None) => {
                self.preview.borrow_mut().place_body_caret(target.at);
                Ok(())
            }
            Err(error) => Err(error),
        };
        if result.is_err() {
            self.preview.borrow_mut().place_body_caret(target.at);
            self.set_notice(hwnd, "숨은 설명 편집 화면의 내용을 숨은 설명에 넣지 못했습니다. 숨은 설명은 그대로입니다.");
        }
        self.show_screen_change(hwnd);
        true
    }

    /// 숨은 설명 지우기 on the screen: it closes and the comment goes with all it holds, as one undo
    /// step.
    pub(super) fn delete_hidden_comment_from_screen(&self, hwnd: HWND) {
        let Some((target, _)) = self.leave_hidden_comment_screen(hwnd) else {
            return self.set_notice(hwnd, "숨은 설명 편집 화면이 열려 있지 않습니다.");
        };
        self.preview.borrow_mut().place_body_caret(target.at);
        self.show_screen_change(hwnd);
        self.delete_marked_control(hwnd, target);
    }

    /// Before the document is saved, printed or closed or another is shown, an open screen
    /// closes as 닫기 does. False when it is still open.
    pub(super) fn finish_hidden_comment_screen(&self, hwnd: HWND) -> bool {
        !self.hidden_comment_screen_open() || self.close_hidden_comment_screen(hwnd)
    }

    /// The document back in the window, with the comment and what the screen holds now (none
    /// when nothing changed there).
    #[allow(clippy::type_complexity)]
    fn leave_hidden_comment_screen(&self, hwnd: HWND) -> Option<(ModifyTarget, Result<Option<Vec<u8>>, jueony_editor_native::DocumentError>)> {
        if !self.hidden_comment_screen.try_borrow().is_ok_and(|screen| screen.is_some()) || !self.drain_tsf(hwnd, true) {
            return None;
        }
        let HiddenCommentScreen { body, target } = self.hidden_comment_screen.borrow_mut().take()?;
        let story = self.preview.borrow().hidden_comment_screen_story();
        let _screen = self.exchange_tab(body);
        Some((target, story))
    }

    fn show_screen_change(&self, hwnd: HWND) {
        self.publish_accessible_page(None);
        self.clear_tsf_viewport();
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        let _ = unsafe { SetFocus(Some(hwnd)) };
        self.refresh_file_view(hwnd);
    }
}
