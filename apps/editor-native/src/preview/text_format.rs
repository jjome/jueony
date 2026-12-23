//! 글자 모양, 문단 모양 and their direct commands wherever the caret or a block stands: the body (a
//! block across paragraphs too), table cells (merged and nested ones, F5 cell blocks), a chosen text
//! box, and the block a 머리말/꼬리말, 각주/미주 or 글상자 box left. Hangul 2024 runs the same
//! commands in all of these. Each change is one undo step and keeps the block.

use super::*;
use jueony_editor_native::text_format::{
    CharacterChange, FormatRequest, FormatTarget, NewList, NumberingSpec, ParagraphChange, ParagraphHead, TextLook,
};
use jueony_editor_native::{
    BodyCharacterEffects, BodyScript, CellConversionSpan, ConversionPlace, ParagraphFrame, ParagraphOptions, ParagraphTabs,
};

/// 한 줄로 입력, 다음 문단과 함께 and 문단 보호, as their commands switch them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ParagraphSwitch {
    SingleLine,
    KeepWithNext,
    KeepLines,
}

const WHITE: [u8; 3] = [255, 255, 255];

/// The numbering Hangul 2024 gives a paragraph when none is there yet.
const DEFAULT_LEVELS: [(&str, u8); 7] = [("^1.", 0), ("^2.", 8), ("^3)", 0), ("^4)", 8), ("(^5)", 0), ("(^6)", 8), ("^7", 1)];

/// 글자 겹치기, 숨은 설명 and the other 조판 부호 as a story box shows them; the paragraph does not
/// hold them as text.
fn is_story_mark(ch: char) -> bool {
    matches!(ch, '\u{FFFC}' | '\u{24D8}' | '\u{25A3}')
}

/// The paragraphs of `text`, a story box's lines, that `range` (in its bytes) reaches: each one's
/// number and the bytes taken of its own text.
fn story_lines(text: &str, range: Range<usize>) -> Vec<(usize, Range<usize>)> {
    let mut start = 0;
    text.split('\n').enumerate().filter_map(|(index, line)| {
        let from = start;
        start += line.len() + 1;
        let end = from + line.len();
        let reached = range.start <= end && range.end >= from && !(range.end == from && range.start < from);
        let own = |byte: usize| -> usize {
            line.get(..byte).map_or(0, |part| part.chars().filter(|ch| !is_story_mark(*ch)).map(char::len_utf8).sum())
        };
        reached.then(|| (index, own(range.start.max(from) - from)..own(range.end.min(end) - from)))
    }).collect()
}

/// Whether `target` is a bare caret, whose character settings go to the text typed next.
pub(super) fn is_caret(target: &FormatTarget) -> bool {
    match target {
        FormatTarget::Body { start, end } => start == end,
        FormatTarget::Cell(CellConversionSpan::Text(range)) => range.bytes.is_empty(),
        FormatTarget::Cell(CellConversionSpan::NestedText { bytes, .. }) => bytes.is_empty(),
        _ => false,
    }
}

/// `target`, a bare caret, moved to `byte` of its paragraph, or a block from there to `to`.
pub(super) fn caret_range(target: &FormatTarget, byte: usize, to: Option<usize>) -> Option<FormatTarget> {
    let bytes = byte..to.unwrap_or(byte);
    Some(match target {
        FormatTarget::Body { start, .. } => FormatTarget::Body {
            start: TextPosition { byte: bytes.start, ..*start }, end: TextPosition { byte: bytes.end, ..*start },
        },
        FormatTarget::Cell(CellConversionSpan::Text(range)) => {
            FormatTarget::Cell(CellConversionSpan::Text(CellTextRange { paragraph: range.paragraph, bytes }))
        }
        FormatTarget::Cell(CellConversionSpan::NestedText { address, .. }) => {
            FormatTarget::Cell(CellConversionSpan::NestedText { address: address.clone(), bytes })
        }
        _ => return None,
    })
}

fn caret_byte(target: &FormatTarget) -> Option<usize> {
    match target {
        FormatTarget::Body { end, .. } => Some(end.byte),
        FormatTarget::Cell(CellConversionSpan::Text(range)) => Some(range.bytes.end),
        FormatTarget::Cell(CellConversionSpan::NestedText { bytes, .. }) => Some(bytes.end),
        _ => None,
    }
}

