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
//! step on the screen, then what followed in the document. Jueony keeps the screens it closed
//! (the last `KEPT_SCREENS`), each by the number of the step its 닫기 made, which stays the same
//! through undo and redo, so every screen comes back when undo or redo reaches its step whatever
//! was done around it:
//! undoing the 닫기 step opens it again and undoes its last step there, and undo on a screen with
//! nothing left to undo closes it and goes on in the document, keeping the screen's redo steps.
//! Redo there redoes the document's step, then opens the kept screen and redoes its steps; on a
//! screen with nothing left to redo whose content is what the document's next step puts in, the
//! screen closes and the document's redo goes on.
//!
//! Inside the screen Hangul's `Comment` puts a 숨은 설명 into the comment being edited (12-17), and
//! 머리말/꼬리말 and 각주/미주 being edited take one too. Jueony opens the inner comment's screen over
//! the outer one, which waits as the document does and comes back on 닫기; its undo and redo go
//! through the inner screen the same way. A 머리말/꼬리말 or 각주/미주 box offers 숨은 설명 in its
//! context menu (the menus cannot be reached while it is open): the box applies, the comment goes
//! in at its caret and its screen opens. Hangul's caret comes back into the header or note after
//! `CloseEx` (12-18), so 닫기 of a screen opened from such a box opens the box again with its caret
//! right after the comment's mark.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;

use jueony_editor_native::{HiddenCommentAddress, ModifyTarget};

use super::document_tab_session::TabDocument;
use super::window_story_screens::{is_comment, screen_notice};
use super::{FileCommand, WindowState};
use crate::document_menu::MenuCommand;
use crate::preview::Preview;

/// How many closed screens are kept for undo and redo.
const KEPT_SCREENS: usize = 12;

/// What the screen says while it is open (Hangul's heading and tab).
pub(super) const SCREEN_NOTICE: &str = "<<숨은 설명>> 편집 화면입니다. 닫기는 Shift+Esc 또는 숨은 설명 탭의 닫기, 숨은 설명 지우기는 숨은 설명 탭의 숨은 설명 지우기입니다.";

/// The document waiting while its 숨은 설명 is edited, and that comment.
pub(super) struct HiddenCommentScreen {
    pub(super) body: TabDocument,
    pub(super) target: HiddenCommentAddress,
    /// The 닫기 step under the screen that put what was edited here in, when the screen was opened
    /// again by undoing it.
    redo: Option<ClosingStep>,
    /// The screen of the comment this one is in, waiting under it (Hangul 2024 puts a 숨은 설명
    /// inside the one being edited, 12-17); `body` is then that screen's document.
    pub(super) outer: Option<Box<HiddenCommentScreen>>,
    /// Opened from a 머리말/꼬리말 or 각주/미주 box: 닫기 opens that box again with the caret right
    /// after the comment, as Hangul's caret goes back into the header or note (12-18).
    from_box: bool,
}

impl HiddenCommentScreen {
    fn document_mut(&mut self) -> &mut TabDocument {
        match &mut self.outer {
            Some(outer) => outer.document_mut(),
            None => &mut self.body,
        }
    }

    /// The document's recovery job, out of it while the screens are read.
    pub(super) fn take_recovery(&mut self) -> Option<crate::auto_recovery::AutoRecovery> {
        self.document_mut().recovery.take()
    }

    pub(super) fn put_recovery(&mut self, recovery: crate::auto_recovery::AutoRecovery) {
        self.document_mut().recovery = Some(recovery);
    }
}

/// A 닫기 step: its number in the document's history (or the outer screen's), and the step the
/// screen's own history stood at when it closed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct ClosingStep {
    step: u64,
    screen_at: u64,
}

/// A screen that was closed with what was edited there put into the comment: undoing that step
/// opens it again (Hangul 2024 undoes the screen's steps on the screen).
pub(super) struct ClosedHiddenCommentScreen {
    screen: TabDocument,
    target: HiddenCommentAddress,
    closing: ClosingStep,
}

/// A screen left as it opened but keeping its redo steps: redo goes back through the document's
/// steps and then into it (Hangul 2024's redo, 12-17).
pub(super) struct LeftHiddenCommentScreen {
    screen: TabDocument,
    target: HiddenCommentAddress,
    redo: Option<ClosingStep>,
    /// Where the history under it stood, and the step redo would have done there.
    place: (u64, Option<u64>),
}

