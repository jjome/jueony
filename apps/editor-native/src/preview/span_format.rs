//! 글자 모양 and 문단 모양 over a block that runs across paragraphs, tables and pictures (모두 선택
//! too): the body text takes the change, text in tables keeps its shape, as in Hangul.

use super::character_shape::CharacterShape;
use super::paragraph_shape::ParagraphShape;
use super::*;
use jueony_editor_native::clip_model::{ClipEdit, ClipSpot, SpanFormat};

impl Preview {
    fn body_block(&self) -> Option<(TextPosition, TextPosition)> {
        if self.cell_focus.is_some() || self.cell_view_active() || !self.has_body_span() {
            return None;
        }
        let anchor = self.selection.anchor()?;
        Some(if body_order(anchor) < body_order(self.caret) { (anchor, self.caret) } else { (self.caret, anchor) })
    }

    /// The first letter of a block over paragraphs whose shape can be read.
    pub(super) fn block_first_letter(&self) -> Option<TextPosition> {
        let (start, end) = self.body_block()?;
        for section in start.paragraph.section..=end.paragraph.section {
            let first = if section == start.paragraph.section { start.paragraph.index } else { 0 };
            for index in first.. {
                let paragraph = Paragraph { section, index };
                let Ok(text) = self.editor.paragraph(self.version, paragraph) else { break };
                let at = TextPosition { paragraph, byte: if paragraph == start.paragraph { start.byte } else { 0 } };
                if at.byte < text.len() && self.editor.body_character_format_at(self.version, at).is_ok()
                    && self.editor.body_font_size_at(self.version, at).is_ok()
                {
                    return Some(at);
                }
                if paragraph == end.paragraph {
                    break;
                }
            }
        }
        None
    }

    /// Formats the block; false when there is no block over paragraphs.
    pub(super) fn format_block(&mut self, format: &SpanFormat) -> bool {
        let Some((start, end)) = self.body_block() else { return false };
        if *format == SpanFormat::default() {
            return true;
        }
        let (anchor, caret) = (self.selection.anchor(), self.caret);
        let edit = ClipEdit::Format { start: &ClipSpot::from(start), end: &ClipSpot::from(end), format };
        let result = self.editor.check_document_edit_policy(self.version).and_then(|()| self.editor.clip_edit(self.version, edit));
        match result {
            Ok((version, _)) => {
                self.cancel_pending_input();
                self.read_only_body_span = None;
                self.body_span_overlay = None;
                self.refresh_formatted_body(version);
                self.restore_body_block(anchor, caret);
            }
            Err(_) => self.show_notice("선택한 본문의 모양을 바꾸지 못했습니다. 원문은 유지됩니다."),
        }
        true
    }

    /// Ctrl+B, I, U over the block: the first letter decides which way they all go.
    pub(super) fn toggle_block_format(&mut self, command: CharacterCommand) -> bool {
        if self.body_block().is_none() {
            return false;
        }
        let Some(at) = self.block_first_letter() else { return false };
        let Ok(shape) = self.editor.body_character_format_at(self.version, at) else { return false };
        let mut format = SpanFormat::default();
        match command {
            CharacterCommand::Bold => format.bold = Some(shape.weight != FontWeight::Bold),
            CharacterCommand::Italic => format.italic = Some(shape.slant != FontSlant::Italic),
            CharacterCommand::Underline => {
                format.underline = Some(self.editor.body_underline_at(self.version, at).is_ok_and(|line| line == BodyUnderline::Off));
            }
        }
        self.format_block(&format)
    }

    /// What differs between the block's first shape and the one chosen for it.
    pub(super) fn apply_block_character_shape(&mut self, before: &CharacterShape, after: &CharacterShape) -> bool {
        if self.body_block().is_none() {
            return false;
        }
        let changed = |differs: bool, value: bool| differs.then_some(value);
        self.format_block(&SpanFormat {
            bold: changed(after.bold != before.bold, after.bold),
            italic: changed(after.italic != before.italic, after.italic),
            underline: changed(after.underline != before.underline, after.underline),
            strike: changed(after.strike != before.strike, after.strike),
            script: (after.script != before.script).then_some(after.script),
            size: (after.size != before.size).then_some(after.size),
            fonts: (after.fonts != before.fonts).then_some(after.fonts),
            color: (after.color != before.color).then_some(after.color),
            shade: after.shade.filter(|shade| Some(*shade) != before.shade),
            metrics: (after.metrics != before.metrics).then_some(after.metrics),
            ..SpanFormat::default()
        })
    }

    pub(super) fn apply_block_paragraph_shape(&mut self, before: &ParagraphShape, after: &ParagraphShape) -> bool {
        if self.body_block().is_none() {
            return false;
        }
        let (old, new) = (before.geometry, after.geometry);
        let changed = |old: i32, new: i32| (old != new).then_some(new);
        self.format_block(&SpanFormat {
            alignment: (after.alignment != before.alignment).then_some(after.alignment),
            margin_left: changed(old.margin_left, new.margin_left),
            margin_right: changed(old.margin_right, new.margin_right),
            indent: changed(old.indent, new.indent),
            spacing_before: changed(old.spacing_before, new.spacing_before),
            spacing_after: changed(old.spacing_after, new.spacing_after),
            percent_line_spacing: (after.line_spacing != before.line_spacing).then_some(after.line_spacing as u16),
            ..SpanFormat::default()
        })
    }

    pub(super) fn align_block(&mut self, alignment: ParagraphAlignment) -> bool {
        self.body_block().is_some() && self.format_block(&SpanFormat { alignment: Some(alignment), ..SpanFormat::default() })
    }
}