impl Preview {
    /// Where a shape change goes when it is not one body paragraph: a cell, an F5 block, a chosen
    /// merged cell, a text box, the block a story box left, or a body block across paragraphs.
    pub(crate) fn story_format_target(&self) -> Option<FormatTarget> {
        if self.pending_high_surrogate.is_some() || self.has_read_only_direct_objects() {
            return None;
        }
        // A block over tables, pictures or sections: the body text it runs over.
        if self.has_read_only_body_span() {
            let (start, end) = self.read_only_body_endpoints()?;
            return Some(FormatTarget::Body { start, end });
        }
        if let Some(view) = self.active_cell_view() {
            return Some(FormatTarget::Cell(match view.location {
                CellViewLocation::Block { anchor, focus } if view.path.owners().is_empty() => CellConversionSpan::Block {
                    table: view.path.root(), first: (anchor.row, anchor.column), last: (focus.row, focus.column),
                },
                CellViewLocation::Block { anchor, focus } => {
                    let corner = CellViewLocation::Caret { cell: anchor, paragraph: 0, byte: 0 };
                    let (cell, _) = super::body_style_selection::nested_text_position(&view.path, corner)?;
                    CellConversionSpan::NestedBlock { cell, last: (focus.row, focus.column) }
                }
                CellViewLocation::Caret { cell, paragraph, byte } => {
                    let byte = byte as usize;
                    let anchor = view.text_anchor.map_or(byte, |anchor| anchor as usize);
                    let bytes = anchor.min(byte)..anchor.max(byte);
                    if view.path.owners().is_empty() {
                        let paragraph = CellParagraph {
                            table: view.path.root(), row: cell.row, column: cell.column, paragraph: paragraph as usize,
                        };
                        CellConversionSpan::Text(CellTextRange { paragraph, bytes })
                    } else {
                        let (address, _) = super::body_style_selection::nested_text_position(&view.path, view.location)?;
                        CellConversionSpan::NestedText { address, bytes }
                    }
                }
            }));
        }
        if let Some((start, end)) = self.cell_span() {
            return Some(FormatTarget::Cell(CellConversionSpan::Paragraphs { start, end }));
        }
        if let Some(CellFocus { caret, anchor }) = self.cell_focus {
            let anchor = anchor.unwrap_or(caret.byte);
            let bytes = caret.byte.min(anchor)..caret.byte.max(anchor);
            return Some(FormatTarget::Cell(CellConversionSpan::Text(CellTextRange { paragraph: caret.paragraph, bytes })));
        }
        if let Some(cell) = self.chosen_merged_cell() {
            let at = (cell.row, cell.column);
            return Some(FormatTarget::Cell(CellConversionSpan::Block { table: cell.table, first: at, last: at }));
        }
        if let Some((owner, text, (anchor, focus))) = self.story_conversion_block() {
            let lines = story_lines(&text, anchor.min(focus)..anchor.max(focus));
            let attached = |anchor, control, first: usize| lines.iter().map(|(line, bytes)| {
                (ConversionPlace::Attached { anchor, control, paragraph: first + line }, bytes.clone())
            }).collect();
            return Some(FormatTarget::Places(match owner {
                StoryBlockOwner::HeaderFooter(address) => attached(address.anchor, address.control, 0),
                StoryBlockOwner::Note(address) => attached(address.anchor, address.control, address.paragraph),
                StoryBlockOwner::TextBox(address) => {
                    let paragraph = self.selected_text_box_for_edit().ok()?.paragraph;
                    let place = ConversionPlace::Story { anchor: address.anchor, path: vec![(address.control, 0, paragraph)] };
                    vec![(place, lines.first()?.1.clone())]
                }
            }));
        }
        if self.text_box_focus.is_some() {
            let chosen = self.selected_text_box_for_edit().ok()?;
            return Some(FormatTarget::Places((0..=chosen.paragraph).map(|paragraph| {
                let path = vec![(chosen.owner.control, 0, paragraph)];
                (ConversionPlace::Story { anchor: chosen.owner.anchor, path }, 0..usize::MAX)
            }).collect()));
        }
        if let Some((_, _, owner)) = self.cell_text_box_focus.filter(|(version, _, _)| *version == self.version) {
            let place = |paragraph| (ConversionPlace::Story {
                anchor: owner.table.anchor,
                path: vec![(owner.table.control, owner.cell, owner.paragraph), (owner.control, 0, paragraph)],
            }, 0..usize::MAX);
            let places: Vec<_> = (0..256).map(place).take_while(|place| {
                self.editor.format_places(self.version, &FormatTarget::Places(vec![place.clone()])).is_ok()
            }).collect();
            return (!places.is_empty()).then_some(FormatTarget::Places(places));
        }
        if self.has_body_span() {
            let anchor = self.selection.anchor()?;
            let (start, end) = if body_order(anchor) <= body_order(self.caret) { (anchor, self.caret) } else { (self.caret, anchor) };
            return Some(FormatTarget::Body { start, end });
        }
        None
    }

