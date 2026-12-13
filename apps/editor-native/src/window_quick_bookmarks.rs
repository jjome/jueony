//! 쉬운 책갈피 in the window: Ctrl+K,1~0 (위치 기억), Ctrl+Q,1~0 (기억된 위치로) and the marks
//! drawn at the start of marked paragraphs. The slots and their rules are in `quick_bookmarks.rs`.

use super::*;
use crate::profile_directory::{ProfileArea, ProfileDirectory};
use crate::quick_bookmarks::{QuickBookmarkHost, QuickBookmarks, Toggled, Went, go_to, slot_digit};
use jueony_editor_native::{DocumentSourceLocation, StoryPosition};

thread_local! {
    // The window thread's slots. `None` until used; `Some(None)` when no slot file exists yet,
    // so painting does not look for the profile folder every time.
    static QUICK_BOOKMARKS: RefCell<Option<Option<QuickBookmarks>>> = const { RefCell::new(None) };
}

/// Runs `action` on the slots. `create` makes the profile folder (Ctrl+K and Ctrl+Q); painting
/// only reads an existing one.
fn with_quick_bookmarks<R>(create: bool, action: impl FnOnce(&mut QuickBookmarks) -> R) -> Option<R> {
    QUICK_BOOKMARKS.with_borrow_mut(|cell| {
        if cell.as_ref().is_none_or(|known| known.is_none() && create) {
            let profile = ProfileDirectory::for_current_user(ProfileArea::QuickBookmarks).ok();
            let directory = profile.and_then(|profile| if create { profile.ensure().ok() } else { profile.existing().ok().flatten() });
            *cell = Some(directory.map(QuickBookmarks::new));
        }
        cell.as_mut().and_then(Option::as_mut).map(action)
    })
}

/// Ctrl+Q,n through the window: tabs, opening files and the caret.
struct WindowQuickHost<'a> {
    state: &'a WindowState,
    hwnd: HWND,
    destination: Option<BodyCaretRect>,
}

impl QuickBookmarkHost for WindowQuickHost<'_> {
    fn active_path(&self) -> Option<PathBuf> {
        self.state.preview.try_borrow().ok()?.file_path().map(Path::to_path_buf)
    }

    fn show_open_document(&mut self, path: &Path) -> bool {
        let tab = {
            let Ok(tabs) = self.state.tabs.try_borrow() else { return false };
            let Some(tabs) = tabs.as_ref() else { return false };
            let active = tabs.session.active();
            tabs.session.entries().iter().map(|entry| entry.id).filter(|id| *id != active).find(|id| {
                tabs.session.parked_preview(*id).and_then(Preview::file_path)
                    .is_some_and(|open| crate::quick_bookmarks::same_path(open, path))
            })
        };
        let Some(tab) = tab else { return false };
        self.state.request_tab(self.hwnd, tab);
        self.active_path().is_some_and(|active| crate::quick_bookmarks::same_path(&active, path))
    }

    fn open_document(&mut self, path: &Path) -> bool {
        if !path.is_file() || self.state.tab_change_blocked(self.hwnd) {
            return false;
        }
        let opened = if self.state.tabs.try_borrow().is_ok_and(|tabs| tabs.is_some()) {
            // A new tab, so the document being edited stays as it is.
            self.state.create_document_tab(self.hwnd, Some(path.to_path_buf())) && {
                self.state.record_recent_document(self.hwnd);
                true
            }
        } else if self.state.confirm_document_change(self.hwnd) {
            self.state.open_document_path(self.hwnd, path.to_path_buf());
            true
        } else {
            false
        };
        opened && self.active_path().is_some_and(|active| crate::quick_bookmarks::same_path(&active, path))
    }

    fn move_to_paragraph(&mut self, place: DocumentSourceLocation) -> bool {
        let Ok(mut preview) = self.state.preview.try_borrow_mut() else { return false };
        self.destination = preview.move_caret_to_story(StoryPosition { paragraph: place, byte: 0 });
        if self.destination.is_some() {
            self.state.sync_active_tsf(&mut preview);
        }
        self.destination.is_some()
    }
}

impl WindowState {
    /// Maps the marks of the shown document through its edits since they were last mapped.
    fn follow_quick_bookmarks(preview: &Preview, marks: &mut QuickBookmarks) {
        let _ = marks.follow(preview.file_path(), preview.document_version(), |since| preview.text_changes_since(since));
    }

