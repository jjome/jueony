//! N015: the Rectangle child of a direct body group under a point, also where its story paints
//! no text. Ordered group selections use it for children that have no text run to hit.
use ::rhwp::model::{control::Control, shape::ShapeObject};
use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

use super::{body_paragraph, intersect_rects, page_rect, EngineDocument};
use crate::{BodyObjectAddress, BodyParagraph, DirectGroupShapeHit, Rect};

/// Visible direct group Rectangles containing the point, with their group node and clipped
/// bounds. More than one hit means overlapping children, which the caller refuses.
fn collect_group_rectangles<'a>(
    node: &'a RenderNode, mut clip: Rect, x: f64, y: f64, parent: Option<&'a RenderNode>,
    hits: &mut Vec<(&'a RenderNode, &'a RenderNode, Rect)>,
) {
    if !node.visible || node.editor_only || hits.len() > 1 {
        return;
    }
    if let RenderNodeType::Body { clip_rect: Some(body) } = &node.node_type {
        let Some(body_clip) = intersect_rects(clip, page_rect(*body)) else { return };
        clip = body_clip;
    }
    if let (RenderNodeType::Rectangle(_), Some(group)) = (&node.node_type, parent)
        && matches!(&group.node_type, RenderNodeType::Group(_))
        && node.direct_group_rectangle_source().is_some()
    {
        if let Some(visible) = intersect_rects(clip, page_rect(node.bbox))
            && x >= visible.x && x < visible.x + visible.width && y >= visible.y && y < visible.y + visible.height
        {
            hits.push((group, node, visible));
        }
        return;
    }
    for child in &node.children {
        collect_group_rectangles(child, clip, x, y, Some(node), hits);
    }
}

impl EngineDocument {
    pub(crate) fn direct_group_shape_hit(&self, page: u32, x: f64, y: f64) -> Option<DirectGroupShapeHit> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let tree = self.core.build_page_render_tree(page).ok()?;
        let mut hits = Vec::new();
        collect_group_rectangles(&tree.root, page_rect(tree.root.bbox), x, y, None, &mut hits);
        let [(group_node, rectangle, bounds)] = hits.as_slice() else { return None };
        let RenderNodeType::Group(rendered) = &group_node.node_type else { return None };
        let marker = rectangle.direct_group_rectangle_source()?;
        if (rendered.section_index, rendered.para_index, rendered.control_index)
            != (Some(marker.section), Some(marker.paragraph), Some(marker.control))
            || group_node.children.iter().filter(|child| child.direct_group_rectangle_source() == Some(marker)).count() != 1
        {
            return None;
        }
        let group = BodyObjectAddress {
            anchor: BodyParagraph { section: marker.section, paragraph: marker.paragraph }, control: marker.control,
        };
        let host = body_paragraph(&self.core, group.anchor)?;
        let Control::Shape(shape) = host.controls.get(group.control)? else { return None };
        let ShapeObject::Group(model) = shape.as_ref() else { return None };
        matches!(model.children.get(marker.child)?, ShapeObject::Rectangle(_))
            .then_some(DirectGroupShapeHit { group, child: marker.child, bounds: *bounds })
    }
}

#[cfg(test)]
mod tests {
    use crate::{open_document, BodyObjectKind, BodyParagraph, PageRange};

    #[test]
    fn n015_direct_group_rectangle_children_are_hit_without_text_in_both_formats() {
        const FIXTURE: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/grouped-textbox.hwpx");
        for format in [crate::DocumentFormat::Hwp, crate::DocumentFormat::Hwpx] {
            let seed = open_document(FIXTURE).unwrap();
            let document = open_document(&seed.encode(format).unwrap()).unwrap();
            let anchor = BodyParagraph { section: 0, paragraph: 0 };
            let group = document.body_objects(anchor).unwrap().into_iter()
                .find(|object| object.kind == BodyObjectKind::Group).unwrap().address;
            let layout = document.layout(PageRange(0..1)).unwrap();
            let run = layout.pages[0].text.iter().find(|run| run.text.contains("그룹 표시")).expect("group child run").bounds;
            let on_text = (run.x + run.width / 2.0, run.y + run.height / 2.0);
            let hit = document.direct_group_shape_hit(0, on_text.0, on_text.1).expect("the text child's Rectangle");
            let text = document.direct_group_text_hit(0, on_text.0, on_text.1).expect("its text run");
            assert_eq!((hit.group, hit.child), (group, text.child), "{format:?}");
            assert!(hit.bounds.x <= run.x && hit.bounds.y <= run.y, "{format:?}: the whole child, not the run");
            assert!(document.direct_group_shape_hit(0, -1.0, on_text.1).is_none(), "{format:?}");
            assert!(document.direct_group_shape_hit(0, f64::NAN, on_text.1).is_none(), "{format:?}");
            assert!(document.direct_group_shape_hit(u32::MAX, on_text.0, on_text.1).is_none(), "{format:?}");
        }
    }
}
