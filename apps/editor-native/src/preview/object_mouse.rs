//! 마우스와 키보드로 다루는 개체: 고른 개체와 그 틀, 편집을 건 뒤 다시 고르기, 앞·뒤 개체,
//! 끌기 도중의 쪽 넘김.

use super::Preview;
use super::object_group::contains;
use jueony_editor_native::object_geometry::{ObjectEdit, ObjectGeometry, ObjectKind};
use jueony_editor_native::{BodyObjectAddress, DocumentError, PageRect, TextPosition};

/// A chosen object and its box on the shown page.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ChosenObject {
    pub(crate) owner: BodyObjectAddress,
    pub(crate) bounds: PageRect,
    pub(crate) geometry: ObjectGeometry,
}

thread_local! {
    /// The last page's objects: the pointer asks for them at every move.
    static PLACES: std::cell::RefCell<Option<(jueony_editor_native::DocumentVersion, u32, Vec<(BodyObjectAddress, PageRect)>)>> =
        const { std::cell::RefCell::new(None) };
    /// The same for what its groups hold.
    static LEAVES: std::cell::RefCell<Option<(jueony_editor_native::DocumentVersion, u32, Vec<(BodyObjectAddress, usize, PageRect)>)>> =
        const { std::cell::RefCell::new(None) };
}

impl Preview {
    /// Every object of the shown page with its box, OLE objects included.
    pub(crate) fn page_object_places(&self) -> Vec<(BodyObjectAddress, PageRect)> {
        let Some(shown) = self.page().map(|page| page.index) else { return Vec::new() };
        let known = PLACES.with_borrow(|places| places.as_ref()
            .filter(|(version, page, _)| *version == self.version && *page == shown).map(|(_, _, objects)| objects.clone()));
        if let Some(objects) = known {
            return objects;
        }
        let mut objects = self.box_page_objects();
        if let Some(page) = self.page() {
            for ole in &page.ole_objects {
                if !objects.iter().any(|(owner, _)| *owner == ole.owner) {
                    objects.push((ole.owner, ole.bounds));
                }
            }
        }
        PLACES.set(Some((self.version, shown, objects.clone())));
        objects
    }

    /// The drawing objects in the groups of the shown page, for the ends of a 연결선: the group, the
    /// object's number in it and its box.
    pub(crate) fn page_group_leaves(&self) -> Vec<(BodyObjectAddress, usize, PageRect)> {
        let Some(shown) = self.page().map(|page| page.index) else { return Vec::new() };
        let known = LEAVES.with_borrow(|leaves| leaves.as_ref()
            .filter(|(version, page, _)| *version == self.version && *page == shown).map(|(_, _, found)| found.clone()));
        known.unwrap_or_else(|| {
            let found = self.editor.group_leaf_places(self.version, shown);
            LEAVES.set(Some((self.version, shown, found.clone())));
            found
        })
    }

    /// The addresses of the objects chosen by a click, 개체 선택 or Shift+클릭.
    pub(crate) fn chosen_owners(&self) -> Vec<BodyObjectAddress> {
        let boxed = self.boxed_owners();
        if !boxed.is_empty() {
            return boxed;
        }
        self.clicked_object()
            .or_else(|| self.selected_equation().map(|equation| equation.owner))
            .or_else(|| self.selected_ole_object().map(|ole| ole.owner))
            .into_iter().collect()
    }

