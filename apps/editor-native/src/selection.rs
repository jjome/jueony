use jueony_editor_native::{TextPosition, TextRange};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidSelection;

#[derive(Clone, Copy, Default)]
pub struct BodySelection {
    anchor: Option<TextPosition>,
    read_only: bool,
}

/// Inclusive paragraph endpoints, with half-open UTF-8 byte boundaries.
#[derive(Debug, Eq, PartialEq)]
pub struct BodySpan {
    pub start: TextPosition,
    pub end: TextPosition,
}

#[derive(Debug, Eq, PartialEq)]
pub struct BodyPaste {
    pub span: BodySpan,
    pub paragraphs: Vec<String>,
    pub caret: TextPosition,
}

impl BodySpan {
    /// Prepare the whole replacement before starting a document transaction.
    /// The caller must recheck the snapshot version and apply the span as one edit.
    /// Paragraphs contain only the inserted text, without the surrounding source text.
    pub fn prepare_paste(
        self, section: usize, source: &[&str], clipboard: &str,
    ) -> Result<BodyPaste, InvalidSelection> {
        let start = self.start;
        let end = self.end;
        if start.paragraph.section != section || end.paragraph.section != section
            || (start.paragraph.index, start.byte) > (end.paragraph.index, end.byte)
            || clipboard.is_empty() || clipboard.contains('\0')
        {
            return Err(InvalidSelection);
        }
        validate_boundary(start.byte, source.get(start.paragraph.index).ok_or(InvalidSelection)?)?;
        validate_boundary(end.byte, source.get(end.paragraph.index).ok_or(InvalidSelection)?)?;
        let normalized = clipboard.replace("\r\n", "\n").replace('\r', "\n");
        let paragraphs: Vec<_> = normalized.split('\n').map(str::to_owned).collect();
        let index = start.paragraph.index.checked_add(paragraphs.len() - 1).ok_or(InvalidSelection)?;
        let byte = if paragraphs.len() == 1 {
            start.byte.checked_add(paragraphs[0].len()).ok_or(InvalidSelection)?
        } else {
            paragraphs.last().unwrap().len()
        };
        let caret = TextPosition { paragraph: jueony_editor_native::Paragraph { section, index }, byte };
        Ok(BodyPaste { span: self, paragraphs, caret })
    }
}

impl BodySelection {
    pub(crate) fn read_only_section(anchor: TextPosition) -> Self {
        Self { anchor: Some(anchor), read_only: true }
    }

    pub(crate) fn is_read_only(self) -> bool {
        self.read_only
    }

    pub fn between(caret: TextPosition, anchor: TextPosition, text: &str) -> Result<Self, InvalidSelection> {
        let selection = Self { anchor: (caret != anchor).then_some(anchor), read_only: false };
        selection.range(caret, text)?;
        Ok(selection)
    }

    pub fn anchor(self) -> Option<TextPosition> {
        self.anchor
    }

    pub fn between_paragraphs(
        caret: TextPosition, caret_text: &str, anchor: TextPosition, anchor_text: &str,
    ) -> Result<Self, InvalidSelection> {
        if caret.paragraph.section != anchor.paragraph.section
            || (caret.paragraph == anchor.paragraph && caret_text != anchor_text)
        {
            return Err(InvalidSelection);
        }
        validate_boundary(caret.byte, caret_text)?;
        validate_boundary(anchor.byte, anchor_text)?;
        Ok(Self { anchor: (caret != anchor).then_some(anchor), read_only: false })
    }

