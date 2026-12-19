//! 서식 keys in a 머리말/꼬리말 or note edit box: the box stays open while what was typed goes into
//! the document and the command runs on its block there. With nothing chosen the change waits for
//! the text typed next at the caret, as in the body.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jueony_editor_native::note_editing::BodyNoteKind;
use jueony_editor_native::text_format::{CharacterChange, FormatRequest};
use jueony_editor_native::{DocumentVersion, HeaderFooterKind};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{GW_OWNER, GetParent, GetWindow, SendMessageW, WM_APP};

use super::WindowState;
use crate::document_menu::MenuCommand;
use crate::preview::StoryBlockOwner;

/// The box's `edit` (LPARAM) asks its document's window to run the command (WPARAM) on its block.
pub(super) const BOX_FORMAT: u32 = WM_APP + 0x4A;

#[derive(Clone, Copy)]
pub(super) enum BoxStory {
    HeaderFooter(HeaderFooterKind),
    Note(BodyNoteKind),
}

/// A change waiting at byte `start` of the story for text typed there.
struct Pending {
    start: usize,
    change: CharacterChange,
}

/// One open box: the story as the document has it now.
pub(super) struct BoxSession {
    story: BoxStory,
    owner: Cell<StoryBlockOwner>,
    version: Cell<DocumentVersion>,
    text: RefCell<String>,
    pending: RefCell<Option<Pending>>,
}

thread_local! {
    static SESSION: RefCell<Option<Rc<BoxSession>>> = const { RefCell::new(None) };
}

impl BoxSession {
    pub(super) fn new(story: BoxStory, owner: StoryBlockOwner, version: DocumentVersion, text: &str) -> Rc<Self> {
        Rc::new(Self {
            story, owner: Cell::new(owner), version: Cell::new(version), text: RefCell::new(text.to_owned()), pending: RefCell::new(None),
        })
    }

    /// Shows the box with its 서식 keys working while it is open.
    pub(super) fn run<T>(self: &Rc<Self>, show: impl FnOnce() -> T) -> T {
        let outer = SESSION.with(|session| session.borrow_mut().replace(self.clone()));
        let shown = show();
        SESSION.with(|session| *session.borrow_mut() = outer);
        shown
    }
}

/// Whether the open box runs 서식 commands without closing.
pub(crate) fn formats_open_box() -> bool {
    SESSION.with(|session| session.borrow().is_some())
}

/// Runs `command` on the block of `edit`, which is in the open box `window`.
pub(crate) fn format_in_box(window: HWND, edit: HWND, command: MenuCommand) {
    if let Ok(owner) = unsafe { GetWindow(window, GW_OWNER) } {
        unsafe { SendMessageW(owner, BOX_FORMAT, Some(WPARAM(command as usize)), Some(LPARAM(edit.0 as isize))) };
    }
}

fn units_of(text: &str, byte: usize) -> usize {
    text[..byte].encode_utf16().count()
}

/// The byte of `text` that `units` UTF-16 units of the box's text (its lines ending in CR LF) reach.
fn byte_at(shown: &str, units: usize) -> usize {
    let (mut seen, mut byte) = (0, 0);
    for ch in shown.chars() {
        if seen >= units {
            break;
        }
        seen += ch.len_utf16();
        if ch != '\r' {
            byte += ch.len_utf8();
        }
    }
    byte
}

impl WindowState {
    fn recapture_box(&self, session: &BoxSession) -> bool {
        let Ok(preview) = self.preview.try_borrow() else { return false };
        let found = match session.story {
            BoxStory::HeaderFooter(kind) => preview.header_footer_for_edit(kind).ok().flatten()
                .map(|(version, address, text)| (version, StoryBlockOwner::HeaderFooter(address), text)),
            BoxStory::Note(kind) => preview.body_note_for_edit(kind).ok().flatten()
                .map(|(version, address, text)| (version, StoryBlockOwner::Note(address), text)),
        };
        let Some((version, owner, text)) = found else { return false };
        session.version.set(version);
        session.owner.set(owner);
        *session.text.borrow_mut() = text;
        true
    }

