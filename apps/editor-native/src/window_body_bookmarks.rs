use super::*;

impl WindowState {
    pub(super) fn navigate_bookmark(&self, hwnd: HWND, mode: crate::preview::BookmarkNavigation) {
        use crate::preview::BookmarkNavigation;

        let result = match mode {
            BookmarkNavigation::Named => {
                let owner = self.preview.borrow().bookmark_navigation_owner();
                let name = crate::story_dialog::edit_single_line(hwnd, "책갈피 이름으로 이동", "찾을 책갈피 이름", "");
                let _ = unsafe { SetFocus(Some(hwnd)) };
                match name {
                    Ok(Some(name)) => self.preview.borrow_mut().navigate_to_named_bookmark(owner, &name),
                    Ok(None) => return,
                    Err(_) => return self.set_notice(hwnd, "책갈피 이동 창을 열 수 없습니다."),
                }
            }
            BookmarkNavigation::Adjacent { forward } => self.preview.borrow_mut().navigate_bookmarks(forward, false),
            BookmarkNavigation::History { forward } => self.preview.borrow_mut().navigate_bookmarks(forward, true),
        };
        self.finish_bookmark_navigation(hwnd, result);
    }

    pub(super) fn finish_bookmark_navigation(&self, hwnd: HWND, result: std::result::Result<bool, DocumentError>) {
        match result {
            Ok(true) => {
                let _ = unsafe { SetFocus(Some(hwnd)) };
                let mut view = self.view.get();
                view.reset_scroll();
                self.view.set(view);
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => self.set_notice(hwnd, "이동할 책갈피가 없습니다."),
            Err(_) => self.set_notice(hwnd, "현재 문서에서 하나의 본문 책갈피 위치를 확인할 수 없습니다."),
        }
    }

    /// 찾아가기 (Alt+G): the start of a page or section, or a bookmark, as Hangul's dialog offers.
    pub(super) fn go_to_place(&self, hwnd: HWND) {
        use crate::go_to_dialog::{Places, Target};
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        let (places, owner) = {
            let preview = self.preview.borrow();
            if preview.body_insertion().is_err() {
                drop(preview);
                return self.set_notice(hwnd, "찾아가기는 본문에서 쓸 수 있습니다.");
            }
            let places = Places {
                pages: preview.page_count().unwrap_or(1).max(1),
                current_page: preview.page().map_or(0, |page| page.index),
                sections: preview.body_section_count().max(1),
                bookmarks: preview.body_bookmark_places().into_iter().map(|(name, _)| name).collect(),
            };
            (places, preview.bookmark_navigation_owner())
        };
        self.file_prompt.set(true);
        let chosen = crate::go_to_dialog::choose(hwnd, places);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(chosen) = chosen else { return };
        let result = {
            let mut preview = self.preview.borrow_mut();
            match chosen {
                Target::Bookmark(name) => preview.navigate_to_named_bookmark(owner, &name),
                Target::Page(index) => preview.page_start_position(index).and_then(|at| preview.go_to_body_position(at)).map(|()| true),
                Target::Section(index) => {
                    preview.section_start_position(index).and_then(|at| preview.go_to_body_position(at)).map(|()| true)
                }
            }
        };
        match result {
            Err(_) => self.set_notice(hwnd, "그 위치로 갈 수 없습니다."),
            result => self.finish_bookmark_navigation(hwnd, result),
        }
    }

    /// Hangul's 책갈피 dialog: a new bookmark at the caret, or 이동 to one in the list.
    pub(super) fn open_body_bookmarks(&self, hwnd: HWND) {
        use crate::bookmark_dialog::Action;
        if self.file_prompt.get() {
            return;
        }
        let (owner, target, marks) = {
            let preview = self.preview.borrow();
            (preview.bookmark_navigation_owner(), preview.body_insertion(), preview.body_bookmark_places())
        };
        self.file_prompt.set(true);
        let action = crate::bookmark_dialog::choose(hwnd, marks, target.is_ok());
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        match action {
            Some(Action::Insert(name)) => {
                let Ok((_, at)) = target else { return };
                let result = self.preview.borrow_mut().add_body_bookmark(owner, at, &name);
                match result {
                    Ok(()) => {
                        self.sync_active_tsf(&mut self.preview.borrow_mut());
                        self.set_notice(hwnd, &format!("책갈피 ‘{name}’을 넣었습니다."));
                        self.refresh_file_view(hwnd);
                    }
                    Err(_) => self.set_notice(hwnd, "현재 본문 위치에 이 책갈피를 추가할 수 없습니다."),
                }
            }
            Some(Action::Go(name)) => {
                let result = self.preview.borrow_mut().navigate_to_named_bookmark(owner, &name);
                self.finish_bookmark_navigation(hwnd, result);
            }
            None => {}
        }
    }

    pub(super) fn add_body_bookmark(&self, hwnd: HWND) {
        let (owner, target) = {
            let preview = self.preview.borrow();
            (preview.bookmark_navigation_owner(), preview.body_insertion())
        };
        let Ok((_, at)) = target else {
            return self.set_notice(hwnd, "책갈피를 추가할 본문 위치에 캐럿을 놓으세요.");
        };
        let name = crate::story_dialog::edit_single_line(
            hwnd, "책갈피", "현재 본문 위치에 넣을 책갈피 이름", "",
        );
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let name = match name {
            Ok(Some(name)) => name,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "책갈피 추가 창을 열 수 없습니다."),
        };
        let result = self.preview.borrow_mut().add_body_bookmark(owner, at, &name);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "현재 본문 위치에 이 책갈피를 추가할 수 없습니다."),
        }
    }

    pub(super) fn delete_body_bookmark(&self, hwnd: HWND) {
        let (owner, target) = {
            let preview = self.preview.borrow();
            (preview.bookmark_navigation_owner(), preview.body_bookmark_at_caret())
        };
        let Ok(Some((_, bookmark))) = target else {
            return self.set_notice(hwnd, "삭제할 하나의 본문 책갈피 위치에 캐럿을 놓으세요.");
        };
        let question: Vec<_> = format!("본문 책갈피 ‘{}’을 삭제할까요?", bookmark.name).encode_utf16().chain([0]).collect();
        let answer = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(question.as_ptr()), w!("책갈피 삭제"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING)
        };
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if answer != IDYES {
            return;
        }
        let result = self.preview.borrow_mut().delete_body_bookmark(owner, bookmark);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "현재 책갈피를 삭제할 수 없습니다."),
        }
    }

    pub(super) fn rename_body_bookmark(&self, hwnd: HWND) {
        let (owner, target) = {
            let preview = self.preview.borrow();
            (preview.bookmark_navigation_owner(), preview.body_bookmark_at_caret())
        };
        let Ok(Some((_, bookmark))) = target else {
            return self.set_notice(hwnd, "이름을 바꿀 하나의 본문 책갈피 위치에 캐럿을 놓으세요.");
        };
        let name = crate::story_dialog::edit_single_line(
            hwnd, "책갈피 이름 바꾸기", "캐럿 위치의 본문 책갈피 이름에 적용", &bookmark.name,
        );
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let name = match name {
            Ok(Some(name)) => name,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "책갈피 이름 편집 창을 열 수 없습니다."),
        };
        let result = self.preview.borrow_mut().rename_body_bookmark(owner, bookmark, &name);
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "현재 책갈피에 이 이름을 적용할 수 없습니다."),
        }
    }
}
