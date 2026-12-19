//! 개체 묶기 (G) and 개체 풀기 (U) on 개체 선택's box, and Shift+클릭 that adds a drawing
//! object or picture to the chosen ones, as Hangul does.

use super::Preview;
use super::object_box::{page_box_objects, union};
use jueony_editor_native::{BodyObjectAddress, DocumentError, EditReceipt, PageRect, TextPosition};

pub(super) fn contains(bounds: PageRect, x: f64, y: f64) -> bool {
    x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
}

impl Preview {
    /// Every object on the shown page 개체 선택 can choose: those the page shows (tables,
    /// equations, text boxes and simple shapes) and every drawing object, picture and group the
    /// engine lays out there, a group as one object.
    pub(crate) fn box_page_objects(&self) -> Vec<(BodyObjectAddress, PageRect)> {
        let Some(page) = self.page() else { return Vec::new() };
        let mut objects = page_box_objects(page);
        for (owner, bounds, _) in self.editor.page_drawing_objects(self.version, page.index) {
            match objects.iter_mut().find(|(known, _)| *known == owner) {
                Some((_, known)) => *known = union(*known, bounds),
                None => objects.push((owner, bounds)),
            }
        }
        // Those in cells, text boxes and notes have addresses of their own.
        objects.extend(page.drawings.objects.iter().filter(|object| object.owner.is_inner() && object.kind != jueony_editor_native::PageObjectKind::Form)
            .map(|object| (object.owner, object.bounds)));
        objects.retain(|(_, bounds)| bounds.width > 0.0 && bounds.height > 0.0);
        objects
    }

    /// The one object chosen by a click: a picture, text box or rectangle.
    pub(super) fn clicked_object(&self) -> Option<BodyObjectAddress> {
        let page = self.page()?;
        let focus = |chosen: Option<(jueony_editor_native::DocumentVersion, u32, BodyObjectAddress)>| {
            chosen.filter(|(version, index, _)| *version == self.version && *index == page.index).map(|(_, _, owner)| owner)
        };
        focus(self.picture_focus)
            .or_else(|| focus(self.text_box_focus))
            .or_else(|| self.selected_rectangle().map(|(rectangle, _)| rectangle.owner))
            .or_else(|| self.chosen_inner_object())
    }

    pub(super) fn boxed_owners(&self) -> Vec<BodyObjectAddress> {
        if !self.has_box_selection() {
            return Vec::new();
        }
        self.box_selection.as_ref().map(|(_, _, chosen)| chosen.iter().map(|(owner, _)| *owner).collect()).unwrap_or_default()
    }

    /// Chooses `owners` on the shown page as 개체 선택's box; how many were found.
    pub(super) fn choose_objects(&mut self, owners: &[BodyObjectAddress]) -> usize {
        let Some(index) = self.page().map(|page| page.index) else { return 0 };
        let objects = self.box_page_objects();
        let chosen: Vec<(BodyObjectAddress, PageRect)> = owners.iter()
            .filter_map(|owner| objects.iter().find(|(known, _)| known == owner).copied()).collect();
        let Some(&(last, _)) = chosen.last() else {
            self.box_selection = None;
            return 0;
        };
        let caret = TextPosition { paragraph: last.anchor, byte: 0 };
        if self.set_pointer_selection(caret, caret).is_none() {
            return 0;
        }
        let count = chosen.len();
        self.box_selection = Some((self.version, index, chosen));
        count
    }

    /// The object a click at the point lands on: the smallest one that holds it.
    pub(super) fn object_at(&self, x: f64, y: f64) -> Option<BodyObjectAddress> {
        self.box_page_objects().into_iter().rev().filter(|(_, bounds)| contains(*bounds, x, y))
            .min_by(|a, b| (a.1.width * a.1.height).total_cmp(&(b.1.width * b.1.height)))
            .map(|(owner, _)| owner)
    }

    /// A click on a group chooses the whole group, as Hangul does, so U (개체 풀기) splits it,
    /// Shift+클릭 adds more objects and the quick menu offers 개체 풀기. A click on the text of a
    /// text box inside a group still goes to that text. False when no group is under the point.
    pub(crate) fn choose_group_at(&mut self, x: f64, y: f64) -> bool {
        let Some(index) = self.page().map(|page| page.index) else { return false };
        let Some(hit) = self.object_at(x, y) else { return false };
        let group = self.editor.page_drawing_objects(self.version, index).iter()
            .any(|(object, _, group)| *group && *object == hit) || (hit.is_inner() && self.is_inner_group(hit));
        if !group || self.group_text_hit(x, y).is_some() || self.deep_group_hit_at(x, y).is_some() {
            return false;
        }
        if self.choose_objects(&[hit]) == 0 {
            return false;
        }
        self.show_notice("묶음 개체를 선택했습니다. U로 풀고 Shift+클릭으로 개체를 더합니다.");
        true
    }

