//! N014: direct text boxes anchored in a paragraph of one cell of a direct body table.
//! The engine renders them with their cell context and edits their story by cell path:
//! `[(table control, cell, cell paragraph), (shape control, 0, story paragraph)]`.
use ::rhwp::model::{
    control::Control, document::Section, paragraph::Paragraph, raw_provenance::{record_digest, section_model_digest},
    shape::{RectangleControlKind, ShapeObject},
};
use ::rhwp::renderer::render_tree::{ControlCode, RectangleNode, RenderNode, RenderNodeType};
use ::rhwp::DocumentCore;

use super::objects::story_paragraph_count;
use super::preservation::{character_shapes, copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
use super::{body_paragraph, has_unmapped_annotations, intersect_rects, page_rect, replacement_source, EngineDocument};
use crate::{BodyObjectAddress, BodyParagraph, CellTextBoxAddress, EditDocumentError, PageCellTextBox, Rect};

/// The story of an unlocked, unrotated, uncaptioned direct Rectangle text box in an
/// unprotected cell of an unlocked direct body table.
fn eligible_story(core: &DocumentCore, owner: CellTextBoxAddress) -> Option<&[Paragraph]> {
    let host = body_paragraph(core, owner.table.anchor)?;
    let Control::Table(table) = host.controls.get(owner.table.control)? else { return None };
    let cell = table.cells.get(owner.cell)?;
    if table.common.locked || cell.cell_protect() {
        return None;
    }
    let Control::Shape(shape) = cell.paragraphs.get(owner.paragraph)?.controls.get(owner.control)? else { return None };
    let ShapeObject::Rectangle(rectangle) = shape.as_ref() else { return None };
    let drawing = &rectangle.drawing;
    let component = &drawing.shape_attr;
    if rectangle.common.locked || drawing.caption.is_some() || component.group_level != 0
        || component.rotation_angle != 0 || component.horz_flip || component.vert_flip
        || component.render_sx != 1.0 || component.render_sy != 1.0
        || [component.render_tx, component.render_ty, component.render_b, component.render_c] != [0.0; 4]
    {
        return None;
    }
    Some(drawing.text_box.as_ref()?.paragraphs.as_slice())
}

fn cell_paragraphs_mut(section: &mut Section, owner: CellTextBoxAddress) -> Option<&mut Vec<Paragraph>> {
    let host = section.paragraphs.get_mut(owner.table.anchor.paragraph)?;
    let Control::Table(table) = host.controls.get_mut(owner.table.control)? else { return None };
    Some(&mut table.cells.get_mut(owner.cell)?.paragraphs)
}

fn story_paragraphs_mut(section: &mut Section, owner: CellTextBoxAddress) -> Option<&mut Vec<Paragraph>> {
    let paragraph = cell_paragraphs_mut(section, owner)?.get_mut(owner.paragraph)?;
    let Control::Shape(shape) = paragraph.controls.get_mut(owner.control)? else { return None };
    let ShapeObject::Rectangle(rectangle) = shape.as_mut() else { return None };
    Some(&mut rectangle.drawing.text_box.as_mut()?.paragraphs)
}

fn copy_layout(expected: &mut Paragraph, actual: &Paragraph) {
    expected.line_segs.clone_from(&actual.line_segs);
    expected.layout_only_fill_lines = actual.layout_only_fill_lines;
    expected.hwpx_axis_shift = actual.hwpx_axis_shift;
}

/// Accept layout-only results on the body, in the owning cell and in the story; nothing else may differ.
fn copy_path_layout(expected: &mut Section, actual: &Section, owner: CellTextBoxAddress) -> Option<()> {
    for (before, after) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
        copy_layout(before, after);
    }
    let mut actual = copy_section_model(actual);
    let cell = cell_paragraphs_mut(&mut actual, owner)?.clone();
    for (before, after) in cell_paragraphs_mut(expected, owner)?.iter_mut().zip(&cell) {
        copy_layout(before, after);
    }
    let story = story_paragraphs_mut(&mut actual, owner)?.clone();
    for (before, after) in story_paragraphs_mut(expected, owner)?.iter_mut().zip(&story) {
        copy_layout(before, after);
    }
    Some(())
}

