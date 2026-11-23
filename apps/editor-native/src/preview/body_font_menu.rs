use std::sync::Arc;

use jueony_editor_native::{DocumentError, DocumentVersion, TextPosition, TextRange};
use windows::{
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            AppendMenuW, CreatePopupMenu, DestroyMenu, HMENU, MF_CHECKED, MF_STRING,
            TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenu,
        },
    },
    core::{PCWSTR, Result as WinResult},
};

use super::Preview;

pub(crate) struct BodyFontMenu {
    owner: Arc<()>,
    version: DocumentVersion,
    range: TextRange,
    language: usize,
    source_ids: [u16; 7],
    current: Option<u16>,
    declarations: Vec<(u16, String)>,
}

impl Preview {
    pub(crate) fn capture_body_font_menu(&self, language: usize) -> Result<BodyFontMenu, DocumentError> {
        if self.cell_view_active() {
            return Err(DocumentError::Unsupported);
        }
        let bytes = self.selected_bytes()?.ok_or(DocumentError::InvalidRange)?;
        let range = TextRange { paragraph: self.caret.paragraph, bytes };
        let declarations = self.editor.font_declarations(self.version, language)?;
        let text = self.editor.paragraph(self.version, range.paragraph)?;
        let position = |byte| TextPosition { paragraph: range.paragraph, byte };
        let source_ids = self.editor.body_font_ids_at(self.version, position(range.bytes.start))?;
        let mut current = Some(source_ids[language]);
        for (offset, _) in text[range.bytes.clone()].char_indices().skip(1) {
            let ids = self.editor.body_font_ids_at(self.version, position(range.bytes.start + offset))?;
            if ids.iter().zip(source_ids).enumerate().any(|(slot, (&actual, original))| slot != language && actual != original) {
                return Err(DocumentError::Unsupported);
            }
            if current != Some(ids[language]) {
                current = None;
            }
        }
        Ok(BodyFontMenu {
            owner: self.formatting_owner.clone(), version: self.version, range, language, source_ids, current, declarations,
        })
    }

    pub(crate) fn apply_body_font_menu(&mut self, captured: BodyFontMenu, declaration: u16) -> Result<(), DocumentError> {
        if !Arc::ptr_eq(&self.formatting_owner, &captured.owner) || self.version != captured.version {
            return Err(DocumentError::StaleVersion);
        }
        if self.cell_view_active() || self.caret.paragraph != captured.range.paragraph
            || self.selected_bytes()?.as_ref() != Some(&captured.range.bytes)
            || !captured.declarations.iter().any(|(id, _)| *id == declaration)
        {
            return Err(DocumentError::InvalidRange);
        }
        let mut ids = captured.source_ids;
        ids[captured.language] = declaration;
        let version = self.editor.set_body_font_ids(captured.version, captured.range, ids)?;
        if version != self.version {
            self.refresh_formatted_body(version);
        }
        Ok(())
    }
}

struct Popup(HMENU);

impl Drop for Popup {
    fn drop(&mut self) {
        let _ = unsafe { DestroyMenu(self.0) };
    }
}

fn build_popup<Id: Copy + Into<u16>>(declarations: &[(Id, String)], current: Option<u16>) -> WinResult<Popup> {
    let popup = Popup(unsafe { CreatePopupMenu()? });
    for (index, (id, name)) in declarations.iter().enumerate() {
        let id = (*id).into();
        let title: Vec<_> = menu_title(index, id, name).encode_utf16().chain([0]).collect();
        let flags = if Some(id) == current { MF_STRING | MF_CHECKED } else { MF_STRING };
        unsafe { AppendMenuW(popup.0, flags, usize::from(id) + 1, PCWSTR(title.as_ptr()))? };
    }
    Ok(popup)
}

impl BodyFontMenu {
    /// Show the selector at screen coordinates without borrowing the Preview.
    pub(crate) fn choose(&self, window: HWND, screen_x: i32, screen_y: i32) -> WinResult<Option<u16>> {
        choose_declaration(window, screen_x, screen_y, &self.declarations, self.current)
    }
}

pub(super) fn choose_declaration<Id: Copy + Into<u16>>(
    window: HWND, screen_x: i32, screen_y: i32, declarations: &[(Id, String)], current: Option<u16>,
) -> WinResult<Option<Id>> {
    if declarations.is_empty() {
        return Ok(None);
    }
    let popup = build_popup(declarations, current)?;
    let choice = unsafe {
        TrackPopupMenu(popup.0, TPM_RETURNCMD | TPM_NONOTIFY, screen_x, screen_y, None, window, None)
    }.0;
    Ok(declarations.iter().find_map(|(id, _)| {
        let command: u16 = (*id).into();
        (i32::from(command) + 1 == choice).then_some(*id)
    }))
}

