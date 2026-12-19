//! Reading and applying the 글자 모양 (character shape) of the selected body text.

use super::*;
use jueony_editor_native::{BodyScript, BodyUnderline, DocumentId, FontSlant, FontWeight};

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
    /// 장평, 자간, 상대 크기 and 글자 위치 per language slot.
    pub(crate) metrics: jueony_editor_native::BodyCharacterMetrics,
    /// 확장 settings; `None` where the engine cannot read them, and then they are left alone.
    pub(crate) effects: Option<jueony_editor_native::BodyCharacterEffects>,
    /// 음영 색 behind the text (white means none); `None` where it cannot be read.
    pub(crate) shade: Option<[u8; 3]>,
    /// 테두리/배경: each side's line, 면 색 and 무늬; `None` where they cannot be read.
    pub(crate) decoration: Option<jueony_editor_native::CharacterFrame>,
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

/// A 글자 모양 chosen at the caret with nothing selected, waiting for typing.
#[derive(Clone, Debug)]
pub(crate) struct PendingShape {
    at: TextPosition,
    document: DocumentId,
    /// The shape the typed text would otherwise get.
    before: CharacterShape,
    after: CharacterShape,
}

impl Preview {
    /// The shape waiting at the caret, if the caret is still where it was chosen.
    fn pending_shape_here(&self) -> Option<CharacterShape> {
        let pending = self.pending_shape.as_ref()?;
        (self.cell_focus.is_none() && pending.document == self.version.document
            && pending.at == TextPosition { paragraph: self.caret.paragraph, byte: self.caret.byte }
            && self.selected_bytes().ok().flatten().is_none_or(|bytes| bytes.is_empty()))
            .then(|| pending.after.clone())
    }

    /// With only a caret, changes the shape the next typing gets and returns true;
    /// with a selection returns false so the caller changes the selected text.
    pub(super) fn change_caret_shape(&mut self, change: impl FnOnce(&mut CharacterShape)) -> bool {
        let empty = matches!(self.selected_bytes(), Ok(None)) || matches!(self.selected_bytes(), Ok(Some(ref bytes)) if bytes.is_empty());
        if !empty || self.cell_focus.is_some() {
            return false;
        }
        let Ok(target) = self.character_shape_target() else { return false };
        let mut after = target.shape.clone();
        change(&mut after);
        self.apply_character_shape(&target, &after);
        true
    }

