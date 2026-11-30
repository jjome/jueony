use super::Preview;
use jueony_editor_native::view_preferences::{
    CellDocumentFingerprint, ViewSourceGeneration, group_child_order::{MAX_GROUP_CHILDREN, StoredGroupChildOrder},
};
use jueony_editor_native::{BodyObjectAddress, GroupTextHit, PageRect};

fn hit_group(hit: &GroupTextHit) -> BodyObjectAddress {
    match hit {
        GroupTextHit::Direct(hit) => hit.group,
        GroupTextHit::Nested(hit) => hit.group,
    }
}

/// The child index at each group level below the root group.
fn hit_path(hit: &GroupTextHit) -> Vec<usize> {
    match hit {
        GroupTextHit::Direct(hit) => vec![hit.child],
        GroupTextHit::Nested(hit) => hit.children.to_vec(),
    }
}

fn hit_bounds(hit: &GroupTextHit) -> PageRect {
    match hit {
        GroupTextHit::Direct(hit) => hit.bounds,
        GroupTextHit::Nested(hit) => hit.bounds,
    }
}

/// N015: Ctrl+click picks text-bearing children of one direct body group in order, direct
/// children and children of a group one level below it alike. The picks stay read-only; a
/// plain click still opens the single group highlight.
impl Preview {
    pub(crate) fn begin_group_child_order_drag(
        &mut self, x: f64, y: f64, extend: bool,
    ) -> Option<super::TextDrag> {
        if !extend || self.has_unsaved_changes() {
            return None;
        }
        let index = self.page()?.index;
        let hit = self.group_text_hit(x, y)?;
        let mut picks = match &self.group_child_order {
            Some((version, page, picks)) if *version == self.version && *page == index
                && picks.first().is_some_and(|(_, first)| hit_group(first) == hit_group(&hit)) => picks.clone(),
            _ => Vec::new(),
        };
        if let Some(position) = picks.iter().position(|(_, picked)| hit_path(picked) == hit_path(&hit)) {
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
    fn current_group_child_order(&self) -> Option<&[((f64, f64), GroupTextHit)]> {
        let (version, index, picks) = self.group_child_order.as_ref()?;
        if *version != self.version || self.page()?.index != *index {
            return None;
        }
        picks.iter().all(|((x, y), picked)| self.group_text_hit(*x, *y).as_ref() == Some(picked))
            .then_some(picks.as_slice())
    }

    /// The first-level child index of each current pick, in click order.
    #[cfg_attr(not(all(test, feature = "native-isolated-desktop-tests")), allow(dead_code))]
    pub(crate) fn group_child_order_children(&self) -> Vec<usize> {
        self.group_child_order_paths().into_iter().filter_map(|path| path.first().copied()).collect()
    }

    /// The child path of each current pick, in click order: one index for a direct child and
    /// two for a child of a nested group.
    #[cfg_attr(not(all(test, feature = "native-isolated-desktop-tests")), allow(dead_code))]
    pub(crate) fn group_child_order_paths(&self) -> Vec<Vec<usize>> {
        self.current_group_child_order().map(|picks| picks.iter().map(|(_, hit)| hit_path(hit)).collect())
            .unwrap_or_default()
    }

    /// Bounds of the ordered selection the renderer outlines, the last one as active:
    /// a rectangle mix when present, otherwise the picked group children.
    pub(crate) fn ordered_object_bounds(&self) -> Vec<PageRect> {
        let mix = self.rectangle_object_mix_bounds();
        if !mix.is_empty() {
            return mix;
        }
        let picks: Vec<PageRect> = self.current_group_child_order()
            .map(|picks| picks.iter().map(|(_, hit)| hit_bounds(hit)).collect()).unwrap_or_default();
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
        StoredGroupChildOrder::capture_hits(fingerprint, generation, self.page()?.index, picks)
    }

    pub(crate) fn restore_group_child_order(
        &mut self, fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration,
        saved: &StoredGroupChildOrder,
    ) -> bool {
        let Some(index) = self.page().map(|page| page.index) else { return false };
        let picks = saved.restore_hits(fingerprint, generation, index, |x, y| self.group_text_hit(x, y));
        let Some(picks) = picks else { return false };
        self.clear_pointer_object_focus();
        self.group_child_order = Some((self.version, index, picks));
        true
    }
}