    /// Where a shape change goes now: [`Self::story_format_target`], or the caret's body paragraph
    /// with the block in it.
    pub(crate) fn format_target(&self) -> Result<FormatTarget, DocumentError> {
        if let Some(target) = self.story_format_target() {
            return Ok(target);
        }
        if self.has_read_only_direct_objects() || self.has_read_only_body_span() || self.pending_high_surrogate.is_some()
            || self.cell_focus.is_some() || self.cell_view_active()
        {
            return Err(DocumentError::Unsupported);
        }
        let bytes = self.selected_bytes()?.unwrap_or(self.caret.byte..self.caret.byte);
        let paragraph = self.caret.paragraph;
        Ok(FormatTarget::Body { start: TextPosition { paragraph, byte: bytes.start }, end: TextPosition { paragraph, byte: bytes.end } })
    }

    /// The character and paragraph shape there.
    pub(crate) fn format_look(&self) -> Result<TextLook, DocumentError> {
        self.editor.text_look(self.version, &self.format_target()?)
    }

    pub(super) fn look_at(&self, target: &FormatTarget) -> Result<TextLook, DocumentError> {
        self.editor.text_look(self.version, target)
    }

    /// The text typed from `start` to the caret, when `pending` waited right there.
    pub(super) fn typed_range(&self, pending: &FormatTarget, start: usize) -> Option<FormatTarget> {
        let here = self.format_target().ok().filter(is_caret)?;
        let end = caret_byte(&here).filter(|end| *end > start)?;
        if caret_range(&here, start, None)? != *pending {
            return None;
        }
        caret_range(&here, start, Some(end))
    }

    /// Where text typed in a cell of a table inside a table cell starts.
    pub(super) fn nested_typing_start(&self) -> Option<usize> {
        let view = self.active_cell_view().filter(|view| !view.path.owners().is_empty())?;
        let CellViewLocation::Caret { byte, .. } = view.location else { return None };
        Some(view.text_anchor.map_or(byte, |anchor| anchor.min(byte)) as usize)
    }

    /// Applies a request as one undo step, the caret or block staying where it was; Ok(false) when
    /// nothing was left to change.
    pub(crate) fn apply_format(&mut self, request: &FormatRequest) -> Result<bool, DocumentError> {
        let version = self.editor.format_text(self.version, request)?;
        if version == self.version {
            return Ok(false);
        }
        self.show_formatted(version);
        Ok(true)
    }

    /// Shows `version`, in which only shapes changed, keeping the caret, the block and the chosen box.
    fn show_formatted(&mut self, version: DocumentVersion) {
        if let Some((path, location, anchor)) = self.active_cell_view().map(|view| (view.path.clone(), view.location, view.text_anchor)) {
            self.cell_view = None;
            self.refresh_story_page(version);
            let restored = match anchor {
                Some(anchor) => self.set_nested_text_selection(path, location, anchor),
                None => self.set_cell_view(path, location),
            };
            if restored.is_none() {
                self.show_notice("모양을 바꾸었지만 선택 위치를 다시 표시하지 못했습니다.");
            }
            return;
        }
        if let Some(focus) = self.cell_focus {
            let anchor = match self.cell_span() {
                Some((start, end)) => Some(if focus.caret == start { end } else { start }),
                None => focus.anchor.map(|byte| CellTextPosition { byte, ..focus.caret }),
            };
            self.publish_cell_caret(version, focus.caret);
            if let Some(anchor) = anchor {
                self.set_cell_span(focus.caret, anchor);
            }
            return;
        }
        if let Some(cell) = self.chosen_merged_cell() {
            self.refresh_story_page(version);
            self.merged_cell = Some((version, cell));
            return;
        }
        let block = self.story_conversion_block().is_some();
        if let Some((_, _, owner)) = self.text_box_focus {
            self.refresh_story_page(version);
            self.text_box_focus = self.page().map(|page| (version, page.index, owner));
        } else if let Some((_, _, owner)) = self.cell_text_box_focus {
            self.refresh_story_page(version);
            self.cell_text_box_focus = self.page().map(|page| (version, page.index, owner));
        } else if block {
            self.refresh_story_page(version);
        } else {
            let anchor = self.selection.anchor().filter(|_| self.has_body_span());
            if self.has_read_only_body_span() {
                let caret = self.caret;
                self.read_only_body_span = None;
                self.refresh_formatted_body(version);
                return self.restore_body_block(anchor, caret);
            }
            self.refresh_formatted_body(version);
            if anchor.is_some_and(|anchor| self.set_body_selection(self.caret, anchor, true).is_none()) {
                self.selection.clear();
                self.body_span_overlay = None;
            }
        }
        if block {
            self.renew_story_block();
        }
    }

