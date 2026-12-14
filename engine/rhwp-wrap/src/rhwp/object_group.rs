//! 개체 묶기·풀기 (Hangul's G / U on chosen drawing objects and pictures).
//!
//! The engine's `group_shapes_placed_native` builds the group control from the chosen objects
//! (engine patch `-uu`); this module checks the choice and works out where each object sits,
//! from the laid-out page, so objects anchored to different paragraphs or references keep
//! their places in the group. `ungroup_shape_native` splits a group one level back.

use ::rhwp::model::{
    control::Control,
    shape::{CommonObjAttr, HorzAlign, ShapeObject, VertAlign},
};
use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

use super::{body_paragraph, EngineDocument};
use crate::{AppliedEdit, BodyObjectAddress, BodyParagraph, EditDocumentError, Rect};

/// HWPUNIT in one layout pixel (7200 per inch, 96 pixels per inch).
const UNITS_PER_PIXEL: f64 = 75.0;

/// The body control a drawn object node stands for, outside table cells.
fn node_control(node: &RenderNode) -> Option<(usize, usize, usize)> {
    let (section, paragraph, control, cell) = match &node.node_type {
        RenderNodeType::Rectangle(item) => (item.section_index, item.para_index, item.control_index, item.cell_index),
        RenderNodeType::Ellipse(item) => (item.section_index, item.para_index, item.control_index, item.cell_index),
        RenderNodeType::Line(item) => (item.section_index, item.para_index, item.control_index, item.cell_index),
        RenderNodeType::Path(item) => (item.section_index, item.para_index, item.control_index, item.cell_index),
        RenderNodeType::Image(item) => (item.section_index, item.para_index, item.control_index, item.cell_index),
        RenderNodeType::Group(item) => (item.section_index, item.para_index, item.control_index, None),
        _ => return None,
    };
    if cell.is_some() {
        return None;
    }
    Some((section?, paragraph?, control?))
}

/// The first (outermost) laid-out box of every wanted control on a page, in pixels.
fn collect_boxes(node: &RenderNode, wanted: &[(usize, usize, usize)], found: &mut [Option<(f64, f64)>]) {
    if matches!(node.node_type, RenderNodeType::Header | RenderNodeType::Footer | RenderNodeType::MasterPage) {
        return;
    }
    if let Some(key) = node_control(node) {
        if let Some(index) = wanted.iter().position(|item| *item == key) {
            if found[index].is_none() {
                found[index] = Some((node.bbox.x, node.bbox.y));
            }
            return;
        }
    }
    for child in &node.children {
        collect_boxes(child, wanted, found);
    }
}

fn units(pixels: f64) -> i32 {
    (pixels * UNITS_PER_PIXEL).round() as i32
}

/// The chosen object's common attributes, when it can be grouped: a floating drawing object,
/// picture or group (not a table, equation or character-like object).
fn groupable(control: &Control) -> Option<&CommonObjAttr> {
    let common = match control {
        Control::Picture(picture) => &picture.common,
        Control::Shape(shape) => shape.common(),
        _ => return None,
    };
    (!common.treat_as_char).then_some(common)
}

/// The outermost laid-out boxes of the drawn body objects on a page, one union per control.
fn collect_drawn(node: &RenderNode, found: &mut Vec<(BodyObjectAddress, Rect)>) {
    if matches!(node.node_type, RenderNodeType::Header | RenderNodeType::Footer | RenderNodeType::MasterPage) {
        return;
    }
    if let Some((section, paragraph, control)) = node_control(node) {
        let owner = BodyObjectAddress { anchor: BodyParagraph { section, paragraph }, control };
        let bounds = Rect { x: node.bbox.x, y: node.bbox.y, width: node.bbox.width, height: node.bbox.height };
        match found.iter_mut().find(|(known, _)| *known == owner) {
            Some((_, known)) => {
                let (left, top) = (known.x.min(bounds.x), known.y.min(bounds.y));
                let right = (known.x + known.width).max(bounds.x + bounds.width);
                let bottom = (known.y + known.height).max(bounds.y + bounds.height);
                *known = Rect { x: left, y: top, width: right - left, height: bottom - top };
            }
            None => found.push((owner, bounds)),
        }
        return;
    }
    for child in &node.children {
        collect_drawn(child, found);
    }
}

