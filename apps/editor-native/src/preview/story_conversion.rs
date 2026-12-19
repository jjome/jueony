//! 편집 > 글자 바꾸기 on a block in a 머리말/꼬리말, 각주/미주 or 글상자. Hangul 2024 runs the 편집
//! menu's 글자 바꾸기 on a block in the story being edited (measured 12-14 to 12-16). Jueony edits
//! those stories in a box over the page, which keeps the menus out of reach while it is open; the
//! block the box held when it applied (Enter, 확인, or a click outside it such as on the menu)
//! stays the story's block. Until the document or the body caret moves, 편집 > 글자 바꾸기 runs on
//! that block as one undo step and keeps it over the changed characters.

use super::*;
use jueony_editor_native::HeaderFooterAddress;
use jueony_editor_native::note_editing::BodyNoteAddress;

/// The story a box block belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StoryBlockOwner {
    HeaderFooter(HeaderFooterAddress),
    Note(BodyNoteAddress),
    /// The selected body text box's last paragraph, the one its box edits.
    TextBox(BodyObjectAddress),
}

/// A block left in a story box: the story's text then and the block's ends (UTF-8 bytes, anchor
/// first), valid while the document and the body caret stay where they were.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StoryBlock {
    version: DocumentVersion,
    caret: TextPosition,
    owner: StoryBlockOwner,
    text: String,
    range: (usize, usize),
}

fn utf16_offset(text: &str, byte: usize) -> Option<usize> {
    Some(text.get(..byte)?.encode_utf16().count())
}

fn byte_offset(text: &str, units: usize) -> Option<usize> {
    text.char_indices().map(|(index, _)| index).chain([text.len()])
        .find(|&index| text[..index].encode_utf16().count() == units)
}

impl Preview {
    /// The story's text as its box edits it now, or None when it is not the one at the caret
    /// (or the selected text box) any more.
    fn story_block_text(&self, owner: StoryBlockOwner) -> Option<String> {
        match owner {
            StoryBlockOwner::HeaderFooter(address) => {
                let (_, current, text) = self.header_footer_for_edit(address.kind).ok()??;
                (current == address).then_some(text)
            }
            StoryBlockOwner::Note(address) => {
                let (_, current, text) = self.body_note_for_edit(address.kind).ok()??;
                (current == address).then_some(text)
            }
            StoryBlockOwner::TextBox(address) => {
                (self.visible_selected_text_box()? == address).then_some(())?;
                let capture = self.selected_text_box_for_edit().ok()?;
                (capture.owner == address).then_some(capture.original)
            }
        }
    }

    /// Keeps the block a story box held when it applied: `units` are the box's selection ends in
    /// UTF-16 units of `text`, the story's text after the box applied. Nothing is kept for an
    /// empty block or a story that no longer reads `text`.
    pub(crate) fn remember_story_block(&mut self, owner: StoryBlockOwner, text: &str, units: (usize, usize)) {
        let range = byte_offset(text, units.0).zip(byte_offset(text, units.1));
        self.story_block = range.filter(|(anchor, focus)| anchor != focus)
            .filter(|_| self.story_block_text(owner).as_deref() == Some(text))
            .map(|range| StoryBlock { version: self.version, caret: self.caret, owner, text: text.to_owned(), range });
    }

    /// The story block 편집 > 글자 바꾸기 works on when the body has no block: its story, the
    /// story's text and the block's ends (UTF-8 bytes, anchor first).
    pub(crate) fn story_conversion_block(&self) -> Option<(StoryBlockOwner, String, (usize, usize))> {
        let block = self.story_block.as_ref()?;
        let still = block.version == self.version && block.caret == self.caret && self.selection.anchor().is_none()
            && self.cell_focus.is_none() && !self.cell_view_active()
            && self.story_block_text(block.owner).as_deref() == Some(block.text.as_str());
        still.then(|| (block.owner, block.text.clone(), block.range))
    }

    /// Keeps the story block over the version just shown, in which its text stayed the same.
    pub(super) fn renew_story_block(&mut self) {
        if let Some(block) = self.story_block.as_mut() {
            block.version = self.version;
        }
    }

