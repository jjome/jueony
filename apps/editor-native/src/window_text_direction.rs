//! 쪽 › 글자 방향: the list, the 글자 방향 설정 window and its commands, and the arrow keys in
//! vertical text.

use super::*;
use jueony_editor_native::{TextDirection, TextDirectionTarget};

use crate::text_direction_dialog::{self, Values};
use crate::section_settings_dialog::{Scope, covered_sections, offered_scopes};

impl WindowState {
    /// The arrow key the lines of the text mean: in vertical text ↓ and ↑ go along the line and
    /// ← and → to the next and the previous one.
    pub(super) fn turned_arrow(&self, hwnd: HWND, message: &MSG) -> Option<MSG> {
        use windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU;
        if message.message != WM_KEYDOWN || message.hwnd != hwnd || pressed(VK_MENU.0) || self.tsf_is_composing() {
            return None;
        }
        let key = match message.wParam.0 as u16 {
            key if key == VK_DOWN.0 => VK_RIGHT,
            key if key == VK_UP.0 => VK_LEFT,
            key if key == VK_LEFT.0 => VK_DOWN,
            key if key == VK_RIGHT.0 => VK_UP,
            _ => return None,
        };
        self.preview.try_borrow().is_ok_and(|preview| preview.caret_is_turned())
            .then(|| MSG { wParam: WPARAM(key.0.into()), ..*message })
    }

    /// 가로쓰기, 세로쓰기(영문 눕힘) or 세로쓰기(영문 세움) where the caret is: the cell or cells, the
    /// text box, or the current section.
    pub(super) fn set_text_direction_here(&self, hwnd: HWND, direction: TextDirection) {
        let (target, headers) = {
            let preview = self.preview.borrow();
            let section = preview.text_direction_caret().paragraph.section;
            let target = preview.story_direction_target().unwrap_or(TextDirectionTarget::Sections(section, section));
            (target, preview.current_text_direction().is_ok_and(|(_, headers)| headers))
        };
        self.apply_text_direction(hwnd, &target, direction, headers);
    }

