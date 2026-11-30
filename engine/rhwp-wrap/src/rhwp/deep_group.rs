//! N014: the read-only line of a text box three or more group levels below a root body group.
//! The render marker with the whole child path comes from the `n014-deep` engine patch.
use ::rhwp::model::{control::Control, shape::ShapeObject};
use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

use super::objects::{plain_text_box_paragraph, verified_group_run};
use super::{body_paragraph, EngineDocument};
use crate::{BodyObjectAddress, BodyParagraph, DeepGroupTextHit, Rect};

/// The most group levels a deep path may cross.
const MAX_DEPTH: usize = 8;

impl EngineDocument {
    pub(crate) fn deep_group_text_view(&self, page: u32, x: f64, y: f64) -> Option<(DeepGroupTextHit, String)> {
        let model = self.core.document();
        if model.header.encrypted || model.header.distribution || model.provenance.hwp3_lineage {
            return None;
        }
        self.with_group_run(page, x, y, |node, clip, path| {
            self.deep_group_run(node, clip, path).map(|(hit, text)| (hit, text.to_owned()))
        })
    }

    fn deep_group_run(&self, node: &RenderNode, clip: Rect, path: &[&RenderNode]) -> Option<(DeepGroupTextHit, &str)> {
        let [root, ..] = path else { return None };
        if !matches!(&root.node_type, RenderNodeType::Page(_)) {
            return None;
        }
        let position = path.iter().rposition(|ancestor| matches!(&ancestor.node_type, RenderNodeType::Rectangle(_)))?;
        let rectangle = path[position];
        let marker = rectangle.deep_group_rectangle_source()?;
        if !(3..=MAX_DEPTH).contains(&marker.path.len())
            || !path[position + 1..].iter().all(|story| matches!(&story.node_type,
                RenderNodeType::TextBox | RenderNodeType::TextLine(_)))
        {
            return None;
        }
        // Every rendered group above the leaf belongs to the same root control, one per level.
        let address = (Some(marker.section), Some(marker.paragraph), Some(marker.control));
        let groups: Vec<_> = path[..position].iter().filter_map(|ancestor| match &ancestor.node_type {
            RenderNodeType::Group(rendered) => Some((rendered.section_index, rendered.para_index, rendered.control_index)),
            _ => None,
        }).collect();
        if groups.len() != marker.path.len() || groups.iter().any(|group| *group != address) {
            return None;
        }
        let owner = BodyObjectAddress {
            anchor: BodyParagraph { section: marker.section, paragraph: marker.paragraph },
            control: marker.control,
        };
        let host = body_paragraph(&self.core, owner.anchor)?;
        let Control::Shape(shape) = host.controls.get(owner.control)? else { return None };
        let mut current: &ShapeObject = shape.as_ref();
        let mut model_groups = Vec::new();
        for &index in &marker.path {
            let ShapeObject::Group(group) = current else { return None };
            model_groups.push(group);
            current = group.children.get(index)?;
        }
        let ShapeObject::Rectangle(leaf) = current else { return None };
        let [paragraph] = leaf.drawing.text_box.as_ref()?.paragraphs.as_slice() else { return None };
        let (utf16, bounds) = verified_group_run(paragraph, node, clip, rectangle, owner)?;
        let complete = paragraph.text.encode_utf16().take(4097).count();
        if utf16 != (0..complete) || complete > 4096 || !plain_text_box_paragraph(paragraph)
            || leaf.common.locked || leaf.drawing.caption.is_some()
            || [&leaf.drawing.shape_attr].into_iter().chain(model_groups.iter().map(|group| &group.shape_attr))
                .any(|attr| attr.rotation_angle != 0 || attr.horz_flip || attr.vert_flip)
            || model_groups.iter().any(|group| group.common.locked || group.caption.is_some())
        {
            return None;
        }
        Some((DeepGroupTextHit { group: owner, path: marker.path.clone(), utf16, bounds }, &paragraph.text))
    }
}

#[cfg(test)]
mod tests {
    use ::rhwp::model::{control::Control, shape::{GroupShape, ShapeObject}};

    use crate::{open_document, BodyObjectKind, BodyParagraph, DocumentFormat, PageRange};

    const FIXTURE: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/grouped-textbox.hwpx");
    const TEXT: &str = "그룹 표시";

    /// The grouped fixture with its first text child moved `levels` groups below the root group.
    fn deep_fixture(format: DocumentFormat, levels: usize) -> Vec<u8> {
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let mut seed = open_document(FIXTURE).unwrap();
        let group = seed.body_objects(anchor).unwrap().into_iter()
            .find(|object| object.kind == BodyObjectKind::Group).unwrap().address;
        let section = &mut seed.inner.core.document_mut().sections[0];
        let Control::Shape(shape) = &mut section.paragraphs[0].controls[group.control] else { panic!("group control"); };
        let ShapeObject::Group(outer) = shape.as_mut() else { panic!("root group"); };
        let mut leaf = outer.children[0].clone();
        let attr = leaf.shape_attr().clone();
        leaf.shape_attr_mut().group_level = levels as _;
        let mut child = leaf;
        for level in (1..levels).rev() {
            let mut nested = GroupShape { shape_attr: attr.clone(), ..GroupShape::default() };
            nested.shape_attr.group_level = level as _;
            nested.children = vec![child];
            child = ShapeObject::Group(nested);
        }
        outer.children[0] = child;
        section.raw_stream = None;
        seed.encode(format).unwrap()
    }

    fn check_deep_view(format: DocumentFormat) {
        for levels in [3, 4] {
            let document = open_document(&deep_fixture(format, levels)).unwrap();
            let layout = document.layout(PageRange(0..1)).unwrap();
            let ink = layout.pages[0].text.iter().find(|run| run.text.contains(TEXT)).expect("visible deep run").bounds;
            let (x, y) = (ink.x + ink.width / 2.0, ink.y + ink.height / 2.0);
            let (hit, text) = document.deep_group_text_view(0, x, y).unwrap_or_else(|| panic!("{format:?}/{levels}: deep line"));
            assert_eq!(text, TEXT, "{format:?}/{levels}");
            assert_eq!(hit.path, vec![0; levels], "{format:?}/{levels}: one index per group level");
            assert_eq!(hit.bounds, ink, "{format:?}/{levels}");
            assert!(document.nested_group_text_view(0, x, y).is_none(), "{format:?}/{levels}: not a two-level hit");
            assert!(document.direct_group_text_view(0, x, y).is_none(), "{format:?}/{levels}");
            assert!(document.deep_group_text_view(0, -1.0, y).is_none(), "{format:?}/{levels}");
            assert!(document.deep_group_text_view(u32::MAX, x, y).is_none(), "{format:?}/{levels}");
        }
        // Two levels stay with the nested view; the deep view does not take them.
        let document = open_document(&deep_fixture(format, 2)).unwrap();
        let layout = document.layout(PageRange(0..1)).unwrap();
        let ink = layout.pages[0].text.iter().find(|run| run.text.contains(TEXT)).expect("visible nested run").bounds;
        assert!(document.deep_group_text_view(0, ink.x + ink.width / 2.0, ink.y + ink.height / 2.0).is_none());
    }

    #[test]
    fn n014_deep_group_line_is_read_with_its_whole_path_hwp() {
        check_deep_view(DocumentFormat::Hwp);
    }

    #[test]
    fn n014_deep_group_line_is_read_with_its_whole_path_hwpx() {
        check_deep_view(DocumentFormat::Hwpx);
    }
}