    /// Puts what the box holds into the document, and a waiting change on the text typed at it.
    fn commit_box(&self, session: &BoxSession, text: &str) -> bool {
        let before = session.text.borrow().clone();
        if before == text {
            return true;
        }
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return false };
        let applied = match session.owner.get() {
            StoryBlockOwner::HeaderFooter(address) => preview.apply_header_footer_text(session.version.get(), address, &before, text),
            StoryBlockOwner::Note(address) => preview.apply_body_note_text(session.version.get(), address, &before, text),
            StoryBlockOwner::TextBox(_) => return false,
        };
        drop(preview);
        if applied.is_err() || !self.recapture_box(session) {
            return false;
        }
        let Some(Pending { start, change }) = session.pending.borrow_mut().take() else { return true };
        // Only text typed right at the caret takes the change.
        let added = text.len().checked_sub(before.len()).filter(|added| *added > 0);
        let typed = added.map(|added| start..start + added).filter(|typed| {
            text.get(..typed.start) == before.get(..start) && text.get(typed.end..) == before.get(start..) && text.is_char_boundary(typed.end)
        });
        if let Some(typed) = typed {
            let Ok(mut preview) = self.preview.try_borrow_mut() else { return false };
            preview.remember_story_block(session.owner.get(), text, (units_of(text, typed.start), units_of(text, typed.end)));
            if let Ok(target) = preview.format_target() {
                let _ = preview.apply_format(&FormatRequest::characters(target, change));
            }
            drop(preview);
            return self.recapture_box(session);
        }
        true
    }

    /// [`BOX_FORMAT`]: the command runs on the box's block in the document; the box keeps its text,
    /// its block and the keyboard.
    pub(super) fn format_from_box(&self, hwnd: HWND, command: WPARAM, edit: LPARAM) {
        let Some(session) = SESSION.with(|session| session.borrow().clone()) else { return };
        let Some(command) = MenuCommand::from_window_message(command, LPARAM(0)) else { return };
        let edit = HWND(edit.0 as *mut core::ffi::c_void);
        let Ok(window) = (unsafe { GetParent(edit) }) else { return };
        let (shown, (start, end)) = crate::edit_box_conversion::text_and_block(edit);
        let text = shown.replace('\r', "");
        let (start, end) = (byte_at(&shown, start.min(end)), byte_at(&shown, start.max(end)));
        if !self.commit_box(&session, &text) {
            return self.set_notice(hwnd, "편집 창의 내용을 문서에 넣지 못해 서식을 바꾸지 않았습니다.");
        }
        if start == end {
            self.pend_box_change(&session, &text, start, command);
            self.refresh_file_view(hwnd);
            return;
        }
        if let Ok(mut preview) = self.preview.try_borrow_mut() {
            preview.remember_story_block(session.owner.get(), &text, (units_of(&text, start), units_of(&text, end)));
        }
        // A 모양 dialog opens over the document window, so the box waits for it.
        let _ = unsafe { EnableWindow(window, false) };
        self.menu_command(hwnd, WPARAM(command as usize), LPARAM(0));
        let _ = unsafe { EnableWindow(hwnd, false) };
        let _ = unsafe { EnableWindow(window, true) };
        self.recapture_box(&session);
        self.refresh_file_view(hwnd);
        let _ = unsafe { SetFocus(Some(edit)) };
    }

    /// 진하게, 기울임, 밑줄 and 글자 크기 at a bare caret: kept for the text typed next there.
    fn pend_box_change(&self, session: &BoxSession, text: &str, at: usize, command: MenuCommand) {
        let beside = text[..at].char_indices().next_back().map(|(byte, _)| byte..at)
            .or_else(|| text[at..].chars().next().map(|ch| at..at + ch.len_utf8()));
        let look = beside.and_then(|beside| {
            let mut preview = self.preview.try_borrow_mut().ok()?;
            preview.remember_story_block(session.owner.get(), text, (units_of(text, beside.start), units_of(text, beside.end)));
            preview.format_look().ok()
        });
        let mut pending = session.pending.borrow_mut();
        let mut change = pending.take().filter(|pending| pending.start == at).map(|pending| pending.change).unwrap_or_default();
        let toggled = |waiting: Option<bool>, now: Option<bool>| Some(!waiting.or(now).unwrap_or(false));
        match command {
            MenuCommand::Bold => change.bold = toggled(change.bold, look.as_ref().map(|look| look.bold)),
            MenuCommand::Italic => change.italic = toggled(change.italic, look.as_ref().map(|look| look.italic)),
            MenuCommand::Underline => change.underline = toggled(change.underline, look.as_ref().map(|look| look.underline)),
            MenuCommand::BodySizeLarger => change.size_step += 100,
            MenuCommand::BodySizeSmaller => change.size_step -= 100,
            _ => {}
        }
        *pending = (change != CharacterChange::default()).then_some(Pending { start: at, change });
    }

    /// After the box closed with `edited`: a change still waiting goes on what was typed, and the
    /// story's version and text are as the box's 서식 commands left them.
    pub(super) fn finish_box_format(&self, hwnd: HWND, session: &BoxSession, edited: Option<&str>) -> (DocumentVersion, String) {
        let waiting = session.pending.borrow().is_some();
        if let Some(edited) = edited.filter(|_| waiting) {
            if self.commit_box(session, edited) {
                self.refresh_file_view(hwnd);
            }
        }
        (session.version.get(), session.text.borrow().clone())
    }
}
