use super::Preview;
use jueony_editor_native::{BodyScript, DocumentError, DocumentVersion, TextPosition, TextRange};

impl Preview {
    pub(crate) fn adjust_selected_body_size(&mut self, delta: i32) {
        match self.edit_selected_body_size(delta) {
            Ok(version) if version != self.version => self.refresh_formatted_body(version),
            Ok(_) => {}
            Err(_) => self.show_notice("글자 크기를 바꿀 한 문단의 동일한 글자 모양 범위를 선택하세요."),
        }
    }

    fn edit_selected_body_size(&mut self, delta: i32) -> Result<DocumentVersion, DocumentError> {
        let range = self.single_body_shape_selection()?;
        let at = TextPosition { paragraph: range.paragraph, byte: range.bytes.start };
        let size = self.editor.body_font_size_at(self.version, at)?;
        if !(100..=20_000).contains(&size) {
            return Err(DocumentError::Unsupported);
        }
        let next = (size + delta).clamp(100, 20_000);
        if next == size {
            return Ok(self.version);
        }
        self.editor.set_body_font_size(self.version, range, next)
    }

    pub(crate) fn cycle_selected_body_script(&mut self) {
        match self.edit_selected_body_script() {
            Ok(version) => self.refresh_formatted_body(version),
            Err(_) => self.show_notice("첨자를 바꿀 한 문단의 동일한 글자 모양 범위를 선택하세요."),
        }
    }

    fn edit_selected_body_script(&mut self) -> Result<DocumentVersion, DocumentError> {
        let range = self.single_body_shape_selection()?;
        let at = TextPosition { paragraph: range.paragraph, byte: range.bytes.start };
        let next = match self.editor.body_script_at(self.version, at)? {
            BodyScript::Normal => BodyScript::Superscript,
            BodyScript::Superscript => BodyScript::Subscript,
            BodyScript::Subscript => BodyScript::Normal,
        };
        self.editor.set_body_script(self.version, range, next)
    }

    fn single_body_shape_selection(&self) -> Result<TextRange, DocumentError> {
        if self.cell_focus.is_some() || self.cell_view_active() || self.block_selection_active()
            || self.picture_focus.is_some() || self.rectangle_focus.is_some() || self.rectangle_pair_focus.is_some()
            || self.equation_focus.is_some() || self.text_box_focus.is_some() || self.merged_cell.is_some()
            || self.pending_high_surrogate.is_some()
        {
            return Err(DocumentError::Unsupported);
        }
        let bytes = self.selected_bytes()?.ok_or(DocumentError::InvalidRange)?;
        let range = TextRange { paragraph: self.caret.paragraph, bytes };
        if !self.editor.body_range_has_single_character_shape(self.version, range.clone())? {
            return Err(DocumentError::Unsupported);
        }
        Ok(range)
    }
}
