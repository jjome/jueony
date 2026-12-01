//! N015: the topmost direct child of a root body group under a point, of any shape kind and also where
//! it paints no text. Ordered group selections use it for children without a text run to hit.
//! The render marker comes from the `n015-gchild` engine patch.
use ::rhwp::model::{control::Control, shape::ShapeObject};
use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

use super::{body_paragraph, intersect_rects, page_rect, EngineDocument};
use crate::{BodyObjectAddress, BodyParagraph, DirectGroupShapeHit, Rect};

/// The most overlapping children a point is resolved among.
const MAX_HITS: usize = 64;

/// Visible direct group children containing the point, with their group node and clipped
/// bounds, in paint order. Overlapping children all appear; the caller takes the topmost.
fn collect_group_children<'a>(
    node: &'a RenderNode, mut clip: Rect, x: f64, y: f64, parent: Option<&'a RenderNode>,
    hits: &mut Vec<(&'a RenderNode, &'a RenderNode, Rect)>,
) {
    if !node.visible || node.editor_only || hits.len() >= MAX_HITS {
        return;
    }
    if let RenderNodeType::Body { clip_rect: Some(body) } = &node.node_type {
        let Some(body_clip) = intersect_rects(clip, page_rect(*body)) else { return };
        clip = body_clip;
    }
    // rhwp-wrap is edition 2021, so these conditions are written without let chains.
    let group = parent.filter(|group| {
        matches!(&group.node_type, RenderNodeType::Group(_)) && node.direct_group_child_source().is_some()
    });
    if let Some(group) = group {
        let visible = intersect_rects(clip, page_rect(node.bbox)).filter(|visible| {
            x >= visible.x && x < visible.x + visible.width && y >= visible.y && y < visible.y + visible.height
        });
        if let Some(visible) = visible {
            hits.push((group, node, visible));
        }
        return;
    }
    for child in &node.children {
        collect_group_children(child, clip, x, y, Some(node), hits);
    }
}

impl EngineDocument {
    pub(crate) fn direct_group_shape_hit(&self, page: u32, x: f64, y: f64) -> Option<DirectGroupShapeHit> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let tree = self.core.build_page_render_tree(page).ok()?;
        let mut hits = Vec::new();
        collect_group_children(&tree.root, page_rect(tree.root.bbox), x, y, None, &mut hits);
        // Children paint in order, so the last child holding the point is the one on top. An
        // HWP round trip may lay group children over one another.
        if hits.len() >= MAX_HITS {
            return None;
        }
        let (group_node, shape_node, bounds) = hits.last()?;
        let RenderNodeType::Group(rendered) = &group_node.node_type else { return None };
        let marker = shape_node.direct_group_child_source()?;
        if (rendered.section_index, rendered.para_index, rendered.control_index)
            != (Some(marker.section), Some(marker.paragraph), Some(marker.control))
            || group_node.children.iter().filter(|child| child.direct_group_child_source() == Some(marker)).count() != 1
        {
            return None;
        }
        let group = BodyObjectAddress {
            anchor: BodyParagraph { section: marker.section, paragraph: marker.paragraph }, control: marker.control,
        };
        let host = body_paragraph(&self.core, group.anchor)?;
        let Control::Shape(shape) = host.controls.get(group.control)? else { return None };
        let ShapeObject::Group(model) = shape.as_ref() else { return None };
        model.children.get(marker.child)?;
        Some(DirectGroupShapeHit { group, child: marker.child, bounds: *bounds })
    }
}

#[cfg(test)]
mod tests {
    use ::rhwp::renderer::render_tree::RenderNodeType;

    use super::page_rect;
    use crate::{open_document, BodyObjectKind, BodyParagraph, PageRange};

