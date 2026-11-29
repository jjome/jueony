use super::*;
use ::rhwp::model::shape::CaptionDirection;
use ::rhwp::renderer::render_tree::CaptionControlKind;
use crate::{PageLayout, PageRange, PageTextRun, TableAddress};

impl EngineDocument {
    pub(super) fn append_first_table_caption_digit(
        &mut self, owner: BodyObjectAddress, digit: &str,
    ) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, RecoveryFailed, UnsupportedContent};
        let format = self.opened_format.ok_or(UnsupportedContent)?;
        let BodyParagraph { section, paragraph } = owner.anchor;
        let original = self.core.document();
        let source = original.sections.get(section).ok_or(UnsupportedContent)?;
        if !raw_section_can_rebuild(source, &copy_section_model(source)) {
            return Err(UnsupportedContent);
        }
        let mut staged = original.clone();
        let target = &mut staged.sections[section];
        let Some(Control::Table(table)) = target.paragraphs.get_mut(paragraph)
            .and_then(|host| host.controls.get_mut(owner.control)) else {
            return Err(UnsupportedContent);
        };
        let caption = table.caption.as_mut().ok_or(UnsupportedContent)?;
        let [first, second] = caption.paragraphs.as_mut_slice() else { return Err(UnsupportedContent) };
        if table.common.locked || caption.direction != CaptionDirection::Bottom
            || first.text.is_empty() || first.text.len() > 8
            || !first.text.bytes().all(|byte| byte.is_ascii_alphanumeric())
            || !matches!(digit.as_bytes(), [digit] if digit.is_ascii_digit())
            || [ &*first, &*second ].into_iter().any(|p| p.line_segs.len() != 1 || !plain_text_box_paragraph(p))
        {
            return Err(UnsupportedContent);
        }
        let original_text = first.text.clone();
        let style = character_shapes(first).and_then(|styles| styles.first().copied()).ok_or(UnsupportedContent)?;
        let expected_tail = record_digest(second);
        let before = caption_layout(self, owner, &original_text)?;
        first.insert_text_at(first.text.len(), digit);
        let edited = first.text.clone();
        target.raw_stream = None;
        target.raw_provenance = None;
        let expected_section = section_model_digest(target);
        let expected_resources = document_resource_state(original);
        let expected_neighbors = other_section_state(original, section);
        let verify = |candidate: &Self| {
            let model = candidate.core.document();
            let current = model.sections.get(section).ok_or(EditFailed)?;
            let table = super::super::body_table(&candidate.core, TableAddress { anchor: owner.anchor, control: owner.control })
                .ok_or(EditFailed)?;
            let caption = table.caption.as_ref().ok_or(EditFailed)?;
            let [first, second] = caption.paragraphs.as_slice() else { return Err(EditFailed) };
            if first.text != edited || record_digest(second) != expected_tail
                || !character_shapes(first).is_some_and(|ids| ids.len() == edited.len() && ids.iter().all(|&id| id == style))
                || section_model_digest(current) != expected_section
                || !raw_section_can_rebuild(current, &copy_section_model(current))
                || document_resource_state(model) != expected_resources
                || other_section_state(model, section) != expected_neighbors
            {
                return Err(EditFailed);
            }
            let after = caption_layout(candidate, owner, &edited)?;
            if !same_caption_layout(&before, after) {
                return Err(EditFailed);
            }
            Ok(())
        };
        let mut scratch = Self::open(&self.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?;
        scratch.core.set_document(staged.clone());
        verify(&scratch)?;
        let encoded = scratch.encode(format).map_err(|_| EditFailed)?;
        let reopened = Self::open(&encoded).map_err(|_| EditFailed)?;
        verify(&reopened)?;
        if reopened.encode(format).map_err(|_| EditFailed)? != encoded {
            return Err(EditFailed);
        }

        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        self.core.set_document(staged);
        let result = verify(self).and_then(|()| {
            (self.encode(format).map_err(|_| EditFailed)? == encoded).then_some(true).ok_or(EditFailed)
        });
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }
}

struct CaptionLayout {
    page: PageLayout,
    lines: [Rect; 2],
    first: PageTextRun,
}

fn caption_layout(document: &EngineDocument, owner: BodyObjectAddress, text: &str) -> Result<CaptionLayout, EditDocumentError> {
    use EditDocumentError::UnsupportedContent;
    let mut layout = document.layout(PageRange(0..1)).map_err(|_| UnsupportedContent)?;
    if layout.total_pages != 1 {
        return Err(UnsupportedContent);
    }
    let tree = document.core.build_page_render_tree(0).map_err(|_| UnsupportedContent)?;
    let mut lines = Vec::new();
    collect_caption_lines(&tree.root, owner, &mut lines);
    lines.sort_by(|a, b| a.bbox.y.total_cmp(&b.bbox.y));
    let [first_line, second_line] = lines.as_slice() else { return Err(UnsupportedContent) };
    let lines = [page_rect(first_line.bbox), page_rect(second_line.bbox)];
    let page = layout.pages.first_mut().ok_or(UnsupportedContent)?;
    let paper = page.size;
    if !lines.iter().all(|&line| fits_paper(line, paper)) || lines[0].y + lines[0].height > lines[1].y {
        return Err(UnsupportedContent);
    }
    let mut visible = first_line.children.iter().filter(|node| node.visible && !node.editor_only);
    let node = visible.next().ok_or(UnsupportedContent)?;
    let RenderNodeType::TextRun(run) = &node.node_type else { return Err(UnsupportedContent) };
    let bounds = page_rect(node.bbox);
    if visible.next().is_some() || run.display_or_text() != text || !fits_paper(bounds, paper)
        || bounds.y + bounds.height > lines[1].y
    {
        return Err(UnsupportedContent);
    }
    let mut matching = page.text.iter().enumerate().filter(|(_, run)| {
        run.text == text && run.bounds == bounds
    });
    let (index, _) = matching.next().ok_or(UnsupportedContent)?;
    if matching.next().is_some() {
        return Err(UnsupportedContent);
    }
    let first = page.text.remove(index);
    if object_intersects(&tree.root, first.bounds)
        || page.text.iter().any(|run| !run.text.trim().is_empty() && intersect_rects(run.bounds, first.bounds).is_some())
        || page.tables.iter().any(|&table| intersect_rects(table, first.bounds).is_some())
    {
        return Err(UnsupportedContent);
    }
    Ok(CaptionLayout { page: layout, lines, first })
}

