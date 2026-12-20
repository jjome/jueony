//! 바탕쪽 and 머리말/꼬리말 edited on the page (Hangul 2024's 바탕쪽 and 머리말/꼬리말 tabs). The story
//! opens on a screen of its own as a 숨은 설명 does (`window_hidden_comment`), with the document's
//! page dimmed behind it; 닫기 (Shift+Esc) puts what was edited back as one undo step, and undo goes
//! back through the screen.
//!
//! Hangul 2024's help: 쪽 > 바탕쪽 edits the 바탕쪽 of the shown page, the section's own or the
//! nearest one before it, and asks what to make when there is none; a section without one goes on
//! with the one before it (앞 구역 바탕쪽 연결).

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO, MF_STRING,
    MessageBoxW, TPM_RETURNCMD, TrackPopupMenu,
};
use windows::core::{HSTRING, w};

use jueony_editor_native::{
    CommentParagraph, EditedStory, HeaderFooterKind, HeaderFooterPages, HiddenCommentAddress, MasterPageChange, MasterPageInfo, MasterPageKind,
};

use super::WindowState;
use crate::document_menu::MenuCommand;

/// What the notice line says on the screen of `target`.
pub(super) fn screen_notice(target: &HiddenCommentAddress) -> &'static str {
    match &target.paragraph {
        CommentParagraph::Whole(EditedStory::MasterPage { .. }) => "<<바탕쪽>> 편집 화면입니다. 닫기는 Shift+Esc, 종류·이동·지우기는 쪽 > 바탕쪽 편집에 있습니다.",
        CommentParagraph::Whole(EditedStory::HeaderFooter(address)) => match address.kind {
            HeaderFooterKind::Header => "<<머리말>> 편집 화면입니다. 닫기는 Shift+Esc, 이전·다음은 쪽 > 머리말/꼬리말 편집에 있습니다.",
            HeaderFooterKind::Footer => "<<꼬리말>> 편집 화면입니다. 닫기는 Shift+Esc, 이전·다음은 쪽 > 머리말/꼬리말 편집에 있습니다.",
        },
        CommentParagraph::Whole(EditedStory::TextBox(place)) if place.is_caption() =>
            "캡션을 편집합니다. 캡션 밖을 누르거나 Shift+Esc를 누르면 문서로 돌아갑니다.",
        CommentParagraph::Whole(EditedStory::TextBox(_)) => super::window_text_boxes::BOX_NOTICE,
        CommentParagraph::Note(_) => "주석을 편집합니다. 본문으로 돌아가기는 Shift+Esc 또는 본문 누르기, 다른 주석은 이전 주석·다음 주석입니다.",
        _ => super::window_hidden_comment::SCREEN_NOTICE,
    }
}

pub(super) fn is_comment(target: &HiddenCommentAddress) -> bool {
    !matches!(target.paragraph, CommentParagraph::Whole(_) | CommentParagraph::Note(_))
}

fn story_of(master: &MasterPageInfo) -> EditedStory {
    EditedStory::MasterPage { section: master.section, index: master.index }
}

impl WindowState {
    /// The 바탕쪽 or 머리말/꼬리말 whose editing screen is open (also under a 숨은 설명's).
    pub(super) fn edited_story(&self) -> Option<EditedStory> {
        match self.outermost_screen_target()?.paragraph {
            CommentParagraph::Whole(story) => Some(story),
            _ => None,
        }
    }

