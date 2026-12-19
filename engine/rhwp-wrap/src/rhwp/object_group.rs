//! 개체 묶기·풀기 (Hangul's G / U on chosen drawing objects and pictures).
//!
//! The engine's `group_shapes_placed_native` builds the group control from the chosen objects
//! (engine patch `-uu`); this module checks the choice and works out where each object sits,
//! from the laid-out page, so objects anchored to different paragraphs or references keep
//! their places in the group. `ungroup_shape_native` splits a group one level back.

use ::rhwp::model::{
    control::Control,
    shape::{CommonObjAttr, HorzAlign, HorzRelTo, ShapeObject, VertAlign, VertRelTo},
};
use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

use super::page_objects::path_paragraph;
use super::{body_paragraph, object_group_inner, EngineDocument};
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
        // OLE objects and charts are drawn as pictures of their own.
        RenderNodeType::RawSvg(item) if item.cell_context.is_none() => {
            let owner = item.control_ref.as_ref()?;
            (Some(owner.section_index), Some(owner.para_index), Some(owner.control_index), None)
        }
        // Charts and other OLE objects.
        RenderNodeType::RawSvg(item) => {
            let at = item.control_ref.as_ref().filter(|_| item.cell_context.is_none())?;
            (Some(at.section_index), Some(at.para_index), Some(at.control_index), None)
        }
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

/// Which edge (or the middle) of its reference an object's offset is measured from, on one axis.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Edge {
    Start,
    End,
    Middle,
}

/// One chosen object on one axis: where it is laid out on the page (HWPUNIT from the paper's
/// edge), its extent, its stored offset, reference (기준 위치 code) and alignment.
struct AxisItem {
    corner: i32,
    extent: i32,
    offset: i32,
    reference: u8,
    edge: Edge,
}

impl AxisItem {
    /// Where its reference's measured edge (or middle) lies on the page.
    fn frame_edge(&self) -> i32 {
        match self.edge {
            Edge::Start => self.corner - self.offset,
            Edge::End => self.corner + self.extent + self.offset,
            Edge::Middle => self.corner + self.extent / 2 - self.offset,
        }
    }
}

/// A group's place on one axis: its offset, and whether it is placed from the paper or from
/// the start edge instead of the first object's reference or alignment.
struct GroupAxis {
    offset: i32,
    paper: bool,
    start: bool,
}

