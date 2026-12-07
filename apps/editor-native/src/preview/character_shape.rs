//! Reading and applying the 글자 모양 (character shape) of the selected body text.

use super::*;
use jueony_editor_native::{BodyScript, BodyUnderline, FontSlant, FontWeight};

/// The character shape shown and edited by the 글자 모양 dialog.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CharacterShape {
    /// Base size in hundredths of a point.
    pub(crate) size: i32,
    /// Document-local font IDs for the seven language slots.
    pub(crate) fonts: [u16; 7],
    pub(crate) bold: bool,
    pub(crate) italic: bool,
    pub(crate) underline: bool,
    pub(crate) strike: bool,
    pub(crate) script: BodyScript,
    pub(crate) color: [u8; 3],
}

/// Where a 글자 모양 change applies and what it started from.
#[derive(Clone, Debug)]
pub(crate) struct CharacterShapeTarget {
    version: DocumentVersion,
    range: TextRange,
    pub(crate) shape: CharacterShape,
    /// Font declarations per language slot: (id, name).
    pub(crate) fonts: Vec<Vec<(u16, String)>>,
}

impl Preview {
    /// The caret's font name, size (hundredths of a point) and line spacing for the format bar.
    /// The caret paragraph's style name, for the format bar's style box.
    pub(crate) fn caret_style_name(&self) -> Option<String> {
        if self.cell_focus.is_some() {
            return None;
        }
        let id = self.editor.paragraph_style(self.version, self.caret.paragraph).ok()?;
        self.editor.paragraph_style_declarations(self.version).ok()?
            .into_iter().find(|(style, _)| *style == id).map(|(_, name)| name)
    }

    pub(crate) fn caret_format_summary(&self) -> Option<(String, i32, i32)> {
        self.caret_format_summary_in(0)
    }

    /// The caret's font in language `slot`, its size and its line spacing.
    pub(crate) fn caret_format_summary_in(&self, slot: usize) -> Option<(String, i32, i32)> {
        let slot = slot.min(6);
        if self.cell_focus.is_some() {
            return None;
        }
        let at = TextPosition { paragraph: self.caret.paragraph, byte: self.caret.byte };
        let ids = self.editor.body_font_ids_at(self.version, at).ok()?;
        let name = self.editor.font_declarations(self.version, slot).ok()?
            .into_iter().find(|(id, _)| *id == ids[slot]).map(|(_, name)| name)?;
        let size = self.editor.body_font_size_at(self.version, at).ok()?;
        let spacing = self.editor.body_percent_line_spacing(self.version, self.caret.paragraph).unwrap_or(160);
        Some((name, size, spacing))
    }

    /// The selected body text and its current character shape.
    pub(crate) fn character_shape_target(&self) -> Result<CharacterShapeTarget, DocumentError> {
        if self.cell_focus.is_some() {
            return Err(DocumentError::Unsupported);
        }
        // Without a selection the dialog still opens on the caret's shape, as in Hangul.
        let bytes = self.selected_bytes()?.unwrap_or(self.caret.byte..self.caret.byte);
        let range = TextRange { paragraph: self.caret.paragraph, bytes };
        let at = TextPosition { paragraph: range.paragraph, byte: range.bytes.start };
        let format = self.editor.body_character_format_at(self.version, at)?;
        let color = self.editor.body_text_color_at(self.version, at)?;
        let shape = CharacterShape {
            size: self.editor.body_font_size_at(self.version, at)?,
            fonts: self.editor.body_font_ids_at(self.version, at)?,
            bold: format.weight == FontWeight::Bold,
            italic: format.slant == FontSlant::Italic,
            underline: self.editor.body_underline_at(self.version, at)? == BodyUnderline::Single,
            strike: self.editor.body_strike_at(self.version, at)?.unwrap_or(false),
            script: self.editor.body_script_at(self.version, at)?,
            color: [color[0], color[1], color[2]],
        };
        let fonts = (0..7).map(|language| self.editor.font_declarations(self.version, language).unwrap_or_default()).collect();
        Ok(CharacterShapeTarget { version: self.version, range, shape, fonts })
    }

    /// 형광펜: shades the target's text with `rgb`; white removes the shade.
    pub(crate) fn apply_highlight(&mut self, target: &CharacterShapeTarget, rgb: [u8; 3]) {
        if target.version != self.version {
            return self.show_notice("문서가 바뀌어 형광펜을 칠하지 않았습니다.");
        }
        if target.range.bytes.is_empty() {
            return self.show_notice("형광펜을 칠할 본문을 먼저 선택하세요.");
        }
        match self.editor.set_body_shade_color(self.version, target.range.clone(), rgb) {
            Ok(version) if version != self.version => self.refresh_formatted_body(version),
            Ok(_) => {}
            Err(_) => self.show_notice("이 본문에는 형광펜을 칠할 수 없습니다."),
        }
    }

    /// Applies every property of `after` that differs from the target's shape.
    pub(crate) fn apply_character_shape(&mut self, target: &CharacterShapeTarget, after: &CharacterShape) {
        if target.version != self.version {
            return self.show_notice("문서가 바뀌어 글자 모양을 적용하지 않았습니다.");
        }
        let before = &target.shape;
        let range = target.range.clone();
        if range.bytes.is_empty() {
            if after != before {
                self.show_notice("글자 모양을 바꿀 본문을 먼저 선택하세요.");
            }
            return;
        }
        let mut version = self.version;
        let mut step = |version: &mut DocumentVersion, result: Result<DocumentVersion, DocumentError>| -> bool {
            match result {
                Ok(next) => {
                    *version = next;
                    true
                }
                Err(_) => false,
            }
        };
        let mut failed = false;
        if after.size != before.size {
            let result = self.editor.set_body_font_size(version, range.clone(), after.size);
            failed |= !step(&mut version, result);
        }
        if after.fonts != before.fonts {
            let result = self.editor.set_body_font_ids(version, range.clone(), after.fonts);
            failed |= !step(&mut version, result);
        }
        if after.bold != before.bold || after.italic != before.italic {
            let format = jueony_editor_native::CharacterFormat {
                weight: (after.bold != before.bold).then_some(if after.bold { FontWeight::Bold } else { FontWeight::Regular }),
                slant: (after.italic != before.italic).then_some(if after.italic { FontSlant::Italic } else { FontSlant::Upright }),
            };
            let result = self.editor.set_body_character_format(FormatBodyText { version, range: range.clone(), format });
            failed |= !step(&mut version, result);
        }
        if after.underline != before.underline {
            let result = self.editor.set_body_underline(version, range.clone(), after.underline);
            failed |= !step(&mut version, result);
        }
        if after.strike != before.strike {
            let result = self.editor.set_body_strike(version, range.clone(), after.strike);
            failed |= !step(&mut version, result);
        }
        if after.script != before.script {
            let result = self.editor.set_body_script(version, range.clone(), after.script);
            failed |= !step(&mut version, result);
        }
        if after.color != before.color {
            let result = self.editor.set_body_text_color(version, range.clone(), after.color);
            failed |= !step(&mut version, result);
        }
        if version != self.version {
            self.refresh_formatted_body(version);
        }
        if failed {
            self.show_notice("일부 글자 모양은 이 문서에 적용할 수 없습니다.");
        }
    }
}