    /// A click on a drawing object that is no group, off the page's text: it is chosen as
    /// 개체 선택's box of one. False when no such object is under the point.
    pub(crate) fn choose_drawing_object_at(&mut self, x: f64, y: f64) -> bool {
        let Some(page) = self.page() else { return false };
        if page.text.iter().any(|run| contains(run.bounds, x, y)) {
            return false;
        }
        let index = page.index;
        let Some(hit) = self.object_at(x, y) else { return false };
        let drawn = self.editor.page_drawing_objects(self.version, index).iter()
            .any(|(object, _, group)| !*group && *object == hit);
        if !drawn || self.choose_objects(&[hit]) == 0 {
            return false;
        }
        self.show_notice("개체를 선택했습니다. Shift+클릭으로 개체를 더하고 G로 묶습니다.");
        true
    }

    /// Shift+클릭: the object under the point joins 개체 선택's box, or leaves it when it is
    /// already there. Starts from the object a click chose. False when the point is on no
    /// object or nothing is chosen yet, so the click does what it did.
    pub(crate) fn toggle_boxed_object_at(&mut self, x: f64, y: f64) -> bool {
        let Some(hit) = self.object_at(x, y) else { return false };
        let mut owners = self.boxed_owners();
        if owners.is_empty() {
            match self.clicked_object() {
                Some(seed) => owners.push(seed),
                None => return false,
            }
        }
        match owners.iter().position(|owner| *owner == hit) {
            Some(_) if owners.len() == 1 => {}
            Some(at) => { owners.remove(at); }
            None => owners.push(hit),
        }
        let count = self.choose_objects(&owners);
        if count > 0 {
            self.show_notice(format!("개체 {count}개를 선택했습니다. G로 묶고 Esc로 선택을 풉니다."));
        }
        count > 0
    }

    /// How many objects 개체 선택's box holds (개체 묶기 takes two or more).
    pub(crate) fn boxed_object_count(&self) -> usize {
        self.boxed_owners().len()
    }

    /// Whether 개체 선택's box holds one group (개체 풀기 applies).
    pub(crate) fn boxed_group(&self) -> Option<BodyObjectAddress> {
        let [owner] = self.boxed_owners()[..] else { return None };
        let page = self.page()?;
        (self.is_inner_group(owner) || self.editor.page_drawing_objects(self.version, page.index).iter()
            .any(|(object, _, group)| *group && *object == owner)).then_some(owner)
    }

    fn is_inner_group(&self, owner: BodyObjectAddress) -> bool {
        owner.is_inner() && self.page().is_some_and(|page| page.drawings.objects.iter()
            .any(|object| object.owner == owner && object.kind == jueony_editor_native::PageObjectKind::Group))
    }

