use super::Preview;
use jueony_editor_native::view_preferences::{
    CellDocumentFingerprint, ViewSourceGeneration, group_child_order::{MAX_GROUP_CHILDREN, StoredGroupChildOrder},
};
use jueony_editor_native::{DirectGroupTextHit, GroupTextHit, PageRect};

/// N015: Ctrl+click picks text-bearing children of one direct body group in order.
/// The picks stay read-only; a plain click still opens the single group highlight.
impl Preview {
    pub(crate) fn begin_group_child_order_drag(
        &mut self, x: f64, y: f64, extend: bool,
    ) -> Option<super::TextDrag> {
        if !extend || self.has_unsaved_changes() {
            return None;
        }
        let index = self.page()?.index;
        let Some(GroupTextHit::Direct(hit)) = self.group_text_hit(x, y) else { return None };
        let mut picks = match &self.group_child_order {
            Some((version, page, picks)) if *version == self.version && *page == index
                && picks.first().is_some_and(|(_, first)| first.group == hit.group) => picks.clone(),
            _ => Vec::new(),
        };
        if let Some(position) = picks.iter().position(|(_, picked)| picked.child == hit.child) {
            picks.remove(position);
        } else if picks.len() < MAX_GROUP_CHILDREN {
            picks.push(((x, y), hit));
        } else {
            return None;
        }
        self.clear_pointer_object_focus();
        let count = picks.len();
        self.group_child_order = (count != 0).then(|| (self.version, index, picks));
        self.show_notice(match count {
            0 => "그룹 안 개체 선택을 해제했습니다.".to_owned(),
            count => format!("그룹 안 개체 {count}개를 선택했습니다."),
        });
        Some(super::TextDrag { version: self.version, anchor: super::PointerPosition::Picture })
    }

    pub(crate) fn has_group_child_order(&self) -> bool {
        self.group_child_order.as_ref().is_some_and(|(version, index, _)| {
            *version == self.version && self.page().is_some_and(|page| page.index == *index)
        })
    }

    /// Picks whose stored point still hits the same group child on the displayed page.
    fn current_group_child_order(&self) -> Option<&[((f64, f64), DirectGroupTextHit)]> {
        let (version, index, picks) = self.group_child_order.as_ref()?;
        if *version != self.version || self.page()?.index != *index {
            return None;
        }
        picks.iter().all(|((x, y), picked)| {
            matches!(self.group_text_hit(*x, *y), Some(GroupTextHit::Direct(current)) if current == *picked)
        }).then_some(picks.as_slice())
    }

    #[cfg_attr(not(all(test, feature = "native-isolated-desktop-tests")), allow(dead_code))]
    pub(crate) fn group_child_order_children(&self) -> Vec<usize> {
        self.current_group_child_order().map(|picks| picks.iter().map(|(_, hit)| hit.child).collect()).unwrap_or_default()
    }

    /// Bounds of the ordered selection the renderer outlines, the last one as active:
    /// a rectangle mix when present, otherwise the picked group children.
    pub(crate) fn ordered_object_bounds(&self) -> Vec<PageRect> {
        let mix = self.rectangle_object_mix_bounds();
        if !mix.is_empty() {
            return mix;
        }
        let picks: Vec<PageRect> = self.current_group_child_order()
            .map(|picks| picks.iter().map(|(_, hit)| hit.bounds).collect()).unwrap_or_default();
        if !picks.is_empty() {
            return picks;
        }
        // A selected rotated text box has no unrotated outline in the renderer's text box path.
        self.selected_rotated_text_box_bounds().or_else(|| self.selected_cell_text_box_bounds())
            .or_else(|| self.restored_group_child_bounds()).into_iter().collect()
    }

    pub(crate) fn capture_group_child_order(
        &self, fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration,
    ) -> Option<StoredGroupChildOrder> {
        let picks = self.current_group_child_order()?;
        StoredGroupChildOrder::capture(fingerprint, generation, self.page()?.index, picks)
    }

    pub(crate) fn restore_group_child_order(
        &mut self, fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration,
        saved: &StoredGroupChildOrder,
    ) -> bool {
        let Some(index) = self.page().map(|page| page.index) else { return false };
        let picks = saved.restore(fingerprint, generation, index, |x, y| match self.group_text_hit(x, y) {
            Some(GroupTextHit::Direct(hit)) => Some(hit),
            _ => None,
        });
        let Some(picks) = picks else { return false };
        self.clear_pointer_object_focus();
        self.group_child_order = Some((self.version, index, picks));
        true
    }
}
