//! 각주 and 미주 edited where they stand on the page, as Hangul 2024 does: the caret goes into the
//! note under the text, the page stays as it is around it, and the body's letters, 글자·문단 모양,
//! tables, pictures and several paragraphs work there. A press on a note enters it; Shift+Esc or a
//! press outside it goes back to the text; 이전/다음 주석 goes to the note beside it.
//!
//! The note opens on a screen of its own as a 머리말 does (`window_story_screens`), and what was
//! edited goes back as one undo step whose undo goes on through the screen's steps. When the note
//! grows or shrinks the page behind it is laid out again and the note moves with it.

use std::cell::Cell;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

use jueony_editor_native::annotations::{ControlPlace, NoteView};
use jueony_editor_native::note_editing::BodyNoteKind;
use jueony_editor_native::{CommentParagraph, DocumentVersion, HiddenCommentAddress};

use super::{MK_CONTROL, MK_SHIFT, WindowState, invalidate};

pub(super) const NOTE_TIMER: usize = 0x4E53;
/// How long typing pauses before the page is laid out again around a note that changed its height.
const LEAST_WAIT: Duration = Duration::from_millis(200);
const MOST_WAIT: Duration = Duration::from_millis(4000);

thread_local! {
    /// The version of the note's screen whose height was looked at last.
    static MEASURED: Cell<Option<DocumentVersion>> = const { Cell::new(None) };
    /// A long document takes longer to lay out, so it waits longer.
    static WAIT: Cell<Duration> = const { Cell::new(LEAST_WAIT) };
}

impl WindowState {
    /// The 각주 or 미주 being edited on the page (also under a 숨은 설명's screen).
    pub(super) fn edited_note(&self) -> Option<HiddenCommentAddress> {
        self.outermost_screen_target().filter(|target| matches!(target.paragraph, CommentParagraph::Note(_)))
    }

    /// Edits the note at `place` on the page, closing the screen that is open first; the caret goes
    /// to the page point `at`, or after the note's number. False when it could not open.
    pub(super) fn open_note_screen(&self, hwnd: HWND, place: &ControlPlace, at: Option<(f64, f64)>) -> bool {
        if !self.finish_hidden_comment_screen(hwnd) || !self.active_document_allows_cell_edit() {
            return false;
        }
        let made = {
            let preview = self.preview.borrow();
            preview.note_at(place).and_then(|note| Some((note.byte, preview.new_note_screen(place).ok()?)))
        };
        let Some((byte, mut screen)) = made else { return false };
        if let Some((x, y)) = at {
            screen.place_caret_near(x, y);
        }
        let area = screen.story_backdrop().map(|backdrop| backdrop.area);
        if !self.show_story_screen(hwnd, screen, HiddenCommentAddress::of_note(place, byte)) {
            return false;
        }
        if let (Some([left, top, ..]), None) = (area, at) {
            // A note stands at the page's end, or on a page of its own.
            if let Some((width, height)) = self.document_viewport(hwnd) {
                let mut view = self.view.get();
                view.reveal_page_point(left, top, width, height, self.preview.borrow().sheet());
                self.view.set(view);
            }
        }
        self.refresh_file_view(hwnd);
        true
    }

    /// 각주/미주 편집 at the caret's mark, in the chosen text box or in the caret's table cell. False
    /// when there is no such note there or it cannot be edited on the page.
    pub(super) fn edit_note_here(&self, hwnd: HWND, kind: Option<BodyNoteKind>) -> bool {
        if self.edited_note().is_some() {
            return true;
        }
        let note = self.preview.borrow().note_for_screen(kind);
        note.is_some_and(|note| self.open_note_screen(hwnd, &note.place, None))
    }