    /// Gives the waiting shape to text just typed from `start` to the caret.
    /// Typing anywhere else drops it, as moving the caret does in Hangul.
    pub(super) fn give_pending_shape(&mut self, start: usize) {
        let Some(pending) = self.pending_shape.clone() else { return };
        if self.cell_focus.is_some() || pending.document != self.version.document
            || pending.at.paragraph != self.caret.paragraph || pending.at.byte != start || self.caret.byte <= start
        {
            self.pending_shape = None;
            return;
        }
        let range = TextRange { paragraph: pending.at.paragraph, bytes: start..self.caret.byte };
        let target = CharacterShapeTarget { version: self.version, range, shape: pending.before.clone(), fonts: Vec::new() };
        self.apply_character_shape(&target, &pending.after);
    }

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
        let pending = self.pending_shape_here().map(|shape| (shape.fonts, shape.size));
        let ids = match pending { Some((fonts, _)) => fonts, None => self.editor.body_font_ids_at(self.version, at).ok()? };
        let name = self.editor.font_declarations(self.version, slot).ok()?
            .into_iter().find(|(id, _)| *id == ids[slot]).map(|(_, name)| name)?;
        let size = match pending { Some((_, size)) => size, None => self.editor.body_font_size_at(self.version, at).ok()? };
        let spacing = self.editor.body_percent_line_spacing(self.version, self.caret.paragraph).unwrap_or(160);
        Some((name, size, spacing))
    }

    /// The selected body text and its current character shape.
    pub(crate) fn character_shape_target(&self) -> Result<CharacterShapeTarget, DocumentError> {
        if self.cell_focus.is_some() {
            return Err(DocumentError::Unsupported);
        }
        // Without a selection the dialog still opens on the caret's shape, as in Hangul. A block
        // over paragraphs shows its first letter's.
        let range = match self.block_first_letter() {
            Some(at) => TextRange { paragraph: at.paragraph, bytes: at.byte..at.byte + 1 },
            None => TextRange { paragraph: self.caret.paragraph, bytes: self.selected_bytes()?.unwrap_or(self.caret.byte..self.caret.byte) },
        };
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
            metrics: self.editor.body_character_metrics_at(self.version, at).unwrap_or_default(),
            effects: self.editor.body_character_effects_at(self.version, at).ok(),
            shade: self.editor.body_shade_color_at(self.version, at).ok().map(|shade| [shade[0], shade[1], shade[2]]),
            decoration: self.editor.body_character_frame_at(self.version, at).ok(),
        };
        // A shape chosen at the caret with nothing selected is what the next typing gets.
        let shape = match self.pending_shape_here().filter(|_| range.bytes.is_empty()) {
            Some(pending) => pending,
            None => shape,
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
        if self.apply_block_character_shape(&target.shape, &CharacterShape { shade: Some(rgb), ..target.shape.clone() }) {
            return;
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
        if self.apply_block_character_shape(before, after) {
            return;
        }
        let range = target.range.clone();
        if range.bytes.is_empty() {
            // As in Hangul, a change with nothing selected applies to the text typed next here.
            let at = TextPosition { paragraph: range.paragraph, byte: range.bytes.start };
            let base = self.pending_shape.as_ref()
                .filter(|pending| pending.at == at && pending.document == self.version.document)
                .map_or_else(|| before.clone(), |pending| pending.before.clone());
            self.pending_shape = (*after != base).then(|| PendingShape {
                at, document: self.version.document, before: base, after: after.clone(),
            });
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
        if after.metrics != before.metrics {
            let result = self.editor.set_body_character_metrics(version, range.clone(), after.metrics);
            failed |= !step(&mut version, result);
        }
        if let Some(effects) = after.effects.filter(|effects| Some(*effects) != before.effects) {
            let result = self.editor.set_body_character_effects(version, range.clone(), effects);
            failed |= !step(&mut version, result);
        }
        if let Some(frame) = after.decoration.filter(|decoration| Some(*decoration) != before.decoration) {
            let result = self.editor.set_body_character_frame(version, range.clone(), frame);
            failed |= !step(&mut version, result);
        }
        if let Some(shade) = after.shade.filter(|shade| Some(*shade) != before.shade) {
            let result = self.editor.set_body_shade_color(version, range.clone(), shade);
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

#[cfg(test)]
mod pending_tests {
    use super::*;

    fn bold_at(preview: &Preview, byte: usize) -> bool {
        let at = TextPosition { paragraph: preview.caret.paragraph, byte };
        preview.editor.body_character_format_at(preview.version, at).unwrap().weight == FontWeight::Bold
    }

    #[test]
    fn a_shape_chosen_with_nothing_selected_goes_to_the_next_typing_only() {
        let mut preview = Preview::new().unwrap();
        assert!(preview.insert_character('a'));
        preview.toggle_character_format(CharacterCommand::Bold);
        assert!(preview.character_shape_target().unwrap().shape.bold, "the format bar shows the waiting bold");
        assert!(!bold_at(&preview, 0), "text already there keeps its shape");
        assert!(preview.insert_character('b'));
        assert!(preview.insert_character('c'));
        assert!(bold_at(&preview, 1) && bold_at(&preview, 2), "typed text takes the waiting bold");
        let target = preview.character_shape_target().unwrap();
        let mut larger = target.shape.clone();
        larger.size += 500;
        preview.apply_character_shape(&target, &larger);
        assert_eq!(preview.caret_format_summary().map(|(_, size, _)| size), Some(larger.size));
        preview.caret.byte = 0;
        assert_ne!(preview.caret_format_summary().map(|(_, size, _)| size), Some(larger.size), "moving away drops it");
        assert!(preview.insert_character('z'));
        assert!(!bold_at(&preview, 0), "typing elsewhere does not take it");
    }
}
