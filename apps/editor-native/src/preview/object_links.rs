//! Following a link without a plain click: Enter on a link's text, Ctrl+click on an object that
//! carries a link, and the hand pointer over a link.
//!
//! Hangul 2024 (12-19, a window opened from the command line, keys and clicks posted to its
//! edit window): Enter with the caret inside a link's text (from just after the link's start to
//! just before its end) follows it and the paragraph stays whole; Enter just before or after the
//! link splits the paragraph. A plain click on a picture with a link chooses the picture and
//! Ctrl+click follows its link. Neither counts as a change. 하이퍼링크 with a picture or drawing
//! object chosen puts the link on the object; with a group chosen, on every object in it, whose
//! own link a Ctrl+click on it follows.

use super::Preview;
use jueony_editor_native::{BodyObjectAddress, DocumentError, DocumentSourceLocation, StoryPosition};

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
        // An object inside a group carries its own link (Hangul puts a group's on each of them).
        if let Some(hit) = self.direct_group_shape_hit(x, y) {
            if let Some(command) = self.editor.body_object_link_command(self.version, hit.group, Some(hit.child)) {
                let link = crate::hyperlink_dialog::LinkParts::parse(&command);
                let from = StoryPosition { paragraph: DocumentSourceLocation::Body(hit.group.anchor), byte: 0 };
                let open = u8::try_from(link.open.min(2)).unwrap_or(0);
                return Some(ObjectLink { uri: link.target, target_type: link.target_type, open, from });
            }
        }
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

    /// The chosen object 하이퍼링크 links (Hangul 2024, 12-19): a picture or drawing object
    /// chosen by a click, or the one object 개체 선택's box holds (a group too). None when text
    /// is to be linked.
    pub(crate) fn link_object(&self) -> Option<BodyObjectAddress> {
        let current = |focus: Option<(jueony_editor_native::DocumentVersion, u32, BodyObjectAddress)>| {
            focus.filter(|(version, _, _)| *version == self.version).map(|(_, _, owner)| owner)
        };
        current(self.picture_focus)
            .or_else(|| self.rectangle_focus.as_ref().filter(|(version, ..)| *version == self.version).map(|(_, _, rectangle, _)| rectangle.owner))
            .or_else(|| match self.boxed_owners().as_slice() {
                [only] => Some(*only),
                _ => None,
            })
            .or_else(|| self.chosen_inner_object())
    }

    /// The link command the chosen object carries, for 하이퍼링크 고치기.
    pub(crate) fn link_object_command(&self) -> Option<String> {
        self.editor.body_object_link_command(self.version, self.link_object()?, None)
    }

    /// 하이퍼링크 on the chosen object: `command` (Hangul's link command) goes on it, on a group
    /// on every object in it; `None` takes it away. As one undo step; the object stays chosen.
    pub(crate) fn set_object_link(&mut self, command: Option<&str>) -> Result<bool, DocumentError> {
        let object = self.link_object().ok_or(DocumentError::InvalidRange)?;
        let version = self.version;
        let updated = self.editor.set_object_link(version, object, command)?;
        if updated == version {
            return Ok(false);
        }
        self.refresh_formatted_body(updated);
        if let Some(focus) = self.picture_focus.as_mut().filter(|focus| focus.0 == version) {
            focus.0 = updated;
        }
        if let Some(focus) = self.rectangle_focus.as_mut().filter(|focus| focus.0 == version) {
            focus.0 = updated;
        }
        if let Some(chosen) = self.box_selection.as_mut().filter(|chosen| chosen.0 == version) {
            chosen.0 = updated;
        }
        if object.is_inner() {
            self.choose_inner_object(object);
        }
        Ok(true)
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

    /// 하이퍼링크 with a chosen group (Hangul 2024, 12-19): every object in it takes the link,
    /// Ctrl+클릭 on one of them follows it, and 링크 지우기 takes it away.
    #[test]
    fn a_chosen_group_takes_a_link_on_each_object_and_follows_it() {
        let fixture: &[u8] = include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-object-link-group.hwpx");
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join("group.hwpx");
        std::fs::write(&source, fixture).unwrap();
        let mut preview = Preview::new().unwrap();
        preview.open_file(source).unwrap();
        assert_eq!(preview.link_object(), None);
        let objects = preview.box_page_objects();
        let &(group, bounds) = objects.iter().find(|(owner, _)| preview.editor.body_object_link_command(preview.version, *owner, Some(0)).is_some())
            .expect("the group");
        let index = preview.page().unwrap().index;
        preview.box_selection = Some((preview.version, index, vec![(group, bounds)]));
        assert_eq!(preview.link_object(), Some(group));
        assert_eq!(preview.link_object_command().as_deref(), Some("?갈피2;0;0;1;"));
        // A point on one of its objects follows the link that object carries.
        let hit = (0..20).flat_map(|row| (0..20).map(move |column| (row, column)))
            .map(|(row, column)| (bounds.x + bounds.width * (f64::from(column) + 0.5) / 20.0, bounds.y + bounds.height * (f64::from(row) + 0.5) / 20.0))
            .find(|&(x, y)| preview.direct_group_shape_hit(x, y).is_some())
            .expect("a point on an object of the group");
        let link = preview.object_link_at(hit.0, hit.1).expect("its link");
        assert_eq!((link.uri.as_str(), link.target_type, link.open), ("?갈피2", 0, 1));
        assert!(preview.set_object_link(Some("?갈피2;0;0;2;")).unwrap());
        assert_eq!(preview.link_object(), Some(group), "the group stays chosen");
        assert_eq!(preview.object_link_at(hit.0, hit.1).map(|link| link.open), Some(2));
        assert!(!preview.set_object_link(Some("?갈피2;0;0;2;")).unwrap());
        assert!(preview.set_object_link(None).unwrap());
        assert_eq!(preview.link_object_command(), None);
        assert!(preview.object_link_at(hit.0, hit.1).is_none());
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