    fn apply_text_direction(&self, hwnd: HWND, target: &TextDirectionTarget, direction: TextDirection, headers: bool) {
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 조합을 마친 뒤 글자 방향을 바꾸세요.");
        }
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서에서는 글자 방향을 바꿀 수 없습니다.");
        }
        self.cancel_text_drag(hwnd);
        self.run_edit_key(hwnd, |preview| match preview.apply_text_direction(target, direction, headers) {
            Ok(_) => {}
            Err(DocumentError::StaleVersion) => preview.show_notice("글자 방향을 고르는 동안 문서가 바뀌었습니다."),
            Err(DocumentError::Unsupported) if headers => {
                preview.show_notice("머리말/꼬리말에 세로쓰기 적용은 HWPX 문서에만 저장할 수 있습니다.");
            }
            Err(DocumentError::Unsupported | DocumentError::InvalidRange) => {
                preview.show_notice("이 위치에는 글자 방향을 적용할 수 없습니다.");
            }
            Err(_) => preview.show_notice("글자 방향을 바꾸지 못했습니다."),
        });
        self.refresh_chrome();
    }

    /// 글자 방향 설정.
    pub(super) fn open_text_direction(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Ok((direction, headers)) = self.preview.borrow().current_text_direction() else {
            return self.set_notice(hwnd, "글자 방향을 읽을 수 없습니다. 본문, 셀 또는 글상자에 캐럿을 놓고 다시 여세요.");
        };
        let (version, caret, story, block, landscape) = {
            let preview = self.preview.borrow();
            (preview.text_direction_version(), preview.text_direction_caret(), preview.story_direction_target(),
                preview.section_scope_selection(), preview.current_page_setup().ok())
        };
        let covered = block.map(|(start, end)| covered_sections(start, end));
        let scopes = if story.is_some() { Vec::new() } else {
            offered_scopes(covered.as_ref().map(|sections| sections.clone().count()), block.is_none())
        };
        self.cancel_text_drag(hwnd);
        self.file_prompt.set(true);
        let start = Values {
            direction, vertical_headers: headers,
            landscape: landscape.as_ref().map(|(_, _, setup)| setup.orientation == jueony_editor_native::PageOrientation::Landscape),
        };
        let chosen = text_direction_dialog::show(hwnd, start, scopes);
        self.end_file_prompt(hwnd);
        let Some((values, scope)) = chosen else { return };
        {
            let preview = self.preview.borrow();
            if preview.text_direction_version() != version || preview.text_direction_caret() != caret
                || preview.story_direction_target() != story || preview.section_scope_selection() != block
            {
                drop(preview);
                return self.set_notice(hwnd, "글자 방향 설정을 연 뒤 문서나 캐럿이 바뀌었습니다.");
            }
        }
        let section = caret.paragraph.section;
        let target = match (story, scope, block, covered) {
            (Some(story), ..) => story,
            (None, Some(Scope::Document), ..) => TextDirectionTarget::Document,
            (None, Some(Scope::NewSection), ..) => TextDirectionTarget::NewSection(caret),
            (None, Some(Scope::SelectedText), Some((start, end)), _) => TextDirectionTarget::SelectedText(start, end),
            (None, Some(Scope::SelectedSections), _, Some(sections)) => {
                TextDirectionTarget::Sections(*sections.start(), *sections.end())
            }
            _ => TextDirectionTarget::Sections(section, section),
        };
        let in_body = !matches!(target, TextDirectionTarget::Cells(_) | TextDirectionTarget::TextBox(_) | TextDirectionTarget::CellTextBox(_));
        self.apply_text_direction(hwnd, &target, values.direction, values.vertical_headers && in_body);
        // 용지 방향 turns the paper of the section the caret is in then.
        if in_body && values.landscape != start.landscape {
            if let Some(landscape) = values.landscape {
                self.set_page_orientation(hwnd, if landscape {
                    jueony_editor_native::PageOrientation::Landscape
                } else {
                    jueony_editor_native::PageOrientation::Portrait
                });
            }
        }
    }

    /// Hangul's 글자 방향 list, with the direction at the caret checked.
    pub(super) fn chrome_text_direction_list(&self, source: HWND, anchor: POINT) {
        use windows::Win32::UI::WindowsAndMessaging::{
            AppendMenuW, CreatePopupMenu, DestroyMenu, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING, TPM_LEFTALIGN, TPM_NONOTIFY,
            TPM_RETURNCMD, TPM_TOPALIGN, TrackPopupMenu,
        };
        use windows::Win32::Graphics::Gdi::ClientToScreen;
        let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return };
        let current = self.preview.try_borrow().ok().and_then(|preview| preview.current_text_direction().ok()).map(|(direction, _)| direction);
        let items = [
            ("가로쓰기(&H)", TextDirection::Horizontal),
            ("세로쓰기 - 영문 눕힘(&V)", TextDirection::RotatedLatin),
            ("세로쓰기 - 영문 세움(&U)", TextDirection::UprightLatin),
        ];
        for (index, (label, direction)) in items.into_iter().enumerate() {
            let text: Vec<u16> = label.encode_utf16().chain([0]).collect();
            let state = if current.is_none() { MF_GRAYED } else if current == Some(direction) { MF_CHECKED } else { MF_STRING };
            let _ = unsafe { AppendMenuW(menu, MF_STRING | state, index + 1, PCWSTR(text.as_ptr())) };
        }
        let settings: Vec<u16> = "글자 방향 설정(&S)...".encode_utf16().chain([0]).collect();
        let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
        let _ = unsafe { AppendMenuW(menu, MF_STRING, 4, PCWSTR(settings.as_ptr())) };
        let mut point = anchor;
        let _ = unsafe { ClientToScreen(source, &mut point) };
        let chosen = unsafe {
            TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_NONOTIFY, point.x, point.y, None, source, None)
        };
        let _ = unsafe { DestroyMenu(menu) };
        self.refresh_chrome();
        let command = match chosen.0 {
            1 => MenuCommand::TextDirectionHorizontal,
            2 => MenuCommand::TextDirectionRotatedLatin,
            3 => MenuCommand::TextDirectionUprightLatin,
            4 => MenuCommand::TextDirectionSettings,
            _ => return,
        };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetAncestor(source, windows::Win32::UI::WindowsAndMessaging::GA_ROOT) };
        let _ = unsafe {
            windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(owner), WM_COMMAND, WPARAM(command as usize), LPARAM(0))
        };
    }
}