    pub fn span(self, caret: TextPosition) -> Result<Option<BodySpan>, InvalidSelection> {
        if self.read_only {
            return Err(InvalidSelection);
        }
        let Some(anchor) = self.anchor else { return Ok(None) };
        if caret.paragraph.section != anchor.paragraph.section {
            return Err(InvalidSelection);
        }
        let (start, end) = if (caret.paragraph.index, caret.byte) < (anchor.paragraph.index, anchor.byte) {
            (caret, anchor)
        } else {
            (anchor, caret)
        };
        Ok((start != end).then_some(BodySpan { start, end }))
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn range(self, caret: TextPosition, text: &str) -> Result<Option<TextRange>, InvalidSelection> {
        if self.read_only || self.anchor.is_some_and(|anchor| anchor.paragraph != caret.paragraph) {
            return Err(InvalidSelection);
        }
        Ok(text_span(caret.byte, self.anchor.map(|anchor| anchor.byte), text)?
            .map(|bytes| TextRange { paragraph: caret.paragraph, bytes }))
    }

    pub fn horizontal(
        &mut self,
        caret: TextPosition,
        text: &str,
        direction: Direction,
        extend: bool,
    ) -> Result<TextPosition, InvalidSelection> {
        if self.read_only || self.anchor.is_some_and(|anchor| anchor.paragraph != caret.paragraph) {
            return Err(InvalidSelection);
        }
        let (byte, anchor) = horizontal_span(caret.byte, self.anchor.map(|anchor| anchor.byte), text, direction, extend)?;
        self.anchor = anchor.map(|byte| TextPosition { byte, ..caret });
        Ok(TextPosition { byte, ..caret })
    }
}

pub(crate) fn text_span(
    caret: usize, anchor: Option<usize>, text: &str,
) -> Result<Option<std::ops::Range<usize>>, InvalidSelection> {
    validate_boundary(caret, text)?;
    let Some(anchor) = anchor else { return Ok(None) };
    validate_boundary(anchor, text)?;
    Ok((anchor != caret).then_some(anchor.min(caret)..anchor.max(caret)))
}

pub(crate) fn horizontal_span(
    caret: usize, anchor: Option<usize>, text: &str, direction: Direction, extend: bool,
) -> Result<(usize, Option<usize>), InvalidSelection> {
    if let Some(range) = text_span(caret, anchor, text)?.filter(|_| !extend) {
        let byte = match direction {
            Direction::Left => range.start,
            Direction::Right => range.end,
        };
        return Ok((byte, None));
    }
    let byte = match direction {
        Direction::Left => text[..caret].char_indices().next_back().map_or(caret, |(byte, _)| byte),
        Direction::Right => text[caret..].chars().next().map_or(caret, |next| caret + next.len_utf8()),
    };
    let anchor = anchor.unwrap_or(caret);
    Ok((byte, (extend && anchor != byte).then_some(anchor)))
}

fn validate_boundary(byte: usize, text: &str) -> Result<(), InvalidSelection> {
    if text.is_char_boundary(byte) { Ok(()) } else { Err(InvalidSelection) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::Paragraph;

    const FIRST: Paragraph = Paragraph { section: 0, index: 0 };

    fn at(byte: usize) -> TextPosition {
        TextPosition { paragraph: FIRST, byte }
    }

    #[test]
    fn extending_across_an_astral_character_preserves_the_original_anchor() {
        let mut selected = BodySelection::default();
        let text = "한📝글";
        let caret = selected.horizontal(at(7), text, Direction::Left, true).unwrap();
        assert_eq!(caret, at(3));
        assert_eq!(selected.anchor(), Some(at(7)));
        assert_eq!(selected.range(caret, text).unwrap().unwrap().bytes, 3..7);
        let caret = selected.horizontal(caret, text, Direction::Right, true).unwrap();
        assert_eq!(caret, at(7));
        assert!(selected.range(caret, text).unwrap().is_none());
    }

    #[test]
    fn ordinary_arrows_first_collapse_the_range_to_the_requested_end() {
        let mut selected = BodySelection::default();
        let text = "한📝글";
        let caret = selected.horizontal(at(3), text, Direction::Right, true).unwrap();
        assert_eq!(selected.horizontal(caret, text, Direction::Left, false).unwrap(), at(3));
        assert_eq!(selected.anchor(), None);
        let caret = selected.horizontal(at(7), text, Direction::Left, true).unwrap();
        assert_eq!(selected.horizontal(caret, text, Direction::Right, false).unwrap(), at(7));
        assert_eq!(selected.anchor(), None);
    }

    #[test]
    fn invalid_utf8_and_a_mismatched_paragraph_do_not_mutate_the_anchor() {
        let mut selected = BodySelection::default();
        let text = "한📝글";
        selected.horizontal(at(3), text, Direction::Right, true).unwrap();
        assert_eq!(selected.horizontal(at(4), text, Direction::Left, true), Err(InvalidSelection));
        assert_eq!(selected.range(TextPosition { paragraph: Paragraph { index: 1, ..FIRST }, byte: 7 }, text), Err(InvalidSelection));
        assert_eq!(selected.anchor(), Some(at(3)));
    }

    #[test]
    fn reverse_selection_across_a_paragraph_break_keeps_the_anchor() {
        let caret = at(7);
        let anchor = TextPosition { paragraph: Paragraph { index: 1, ..FIRST }, byte: 0 };
        let selection = BodySelection::between_paragraphs(caret, "한📝", anchor, "글").unwrap();
        assert_eq!(selection.anchor(), Some(anchor));
        assert_eq!(selection.span(caret).unwrap(), Some(BodySpan { start: caret, end: anchor }));
        let forward = BodySelection::between_paragraphs(anchor, "글", caret, "한📝").unwrap();
        assert_eq!(forward.span(anchor), selection.span(caret));
        assert!(BodySelection::between_paragraphs(at(4), "한📝", anchor, "글").is_err());
    }

    #[test]
    fn paste_preflight_preserves_trailing_breaks_and_leaves_source_untouched() {
        let original = ["한📝", "", "글자"];
        let span = || BodySpan {
            start: at(3),
            end: TextPosition { paragraph: Paragraph { index: 2, ..FIRST }, byte: 3 },
        };
        let plan = span().prepare_paste(0, &original, "한\r\n📝\r").unwrap();
        assert_eq!(plan.paragraphs, ["한", "📝", ""]);
        assert_eq!(plan.caret, TextPosition { paragraph: Paragraph { index: 2, ..FIRST }, byte: 0 });
        assert_eq!(span().prepare_paste(0, &original[..1], "한"), Err(InvalidSelection));
        assert_eq!(span().prepare_paste(0, &original, "한\0글"), Err(InvalidSelection));
        assert_eq!(original, ["한📝", "", "글자"]);
    }
}
