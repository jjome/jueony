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
}

impl BodySelection {
    pub fn between(caret: TextPosition, anchor: TextPosition, text: &str) -> Result<Self, InvalidSelection> {
        let selection = Self { anchor: (caret != anchor).then_some(anchor) };
        selection.range(caret, text)?;
        Ok(selection)
    }

    pub fn anchor(self) -> Option<TextPosition> {
        self.anchor
    }

    pub fn clear(&mut self) {
        self.anchor = None;
    }

    pub fn range(self, caret: TextPosition, text: &str) -> Result<Option<TextRange>, InvalidSelection> {
        if self.anchor.is_some_and(|anchor| anchor.paragraph != caret.paragraph) {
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
        if self.anchor.is_some_and(|anchor| anchor.paragraph != caret.paragraph) {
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
}