    fn format_refused(&mut self, error: DocumentError, notice: &str) {
        self.show_notice(match error {
            DocumentError::ProtectedDocument => "수정 금지 상태이거나 보호 정책을 확인할 수 없습니다.",
            _ => notice,
        });
    }

    /// Changes the characters of the block, or with a bare caret the shape of the text typed next.
    pub(crate) fn change_characters(&mut self, change: CharacterChange, pend: impl FnOnce(&mut CharacterShape)) {
        let target = match self.format_target() {
            Ok(target) => target,
            Err(_) => return self.show_notice("글자 모양을 바꿀 글자를 블록으로 선택하거나 캐럿을 놓으세요."),
        };
        if is_caret(&target) {
            let Ok(captured) = self.character_shape_target() else {
                return self.show_notice("이 자리에서는 글자 모양을 바꿀 수 없습니다.");
            };
            let mut after = captured.shape.clone();
            pend(&mut after);
            return self.apply_character_shape(&captured, &after);
        }
        self.cancel_pending_input();
        if let Err(error) = self.apply_format(&FormatRequest::characters(target, change)) {
            self.format_refused(error, "선택한 글자의 모양을 바꿀 수 없습니다.");
        }
    }

    /// Changes the paragraphs the caret or block reaches; false (with a notice) when they could not be.
    pub(crate) fn change_paragraphs(&mut self, change: ParagraphChange) -> bool {
        match self.format_target().and_then(|target| self.apply_format(&FormatRequest::paragraphs(target, change))) {
            Ok(_) => true,
            Err(error) => {
                self.format_refused(error, "현재 문단의 모양을 바꿀 수 없습니다.");
                false
            }
        }
    }

    /// The shape shown now, or a notice when this place has none.
    fn shown_shape(&mut self) -> Option<CharacterShape> {
        let shape = self.character_shape_target().ok().map(|target| target.shape);
        if shape.is_none() {
            self.show_notice("이 자리에서는 글자 모양을 바꿀 수 없습니다.");
        }
        shape
    }

    /// 진하게, 기울임 and 밑줄 in a story or over several paragraphs: the block takes the opposite of
    /// its first letter.
    pub(super) fn toggle_story_character(&mut self, command: CharacterCommand) {
        let Some(look) = self.shown_shape() else { return };
        let mut change = CharacterChange::default();
        match command {
            CharacterCommand::Bold => change.bold = Some(!look.bold),
            CharacterCommand::Italic => change.italic = Some(!look.italic),
            CharacterCommand::Underline => change.underline = Some(!look.underline),
        }
        self.change_characters(change, |shape| match command {
            CharacterCommand::Bold => shape.bold = !look.bold,
            CharacterCommand::Italic => shape.italic = !look.italic,
            CharacterCommand::Underline => shape.underline = !look.underline,
        });
    }

    /// 취소선.
    pub(crate) fn toggle_strike(&mut self) {
        let Some(look) = self.shown_shape() else { return };
        self.change_characters(CharacterChange { strike: Some(!look.strike), ..Default::default() }, |shape| shape.strike = !look.strike);
    }

    /// 위 첨자 and 아래 첨자: a second press goes back to 보통 글자.
    pub(crate) fn toggle_script(&mut self, script: BodyScript) {
        let Some(look) = self.shown_shape() else { return };
        let wanted = if look.script == script { BodyScript::Normal } else { script };
        self.change_characters(CharacterChange { script: Some(wanted), ..Default::default() }, |shape| shape.script = wanted);
    }

    /// 글자 색 by a direct command (검정색으로, 빨강색으로, …).
    pub(crate) fn colour_characters(&mut self, rgb: [u8; 3]) {
        self.change_characters(CharacterChange { color: Some(rgb), ..Default::default() }, |shape| shape.color = rgb);
    }

