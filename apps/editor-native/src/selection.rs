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
        validate_boundary(caret.byte, text)?;
        let Some(anchor) = self.anchor else { return Ok(None) };
        if anchor.paragraph != caret.paragraph {
            return Err(InvalidSelection);
        }
        validate_boundary(anchor.byte, text)?;
        let start = anchor.byte.min(caret.byte);
        let end = anchor.byte.max(caret.byte);
        Ok((start != end).then_some(TextRange { paragraph: caret.paragraph, bytes: start..end }))
    }

    pub fn horizontal(
        &mut self,
        caret: TextPosition,
        text: &str,
        direction: Direction,
        extend: bool,
    ) -> Result<TextPosition, InvalidSelection> {
        if let Some(range) = self.range(caret, text)?.filter(|_| !extend) {
            self.clear();
            let byte = match direction {
                Direction::Left => range.bytes.start,
                Direction::Right => range.bytes.end,
            };
            return Ok(TextPosition { byte, ..caret });
        }
        let byte = match direction {
            Direction::Left => text[..caret.byte].char_indices().next_back().map_or(caret.byte, |(byte, _)| byte),
            Direction::Right => text[caret.byte..].chars().next().map_or(caret.byte, |next| caret.byte + next.len_utf8()),
        };
        let target = TextPosition { byte, ..caret };
        let anchor = self.anchor.unwrap_or(caret);
        self.anchor = (extend && anchor != target).then_some(anchor);
        Ok(target)
    }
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
