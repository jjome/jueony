use std::sync::Arc;

use jueony_editor_native::{DocumentError, DocumentVersion, TextRange};
use windows::{
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            AppendMenuW, CreatePopupMenu, DestroyMenu, HMENU, MF_CHECKED, MF_SEPARATOR, MF_STRING,
            TPM_NONOTIFY, TPM_RETURNCMD, TPM_WORKAREA, TrackPopupMenu,
        },
    },
    core::{PCWSTR, Result as WinResult},
};

use super::Preview;
use jueony_editor_native::view_preferences::recent_fonts::{RecentFont, RecentFonts};

use jueony_editor_native::view_preferences::representative_fonts::RepresentativeFonts;

const SAVE_REPRESENTATIVE: usize = (u16::MAX as usize) + 3;
const APPLY_REPRESENTATIVE: usize = (u16::MAX as usize) + 4;
const DISPLAY_OPTIONS: usize = (u16::MAX as usize) + 2;

pub(crate) enum BodyFontChoice {
    Declaration(u16),
    DisplayOptions,
    SaveRepresentative,
    ApplyRepresentative,
}

pub(crate) struct BodyFontMenu {
    owner: Arc<()>,
    version: DocumentVersion,
    range: TextRange,
    language: usize,
    source_ids: [u16; 7],
    current: Option<u16>,
    declarations: Vec<(u16, String)>,
}

struct BodyFontSelection {
    range: TextRange,
    source_ids: [u16; 7],
    mixed: [bool; 7],
}

impl BodyFontSelection {
    fn allows_language(&self, language: usize) -> bool {
        language < self.mixed.len() && self.mixed.iter().enumerate().all(|(slot, &mixed)| slot == language || !mixed)
    }
}

impl Preview {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn body_font_test_edit_policy(&self) -> Result<(), DocumentError> {
        self.editor.check_document_edit_policy(self.version)
    }

    fn body_font_selection(&self) -> Result<BodyFontSelection, DocumentError> {
        if self.cell_view_active() || self.has_read_only_body_span() || self.has_read_only_direct_objects() {
            return Err(DocumentError::Unsupported);
        }
        let bytes = self.selected_bytes()?.ok_or(DocumentError::InvalidRange)?;
        let range = TextRange { paragraph: self.caret.paragraph, bytes };
        let (source_ids, mixed) = self.editor.body_font_range_ids(self.version, range.clone())?;
        Ok(BodyFontSelection { range, source_ids, mixed })
    }

    pub(crate) fn body_font_menu_availability(&self) -> [bool; 7] {
        let Ok(selection) = self.body_font_selection() else { return [false; 7] };
        std::array::from_fn(|language| selection.allows_language(language)
            && self.editor.font_declarations(self.version, language).is_ok())
    }

    pub(crate) fn capture_body_font_menu(&self, language: usize) -> Result<BodyFontMenu, DocumentError> {
        let selection = self.body_font_selection()?;
        if !selection.allows_language(language) {
            return Err(DocumentError::Unsupported);
        }
        let declarations = self.editor.font_declarations(self.version, language)?;
        let BodyFontSelection { range, source_ids, mixed } = selection;
        let current = (!mixed[language]).then_some(source_ids[language]);
        Ok(BodyFontMenu {
            owner: self.formatting_owner.clone(), version: self.version, range, language, source_ids, current, declarations,
        })
    }

    pub(crate) fn apply_body_font_menu(&mut self, captured: BodyFontMenu, declaration: u16) -> Result<Option<RecentFont>, DocumentError> {
        self.validate_font_selection(&captured)?;
        let (_, name) = captured.declarations.into_iter().find(|(id, _)| *id == declaration)
            .ok_or(DocumentError::InvalidRange)?;
        let mut ids = captured.source_ids;
        ids[captured.language] = declaration;
        let version = self.editor.set_body_font_ids(captured.version, captured.range, ids)?;
        if version != self.version {
            self.refresh_formatted_body(version);
            return Ok(Some(RecentFont { language: captured.language, name }));
        }
        Ok(None)
    }