fn menu_title(index: usize, id: u16, name: &str) -> String {
    let name = name.replace('&', "&&").replace(char::is_control, " ");
    if index < 9 {
        format!("&{}  {name} ({id})", index + 1)
    } else {
        format!("{name} ({id})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::Direction;
    use windows::Win32::UI::WindowsAndMessaging::{GetMenuItemCount, GetMenuState, GetMenuStringW, MF_BYCOMMAND};

    #[test]
    fn body_style_popup_checks_current_declaration() {
        let mut preview = Preview::new().unwrap();
        preview.committed_unit(u16::from(b'A'));
        preview.move_horizontal(Direction::Left, true);
        let capture = preview.capture_body_style_selection().unwrap();
        let popup = build_popup(&capture.declarations, Some(u16::from(capture.current))).unwrap();
        for (id, _) in capture.declarations {
            let flags = unsafe { GetMenuState(popup.0, u32::from(id) + 1, MF_BYCOMMAND) };
            assert_ne!(flags, u32::MAX);
            assert_eq!(flags & MF_CHECKED.0 != 0, id == capture.current);
        }
    }

    #[test]
    fn body_font_menu_keeps_the_unicode_selection_and_saves_both_formats() {
        let mut preview = Preview::new().unwrap();
        for unit in "앞한📝끝".encode_utf16() {
            preview.committed_unit(unit);
        }
        assert_eq!(preview.editor.paragraph(preview.version, preview.caret.paragraph), Ok("앞한📝끝"));
        preview.move_horizontal(Direction::Left, false);
        preview.move_horizontal(Direction::Left, true);
        preview.move_horizontal(Direction::Left, true);
        assert_eq!(preview.selected_bytes().unwrap(), Some(3..10));
        let language = 0;
        let captured = preview.capture_body_font_menu(language).unwrap();
        let original = captured.source_ids;
        let (index, (id, name)) = captured.declarations.iter().cloned().enumerate()
            .find(|(_, (id, name))| *id != original[language] && !name.is_empty()).unwrap();
        let popup = build_popup(&captured.declarations, captured.current).unwrap();
        assert_eq!(unsafe { GetMenuItemCount(Some(popup.0)) }, captured.declarations.len() as i32);
        let mut label = [0u16; 256];
        let length = unsafe { GetMenuStringW(popup.0, u32::from(id) + 1, Some(&mut label), MF_BYCOMMAND) };
        assert_eq!(String::from_utf16_lossy(&label[..length as usize]), menu_title(index, id, &name));

        let before = preview.version;
        let caret = preview.caret;
        let anchor = preview.selection.anchor();
        let invalid = preview.capture_body_font_menu(language).unwrap();
        assert_eq!(preview.apply_body_font_menu(invalid, u16::MAX), Err(DocumentError::InvalidRange));
        let wrong_selection = preview.capture_body_font_menu(language).unwrap();
        preview.move_horizontal(Direction::Right, true);
        assert_eq!(preview.apply_body_font_menu(wrong_selection, id), Err(DocumentError::InvalidRange));
        preview.move_horizontal(Direction::Left, true);
        assert_eq!(preview.version, before);
        let stale = preview.capture_body_font_menu(language).unwrap();
        preview.apply_body_font_menu(captured, id).unwrap();
        assert_eq!(preview.version.revision, before.revision + 1);
        assert_eq!(preview.caret, caret);
        assert_eq!(preview.selection.anchor(), anchor);
        assert_eq!(preview.selected_bytes().unwrap(), Some(3..10));
        assert_eq!(preview.apply_body_font_menu(stale, id), Err(DocumentError::StaleVersion));

        let scratch = tempfile::tempdir().unwrap();
        let mut expected = original;
        expected[language] = id;
        for extension in ["hwp", "hwpx"] {
            let path = scratch.path().join(format!("font.{extension}"));
            preview.save_new_file(path.clone()).unwrap();
            let mut reopened = Preview::new().unwrap();
            reopened.open_file(path).unwrap();
            assert_eq!(reopened.editor.paragraph(reopened.version, caret.paragraph), Ok("앞한📝끝"));
            for (byte, ids) in [(0, original), (3, expected), (6, expected), (10, original)] {
                let at = TextPosition { paragraph: caret.paragraph, byte };
                assert_eq!(reopened.editor.body_font_ids_at(reopened.version, at), Ok(ids));
            }
            assert!(reopened.editor.font_declarations(reopened.version, language).unwrap().contains(&(id, name.clone())));
        }
        preview.restore_history(false);
        assert_eq!(preview.editor.body_font_ids_at(preview.version, TextPosition { byte: 6, ..caret }), Ok(original));
        preview.restore_history(true);
        assert_eq!(preview.editor.body_font_ids_at(preview.version, TextPosition { byte: 6, ..caret }), Ok(expected));
    }
}
