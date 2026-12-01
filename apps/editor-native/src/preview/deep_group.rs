//! N014: a text box three or more group levels below a root body group is selected by a click
//! on its line and shown in the read-only line view. The click point is kept so the selection
//! is verified against the current render before every use.
use super::Preview;
use jueony_editor_native::{DeepGroupTextHit, PageRect};

impl Preview {
    /// The deep group line under the point, outside any selectable text box.
    pub(crate) fn deep_group_text_view(&self, x: f64, y: f64) -> Option<(DeepGroupTextHit, String)> {
        let page = self.page()?;
        if page.text_boxes.iter().any(|item| {
            let b = item.bounds;
            x >= b.x && x < b.x + b.width && y >= b.y && y < b.y + b.height
        }) {
            return None;
        }
        self.editor.deep_group_text_view(self.version, page.index, x, y)
    }

    /// The displayed page index and deep group hit under a click.
    pub(super) fn deep_group_hit_at(&self, x: f64, y: f64) -> Option<(u32, DeepGroupTextHit)> {
        let index = self.page()?.index;
        self.deep_group_text_view(x, y).map(|(hit, _)| (index, hit))
    }

    /// The selected deep group line when its click point still hits the same line.
    pub(crate) fn selected_deep_group_text_box_view(&self) -> Option<(DeepGroupTextHit, String)> {
        let (version, page, point, hit) = self.deep_group_focus.as_ref()?;
        if *version != self.version || self.page()?.index != *page {
            return None;
        }
        self.deep_group_text_view(point.0, point.1).filter(|(current, _)| current == hit)
    }

    /// The click point of the selected deep group line while it still hits the same line.
    pub(crate) fn selected_deep_group_point(&self) -> Option<(f64, f64)> {
        self.selected_deep_group_text_box_view()?;
        self.deep_group_focus.as_ref().map(|(_, _, point, _)| *point)
    }

    pub(crate) fn has_deep_group_focus(&self) -> bool {
        self.deep_group_focus.as_ref().is_some_and(|(version, page, _, _)| {
            *version == self.version && self.page().is_some_and(|current| current.index == *page)
        })
    }

    /// Outline of the selected deep group line.
    pub(crate) fn selected_deep_group_bounds(&self) -> Option<PageRect> {
        self.has_deep_group_focus().then(|| self.deep_group_focus.as_ref().map(|(_, _, _, hit)| hit.bounds)).flatten()
    }
}
