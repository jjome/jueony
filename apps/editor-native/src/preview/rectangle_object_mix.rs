use super::{Preview, document_page};
use jueony_editor_native::view_preferences::{
    CellDocumentFingerprint,
    rectangle_object_mix::{MixedObjectKind, MixedPageObject, StoredRectangleObjectMix, mixed_page_objects},
};
use jueony_editor_native::{BodyObjectAddress, PageRect, TextPosition};

/// N015: Ctrl+click keeps one read-only order over rectangles mixed with inline PNGs and
/// equations. It starts only when the click adds the other kind to an existing selection,
/// so rectangle-only and picture-only gestures keep their established paths.
impl Preview {
    pub(crate) fn begin_rectangle_object_mix_drag(
        &mut self, x: f64, y: f64, extend: bool,
    ) -> Option<super::TextDrag> {
        if !extend || self.has_unsaved_changes() {
            return None;
        }
        let page = self.page()?;
        let index = page.index;
        let objects = mixed_page_objects(page)?;
        let hit = objects.iter().rposition(|object| object.hits(x, y))?;
        let mut order = match &self.rectangle_object_mix {
            Some((version, page, order)) if *version == self.version && *page == index => order.clone(),
            _ => {
                let seed = self.mix_seed(&objects);
                let rectangle = |index: &usize| objects[*index].kind == MixedObjectKind::Rectangle;
                let adds_other_kind = !seed.is_empty() && !seed.contains(&hit)
                    && (seed.iter().all(rectangle) != rectangle(&hit));
                if !adds_other_kind {
                    return None;
                }
                seed
            }
        };
        if let Some(position) = order.iter().position(|&selected| selected == hit) {
            order.remove(position);
        } else {
            order.push(hit);
        }
        let caret_owner = order.last().map_or(objects[hit].owner, |&active| objects[active].owner);
        let caret = TextPosition { paragraph: caret_owner.anchor, byte: 0 };
        self.set_pointer_selection(caret, caret)?;
        let count = order.len();
        self.rectangle_object_mix = (count != 0).then(|| (self.version, index, order));
        self.show_notice(if count == 0 { "개체 선택을 해제했습니다.".to_owned() } else { format!("개체 {count}개를 선택했습니다.") });
        Some(super::TextDrag { version: self.version, anchor: super::PointerPosition::Picture })
    }

    /// Indices of the currently selected rectangles, picture or equation in their click order.
    fn mix_seed(&self, objects: &[MixedPageObject]) -> Vec<usize> {
        let find = |kind, owner: BodyObjectAddress| {
            objects.iter().position(|object| object.kind == kind && object.owner == owner)
        };
        let mut rectangles: Vec<BodyObjectAddress> = Vec::new();
        if let Some((rectangle, _)) = self.selected_rectangle() {
            rectangles.push(rectangle.owner);
        }
        rectangles.extend(self.rectangle_pair_highlights().into_iter().flatten());
        rectangles.extend(self.rectangle_triple_highlights().into_iter().flatten());
        rectangles.extend(self.rectangle_set_highlights());
        let mut seed: Vec<usize> = Vec::new();
        for owner in rectangles {
            match find(MixedObjectKind::Rectangle, owner) {
                Some(index) if !seed.contains(&index) => seed.push(index),
                Some(_) => {}
                None => return Vec::new(),
            }
        }
        if self.picture_selection_bounds().is_some()
            && let Some((_, _, owner)) = self.picture_focus
        {
            match find(MixedObjectKind::Picture, owner) {
                Some(index) => seed.push(index),
                None => return Vec::new(),
            }
        }
        if let Some(equation) = self.selected_equation() {
            match find(MixedObjectKind::Equation, equation.owner) {
                Some(index) => seed.push(index),
                None => return Vec::new(),
            }
        }
        seed
    }

    pub(crate) fn has_rectangle_object_mix(&self) -> bool {
        self.rectangle_object_mix.as_ref().is_some_and(|(version, index, _)| {
            *version == self.version && self.page().is_some_and(|page| page.index == *index)
        })
    }

    fn rectangle_object_mix_objects(&self) -> Option<Vec<MixedPageObject>> {
        let (version, index, order) = self.rectangle_object_mix.as_ref()?;
        let page = self.page().filter(|page| page.index == *index && self.version == *version)?;
        let objects = mixed_page_objects(page)?;
        order.iter().map(|&selected| objects.get(selected).copied()).collect()
    }

    /// Bounds in click order; the renderer draws the last one as the active object.
    pub(crate) fn rectangle_object_mix_bounds(&self) -> Vec<PageRect> {
        self.rectangle_object_mix_objects()
            .map(|objects| objects.into_iter().map(|object| object.bounds).collect())
            .unwrap_or_default()
    }

    #[cfg_attr(not(all(test, feature = "native-isolated-desktop-tests")), allow(dead_code))]
    pub(crate) fn rectangle_object_mix_owners(&self) -> Vec<(MixedObjectKind, BodyObjectAddress)> {
        self.rectangle_object_mix_objects()
            .map(|objects| objects.into_iter().map(|object| (object.kind, object.owner)).collect())
            .unwrap_or_default()
    }

    pub(crate) fn capture_rectangle_object_mix(
        &self, fingerprint: CellDocumentFingerprint,
    ) -> Option<StoredRectangleObjectMix> {
        let (version, index, order) = self.rectangle_object_mix.as_ref()?;
        let page = self.page().filter(|page| page.index == *index && self.version == *version)?;
        let objects = mixed_page_objects(page)?;
        StoredRectangleObjectMix::capture(fingerprint, page.index, &objects, order)
    }

    pub(crate) fn restore_rectangle_object_mix(
        &mut self, fingerprint: CellDocumentFingerprint, saved: &StoredRectangleObjectMix,
    ) -> bool {
        let Ok(page) = document_page(&self.editor, self.version, saved.page()) else { return false };
        let Some(objects) = mixed_page_objects(&page) else { return false };
        let Some(order) = saved.restore(fingerprint, page.index, &objects) else { return false };
        let Some(&active) = order.last() else { return false };
        let caret = TextPosition { paragraph: objects[active].owner.anchor, byte: 0 };
        if self.set_pointer_selection(caret, caret).is_none() {
            return false;
        }
        self.rectangle_object_mix = Some((self.version, page.index, order));
        self.page = Some(page);
        true
    }
}
