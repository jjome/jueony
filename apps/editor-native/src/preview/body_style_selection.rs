use std::sync::Arc;

use jueony_editor_native::{DocumentError, DocumentVersion, TextRange};
use windows::{Win32::Foundation::HWND, core::Result as WinResult};

use super::Preview;
use super::body_font_menu::choose_declaration;

pub(crate) struct BodyStyleSelection {
    owner: Arc<()>,
    version: DocumentVersion,
    range: TextRange,
    pub(crate) current: u8,
    pub(crate) declarations: Vec<(u8, String)>,
}

impl BodyStyleSelection {
    pub(crate) fn choose(&self, window: HWND, screen_x: i32, screen_y: i32) -> WinResult<Option<u8>> {
        choose_declaration(window, screen_x, screen_y, &self.declarations, Some(u16::from(self.current)))
    }
}

impl Preview {
    pub(crate) fn stored_body_styles(
        &self,
    ) -> Result<(DocumentVersion, Vec<(u8, String)>), DocumentError> {
        Ok((self.version, self.editor.paragraph_style_declarations(self.version)?))
    }

    pub(crate) fn export_body_style(
        &self, version: DocumentVersion, style: u8, name: &str, path: std::path::PathBuf,
    ) -> Result<(), jueony_editor_native::FileError> {
        if self.version != version {
            return Err(jueony_editor_native::FileError::Document(DocumentError::StaleVersion));
        }
        self.editor.export_paragraph_style_copy(version, style, name, path)?;
        Ok(())
    }

    pub(crate) fn import_body_style(
        &mut self, version: DocumentVersion, source: &[u8], id: u8, name: &str,
    ) -> Result<(), DocumentError> {
        if self.version != version {
            return Err(DocumentError::StaleVersion);
        }
        let (version, _) = self.editor.import_paragraph_style(version, source, id, name)?;
        self.refresh_formatted_body(version);
        Ok(())
    }

    pub(crate) fn capture_body_style_selection(&self) -> Result<BodyStyleSelection, DocumentError> {
        if self.cell_view_active() {
            return Err(DocumentError::Unsupported);
        }
        let bytes = self.selected_bytes()?.ok_or(DocumentError::InvalidRange)?;
        let range = TextRange { paragraph: self.caret.paragraph, bytes };
        Ok(BodyStyleSelection {
            owner: self.formatting_owner.clone(),
            version: self.version,
            current: self.editor.paragraph_style(self.version, range.paragraph)?,
            declarations: self.editor.paragraph_style_declarations(self.version)?,
            range,
        })
    }

    pub(crate) fn apply_body_style_selection(
        &mut self, captured: BodyStyleSelection, style_id: u8,
    ) -> Result<(), DocumentError> {
        self.validate_body_style_selection(&captured)?;
        if !captured.declarations.iter().any(|(id, _)| *id == style_id) {
            return Err(DocumentError::InvalidRange);
        }
        let version = self.editor.set_paragraph_style(captured.version, captured.range.paragraph, style_id)?;
        if version != self.version {
            self.refresh_formatted_body(version);
        }
        Ok(())
    }

    pub(crate) fn create_body_style_from_selection(
        &mut self, captured: BodyStyleSelection, name: &str,
    ) -> Result<(), DocumentError> {
        self.validate_body_style_selection(&captured)?;
        let (version, _) = self.editor.create_paragraph_style(captured.version, captured.current, name)?;
        self.refresh_formatted_body(version);
        Ok(())
    }

    fn validate_body_style_selection(&self, captured: &BodyStyleSelection) -> Result<(), DocumentError> {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::Direction;
    use jueony_editor_native::{BodyUnderline, ParagraphAlignment, TextPosition};

    #[test]
    fn body_style_selection_preserves_direct_formats_and_roundtrips() {
        let mut preview = Preview::new().unwrap();
        for unit in "앞한📝끝".encode_utf16() {
            preview.committed_unit(unit);
        }
        assert!(matches!(preview.capture_body_style_selection(), Err(DocumentError::InvalidRange)));
        let paragraph = preview.caret.paragraph;
        let at = |byte| TextPosition { paragraph, byte };
        preview.align_body_paragraph(ParagraphAlignment::Center);
        preview.move_horizontal(Direction::Left, false);
        preview.move_horizontal(Direction::Left, true);
        preview.toggle_character_format(super::super::CharacterCommand::Underline);
        preview.move_horizontal(Direction::Left, true);
        assert_eq!(preview.selected_bytes().unwrap(), Some(3..10));
        let caret = preview.caret;
        let anchor = preview.selection.anchor();
        let version = preview.version;
        let capture = preview.capture_body_style_selection().unwrap();
        let original = capture.current;
        let target = capture.declarations.iter().find(|(id, name)| *id != original && name == "본문").unwrap().0;

        let invalid = preview.capture_body_style_selection().unwrap();
        assert_eq!(preview.apply_body_style_selection(invalid, u8::MAX), Err(DocumentError::InvalidRange));
        let wrong_selection = preview.capture_body_style_selection().unwrap();
        preview.move_horizontal(Direction::Right, true);
        assert_eq!(preview.apply_body_style_selection(wrong_selection, target), Err(DocumentError::InvalidRange));
        preview.move_horizontal(Direction::Left, true);
        assert_eq!(preview.version, version);
        let stale = preview.capture_body_style_selection().unwrap();
        preview.apply_body_style_selection(capture, target).unwrap();
        assert_eq!(preview.version.revision, version.revision + 1);
        assert_eq!(preview.caret, caret);
        assert_eq!(preview.selection.anchor(), anchor);
        assert_eq!(preview.selected_bytes().unwrap(), Some(3..10));
        assert_eq!(preview.apply_body_style_selection(stale, original), Err(DocumentError::StaleVersion));
        let styled_version = preview.version;
        let same = preview.capture_body_style_selection().unwrap();
        preview.apply_body_style_selection(same, target).unwrap();
        assert_eq!(preview.version, styled_version);

        let scratch = tempfile::tempdir().unwrap();
        for extension in ["hwp", "hwpx"] {
            let output = scratch.path().join(format!("style.{extension}"));
            preview.save_new_file(output.clone()).unwrap();
            let mut reopened = Preview::new().unwrap();
            reopened.open_file(output).unwrap();
            let current = reopened.version;
            assert_eq!(reopened.editor.paragraph(current, paragraph), Ok("앞한📝끝"));
            assert_eq!(reopened.editor.paragraph_style(current, paragraph), Ok(target));
            assert_eq!(reopened.editor.paragraph_alignment(current, paragraph), Ok(ParagraphAlignment::Center));
            assert_eq!(reopened.editor.body_underline_at(current, at(3)), Ok(BodyUnderline::Off));
            assert_eq!(reopened.editor.body_underline_at(current, at(6)), Ok(BodyUnderline::Single));
            assert_eq!(reopened.editor.body_underline_at(current, at(10)), Ok(BodyUnderline::Off));
        }
        preview.restore_history(false);
        assert_eq!(preview.editor.paragraph_style(preview.version, paragraph), Ok(original));
        assert_eq!(preview.editor.body_underline_at(preview.version, at(6)), Ok(BodyUnderline::Single));
        preview.restore_history(true);
        assert_eq!(preview.editor.paragraph_style(preview.version, paragraph), Ok(target));
    }
}