fn fits_paper(bounds: Rect, paper: Rect) -> bool {
    [bounds.x, bounds.y, bounds.width, bounds.height].into_iter().all(f64::is_finite)
        && bounds.width > 0.0 && bounds.height > 0.0
        && bounds.x >= paper.x && bounds.y >= paper.y
        && bounds.x + bounds.width <= paper.x + paper.width
        && bounds.y + bounds.height <= paper.y + paper.height
}

fn object_intersects(node: &RenderNode, bounds: Rect) -> bool {
    if !node.visible || node.editor_only {
        return false;
    }
    let object = match &node.node_type {
        RenderNodeType::Rectangle(rectangle) => rectangle.control_index.is_some(),
        RenderNodeType::Line(line) => line.control_index.is_some(),
        RenderNodeType::Image(_) | RenderNodeType::Ellipse(_) | RenderNodeType::Path(_)
        | RenderNodeType::Group(_) | RenderNodeType::TextBox | RenderNodeType::Equation(_)
        | RenderNodeType::FormObject(_) | RenderNodeType::Placeholder(_) | RenderNodeType::RawSvg(_) => true,
        _ => false,
    };
    let ink = match &node.node_type {
        RenderNodeType::Image(image) => image.paint_bbox(&node.bbox),
        _ => node.bbox,
    };
    (object && intersect_rects(page_rect(ink), bounds).is_some())
        || node.children.iter().any(|child| object_intersects(child, bounds))
}

pub(in crate::rhwp) fn style_order_caption_line(
    tree: &RenderNode, table: TableAddress, table_bounds: Rect, direction: CaptionDirection, text: &str,
) -> Option<Rect> {
    let owner = BodyObjectAddress { anchor: table.anchor, control: table.control };
    let mut lines = Vec::new();
    collect_caption_lines(tree, owner, &mut lines);
    let [line_node] = lines.as_slice() else { return None; };
    let RenderNodeType::TextLine(line) = &line_node.node_type else { return None; };
    if line.caption_owner?.caption_ordinal != 0 {
        return None;
    }

    let bounds = page_rect(line_node.bbox);
    let paper = page_rect(tree.bbox);
    let matches_side = match direction {
        CaptionDirection::Top => bounds.y + bounds.height <= table_bounds.y + 0.02,
        CaptionDirection::Bottom => bounds.y >= table_bounds.y + table_bounds.height - 0.02,
        CaptionDirection::Left => bounds.x + bounds.width <= table_bounds.x + 0.02,
        CaptionDirection::Right => bounds.x >= table_bounds.x + table_bounds.width - 0.02,
    };
    if !fits_paper(bounds, paper) || !matches_side {
        return None;
    }
    let mut painted = String::new();
    for node in line_node.children.iter().filter(|node| node.visible && !node.editor_only) {
        let RenderNodeType::TextRun(run) = &node.node_type else { return None; };
        let ink = page_rect(node.bbox);
        if !fits_paper(ink, paper)
            || direction == CaptionDirection::Left && ink.x + ink.width > table_bounds.x + 0.02
            || direction == CaptionDirection::Right && ink.x < table_bounds.x + table_bounds.width - 0.02
        {
            return None;
        }
        painted.push_str(run.display_or_text());
    }
    (painted == text).then_some(bounds)
}


fn collect_caption_lines<'a>(node: &'a RenderNode, owner: BodyObjectAddress, lines: &mut Vec<&'a RenderNode>) {
    if !node.visible || node.editor_only {
        return;
    }
    if matches!(&node.node_type, RenderNodeType::TextLine(line)
        if line.caption_owner.is_some_and(|tag| tag.control_kind == CaptionControlKind::Table
            && (tag.sec_idx, tag.para_idx, tag.control_idx)
                == (owner.anchor.section, owner.anchor.paragraph, owner.control)))
    {
        lines.push(node);
    }
    for child in &node.children {
        collect_caption_lines(child, owner, lines);
    }
}

fn same_caption_layout(before: &CaptionLayout, mut after: CaptionLayout) -> bool {
    after.lines[0].width = before.lines[0].width;
    after.first.bounds.width = before.first.bounds.width;
    after.first.text.clone_from(&before.first.text);
    after.lines == before.lines && after.first == before.first && after.page == before.page
}