    /// Opens the editing screen of `story`, closing the one that is open first. False with a
    /// notice when it could not open.
    pub(super) fn open_story_screen(&self, hwnd: HWND, story: EditedStory) -> bool {
        if !self.finish_hidden_comment_screen(hwnd) {
            return false;
        }
        let screen = self.preview.borrow().new_story_screen(story);
        let Ok(screen) = screen else {
            self.set_notice(hwnd, match story {
                EditedStory::MasterPage { .. } => "이 바탕쪽의 편집 화면을 열 수 없습니다.",
                EditedStory::HeaderFooter(_) => "이 머리말·꼬리말의 편집 화면을 열 수 없습니다.",
                EditedStory::TextBox(place) if place.is_caption() => "이 캡션은 편집할 수 없습니다.",
                EditedStory::TextBox(_) => "이 글상자는 편집할 수 없습니다.",
            });
            return false;
        };
        let area = screen.story_backdrop().map(|backdrop| backdrop.area);
        if !self.show_story_screen(hwnd, screen, HiddenCommentAddress::of_story(story)) {
            return false;
        }
        if let (Some([left, top, ..]), EditedStory::HeaderFooter(_)) = (area, story) {
            // The caret's place comes into view: a 꼬리말 stands at the page's end.
            if let Some((width, height)) = self.document_viewport(hwnd) {
                let mut view = self.view.get();
                view.reveal_page_point(left, top, width, height, self.preview.borrow().sheet());
                self.view.set(view);
            }
            self.refresh_file_view(hwnd);
        }
        true
    }

    /// 쪽 > 바탕쪽: the shown page's 바탕쪽 opens for editing; when neither its section nor one before
    /// it has any, the dialog asks what to make.
    fn edit_master_page(&self, hwnd: HWND) {
        if matches!(self.edited_story(), Some(EditedStory::MasterPage { .. })) {
            return self.choose_master_kind(hwnd, None);
        }
        if !self.finish_hidden_comment_screen(hwnd) {
            return;
        }
        let (shown, section) = {
            let preview = self.preview.borrow();
            (preview.shown_master(), preview.shown_section())
        };
        self.master_section.set(section);
        match shown {
            Some(master) => {
                self.open_story_screen(hwnd, story_of(&master));
            }
            None => self.create_master_page(hwnd, "바탕쪽", MasterPageKind::Both),
        }
    }

    /// The dialog, and the 바탕쪽 it asks for made in (or from) the section being worked on and
    /// opened; one of that kind there already opens as it is.
    fn create_master_page(&self, hwnd: HWND, title: &str, start: MasterPageKind) {
        let page = self.waiting_document(|preview| if preview.shown_section() == 0 { preview.page().map_or(1, |page| page.index + 1) } else { 1 }).unwrap_or(1);
        let prompted = self.file_prompt.replace(true);
        let choice = crate::master_page_dialog::choose_master_page(hwnd, title, start, u16::try_from(page).unwrap_or(1));
        self.file_prompt.set(prompted);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(choice) = choice else { return };
        if !self.finish_hidden_comment_screen(hwnd) {
            return;
        }
        let section = self.master_section.get();
        let first = if choice.whole { 0 } else { section };
        let there = self.preview.borrow().document_stories().masters.into_iter().find(|master| master.section == first && master.kind == choice.kind);
        if let Some(master) = there {
            self.open_story_screen(hwnd, story_of(&master));
            return;
        }
        self.change_masters(hwnd, MasterPageChange::Create {
            section, kind: choice.kind, overlap: choice.overlap, front: choice.front, whole: choice.whole,
        });
    }