    /// 개체 묶기 (G): the objects in 개체 선택's box become one group, as one undo step, and the
    /// group is chosen.
    pub(crate) fn group_boxed_objects(&mut self) -> Result<BodyObjectAddress, DocumentError> {
        let owners = self.boxed_owners();
        if owners.len() < 2 {
            return Err(DocumentError::InvalidRange);
        }
        self.cancel_pending_input();
        let (version, group) = self.editor.group_body_objects(self.version, &owners)?;
        self.box_selection = None;
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: group.anchor, byte: 0 } }));
        self.choose_objects(&[group]);
        self.show_notice(format!("개체 {}개를 묶었습니다. U로 풉니다.", owners.len()));
        Ok(group)
    }

    /// 개체 풀기 (U): the chosen group becomes its objects again, one level, as one undo step,
    /// and they are chosen.
    pub(crate) fn ungroup_boxed_object(&mut self) -> Result<usize, DocumentError> {
        let group = self.boxed_group().ok_or(DocumentError::InvalidRange)?;
        self.cancel_pending_input();
        let (version, children) = self.editor.ungroup_body_object(self.version, group)?;
        self.box_selection = None;
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: group.anchor, byte: 0 } }));
        self.choose_objects(&children);
        self.show_notice(format!("묶음을 풀어 개체 {}개가 되었습니다.", children.len()));
        Ok(children.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn center(bounds: PageRect) -> (f64, f64) {
        (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0)
    }

    fn two_rectangles() -> (Preview, Vec<(BodyObjectAddress, PageRect)>) {
        let mut preview = Preview::new().unwrap();
        preview.insert_shape(1, "").unwrap();
        preview.insert_shape(1, "").unwrap();
        let objects = preview.box_page_objects();
        assert_eq!(objects.len(), 2, "{objects:?}");
        (preview, objects)
    }

    /// Hangul 2024 (12-14): G on objects chosen by 개체 선택 makes one group with their union for
    /// bounds, and U splits it back; each is one undo step.
    #[test]
    fn g_groups_the_boxed_rectangles_and_u_splits_them_with_one_undo_each() {
        let (mut preview, objects) = two_rectangles();
        let size = preview.page().unwrap().size;
        let whole = ((size.x, size.y), (size.x + size.width, size.y + size.height));
        assert_eq!(preview.select_objects_in_box(whole.0, whole.1, false), 2);
        assert!(preview.boxed_group().is_none(), "two rectangles are no group");
        let group = preview.group_boxed_objects().unwrap();
        let after = preview.box_page_objects();
        assert_eq!(after.len(), 1, "{after:?}");
        assert_eq!(after[0].0, group);
        let union = union(objects[0].1, objects[1].1);
        let bounds = after[0].1;
        for (got, want) in [(bounds.x, union.x), (bounds.y, union.y), (bounds.width, union.width), (bounds.height, union.height)] {
            assert!((got - want).abs() < 0.5, "{bounds:?} against {union:?}");
        }
        assert_eq!(preview.boxed_group(), Some(group), "the new group stays chosen");
        assert_eq!(preview.boxed_object_count(), 1);
        assert_eq!(preview.ungroup_boxed_object(), Ok(2));
        let split = preview.box_page_objects();
        assert_eq!(split.len(), 2);
        assert_eq!(preview.boxed_object_count(), 2, "the children stay chosen");
        let mut places: Vec<(i64, i64)> = split.iter().map(|(_, b)| (b.x.round() as i64, b.y.round() as i64)).collect();
        let mut before: Vec<(i64, i64)> = objects.iter().map(|(_, b)| (b.x.round() as i64, b.y.round() as i64)).collect();
        places.sort();
        before.sort();
        assert_eq!(places, before, "the rectangles are back where they were");
        preview.restore_history(false);
        assert_eq!(preview.box_page_objects().len(), 1, "one undo brings the group back");
        preview.restore_history(false);
        assert_eq!(preview.box_page_objects().len(), 2, "one more undo the two rectangles");
    }

    /// Hangul 2024 (12-14): a click on a group chooses the whole group, so U splits it; a click
    /// on one object and Shift+클릭 on another still chooses both for G.
    #[test]
    fn a_click_chooses_a_group_for_u_and_shift_click_adds_to_a_clicked_object() {
        let (mut preview, objects) = two_rectangles();
        let (x, y) = center(objects[0].1);
        preview.begin_text_drag(x, y).expect("the click lands on the first rectangle");
        assert!(preview.boxed_group().is_none(), "a rectangle is no group");
        let (x2, y2) = center(objects[1].1);
        assert!(preview.toggle_boxed_object_at(x2, y2), "Shift+click adds the second rectangle");
        assert_eq!(preview.boxed_object_count(), 2);
        let group = preview.group_boxed_objects().unwrap();
        // A click on the page lets 개체 선택's box go first, as the window does.
        preview.clear_box_selection();
        preview.begin_text_drag(x, y).expect("the click lands on the group");
        assert_eq!(preview.boxed_group(), Some(group), "the click chose the whole group");
        assert_eq!(preview.boxed_object_count(), 1);
        assert_eq!(preview.ungroup_boxed_object(), Ok(2));
        assert_eq!(preview.box_page_objects().len(), 2);
    }

    /// Shift+클릭 adds an object to the chosen ones and takes it out again.
    #[test]
    fn shift_click_adds_and_removes_an_object() {
        let (mut preview, objects) = two_rectangles();
        let first = objects[0].1;
        let around = ((first.x - 1.0, first.y - 1.0), (first.x + first.width + 1.0, first.y + first.height + 1.0));
        assert_eq!(preview.select_objects_in_box(around.0, around.1, false), 1);
        let (x, y) = center(objects[1].1);
        assert!(preview.toggle_boxed_object_at(x, y));
        assert_eq!(preview.boxed_object_count(), 2);
        assert!(preview.toggle_boxed_object_at(x, y));
        assert_eq!(preview.boxed_object_count(), 1, "a second Shift+click takes it out");
        let page = preview.page().unwrap().size;
        assert!(!preview.toggle_boxed_object_at(page.x + 1.0, page.y + page.height - 1.0), "no object there");
        assert!(preview.group_boxed_objects().is_err(), "one object is no group");
    }
}
