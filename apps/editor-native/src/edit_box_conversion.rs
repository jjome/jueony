//! 글자 바꾸기 in the 머리말/꼬리말 and 글상자 edit boxes. Hangul 2024 converts a block while a
//! header or a text box is being edited (measured 12-14 and 12-15); Jueony edits those in a box
//! over the page, where the menus cannot be reached, so the box's own context menu (right button,
//! Shift+F10 or the menu key) offers 대문자/소문자, 전각/반각 and 일어 바꾸기 on the box's block. The
//! characters change one for one, so a header keeps each one's shape when the box applies.

use jueony_editor_native::CharacterConversion;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::Controls::{EM_CANUNDO, EM_GETSEL, EM_REPLACESEL, EM_SETSEL};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCaretPos, GetWindowTextLengthW, GetWindowTextW, MF_GRAYED, MF_SEPARATOR,
    MF_STRING, SendMessageW, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_CLEAR, WM_COPY, WM_CUT, WM_PASTE, WM_UNDO,
};
use windows::core::PCWSTR;

use crate::character_conversion_dialog::Dialog;

#[derive(Clone, Copy)]
enum Item {
    Undo,
    Cut,
    Copy,
    Paste,
    Clear,
    SelectAll,
    Convert(Dialog),
}

/// The block's replacement after `conversion`, or None when no character in it changes. `start`
/// and `end` are UTF-16 offsets into `text` (either order); a surrogate pair cut by them, or text
/// that is not UTF-16, is left alone.
pub(crate) fn converted_selection(text: &[u16], start: usize, end: usize, conversion: CharacterConversion) -> Option<Vec<u16>> {
    let selected = String::from_utf16(text.get(start.min(end)..start.max(end))?).ok()?;
    let old: Vec<char> = selected.chars().collect();
    let new = jueony_editor_native::convert_characters(&old, conversion);
    (new != old).then(|| new.iter().collect::<String>().encode_utf16().collect())
}

fn selection(edit: HWND) -> (usize, usize) {
    let (mut start, mut end) = (0u32, 0u32);
    unsafe {
        SendMessageW(edit, EM_GETSEL, Some(WPARAM((&mut start as *mut u32) as usize)), Some(LPARAM((&mut end as *mut u32) as isize)))
    };
    (start as usize, end as usize)
}

fn text(edit: HWND) -> Vec<u16> {
    let length = unsafe { GetWindowTextLengthW(edit) }.max(0) as usize;
    let mut units = vec![0; length + 1];
    let read = unsafe { GetWindowTextW(edit, &mut units) }.max(0) as usize;
    units.truncate(read);
    units
}

/// Converts the block of `edit` in place (one EDIT undo step) and keeps it selected. False when
/// there is no block or nothing in it changes.
pub(crate) fn convert_block(edit: HWND, conversion: CharacterConversion) -> bool {
    let (start, end) = selection(edit);
    if start == end {
        return false;
    }
    let Some(mut replacement) = converted_selection(&text(edit), start, end, conversion) else { return false };
    let length = replacement.len();
    replacement.push(0);
    unsafe {
        SendMessageW(edit, EM_REPLACESEL, Some(WPARAM(1)), Some(LPARAM(replacement.as_ptr() as isize)));
        SendMessageW(edit, EM_SETSEL, Some(WPARAM(start)), Some(LPARAM((start + length) as isize)));
    }
    true
}

