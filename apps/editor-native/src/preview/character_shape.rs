//! Reading and applying the 글자 모양 (character shape) of the selected body text.

use super::*;
use super::text_format::is_caret;
use jueony_editor_native::text_format::{CharacterChange, FormatRequest, FormatTarget, TextLook};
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
    /// Where it is when that is no single body paragraph (a cell, an F5 block, a text box, …).
    story: Option<FormatTarget>,
    pub(crate) shape: CharacterShape,
    /// Font declarations per language slot: (id, name).
    pub(crate) fonts: Vec<Vec<(u16, String)>>,
}

/// A 글자 모양 chosen at the caret with nothing selected, waiting for typing.
#[derive(Clone, Debug)]
pub(crate) struct PendingShape {
    at: FormatTarget,
    document: DocumentId,
    /// The shape the typed text would otherwise get.
    before: CharacterShape,
    after: CharacterShape,
}

impl Preview {
    /// The shape waiting at the caret, if the caret is still where it was chosen.
    fn pending_shape_here(&self) -> Option<CharacterShape> {
        let pending = self.pending_shape.as_ref()?;
        (pending.document == self.version.document && self.format_target().ok().as_ref() == Some(&pending.at))
            .then(|| pending.after.clone())
    }

    /// With only a caret, changes the shape the next typing gets and returns true;
    /// with a selection returns false so the caller changes the selected text.
    pub(super) fn change_caret_shape(&mut self, change: impl FnOnce(&mut CharacterShape)) -> bool {
        if !self.format_target().is_ok_and(|target| is_caret(&target)) {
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
        let typed = self.typed_range(&pending.at, start).filter(|_| pending.document == self.version.document);
        let Some(typed) = typed else {
            self.pending_shape = None;
            return;
        };
        let range = TextRange { paragraph: self.caret.paragraph, bytes: start..self.caret.byte };
        let story = (!matches!(typed, FormatTarget::Body { .. })).then_some(typed);
        let target = CharacterShapeTarget { version: self.version, range, story, shape: pending.before.clone(), fonts: Vec::new() };
        self.apply_character_shape(&target, &pending.after);
    }

    /// The caret's font name, size (hundredths of a point) and line spacing for the format bar.
    /// The caret paragraph's style name, for the format bar's style box.
    pub(crate) fn caret_style_name(&self) -> Option<String> {
        let story = self.story_format_target();
        if story.is_none() && self.cell_focus.is_some() {
            return None;
        }
        let id = match story {
            Some(target) => self.look_at(&target).ok()?.style,
            None => self.editor.paragraph_style(self.version, self.caret.paragraph).ok()?,
        };
        self.editor.paragraph_style_declarations(self.version).ok()?
            .into_iter().find(|(style, _)| *style == id).map(|(_, name)| name)
    }

    pub(crate) fn caret_format_summary(&self) -> Option<(String, i32, i32)> {
        self.caret_format_summary_in(0)
    }

    /// The caret's font in language `slot`, its size and its line spacing.
    pub(crate) fn caret_format_summary_in(&self, slot: usize) -> Option<(String, i32, i32)> {
        let slot = slot.min(6);
        if self.story_format_target().is_some() {
            let target = self.character_shape_target().ok()?;
            let name = target.fonts[slot].iter().find(|(id, _)| *id == target.shape.fonts[slot]).map(|(_, name)| name.clone())?;
            return Some((name, target.shape.size, self.format_look().ok()?.line_spacing));
        }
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
        if let Some(target) = self.story_format_target() {
            return self.story_shape_target(target);
        }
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
            // A line of another shape, colour or place is still an underline (위치 shows it).
            underline: self.editor.body_underline_at(self.version, at)? != BodyUnderline::Off,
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
        Ok(CharacterShapeTarget { version: self.version, range, story: None, shape, fonts })
    }

    fn story_shape_target(&self, target: FormatTarget) -> Result<CharacterShapeTarget, DocumentError> {
        let shape = match self.pending_shape_here().filter(|_| is_caret(&target)) {
            Some(pending) => pending,
            None => shape_of(&self.look_at(&target)?),
        };
        let fonts = (0..7).map(|language| self.editor.font_declarations(self.version, language).unwrap_or_default()).collect();
        let range = TextRange { paragraph: self.caret.paragraph, bytes: self.caret.byte..self.caret.byte };
        Ok(CharacterShapeTarget { version: self.version, range, story: Some(target), shape, fonts })
    }

    /// Applies every property of `after` that differs from the target's shape.
    pub(crate) fn apply_character_shape(&mut self, target: &CharacterShapeTarget, after: &CharacterShape) {
        if target.version != self.version {
            return self.show_notice("문서가 바뀌어 글자 모양을 적용하지 않았습니다.");
        }
        let before = &target.shape;
        // A block takes every setting; the plainer way is for what that one refuses.
        if let Some(story) = target.story.as_ref().filter(|story| !is_caret(story)) {
            if self.apply_format(&FormatRequest::characters(story.clone(), change_between(before, after))).is_ok() {
                return;
            }
        }
        if self.apply_block_character_shape(before, after) {
            return;
        }
        let range = target.range.clone();
        let caret = match &target.story {
            Some(story) => is_caret(story).then(|| story.clone()),
            None => range.bytes.is_empty().then(|| {
                let at = TextPosition { paragraph: range.paragraph, byte: range.bytes.start };
                FormatTarget::Body { start: at, end: at }
            }),
        };
        if let Some(at) = caret {
            // As in Hangul, a change with nothing selected applies to the text typed next here.
            let base = self.pending_shape.as_ref()
                .filter(|pending| pending.at == at && pending.document == self.version.document)
                .map_or_else(|| before.clone(), |pending| pending.before.clone());
            self.pending_shape = (*after != base).then(|| PendingShape {
                at, document: self.version.document, before: base, after: after.clone(),
            });
            return;
        }
        if let Some(story) = &target.story {
            let request = FormatRequest::characters(story.clone(), change_between(before, after));
            if self.apply_format(&request).is_err() {
                self.show_notice("이 글자에는 글자 모양을 적용할 수 없습니다.");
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
        let body = |byte| TextPosition { paragraph: range.paragraph, byte };
        let whole = FormatTarget::Body { start: body(range.bytes.start), end: body(range.bytes.end) };
        // 밑줄 위치: the effects edit keeps each run's line where it is, so a move above or below the
        // text goes through the edit that looks at every run's own line.
        if let (Some(old), Some(now)) = (before.effects, after.effects) {
            if after.underline && old.underline_top != now.underline_top {
                let other = jueony_editor_native::BodyCharacterEffects { underline_top: !now.underline_top, ..now };
                let moved = CharacterChange { effects: Some((other, now)), ..Default::default() };
                failed |= self.apply_format(&FormatRequest::characters(whole.clone(), moved)).is_err();
            }
        }
        // What the one-paragraph edits refuse goes through the edit every story uses.
        if failed && self.apply_format(&FormatRequest::characters(whole, change_between(before, after))).is_err() {
            self.show_notice("일부 글자 모양은 이 문서에 적용할 수 없습니다.");
        }
    }
}

fn shape_of(look: &TextLook) -> CharacterShape {
    CharacterShape {
        size: look.size,
        fonts: look.fonts,
        bold: look.bold,
        italic: look.italic,
        underline: look.underline,
        strike: look.strike,
        script: look.script,
        color: look.color,
        metrics: look.metrics,
        effects: Some(look.effects),
        shade: Some(look.shade),
        decoration: Some(look.frame),
    }
}

/// What turns `before` into `after`, setting by setting.
fn change_between(before: &CharacterShape, after: &CharacterShape) -> CharacterChange {
    fn changed<T: PartialEq + Copy>(before: T, after: T) -> Option<T> {
        (before != after).then_some(after)
    }
    CharacterChange {
        bold: changed(before.bold, after.bold),
        italic: changed(before.italic, after.italic),
        underline: changed(before.underline, after.underline),
        strike: changed(before.strike, after.strike),
        script: changed(before.script, after.script),
        size: changed(before.size, after.size),
        fonts: std::array::from_fn(|slot| changed(before.fonts[slot], after.fonts[slot])),
        color: changed(before.color, after.color),
        shade: after.shade.filter(|shade| Some(*shade) != before.shade),
        metrics: (before.metrics != after.metrics).then_some((before.metrics, after.metrics)),
        effects: before.effects.zip(after.effects).filter(|(before, after)| before != after),
        frame: after.decoration.filter(|frame| Some(*frame) != before.decoration),
        ..Default::default()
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