/// A visible text box in a cell, with the same story rules as body boxes.
/// Collects cell text boxes in their own pass. The page projection stops hit clips at table
/// cells, but a text box inside a cell may be painted under its `TableCell` node (as an HWP
/// round trip lays it out) or apart from it (as the HWPX layout does). Here the clip is the
/// body and, under a cell, that cell; boxes under more than one cell level are left out.
pub(super) fn collect_cell_text_boxes(
    core: &DocumentCore, node: &RenderNode, mut clip: Rect, cells: usize, out: &mut Vec<PageCellTextBox>,
) {
    if !node.visible || node.editor_only {
        return;
    }
    let mut cells = cells;
    match &node.node_type {
        RenderNodeType::Body { clip_rect: Some(body) } => {
            let Some(body_clip) = intersect_rects(clip, page_rect(*body)) else { return };
            clip = body_clip;
        }
        RenderNodeType::TableCell(_) => {
            let Some(cell_clip) = intersect_rects(clip, page_rect(node.bbox)) else { return };
            clip = cell_clip;
            cells += 1;
            if cells > 1 {
                return;
            }
        }
        RenderNodeType::MasterPage
        | RenderNodeType::Header
        | RenderNodeType::Footer
        | RenderNodeType::FootnoteArea
        | RenderNodeType::TextBox
        | RenderNodeType::Group(_) => return,
        RenderNodeType::Rectangle(rectangle) if rectangle.cell_index.is_some() => {
            if let Some(boxed) = preview_cell_text_box(core, node, rectangle, clip) {
                out.push(boxed);
            }
            return;
        }
        _ => {}
    }
    for child in &node.children {
        collect_cell_text_boxes(core, child, clip, cells, out);
    }
}

pub(super) fn preview_cell_text_box(
    core: &DocumentCore, node: &RenderNode, rectangle: &RectangleNode, clip: Rect,
) -> Option<PageCellTextBox> {
    if rectangle.transform.has_transform()
        || !matches!(node.control_code, ControlCode::Rectangle(RectangleControlKind::TextBox))
        || !node.children.iter().any(|child| child.visible && matches!(child.node_type, RenderNodeType::TextBox))
    {
        return None;
    }
    let owner = CellTextBoxAddress {
        table: BodyObjectAddress {
            anchor: BodyParagraph { section: rectangle.section_index?, paragraph: rectangle.para_index? },
            control: rectangle.outer_table_control_index?,
        },
        cell: rectangle.cell_index?,
        paragraph: rectangle.cell_para_index?,
        control: rectangle.control_index?,
    };
    let story = eligible_story(core, owner)?;
    let bounds = intersect_rects(page_rect(node.bbox), clip)?;
    Some(PageCellTextBox { owner, bounds, story_paragraphs: story_paragraph_count(story) })
}

impl EngineDocument {
    pub(crate) fn cell_text_box_text(
        &self, owner: CellTextBoxAddress, paragraph: usize,
    ) -> Result<&str, EditDocumentError> {
        let story = eligible_story(&self.core, owner).ok_or(EditDocumentError::UnsupportedContent)?;
        Ok(&story.get(paragraph).ok_or(EditDocumentError::ParagraphNotFound)?.text)
    }