fn keep<T>(kept: &mut Vec<T>, screen: T) {
    if kept.len() >= KEPT_SCREENS {
        kept.remove(0);
    }
    kept.push(screen);
}

/// Whether undo on a screen goes on in the document: nothing is left to undo there, so the
/// screen is as it opened (Hangul's undo is the document's, so it leaves the screen).
pub(super) fn screen_undo_leaves(can_undo: bool) -> bool {
    !can_undo
}

/// What redo does on a screen with nothing left to redo there: closes it and goes on with the
/// redo under it when the screen stands where its 닫기 step took it from (`now`) and that step is
/// the next one (`next`).
pub(super) fn screen_redo_leaves(can_redo: bool, now: u64, next: Option<u64>, redo: Option<ClosingStep>) -> bool {
    !can_redo && redo.is_some_and(|redo| redo.screen_at == now && Some(redo.step) == next)
}

/// Whether a comment in `paragraph` is edited in a box Jueony opens for it (a 머리말/꼬리말 or a
/// 각주/미주, which Hangul edits on the page): its screen's 닫기 goes back into that box.
pub(super) fn box_story(paragraph: &jueony_editor_native::CommentParagraph) -> bool {
    use jueony_editor_native::{CommentParagraph, StoryParagraph};
    matches!(paragraph, CommentParagraph::Story(StoryParagraph::HeaderFooter { .. } | StoryParagraph::Note(_)))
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
        | FileCommand::BusinessTemplates | FileCommand::SectionMasterLine | FileCommand::SectionMasterPosition
        | FileCommand::HeaderFooterDialog | FileCommand::EditStory(_) | FileCommand::CreateStory(_) | FileCommand::DeleteStory(_)
        | FileCommand::CompareBody)
}

/// Commands that work on the whole document, saving, sending or rewriting it: what is open on a
/// screen goes into the document first.
pub(super) fn needs_whole_document(command: MenuCommand) -> bool {
    use MenuCommand as M;
    matches!(command,
        M::SendLetter | M::SendBrowser | M::SendWebFolder
        | M::SaveHangul97 | M::SavePhoneCopy | M::SavePasswordCopy | M::SaveHwpSumCopy | M::SaveDistribution | M::EditDistribution
        | M::ChangeDistributionPassword | M::ChangeDocumentPassword | M::ConvertPdf | M::ConvertPictures | M::SavePagesAsPictures
        | M::CurrentDocumentHistory | M::DocumentVersions | M::CompareDocuments | M::PrivacyProtect | M::PrivacyRelease
        | M::XmlFormCreate | M::XmlDocumentOpen | M::XmlDocumentSave | M::BrailleDocument | M::DaisySave | M::MakeMailMerge
        | M::SaveNotes | M::ConvertFootnotes | M::ConvertEndnotes | M::ExchangeNotes | M::NoteShape | M::MakeContents
        | M::RefreshContents | M::RefreshAllContents | M::SaveAllPictures)
}

impl WindowState {
    pub(super) fn hidden_comment_screen_open(&self) -> bool {
        self.hidden_comment_screen.try_borrow().map_or(true, |screen| screen.is_some())
    }

    /// Whether the screen shown is a 숨은 설명's (its tab is there then).
    pub(super) fn hidden_comment_shown(&self) -> bool {
        self.hidden_comment_screen.try_borrow().is_ok_and(|screen| screen.as_ref().is_some_and(|screen| is_comment(&screen.target)))
    }

    /// What the screen shown edits.
    pub(super) fn shown_screen_target(&self) -> Option<HiddenCommentAddress> {
        self.hidden_comment_screen.try_borrow().ok()?.as_ref().map(|screen| screen.target.clone())
    }

    /// What the outermost open screen edits: the one right over the document.
    pub(super) fn outermost_screen_target(&self) -> Option<HiddenCommentAddress> {
        let screen = self.hidden_comment_screen.try_borrow().ok()?;
        let mut screen = screen.as_ref()?;
        while let Some(outer) = &screen.outer {
            screen = outer;
        }
        Some(screen.target.clone())
    }

    /// Reads the document itself, which waits aside while a screen is open.
    pub(super) fn waiting_document<T>(&self, read: impl FnOnce(&Preview) -> T) -> Option<T> {
        let screen = self.hidden_comment_screen.try_borrow().ok()?;
        let Some(mut screen) = screen.as_ref() else {
            return self.preview.try_borrow().ok().map(|preview| read(&preview));
        };
        while let Some(outer) = &screen.outer {
            screen = outer;
        }
        Some(read(&screen.body.preview))
    }