    /// 자간 넓게/좁게 and 장평 넓게/좁게 by one percent, as Hangul's keys step them.
    pub(crate) fn step_character_width(&mut self, spacing: i8, ratio: i8) {
        self.change_characters(CharacterChange { spacing_step: spacing, ratio_step: ratio, ..Default::default() }, |shape| {
            shape.metrics.spacings = shape.metrics.spacings.map(|value| (value + spacing).clamp(-50, 50));
            shape.metrics.ratios = shape.metrics.ratios.map(|value| (i16::from(value) + i16::from(ratio)).clamp(50, 200) as u8);
        });
    }

    /// 글자 크기 크게/작게 over several paragraphs or in a story.
    pub(super) fn step_story_size(&mut self, delta: i32) {
        self.change_characters(CharacterChange { size_step: delta, ..Default::default() }, |shape| {
            shape.size = (shape.size + delta).clamp(100, 409_600);
        });
    }

    /// 다음 글꼴, 이전 글꼴 over several paragraphs or in a story: from the first letter's face of
    /// `language`, the one the list has next for every letter.
    pub(super) fn step_story_font(&mut self, language: usize, next: impl Fn(&[(u16, String)], u16) -> Option<u16>) -> Result<bool, DocumentError> {
        let target = self.format_target()?;
        let current = self.look_at(&target)?.fonts[language];
        let declarations = self.editor.font_declarations(self.version, language)?;
        let chosen = next(&declarations, current).ok_or(DocumentError::Unsupported)?;
        let fonts = std::array::from_fn(|slot| (slot == language).then_some(chosen));
        self.apply_format(&FormatRequest::characters(target, CharacterChange { fonts, ..Default::default() }))
    }

    /// 글자 테두리: a thin solid box round the block, or none when its first letter has one.
    pub(crate) fn toggle_character_border(&mut self) {
        let Ok(look) = self.format_look() else {
            return self.show_notice("글자 테두리를 넣을 글자를 블록으로 선택하세요.");
        };
        let boxed = look.frame.sides.iter().any(|side| side.0 != 0);
        let sides = if boxed { [(0, 0, [0, 0, 0]); 4] } else { [(1, 1, [0, 0, 0]); 4] };
        let frame = jueony_editor_native::CharacterFrame { sides, ..look.frame };
        self.change_characters(CharacterChange { frame: Some(frame), ..Default::default() }, |shape| shape.decoration = Some(frame));
    }

    /// 보통 모양 (Ctrl+Shift+Z, Alt+Shift+C) over any block, or for the text typed next at a caret:
    /// every 속성 goes off; 글꼴, 크기 and 색 stay.
    pub(crate) fn make_characters_plain(&mut self) {
        // Hangul 2024 (12-22) also puts the shadow colour back to its #B2B2B2.
        let plain = |effects: BodyCharacterEffects| BodyCharacterEffects {
            outline: 0, shadow: 0, emphasis: 0, emboss: false, engrave: false, shadow_color: [0xB2, 0xB2, 0xB2], ..effects
        };
        let off = plain(BodyCharacterEffects::default());
        let on = BodyCharacterEffects { outline: 1, shadow: 1, emphasis: 1, emboss: true, engrave: true, shadow_color: [0, 0, 0], ..off };
        let change = CharacterChange {
            bold: Some(false), italic: Some(false), underline: Some(false), strike: Some(false),
            script: Some(BodyScript::Normal), effects: Some((on, off)), ..Default::default()
        };
        self.change_characters(change, |shape| {
            (shape.bold, shape.italic, shape.underline, shape.strike) = (false, false, false, false);
            shape.script = BodyScript::Normal;
            shape.effects = shape.effects.map(plain);
        });
    }

    /// 형광펜 over the block. White takes it away, and with a bare caret takes away the whole
    /// highlighted run the caret is in.
    pub(crate) fn highlight_characters(&mut self, rgb: [u8; 3]) {
        let Ok(target) = self.format_target() else {
            return self.show_notice("형광펜을 칠할 글자를 먼저 블록으로 선택하세요.");
        };
        let target = if !is_caret(&target) {
            target
        } else if let Some(run) = self.highlight_at_caret().filter(|_| rgb == WHITE) {
            run
        } else {
            return self.show_notice(if rgb == WHITE {
                "지울 형광펜에 캐럿을 놓거나 글자를 블록으로 선택하세요."
            } else {
                "형광펜을 칠할 글자를 먼저 블록으로 선택하세요."
            });
        };
        self.cancel_pending_input();
        // Hangul 2024 keeps 형광펜 as marks around the text; white takes marks and shade off.
        let change = if rgb == WHITE {
            CharacterChange { shade: Some(rgb), ..Default::default() }
        } else {
            CharacterChange { pen: Some(rgb), ..Default::default() }
        };
        if let Err(error) = self.apply_format(&FormatRequest::characters(target, change)) {
            self.format_refused(error, "이 글자에는 형광펜을 칠할 수 없습니다.");
        }
    }