    /// The marks to draw on the shown page: where each marked paragraph starts, and its key.
    pub(super) fn quick_bookmark_marks(&self, preview: &Preview) -> Vec<([f32; 3], char)> {
        let places = with_quick_bookmarks(false, |marks| {
            Self::follow_quick_bookmarks(preview, marks);
            let _ = marks.refresh();
            preview.file_path().map(|path| marks.marks_in(path)).unwrap_or_default()
        }).unwrap_or_default();
        if places.is_empty() {
            return Vec::new();
        }
        let places: Vec<_> = places.into_iter().map(|(place, slot)| (place, slot_digit(slot))).collect();
        preview.quick_mark_rects(&places)
    }

    /// Ctrl+K,n (위치 기억): marks the caret's paragraph in slot `slot`, or removes the mark when the
    /// slot already marks it.
    pub(super) fn toggle_quick_bookmark(&self, hwnd: HWND, slot: usize) {
        let digit = slot_digit(slot);
        let target = {
            let Ok(preview) = self.preview.try_borrow() else { return };
            match (preview.file_path(), preview.caret_history_mark()) {
                (None, _) => Err("저장한 문서에서만 위치를 기억할 수 있습니다. 먼저 문서를 저장하세요."),
                (_, None) => Err("본문이나 표 셀에 커서를 두고 위치를 기억하세요."),
                (Some(path), Some((version, position, _))) => {
                    let path = path.to_path_buf();
                    with_quick_bookmarks(true, |marks| {
                        Self::follow_quick_bookmarks(&preview, marks);
                        marks.toggle(slot, &path, position.paragraph, version)
                    }).ok_or("쉬운 책갈피를 저장할 폴더를 사용할 수 없습니다.")
                }
            }
        };
        match target {
            Err(message) => self.set_notice(hwnd, message),
            Ok(Err(_)) => self.set_notice(hwnd, "쉬운 책갈피 목록을 읽거나 저장하지 못했습니다."),
            Ok(Ok(Toggled::Removed)) => self.set_notice(hwnd, format!("기억한 위치 {digit}을(를) 지웠습니다.")),
            Ok(Ok(_)) => self.set_notice(hwnd, format!("이 문단을 위치 {digit}(으)로 기억했습니다. Ctrl+Q,{digit}로 돌아옵니다.")),
        }
        invalidate(hwnd);
    }

    /// Ctrl+Q,n (기억된 위치로): the start of the paragraph slot `slot` marks, opening its
    /// document first when it is not open.
    pub(super) fn go_quick_bookmark(&self, hwnd: HWND, slot: usize) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let digit = slot_digit(slot);
        let slots = {
            let Ok(preview) = self.preview.try_borrow() else { return };
            with_quick_bookmarks(true, |marks| {
                Self::follow_quick_bookmarks(&preview, marks);
                marks.refresh().map(|()| marks.slots().clone())
            })
        };
        let slots = match slots {
            Some(Ok(slots)) => slots,
            Some(Err(_)) => return self.set_notice(hwnd, "쉬운 책갈피 목록을 읽지 못했습니다."),
            None => return self.set_notice(hwnd, "쉬운 책갈피를 저장할 폴더를 사용할 수 없습니다."),
        };
        let mut host = WindowQuickHost { state: self, hwnd, destination: None };
        let went = go_to(&slots, slot, &mut host);
        let destination = host.destination;
        match went {
            Went::Empty => self.set_notice(hwnd, format!("기억된 위치 {digit}이(가) 없습니다. Ctrl+K,{digit}로 먼저 위치를 기억하세요.")),
            Went::NotOpened => {
                let path = slots[slot].as_ref().map(|mark| mark.path.display().to_string()).unwrap_or_default();
                self.set_notice(hwnd, format!("기억된 위치 {digit}의 문서를 열 수 없습니다: {path}"));
            }
            Went::ParagraphGone => self.set_notice(hwnd, format!("기억된 위치 {digit}의 문단으로 갈 수 없습니다.")),
            Went::Moved | Went::Opened => {
                if let Some(destination) = destination {
                    self.cancel_text_drag(hwnd);
                    self.reveal_search_match(hwnd, destination.page_index, [destination; 2]);
                }
            }
        }
        invalidate(hwnd);
    }
}
