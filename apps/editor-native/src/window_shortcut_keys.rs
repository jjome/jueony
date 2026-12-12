//! Keyboard shortcut predicates of the editor window. Each maps one key message to a window
//! command, page move or caret move. The window shell only routes the result.

use super::*;

pub(super) fn file_shortcut(key: u16, control: bool, shift: bool) -> Option<FileCommand> {
    if !control {
        return None;
    }
    match key {
        key if key == VK_N.0 && !shift => Some(FileCommand::New),
        key if key == VK_W.0 && !shift => Some(FileCommand::CloseTab),
        key if key == VK_S.0 && shift => Some(FileCommand::SaveNew),
        key if key == VK_S.0 => Some(FileCommand::Save),
        key if key == VK_P.0 && !shift => Some(FileCommand::Print(NUpMode::One)),
        _ => None,
    }
}

pub(super) fn find_shortcut(key: u16, control: bool, shift: bool) -> Option<FindDialogMode> {
    if !control || shift {
        return None;
    }
    match key {
        key if key == VK_F.0 => Some(FindDialogMode::Find),
        key if key == VK_H.0 || key == windows::Win32::UI::Input::KeyboardAndMouse::VK_F2.0 => {
            Some(FindDialogMode::Replace)
        }
        _ => None,
    }
}

pub(super) fn model_shortcut(key: u16, control: bool, shift: bool) -> Option<ModelCommand> {
    if !control || !shift {
        return None;
    }
    match key {
        key if key == VK_M.0 => Some(ModelCommand::Prompt),
        _ => None,
    }
}

pub(super) fn character_shortcut(key: u16, control: bool, shift: bool) -> Option<CharacterCommand> {
    if !control || shift {
        return None;
    }
    match key {
        key if key == VK_B.0 => Some(CharacterCommand::Bold),
        key if key == VK_I.0 => Some(CharacterCommand::Italic),
        key if key == VK_U.0 => Some(CharacterCommand::Underline),
        _ => None,
    }
}

pub(super) fn page_shortcut(key: u16, control: bool, shift: bool) -> Option<PageDirection> {
    if !control || shift {
        return None;
    }
    match key {
        key if key == VK_PRIOR.0 => Some(PageDirection::Previous),
        key if key == VK_NEXT.0 => Some(PageDirection::Next),
        _ => None,
    }
}

pub(super) fn page_break_shortcut(key: u16) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_MENU, VK_RETURN};
    key == VK_RETURN.0 && pressed(VK_CONTROL.0) && !pressed(VK_SHIFT.0) && !pressed(VK_MENU.0)
}

pub(super) fn body_select_all_shortcut(key: u16, control: bool, shift: bool) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_A, VK_MENU};
    key == VK_A.0 && control && !shift && !pressed(VK_MENU.0)
}

pub(super) fn body_selection_edge_key(key: u16, shift: bool) -> Option<bool> {
    if !shift || pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0) {
        return None;
    }
    match key {
        key if key == VK_HOME.0 => Some(false),
        key if key == VK_END.0 => Some(true),
        _ => None,
    }
}

pub(super) fn word_delete_direction(key: u16, control: bool, shift: bool) -> Option<Direction> {
    match (control, shift, key) {
        (true, false, key) if key == VK_BACK.0 => Some(Direction::Left),
        // Hangul's 한 단어 지우기 is Ctrl+T as well as Ctrl+Delete.
        (true, false, key) if key == VK_DELETE.0 || key == VK_T.0 => Some(Direction::Right),
        _ => None,
    }
}

pub(super) fn cell_view_arrow(key: u16) -> Option<(i32, i32)> {
    match key {
        key if key == VK_LEFT.0 => Some((-1, 0)),
        key if key == VK_RIGHT.0 => Some((1, 0)),
        key if key == VK_UP.0 => Some((0, -1)),
        key if key == VK_DOWN.0 => Some((0, 1)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{FileCommand, ModelCommand};
    use crate::{find_dialog::FindDialogMode, page::PageDirection, preview::CharacterCommand, selection::Direction};
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_F, VK_H, VK_NEXT, VK_R, VK_S, VK_TAB, VK_U, VK_UP};

    #[test]
    fn r12_shortcut_predicates_map_keys_to_window_commands() {
        assert_eq!(file_shortcut(VK_S.0, true, true), Some(FileCommand::SaveNew));
        assert_eq!(file_shortcut(VK_S.0, true, false), Some(FileCommand::Save));
        assert_eq!(file_shortcut(VK_S.0, false, false), None);
        assert!(matches!(find_shortcut(VK_H.0, true, false), Some(FindDialogMode::Replace)));
        assert!(find_shortcut(VK_F.0, true, true).is_none());
        // Ctrl+Shift+R and Ctrl+Shift+W are Hangul's 오른쪽 정렬 and 줄 간격 넓게 now.
        assert!(model_shortcut(VK_R.0, true, true).is_none());
        assert!(matches!(model_shortcut(VK_M.0, true, true), Some(ModelCommand::Prompt)));
        assert!(matches!(character_shortcut(VK_U.0, true, false), Some(CharacterCommand::Underline)));
        assert!(character_shortcut(VK_U.0, true, true).is_none());
        assert!(matches!(page_shortcut(VK_NEXT.0, true, false), Some(PageDirection::Next)));
        assert!(matches!(word_delete_direction(VK_BACK.0, true, false), Some(Direction::Left)));
        assert!(word_delete_direction(VK_BACK.0, true, true).is_none());
        // Ctrl+T is Hangul's 한 단어 지우기, like Ctrl+Delete; 새 문서 탭 is Ctrl+Alt+T and the menu.
        assert!(matches!(word_delete_direction(VK_T.0, true, false), Some(Direction::Right)));
        assert!(word_delete_direction(VK_T.0, true, true).is_none());
        assert_eq!(file_shortcut(VK_T.0, true, false), None);
        assert_eq!(cell_view_arrow(VK_UP.0), Some((0, -1)));
        assert_eq!(cell_view_arrow(VK_TAB.0), None);
    }
}