    /// The chosen objects with their boxes; a turned object's box is the one around it.
    pub(crate) fn chosen_objects(&self) -> Vec<ChosenObject> {
        let owners = self.chosen_owners();
        if owners.is_empty() {
            return Vec::new();
        }
        let places = self.page_object_places();
        owners.into_iter().filter_map(|owner| {
            let bounds = places.iter().find(|(known, _)| *known == owner)?.1;
            let geometry = self.editor.object_geometry(self.version, owner)?;
            let bounds = if geometry.rotation.rem_euclid(360) != 0 {
                let (width, height) = (f64::from(geometry.width) / 75.0, f64::from(geometry.height) / 75.0);
                let (x, y) = (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
                PageRect { x: x - width / 2.0, y: y - height / 2.0, width, height }
            } else {
                bounds
            };
            Some(ChosenObject { owner, bounds, geometry })
        }).collect()
    }

    /// The paper points of a line, 연결선, 다각형 or 곡선 in page DIPs, and whether it is closed.
    pub(crate) fn object_points(&self, owner: BodyObjectAddress) -> Option<(Vec<(f64, f64)>, bool)> {
        let (points, closed) = self.editor.object_points(self.version, owner)?;
        Some((points.into_iter().map(|(x, y)| (f64::from(x) / 75.0, f64::from(y) / 75.0)).collect(), closed))
    }

    pub(crate) fn object_geometry_of(&self, owner: BodyObjectAddress) -> Option<ObjectGeometry> {
        self.editor.object_geometry(self.version, owner)
    }

    /// The object a pointer at the point would choose, for the pointer's shape. Over the text only
    /// objects in front of it count.
    pub(crate) fn object_under_pointer(&self, x: f64, y: f64) -> Option<(BodyObjectAddress, ObjectKind)> {
        let page = self.page()?;
        let on_text = page.text.iter().any(|run| contains(run.bounds, x, y));
        let mut hits: Vec<(BodyObjectAddress, PageRect)> = self.page_object_places().into_iter()
            .filter(|(_, bounds)| contains(*bounds, x, y)).collect();
        hits.sort_by(|a, b| (a.1.width * a.1.height).total_cmp(&(b.1.width * b.1.height)));
        hits.into_iter().find_map(|(owner, _)| {
            let geometry = self.editor.object_geometry(self.version, owner)?;
            (geometry.kind != ObjectKind::Table && (!on_text || geometry.over_text)).then_some((owner, geometry.kind))
        })
    }

    /// The table whose outer edge is within `near` of the point, from the outside.
    pub(crate) fn table_frame_at(&self, x: f64, y: f64, near: f64) -> Option<BodyObjectAddress> {
        let page = self.page()?;
        self.page_object_places().into_iter().filter(|(owner, _)| if owner.is_inner() {
            self.editor.object_geometry(self.version, *owner).is_some_and(|geometry| geometry.kind == ObjectKind::Table)
        } else {
            page.table_cells.iter().any(|cell| cell.table.anchor == owner.anchor && cell.table.control == owner.control)
        }).find(|(_, bounds)| {
            let around = PageRect { x: bounds.x - near, y: bounds.y - near, width: bounds.width + 2.0 * near, height: bounds.height + 2.0 * near };
            contains(around, x, y) && !contains(*bounds, x, y)
        }).map(|(owner, _)| owner)
    }

    /// Chooses one object as a click on its kind does, or several as 개체 선택 does.
    pub(crate) fn choose_owners(&mut self, owners: &[BodyObjectAddress]) -> bool {
        self.clear_pointer_object_focus();
        self.clear_box_selection();
        let [owner] = owners else { return self.choose_objects(owners) > 0 };
        let owner = *owner;
        if owner.is_inner() {
            return self.choose_inner_object(owner) || self.choose_objects(owners) > 0;
        }
        let caret = TextPosition { paragraph: owner.anchor, byte: 0 };
        let Some(page) = self.page() else { return false };
        let index = page.index;
        let picture = page.pictures.iter().any(|item| item.owner == Some(owner));
        let equation = page.equations.iter().any(|item| item.owner == owner);
        let text_box = page.text_boxes.iter().any(|item| item.owner == owner)
            || page.rotated_text_boxes.iter().any(|item| item.owner == owner);
        let ole = page.ole_objects.iter().any(|item| item.owner == owner);
        if !picture && !equation && !text_box && !ole {
            return self.choose_objects(owners) > 0;
        }
        if self.set_pointer_selection(caret, caret).is_none() {
            return false;
        }
        let version = self.version;
        if picture {
            self.picture_focus = Some((version, index, owner));
        } else if equation {
            self.equation_focus = Some((version, index, owner));
        } else if text_box {
            self.text_box_focus = Some((version, index, owner));
        } else {
            self.ole_focus = Some((version, index, owner, self.caret));
        }
        true
    }

    /// One pointer or key edit of objects as one undo step; they stay chosen on `page`.
    pub(crate) fn apply_object_edit(&mut self, edit: &ObjectEdit, page: Option<u32>) -> Result<Vec<BodyObjectAddress>, DocumentError> {
        self.cancel_pending_input();
        let (version, chosen) = self.editor.edit_object_geometry(self.version, edit)?;
        self.refresh_story_page(version);
        if let Some(page) = page.filter(|page| self.page().is_some_and(|shown| shown.index != *page)) {
            self.show_page_index(page);
        }
        self.cell_focus = None;
        self.cell_view = None;
        self.choose_owners(&chosen);
        Ok(chosen)
    }

    /// Shows another page without moving the caret, as a drag over the page's edge does.
    pub(crate) fn show_page_index(&mut self, index: u32) -> bool {
        match super::document_page(&self.editor, self.version, index) {
            Ok(page) => {
                self.page = Some(page);
                true
            }
            Err(_) => false,
        }
    }

    /// 뒤 개체로 (Tab) and 앞 개체로 (Shift+Tab): the next object on the page in reading order, then
    /// the first or last one of a page further on. False when the document holds no other object.
    pub(crate) fn choose_next_object(&mut self, back: bool) -> bool {
        let order = |preview: &Self| {
            let mut places = preview.page_object_places();
            // From an object in a cell or box Tab goes through those there, else through the body's.
            let inside = preview.chosen_owners().last().filter(|owner| owner.is_inner()).map(|owner| owner.anchor);
            places.retain(|(owner, _)| match inside {
                Some(anchor) => owner.is_inner() && owner.anchor == anchor,
                None => !owner.is_inner(),
            });
            if inside.is_none() {
                places.sort_by_key(|(owner, _)| (owner.anchor.section, owner.anchor.index, owner.control));
            }
            places.into_iter().map(|(owner, _)| owner).collect::<Vec<_>>()
        };
        let Some(shown) = self.page().map(|page| page.index) else { return false };
        let here = order(self);
        let at = self.chosen_owners().last().and_then(|owner| here.iter().position(|known| known == owner));
        let next = match at {
            Some(at) if back => at.checked_sub(1),
            Some(at) => Some(at + 1),
            None if back => here.len().checked_sub(1),
            None => Some(0),
        };
        if let Some(owner) = next.and_then(|next| here.get(next)).copied() {
            return self.choose_owners(&[owner]);
        }
        if at.is_some_and(|at| here[at].is_inner()) {
            let around = if back { here.last() } else { here.first() };
            return around.copied().is_some_and(|owner| self.choose_owners(&[owner]));
        }
        let count = self.page_count().unwrap_or(1).max(1);
        for away in 1..=count {
            let index = if back { (shown + count - away % count) % count } else { (shown + away) % count };
            if !self.show_page_index(index) {
                break;
            }
            let there = order(self);
            let found = if back { there.last() } else { there.first() };
            if let Some(owner) = found.copied() {
                return self.choose_owners(&[owner]);
            }
        }
        self.show_page_index(shown);
        false
    }

    /// Leaves the chosen objects; the caret stays at their paragraph.
    pub(crate) fn leave_objects(&mut self) {
        self.clear_box_selection();
        self.clear_pointer_object_focus();
    }
}