    /// A press on the page: on a note it enters it, and from a note being edited one outside it
    /// goes back to the text first. False leaves the press to the text.
    pub(super) fn note_click(&self, hwnd: HWND, word: WPARAM, parameter: LPARAM) -> bool {
        if word.0 & (MK_CONTROL | MK_SHIFT) != 0 || self.file_prompt.get() || self.tsf_is_composing() {
            return false;
        }
        let Some((x, y)) = self.page_point(hwnd, parameter) else { return false };
        if self.hidden_comment_screen_open() {
            if self.hidden_comment_shown() || self.edited_note().is_none() {
                return false;
            }
            let backdrop = self.preview.borrow().story_backdrop();
            let Some(backdrop) = backdrop else { return false };
            let [left, top, right, bottom] = backdrop.area.map(f64::from);
            let end = bottom.max(top + self.preview.borrow().story_text_height().map_or(0.0, f64::from));
            // An object of the note may reach out of its room.
            let on_object = self.preview.borrow().object_drawn_at(x, y);
            if on_object || ((left - 4.0..right + 4.0).contains(&x) && (top - 2.0..end + 2.0).contains(&y)) {
                return false;
            }
            let view = self.view.get();
            if !self.close_hidden_comment_screen(hwnd) {
                return true;
            }
            self.view.set(view);
            self.preview.borrow_mut().turn_to_page(backdrop.page);
            self.sync_shown_page();
            self.refresh_file_view(hwnd);
        }
        let drawn = self.preview.borrow().note_drawn_at(x, y);
        let Some((place, _)) = drawn else { return false };
        let _ = unsafe { SetFocus(Some(hwnd)) };
        self.open_note_screen(hwnd, &place, Some((x, y)))
    }

    /// 이전/다음 주석 while a note is edited: the note beside it opens. False when none is edited.
    pub(super) fn step_edited_note(&self, hwnd: HWND, kind: Option<BodyNoteKind>, forward: bool) -> bool {
        let Some(current) = self.edited_note().and_then(|target| target.note()) else { return false };
        let next = self.waiting_document(|preview| preview.note_beside(&current, kind, forward)).flatten();
        match next {
            Some(note) => {
                if self.open_note_screen(hwnd, &note.place, None) {
                    self.set_notice(hwnd, format!("{} {}", note.marker, note.text.lines().next().unwrap_or_default()));
                } else {
                    self.set_notice(hwnd, "이 주석은 쪽 위에서 편집할 수 없습니다.");
                }
            }
            None => self.set_notice(hwnd, if forward { "마지막 주석입니다." } else { "첫 주석입니다." }),
        }
        true
    }

    /// For the 주석 commands used inside a note: it closes and is given as it stands then. None when
    /// no note is edited.
    pub(super) fn leave_edited_note(&self, hwnd: HWND) -> Option<NoteView> {
        let place = self.edited_note()?.note()?;
        if !self.finish_hidden_comment_screen(hwnd) {
            return None;
        }
        self.preview.borrow().note_at(&place)
    }

    /// After a paint: when the note being edited has become taller or shorter, the page behind it is
    /// laid out again once typing pauses.
    pub(super) fn follow_note_growth(&self, hwnd: HWND) {
        let Ok(preview) = self.preview.try_borrow() else { return };
        let Some(backdrop) = preview.story_backdrop().filter(|backdrop| backdrop.note.is_some()) else { return };
        let version = preview.document_version();
        if MEASURED.replace(Some(version)) == Some(version) {
            return;
        }
        if preview.story_text_height().is_some_and(|height| (height - backdrop.text_height).abs() > 0.5) {
            unsafe { SetTimer(Some(hwnd), NOTE_TIMER, WAIT.get().as_millis() as u32, None) };
        }
    }

    pub(super) fn settle_note_place(&self, hwnd: HWND) {
        if self.tsf_is_composing() || self.file_prompt.get() {
            // The timer goes on until the letter is finished.
            return;
        }
        let _ = unsafe { KillTimer(Some(hwnd), NOTE_TIMER) };
        let Some(place) = self.edited_note().and_then(|target| target.note()).filter(|_| !self.hidden_comment_shown()) else { return };
        let started = Instant::now();
        let (page, typed) = {
            let preview = self.preview.borrow();
            let Some(backdrop) = preview.story_backdrop() else { return };
            (backdrop.page, preview.hidden_comment_screen_story().ok().flatten())
        };
        let shown = self.waiting_document(|preview| preview.note_page_now(&place, page, typed.as_deref()).ok()).flatten();
        let moved = shown.is_some_and(|shown| self.preview.borrow_mut().move_note(shown).is_ok());
        WAIT.set((started.elapsed() * 2).clamp(LEAST_WAIT, MOST_WAIT));
        if moved {
            self.publish_accessible_page(None);
            self.clear_tsf_viewport();
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            invalidate(hwnd);
        }
    }
}