    fn highlight_at_caret(&self) -> Option<FormatTarget> {
        let (location, byte) = match self.cell_focus {
            Some(focus) => (DocumentSourceLocation::Cell(focus.caret.paragraph), focus.caret.byte),
            None => (DocumentSourceLocation::Body(self.caret.paragraph), self.caret.byte),
        };
        let (_, bytes) = self.editor.highlighted_runs(self.version).into_iter()
            .find(|(at, bytes)| *at == location && (bytes.start..=bytes.end).contains(&byte))?;
        caret_range(&self.format_target().ok()?, bytes.start, Some(bytes.end))
    }

    /// 이전/다음 형광펜: the caret goes to the start of the nearest highlighted text before or after
    /// it, round the document's end. None when nothing is highlighted.
    pub(crate) fn go_to_highlight(&mut self, forward: bool) -> Option<BodyCaretRect> {
        let order = |location: DocumentSourceLocation, byte: usize| match location {
            DocumentSourceLocation::Body(at) => (at.section, at.index, 0, 0, 0, 0, byte),
            DocumentSourceLocation::Cell(at) => {
                (at.table.anchor.section, at.table.anchor.index, at.table.control + 1, at.row, at.column, at.paragraph, byte)
            }
        };
        let here = match self.cell_focus {
            Some(focus) => order(DocumentSourceLocation::Cell(focus.caret.paragraph), focus.caret.byte),
            None => order(DocumentSourceLocation::Body(self.caret.paragraph), self.caret.byte),
        };
        let mut runs: Vec<_> = self.editor.highlighted_runs(self.version).into_iter()
            .map(|(location, bytes)| (order(location, bytes.start), location, bytes.start)).collect();
        runs.sort_by_key(|run| run.0);
        let found = if forward {
            runs.iter().find(|run| run.0 > here).or(runs.first())
        } else {
            runs.iter().rev().find(|run| run.0 < here).or(runs.last())
        };
        let Some(&(_, paragraph, byte)) = found else {
            self.show_notice("형광펜을 칠한 글자가 없습니다.");
            return None;
        };
        self.cell_view = None;
        self.move_caret_to_story(jueony_editor_native::StoryPosition { paragraph, byte })
    }

    /// 한 줄로 입력, 다음 문단과 함께 or 문단 보호: every paragraph of the block takes the opposite
    /// of the first one's setting. The new setting, or None when it could not change.
    pub(crate) fn switch_paragraph(&mut self, switch: ParagraphSwitch) -> Option<bool> {
        let options = self.format_look().ok()?.options;
        let set = |on: bool| match switch {
            ParagraphSwitch::SingleLine => ParagraphOptions { single_line: on, ..options },
            ParagraphSwitch::KeepWithNext => ParagraphOptions { keep_with_next: on, ..options },
            ParagraphSwitch::KeepLines => ParagraphOptions { keep_lines: on, ..options },
        };
        let on = !match switch {
            ParagraphSwitch::SingleLine => options.single_line,
            ParagraphSwitch::KeepWithNext => options.keep_with_next,
            ParagraphSwitch::KeepLines => options.keep_lines,
        };
        self.change_paragraphs(ParagraphChange { options: Some((set(!on), set(on))), ..Default::default() }).then_some(on)
    }

    /// 문단 모양 closed over a story or several paragraphs: what it changed, as one undo step.
    pub(crate) fn apply_story_paragraph_shape(
        &mut self, before: &ParagraphShape, after: &ParagraphShape, tabs: Option<ParagraphTabs>, frame: Option<ParagraphFrame>,
        outline: Option<Option<u8>>,
    ) {
        self.change_paragraphs(ParagraphChange {
            alignment: (before.alignment != after.alignment).then_some(after.alignment),
            geometry: (before.geometry != after.geometry).then_some((before.geometry, after.geometry)),
            line_spacing: (before.line_spacing != after.line_spacing).then_some(after.line_spacing),
            breaking: before.breaking.zip(after.breaking).filter(|(before, after)| before != after),
            options: before.options.zip(after.options).filter(|(before, after)| before != after),
            frame,
            tabs,
            head: outline.map(|level| level.map_or(ParagraphHead::None, ParagraphHead::Outline)),
            ..Default::default()
        });
    }