    /// One change of the document's 바탕쪽 with no screen open; the 바탕쪽 it made or changed opens.
    /// False with a notice when it was refused.
    fn change_masters(&self, hwnd: HWND, change: MasterPageChange) -> bool {
        if !self.finish_hidden_comment_screen(hwnd) {
            return false;
        }
        let result = self.preview.borrow_mut().change_master_pages(change);
        match result {
            Ok(story) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                if let Some(story) = story {
                    self.open_story_screen(hwnd, story);
                }
                true
            }
            Err(_) => {
                self.set_notice(hwnd, "바탕쪽을 바꿀 수 없습니다.");
                false
            }
        }
    }

    /// The 바탕쪽 being edited, as it stands now, and every one of the document; a notice when none
    /// is being edited.
    fn edited_master(&self, hwnd: HWND) -> Option<(MasterPageInfo, Vec<MasterPageInfo>)> {
        let Some(EditedStory::MasterPage { section, index }) = self.edited_story() else {
            self.set_notice(hwnd, "바탕쪽 편집 화면에서 실행하세요. 쪽 > 바탕쪽으로 엽니다.");
            return None;
        };
        let masters = self.waiting_document(|preview| preview.document_stories().masters)?;
        let master = masters.iter().copied().find(|master| (master.section, master.index) == (section, index))?;
        Some((master, masters))
    }

    /// 바탕쪽 종류: the section's 바탕쪽 of `kind` (picked in the dialog when none is given) opens; one
    /// that neither this section nor one before it has is made.
    fn choose_master_kind(&self, hwnd: HWND, kind: Option<MasterPageKind>) {
        let Some((current, masters)) = self.edited_master(hwnd) else { return };
        let Some(kind) = kind else { return self.create_master_page(hwnd, "바탕쪽 종류", current.kind) };
        let section = self.master_section.get();
        let found = masters.iter()
            .filter(|master| master.kind == kind && if kind.named_page() { master.section == section } else { master.section <= section })
            .max_by_key(|master| master.section).copied();
        match found {
            Some(master) if master == current => {}
            Some(master) => {
                self.open_story_screen(hwnd, story_of(&master));
            }
            None => self.create_master_page(hwnd, "바탕쪽 종류", kind),
        }
    }

    /// 이전 구역으로/이후 구역으로: the next section's 바탕쪽 of the kind being edited (its own or the
    /// one it goes on with), or the dialog when it has none.
    fn go_to_master_section(&self, hwnd: HWND, forward: bool) {
        let Some((current, masters)) = self.edited_master(hwnd) else { return };
        let count = self.waiting_document(|preview| preview.document_stories().hidden_on_first.len()).unwrap_or(1);
        let section = self.master_section.get().min(count.saturating_sub(1));
        let next = if forward { section.checked_add(1).filter(|next| *next < count) } else { section.checked_sub(1) };
        let Some(next) = next else {
            return self.set_notice(hwnd, if forward { "다음 구역이 없습니다." } else { "이전 구역이 없습니다." });
        };
        self.master_section.set(next);
        let usual: Vec<MasterPageInfo> = masters.into_iter().filter(|master| master.section <= next && !master.kind.named_page()).collect();
        let found = usual.iter().filter(|master| master.kind == current.kind).max_by_key(|master| master.section)
            .or_else(|| usual.iter().max_by_key(|master| master.section)).copied();
        match found {
            Some(master) => {
                if self.open_story_screen(hwnd, story_of(&master)) {
                    self.set_notice(hwnd, format!("{}구역의 바탕쪽({}){}", next + 1, master.kind.label(),
                        if master.section < next { " · 앞 구역 바탕쪽과 연결됨" } else { "" }));
                }
            }
            None => self.create_master_page(hwnd, "바탕쪽", MasterPageKind::Both),
        }
    }

    /// 이전 바탕쪽/이후 바탕쪽, in the order the document keeps them.
    fn go_to_master(&self, hwnd: HWND, forward: bool) {
        let Some((current, masters)) = self.edited_master(hwnd) else { return };
        let at = masters.iter().position(|master| *master == current);
        let next = at.and_then(|at| if forward { at.checked_add(1) } else { at.checked_sub(1) }).and_then(|at| masters.get(at)).copied();
        match next {
            Some(master) => {
                self.master_section.set(master.section);
                self.open_story_screen(hwnd, story_of(&master));
            }
            None => self.set_notice(hwnd, if forward { "다음 바탕쪽이 없습니다." } else { "이전 바탕쪽이 없습니다." }),
        }
    }

    fn confirm_master(&self, hwnd: HWND, question: &str) -> bool {
        let yes = unsafe { MessageBoxW(Some(hwnd), &HSTRING::from(question), w!("바탕쪽"), MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING) } == IDYES;
        let _ = unsafe { SetFocus(Some(hwnd)) };
        yes
    }

    /// 바탕쪽 지우기: the one being edited (from the body, the shown page's), the section's, or the
    /// whole document's; the body comes back.
    fn delete_masters(&self, hwnd: HWND, command: MenuCommand) {
        let shown = match self.edited_story() {
            Some(EditedStory::MasterPage { section, index }) => Some((section, index)),
            _ => self.waiting_document(|preview| {
                self.master_section.set(preview.shown_section());
                preview.shown_master().map(|master| (master.section, master.index))
            }).flatten(),
        };
        let masters = self.waiting_document(|preview| preview.document_stories().masters).unwrap_or_default();
        let (question, change) = match command {
            MenuCommand::MasterDeleteAll if !masters.is_empty() => ("문서 전체의 바탕쪽을 모두 지울까요?".to_owned(), MasterPageChange::DeleteAll),
            MenuCommand::MasterDeleteSection => {
                // One the section goes on with belongs to the section before it.
                let section = self.master_section.get();
                if !masters.iter().any(|master| master.section == section) {
                    return self.set_notice(hwnd, "현재 구역에는 지울 바탕쪽이 없습니다.");
                }
                (format!("{}구역의 바탕쪽을 모두 지울까요?", section + 1), MasterPageChange::DeleteSection { section })
            }
            MenuCommand::MasterDelete if shown.is_some() => {
                let (section, index) = shown.unwrap_or_default();
                (format!("{}구역의 이 바탕쪽을 지우고 본문으로 돌아갈까요?", section + 1), MasterPageChange::Delete { section, index })
            }
            _ => return self.set_notice(hwnd, "지울 바탕쪽이 없습니다."),
        };
        if self.confirm_master(hwnd, &question) && self.change_masters(hwnd, change) {
            self.set_notice(hwnd, "바탕쪽을 지웠습니다.");
        }
    }

    /// 앞 구역 바탕쪽 연결: on takes the section's own 바탕쪽 away, so that it goes on with the one
    /// before it (with none before it, that is 현재 구역의 바탕쪽 지우기); off gives it a copy of its own.
    fn toggle_master_link(&self, hwnd: HWND) {
        let Some((current, masters)) = self.edited_master(hwnd) else { return };
        let section = self.master_section.get();
        if current.kind.named_page() {
            return self.set_notice(hwnd, "마지막 쪽·임의 쪽 바탕쪽은 앞 구역과 연결하지 않습니다.");
        }
        if current.section < section {
            self.change_masters(hwnd, MasterPageChange::Unlink { section, from: (current.section, current.index) });
            return;
        }
        let before = masters.iter().filter(|master| master.section < section && !master.kind.named_page())
            .max_by_key(|master| (master.section, master.kind == current.kind)).copied();
        let question = match before {
            Some(_) => "현재 구역의 바탕쪽을 지우고 앞 구역의 바탕쪽을 사용할까요?",
            None => "앞 구역에 바탕쪽이 없습니다. 현재 구역의 바탕쪽을 지우고 본문으로 돌아갈까요?",
        };
        if !self.confirm_master(hwnd, question) || !self.change_masters(hwnd, MasterPageChange::Delete { section: current.section, index: current.index }) {
            return;
        }
        if let Some(master) = before {
            self.open_story_screen(hwnd, story_of(&master));
        }
    }

    /// 바탕쪽 가져오기: what another 바탕쪽 of the document holds, picked from a list.
    fn import_master(&self, hwnd: HWND) {
        let Some((current, masters)) = self.edited_master(hwnd) else { return };
        let others: Vec<_> = masters.into_iter().filter(|master| *master != current).collect();
        if others.is_empty() {
            return self.set_notice(hwnd, "가져올 다른 바탕쪽이 없습니다.");
        }
        let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return };
        for (index, master) in others.iter().enumerate() {
            let label = HSTRING::from(format!("{}구역 · {}", master.section + 1, master.kind.label()));
            let _ = unsafe { AppendMenuW(menu, MF_STRING, index + 1, &label) };
        }
        let point = super::window_chrome::list_point();
        let chosen = unsafe { TrackPopupMenu(menu, TPM_RETURNCMD, point.x, point.y, None, hwnd, None) };
        let _ = unsafe { DestroyMenu(menu) };
        let Some(source) = usize::try_from(chosen.0).ok().and_then(|chosen| others.get(chosen.checked_sub(1)?)) else { return };
        self.change_masters(hwnd, MasterPageChange::Copy { from: (source.section, source.index), to: (current.section, current.index) });
    }

    /// 첫 쪽 제외, for the section being worked on.
    fn toggle_master_first_page(&self, hwnd: HWND) {
        let editing = self.edited_story().filter(|story| matches!(story, EditedStory::MasterPage { .. }));
        if editing.is_none() {
            let shown = self.waiting_document(|preview| preview.shown_section()).unwrap_or(0);
            self.master_section.set(shown);
        }
        let section = self.master_section.get();
        let hidden = self.waiting_document(|preview| preview.document_stories().hidden_on_first.get(section).copied()).flatten().unwrap_or(false);
        if !self.change_masters(hwnd, MasterPageChange::SetHideFirst { section, on: !hidden }) {
            return;
        }
        if let Some(story) = editing {
            self.open_story_screen(hwnd, story);
        }
        self.set_notice(hwnd, format!("{}구역의 첫 쪽에 바탕쪽을 {}.", section + 1, if hidden { "넣습니다" } else { "넣지 않습니다" }));
    }

    /// 새 구역 만들기 while a 바탕쪽 is edited: a section break at the body caret, whose section gets
    /// a 바탕쪽 of its own to edit.
    fn new_master_section(&self, hwnd: HWND) {
        let Some((current, _)) = self.edited_master(hwnd) else { return };
        if !self.finish_hidden_comment_screen(hwnd) {
            return;
        }
        let before = self.preview.borrow().document_stories().hidden_on_first.len();
        self.insert_section_break(hwnd);
        let (after, section, shown) = {
            let preview = self.preview.borrow();
            (preview.document_stories().hidden_on_first.len(), preview.shown_section(), preview.shown_master())
        };
        if after <= before {
            self.open_story_screen(hwnd, story_of(&current));
            return self.set_notice(hwnd, "본문 커서 위치에서 구역을 나누지 않았습니다.");
        }
        self.master_section.set(section);
        match shown {
            Some(master) if master.section < section && !master.kind.named_page() => {
                self.change_masters(hwnd, MasterPageChange::Unlink { section, from: (master.section, master.index) });
            }
            Some(master) => {
                self.open_story_screen(hwnd, story_of(&master));
            }
            None => self.create_master_page(hwnd, "바탕쪽", MasterPageKind::Both),
        }
    }

    /// The commands of the 바탕쪽 and 머리말/꼬리말 tabs.
    pub(super) fn run_story_command(&self, hwnd: HWND, command: MenuCommand) {
        use MenuCommand as M;
        match command {
            M::MasterPageEdit => self.edit_master_page(hwnd),
            M::MasterPageKinds => self.choose_master_kind(hwnd, None),
            M::MasterKindBoth => self.choose_master_kind(hwnd, Some(MasterPageKind::Both)),
            M::MasterKindOdd => self.choose_master_kind(hwnd, Some(MasterPageKind::Odd)),
            M::MasterKindEven => self.choose_master_kind(hwnd, Some(MasterPageKind::Even)),
            M::MasterKindLast => self.choose_master_kind(hwnd, Some(MasterPageKind::Last)),
            M::MasterKindPage => {
                if let Some((current, _)) = self.edited_master(hwnd) {
                    let start = if matches!(current.kind, MasterPageKind::Page(_)) { current.kind } else { MasterPageKind::Page(1) };
                    self.create_master_page(hwnd, "바탕쪽 종류", start);
                }
            }
            M::MasterPreviousSection => self.go_to_master_section(hwnd, false),
            M::MasterNextSection => self.go_to_master_section(hwnd, true),
            M::MasterPrevious => self.go_to_master(hwnd, false),
            M::MasterNext => self.go_to_master(hwnd, true),
            M::MasterDelete | M::MasterDeleteSection | M::MasterDeleteAll => self.delete_masters(hwnd, command),
            M::MasterToFront => {
                let Some((current, _)) = self.edited_master(hwnd) else { return };
                if self.change_masters(hwnd, MasterPageChange::SetFront { section: current.section, index: current.index, on: !current.front }) {
                    self.set_notice(hwnd, if current.front { "바탕쪽이 본문 아래에 인쇄됩니다." } else { "바탕쪽이 본문 맨 위에 인쇄됩니다." });
                }
            }
            M::MasterOverlap => {
                let Some((current, _)) = self.edited_master(hwnd) else { return };
                if !current.kind.named_page() {
                    return self.set_notice(hwnd, "겹치게 하기는 구역 마지막 쪽·임의 쪽 바탕쪽에서만 씁니다.");
                }
                if self.change_masters(hwnd, MasterPageChange::SetOverlap { section: current.section, index: current.index, on: !current.overlap }) {
                    self.set_notice(hwnd, if current.overlap { "기존 바탕쪽 대신 나타납니다." } else { "기존 바탕쪽과 겹쳐 나타납니다." });
                }
            }
            M::MasterHideFirst => self.toggle_master_first_page(hwnd),
            M::MasterImport => self.import_master(hwnd),
            M::MasterLinkPrevious => self.toggle_master_link(hwnd),
            M::MasterNewSection => self.new_master_section(hwnd),
            M::MasterShowMargins => {
                use crate::render::story_backdrop::{margin_guides, set_margin_guides};
                set_margin_guides(!margin_guides());
                super::invalidate(hwnd);
            }
            M::StoryScreenClose => {
                if (self.edited_story().is_none() && self.edited_note().is_none()) || !self.finish_hidden_comment_screen(hwnd) {
                    self.set_notice(hwnd, "바탕쪽·머리말·꼬리말·주석 편집 화면이 열려 있지 않습니다.");
                }
            }
            M::HeaderFooterPrevious => self.go_to_header_footer(hwnd, false),
            M::HeaderFooterNext => self.go_to_header_footer(hwnd, true),
            M::HeaderFooterDelete => {
                let Some(EditedStory::HeaderFooter(address)) = self.edited_story() else {
                    return self.set_notice(hwnd, "머리말·꼬리말 편집 화면에서 실행하세요.");
                };
                if self.finish_hidden_comment_screen(hwnd) {
                    self.delete_hidden_comment(hwnd, &HiddenCommentAddress::of_story(EditedStory::HeaderFooter(address)));
                }
            }
            M::InsertPageNumberField | M::InsertPageCountField => {
                let placed = self.preview.borrow_mut().insert_page_number(command == M::InsertPageCountField);
                match placed {
                    Ok(()) => {
                        self.sync_active_tsf(&mut self.preview.borrow_mut());
                        self.refresh_file_view(hwnd);
                    }
                    Err(_) => self.set_notice(hwnd, "이 위치에는 쪽 번호를 넣을 수 없습니다. 선택을 풀고 글에 커서를 놓으세요."),
                }
            }
            _ => {}
        }
    }

    /// 머리말/꼬리말 of the shown page edited on the page. False when the page shows none or its
    /// screen could not open (the text box may still do).
    pub(super) fn edit_shown_header_footer(&self, hwnd: HWND, kind: HeaderFooterKind) -> bool {
        if !self.finish_hidden_comment_screen(hwnd) {
            return true;
        }
        let shown = self.preview.borrow().shown_header_footer(kind);
        shown.is_some_and(|address| self.open_story_screen(hwnd, EditedStory::HeaderFooter(address)))
    }

    /// The 머리말/꼬리말 of section `section` for `pages` (or another of its kind there), edited on
    /// the page.
    pub(super) fn edit_section_header_footer(&self, hwnd: HWND, section: usize, kind: HeaderFooterKind, pages: HeaderFooterPages) -> bool {
        let found = self.preview.borrow().document_stories().header_footers.into_iter()
            .filter(|address| address.anchor.section == section && address.kind == kind)
            .max_by_key(|address| address.pages == pages);
        found.is_some_and(|address| self.open_story_screen(hwnd, EditedStory::HeaderFooter(address)))
    }

    /// 이전/다음 머리말·꼬리말, in document order.
    fn go_to_header_footer(&self, hwnd: HWND, forward: bool) {
        let stories = self.waiting_document(|preview| preview.document_stories().header_footers).unwrap_or_default();
        let next = match self.edited_story() {
            Some(EditedStory::HeaderFooter(current)) => stories.iter().position(|address| *address == current)
                .and_then(|at| if forward { at.checked_add(1) } else { at.checked_sub(1) }),
            // From the body: the first one of the shown section on, or the last one up to it.
            _ => {
                let section = self.waiting_document(|preview| preview.shown_section()).unwrap_or(0);
                if forward {
                    stories.iter().position(|address| address.anchor.section >= section)
                } else {
                    stories.iter().rposition(|address| address.anchor.section <= section)
                }
            }
        };
        match next.and_then(|at| stories.get(at)).copied() {
            Some(address) => {
                self.open_story_screen(hwnd, EditedStory::HeaderFooter(address));
            }
            None => self.set_notice(hwnd, if forward { "다음 머리말·꼬리말이 없습니다." } else { "이전 머리말·꼬리말이 없습니다." }),
        }
    }

    /// For the commands that need an editing screen: whether one can run now, and whether a
    /// toggle is on. None for every other command.
    pub(super) fn story_command_state(&self, command: MenuCommand) -> Option<(bool, bool)> {
        use MenuCommand as M;
        match command {
            M::StoryScreenClose => return Some((self.edited_story().is_some() || self.edited_note().is_some(), false)),
            M::MasterShowMargins => return Some((self.edited_story().is_some(), crate::render::story_backdrop::margin_guides())),
            M::MasterHideFirst => {
                let section = self.master_section.get();
                let hidden = self.waiting_document(|preview| preview.document_stories().hidden_on_first.get(section).copied());
                return Some((true, hidden.flatten().unwrap_or(false)));
            }
            M::HeaderFooterDelete => return Some((matches!(self.edited_story(), Some(EditedStory::HeaderFooter(_))), false)),
            M::MasterPageKinds | M::MasterKindBoth | M::MasterKindOdd | M::MasterKindEven | M::MasterKindLast | M::MasterKindPage
            | M::MasterPreviousSection | M::MasterNextSection | M::MasterPrevious | M::MasterNext | M::MasterToFront | M::MasterOverlap
            | M::MasterImport | M::MasterLinkPrevious | M::MasterNewSection => {}
            _ => return None,
        }
        let Some(EditedStory::MasterPage { section, index }) = self.edited_story() else { return Some((false, false)) };
        let master = self.waiting_document(|preview| preview.document_stories().masters)
            .and_then(|masters| masters.into_iter().find(|master| (master.section, master.index) == (section, index)));
        let Some(master) = master else { return Some((false, false)) };
        Some(match command {
            M::MasterKindBoth => (true, master.kind == MasterPageKind::Both),
            M::MasterKindOdd => (true, master.kind == MasterPageKind::Odd),
            M::MasterKindEven => (true, master.kind == MasterPageKind::Even),
            M::MasterKindLast => (true, master.kind == MasterPageKind::Last),
            M::MasterKindPage => (true, matches!(master.kind, MasterPageKind::Page(_))),
            M::MasterToFront => (true, master.front),
            M::MasterOverlap => (master.kind.named_page(), master.overlap),
            M::MasterLinkPrevious => (!master.kind.named_page(), master.section < self.master_section.get()),
            _ => (true, false),
        })
    }
}