    /// Replace a UTF-8 byte range in one plain paragraph of a cell text box story. The rest
    /// of the section, the other sections and the shared resources must stay the same apart
    /// from the layout the engine recomputes on the edited path.
    pub(crate) fn replace_cell_text_box_text(
        &mut self, owner: CellTextBoxAddress, paragraph: usize, bytes: std::ops::Range<usize>, replacement: &str,
    ) -> Result<bool, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let story = eligible_story(&self.core, owner).ok_or(unsupported)?;
        let source = story.get(paragraph).ok_or(EditDocumentError::ParagraphNotFound)?;
        if !source.controls.is_empty() || has_unmapped_annotations(source) || source.text.chars().any(char::is_control) {
            return Err(unsupported);
        }
        let (prefix, selected) = replacement_source(&source.text, &bytes, replacement)?;
        if selected == replacement {
            return Ok(false);
        }
        let start = prefix.chars().count();
        let count = selected.chars().count();
        let new_end = start + replacement.chars().count();
        let mut text = source.text.clone();
        text.replace_range(bytes, replacement);
        let mut baseline = source.clone();
        let styles = character_shapes(source).ok_or(unsupported)?;
        let section = owner.table.anchor.section;
        let host = owner.table.anchor.paragraph;
        let document = self.core.document();
        let original = document.sections.get(section).ok_or(EditDocumentError::ParagraphNotFound)?;
        let mut expected = copy_section_model(original);
        if !raw_section_can_rebuild(original, &expected) {
            return Err(unsupported);
        }
        let neighbors = other_section_state(document, section);
        let resources = document_resource_state(document);
        let path = [(owner.table.control, owner.cell, owner.paragraph), (owner.control, 0, paragraph)];

        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            if count != 0 {
                core.delete_text_in_cell_by_path(section, host, &path, start, count).map_err(|_| failed)?;
            }
            if !replacement.is_empty() {
                core.insert_text_in_cell_by_path(section, host, &path, start, replacement).map_err(|_| failed)?;
            }
            let updated = eligible_story(core, owner).and_then(|story| story.get(paragraph)).ok_or(failed)?;
            let updated_styles = character_shapes(updated).ok_or(failed)?;
            if updated.text != text || updated_styles.get(..start) != styles.get(..start)
                || updated_styles.get(new_end..) != styles.get(start + count..)
            {
                return Err(failed);
            }
            baseline.text.clone_from(&updated.text);
            baseline.char_count = updated.char_count;
            baseline.has_para_text = updated.has_para_text;
            baseline.char_offsets.clone_from(&updated.char_offsets);
            baseline.char_shapes.clone_from(&updated.char_shapes);
            baseline.line_segs.clone_from(&updated.line_segs);
            baseline.hwpx_axis_shift = updated.hwpx_axis_shift;
            baseline.layout_only_fill_lines = updated.layout_only_fill_lines;
            if record_digest(&baseline) != record_digest(updated) {
                return Err(failed);
            }
            *story_paragraphs_mut(&mut expected, owner).ok_or(failed)?.get_mut(paragraph).ok_or(failed)? = baseline;
            let document = core.document();
            let actual = &document.sections[section];
            copy_path_layout(&mut expected, actual, owner).ok_or(failed)?;
            if section_model_digest(&expected) != section_model_digest(actual)
                || resources != document_resource_state(document)
                || neighbors != other_section_state(document, section)
            {
                return Err(failed);
            }
            Ok(true)
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{open_document, BodyObjectKind, CellTextBoxAddress, DocumentFormat, PageRange};

    /// `object-stories.hwpx` with its text box moved into the first paragraph of its table's only cell.
    const CELL_TEXT_BOX: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/cell-text-box.hwpx");

    #[test]
    fn cell_text_box_is_projected_read_and_edited_by_cell_path_in_both_formats() {
        let seed = open_document(CELL_TEXT_BOX).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            let page = document.layout(PageRange(0..1)).unwrap().pages.remove(0);
            assert!(page.text_boxes.is_empty(), "{format:?}: the body has no direct text box any more");
            let [item] = page.cell_text_boxes.as_slice() else {
                panic!("{format:?}: one cell text box, got {:?}", page.cell_text_boxes);
            };
            let owner = item.owner;
            assert_eq!((owner.cell, owner.paragraph, item.story_paragraphs), (0, 0, Some(1)), "{format:?}");
            assert!(document.body_objects(owner.table.anchor).unwrap().iter()
                .any(|object| object.address == owner.table && object.kind == BodyObjectKind::Table), "{format:?}");
            assert_eq!(document.cell_text_box_text(owner, 0), Ok("가😀다"));
            assert!(document.cell_text_box_text(owner, 1).is_err());
            let before = document.encode(format).unwrap();
            assert_eq!(document.replace_cell_text_box_text(owner, 0, 0.."가".len(), "나"), Ok(true), "{format:?}");
            assert_eq!(document.cell_text_box_text(owner, 0), Ok("나😀다"));
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.cell_text_box_text(owner, 0), Ok("나😀다"), "{format:?}");
            // Unchanged and invalid requests leave the bytes alone.
            let edited = document.encode(format).unwrap();
            assert_eq!(document.replace_cell_text_box_text(owner, 0, 0.."나".len(), "나"), Ok(false));
            assert!(document.replace_cell_text_box_text(owner, 0, 0..1, "x").is_err(), "{format:?}: split scalar");
            let wrong = CellTextBoxAddress { cell: owner.cell + 1, ..owner };
            assert!(document.replace_cell_text_box_text(wrong, 0, 0..0, "x").is_err(), "{format:?}");
            assert_eq!(document.encode(format).unwrap(), edited, "{format:?}");
            assert_ne!(edited, before);
        }
    }
}