    /// The document's newest 문단 번호 with Hangul's own levels, or that numbering to add.
    fn default_numbering(&self) -> std::result::Result<ParagraphHead, NewList> {
        let spec = NumberingSpec::of_seven(DEFAULT_LEVELS);
        let known = self.editor.paragraph_numbering_previews(self.version).unwrap_or_default().into_iter().rev()
            .find(|(id, _)| self.editor.numbering_spec(self.version, *id).as_ref() == Some(&spec));
        known.map(|(id, _)| ParagraphHead::Number(id, 0)).ok_or(NewList::Numbering { spec, level: 0 })
    }

    /// 문단 번호 or 글머리표 적용/해제 in a story.
    pub(super) fn toggle_story_list(&mut self, list: BodyList) -> Result<ListToggled, DocumentError> {
        let head = self.format_look()?.head;
        let has = match list {
            BodyList::Numbering => matches!(head, ParagraphHead::Number(..)),
            BodyList::Bullet => matches!(head, ParagraphHead::Bullet(_)),
        };
        if has {
            return self.apply_list_head(ParagraphHead::None).map(|()| ListToggled::Off);
        }
        let wanted = match list {
            BodyList::Numbering => self.default_numbering(),
            BodyList::Bullet => Err(NewList::Bullet('\u{F06C}')),
        };
        match wanted {
            Ok(head) => self.apply_list_head(head)?,
            Err(new) => self.apply_new_list(new)?,
        }
        Ok(ListToggled::On)
    }

    /// Puts a list of the document, or none, on the paragraphs of the caret or block.
    pub(crate) fn apply_list_head(&mut self, head: ParagraphHead) -> Result<(), DocumentError> {
        let target = self.format_target()?;
        self.cancel_pending_input();
        let change = ParagraphChange { head: Some(head), ..Default::default() };
        self.apply_format(&FormatRequest::paragraphs(target, change)).map(|_| ())
    }

    /// Adds a 사용자 정의 numbering, bullet or picture bullet and puts it on the same paragraphs.
    pub(crate) fn apply_new_list(&mut self, list: NewList) -> Result<(), DocumentError> {
        let target = self.format_target()?;
        self.cancel_pending_input();
        self.apply_format(&FormatRequest::new_list(target, list)).map(|_| ())
    }

    /// A numbering's levels, for 사용자 정의 to start from.
    pub(crate) fn numbering_spec(&self, id: u16) -> Option<NumberingSpec> {
        self.editor.numbering_spec(self.version, id)
    }

    /// The document's picture bullets: each one's id and its picture.
    pub(crate) fn picture_bullets(&self) -> Vec<(u16, Vec<u8>)> {
        self.editor.picture_bullets(self.version)
    }

    /// 그림 글머리표 적용/해제: takes a picture bullet off, or puts the document's last one on.
    /// Ok(None) when the document has none yet, and the caller asks for a picture.
    pub(crate) fn toggle_picture_bullet(&mut self) -> Result<Option<ListToggled>, DocumentError> {
        let known: Vec<u16> = self.picture_bullets().into_iter().map(|(id, _)| id).collect();
        if matches!(self.format_look()?.head, ParagraphHead::Bullet(id) if known.contains(&id)) {
            return self.apply_list_head(ParagraphHead::None).map(|()| Some(ListToggled::Off));
        }
        let Some(&id) = known.last() else { return Ok(None) };
        self.apply_list_head(ParagraphHead::Bullet(id)).map(|()| Some(ListToggled::On))
    }

    /// 한 수준 증가/감소 in a story; Ok(None) when the paragraph has no level to step.
    pub(super) fn step_story_level(&mut self, step: i8) -> Result<Option<u8>, DocumentError> {
        let moved = |level: u8| {
            u8::try_from(i16::from(level) + i16::from(step)).ok().filter(|level| *level <= 9).ok_or(DocumentError::InvalidRange)
        };
        let (head, level) = match self.format_look()?.head {
            ParagraphHead::Number(id, level) => (ParagraphHead::Number(id, moved(level)?), moved(level)?),
            ParagraphHead::Outline(level) => (ParagraphHead::Outline(moved(level)?), moved(level)?),
            _ => return Ok(None),
        };
        self.apply_list_head(head).map(|()| Some(level))
    }