impl EngineDocument {
    /// 개체 선택's drawing objects on `page`: every body drawing object, picture and group laid
    /// out there (not those in cells, text boxes or header and footer areas), with its bounds
    /// and whether it is a group.
    pub(crate) fn page_drawing_objects(&self, page: u32) -> Vec<(BodyObjectAddress, Rect, bool)> {
        let Ok(tree) = self.core.build_page_render_tree(page) else { return Vec::new() };
        let mut found = Vec::new();
        collect_drawn(&tree.root, &mut found);
        found.into_iter().filter_map(|(owner, bounds)| {
            let control = body_paragraph(&self.core, owner.anchor)?.controls.get(owner.control)?;
            let group = match control {
                Control::Shape(shape) => matches!(shape.as_ref(), ShapeObject::Group(_)),
                Control::Picture(_) => false,
                _ => return None,
            };
            Some((owner, bounds, group))
        }).collect()
    }

    /// 개체 묶기:the chosen floating drawing objects and pictures of one page become one group
    /// at the first one's anchor, as one edit. Returns the group's address.
    pub(crate) fn group_body_objects(
        &mut self, objects: &[BodyObjectAddress],
    ) -> Result<(AppliedEdit, BodyObjectAddress), EditDocumentError> {
        let mut targets: Vec<BodyObjectAddress> = objects.to_vec();
        targets.sort_by_key(|object| (object.anchor.section, object.anchor.paragraph, object.control));
        targets.dedup();
        if targets.len() < 2 {
            return Err(EditDocumentError::InvalidRange);
        }
        let section = targets[0].anchor.section;
        if targets.iter().any(|object| object.anchor.section != section) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let mut commons = Vec::with_capacity(targets.len());
        for object in &targets {
            let paragraph = body_paragraph(&self.core, object.anchor).ok_or(EditDocumentError::InvalidRange)?;
            let control = paragraph.controls.get(object.control).ok_or(EditDocumentError::InvalidRange)?;
            let common = groupable(control).ok_or(EditDocumentError::UnsupportedContent)?;
            if !paragraph.field_ranges.is_empty() {
                return Err(EditDocumentError::UnsupportedContent);
            }
            commons.push(common.clone());
        }
        // Where every object is laid out: all on one page, as Hangul asks.
        let wanted: Vec<(usize, usize, usize)> = targets.iter()
            .map(|object| (object.anchor.section, object.anchor.paragraph, object.control)).collect();
        let mut placed = None;
        for page in 0..self.core.page_count() {
            let Ok(tree) = self.core.build_page_render_tree(page) else { continue };
            let mut found = vec![None; wanted.len()];
            collect_boxes(&tree.root, &wanted, &mut found);
            match found.iter().filter(|item| item.is_some()).count() {
                0 => continue,
                count if count == wanted.len() => {
                    placed = Some(found.into_iter().map(|item| item.unwrap_or_default()).collect::<Vec<_>>());
                    break;
                }
                _ => return Err(EditDocumentError::UnsupportedContent),
            }
        }
        let placed = placed.ok_or(EditDocumentError::UnsupportedContent)?;
        // Each object's left top in HWPUNIT on the page, and the union's.
        let corners: Vec<(i32, i32)> = placed.iter().map(|(x, y)| (units(*x), units(*y))).collect();
        let left = corners.iter().map(|corner| corner.0).min().ok_or(EditDocumentError::InvalidRange)?;
        let top = corners.iter().map(|corner| corner.1).min().ok_or(EditDocumentError::InvalidRange)?;
        let right = corners.iter().zip(&commons).map(|(corner, common)| corner.0 + common.width as i32).max().unwrap_or(left);
        let bottom = corners.iter().zip(&commons).map(|(corner, common)| corner.1 + common.height as i32).max().unwrap_or(top);
        // The group keeps the first object's references and alignment, so its offset is the
        // first object's moved by how far the union's edge (or centre) lies from the object's.
        let base = &commons[0];
        let (base_x, base_y) = corners[0];
        let (base_w, base_h) = (base.width as i32, base.height as i32);
        let horizontal = base.horizontal_offset as i32 + match base.horz_align {
            HorzAlign::Left | HorzAlign::Inside => left - base_x,
            HorzAlign::Right | HorzAlign::Outside => (base_x + base_w) - right,
            HorzAlign::Center => (left + right) / 2 - (base_x + base_w / 2),
        };
        let vertical = base.vertical_offset as i32 + match base.vert_align {
            VertAlign::Top | VertAlign::Inside => top - base_y,
            VertAlign::Bottom | VertAlign::Outside => (base_y + base_h) - bottom,
            VertAlign::Center => (top + bottom) / 2 - (base_y + base_h / 2),
        };
        let children: Vec<(i32, i32)> = corners.iter().map(|(x, y)| (x - left, y - top)).collect();
        let engine_targets: Vec<(usize, usize)> = targets.iter().map(|object| (object.anchor.paragraph, object.control)).collect();
        let first = targets[0];
        let group = self.atomic_edit(|core| {
            core.group_shapes_placed_native(section, &engine_targets, Some((horizontal, vertical, &children)))
                .map_err(|_| EditDocumentError::EditFailed)?;
            Ok(())
        });
        group?;
        // The group takes the first object's place; the others before it in the same
        // paragraph are gone, and there is none before it.
        let address = BodyObjectAddress { anchor: first.anchor, control: first.control };
        Ok((AppliedEdit { changed: true, affected_from: first.anchor, insertion_end: None }, address))
    }