    /// 입력 > 주석 > 숨은 설명 (Hangul 2024's `Comment`): a new, empty 숨은 설명 at the caret (the
    /// body, a table cell, a nested cell, the end of a chosen merged cell or a chosen text box) as
    /// one undo step, opened on its editing screen. On a screen it goes into the comment being
    /// edited, as Hangul puts one there (12-17), and its screen opens over that one.
    pub(super) fn insert_hidden_comment(&self, hwnd: HWND) {
        if !self.drain_tsf(hwnd, true) {
            return;
        }
        let placed = self.preview.borrow_mut().insert_hidden_comment_here();
        self.open_new_hidden_comment(hwnd, placed);
    }

    /// 숨은 설명 asked for from a 머리말/꼬리말 or 각주/미주 box after it applied (Hangul 2024 puts one
    /// at the caret in a header or a note being edited, 12-17): `text` is what the box held (a mark
    /// for each 글자 겹치기 and 숨은 설명 there) and `units` its block in UTF-16. At the caret a new
    /// comment goes into the story paragraph and its screen opens; a comment's mark chosen opens
    /// that comment's screen.
    pub(super) fn hidden_comment_from_box(
        &self, hwnd: HWND, story: jueony_editor_native::StoryParagraph, text: &str, units: (usize, usize),
    ) {
        use crate::edit_box_conversion::BoxComment;
        if self.equation_from_box(hwnd, story, text, units) {
            return;
        }
        let paragraph = jueony_editor_native::CommentParagraph::Story(story);
        match crate::edit_box_conversion::box_comment_target(text, units) {
            Some(BoxComment::Insert(byte)) => {
                let placed = self.preview.borrow_mut().insert_hidden_comment_in_story(paragraph, byte);
                self.open_new_hidden_comment(hwnd, placed);
            }
            Some(BoxComment::Open(index)) => {
                let found = self.preview.borrow().hidden_comments_of(&paragraph).into_iter().nth(index);
                let Some((byte, control)) = found else {
                    return self.set_notice(hwnd, "이 숨은 설명은 열 수 없습니다.");
                };
                if !self.open_hidden_comment_screen_at(hwnd, HiddenCommentAddress { paragraph, control, byte }) {
                    self.set_notice(hwnd, "이 숨은 설명의 편집 화면을 열 수 없습니다.");
                }
            }
            None => self.set_notice(hwnd, "블록을 잡은 동안에는 숨은 설명을 넣을 수 없습니다."),
        }
        // Its 닫기 goes back into the box.
        if let Ok(mut screen) = self.hidden_comment_screen.try_borrow_mut() {
            if let Some(screen) = screen.as_mut().filter(|screen| screen.outer.is_none() && box_story(&screen.target.paragraph)) {
                screen.from_box = true;
            }
        }
    }

    /// 닫기 asked for (숨은 설명 탭's 닫기, Shift+Esc): [`Self::close_hidden_comment_screen`], and a
    /// screen opened from a 머리말/꼬리말 or 각주/미주 box opens that box again with the caret right
    /// after the comment (Hangul 2024, 12-18: after `CloseEx` the caret stands right after it in
    /// the header or note, list 2, para 1, pos 9 for one in a second paragraph). False when no
    /// screen is open or it cannot close now.
    pub(super) fn close_hidden_comment_screen_asked(&self, hwnd: HWND) -> bool {
        let back = self.hidden_comment_screen.try_borrow().ok()
            .and_then(|screen| screen.as_ref().filter(|screen| screen.from_box && screen.outer.is_none()).map(|screen| screen.target.clone()));
        if !self.close_hidden_comment_screen(hwnd) {
            return false;
        }
        if let Some(target) = back {
            if !self.hidden_comment_screen_open() && self.preview.borrow().hidden_comment_exists(&target) {
                self.return_to_comment_box(hwnd, &target);
            }
        }
        true
    }