    /// Every rendered node whose box holds the point, with its depth, kind and group markers,
    /// so a failing run shows why no single direct group child was hit.
    fn nodes_at(document: &crate::Document, x: f64, y: f64) -> String {
        fn walk(node: &::rhwp::renderer::render_tree::RenderNode, depth: usize, x: f64, y: f64, out: &mut Vec<String>) {
            let b = page_rect(node.bbox);
            if x >= b.x && x < b.x + b.width && y >= b.y && y < b.y + b.height {
                let kind: String = format!("{:?}", node.node_type).chars().take(48).collect();
                out.push(format!(
                    "{depth} {kind} visible={} editor_only={} child_source={:?} rectangle_source={:?} bounds={b:?}",
                    node.visible, node.editor_only, node.direct_group_child_source(), node.direct_group_rectangle_source(),
                ));
            }
            for child in &node.children {
                walk(child, depth + 1, x, y, out);
            }
        }
        let tree = document.inner.core.build_page_render_tree(0).unwrap();
        let mut out = Vec::new();
        walk(&tree.root, 0, x, y, &mut out);
        out.join("\n")
    }

    #[test]
    fn n015_direct_group_children_are_hit_with_or_without_text_in_both_formats() {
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
            let text = document.direct_group_text_hit(0, on_text.0, on_text.1).expect("its text run");

            // The rendered children holding a point, in paint order. An HWP round trip of this
            // fixture lays both children at the same place, so a point may hold both.
            let tree = document.inner.core.build_page_render_tree(0).unwrap();
            let rendered_group = tree.root.children.iter().chain(tree.root.children.iter().flat_map(|node| node.children.iter()))
                .find(|node| matches!(&node.node_type, RenderNodeType::Group(owner)
                    if (owner.section_index, owner.para_index, owner.control_index) == (Some(0), Some(0), Some(group.control))))
                .expect("rendered root group");
            let holders = |x: f64, y: f64| rendered_group.children.iter().filter_map(|node| {
                let source = node.direct_group_child_source()?;
                let b = page_rect(node.bbox);
                (x >= b.x && x < b.x + b.width && y >= b.y && y < b.y + b.height).then_some(source.child)
            }).collect::<Vec<_>>();

            let on_text_holders = holders(on_text.0, on_text.1);
            assert!(on_text_holders.contains(&text.child), "{format:?}: {on_text_holders:?}");
            let hit = document.direct_group_shape_hit(0, on_text.0, on_text.1).unwrap_or_else(|| panic!(
                "{format:?}: the topmost child under the text\n{}", nodes_at(&document, on_text.0, on_text.1),
            ));
            assert_eq!((hit.group, Some(hit.child)), (group, on_text_holders.last().copied()), "{format:?}: the topmost child");
            let b = hit.bounds;
            assert!(b.x <= on_text.0 && on_text.0 < b.x + b.width && b.y <= on_text.1 && on_text.1 < b.y + b.height,
                "{format:?}: the whole child holds the point");

            // The group's other child paints no text; near its bottom-right corner it is hit by
            // its shape alone, and it paints after the text child.
            let sibling = rendered_group.children.iter()
                .find(|node| node.direct_group_child_source().is_some_and(|source| source.child != text.child))
                .expect("rendered non-text sibling");
            let b = page_rect(sibling.bbox);
            let corner = (b.x + b.width - 1.0, b.y + b.height - 1.0);
            assert!(document.group_text_hit(0, corner.0, corner.1).is_none(), "{format:?}: no text run there");
            let other = document.direct_group_shape_hit(0, corner.0, corner.1).unwrap_or_else(|| panic!(
                "{format:?}: the non-text sibling\n{}", nodes_at(&document, corner.0, corner.1),
            ));
            assert_eq!(other.group, group, "{format:?}");
            assert_eq!(Some(other.child), holders(corner.0, corner.1).last().copied(), "{format:?}");
            assert_ne!(other.child, text.child, "{format:?}");

            assert!(document.direct_group_shape_hit(0, -1.0, on_text.1).is_none(), "{format:?}");
            assert!(document.direct_group_shape_hit(0, f64::NAN, on_text.1).is_none(), "{format:?}");
            assert!(document.direct_group_shape_hit(u32::MAX, on_text.0, on_text.1).is_none(), "{format:?}");
        }
    }
}