    /// 탭 넣기/탭 빼기: a tab before every paragraph's text in the block, or the one there taken away,
    /// as one undo step. Ok(false) when nothing changed.
    pub(crate) fn tab_block_lines(&mut self, add: bool) -> Result<bool, DocumentError> {
        let target = self.format_target()?;
        let places: Vec<ConversionPlace> = self.editor.format_places(self.version, &target)?.into_iter().map(|(place, _)| place).collect();
        let length = |preview: &Self, version, at: TextPosition| preview.editor.paragraph(version, at.paragraph).map_or(0, str::len);
        let ends = [Some(self.caret), self.selection.anchor()].map(|at| at.map(|at| (at, length(self, self.version, at))));
        let updated = self.editor.tab_paragraphs(self.version, &places, add)?;
        if updated == self.version {
            return Ok(false);
        }
        self.cancel_pending_input();
        if let FormatTarget::Body { .. } = target {
            // An end inside a paragraph moves with its letters; one at a paragraph's start stays there.
            let moved = ends.map(|end| end.map(|(at, before)| {
                let after = length(self, updated, at);
                let byte = if at.byte == 0 { 0 } else { (at.byte + after).saturating_sub(before).min(after) };
                TextPosition { byte, ..at }
            }));
            let [Some(caret), anchor] = moved else { return Ok(true) };
            self.apply_edit(Ok(EditReceipt { version: updated, caret }));
            if let Some(anchor) = anchor {
                self.set_body_selection(caret, anchor, true);
            }
            return Ok(true);
        }
        // An F5 block stays; a text block in a cell goes to its caret's paragraph start.
        self.cell_span = None;
        if let Some(focus) = self.cell_focus.as_mut() {
            (focus.caret.byte, focus.anchor) = (0, None);
        }
        if let Some(view) = self.cell_view.as_mut() {
            if let CellViewLocation::Caret { byte, .. } = &mut view.location {
                *byte = 0;
                view.text_anchor = None;
            }
        }
        self.show_formatted(updated);
        Ok(true)
    }

    /// Applies paragraph style `id` to every paragraph of the caret or block.
    pub(crate) fn apply_style_id(&mut self, id: u8) -> Result<bool, DocumentError> {
        let target = self.format_target()?;
        self.cancel_pending_input();
        self.apply_format(&FormatRequest::paragraphs(target, ParagraphChange { style: Some(id), ..Default::default() }))
    }

    /// 스타일마당: a set of styles over the document's, as one undo step.
    pub(crate) fn apply_style_set(&mut self, entries: &[jueony_editor_native::text_format::StyleSetEntry]) -> Result<bool, DocumentError> {
        let version = self.editor.apply_style_set(self.version, entries)?;
        if version == self.version {
            return Ok(false);
        }
        self.cancel_pending_input();
        self.show_formatted(version);
        Ok(true)
    }

    /// 스타일 모음 for the ribbon: every paragraph style's id and name with the shapes its tile shows.
    pub(crate) fn style_gallery(&self) -> Vec<(u8, String, Option<jueony_editor_native::ParagraphStyleDetails>)> {
        self.stored_body_styles().map(|(_, styles)| styles).unwrap_or_default().into_iter()
            .map(|(id, name)| (id, name, self.paragraph_style_details(id))).collect()
    }

    /// 문단 번호 새 번호로 시작 in a story: the paragraph's numbering again as a new list from 1.
    pub(super) fn restart_story_numbering(&mut self) -> Result<(), DocumentError> {
        let (spec, level) = match self.format_look()?.head {
            ParagraphHead::Number(id, level) => (self.numbering_spec(id).ok_or(DocumentError::Unsupported)?, level.min(9)),
            _ => (NumberingSpec::of_seven(DEFAULT_LEVELS), 0),
        };
        self.apply_new_list(NewList::Numbering { spec: NumberingSpec { start: 1, ..spec }, level })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_story_boxs_block_names_each_lines_own_bytes() {
        assert_eq!(story_lines("가나\n다라", 3..10), [(0, 3..6), (1, 0..3)]);
        assert_eq!(story_lines("가\u{FFFC}나", 3..9), [(0, 3..6)]);
        assert_eq!(story_lines("가\n나", 0..4), [(0, 0..3)]);
    }
}