    /// The 머리말/꼬리말 or 각주/미주 box holding `comment`, opened again with the caret right after
    /// its mark. Nothing when the shown page or the caret no longer reaches that story.
    fn return_to_comment_box(&self, hwnd: HWND, comment: &HiddenCommentAddress) {
        use jueony_editor_native::{CommentParagraph, StoryParagraph};
        let order = self.preview.borrow().hidden_comments_of(&comment.paragraph).iter().position(|&(_, control)| control == comment.control);
        match comment.paragraph {
            CommentParagraph::Story(StoryParagraph::HeaderFooter { owner, paragraph }) => {
                let marked = self.preview.borrow().overlap_header_footer_for_edit(owner.kind);
                let Some((_, found, text)) = marked.filter(|(_, found, _)| *found == owner) else { return };
                let caret = crate::edit_box_conversion::box_caret_after_comment(&text, paragraph, order, comment.byte);
                self.edit_overlap_header_footer(hwnd, owner.kind, caret);
            }
            CommentParagraph::Story(StoryParagraph::Note(note)) => {
                let marked = self.preview.borrow().marked_note_for_edit(note.kind);
                let Some(marked) = marked.filter(|(_, found, _)| found.anchor == note.anchor && found.control == note.control) else { return };
                let caret = crate::edit_box_conversion::box_caret_after_comment(&marked.2, note.paragraph, order, comment.byte);
                self.edit_marked_body_note(hwnd, note.kind, marked, caret);
            }
            _ => {}
        }
    }