    /// 글꼴 list's installed font: the block takes `name`, which joins the document as a TrueType
    /// face where it is not declared yet. `language` is the format bar's 글꼴 언어: 0 대표 sets
    /// every slot, otherwise slot `language - 1` only. InvalidRange without a block.
    pub(crate) fn apply_installed_font(&mut self, language: usize, name: &str) -> Result<(), DocumentError> {
        if self.story_format_target().is_none() && let Ok(selection) = self.body_font_selection() {
            return self.put_font_name(selection, language, name);
        }
        // A cell, text box, 머리말/꼬리말, note or several paragraphs.
        let target = self.format_target()?;
        if super::text_format::is_caret(&target) {
            return Err(DocumentError::InvalidRange);
        }
        let new_fonts = std::array::from_fn(|slot| (language == 0 || slot + 1 == language).then(|| name.to_owned()));
        let change = jueony_editor_native::text_format::CharacterChange { new_fonts, ..Default::default() };
        self.apply_format(&jueony_editor_native::text_format::FormatRequest::characters(target, change)).map(|_| ())
    }

    /// 하이퍼링크 글자 모양's 글꼴 on body text at `range`, every language slot.
    pub(crate) fn put_font_name_on(&mut self, range: TextRange, name: &str) -> Result<(), DocumentError> {
        let (source_ids, mixed) = self.editor.body_font_range_ids(self.version, range.clone())?;
        self.put_font_name(BodyFontSelection { range, source_ids, mixed }, 0, name)
    }

    fn put_font_name(&mut self, selection: BodyFontSelection, language: usize, name: &str) -> Result<(), DocumentError> {
        let changes = |slot: usize| language == 0 || slot + 1 == language;
        let mut names: [String; 7] = Default::default();
        let mut confirmed_ttf = [false; 7];
        for slot in 0..7 {
            let declarations = self.editor.font_declarations(self.version, slot)?;
            if changes(slot) {
                names[slot] = name.to_owned();
                confirmed_ttf[slot] = !declarations.iter().any(|(_, declared)| declared == name);
            } else {
                // A slot that keeps its font needs one font over the whole block.
                if selection.mixed[slot] {
                    return Err(DocumentError::Unsupported);
                }
                names[slot] = declarations.into_iter().find(|(id, _)| *id == selection.source_ids[slot])
                    .ok_or(DocumentError::Unsupported)?.1;
            }
        }
        let version = if confirmed_ttf.contains(&true) {
            let names = std::array::from_fn(|slot| names[slot].as_str());
            self.editor.add_verified_ttf_to_body_fonts(self.version, selection.range, names, confirmed_ttf)?
        } else {
            // Every name is declared already: only the block's references change.
            let mut ids = selection.source_ids;
            for (slot, id) in ids.iter_mut().enumerate() {
                if changes(slot) {
                    *id = self.editor.font_declarations(self.version, slot)?.into_iter()
                        .find(|(_, declared)| *declared == names[slot]).ok_or(DocumentError::Unsupported)?.0;
                }
            }
            self.editor.set_body_font_ids(self.version, selection.range, ids)?
        };
        if version != self.version {
            self.refresh_formatted_body(version);
        }
        Ok(())
    }

    fn validate_font_selection(&self, captured: &BodyFontMenu) -> Result<(), DocumentError> {
        if !Arc::ptr_eq(&self.formatting_owner, &captured.owner) || self.version != captured.version {
            return Err(DocumentError::StaleVersion);
        }
        if self.cell_view_active() || self.caret.paragraph != captured.range.paragraph
            || self.selected_bytes()?.as_ref() != Some(&captured.range.bytes)
        {
            return Err(DocumentError::InvalidRange);
        }
        Ok(())
    }