    /// 글자 바꾸기 on the story block: `convert` gets the story's text in UTF-16 and the block's
    /// ends and gives the block's replacement, or None when nothing in it changes. One undo
    /// step; the block stays over the changed characters. Ok(false) when nothing changes.
    pub(crate) fn convert_story_block(
        &mut self, convert: impl FnOnce(&[u16], usize, usize) -> Option<Vec<u16>>,
    ) -> Result<bool, DocumentError> {
        let (owner, text, (anchor, focus)) = self.story_conversion_block().ok_or(DocumentError::InvalidRange)?;
        let units: Vec<u16> = text.encode_utf16().collect();
        let (anchor_units, focus_units) = (
            utf16_offset(&text, anchor).ok_or(DocumentError::InvalidRange)?,
            utf16_offset(&text, focus).ok_or(DocumentError::InvalidRange)?,
        );
        let (start, end) = (anchor_units.min(focus_units), anchor_units.max(focus_units));
        let Some(replacement) = convert(&units, start, end) else { return Ok(false) };
        let mut edited_units = units[..start].to_vec();
        edited_units.extend_from_slice(&replacement);
        edited_units.extend_from_slice(&units[end..]);
        let edited = String::from_utf16(&edited_units).map_err(|_| DocumentError::InvalidRange)?;
        if edited == text {
            return Ok(false);
        }
        let changed = match owner {
            StoryBlockOwner::HeaderFooter(address) => {
                let (version, current, original) = self.header_footer_for_edit(address.kind)?.ok_or(DocumentError::InvalidRange)?;
                if current != address || original != text {
                    return Err(DocumentError::StaleVersion);
                }
                self.apply_header_footer_text(version, address, &original, &edited)?
            }
            StoryBlockOwner::Note(address) => {
                let (version, current, original) = self.body_note_for_edit(address.kind)?.ok_or(DocumentError::InvalidRange)?;
                if current != address || original != text {
                    return Err(DocumentError::StaleVersion);
                }
                self.apply_body_note_text(version, address, &original, &edited)?
            }
            StoryBlockOwner::TextBox(address) => {
                let capture = self.selected_text_box_for_edit()?;
                if capture.owner != address || capture.original != text {
                    return Err(DocumentError::StaleVersion);
                }
                self.apply_selected_text_box_text(capture, &edited)?
            }
        };
        if !changed {
            return Ok(false);
        }
        let after = start + replacement.len();
        let ends = if anchor_units <= focus_units { (start, after) } else { (after, start) };
        if let StoryBlockOwner::TextBox(address) = owner {
            if let (Some(anchor), Some(focus)) = (byte_offset(&edited, ends.0), byte_offset(&edited, ends.1)) {
                self.remember_draft_text_box(address, (anchor, focus));
            }
        }
        self.remember_story_block(owner, &edited, ends);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit_box_conversion::{chinese_selection, converted_selection, hangul_selection};
    use jueony_editor_native::note_editing::BodyNoteKind;
    use jueony_editor_native::{CharacterConversion, HeaderFooterKind, HeaderFooterPages, HeaderFooterTemplate};

    fn units(text: &str) -> usize {
        text.encode_utf16().count()
    }

    /// Hangul 2024 converts a block in a 머리말 being edited with each 글자 바꾸기 of the 편집 menu,
    /// one undo step each, and keeps the block (12-14, 12-16). The block the header box held stays
    /// for 편집 > 글자 바꾸기, which converts it as one undo step and keeps it over the result.
    #[test]
    fn the_edit_menu_converts_the_block_a_header_box_left() {
        let mut preview = Preview::new().unwrap();
        let target = preview.header_footer_target();
        preview.create_header_footer(target, HeaderFooterKind::Header, HeaderFooterPages::All, HeaderFooterTemplate::Empty).unwrap();
        let (version, address, original) = preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap();
        assert_eq!(preview.apply_header_footer_text(version, address, &original, "head abc 汉语"), Ok(true));
        assert!(preview.story_conversion_block().is_none());
        // The box held "abc" (UTF-16 5..8) when it applied.
        preview.remember_story_block(StoryBlockOwner::HeaderFooter(address), "head abc 汉语", (5, 8));
        assert!(preview.has_character_conversion_block());
        assert_eq!(preview.convert_selected_characters(CharacterConversion::Case(0)), Ok(true));
        assert_eq!(preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap().2, "head ABC 汉语");
        // The block stays over the result: nothing more to change, then the width changes.
        assert_eq!(preview.story_conversion_block().map(|(_, _, range)| range), Some((5, 8)));
        assert_eq!(preview.convert_selected_characters(CharacterConversion::Case(0)), Ok(false));
        assert_eq!(preview.convert_selected_characters(CharacterConversion::Width { full: true, targets: 31 }), Ok(true));
        assert_eq!(preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap().2, "head ＡＢＣ 汉语");
        // Each conversion is one undo step.
        preview.restore_history(false);
        assert_eq!(preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap().2, "head ABC 汉语");
        preview.restore_history(false);
        assert_eq!(preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap().2, "head abc 汉语");
        // Undo moved the document, so the block is gone; a new one over 汉语 takes 간체/번체 바꾸기.
        assert!(preview.story_conversion_block().is_none());
        let text = "head abc 汉语";
        preview.remember_story_block(StoryBlockOwner::HeaderFooter(address), text, (units(text), units("head abc ")));
        assert_eq!(preview.convert_story_block(|text, start, end| chinese_selection(text, start, end, true)), Ok(true));
        assert_eq!(preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap().2, "head abc 漢語");
        // The block keeps its direction (focus at the start).
        assert_eq!(preview.story_conversion_block().map(|(_, _, range)| range), Some(("head abc 漢語".len(), "head abc ".len())));
        // An empty block or a different text is not kept.
        preview.remember_story_block(StoryBlockOwner::HeaderFooter(address), "head abc 漢語", (3, 3));
        assert!(preview.story_conversion_block().is_none());
        preview.remember_story_block(StoryBlockOwner::HeaderFooter(address), "other", (0, 2));
        assert!(preview.story_conversion_block().is_none());
    }

    /// F9 on the block a header box left converts its syllable to the chosen Hanja in the chosen
    /// 입력 형식 as one undo step, as F9 in the box does (12-17), and the block covers the result.
    #[test]
    fn f9_converts_the_syllable_a_header_box_left_in_one_undo_step() {
        let mut preview = Preview::new().unwrap();
        let target = preview.header_footer_target();
        preview.create_header_footer(target, HeaderFooterKind::Header, HeaderFooterPages::All, HeaderFooterTemplate::Empty).unwrap();
        let (version, address, original) = preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap();
        let text = "head 한 abc";
        assert_eq!(preview.apply_header_footer_text(version, address, &original, text), Ok(true));
        preview.remember_story_block(StoryBlockOwner::HeaderFooter(address), text, (units("head "), units("head 한")));
        let (_, block_text, (anchor, focus)) = preview.story_conversion_block().unwrap();
        let found = crate::edit_box_conversion::hanja_target(&block_text, anchor..focus, &crate::hanja_words::HanjaWords::default());
        assert_eq!(found, Some(crate::edit_box_conversion::HanjaTarget::Syllable { bytes: anchor..focus, syllable: '한' }));
        let replacement = crate::hanja::formatted('韓', '한', 1);
        assert_eq!(preview.convert_story_block(|_, _, _| Some(replacement.encode_utf16().collect())), Ok(true));
        assert_eq!(preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap().2, "head 韓(한) abc");
        assert_eq!(preview.story_conversion_block().map(|(_, _, range)| range), Some(("head ".len(), "head 韓(한)".len())));
        preview.restore_history(false);
        assert_eq!(preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap().2, text);
    }

    /// The same in a 각주 (Hangul 2024 converts a block in a note being edited, 12-16), with
    /// 한글로 바꾸기; moving the body caret ends the block.
    #[test]
    fn the_edit_menu_converts_the_block_a_note_box_left() {
        let mut preview = Preview::new().unwrap();
        for unit in "본문".encode_utf16() {
            preview.committed_unit(unit);
        }
        preview.add_note(BodyNoteKind::Footnote).unwrap();
        let (version, address, prefix) = preview.body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap();
        let typed = format!("{prefix}note 韓國 ひら");
        assert_eq!(preview.apply_body_note_text(version, address, &prefix, &typed), Ok(true));
        let start = units(&prefix);
        preview.remember_story_block(StoryBlockOwner::Note(address), &typed, (start, start + units("note 韓國")));
        let options = crate::hangul_conversion::Options::DEFAULT;
        let mut never = |_: char, _: &[char]| -> Option<char> { panic!("one reading each") };
        assert_eq!(preview.convert_story_block(|text, start, end| hangul_selection(text, start, end, options, &mut never)), Ok(true));
        let converted = format!("{prefix}note 한국 ひら");
        assert_eq!(preview.body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap().2, converted);
        assert_eq!(preview.convert_selected_characters(CharacterConversion::Case(0)), Ok(true));
        assert_eq!(preview.body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap().2, format!("{prefix}NOTE 한국 ひら"));
        preview.restore_history(false);
        assert_eq!(preview.body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap().2, converted);
        preview.restore_history(false);
        assert_eq!(preview.body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap().2, typed);
        // A block left in the box is gone once the body caret moves.
        preview.remember_story_block(StoryBlockOwner::Note(address), &typed, (start, start + 4));
        assert!(preview.story_conversion_block().is_some());
        preview.caret.byte = 0;
        assert!(preview.story_conversion_block().is_none());
        assert_eq!(preview.convert_story_block(|text, start, end| converted_selection(text, start, end, CharacterConversion::Case(0))),
            Err(DocumentError::InvalidRange));
    }
}