    /// The screen of a comment just put in (or the notice that it could not go in).
    pub(super) fn open_new_hidden_comment(&self, hwnd: HWND, placed: Result<HiddenCommentAddress, jueony_editor_native::DocumentError>) {
        match placed {
            Ok(target) => {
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

    /// 고치기 on a 숨은 설명 anywhere: its editing screen takes the document's place (on a screen,
    /// that screen's place: the comment is inside the one edited there). False when it could not
    /// open.
    pub(super) fn open_hidden_comment_screen_at(&self, hwnd: HWND, target: HiddenCommentAddress) -> bool {
        let story = self.preview.borrow().hidden_comment_story_of(&target);
        let Ok(screen) = story.and_then(|story| Preview::new_hidden_comment_screen(&story)) else {
            return false;
        };
        self.show_story_screen(hwnd, screen, target);
        true
    }

    /// `screen`, the editing screen of `target`, takes the document's place. False when the
    /// document has to stay for now.
    pub(super) fn show_story_screen(&self, hwnd: HWND, screen: Preview, target: HiddenCommentAddress) -> bool {
        // The screen is a document of its own, which the limits of a 배포용 문서 would not reach.
        if self.preview.borrow().protection().distribution.is_some() {
            self.set_notice(hwnd, "배포용 문서의 내용은 편집 화면으로 열 수 없습니다. 쪽에서 읽으세요.");
            return false;
        }
        if self.tab_change_blocked(hwnd) || !self.drain_tsf(hwnd, true) {
            return false;
        }
        self.enter_hidden_comment_screen(hwnd, TabDocument { preview: screen, view: self.view.get(), recovery: None, document_view: None }, target, None);
        self.show_screen_change(hwnd);
        true
    }

    fn enter_hidden_comment_screen(&self, hwnd: HWND, mut screen: TabDocument, target: HiddenCommentAddress, redo: Option<ClosingStep>) {
        screen.preview.show_notice(screen_notice(&target));
        let (labels, active) = self.document_tab_labels();
        if let Some(label) = labels.into_iter().nth(active) {
            screen.preview.set_screen_label(label);
        }
        let comment = is_comment(&target);
        self.persist_document_view_before_transition(hwnd);
        let body = self.exchange_tab(screen);
        let outer = self.hidden_comment_screen.borrow_mut().take().map(Box::new);
        *self.hidden_comment_screen.borrow_mut() = Some(HiddenCommentScreen { body, target, redo, outer, from_box: false });
        self.show_hidden_comment_tab(comment);
    }

    /// 닫기 (Shift+Esc): what the screen holds goes into the comment as one undo step and the
    /// document (or the screen it is in) comes back with the caret at the comment. False when no
    /// screen is open or it cannot close now.
    pub(super) fn close_hidden_comment_screen(&self, hwnd: HWND) -> bool {
        let Some((target, story, screen, redo)) = self.leave_hidden_comment_screen(hwnd) else { return false };
        let (screen_at, place) = (screen.preview.history_place().0, self.preview.borrow().history_place());
        if let Some(closing) = redo.filter(|redo| redo.screen_at == screen_at && Some(redo.step) == place.1) {
            // Just what the undone 닫기 step puts in: redoing it keeps the steps after it.
            self.preview.borrow_mut().restore_history(true);
            let version = self.preview.borrow().document_version();
            self.preview.borrow_mut().return_to_hidden_comment(&target, version);
            keep(&mut self.hidden_comment_closed.borrow_mut(), ClosedHiddenCommentScreen { screen, target, closing });
            self.show_screen_change(hwnd);
            return true;
        }
        let result = match story {
            Ok(Some(story)) => self.preview.borrow_mut().set_hidden_comment_story_of(&target, &story).map(|()| true),
            Ok(None) => {
                let version = self.preview.borrow().document_version();
                self.preview.borrow_mut().return_to_hidden_comment(&target, version);
                Ok(false)
            }
            Err(error) => Err(error),
        };
        match result {
            Ok(true) => {
                let closing = ClosingStep { step: self.preview.borrow().history_place().0, screen_at };
                keep(&mut self.hidden_comment_closed.borrow_mut(), ClosedHiddenCommentScreen { screen, target, closing });
            }
            // Every change there was undone: redo goes back into it.
            Ok(false) if screen.preview.history_menu_availability().1 => {
                keep(&mut self.hidden_comment_left.borrow_mut(), LeftHiddenCommentScreen { screen, target, redo, place });
            }
            Ok(false) => {}
            Err(_) => {
                let version = self.preview.borrow().document_version();
                self.preview.borrow_mut().return_to_hidden_comment(&target, version);
                self.set_notice(hwnd, if is_comment(&target) {
                    "숨은 설명 편집 화면의 내용을 숨은 설명에 넣지 못했습니다. 숨은 설명은 그대로입니다."
                } else {
                    "편집 화면의 내용을 문서에 넣지 못했습니다. 바탕쪽·머리말·꼬리말·주석·글상자는 그대로입니다."
                });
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
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, if is_comment(target) { "이 숨은 설명은 지울 수 없습니다." } else { "이 머리말·꼬리말·주석은 지울 수 없습니다." }),
        }
    }

    /// Before the document is saved, printed or closed or another is shown, every open screen
    /// closes as 닫기 does, the innermost first. False when one is still open.
    pub(super) fn finish_hidden_comment_screen(&self, hwnd: HWND) -> bool {
        while self.hidden_comment_screen_open() {
            if !self.close_hidden_comment_screen(hwnd) {
                return false;
            }
        }
        true
    }

    /// The kept screen whose 닫기 is the step undo would take back now.
    fn closed_screen_here(&self) -> Option<usize> {
        let (step, _) = self.preview.try_borrow().ok()?.history_place();
        self.hidden_comment_closed.try_borrow().ok()?.iter().rposition(|closed| closed.closing.step == step)
    }

    /// The kept screen redo goes into now, rather than doing the step after it.
    fn left_screen_here(&self) -> Option<usize> {
        let place = self.preview.try_borrow().ok()?.history_place();
        self.hidden_comment_left.try_borrow().ok()?.iter().rposition(|left| left.place == place)
    }

    /// 되돌리기 where 숨은 설명's editing screen has a part (Hangul 2024, 12-17): right after a 닫기
    /// that changed the comment, the screen opens again and its last step is undone there; on a
    /// screen with nothing left to undo it closes, keeping its redo steps, and the document's (or
    /// the outer screen's) undo goes on. True when the undo was done here.
    pub(super) fn undo_through_hidden_comment(&self, hwnd: HWND) -> bool {
        if self.closed_screen_here().is_none() {
            return self.undo_leaving_hidden_comment(hwnd);
        }
        if self.tab_change_blocked(hwnd) || !self.drain_tsf(hwnd, true) {
            return true;
        }
        // What was being written may have become a step of its own after the 닫기.
        let Some(index) = self.closed_screen_here() else { return false };
        let closed = self.hidden_comment_closed.borrow_mut().remove(index);
        // The 닫기 step goes first: the comment is as it was before the screen's changes.
        self.preview.borrow_mut().restore_history(false);
        let undone = self.preview.try_borrow().is_ok_and(|preview| {
            preview.history_place().0 != closed.closing.step && preview.hidden_comment_exists(&closed.target)
        });
        if !undone {
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.refresh_file_view(hwnd);
            return true;
        }
        let notice = screen_notice(&closed.target);
        self.enter_hidden_comment_screen(hwnd, closed.screen, closed.target, Some(closed.closing));
        {
            let mut screen = self.preview.borrow_mut();
            screen.restore_history(false);
            screen.show_notice(notice);
        }
        self.show_screen_change(hwnd);
        true
    }

    /// Undo on a screen with nothing left to undo there: it closes as it is and the undo goes on
    /// under it. True when the undo was done here.
    fn undo_leaving_hidden_comment(&self, hwnd: HWND) -> bool {
        if !self.hidden_comment_screen.try_borrow().is_ok_and(|screen| screen.is_some()) {
            return false;
        }
        let leaves = self.preview.try_borrow().is_ok_and(|screen| screen_undo_leaves(screen.history_menu_availability().0));
        if !leaves {
            return false;
        }
        // The screen's own undo is used up: it closes as it is and the document's undo goes
        // on; a screen that cannot close now takes the undo with nothing done.
        let Some((target, story, screen, redo)) = self.leave_hidden_comment_screen(hwnd) else { return true };
        if let Ok(Some(story)) = story {
            // Steps older than the history holds were changes too: they go in as 닫기 would put
            // them, and the next undo takes them back together.
            if self.preview.borrow_mut().set_hidden_comment_story_of(&target, &story).is_ok() {
                let closing = ClosingStep { step: self.preview.borrow().history_place().0, screen_at: screen.preview.history_place().0 };
                keep(&mut self.hidden_comment_closed.borrow_mut(), ClosedHiddenCommentScreen { screen, target, closing });
                self.undo_under_screen(hwnd);
                return true;
            }
        } else if screen.preview.history_menu_availability().1 {
            let place = self.preview.borrow().history_place();
            keep(&mut self.hidden_comment_left.borrow_mut(), LeftHiddenCommentScreen { screen, target, redo, place });
        }
        // Closing another screen may be the step before this one opened.
        if self.closed_screen_here().is_some() {
            return self.undo_through_hidden_comment(hwnd);
        }
        self.undo_under_screen(hwnd);
        true
    }

    fn undo_under_screen(&self, hwnd: HWND) {
        self.run_edit_key(hwnd, |preview| preview.restore_history(false));
        self.show_screen_change(hwnd);
    }

    /// 다시 실행 where 숨은 설명's editing screen has a part (Hangul 2024, 12-17: redo puts the
    /// comment back with the caret after it, then redoes each step on the screen, then what
    /// followed in the document). True when the redo was done here.
    pub(super) fn redo_through_hidden_comment(&self, hwnd: HWND) -> bool {
        if self.left_screen_here().is_none() {
            if self.redo_leaving_hidden_comment(hwnd) {
                return true;
            }
            let before = self.preview.borrow().history_place().0;
            self.run_edit_key(hwnd, |preview| preview.restore_history(true));
            // Where the step brings back what a kept screen edits, the caret goes beside it.
            let redone = self.preview.borrow().history_place().0 != before;
            let target = self.left_screen_here().filter(|_| redone)
                .and_then(|index| self.hidden_comment_left.borrow().get(index).map(|left| left.target.clone()));
            if let Some(target) = target {
                let version = self.preview.borrow().document_version();
                self.preview.borrow_mut().return_to_hidden_comment(&target, version);
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            return true;
        }
        if self.tab_change_blocked(hwnd) || !self.drain_tsf(hwnd, true) {
            return true;
        }
        // What was being written may have become a step, which leaves nothing to redo.
        let Some(index) = self.left_screen_here() else { return true };
        let left = self.hidden_comment_left.borrow_mut().remove(index);
        if !self.preview.borrow().hidden_comment_exists(&left.target) {
            return false;
        }
        let notice = screen_notice(&left.target);
        self.enter_hidden_comment_screen(hwnd, left.screen, left.target, left.redo);
        {
            let mut screen = self.preview.borrow_mut();
            screen.restore_history(true);
            screen.show_notice(notice);
        }
        self.show_screen_change(hwnd);
        true
    }

    /// Redo on a screen with nothing left to redo there whose content is what the next step under
    /// it puts in: the screen closes and that step is redone under it, so the steps after it can
    /// follow. True when the redo was done here.
    fn redo_leaving_hidden_comment(&self, hwnd: HWND) -> bool {
        if !self.hidden_comment_screen.try_borrow().is_ok_and(|screen| screen.is_some()) {
            return false;
        }
        let Ok((can_redo, now)) = self.preview.try_borrow().map(|screen| (screen.history_menu_availability().1, screen.history_place().0)) else {
            return false;
        };
        let leaves = self.hidden_comment_screen.try_borrow().is_ok_and(|screen| screen.as_ref().is_some_and(|screen| {
            screen_redo_leaves(can_redo, now, screen.body.preview.history_place().1, screen.redo)
        }));
        if !leaves {
            return false;
        }
        let Some((target, _, screen, redo)) = self.leave_hidden_comment_screen(hwnd) else { return true };
        self.run_edit_key(hwnd, |preview| preview.restore_history(true));
        let version = self.preview.borrow().document_version();
        self.preview.borrow_mut().return_to_hidden_comment(&target, version);
        if let Some(closing) = redo {
            keep(&mut self.hidden_comment_closed.borrow_mut(), ClosedHiddenCommentScreen { screen, target, closing });
        }
        self.show_screen_change(hwnd);
        true
    }

    /// The document (or the screen this one is in) back in the window, with the comment, what the
    /// screen holds now (none when nothing changed there), the screen itself and what the next
    /// redo under it puts in.
    #[allow(clippy::type_complexity)]
    fn leave_hidden_comment_screen(
        &self, hwnd: HWND,
    ) -> Option<(HiddenCommentAddress, Result<Option<Vec<u8>>, jueony_editor_native::DocumentError>, TabDocument, Option<ClosingStep>)> {
        if !self.hidden_comment_screen.try_borrow().is_ok_and(|screen| screen.is_some()) || !self.drain_tsf(hwnd, true) {
            return None;
        }
        let HiddenCommentScreen { body, target, redo, outer, .. } = self.hidden_comment_screen.borrow_mut().take()?;
        let story = self.preview.borrow().hidden_comment_screen_story();
        let screen = self.exchange_tab(body);
        let nested = outer.as_ref().map(|outer| (screen_notice(&outer.target), is_comment(&outer.target)));
        *self.hidden_comment_screen.borrow_mut() = outer.map(|outer| *outer);
        if let Some((notice, comment)) = nested {
            // The outer screen is back with its notice and tab.
            self.preview.borrow_mut().show_notice(notice);
            self.show_hidden_comment_tab(comment);
        } else {
            self.show_hidden_comment_tab(false);
        }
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
    /// the document only when the screen stands where its 닫기 took it from and that 닫기 is the
    /// document's next step (12-17).
    #[test]
    fn screen_redo_leaves_only_where_the_document_step_puts_the_comment() {
        let closing = Some(super::ClosingStep { step: 7, screen_at: 5 });
        assert!(!super::screen_redo_leaves(true, 5, Some(7), closing));
        assert!(super::screen_redo_leaves(false, 5, Some(7), closing));
        assert!(!super::screen_redo_leaves(false, 4, Some(7), closing));
        assert!(!super::screen_redo_leaves(false, 5, Some(8), closing));
        assert!(!super::screen_redo_leaves(false, 5, None, closing));
        assert!(!super::screen_redo_leaves(false, 5, Some(7), None));
    }

    /// Only a 머리말/꼬리말 or 각주/미주 comment's screen goes back into a box on 닫기 (12-18); a
    /// cell's or the body's caret comes back by itself.
    #[test]
    fn only_header_and_note_comments_go_back_into_a_box() {
        use jueony_editor_native::{
            CellParagraph, CommentParagraph, HeaderFooterAddress, HeaderFooterKind, HeaderFooterPages, Paragraph,
            StoryParagraph, TableAddress, note_editing::{BodyNoteAddress, BodyNoteKind},
        };
        let anchor = Paragraph { section: 0, index: 0 };
        let owner = HeaderFooterAddress { anchor, control: 0, kind: HeaderFooterKind::Header, pages: HeaderFooterPages::All };
        assert!(super::box_story(&CommentParagraph::Story(StoryParagraph::HeaderFooter { owner, paragraph: 1 })));
        let note = BodyNoteAddress { anchor, control: 0, paragraph: 0, kind: BodyNoteKind::Footnote };
        assert!(super::box_story(&CommentParagraph::Story(StoryParagraph::Note(note))));
        let table = TableAddress { anchor, control: 0 };
        assert!(!super::box_story(&CommentParagraph::Story(StoryParagraph::Cell(CellParagraph { table, row: 0, column: 0, paragraph: 0 }))));
        assert!(!super::box_story(&CommentParagraph::Body(anchor)));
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
