//! Following a link without a plain click: Enter on a link's text, Ctrl+click on an object that
//! carries a link, and the hand pointer over a link.
//!
//! Hangul 2024 (12-19, a window opened from the command line, keys and clicks posted to its
//! edit window): Enter with the caret inside a link's text (from just after the link's start to
//! just before its end) follows it and the paragraph stays whole; Enter just before or after the
//! link splits the paragraph. A plain click on a picture with a link chooses the picture and
//! Ctrl+click follows its link. Neither counts as a change.

use super::Preview;
use jueony_editor_native::{DocumentSourceLocation, StoryPosition};

/// A link found on an object: where it leads, its 대상 종류, its 여는 방법 and where its object
/// stands (its paragraph's start), for 하이퍼링크 이전.
pub(crate) struct ObjectLink {
    pub(crate) uri: String,
    pub(crate) target_type: u32,
    pub(crate) open: u8,
    pub(crate) from: StoryPosition,
}

impl Preview {
    /// The link of the picture or drawing object at page point (`x`, `y`): the smallest object
    /// there that carries one.
    pub(crate) fn object_link_at(&self, x: f64, y: f64) -> Option<ObjectLink> {
        let mut objects: Vec<_> = self.box_page_objects().into_iter()
            .filter(|(_, bounds)| x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height)
            .collect();
        objects.sort_by(|a, b| (a.1.width * a.1.height).total_cmp(&(b.1.width * b.1.height)));
        objects.into_iter().find_map(|(owner, _)| {
            let (uri, target_type, open) = self.editor.body_object_link(self.version, owner)?;
            let from = StoryPosition { paragraph: DocumentSourceLocation::Body(owner.anchor), byte: 0 };
            Some(ObjectLink { uri, target_type, open, from })
        })
    }

    /// Whether a link (a 하이퍼링크's text or a 하이퍼링크로 연결 상호 참조) lies at page point
    /// (`x`, `y`), for the hand pointer.
    pub(crate) fn link_under_pointer(&self, x: f64, y: f64) -> bool {
        self.page().is_some_and(|page| self.editor.link_under_point(self.version, page.index, x, y))
    }

    /// Enter on a link: when the body caret, with nothing selected, stands inside a link's text,
    /// the link takes 열어 본 링크's look; its address and where it starts. None elsewhere, where
    /// Enter splits the paragraph.
    pub(crate) fn visit_hyperlink_at_caret(&mut self) -> Option<(String, StoryPosition)> {
        if self.text_box_focus.is_some() || self.equation_focus.is_some() || self.has_picture_focus() || self.has_box_selection() {
            return None;
        }
        let (_, caret) = self.body_insertion().ok()?;
        let (bytes, uri) = self.editor.body_hyperlinks(self.version, caret.paragraph).ok()?
            .into_iter().find(|(bytes, _)| caret_inside(bytes, caret.byte))?;
        Some(self.visit_hyperlink(caret.paragraph, bytes, uri))
    }
}

/// Whether a caret at `byte` is inside a link over `bytes`: past its start and before its end.
pub(crate) fn caret_inside(bytes: &std::ops::Range<usize>, byte: usize) -> bool {
    bytes.start < byte && byte < bytes.end
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{TextPosition, TextRange};

    fn linked() -> (Preview, std::ops::Range<usize>) {
        let mut preview = Preview::new().unwrap();
        for unit in "앞 링크글 뒤".encode_utf16() {
            preview.committed_unit(unit);
        }
        let paragraph = preview.caret.paragraph;
        let bytes = "앞 ".len().."앞 링크글".len();
        preview.select_found_range(&TextRange { paragraph, bytes: bytes.clone() });
        preview.insert_hyperlink("링크글", "https://example.com/").unwrap();
        (preview, bytes)
    }

    #[test]
    fn enter_follows_a_link_only_with_the_caret_inside_its_text() {
        assert!(caret_inside(&(3..9), 4));
        assert!(caret_inside(&(3..9), 8));
        assert!(!caret_inside(&(3..9), 3));
        assert!(!caret_inside(&(3..9), 9));
        let (mut preview, bytes) = linked();
        let paragraph = preview.caret.paragraph;
        for byte in [0, bytes.start, bytes.end] {
            let at = TextPosition { paragraph, byte };
            preview.set_pointer_selection(at, at).unwrap();
            assert_eq!(preview.visit_hyperlink_at_caret(), None, "{byte}");
        }
        let inside = TextPosition { paragraph, byte: bytes.start + "링".len() };
        preview.set_pointer_selection(inside, inside).unwrap();
        let before = preview.has_unsaved_changes();
        let (uri, from) = preview.visit_hyperlink_at_caret().expect("a link at the caret");
        assert_eq!(uri, "https://example.com/");
        assert_eq!(from, StoryPosition { paragraph: DocumentSourceLocation::Body(paragraph), byte: bytes.start });
        assert_eq!(preview.has_unsaved_changes(), before);
        // A selection over the link is no caret inside it.
        preview.set_pointer_selection(TextPosition { paragraph, byte: bytes.start }, inside).unwrap();
        assert_eq!(preview.visit_hyperlink_at_caret(), None);
    }

    #[test]
    fn the_pointer_knows_a_link_from_the_text_beside_it() {
        let (preview, bytes) = linked();
        let paragraph = preview.caret.paragraph;
        let rect = |byte| preview.editor.caret_rect(preview.version, TextPosition { paragraph, byte }).unwrap();
        let (start, end) = (rect(bytes.start), rect(bytes.end));
        let middle = ((start.x + end.x) / 2.0, start.y + start.height / 2.0);
        assert!(preview.link_under_pointer(middle.0, middle.1));
        let before = rect(0);
        assert!(!preview.link_under_pointer((before.x + start.x) / 2.0, middle.1));
        // No object carries a link here.
        assert!(preview.object_link_at(middle.0, middle.1).is_none());
    }
}