    pub(crate) fn capture_representative_fonts(&self, captured: &BodyFontMenu) -> Result<(RepresentativeFonts, [bool; 7]), DocumentError> {
        self.validate_font_selection(captured)?;
        if captured.current.is_none() {
            return Err(DocumentError::Unsupported);
        }
        let mut names = std::array::from_fn(|_| String::new());
        let mut confirmed_ttf = [false; 7];
        for (language, id) in captured.source_ids.iter().enumerate() {
            let declarations = self.editor.font_declarations(self.version, language)?;
            names[language] = declarations.iter().find(|(candidate, _)| candidate == id)
                .ok_or(DocumentError::Unsupported)?.1.clone();
            confirmed_ttf[language] = self.editor.is_plain_ttf_font(self.version, language, *id)?;
        }
        let fonts = RepresentativeFonts(names);
        fonts.resolve(|language| self.editor.font_declarations(self.version, language))?;
        Ok((fonts, confirmed_ttf))
    }

    pub(crate) fn apply_representative_fonts(
        &mut self, captured: BodyFontMenu,
        snapshot: &jueony_editor_native::view_preferences::representative_fonts::RepresentativeFontSnapshot,
    ) -> Result<(), DocumentError> {
        self.validate_font_selection(&captured)?;
        let fonts = snapshot.value();
        let version = match fonts.resolve(|language| self.editor.font_declarations(self.version, language)) {
            Ok(ids) => {
                if let Some(confirmed) = snapshot.confirmed_ttf() {
                    for (slot, id) in ids.iter().copied().enumerate() {
                        if confirmed[slot] && !self.editor.is_plain_ttf_font(self.version, slot, id)? {
                            return Err(DocumentError::Unsupported);
                        }
                    }
                }
                self.editor.set_body_font_ids(captured.version, captured.range, ids)?
            }
            Err(DocumentError::Unsupported) => {
                let confirmed = snapshot.confirmed_ttf().ok_or(DocumentError::Unsupported)?;
                let names = std::array::from_fn(|slot| fonts.0[slot].as_str());
                self.editor.add_verified_ttf_to_body_fonts(captured.version, captured.range, names, *confirmed)?
            }
            Err(error) => return Err(error),
        };
        if self.version != version {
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
    pub(crate) fn choose_stored(&self, window: HWND, x: i32, y: i32) -> WinResult<Option<u16>> {
        choose_declaration(window, x, y, &self.declarations, self.current)
    }

    pub(crate) fn displayed_declarations(&self, recent: &RecentFonts) -> Vec<(u16, String)> {
        let mut declarations = Vec::with_capacity(self.declarations.len());
        for name in recent.visible(self.language) {
            // A name is reusable only when the current document resolves it unambiguously.
            let mut matches = self.declarations.iter().filter(|(_, candidate)| candidate == name);
            if let Some((id, _)) = matches.next() {
                if matches.next().is_none() {
                    declarations.push((*id, format!("최근 · {name}")));
                }
            }
        }
        for (id, name) in &self.declarations {
            if !declarations.iter().any(|(displayed, _)| displayed == id) {
                declarations.push((*id, name.clone()));
            }
        }
        declarations
    }

    /// Show the selector at screen coordinates without borrowing the Preview.
    pub(crate) fn choose(
        &self, window: HWND, screen_x: i32, screen_y: i32, recent: &RecentFonts,
    ) -> WinResult<Option<BodyFontChoice>> {
        let popup = build_popup(&self.displayed_declarations(recent), self.current)?;
        unsafe {
            AppendMenuW(popup.0, MF_SEPARATOR, 0, PCWSTR::null())?;
            for (id, label) in [
                (SAVE_REPRESENTATIVE, "선택의 대표 글꼴 저장 (&S)"),
                (APPLY_REPRESENTATIVE, "대표 글꼴 적용 (&A)"),
                (DISPLAY_OPTIONS, "최근 글꼴 표시 옵션…"),
            ] {
                let title: Vec<_> = label.encode_utf16().chain([0]).collect();
                AppendMenuW(popup.0, MF_STRING, id, PCWSTR(title.as_ptr()))?;
            }
        }
        let choice = unsafe {
            TrackPopupMenu(popup.0, TPM_RETURNCMD | TPM_NONOTIFY | TPM_WORKAREA, screen_x, screen_y, None, window, None)
        }.0;
        Ok(match choice as usize {
            DISPLAY_OPTIONS => Some(BodyFontChoice::DisplayOptions),
            SAVE_REPRESENTATIVE => Some(BodyFontChoice::SaveRepresentative),
            APPLY_REPRESENTATIVE => Some(BodyFontChoice::ApplyRepresentative),
            _ => u16::try_from(choice - 1).ok().map(BodyFontChoice::Declaration),
        })
    }
}

pub(crate) fn choose_declaration<Id: Copy + Into<u16>>(
    window: HWND, screen_x: i32, screen_y: i32, declarations: &[(Id, String)], current: Option<u16>,
) -> WinResult<Option<Id>> {
    if declarations.is_empty() {
        return Ok(None);
    }
    let popup = build_popup(declarations, current)?;
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    DECLARATION_POPUP_ANCHOR.set(Some((window, screen_x, screen_y)));
    let choice = unsafe {
        TrackPopupMenu(popup.0, TPM_RETURNCMD | TPM_NONOTIFY | TPM_WORKAREA, screen_x, screen_y, None, window, None)
    }.0;
    Ok(declarations.iter().find_map(|(id, _)| {
        let command: u16 = (*id).into();
        (i32::from(command) + 1 == choice).then_some(*id)
    }))
}

pub(crate) fn choose_named_item(window: HWND, screen_x: i32, screen_y: i32, labels: &[&str]) -> WinResult<Option<usize>> {
    let popup = Popup(unsafe { CreatePopupMenu()? });
    for (index, label) in labels.iter().enumerate() {
        let label = label.replace('&', "&&");
        let units: Vec<_> = label.encode_utf16().chain([0]).collect();
        unsafe { AppendMenuW(popup.0, MF_STRING, index + 1, PCWSTR(units.as_ptr()))? };
    }
    let command = unsafe {
        TrackPopupMenu(popup.0, TPM_RETURNCMD | TPM_NONOTIFY | TPM_WORKAREA, screen_x, screen_y, None, window, None)
    }.0;
    Ok(usize::try_from(command).ok().and_then(|id| id.checked_sub(1)).filter(|index| *index < labels.len()))
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
thread_local! {
    pub(crate) static DECLARATION_POPUP_ANCHOR: std::cell::Cell<Option<(HWND, i32, i32)>> = const { std::cell::Cell::new(None) };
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
    use jueony_editor_native::TextPosition;
    use crate::selection::Direction;
    use windows::Win32::UI::WindowsAndMessaging::{GetMenuItemCount, GetMenuStringW, MF_BYCOMMAND};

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

    #[test]
    fn an_installed_font_joins_the_document_and_takes_the_block() {
        let mut preview = Preview::new().unwrap();
        for unit in "앞글끝".encode_utf16() {
            preview.committed_unit(unit);
        }
        let paragraph = preview.caret.paragraph;
        let (inside, outside) = (TextPosition { paragraph, byte: 3 }, TextPosition { paragraph, byte: 6 });
        assert_eq!(preview.apply_installed_font(0, "Arial"), Err(DocumentError::InvalidRange), "no block");
        preview.move_horizontal(Direction::Left, false);
        preview.move_horizontal(Direction::Left, true);
        let original = preview.editor.body_font_ids_at(preview.version, inside).unwrap();
        // Latin only (slot 1, 글꼴 언어 2): the other slots keep their fonts.
        preview.apply_installed_font(2, "Arial").unwrap();
        let ids = preview.editor.body_font_ids_at(preview.version, inside).unwrap();
        let latin = preview.editor.font_declarations(preview.version, 1).unwrap();
        assert_eq!(latin.iter().find(|(id, _)| *id == ids[1]).map(|(_, name)| name.as_str()), Some("Arial"));
        assert_eq!((ids[0], ids[2]), (original[0], original[2]));
        assert_eq!(preview.editor.body_font_ids_at(preview.version, outside), Ok(original), "outside the block");
        // Choosing it again reuses the one face.
        preview.apply_installed_font(2, "Arial").unwrap();
        let count = preview.editor.font_declarations(preview.version, 1).unwrap().iter().filter(|(_, name)| name == "Arial").count();
        assert_eq!(count, 1);
    }
}