/// WM_CONTEXTMENU of a box's edit control: the edit commands and the three 글자 바꾸기, run on
/// the box. `busy` is set while the menu or a 바꾸기 dialog is open, so a box that closes when it
/// loses the mouse or the activation can wait. Returns after the chosen command has run.
pub(crate) fn context_menu(edit: HWND, owner: HWND, position: LPARAM, busy: &std::cell::Cell<bool>) {
    let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return };
    let (start, end) = selection(edit);
    let block = start != end;
    let can_undo = unsafe { SendMessageW(edit, EM_CANUNDO, None, None) }.0 != 0;
    let mut items = Vec::new();
    let mut add = |item: Item, label: &str, enabled: bool| {
        items.push(item);
        let wide: Vec<u16> = label.encode_utf16().chain([0]).collect();
        let flags = if enabled { MF_STRING } else { MF_STRING | MF_GRAYED };
        let _ = unsafe { AppendMenuW(menu, flags, items.len(), PCWSTR(wide.as_ptr())) };
    };
    let separator = || {
        let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
    };
    add(Item::Undo, "되돌리기(&U)", can_undo);
    separator();
    add(Item::Cut, "오려 두기(&T)", block);
    add(Item::Copy, "복사하기(&C)", block);
    add(Item::Paste, "붙이기(&P)", true);
    add(Item::Clear, "지우기(&D)", block);
    separator();
    add(Item::SelectAll, "모두 선택(&A)", true);
    separator();
    add(Item::Convert(Dialog::Case), "대문자/소문자 바꾸기(&L)...", block);
    add(Item::Convert(Dialog::Width), "전각/반각 바꾸기(&W)...", block);
    add(Item::Convert(Dialog::Kana), "일어 바꾸기(&J)...", block);
    // From the keyboard (-1, -1) the menu opens at the caret.
    let (mut x, mut y) = ((position.0 & 0xFFFF) as i16 as i32, ((position.0 >> 16) & 0xFFFF) as i16 as i32);
    if x == -1 && y == -1 {
        let mut caret = POINT::default();
        if unsafe { GetCaretPos(&mut caret) }.is_ok() && unsafe { ClientToScreen(edit, &mut caret) }.as_bool() {
            (x, y) = (caret.x, caret.y);
        }
    }
    busy.set(true);
    let chosen = unsafe { TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, None, owner, None) };
    let _ = unsafe { DestroyMenu(menu) };
    let item = usize::try_from(chosen.0).ok().and_then(|chosen| items.get(chosen.checked_sub(1)?)).copied();
    match item {
        Some(Item::Undo) => { unsafe { SendMessageW(edit, WM_UNDO, None, None) }; }
        Some(Item::Cut) => { unsafe { SendMessageW(edit, WM_CUT, None, None) }; }
        Some(Item::Copy) => { unsafe { SendMessageW(edit, WM_COPY, None, None) }; }
        Some(Item::Paste) => { unsafe { SendMessageW(edit, WM_PASTE, None, None) }; }
        Some(Item::Clear) => { unsafe { SendMessageW(edit, WM_CLEAR, None, None) }; }
        Some(Item::SelectAll) => { unsafe { SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))) }; }
        Some(Item::Convert(dialog)) => {
            if let Some(conversion) = crate::character_conversion_dialog::choose(owner, dialog) {
                convert_block(edit, conversion);
            }
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(edit)) };
        }
        None => {}
    }
    busy.set(false);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn a_box_block_converts_its_characters_one_for_one() {
        // "head abc" with "abc" selected, as in the header Hangul converted (12-15).
        let text = units("head abc");
        assert_eq!(converted_selection(&text, 5, 8, CharacterConversion::Case(0)), Some(units("ABC")));
        // Either direction, and each kind of 글자 바꾸기.
        assert_eq!(converted_selection(&text, 8, 0, CharacterConversion::Case(3)), Some(units("Head Abc")));
        assert_eq!(converted_selection(&text, 0, 4, CharacterConversion::Width { full: true, targets: 0b10 }), Some(units("ｈｅａｄ")));
        let kana = units("ひらがな");
        assert_eq!(converted_selection(&kana, 0, 4, CharacterConversion::Kana { katakana: true }), Some(units("ヒラガナ")));
        // Nothing to change, a block outside the text and half a surrogate pair.
        assert_eq!(converted_selection(&text, 0, 4, CharacterConversion::Case(0)).map(|_| ()), Some(()));
        assert_eq!(converted_selection(&units("ABC"), 0, 3, CharacterConversion::Case(0)), None);
        assert_eq!(converted_selection(&text, 5, 20, CharacterConversion::Case(0)), None);
        let emoji = units("a\u{1F600}b");
        assert_eq!(converted_selection(&emoji, 0, 2, CharacterConversion::Case(0)), None);
        assert_eq!(converted_selection(&emoji, 0, 4, CharacterConversion::Case(0)), Some(units("A\u{1F600}B")));
    }

    /// What the 머리말 box gives back after 글자 바꾸기 applies as one undo step (Hangul 2024
    /// converts a block in a header as one, 12-14).
    #[test]
    fn a_header_box_conversion_applies_as_one_undo_step() {
        use jueony_editor_native::{HeaderFooterKind, HeaderFooterPages, HeaderFooterTemplate};
        let mut preview = crate::preview::Preview::new().unwrap();
        let target = preview.header_footer_target();
        preview.create_header_footer(target, HeaderFooterKind::Header, HeaderFooterPages::All, HeaderFooterTemplate::Empty).unwrap();
        let (version, address, original) = preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap();
        assert_eq!(preview.apply_header_footer_text(version, address, &original, "head abc"), Ok(true));
        let (version, address, original) = preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap();
        assert_eq!(original, "head abc");
        let block = converted_selection(&units(&original), 5, 8, CharacterConversion::Case(0)).unwrap();
        let edited = format!("head {}", String::from_utf16(&block).unwrap());
        assert_eq!(preview.apply_header_footer_text(version, address, &original, &edited), Ok(true));
        let (converted, address, text) = preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap();
        assert_eq!(text, "head ABC");
        assert_eq!(converted.revision, version.revision + 1);
        // Wider characters keep the count and change too.
        let wide = String::from_utf16(&converted_selection(&units(&text), 0, 8, CharacterConversion::Width { full: true, targets: 0b11111 }).unwrap()).unwrap();
        assert_eq!(preview.apply_header_footer_text(converted, address, &text, &wide), Ok(true));
        assert_eq!(preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap().2, "ｈｅａｄ　ＡＢＣ");
        preview.restore_history(false);
        preview.restore_history(false);
        assert_eq!(preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap().2, "head abc");
    }
}