/// The offset of the group spanning `lo..hi` on one axis, as Hangul 2024 places it (12-14): the
/// objects' common reference, or the paper (`paper_extent` long) when they differ; their common
/// alignment, or the start edge when they differ.
fn group_axis(items: &[AxisItem], (lo, hi): (i32, i32), paper_extent: i32, paper_code: u8) -> Result<GroupAxis, EditDocumentError> {
    let base = items.first().ok_or(EditDocumentError::InvalidRange)?;
    let same_reference = items.iter().all(|item| item.reference == base.reference);
    let same_edge = items.iter().all(|item| item.edge == base.edge);
    let edge = if same_edge { base.edge } else { Edge::Start };
    let place = |frame: i32| match edge {
        Edge::Start => lo - frame,
        Edge::End => frame - hi,
        Edge::Middle => (lo + hi) / 2 - frame,
    };
    let offset = if !same_reference || base.reference == paper_code {
        // The paper: its edges are the page's.
        place(match edge { Edge::Start => 0, Edge::End => paper_extent, Edge::Middle => paper_extent / 2 })
    } else if same_edge {
        place(base.frame_edge())
    } else {
        // The shared reference's start edge: from an object placed from it, or from the end
        // and middle of objects placed from those.
        let start = items.iter().find(|item| item.edge == Edge::Start).map(AxisItem::frame_edge);
        let end = items.iter().find(|item| item.edge == Edge::End).map(AxisItem::frame_edge);
        let middle = items.iter().find(|item| item.edge == Edge::Middle).map(AxisItem::frame_edge);
        match (start, end, middle) {
            (Some(start), _, _) => place(start),
            (None, Some(end), Some(middle)) => place(2 * middle - end),
            _ => return Err(EditDocumentError::InvalidRange),
        }
    };
    Ok(GroupAxis { offset, paper: !same_reference && base.reference != paper_code, start: !same_edge && base.edge != Edge::Start })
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
        targets.sort_by_key(|object| {
            let path = object.path();
            (path.section, path.paragraph, super::inner_address::steps_of(&path), path.control)
        });
        targets.dedup();
        let inner = targets.iter().any(|object| object.is_inner());
        if inner && !object_group_inner::together(&targets) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        if targets.len() < 2 {
            return Err(EditDocumentError::InvalidRange);
        }
        let section = targets[0].anchor.section;
        if targets.iter().any(|object| object.anchor.section != section) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let mut commons = Vec::with_capacity(targets.len());
        for object in &targets {
            let path = object.path();
            let paragraph = path_paragraph(&self.core, &path).ok_or(EditDocumentError::InvalidRange)?;
            let control = paragraph.controls.get(path.control).ok_or(EditDocumentError::InvalidRange)?;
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
        let mut paper = (0, 0);
        if inner {
            let (found, size) = object_group_inner::places(&self.core, &targets).ok_or(EditDocumentError::UnsupportedContent)?;
            (placed, paper) = (Some(found), (units(size.0), units(size.1)));
        }
        for page in 0..if inner { 0 } else { self.core.page_count() } {
            let Ok(tree) = self.core.build_page_render_tree(page) else { continue };
            let mut found = vec![None; wanted.len()];
            collect_boxes(&tree.root, &wanted, &mut found);
            match found.iter().filter(|item| item.is_some()).count() {
                0 => continue,
                count if count == wanted.len() => {
                    paper = (units(tree.root.bbox.width), units(tree.root.bbox.height));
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
        // Hangul 2024 (12-14), on each axis by itself: the group keeps the objects' reference
        // (기준 위치) when they all share it and is placed from the paper otherwise, and keeps
        // their alignment when they all share it and is placed from the left (top) otherwise.
        let horizontal_items: Vec<AxisItem> = corners.iter().zip(&commons).map(|(corner, common)| AxisItem {
            corner: corner.0, extent: common.width as i32, offset: common.horizontal_offset as i32,
            reference: common.horz_rel_to as u8, edge: match common.horz_align {
                HorzAlign::Left | HorzAlign::Inside => Edge::Start,
                HorzAlign::Right | HorzAlign::Outside => Edge::End,
                HorzAlign::Center => Edge::Middle,
            },
        }).collect();
        let vertical_items: Vec<AxisItem> = corners.iter().zip(&commons).map(|(corner, common)| AxisItem {
            corner: corner.1, extent: common.height as i32, offset: common.vertical_offset as i32,
            reference: common.vert_rel_to as u8, edge: match common.vert_align {
                VertAlign::Top | VertAlign::Inside => Edge::Start,
                VertAlign::Bottom | VertAlign::Outside => Edge::End,
                VertAlign::Center => Edge::Middle,
            },
        }).collect();
        let horizontal = group_axis(&horizontal_items, (left, right), paper.0, HorzRelTo::Paper as u8)?;
        let vertical = group_axis(&vertical_items, (top, bottom), paper.1, VertRelTo::Paper as u8)?;
        let children: Vec<(i32, i32)> = corners.iter().map(|(x, y)| (x - left, y - top)).collect();
        let engine_targets: Vec<(usize, usize)> = targets.iter().map(|object| (object.anchor.paragraph, object.control)).collect();
        let first = targets[0];
        let mut changed = Vec::new();
        if horizontal.paper {
            changed.push(r#""horzRelTo":"Paper""#.to_string());
        }
        if horizontal.start {
            changed.push(r#""horzAlign":"Left""#.to_string());
        }
        if vertical.paper {
            changed.push(r#""vertRelTo":"Paper""#.to_string());
        }
        if vertical.start {
            changed.push(r#""vertAlign":"Top""#.to_string());
        }
        let change = |core: &mut ::rhwp::DocumentCore, engine_targets: &[(usize, usize)]| -> Result<(), EditDocumentError> {
            core.group_shapes_placed_native(section, engine_targets, Some((horizontal.offset, vertical.offset, &children)))
                .map_err(|_| EditDocumentError::EditFailed)?;
            if !changed.is_empty() {
                // The engine gave the group the first object's reference and alignment.
                let json = format!(
                    r#"{{{},"horzOffset":{},"vertOffset":{}}}"#,
                    changed.join(","), horizontal.offset as u32, vertical.offset as u32,
                );
                core.set_shape_properties_native(section, first.anchor.paragraph, engine_targets[0].1, &json)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            Ok(())
        };
        if inner {
            let made = self.atomic_edit(|core| object_group_inner::lifted(core, &targets, |core, places| {
                change(core, places)?;
                Ok(vec![places[0].1])
            }))?;
            let group = *made.first().ok_or(EditDocumentError::EditFailed)?;
            return Ok((AppliedEdit { changed: true, affected_from: first.anchor, insertion_end: None }, group));
        }
        self.atomic_edit(|core| change(core, &engine_targets))?;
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
        let path = object.path();
        let paragraph = path_paragraph(&self.core, &path).ok_or(EditDocumentError::InvalidRange)?;
        let Some(Control::Shape(shape)) = paragraph.controls.get(path.control) else {
            return Err(EditDocumentError::UnsupportedContent);
        };
        let ShapeObject::Group(group) = shape.as_ref() else { return Err(EditDocumentError::UnsupportedContent) };
        if !paragraph.field_ranges.is_empty() || group.children.is_empty() {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let count = group.children.len();
        let BodyParagraph { section, paragraph } = object.anchor;
        if object.is_inner() {
            let children = self.atomic_edit(|core| object_group_inner::lifted(core, &[object], |core, places| {
                let at = places[0].1;
                core.ungroup_shape_native(section, paragraph, at).map_err(|_| EditDocumentError::EditFailed)?;
                Ok((at..at + count).collect())
            }))?;
            return Ok((AppliedEdit { changed: true, affected_from: object.anchor, insertion_end: None }, children));
        }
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
    use ::rhwp::model::shape::{HorzRelTo, TextWrap, VertRelTo};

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
            let descriptions = |document: &crate::Document| {
                let mut found: Vec<String> = objects(document).iter().map(|at| match control(document, *at) {
                    Control::Shape(shape) => shape.common().description.clone(),
                    Control::Picture(picture) => picture.common.description.clone(),
                    other => panic!("{other:?}"),
                }).collect();
                found.sort();
                found
            };
            assert_eq!(descriptions(&document), descriptions(&hangul), "{label}: new objects' descriptions");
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

    /// The first `hp:container`'s children in an HWPX, each with the names of its own child
    /// elements, in order.
    fn container_children(bytes: &[u8]) -> Vec<(String, Vec<String>)> {
        let xml = ::rhwp::parser::hwpx::reader::HwpxReader::open(bytes).unwrap().read_file("Contents/section0.xml").unwrap();
        let start = xml.find("<hp:container ").expect("a group");
        let mut found: Vec<(String, Vec<String>)> = Vec::new();
        let mut depth = 0usize;
        let mut rest = &xml[start..];
        while let Some(open) = rest.find('<') {
            let close = rest[open..].find('>').unwrap() + open;
            let tag = &rest[open + 1..close];
            rest = &rest[close + 1..];
            if tag.starts_with('/') {
                depth -= 1;
                if depth == 0 {
                    break;
                }
                continue;
            }
            let name = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap().to_string();
            match depth {
                1 => found.push((name, Vec::new())),
                2 => found.last_mut().unwrap().1.push(name),
                _ => {}
            }
            if !tag.ends_with('/') {
                depth += 1;
            }
        }
        found.retain(|(name, _)| matches!(name.as_str(), "hp:rect" | "hp:pic" | "hp:container" | "hp:line" | "hp:ellipse"));
        found
    }

    /// Hangul 2024 (12-14) writes a group's children in HWPX without `hp:sz`, `hp:pos`,
    /// `hp:outMargin` and `hp:shapeComment` (only the group has them); Jueony now writes the
    /// children the same way, and reads both.
    #[test]
    fn hwpx_group_children_are_written_as_hangul_writes_them() {
        let mut document = open_document(SOURCE).unwrap();
        let before = drawn(&document);
        let chosen = objects(&document);
        document.group_body_objects(&chosen).unwrap();
        let ours = document.encode(DocumentFormat::Hwpx).unwrap();
        let mine = container_children(&ours);
        let theirs = container_children(HANGUL_GROUPED_HWPX);
        assert_eq!(mine.len(), 3, "{mine:?}");
        for ((name, tags), (hangul_name, hangul_tags)) in mine.iter().zip(&theirs) {
            assert_eq!(name, hangul_name);
            for dropped in ["hp:sz", "hp:pos", "hp:outMargin", "hp:shapeComment", "hp:caption"] {
                assert!(!tags.iter().any(|tag| tag == dropped), "{name} keeps {dropped}: {tags:?}");
            }
            // Hangul writes a picture's `hc:img` before `hp:imgRect` in and out of groups alike;
            // the engine after `hp:imgDim`, which Hangul reads the same.
            let without_img = |tags: &[String]| tags.iter().filter(|tag| *tag != "hc:img").cloned().collect::<Vec<_>>();
            assert_eq!(without_img(tags), without_img(hangul_tags), "{name}");
        }
        let reopened = open_document(&ours).unwrap();
        assert_same_places(&drawn(&reopened), &before, "reopened");
        // Ungrouped again, the objects take new objects' descriptions, as in Hangul.
        let mut reopened = reopened;
        let (_, children) = reopened.ungroup_body_object(objects(&reopened)[0]).unwrap();
        assert_same_places(&drawn(&reopened), &before, "ungrouped");
        let hangul = open_document(HANGUL_UNGROUPED_HWPX).unwrap();
        let descriptions = |document: &crate::Document, at: &[BodyObjectAddress]| {
            let mut found: Vec<String> = at.iter().map(|at| match control(document, *at) {
                Control::Shape(shape) => shape.common().description.clone(),
                Control::Picture(picture) => picture.common.description.clone(),
                other => panic!("{other:?}"),
            }).collect();
            found.sort();
            found
        };
        assert_eq!(descriptions(&reopened, &children), descriptions(&hangul, &objects(&hangul)));
    }

    /// Two 8504 x 5669 rectangles, each placed by its JSON properties.
    fn two_rectangles(places: [&str; 2]) -> crate::Document {
        let mut document = new_document(NewDocument::default()).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: crate::TextRange { paragraph: BODY, bytes: 0..0 }, replacement: "본문" }).unwrap();
        let end = TextPosition { paragraph: BODY, byte: "본문".len() };
        for _ in 0..2 {
            document.apply(DocumentEdit::InsertShape { at: end, kind: 1, size: (PageLength(8504), PageLength(5669)), offset: (PageLength(5669), PageLength(8504)), text: "" }).unwrap();
        }
        for (at, place) in objects(&document).iter().zip(places) {
            document.inner.core.set_shape_properties_native(0, 0, at.control, &format!("{{{place}}}")).unwrap();
        }
        document
    }

    /// Hangul 2024 (12-14), grouping two rectangles in a private instance with 개체 선택: on each
    /// axis the group keeps the objects' reference (기준 위치) when they share it and is placed
    /// from the paper otherwise, and keeps their alignment when they share it and is placed from
    /// the left otherwise; the offset is the union's edge in that frame.
    #[test]
    fn the_group_takes_the_paper_and_left_where_the_objects_differ() {
        const PAGE: &str = r#""horzRelTo":"Page","vertRelTo":"Page""#;
        const PAPER: &str = r#""horzRelTo":"Paper","vertRelTo":"Paper""#;
        let place = |offsets: (u32, u32), extra: &str, base: &str| format!(r#"{base},"horzOffset":{},"vertOffset":{}{extra}"#, offsets.0, offsets.1);
        // (case, two rectangles, the group Hangul made: references, alignments, offsets, size)
        let cases: [(&str, [String; 2], (HorzRelTo, VertRelTo, HorzAlign, i32, i32, u32, u32)); 5] = [
            ("pages", [place((5669, 8504), "", PAGE), place((20000, 14000), "", PAGE)],
                (HorzRelTo::Page, VertRelTo::Page, HorzAlign::Left, 5669, 8504, 22835, 11165)),
            ("page and paper", [place((5669, 8504), "", PAGE), place((25000, 30000), "", PAPER)],
                (HorzRelTo::Paper, VertRelTo::Paper, HorzAlign::Left, 14173, 18424, 19331, 17245)),
            ("page and paper, right", [place((5669, 8504), r#","horzAlign":"Right""#, PAGE), place((25000, 30000), r#","horzAlign":"Right""#, PAPER)],
                (HorzRelTo::Paper, VertRelTo::Paper, HorzAlign::Right, 14173, 18424, 19331, 17245)),
            ("right and left", [place((5669, 8504), r#","horzAlign":"Right""#, PAPER), place((20000, 14000), "", PAPER)],
                (HorzRelTo::Paper, VertRelTo::Paper, HorzAlign::Left, 20000, 8504, 33859, 11165)),
            ("same across, other down", [
                    r#""horzRelTo":"Page","vertRelTo":"Paper","horzOffset":5669,"vertOffset":8504"#.to_string(),
                    r#""horzRelTo":"Page","vertRelTo":"Para","horzOffset":20000,"vertOffset":14000"#.to_string()],
                (HorzRelTo::Page, VertRelTo::Paper, HorzAlign::Left, 5669, 8504, 22835, 21085)),
        ];
        for (label, places, want) in cases {
            let mut document = two_rectangles([places[0].as_str(), places[1].as_str()]);
            let before = drawn(&document);
            let (_, at) = document.group_body_objects(&objects(&document)).unwrap();
            let c = &group(&document, at).common;
            assert_eq!((c.horz_rel_to, c.vert_rel_to, c.horz_align, c.vert_align), (want.0, want.1, want.2, VertAlign::Top), "{label}");
            for (got, hangul) in [(c.horizontal_offset as i32, want.3), (c.vertical_offset as i32, want.4), (c.width as i32, want.5 as i32), (c.height as i32, want.6 as i32)] {
                assert!((got - hangul).abs() <= 2, "{label}: {got} against Hangul's {hangul}");
            }
            assert_same_places(&drawn(&document), &before, label);
            for format in FORMATS {
                let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_same_places(&drawn(&reopened), &before, &format!("{label} {format:?}"));
            }
            document.ungroup_body_object(at).unwrap();
            assert_same_places(&drawn(&document), &before, &format!("{label} ungrouped"));
        }
    }

    /// Objects with other references (a right-aligned rectangle from the paper and a picture
    /// from the paragraph) group and ungroup without moving.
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
        // The rectangle is placed from the paper and the picture from the paragraph, so the
        // group is placed from the paper's left top, as Hangul does.
        let common = &group(&document, at).common;
        assert_eq!((common.horz_rel_to, common.vert_rel_to), (HorzRelTo::Paper, VertRelTo::Paper));
        assert_eq!((common.horz_align, common.vert_align), (HorzAlign::Left, VertAlign::Top));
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