    /// 개체 풀기: the group at `object` becomes its children again (one level), at the same
    /// places, as one edit. Returns the children's addresses.
    pub(crate) fn ungroup_body_object(
        &mut self, object: BodyObjectAddress,
    ) -> Result<(AppliedEdit, Vec<BodyObjectAddress>), EditDocumentError> {
        let paragraph = body_paragraph(&self.core, object.anchor).ok_or(EditDocumentError::InvalidRange)?;
        let Some(Control::Shape(shape)) = paragraph.controls.get(object.control) else {
            return Err(EditDocumentError::UnsupportedContent);
        };
        let ShapeObject::Group(group) = shape.as_ref() else { return Err(EditDocumentError::UnsupportedContent) };
        if !paragraph.field_ranges.is_empty() || group.children.is_empty() {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let count = group.children.len();
        let BodyParagraph { section, paragraph } = object.anchor;
        self.atomic_edit(|core| {
            core.ungroup_shape_native(section, paragraph, object.control).map_err(|_| EditDocumentError::EditFailed)?;
            Ok(())
        })?;
        let children = (0..count).map(|index| BodyObjectAddress { anchor: object.anchor, control: object.control + index }).collect();
        Ok((AppliedEdit { changed: true, affected_from: object.anchor, insertion_end: None }, children))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, DocumentEdit, DocumentFormat, NewDocument, PageLength, TextPosition};
    use ::rhwp::model::shape::TextWrap;

    const BODY: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
    /// Jueony's two rectangles and picture, before Hangul grouped them (fixtures below).
    const SOURCE: &[u8] = include_bytes!("../../tests/fixtures/hangul-group-source.hwpx");
    /// Hangul 2024's 개체 묶기 of all three (12-14), saved as HWP and HWPX, and its 개체 풀기.
    const HANGUL_GROUPED_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-group-rrp.hwp");
    const HANGUL_GROUPED_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-group-rrp.hwpx");
    const HANGUL_UNGROUPED_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-group-rrp-ungrouped.hwp");
    const HANGUL_UNGROUPED_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-group-rrp-ungrouped.hwpx");

    fn png() -> Vec<u8> {
        let mut png = Vec::new();
        let mut writer = png::Encoder::new(&mut png, 2, 2).write_header().unwrap();
        writer.write_image_data(&[40, 200, 120, 90]).unwrap();
        writer.finish().unwrap();
        png
    }

    fn objects(document: &crate::Document) -> Vec<BodyObjectAddress> {
        document.body_objects(BODY).unwrap().into_iter().map(|object| object.address).collect()
    }

    fn control(document: &crate::Document, at: BodyObjectAddress) -> &Control {
        &body_paragraph(&document.inner.core, at.anchor).unwrap().controls[at.control]
    }

    fn group(document: &crate::Document, at: BodyObjectAddress) -> &::rhwp::model::shape::GroupShape {
        match control(document, at) {
            Control::Shape(shape) => match shape.as_ref() {
                ShapeObject::Group(group) => group,
                other => panic!("not a group: {other:?}"),
            },
            other => panic!("not a shape: {other:?}"),
        }
    }

    /// Every drawn rectangle and picture on page 0, groups' children included: left, top, width
    /// and height in HWPUNIT, sorted. Grouping and ungrouping must not change it.
    fn drawn(document: &crate::Document) -> Vec<[i32; 4]> {
        fn walk(node: &RenderNode, found: &mut Vec<[i32; 4]>) {
            if matches!(node.node_type, RenderNodeType::Rectangle(_) | RenderNodeType::Image(_)) {
                found.push([units(node.bbox.x), units(node.bbox.y), units(node.bbox.width), units(node.bbox.height)]);
            }
            for child in &node.children {
                walk(child, found);
            }
        }
        let tree = document.inner.core.build_page_render_tree(0).unwrap();
        let mut found = Vec::new();
        walk(&tree.root, &mut found);
        found.sort();
        found
    }

    fn assert_same_places(got: &[[i32; 4]], want: &[[i32; 4]], label: &str) {
        assert_eq!(got.len(), want.len(), "{label}: {got:?} against {want:?}");
        for (got, want) in got.iter().zip(want) {
            assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() <= 2), "{label}: {got:?} against {want:?}");
        }
    }

    /// 사각형 둘(종이 기준)과 떠 있는 그림 하나; `picture` sets the picture's placement.
    fn source(picture: &str) -> crate::Document {
        let mut seed = new_document(NewDocument::default()).unwrap();
        seed.apply(DocumentEdit::ReplaceText { range: crate::TextRange { paragraph: BODY, bytes: 0..0 }, replacement: "본문" }).unwrap();
        let end = TextPosition { paragraph: BODY, byte: "본문".len() };
        seed.apply(DocumentEdit::InsertShape { at: end, kind: 1, size: (PageLength(11339), PageLength(5669)), offset: (PageLength(5669), PageLength(8504)), text: "" }).unwrap();
        seed.apply(DocumentEdit::InsertShape { at: end, kind: 1, size: (PageLength(8504), PageLength(8504)), offset: (PageLength(25512), PageLength(14173)), text: "" }).unwrap();
        let core = &mut seed.inner.core;
        core.insert_picture_native(0, 0, 2, &[], &png(), 11339, 5669, 2, 2, "png", "", None, None).unwrap();
        let control = core.document().sections[0].paragraphs[0].controls.iter()
            .position(|control| matches!(control, Control::Picture(_))).unwrap();
        core.set_picture_properties_native(0, 0, control, picture).unwrap();
        seed
    }

    const PAPER_PICTURE: &str = r#"{"treatAsChar":false,"horzRelTo":"Paper","vertRelTo":"Paper","horzOffset":8504,"vertOffset":28346,"textWrap":"InFrontOfText"}"#;

    /// Hangul 2024 (12-14): 개체 묶기 on two rectangles and a picture makes one group at their
    /// union (5669, 8504; 28347 x 25511), taking the topmost z order, 글 앞으로 since the objects
    /// differ in 본문과의 배치, no outer margin, and children in paint order whose move matrix
    /// holds their place in the group, with one scale and rotation pair per level (two).
    #[test]
    fn grouping_matches_hangul_and_keeps_every_object_in_place() {
        let mut document = open_document(SOURCE).unwrap();
        let before = drawn(&document);
        assert_eq!(before.len(), 3, "{before:?}");
        let chosen = objects(&document);
        assert_eq!(chosen.len(), 3);
        let mut listed = document.inner.page_drawing_objects(0);
        listed.sort_by_key(|(owner, _, _)| owner.control);
        assert_eq!(listed.iter().map(|(owner, _, group)| (*owner, *group)).collect::<Vec<_>>(),
            chosen.iter().map(|owner| (*owner, false)).collect::<Vec<_>>(), "개체 선택 sees the three objects");
        let (applied, at) = document.group_body_objects(&chosen).unwrap();
        assert!(applied.changed);
        assert_eq!(objects(&document), vec![at], "one group is left");
        let listed = document.inner.page_drawing_objects(0);
        assert_eq!(listed.len(), 1, "{listed:?}");
        assert!(listed[0].0 == at && listed[0].2, "and then the group: {listed:?}");
        let (left, top) = (units(listed[0].1.x), units(listed[0].1.y));
        assert_eq!((left, top), (5669, 8504), "the group's box starts at the union's corner");
        assert_same_places(&drawn(&document), &before, "grouped");
        for (label, bytes) in [("hwp", HANGUL_GROUPED_HWP), ("hwpx", HANGUL_GROUPED_HWPX)] {
            let hangul = open_document(bytes).unwrap();
            let theirs = group(&hangul, objects(&hangul)[0]);
            let ours = group(&document, at);
            let place = |g: &::rhwp::model::shape::GroupShape| {
                let c = &g.common;
                (c.horizontal_offset, c.vertical_offset, c.width, c.height, c.horz_rel_to, c.vert_rel_to, c.text_wrap, c.z_order)
            };
            assert_eq!(place(ours), place(theirs), "{label}: the group");
            assert_eq!(ours.common.text_wrap, TextWrap::InFrontOfText);
            assert_eq!(ours.common.description, theirs.common.description, "{label}");
            assert_eq!(ours.children.len(), theirs.children.len(), "{label}");
            for (index, (mine, hangul)) in ours.children.iter().zip(&theirs.children).enumerate() {
                let (a, b) = (mine.shape_attr(), hangul.shape_attr());
                assert_eq!((a.offset_x, a.offset_y, a.group_level), (b.offset_x, b.offset_y, b.group_level), "{label} child {index}");
                assert_eq!((a.render_tx, a.render_ty), (b.render_tx, b.render_ty), "{label} child {index}: move matrix");
                assert_eq!(a.original_width, b.original_width, "{label} child {index}");
            }
            assert_same_places(&drawn(&hangul), &before, label);
        }
        for format in FORMATS {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_same_places(&drawn(&reopened), &before, &format!("{format:?} reopened"));
            let children = &group(&reopened, objects(&reopened)[0]).children;
            assert_eq!(children.len(), 3, "{format:?}");
            assert_eq!(children[1].shape_attr().render_tx, 19843.0, "{format:?}: the second rectangle's place");
        }
    }

    /// Hangul 2024 (12-14): 개체 풀기 puts the children back as separate objects at the same
    /// places, each taking the group's 본문과의 배치, stacked from the group's z order in the order
    /// they were held. One edit, and both formats keep it.
    #[test]
    fn ungrouping_matches_hangul_and_keeps_every_object_in_place() {
        for (label, bytes) in [("hwp", HANGUL_GROUPED_HWP), ("hwpx", HANGUL_GROUPED_HWPX)] {
            let mut document = open_document(bytes).unwrap();
            let before = drawn(&document);
            let at = objects(&document)[0];
            let (_, children) = document.ungroup_body_object(at).unwrap();
            assert_eq!(children.len(), 3, "{label}");
            assert_same_places(&drawn(&document), &before, label);
            let hangul = open_document(if label == "hwp" { HANGUL_UNGROUPED_HWP } else { HANGUL_UNGROUPED_HWPX }).unwrap();
            let commons = |document: &crate::Document| {
                let mut found: Vec<(u32, u32, u32, u32, TextWrap)> = objects(document).iter().map(|at| {
                    let common = match control(document, *at) {
                        Control::Shape(shape) => shape.common().clone(),
                        Control::Picture(picture) => picture.common.clone(),
                        other => panic!("{other:?}"),
                    };
                    (common.horizontal_offset, common.vertical_offset, common.width, common.height, common.text_wrap)
                }).collect();
                found.sort_by_key(|item| (item.0, item.1));
                found
            };
            assert_eq!(commons(&document), commons(&hangul), "{label}: places, sizes and 본문과의 배치");
            let z: Vec<i32> = children.iter().map(|at| match control(&document, *at) {
                Control::Shape(shape) => shape.common().z_order,
                Control::Picture(picture) => picture.common.z_order,
                other => panic!("{other:?}"),
            }).collect();
            assert!(z.windows(2).all(|pair| pair[0] < pair[1]), "{label}: stacked in held order {z:?}");
            for format in FORMATS {
                let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(objects(&reopened).len(), 3, "{label} {format:?}");
                assert_same_places(&drawn(&reopened), &before, &format!("{label} {format:?}"));
            }
        }
    }

    /// The group keeps the first object's references and alignment: a right-aligned rectangle
    /// and a picture placed from the paragraph group and ungroup without moving.
    #[test]
    fn objects_with_other_references_and_alignment_keep_their_places() {
        let mut document = source(r#"{"treatAsChar":false,"horzRelTo":"Para","vertRelTo":"Para","horzOffset":3000,"vertOffset":12000,"textWrap":"InFrontOfText"}"#);
        let first = objects(&document)[0];
        document.inner.core.set_shape_properties_native(0, 0, first.control, r#"{"horzAlign":"Right","horzOffset":2000}"#).unwrap();
        let before = drawn(&document);
        let all = objects(&document);
        let picture = all[2];
        let (_, at) = document.group_body_objects(&[first, picture]).unwrap();
        assert_same_places(&drawn(&document), &before, "grouped");
        assert_eq!(group(&document, at).common.horz_align, HorzAlign::Right);
        for format in FORMATS {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_same_places(&drawn(&reopened), &before, &format!("{format:?}"));
        }
        document.ungroup_body_object(at).unwrap();
        assert_same_places(&drawn(&document), &before, "ungrouped");
    }

    /// Hangul groups only drawing objects and pictures: one object, a table, a picture treated
    /// as a character, and ungrouping what is no group are refused without a change.
    #[test]
    fn what_cannot_be_grouped_is_refused() {
        let mut document = source(PAPER_PICTURE);
        let all = objects(&document);
        assert_eq!(document.group_body_objects(&all[..1]).unwrap_err(), EditDocumentError::InvalidRange);
        assert_eq!(document.ungroup_body_object(all[0]).unwrap_err(), EditDocumentError::UnsupportedContent);
        let inline = r#"{"treatAsChar":true}"#;
        document.inner.core.set_picture_properties_native(0, 0, all[2].control, inline).unwrap();
        assert_eq!(document.group_body_objects(&[all[0], all[2]]).unwrap_err(), EditDocumentError::UnsupportedContent);
        // A table and a rectangle, in a document holding a table first.
        let mut document = new_document(NewDocument::default()).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: crate::TextRange { paragraph: BODY, bytes: 0..0 }, replacement: "본문" }).unwrap();
        let end = TextPosition { paragraph: BODY, byte: "본문".len() };
        document.insert_table_with_width(end, 1, 1, PageLength(20_000)).unwrap();
        document.apply(DocumentEdit::InsertShape { at: end, kind: 1, size: (PageLength(8504), PageLength(8504)), offset: (PageLength(25512), PageLength(14173)), text: "" }).unwrap();
        let table = (0..4).flat_map(|paragraph| document.tables_in_paragraph(BodyParagraph { section: 0, paragraph }).unwrap_or_default())
            .next().unwrap();
        let rectangle = objects(&document).into_iter()
            .find(|at| matches!(control(&document, *at), Control::Shape(_))).unwrap();
        let with_table = [rectangle, BodyObjectAddress { anchor: table.anchor, control: table.control }];
        let before = document.encode(DocumentFormat::Hwpx).unwrap();
        assert_eq!(document.group_body_objects(&with_table).unwrap_err(), EditDocumentError::UnsupportedContent);
        assert_eq!(document.encode(DocumentFormat::Hwpx).unwrap(), before, "nothing changed");
    }
}
